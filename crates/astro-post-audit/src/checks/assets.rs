use rayon::prelude::*;
use scraper::Selector;
use std::path::Path;

use crate::config::Config;
use crate::discovery::SiteIndex;
use crate::report::{Finding, Location, Severity};

pub fn check_all(index: &SiteIndex, config: &Config) -> Vec<Finding> {
    let mut findings = Vec::new();

    if config.assets.check_broken_assets {
        findings.extend(check_broken_assets(index, config));
    }

    // With `images.check_missing_dimensions` on, `images/missing-dimensions` reports the
    // same element; one finding is enough.
    if config.assets.check_image_dimensions && !config.images.check_missing_dimensions {
        findings.extend(check_image_dimensions(index));
    }

    if config.assets.require_hashed_filenames {
        findings.extend(check_hashed_filenames(index, config));
    }

    if config.assets.max_image_size_kb.is_some()
        || config.assets.max_js_size_kb.is_some()
        || config.assets.max_css_size_kb.is_some()
    {
        findings.extend(check_asset_sizes(index, config));
    }

    findings
}

fn check_broken_assets(index: &SiteIndex, config: &Config) -> Vec<Finding> {
    let ignore =
        super::links::ignore_patterns(&config.links.ignore).expect("validated links.ignore");
    let img_sel = Selector::parse("img[src]").unwrap();
    let script_sel = Selector::parse("script[src]").unwrap();
    let link_sel = Selector::parse("link[rel='stylesheet'][href]").unwrap();
    let srcset_sel = Selector::parse("[srcset]").unwrap();

    index
        .pages
        .par_iter()
        .flat_map(|page| {
            let mut findings = Vec::new();
            let html = page.parse_html();

            let mut check = |src: &str, selector: &str| {
                if !should_check_asset(src)
                    || super::links::ignored(&ignore, src, &page.route, index)
                {
                    return;
                }
                match super::links::configured_target(src, &page.route, index, config) {
                    Ok(target)
                        if should_check_asset(&target)
                            && !super::links::ignored(&ignore, &target, &page.route, index) =>
                    {
                        check_asset_exists(index, &target, &page.rel_path, selector, &mut findings);
                    }
                    Err(super::links::NoTarget::Loop) => findings.push(
                        Finding::fail("assets/broken", format!("Redirect loop for '{src}'"))
                            .with_severity(Severity::High)
                            .at(Location::file(page.rel_path.clone()).with_selector(selector)),
                    ),
                    _ => {}
                }
            };
            for (selector, attr, hint) in [
                (&img_sel, "src", "img[src]"),
                (&script_sel, "src", "script[src]"),
                (&link_sel, "href", "link[href]"),
            ] {
                for el in html.select(selector) {
                    check(el.attr(attr).unwrap(), hint);
                }
            }
            for el in html.select(&srcset_sel) {
                for src in srcset_urls(el.attr("srcset").unwrap()) {
                    check(src, "srcset");
                }
            }

            findings
        })
        .collect()
}

/// Check img width/height for CLS.
fn check_image_dimensions(index: &SiteIndex) -> Vec<Finding> {
    let img_sel = Selector::parse("img").unwrap();

    index
        .pages
        .par_iter()
        .flat_map(|page| {
            let mut findings = Vec::new();
            let html = page.parse_html();
            for el in html
                .select(&img_sel)
                .filter(|el| !super::images::in_template(el))
            {
                if el.attr("width").is_none() || el.attr("height").is_none() {
                    let src = el.attr("src").unwrap_or("(unknown)");
                    findings.push(
                        Finding::fail(
                            "assets/img-dimensions",
                            format!("Image missing width/height attributes: src='{}'", src),
                        )
                        .with_severity(Severity::Medium)
                        .at(Location::file(page.rel_path.clone())
                            .with_selector(format!("img[src='{}']", src)))
                        .with_help("Use <Image>/<Picture> from `astro:assets` (sets width/height automatically) or add explicit width and height attributes to prevent layout shift (CLS)"),
                    );
                }
            }
            findings
        })
        .collect()
}

/// Candidate URLs may contain commas (data URLs and CDN transformation paths).
pub(crate) fn srcset_urls(mut input: &str) -> impl Iterator<Item = &str> {
    std::iter::from_fn(move || {
        input = input.trim_start_matches(|c: char| c == ',' || c.is_ascii_whitespace());
        if input.is_empty() {
            return None;
        }
        let end = input
            .find(|c: char| c.is_ascii_whitespace())
            .unwrap_or(input.len());
        let (token, rest) = input.split_at(end);
        input = if token.ends_with(',') {
            rest
        } else {
            rest.split_once(',').map_or("", |(_, tail)| tail)
        };
        Some(token.trim_end_matches(','))
    })
}

