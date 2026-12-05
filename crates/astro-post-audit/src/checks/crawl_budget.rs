use std::collections::{HashMap, HashSet};

use scraper::Selector;

use crate::config::Config;
use crate::discovery::SiteIndex;
use crate::normalize;
use crate::report::{Finding, Location, Severity};

/// Whether an internal href can point to a page with URL variants: not a non-HTTP scheme
/// (`mailto:`, `tel:`, …), not a fragment on the same page, and not a file such as
/// `/doc.pdf` or `/logo.svg`, which has no trailing-slash or `index.html` variant (#148).
fn is_page_link(href: &str) -> bool {
    let lower = href.trim().to_ascii_lowercase();
    if lower.starts_with('#')
        || ["mailto:", "tel:", "sms:", "javascript:", "data:", "blob:"]
            .iter()
            .any(|scheme| lower.starts_with(scheme))
    {
        return false;
    }
    let path = normalize::strip_fragment_and_query(&lower);
    let last = path.rsplit('/').next().unwrap_or("");
    match last.rsplit_once('.') {
        // A file extension starts with a letter and is short (`pdf`, `svg`, `woff2`);
        // `/release-1.2` stays a page.
        Some((stem, ext))
            if !stem.is_empty()
                && ext.len() <= 5
                && ext.starts_with(|c: char| c.is_ascii_alphabetic())
                && ext.chars().all(|c| c.is_ascii_alphanumeric()) =>
        {
            matches!(ext, "html" | "htm")
        }
        _ => true,
    }
}

pub fn check_all(index: &SiteIndex, config: &Config) -> Vec<Finding> {
    if !config.crawl_budget.enabled {
        return Vec::new();
    }

    let mut findings = Vec::new();
    let mut incoming_links: HashMap<String, usize> = HashMap::new();

    for page in &index.pages {
        let mut query_variant_count = 0usize;
        let mut non_canonical_variant_hrefs: HashSet<String> = HashSet::new();

        for href in &page.anchor_hrefs {
            if !normalize::is_internal(href, index.base_url.as_deref()) || !is_page_link(href) {
                continue;
            }
            if normalize::has_query_params(href) {
                query_variant_count += 1;
            }

            if let Some(resolved) =
                normalize::resolve_href(href, &page.route, index.base_url.as_deref())
            {
                let normalized = normalize::normalize_path(&resolved, &config.url_normalization);
                *incoming_links.entry(normalized.clone()).or_insert(0) += 1;
                if resolved != normalized {
                    non_canonical_variant_hrefs.insert(href.clone());
                }
            }
        }

        if query_variant_count > 0 {
            findings.push(
                Finding::review(
                    "crawl-budget/query-variants",
                    format!(
                    "Found {} internal links with query parameters (crawl budget dilution risk)",
                    query_variant_count
                ),
                )
                .with_severity(Severity::Medium)
                .at(Location::file(page.rel_path.clone()).with_selector("a[href*='?']"))
                .with_help("Use canonical internal URLs without tracking/query params"),
            );
        }

        if !non_canonical_variant_hrefs.is_empty() {
            findings.push(Finding::review("crawl-budget/non-canonical-link-variant", format!(
                    "Found {} internal links using non-canonical URL variants (trailing slash/index.html)",
                    non_canonical_variant_hrefs.len()
                ))
.with_severity(Severity::Medium)
.at(Location::file(page.rel_path.clone()).with_selector("a"))
.with_help("Link consistently to canonical URL variants only"));
        }

        let html = page.parse_html();
        check_meta_refresh_targets(page, &html, index, config, &mut findings);
    }

    let mut canonical_to_pages: HashMap<String, Vec<String>> = HashMap::new();
    for page in &index.pages {
        if let Some(canonical) = &page.canonical {
            canonical_to_pages
                .entry(canonical.clone())
                .or_default()
                .push(page.rel_path.clone());
        }
    }
    for (canonical, pages) in canonical_to_pages {
        if pages.len() > 1 {
            findings.push(Finding::review("crawl-budget/duplicate-cluster", format!(
                    "{} pages share canonical '{}', which can waste crawl budget",
                    pages.len(),
                    canonical
                ))
.with_severity(Severity::Medium)
.at(Location::file(pages.first().cloned().unwrap_or_default()).with_selector("link[rel='canonical']"))
.with_help("Consolidate duplicates or ensure only one canonical target page remains indexable"));
        }
    }

    if !index.sitemap_urls.is_empty() {
        for page in &index.pages {
            if !page.noindex {
                continue;
            }
            let Some(abs) = &page.absolute_url else {
                continue;
            };
            if index.sitemap_urls.contains_key(abs) {
                findings.push(
                    Finding::review(
                        "crawl-budget/noindex-in-sitemap",
                        "Noindex page appears in sitemap.xml",
                    )
                    .with_severity(Severity::Medium)
                    .at(Location::file(page.rel_path.clone()).with_selector("meta[name='robots']"))
                    .with_help(
                        "Remove noindex URLs from sitemap to avoid mixed indexability signals",
                    ),
                );
            }
        }
    }

    for page in &index.pages {
        if page.noindex {
            let incoming = incoming_links.get(&page.route).copied().unwrap_or(0);
            if incoming > 0 {
                findings.push(
                    Finding::review(
                        "crawl-budget/noindex-with-internal-demand",
                        format!("Noindex page receives {} internal links", incoming),
                    )
                    .with_severity(Severity::Low)
                    .at(Location::file(page.rel_path.clone()).with_selector("meta[name='robots']"))
                    .with_help(
                        "Consider de-linking or changing indexability to keep crawl paths focused",
                    ),
                );
            }
        }
    }

    findings
}

fn check_meta_refresh_targets(
    page: &crate::discovery::PageInfo,
    html: &scraper::Html,
    index: &SiteIndex,
    config: &Config,
    findings: &mut Vec<Finding>,
) {
    let sel = Selector::parse("meta[http-equiv='refresh'][content]").unwrap();
    for el in html.select(&sel) {
        let Some(content) = el.value().attr("content") else {
            continue;
        };
        let lower = content.to_lowercase();
        let Some(url_pos) = lower.find("url=") else {
            continue;
        };
        let target = content[(url_pos + 4)..]
            .trim()
            .trim_matches('\'')
            .trim_matches('"');
        if target.is_empty() {
            continue;
        }

        if let Some(resolved) =
            normalize::resolve_href(target, &page.route, index.base_url.as_deref())
        {
            let normalized = normalize::normalize_path(&resolved, &config.url_normalization);
            if !index.route_exists(&normalized) {
                findings.push(
                    Finding::review(
                        "crawl-budget/redirect-target-missing",
                        format!("Meta refresh target '{}' does not exist in dist", target),
                    )
                    .with_severity(Severity::Medium)
                    .at(Location::file(page.rel_path.clone())
                        .with_selector("meta[http-equiv='refresh']"))
                    .with_help("Point redirects to existing canonical targets"),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::is_page_link;

    #[test]
    fn page_links_and_others() {
        for href in [
            "/about/",
            "/about/index.html",
            "/about",
            "../post/",
            "/release-1.2",
            "/?q=1",
        ] {
            assert!(is_page_link(href), "{href}");
        }
        for href in [
            "mailto:info@example.com?subject=Hi",
            "tel:+491234",
            "javascript:void(0)",
            "#main",
            "/doc.pdf",
            "/vendor/diagram.SVG",
            "https://example.com/files/report.pdf?v=2",
            "/fonts/inter.woff2",
        ] {
            assert!(!is_page_link(href), "{href}");
        }
    }
}
