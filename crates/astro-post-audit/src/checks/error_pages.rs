use scraper::{Html, Selector};
use std::path::Path;

use crate::config::Config;
use crate::discovery::SiteIndex;
use crate::normalize;
use crate::report::{Finding, Location, Severity};

const FILE: &str = "404.html";

/// Check the flat root `404.html` of the build output. The file is read from
/// the output directory directly, not from the page list, so a
/// `filters.exclude: ['404.html']` entry cannot hide it.
pub fn check_all(index: &SiteIndex, config: &Config) -> Vec<Finding> {
    let cfg = &config.error_pages;
    if !cfg.enabled {
        return Vec::new();
    }
    let mut findings = Vec::new();
    let path = index.dist_path.join(FILE);

    let Ok(html) = std::fs::read_to_string(&path) else {
        findings.push(
            Finding::review("error-pages/404-missing", "No 404.html in the build output")
                .with_severity(Severity::Medium)
                .at(Location::file(FILE))
                .with_help("Add src/pages/404.astro. Without it the host decides what a visitor on a dead link sees; Cloudflare Workers Assets answers with an empty body. Only the flat root 404.html is used as fallback: a page like src/pages/en/404.astro becomes en/404/index.html and is not served."),
        );
        return findings;
    };

    let doc = Html::parse_document(&html);

    let words: usize = doc
        .root_element()
        .descendants()
        .filter_map(|node| {
            let text = node.value().as_text()?;
            let hidden = node
                .parent()
                .and_then(|p| p.value().as_element())
                .is_some_and(|el| {
                    matches!(el.name(), "script" | "style" | "noscript" | "template")
                });
            (!hidden).then(|| text.split_whitespace().count())
        })
        .sum();
    let links = Selector::parse("a[href]")
        .map(|sel| {
            doc.select(&sel)
                .filter_map(|a| a.value().attr("href"))
                .map(str::trim)
                .filter(|h| {
                    !h.is_empty()
                        && !h.starts_with('#')
                        && !h.starts_with("mailto:")
                        && !h.starts_with("tel:")
                        && !h.starts_with("javascript:")
                        && normalize::is_internal(h, index.base_url.as_deref())
                })
                .count()
        })
        .unwrap_or(0);
    if words < cfg.min_words || links < cfg.min_links {
        findings.push(
            Finding::review(
                "error-pages/404-sparse",
                format!(
                    "404.html has {words} words and {links} internal links (minimum {} words, {} links)",
                    cfg.min_words, cfg.min_links
                ),
            )
            .with_severity(Severity::Low)
            .at(Location::file(FILE))
            .with_help("A visitor on a dead link needs a message and a way back into the site, such as a link to the home page."),
        );
    }

    let noindex = Selector::parse("meta[name]")
        .map(|sel| {
            doc.select(&sel).any(|m| {
                let name = m.value().attr("name").unwrap_or("").to_ascii_lowercase();
                (name == "robots" || name == "googlebot")
                    && m.value()
                        .attr("content")
                        .is_some_and(|c| c.to_ascii_lowercase().contains("noindex"))
            })
        })
        .unwrap_or(false);
    if !noindex {
        findings.push(
            Finding::review("error-pages/404-not-noindex", "404.html has no robots noindex")
                .with_severity(Severity::Low)
                .at(Location::file(FILE))
                .with_help("Add <meta name=\"robots\" content=\"noindex\"> so the error page stays out of search results if a host serves it with status 200."),
        );
    }

    let in_sitemap = index.sitemap_urls.keys().any(|u| {
        let path = u
            .split_once("://")
            .map_or(u.as_str(), |(_, r)| r.find('/').map_or("/", |i| &r[i..]));
        let path = path
            .split(['?', '#'])
            .next()
            .unwrap_or("")
            .trim_end_matches('/');
        path.ends_with("/404") || path.ends_with("/404.html")
    });
    if in_sitemap {
        findings.push(
            Finding::review(
                "error-pages/404-in-sitemap",
                "The 404 page is listed in the sitemap",
            )
            .with_severity(Severity::Medium)
            .at(Location::file(FILE))
            .with_help("Exclude the 404 page from the sitemap, for example with the filter option of @astrojs/sitemap."),
        );
    }

    if let Some(root) = config.project_root.as_deref() {
        if let Some((name, handling)) = wrangler_not_found_handling(Path::new(root)) {
            if handling.as_deref() != Some("404-page") {
                let current = handling
                    .as_deref()
                    .map_or("unset (default \"none\")".to_string(), |h| {
                        format!("\"{h}\"")
                    });
                findings.push(
                    Finding::review(
                        "error-pages/404-not-wired",
                        format!(
                            "{name} has assets.not_found_handling {current}, so 404.html is never served"
                        ),
                    )
                    .with_severity(Severity::Medium)
                    .at(Location::file(name))
                    .with_help("Set not_found_handling = \"404-page\" in the assets section of the Wrangler config so Workers Assets serves 404.html for unknown paths."),
                );
            }
        }
    }

    findings
}

/// Whether the Wrangler config sets a top-level `main` (a Worker script). Plain text scan.
fn has_worker_main(text: &str, toml: bool) -> bool {
    if toml {
        text.lines()
            .map(str::trim)
            .take_while(|l| !l.starts_with('['))
            .any(|l| {
                l.strip_prefix("main")
                    .is_some_and(|r| r.trim_start().starts_with('='))
            })
    } else {
        text.contains("\"main\"")
    }
}

/// Find the Wrangler config in the project root. Returns its file name and the
/// `not_found_handling` value when the config has an `assets` section, `None`
/// when there is no config, no assets section or a Worker script (`main`). A plain text scan: the value
/// is a string and no other key of that name exists in a Wrangler config.
fn wrangler_not_found_handling(root: &Path) -> Option<(&'static str, Option<String>)> {
    for name in ["wrangler.toml", "wrangler.json", "wrangler.jsonc"] {
        let Ok(text) = std::fs::read_to_string(root.join(name)) else {
            continue;
        };
        let has_assets = if name.ends_with(".toml") {
            text.lines().any(|l| {
                let l = l.trim();
                l == "[assets]" || l.starts_with("assets ") || l.starts_with("assets=")
            })
        } else {
            text.contains("\"assets\"")
        };
        if !has_assets || has_worker_main(&text, name.ends_with(".toml")) {
            // With a Worker script (`main`) the Worker decides what unknown paths return, and
            // `not_found_handling = "404-page"` would answer them before it runs (#147).
            return None;
        }
        let value = text.find("not_found_handling").and_then(|i| {
            let rest = &text[i + "not_found_handling".len()..];
            let rest = rest.trim_start_matches('"');
            let rest = rest
                .trim_start()
                .trim_start_matches([':', '='])
                .trim_start();
            let rest = rest.strip_prefix(['"', '\''])?;
            Some(rest[..rest.find(['"', '\''])?].to_string())
        });
        return Some((name, value));
    }
    None
}