fn should_check_asset(src: &str) -> bool {
    // Skip external URLs, data URIs, protocol-relative
    !src.starts_with("http://")
        && !src.starts_with("https://")
        && !src.starts_with("//")
        && !src.starts_with("data:")
}

fn check_asset_exists(
    index: &SiteIndex,
    src: &str,
    page_file: &str,
    selector_hint: &str,
    findings: &mut Vec<Finding>,
) {
    let clean = src.split('?').next().unwrap_or(src);
    let clean = clean.split('#').next().unwrap_or(clean);
    // A root-relative path outside the Astro `base` is not served by this build.
    let asset_path = if clean.starts_with('/') {
        index.dist_path_for(clean)
    } else {
        // Relative to page directory
        let page_dir = Path::new(page_file).parent().unwrap_or(Path::new(""));
        Some(
            index
                .dist_path
                .join(page_dir)
                .join(&*crate::normalize::decode_path(clean)),
        )
    };

    if !asset_path.is_some_and(|path| path.exists()) {
        findings.push(
            Finding::fail(
                "assets/broken",
                format!("Broken asset reference: '{}'", src),
            )
            .with_severity(Severity::High)
            .at(Location::file(page_file.to_string())
                .with_selector(format!("{}='{}'", selector_hint, src)))
            .with_help("Fix the path or add the missing asset file"),
        );
    }
}

/// Check that referenced assets (JS, CSS) use hashed filenames for cache busting.
/// A hashed filename contains a segment of 8+ hex/alphanumeric chars before the extension,
/// e.g. `main.a1b2c3d4.js` or `style-DfQ4EE2a.css`.
fn check_hashed_filenames(index: &SiteIndex, _config: &Config) -> Vec<Finding> {
    let script_sel = Selector::parse("script[src]").unwrap();
    let link_sel = Selector::parse("link[rel='stylesheet'][href]").unwrap();

    index
        .pages
        .par_iter()
        .flat_map(|page| {
            let mut findings = Vec::new();
            let html = page.parse_html();

            // Check script[src] and link[rel=stylesheet][href]
            for el in html.select(&script_sel) {
                if let Some(src) = el.value().attr("src") {
                    if should_check_asset(src) && !has_hash_in_filename(src) {
                        findings.push(Finding::fail("assets/unhashed-filename", format!(
                                "Script '{}' does not use a hashed filename",
                                src
                            ))
.with_severity(Severity::Medium)
.at(Location::file(page.rel_path.clone()).with_selector(format!("script[src='{}']", src)))
.with_help("Use content hashing in filenames for cache busting (e.g. main.a1b2c3.js)"));
                    }
                }
            }

            for el in html.select(&link_sel) {
                if let Some(href) = el.value().attr("href") {
                    if should_check_asset(href) && !has_hash_in_filename(href) {
                        findings.push(Finding::fail("assets/unhashed-filename", format!(
                                "Stylesheet '{}' does not use a hashed filename",
                                href
                            ))
.with_severity(Severity::Medium)
.at(Location::file(page.rel_path.clone()).with_selector(format!("link[href='{}']", href)))
.with_help("Use content hashing in filenames for cache busting (e.g. style.a1b2c3.css)"));
                    }
                }
            }

            findings
        })
        .collect()
}

/// Check if a filename contains a hash segment before the extension (see [`looks_like_hash`]).
/// Matches patterns like: `main.a1b2c3d4.js`, `style-DfQ4EE2a.css`, `chunk.abc12345.mjs`, and
/// not plain words such as `helpdesk.webp` or `rostock-stadthafen.webp`.
/// Astro emits hashed bundles under `/_astro/` — recognize that prefix as already hashed.
pub(crate) fn has_hash_in_filename(path: &str) -> bool {
    let clean = path.split('?').next().unwrap_or(path);
    let clean = clean.split('#').next().unwrap_or(clean);
    if clean.contains("/_astro/") {
        return true;
    }
    let filename = clean.rsplit('/').next().unwrap_or(clean);

    // Split by '.' and check if any segment (except the last/extension) looks like a hash
    let parts: Vec<&str> = filename.split('.').collect();
    if parts.len() >= 3 {
        // Check segments between first and last (extension)
        for segment in &parts[1..parts.len() - 1] {
            if looks_like_hash(segment) {
                return true;
            }
        }
    }

    // Also check for hash in hyphenated segments: `chunk-abc12345.js`
    let stem = if parts.len() >= 2 {
        parts[..parts.len() - 1].join(".")
    } else {
        filename.to_string()
    };
    for segment in stem.split('-') {
        if looks_like_hash(segment) {
            return true;
        }
    }

    false
}

