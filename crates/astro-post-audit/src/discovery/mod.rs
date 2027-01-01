mod hosting_redirects;

use anyhow::Result;
use globset::{Glob, GlobSetBuilder};
use rayon::prelude::*;
use scraper::{Html, Selector};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

use crate::config::{Config, TrailingSlash, UrlNormalizationConfig};
use crate::normalize;
use hosting_redirects::HostingRedirects;

/// Metadata for a single HTML page (Send-safe: stores raw HTML, not parsed DOM).
#[derive(Debug, Clone)]
pub struct PageInfo {
    /// Path relative to dist root (e.g., "about/index.html")
    pub rel_path: String,
    /// Normalized route URL (e.g., "/about/")
    pub route: String,
    /// Absolute URL if base_url is set (e.g., "https://example.com/about/")
    pub absolute_url: Option<String>,
    /// Raw HTML content (parsed on-demand per check for thread safety)
    pub html_content: String,
    /// Canonical URL found in the page (if any)
    pub canonical: Option<String>,
    /// Whether page has noindex meta
    pub noindex: bool,
    /// All canonical href values found on the page (in document order).
    pub canonical_hrefs: Vec<String>,
    /// All anchor href attributes found on the page.
    pub anchor_hrefs: Vec<String>,
    /// All element IDs found on the page.
    pub element_ids: HashSet<String>,
    /// Value of <html lang>, if present.
    pub html_lang: Option<String>,
    /// Text content of <title>, if present.
    pub title_text: Option<String>,
    /// Content of <meta name="description">, if present.
    pub meta_description: Option<String>,
    /// Target URL of a `<meta http-equiv="refresh" content="0;url=...">`, if the page is a redirect.
    pub meta_refresh_target: Option<String>,
}

impl PageInfo {
    /// Parse the HTML content on demand. Call this within each check's thread.
    pub fn parse_html(&self) -> Html {
        Html::parse_document(&self.html_content)
    }
}

/// In-memory index of all HTML pages in the dist directory.
#[derive(Debug)]
pub struct SiteIndex {
    /// All content pages. Redirect pages are kept apart, so page checks never see them.
    pub pages: Vec<PageInfo>,
    /// Pages that only forward to another URL, such as those Astro writes for `redirects`.
    pub redirect_pages: Vec<PageInfo>,
    /// Map from normalized route -> index into `all_pages()`
    route_to_index: HashMap<String, usize>,
    url_normalization: UrlNormalizationConfig,
    /// Sitemap entries (absolute URL -> sitemap file in dist that lists it).
    /// Child sitemaps of a sitemap index are resolved offline.
    pub sitemap_urls: HashMap<String, String>,
    /// `<lastmod>` dates found across URL entries in the sitemap(s).
    pub sitemap_lastmods: Vec<String>,
    /// The root sitemap in dist (`sitemap-index.xml` or `sitemap.xml`), if any.
    pub sitemap_file: Option<String>,
    /// Parse error for the sitemap or one of its children, if any.
    pub sitemap_parse_error: Option<String>,
    /// Path to the dist directory
    pub dist_path: PathBuf,
    /// Base URL (if provided)
    pub base_url: Option<String>,
    /// Astro `base` without trailing slash (e.g. `/docs`), empty for a root deployment.
    /// Routes include it; files in dist do not.
    pub base_path: String,
    /// Total HTML files found in dist before include/exclude filtering (diagnostics).
    pub html_total: usize,
    /// HTML files remaining after include/exclude filtering (diagnostics).
    pub html_matched: usize,
    /// Rules of the `_redirects` file in dist; `None` without one or if switched off.
    pub hosting_redirects: Option<HostingRedirects>,
    /// Stylesheets of the build, read once per run (see `styles`).
    pub styles: crate::styles::StyleStore,
}

