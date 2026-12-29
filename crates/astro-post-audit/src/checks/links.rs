use globset::{Glob, GlobSet, GlobSetBuilder};
use percent_encoding::percent_decode_str;
use rayon::prelude::*;
use std::borrow::Cow;
use std::collections::HashSet;

use crate::config::Config;
use crate::discovery::SiteIndex;
use crate::normalize;
use crate::report::{Finding, Location, Severity};

/// Build a `GlobSet` matching routes declared as known dynamic/SSR routes.
/// Returns `None` if no patterns are configured (or none compile, which
/// `Config::validate` already rejects before this runs).
pub(crate) fn build_known_routes_set(patterns: &[String]) -> Option<GlobSet> {
    if patterns.is_empty() {
        return None;
    }
    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        builder.add(Glob::new(pattern).ok()?);
    }
    builder.build().ok()
}

pub(crate) fn ignore_patterns(patterns: &[String]) -> anyhow::Result<GlobSet> {
    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        builder.add(
            globset::GlobBuilder::new(pattern)
                .literal_separator(true)
                .build()
                .map_err(|e| anyhow::anyhow!("invalid links.ignore pattern '{pattern}': {e}"))?,
        );
    }
    Ok(builder.build()?)
}

pub(crate) fn ignored(patterns: &GlobSet, href: &str, route: &str, index: &SiteIndex) -> bool {
    if patterns.is_empty() {
        return false;
    }
    patterns.is_match(href)
        || (normalize::is_internal(href, index.base_url.as_deref())
            && normalize::resolve_href(href, route, index.base_url.as_deref())
                .is_some_and(|path| patterns.is_match(path)))
}

/// Why a link has no target in dist to check.
#[derive(Debug, PartialEq)]
pub(crate) enum NoTarget {
    /// The redirects never arrive at a page.
    Loop,
    /// A rule hands the path to a service of the host, such as a Netlify function.
    HostService,
}

/// Browsers give up after 20 redirects.
const MAX_REDIRECTS: usize = 20;

/// Follow exact Astro config routes and the rules of a `_redirects` file. Existing content
/// has priority over both, unless a `_redirects` rule is forced (`301!`).
pub(crate) fn configured_target<'a>(
    href: &'a str,
    route: &str,
    index: &SiteIndex,
    config: &'a Config,
) -> Result<Cow<'a, str>, NoTarget> {
    let mut target = Cow::Borrowed(href);
    let redirects = &config.site.redirects;
    let hosting = index.hosting_redirects.as_ref();
    // `#section` stays on the page, whatever the rules say.
    if (redirects.is_empty() && hosting.is_none()) || href.starts_with('#') {
        return Ok(target);
    }
    let base = index.base_url.as_deref();
    let resolve = |url: &str| {
        normalize::is_internal(url, base)
            .then(|| normalize::resolve_href(url, route, base))
            .flatten()
            .map(|path| normalize::decode_path(&path).into_owned())
    };
    let mut seen = HashSet::new();
    while let Some(path) = resolve(&target) {
        let page_route = index.route_for(&path);
        let page = index.page_at(&page_route);
        let is_content = page.is_some_and(|page| page.meta_refresh_target.is_none());

        let configured = redirects
            .get(&path)
            .or_else(|| redirects.get(path.trim_end_matches('/')))
            .or_else(|| redirects.get(&format!("{path}/")));
        let (next, rewrite) = if let Some(dest) = configured {
            if is_content {
                break;
            }
            (Cow::Borrowed(dest.as_str()), false)
        } else {
            let Some((hosting, hit)) = hosting.and_then(|h| Some((h, h.find(&path)?))) else {
                break;
            };
            let answered = is_content
                || (page.is_none() && index.serves_file(&path))
                || hosting
                    .known_routes
                    .as_ref()
                    .is_some_and(|routes| routes.is_match(&page_route));
            if answered && !hit.force {
                break;
            }
            let next_path = resolve(&hit.target);
            // `/a /a/ 301` only settles the slash.
            if next_path
                .as_deref()
                .is_some_and(|next| next.trim_end_matches('/') == path.trim_end_matches('/'))
            {
                break;
            }
            if next_path
                .is_some_and(|next| next.starts_with("/.netlify/") || next.starts_with("/cdn-cgi/"))
            {
                return Err(NoTarget::HostService);
            }
            (Cow::Owned(hit.target), hit.rewrite)
        };
        if !seen.insert(path) || seen.len() > MAX_REDIRECTS {
            return Err(NoTarget::Loop);
        }
        target = next;
        if rewrite {
            break;
        }
    }
    Ok(target)
}

/// Decode percent-encoded fragment (e.g. `n%C3%A4chste` -> `nächste`).
fn decode_fragment(fragment: &str) -> String {
    percent_decode_str(fragment)
        .decode_utf8_lossy()
        .into_owned()
}