/// A content hash: 8+ ASCII alphanumerics with a digit or an uppercase letter after the first
/// character, as in Vite's `DfQ4EE2a` or a hex `a1b2c3d4`. Plain words (`helpdesk`,
/// `stadthafen`, `Dashboard`, `SCREENSHOT`) have neither and do not count.
fn looks_like_hash(segment: &str) -> bool {
    if segment.len() < 8 || !segment.chars().all(|c| c.is_ascii_alphanumeric()) {
        return false;
    }
    let has_digit = segment.chars().any(|c| c.is_ascii_digit());
    let has_lower = segment.chars().any(|c| c.is_ascii_lowercase());
    let inner_upper = segment.chars().skip(1).any(|c| c.is_ascii_uppercase());
    has_digit || (has_lower && inner_upper)
}

fn check_asset_sizes(index: &SiteIndex, config: &Config) -> Vec<Finding> {
    use walkdir::WalkDir;

    let mut findings = Vec::new();

    for entry in WalkDir::new(&index.dist_path)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
    {
        let path = entry.path();
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        let size_kb = entry.metadata().map(|m| m.len() / 1024).unwrap_or(0);
        let rel = path
            .strip_prefix(&index.dist_path)
            .unwrap_or(path)
            .to_string_lossy()
            .to_string();

        match ext.to_lowercase().as_str() {
            "jpg" | "jpeg" | "png" | "gif" | "webp" | "avif" | "svg" => {
                if let Some(max) = config.assets.max_image_size_kb {
                    if size_kb > max {
                        findings.push(Finding::fail("assets/large-image", format!("Image is {}KB (max: {}KB)", size_kb, max))
.with_severity(Severity::Medium)
.at(Location::file(rel))
.with_help("Use <Image> or <Picture> from `astro:assets` for automatic compression and modern formats (AVIF/WebP)"));
                    }
                }
            }
            "js" | "mjs" => {
                if let Some(max) = config.assets.max_js_size_kb {
                    if size_kb > max {
                        findings.push(
                            Finding::fail(
                                "assets/large-js",
                                format!("JavaScript file is {}KB (max: {}KB)", size_kb, max),
                            )
                            .with_severity(Severity::Medium)
                            .at(Location::file(rel))
                            .with_help(
                                "Consider code splitting or tree-shaking to reduce bundle size",
                            ),
                        );
                    }
                }
            }
            "css" => {
                if let Some(max) = config.assets.max_css_size_kb {
                    if size_kb > max {
                        findings.push(
                            Finding::fail(
                                "assets/large-css",
                                format!("CSS file is {}KB (max: {}KB)", size_kb, max),
                            )
                            .with_severity(Severity::Medium)
                            .at(Location::file(rel))
                            .with_help("Consider splitting CSS or removing unused styles"),
                        );
                    }
                }
            }
            _ => {}
        }
    }

    findings
}

#[cfg(test)]
mod tests {
    use super::has_hash_in_filename;

    #[test]
    fn hashed_file_names() {
        assert!(has_hash_in_filename("/assets/main.a1b2c3d4.js"));
        assert!(has_hash_in_filename("/assets/style-DfQ4EE2a.css"));
        assert!(has_hash_in_filename("/assets/chunk.abc12345.mjs"));
        assert!(has_hash_in_filename("/_astro/anything.css"));
    }

    #[test]
    fn plain_words_are_not_hashes() {
        // #141: ordinary words of 8+ letters were taken for content hashes.
        assert!(!has_hash_in_filename("/screenshots/helpdesk.webp"));
        assert!(!has_hash_in_filename("/profil/rostock-stadthafen.webp"));
        assert!(!has_hash_in_filename(
            "/charts/e-commerce/plattformwahl.css"
        ));
        assert!(!has_hash_in_filename(
            "/charts/x/verweigerung-faehigkeit.css"
        ));
        assert!(!has_hash_in_filename("/img/Dashboard.png"));
        assert!(!has_hash_in_filename("/img/SCREENSHOT.png"));
    }
}