impl SiteIndex {
    pub fn build(
        dist_path: &Path,
        config: &Config,
        include: &[String],
        exclude: &[String],
    ) -> Result<Self> {
        let dist_path = dist_path.canonicalize()?;

        // Build glob matchers for include/exclude
        let include_set = if include.is_empty() {
            None
        } else {
            let mut builder = GlobSetBuilder::new();
            for pattern in include {
                builder.add(Glob::new(pattern)?);
            }
            Some(builder.build()?)
        };

        let exclude_set = if exclude.is_empty() {
            None
        } else {
            let mut builder = GlobSetBuilder::new();
            for pattern in exclude {
                builder.add(Glob::new(pattern)?);
            }
            Some(builder.build()?)
        };

        // Discover all HTML files first (for diagnostics), then apply include/exclude.
        let all_html: Vec<(String, PathBuf)> = WalkDir::new(&dist_path)
            .follow_links(false)
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().is_file())
            .filter(|e| {
                e.path()
                    .extension()
                    .is_some_and(|ext| ext == "html" || ext == "htm")
            })
            .filter_map(|e| {
                let abs = e.path().to_path_buf();
                // Normalize path separators to forward slash for cross-platform glob matching
                let rel = abs
                    .strip_prefix(&dist_path)
                    .ok()?
                    .to_string_lossy()
                    .replace('\\', "/");
                Some((rel, abs))
            })
            .collect();
        let html_total = all_html.len();

        let html_files: Vec<(String, PathBuf)> = all_html
            .into_iter()
            .filter(|(rel, _)| {
                // Apply include/exclude filters (patterns always use forward slashes)
                if let Some(ref inc) = include_set {
                    if !inc.is_match(rel) {
                        return false;
                    }
                }
                if let Some(ref exc) = exclude_set {
                    if exc.is_match(rel) {
                        return false;
                    }
                }
                true
            })
            .collect();
        let html_matched = html_files.len();

        let base_url = config.site.base_url.clone();
        let base_path = normalize_base_path(config.site.base_path.as_deref());
        let norm_config = config.url_normalization.clone();
        let canonical_sel = Selector::parse("link[rel='canonical']").ok();
        let robots_sel = Selector::parse("meta[name='robots'], meta[name='googlebot']").ok();
        let anchor_sel = Selector::parse("a[href]").ok();
        let id_sel = Selector::parse("[id]").ok();
        let lang_sel = Selector::parse("html[lang]").ok();
        let title_sel = Selector::parse("title").ok();
        let desc_sel = Selector::parse("meta[name='description']").ok();
        let meta_refresh_sel = Selector::parse("meta[http-equiv='refresh'][content]").ok();

        // Read and pre-extract metadata in parallel
        let (redirect_pages, pages): (Vec<PageInfo>, Vec<PageInfo>) = html_files
            .par_iter()
            .filter_map(|(rel, abs)| {
                let content = match std::fs::read_to_string(abs) {
                    Ok(c) => c,
                    Err(e) => {
                        eprintln!("Warning: could not read '{}': {}", rel, e);
                        return None;
                    }
                };

                // Parse once and extract reusable metadata.
                let html = Html::parse_document(&content);
                let canonical = canonical_sel
                    .as_ref()
                    .and_then(|sel| extract_canonical(&html, sel));
                let canonical_hrefs = canonical_sel
                    .as_ref()
                    .map(|sel| {
                        html.select(sel)
                            .filter_map(|el| el.value().attr("href"))
                            .map(|s| s.to_string())
                            .collect()
                    })
                    .unwrap_or_default();
                let noindex = robots_sel
                    .as_ref()
                    .is_some_and(|sel| has_noindex(&html, sel));
                let anchor_hrefs = anchor_sel
                    .as_ref()
                    .map(|sel| {
                        html.select(sel)
                            .filter_map(|el| el.value().attr("href"))
                            .map(|s| s.to_string())
                            .collect()
                    })
                    .unwrap_or_default();
                let element_ids = id_sel
                    .as_ref()
                    .map(|sel| {
                        html.select(sel)
                            .filter_map(|el| el.value().attr("id"))
                            .map(|s| s.to_string())
                            .collect()
                    })
                    .unwrap_or_default();
                let html_lang = lang_sel
                    .as_ref()
                    .and_then(|sel| html.select(sel).next())
                    .and_then(|el| el.value().attr("lang"))
                    .map(|s| s.to_string());
                let title_text = title_sel
                    .as_ref()
                    .and_then(|sel| html.select(sel).next())
                    .map(|el| el.text().collect::<String>().trim().to_string());
                let meta_description = desc_sel
                    .as_ref()
                    .and_then(|sel| html.select(sel).next())
                    .and_then(|el| el.value().attr("content"))
                    .map(|s| s.trim().to_string());
                let meta_refresh_target = meta_refresh_sel
                    .as_ref()
                    .and_then(|sel| html.select(sel).next())
                    .and_then(|el| el.value().attr("content"))
                    .and_then(parse_meta_refresh_target);

                let is_redirect = meta_refresh_target.is_some() && only_forwards(&html);

                let route = file_route(rel, &base_path, &norm_config);
                let absolute_url = base_url
                    .as_ref()
                    .and_then(|base| normalize::to_absolute(&route, base));

                let page = PageInfo {
                    rel_path: rel.clone(),
                    route,
                    absolute_url,
                    html_content: content,
                    canonical,
                    noindex,
                    canonical_hrefs,
                    anchor_hrefs,
                    element_ids,
                    html_lang,
                    title_text,
                    meta_description,
                    meta_refresh_target,
                };
                Some((is_redirect, page))
            })
            .partition_map(|(is_redirect, page)| {
                if is_redirect {
                    rayon::iter::Either::Left(page)
                } else {
                    rayon::iter::Either::Right(page)
                }
            });