pub fn check_all(index: &SiteIndex, config: &Config) -> Vec<Finding> {
    let mut findings = Vec::new();

    if config.links.check_internal {
        findings.extend(check_internal_links(index, config));
    }

    if config.links.detect_orphan_pages {
        findings.extend(check_orphan_pages(index));
    }

    if let Some(max_depth) = config.links.max_url_depth {
        findings.extend(check_url_depth(index, max_depth));
    }

    findings
}

/// Warn about pages whose URL nesting depth exceeds `max_depth`.
/// Depth is the number of non-empty path segments in the normalized route
/// (e.g. `/blog/seo/technical/crawl-budget/` -> depth 4).
fn check_url_depth(index: &SiteIndex, max_depth: usize) -> Vec<Finding> {
    index
        .pages
        .iter()
        .filter_map(|page| {
            // The Astro `base` is part of every route, not of the site's own nesting.
            let path = page.route.strip_prefix(&index.base_path).unwrap_or(&page.route);
            let depth = path.split('/').filter(|s| !s.is_empty()).count();
            if depth > max_depth {
                Some(Finding::fail("links/url-depth", format!(
                        "URL is {} levels deep (max recommended: {}): {}",
                        depth, max_depth, page.route
                    ))
.with_severity(Severity::Medium)
.at(Location::file(page.rel_path.clone()))
.with_help("Deeply nested URLs are crawled less efficiently. Flatten the structure or use a shallower slug."))
            } else {
                None
            }
        })
        .collect()
}

fn check_internal_links(index: &SiteIndex, config: &Config) -> Vec<Finding> {
    let ignore = ignore_patterns(&config.links.ignore).expect("validated links.ignore");
    let known_routes = build_known_routes_set(&config.links.known_routes);

    index
        .pages
        .par_iter()
        .chain(&index.redirect_pages)
        .flat_map(|page| {
            let mut findings = Vec::new();

            // Collect all IDs on this page for fragment checks
            let page_ids: HashSet<String> = if config.links.check_fragments {
                page.element_ids.iter().cloned().collect()
            } else {
                HashSet::new()
            };

            for href in &page.anchor_hrefs {
                let original = href.as_str();
                if ignored(&ignore, original, &page.route, index) { continue; }
                let target = match configured_target(original, &page.route, index, config) {
                    Ok(target) => target,
                    Err(NoTarget::HostService) => continue,
                    Err(NoTarget::Loop) => {
                        findings.push(Finding::fail("links/broken", format!("Redirect loop for '{original}'"))
                            .with_severity(if config.links.fail_on_broken { Severity::High } else { Severity::Medium })
                            .at(Location::file(page.rel_path.clone()).with_selector(format!("a[href='{original}']"))));
                        continue;
                    }
                };
                let href = target.as_ref();
                if href != original && ignored(&ignore, href, &page.route, index) { continue; }

                if config.links.check_empty_fragments {
                    let trimmed = href.trim();
                    if trimmed.is_empty()
                        || trimmed == "#"
                        || trimmed.to_ascii_lowercase().starts_with("javascript:")
                    {
                        findings.push(Finding::fail("links/empty-fragment", format!(
                                "Link does not navigate: href=\"{}\"",
                                href
                            ))
.with_severity(Severity::Medium)
.at(Location::file(page.rel_path.clone()).with_selector(format!("a[href='{}']", original)))
.with_help("This link does not navigate. If it triggers behaviour, use `<button type=\"button\">`; if it should jump to a target, give the fragment an id."));
                        continue;
                    }
                }

                // Skip non-internal links
                if !normalize::is_internal(href, index.base_url.as_deref()) {
                    continue;
                }

                // Fragment-only links: check if target ID exists on same page
                if let Some(fragment) = href.strip_prefix('#') {
                    let decoded = decode_fragment(fragment);
                    if config.links.check_fragments
                        && !fragment.is_empty()
                        && !page_ids.contains(fragment)
                        && !page_ids.contains(decoded.as_str())
                    {
                        findings.push(Finding::fail("links/broken-fragment", format!(
                                "Fragment target '{}' not found on this page",
                                fragment
                            ))
.with_severity(Severity::Medium)
.at(Location::file(page.rel_path.clone()).with_selector(format!("a[href='{}']", original)))
.with_help("Add an element with the matching id, or fix the fragment"));
                    }
                    continue;
                }

                // Check query params: those of the link, not of a redirect target
                if config.links.forbid_query_params_internal && normalize::has_query_params(original) {
                    findings.push(Finding::fail("links/query-params", format!(
                            "Internal link contains query parameters: '{}'",
                            original
                        ))
.with_severity(Severity::High)
.at(Location::file(page.rel_path.clone()).with_selector(format!("a[href='{}']", original)))
.with_help("Remove query parameters from internal links to avoid duplicate content signals"));
                }

                // Check mixed content: absolute http:// internal links
                let http = [original, href].into_iter().find(|url| url.starts_with("http://"));
                if let Some(url) = http.filter(|_| config.links.check_mixed_content) {
                    findings.push(Finding::fail("links/mixed-content", format!("Internal link uses HTTP instead of HTTPS: '{}'", url))
.with_severity(Severity::Medium)
.at(Location::file(page.rel_path.clone()).with_selector(format!("a[href='{}']", original)))
.with_help("Use HTTPS for all internal links"));
                }

                // Resolve and check if target exists
                if let Some(resolved) =
                    normalize::resolve_href(href, &page.route, index.base_url.as_deref())
                {
                    let normalized = index.route_for(&resolved);
                    let is_known_route = known_routes
                        .as_ref()
                        .is_some_and(|set| set.is_match(&normalized));

                    // Check if route exists or if it's a file asset
                    if !index.route_exists(&normalized) {
                        // Also check raw path as file
                        let is_file = index.serves_file(&resolved);
                        if !is_known_route && !is_file {
                            let schwere = if config.links.fail_on_broken {
                                Severity::High
                            } else {
                                Severity::Medium
                            };
                            findings.push(
                                Finding::fail(
                                    "links/broken",
                                    format!(
                                        "Broken internal link '{}' -> '{}' (not found in dist)",
                                        href, normalized
                                    ),
                                )
                                .with_severity(schwere)
                                .at(Location::file(page.rel_path.clone())
                                    .with_selector(format!("a[href='{}']", original)))
                                .with_help(if href == original {
                                    "Verify the route in `src/pages/` or your Content Collection slug. If the target was renamed, update the href."
                                } else {
                                    "The link is redirected to a missing page. Fix the target in `_redirects` or in Astro's `redirects`, or link to the final page."
                                }),
                            );
                        }
                    }

                    // Check fragment on cross-page links
                    if config.links.check_fragments && !is_known_route {
                        if let Some((_, fragment)) = href.split_once('#').or_else(|| original.split_once('#')) {
                            if !fragment.is_empty() {
                                // Find the target page and check for the ID
                                if let Some(target_page) = index.page_at(&normalized) {

                                    // Try both raw and decoded fragment to handle
                                    // percent-encoded umlauts (e.g. %C3%A4 -> ä)
                                    let decoded = decode_fragment(fragment);
                                    let found = [fragment, decoded.as_str()]
                                        .iter()
                                        .any(|frag| target_page.element_ids.contains(*frag));

                                    if !found {
                                        findings.push(Finding::fail("links/broken-fragment", format!(
                                                "Fragment '{}' not found on target page '{}'",
                                                fragment, normalized
                                            ))
.with_severity(Severity::Medium)
.at(Location::file(page.rel_path.clone()).with_selector(format!("a[href='{}']", original)))
.with_help("Fix the fragment or add the target id"));
                                    }
                                }
                            }
                        }
                    }
                }
            }

            findings
        })
        .collect()
}