        // Build route index
        let mut route_to_index = HashMap::new();
        for (i, page) in pages.iter().chain(&redirect_pages).enumerate() {
            route_to_index.insert(page.route.clone(), i);
        }

        // Parse sitemap (@astrojs/sitemap writes sitemap-index.xml plus children)
        let sitemap_file = ["sitemap-index.xml", "sitemap.xml"]
            .into_iter()
            .find(|name| dist_path.join(name).is_file())
            .map(str::to_string);
        let mut sitemap_urls = HashMap::new();
        let mut sitemap_lastmods = Vec::new();
        let mut sitemap_parse_error = None;
        if let Some(file) = &sitemap_file {
            load_sitemap(
                &dist_path,
                file,
                &base_path,
                0,
                &mut HashSet::new(),
                &mut sitemap_urls,
                &mut sitemap_lastmods,
                &mut sitemap_parse_error,
            );
        }

        let hosting_redirects = HostingRedirects::load(&dist_path, config);

        Ok(Self {
            pages,
            redirect_pages,
            route_to_index,
            url_normalization: norm_config,
            sitemap_urls,
            sitemap_lastmods,
            sitemap_file,
            sitemap_parse_error,
            dist_path,
            base_url,
            base_path,
            html_total,
            html_matched,
            hosting_redirects,
            styles: Default::default(),
        })
    }

    /// Content pages followed by redirect pages.
    pub fn all_pages(&self) -> impl Iterator<Item = &PageInfo> {
        self.pages.iter().chain(&self.redirect_pages)
    }

    /// The page at a normalized route, redirect pages included.
    pub fn page_at(&self, route: &str) -> Option<&PageInfo> {
        let i = *self.route_to_index.get(route)?;
        self.pages
            .get(i)
            .or_else(|| self.redirect_pages.get(i - self.pages.len()))
    }

    /// Check if a normalized route exists in the site index.
    pub fn route_exists(&self, route: &str) -> bool {
        self.route_to_index.contains_key(route)
    }

    /// The route of the page that a URL path addresses, or the normalized path if there
    /// is none. Percent-encoding does not matter, `/about.html` finds `about.html`, and
    /// with `trailing_slash: ignore` neither does the slash.
    pub fn route_for(&self, url_path: &str) -> String {
        let norm = &self.url_normalization;
        let normalized = normalize::normalize_path(url_path, norm);
        if self.route_exists(&normalized) {
            return normalized;
        }
        let decoded = normalize::decode_path(url_path);
        let mut route = normalize::normalize_path(&decoded, norm);
        if self.route_exists(&route) {
            return route;
        }
        if decoded.ends_with(".html") || decoded.ends_with(".htm") {
            if let Some(rel) = dist_relative(&decoded, &self.base_path) {
                let file = file_route(rel, &self.base_path, norm);
                if self.page_at(&file).is_some_and(|p| p.rel_path == rel) {
                    return file;
                }
            }
        } else if norm.trailing_slash == TrailingSlash::Ignore {
            if route.ends_with('/') {
                route.pop();
            } else {
                route.push('/');
            }
            if self.route_exists(&route) {
                return route;
            }
        }
        normalized
    }

    /// Whether a URL path addresses a file in dist, or a folder with an index page. The
    /// latter matters for pages that `filters` keep out of the index.
    pub fn serves_file(&self, url_path: &str) -> bool {
        self.dist_path_for(url_path).is_some_and(|path| {
            path.is_file() || path.join("index.html").is_file() || path.join("index.htm").is_file()
        })
    }

    /// Map a root-relative public URL path to its file in dist. `None` when the
    /// path lies outside the Astro `base`, so this build does not serve it.
    pub fn dist_path_for(&self, url_path: &str) -> Option<PathBuf> {
        let decoded = normalize::decode_path(url_path);
        dist_relative(&decoded, &self.base_path).map(|rel| self.dist_path.join(rel))
    }
}

/// The route of an HTML file in dist, below the Astro `base`.
fn file_route(rel_path: &str, base_path: &str, norm: &UrlNormalizationConfig) -> String {
    let route = normalize::file_path_to_route(rel_path, norm);
    if base_path.is_empty() {
        route
    } else {
        normalize::normalize_path(&format!("{base_path}{route}"), norm)
    }
}

/// Whether the body holds nothing but at most one link. Together with a meta refresh
/// that is a redirect page; one with content of its own is still audited.
fn only_forwards(html: &Html) -> bool {
    let body = Selector::parse("body").expect("valid selector");
    let mut links = 0;
    html.select(&body)
        .flat_map(|body| body.children())
        .all(|node| match node.value() {
            scraper::Node::Text(text) => text.trim().is_empty(),
            scraper::Node::Comment(_) => true,
            scraper::Node::Element(el) => {
                links += 1;
                el.name() == "a" && links == 1
            }
            _ => false,
        })
}

/// `/docs/` or `docs` -> `/docs`; `/` or nothing -> empty.
fn normalize_base_path(base: Option<&str>) -> String {
    let trimmed = base.unwrap_or("").trim_matches('/');
    if trimmed.is_empty() {
        String::new()
    } else {
        format!("/{trimmed}")
    }
}

/// The dist-relative part of a root-relative public path, with `base_path`
/// stripped; `None` if the path does not start with the base.
fn dist_relative<'a>(url_path: &'a str, base_path: &str) -> Option<&'a str> {
    let rest = url_path.strip_prefix(base_path)?;
    if !rest.is_empty() && !rest.starts_with('/') {
        return None;
    }
    Some(rest.trim_start_matches('/'))
}

/// Parse the redirect target from a `meta http-equiv="refresh"` content value
/// (e.g. `"0;url=/target/"` -> `Some("/target/")`).
fn parse_meta_refresh_target(content: &str) -> Option<String> {
    let lower = content.to_lowercase();
    let pos = lower.find("url=")?;
    let target = content[(pos + 4)..]
        .trim()
        .trim_matches('\'')
        .trim_matches('"')
        .trim();
    if target.is_empty() {
        None
    } else {
        Some(target.to_string())
    }
}

fn extract_canonical(html: &Html, sel: &Selector) -> Option<String> {
    let element = html.select(sel).next()?;
    element.value().attr("href").map(|s| s.to_string())
}

fn has_noindex(html: &Html, sel: &Selector) -> bool {
    html.select(sel).any(|el| {
        el.value()
            .attr("content")
            .is_some_and(|c| c.to_lowercase().contains("noindex"))
    })
}

/// Nesting limit for sitemap indexes (an index of indexes is already unusual).
const MAX_SITEMAP_DEPTH: usize = 3;