fn check_orphan_pages(index: &SiteIndex) -> Vec<Finding> {
    // Collect all routes that are linked to from any page (parallel)
    let per_page_routes: Vec<HashSet<String>> = index
        .pages
        .par_iter()
        .chain(&index.redirect_pages)
        .map(|page| {
            let mut routes = HashSet::new();

            for href in &page.anchor_hrefs {
                if normalize::is_internal(href, index.base_url.as_deref()) && !href.starts_with('#')
                {
                    if let Some(resolved) =
                        normalize::resolve_href(href, &page.route, index.base_url.as_deref())
                    {
                        routes.insert(index.route_for(&resolved));
                    }
                }
            }
            routes
        })
        .collect();

    let mut linked_routes: HashSet<String> = HashSet::new();
    linked_routes.insert("/".to_string()); // Root is never orphan
    for routes in per_page_routes {
        linked_routes.extend(routes);
    }

    // Find pages that are never linked to
    index
        .pages
        .iter()
        .filter(|page| !linked_routes.contains(&page.route))
        .map(|page| {
            Finding::fail(
                "links/orphan-page",
                format!(
                    "Orphan page '{}' is not linked from any other page",
                    page.route
                ),
            )
            .with_severity(Severity::Medium)
            .at(Location::file(page.rel_path.clone()))
            .with_help("Add internal links to this page or remove it if unneeded")
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_redirects_and_ignored_targets_in_a_subdirectory() {
        let config = Config::from_json(r#"{
            "site":{"base_path":"/site","redirects":{"/site/old":"/site/next","/site/next":"/site/new","/site/bad":"/site/missing","/site/new":"/site/unused"}},
            "links":{"ignore":["/site/preview/**"]}
        }"#).unwrap();
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("index.html"),
            r#"<a href="old">ok</a><a href="bad">broken</a><a href="preview/sub/item">ignored</a>"#,
        )
        .unwrap();
        std::fs::write(dir.path().join("new.html"), "<h1>Final page</h1>").unwrap();
        let index = SiteIndex::build(dir.path(), &config, &[], &[]).unwrap();
        let findings = check_all(&index, &config);
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert!(findings[0].message.contains("/site/missing"));
    }
}