/// Read the sitemap `file` (relative to dist) into `urls`; a sitemap index
/// pulls in its children from dist. The first problem ends up in `error`.
#[allow(clippy::too_many_arguments)] // rekursiv, Zustand je Aufruf durchgereicht
fn load_sitemap(
    dist: &Path,
    file: &str,
    base_path: &str,
    depth: usize,
    visited: &mut HashSet<String>,
    urls: &mut HashMap<String, String>,
    lastmods: &mut Vec<String>,
    error: &mut Option<String>,
) {
    if !visited.insert(file.to_string()) {
        return;
    }
    let sitemap = match parse_sitemap(&dist.join(file)) {
        Ok(sitemap) => sitemap,
        Err(e) => {
            error.get_or_insert_with(|| format!("{file}: {e}"));
            return;
        }
    };
    if !sitemap.is_index {
        for url in sitemap.locs {
            urls.entry(url).or_insert_with(|| file.to_string());
        }
        lastmods.extend(sitemap.lastmods);
        return;
    }
    if depth >= MAX_SITEMAP_DEPTH {
        error.get_or_insert_with(|| format!("{file}: sitemap indexes nested too deeply"));
        return;
    }
    for loc in sitemap.locs {
        match child_sitemap_file(dist, base_path, &loc) {
            Some(child) => load_sitemap(
                dist,
                &child,
                base_path,
                depth + 1,
                visited,
                urls,
                lastmods,
                error,
            ),
            None => {
                error.get_or_insert_with(|| {
                    format!("{file}: child sitemap '{loc}' not found in dist")
                });
            }
        }
    }
}

/// Map the URL of a child sitemap to its file in dist (Astro `base` stripped).
fn child_sitemap_file(dist: &Path, base_path: &str, loc: &str) -> Option<String> {
    let path = url::Url::parse(loc)
        .map(|u| u.path().to_string())
        .unwrap_or_else(|_| loc.to_string());
    let rel = dist_relative(&path, base_path)?;
    (!rel.is_empty() && dist.join(rel).is_file()).then(|| rel.to_string())
}

struct ParsedSitemap {
    is_index: bool,
    locs: Vec<String>,
    lastmods: Vec<String>,
}

fn parse_sitemap(path: &Path) -> Result<ParsedSitemap> {
    use quick_xml::escape::resolve_predefined_entity;
    use quick_xml::events::Event;
    use quick_xml::reader::Reader;

    let content = std::fs::read_to_string(path)?;
    let mut reader = Reader::from_str(&content);

    let mut urls = Vec::new();
    let mut lastmods = Vec::new();
    let mut is_index = false;
    let mut root_seen = false;
    // Text of the open <loc> or <lastmod>; entities arrive as separate events since quick-xml 0.38.
    let mut loc: Option<String> = None;
    let mut lastmod: Option<String> = None;

    loop {
        match reader.read_event() {
            Ok(Event::Start(ref e)) if !root_seen => {
                root_seen = true;
                is_index = e.local_name().as_ref() == "sitemapindex";
            }
            Ok(Event::Start(ref e)) if e.name().as_ref() == "loc" => {
                loc = Some(String::new());
            }
            Ok(Event::Start(ref e)) if e.name().as_ref() == "lastmod" => {
                lastmod = Some(String::new());
            }
            Ok(Event::Text(ref e)) => {
                if let Some(text) = loc.as_mut() {
                    text.push_str(&e.xml10_content());
                } else if let Some(text) = lastmod.as_mut() {
                    text.push_str(&e.xml10_content());
                }
            }
            Ok(Event::CData(ref e)) => {
                if let Some(text) = loc.as_mut() {
                    text.push_str(&e.xml10_content());
                } else if let Some(text) = lastmod.as_mut() {
                    text.push_str(&e.xml10_content());
                }
            }
            Ok(Event::GeneralRef(ref e)) => {
                if let Some(text) = loc.as_mut().or(lastmod.as_mut()) {
                    if let Ok(Some(c)) = e.resolve_char_ref() {
                        text.push(c);
                    } else if let Some(entity) = resolve_predefined_entity(&e.xml10_content()) {
                        text.push_str(entity);
                    }
                }
            }
            Ok(Event::End(ref e)) if e.name().as_ref() == "loc" => {
                if let Some(text) = loc.take() {
                    urls.push(text.trim().to_string());
                }
            }
            Ok(Event::End(ref e)) if e.name().as_ref() == "lastmod" => {
                if let Some(text) = lastmod.take() {
                    let trimmed = text.trim();
                    if !trimmed.is_empty() {
                        lastmods.push(trimmed.to_string());
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => anyhow::bail!("invalid XML: {e}"),
            _ => {}
        }
    }

    Ok(ParsedSitemap {
        is_index,
        locs: urls,
        lastmods,
    })
}
