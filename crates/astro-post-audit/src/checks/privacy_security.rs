use std::collections::HashSet;

use scraper::Selector;
use sha2::{Digest, Sha256};
use url::Url;

use crate::config::Config;
use crate::discovery::SiteIndex;
use crate::report::{Finding, Location, Severity};

const TRACKER_DOMAINS: &[&str] = &[
    "google-analytics.com",
    "googletagmanager.com",
    "doubleclick.net",
    "facebook.net",
    "connect.facebook.net",
    "analytics.tiktok.com",
    "hotjar.com",
];

use std::sync::LazyLock;

/// Elements that make the browser request something on page load. Plain `<a href>` links
/// and `<link rel="canonical|alternate">` load nothing and are not counted (#152).
static RESOURCE_SEL: LazyLock<Selector> = LazyLock::new(|| {
    Selector::parse(
        "script[src], img[src], img[srcset], source[src], source[srcset], video[src], \
         video[poster], audio[src], track[src], iframe[src], embed[src], object[data], \
         input[type='image'][src], link[href]",
    )
    .expect("valid selector")
});

/// `rel` values of a `<link>` that fetch a resource or open a connection to its host.
const LOADING_LINK_RELS: &[&str] = &[
    "stylesheet",
    "preload",
    "modulepreload",
    "prefetch",
    "preconnect",
    "dns-prefetch",
    "icon",
    "apple-touch-icon",
    "mask-icon",
    "manifest",
];
static EXTERNAL_SCRIPT_SEL: LazyLock<Selector> = LazyLock::new(|| {
    Selector::parse("script[src^='http://'], script[src^='https://']").expect("valid selector")
});
static EXTERNAL_STYLE_SEL: LazyLock<Selector> = LazyLock::new(|| {
    Selector::parse(
        "link[rel='stylesheet'][href^='http://'], link[rel='stylesheet'][href^='https://']",
    )
    .expect("valid selector")
});
static META_CSP_SEL: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("meta[http-equiv]").expect("valid selector"));
static INLINE_SCRIPT_SEL: LazyLock<Selector> = LazyLock::new(|| {
    Selector::parse(
        "script:not([src]):not([type='application/ld+json']):not([type='application/json'])",
    )
    .expect("valid selector")
});

pub fn check_all(index: &SiteIndex, config: &Config) -> Vec<Finding> {
    let enabled = config.privacy_security.enabled;
    let gdpr = config.privacy_security.gdpr;
    if !enabled && !gdpr {
        return Vec::new();
    }

    let mut findings = Vec::new();

    for page in &index.pages {
        let html = page.parse_html();

        if gdpr {
            check_gdpr(page, &html, index, &mut findings);
        }

        if !enabled {
            continue;
        }

        let mut third_party_domains: HashSet<String> = HashSet::new();

        for el in html.select(&RESOURCE_SEL) {
            for value in resource_urls(el.value()) {
                let Some(host) = host_from_url(value) else {
                    continue;
                };
                if is_third_party_host(&host, index.base_url.as_deref()) {
                    third_party_domains.insert(host);
                }
            }
        }

        if !third_party_domains.is_empty() {
            findings.push(
                Finding::review(
                    "privacy-security/third-party-domains",
                    format!(
                        "Page loads resources from {} third-party domain(s): {}",
                        third_party_domains.len(),
                        join_limited(&third_party_domains, 4)
                    ),
                )
                .with_severity(Severity::Low)
                .at(Location::file(page.rel_path.clone()).with_selector("head, body"))
                .with_help("Review third-party dependencies for privacy and security impact"),
            );
        }

        for el in html.select(&EXTERNAL_SCRIPT_SEL) {
            if el.value().attr("integrity").is_none() {
                let src = el.value().attr("src").unwrap_or("");
                findings.push(
                    Finding::review(
                        "privacy-security/missing-sri-script",
                        format!("External script '{}' has no SRI integrity attribute", src),
                    )
                    .with_severity(Severity::Medium)
                    .at(Location::file(page.rel_path.clone())
                        .with_selector(format!("script[src='{}']", src)))
                    .with_help("Add integrity + crossorigin for external scripts where possible"),
                );
            }
        }
        for el in html.select(&EXTERNAL_STYLE_SEL) {
            if el.value().attr("integrity").is_none() {
                let href = el.value().attr("href").unwrap_or("");
                findings.push(
                    Finding::review(
                        "privacy-security/missing-sri-stylesheet",
                        format!(
                            "External stylesheet '{}' has no SRI integrity attribute",
                            href
                        ),
                    )
                    .with_severity(Severity::Medium)
                    .at(Location::file(page.rel_path.clone())
                        .with_selector(format!("link[rel='stylesheet'][href='{}']", href)))
                    .with_help(
                        "Add integrity + crossorigin for external stylesheets where possible",
                    ),
                );
            }
        }

        // A meta CSP that lists the hash of an inline script allows exactly that script (#146).
        let allowed_hashes = meta_csp_script_hashes(&html);
        let inline_script_count = html
            .select(&INLINE_SCRIPT_SEL)
            .filter(|el| {
                !allowed_hashes.contains(&script_hash_sources(&el.text().collect::<String>()))
            })
            .count();
        if inline_script_count > 0 {
            findings.push(
                Finding::review(
                    "privacy-security/csp-readiness-inline-script",
                    format!(
                        "Found {} inline script(s), which weakens strict CSP readiness",
                        inline_script_count
                    ),
                )
                .with_severity(Severity::Medium)
                .at(Location::file(page.rel_path.clone()).with_selector("script"))
                .with_help("Move inline scripts to external files or use CSP nonces/hashes"),
            );
        }

        let tracker_present = third_party_domains.iter().any(|d| {
            TRACKER_DOMAINS
                .iter()
                .any(|t| d == t || d.ends_with(&format!(".{}", t)))
        });
        if tracker_present && !has_consent_indicator(&html) {
            findings.push(
                Finding::review(
                    "privacy-security/missing-consent-indicator",
                    "Tracking-related third-party domains detected without consent/CMP indicator",
                )
                .with_severity(Severity::Medium)
                .at(Location::file(page.rel_path.clone()).with_selector("body"))
                .with_help("Ensure tracking scripts are gated behind a consent mechanism"),
            );
        }
    }

    findings
}

/// Public CDN hosts whose use leaks visitor IPs to third parties (GDPR-relevant).
const CDN_HOSTS: &[&str] = &[
    "unpkg.com",
    "cdn.jsdelivr.net",
    "jsdelivr.net",
    "cdnjs.cloudflare.com",
    "code.jquery.com",
    "stackpath.bootstrapcdn.com",
    "maxcdn.bootstrapcdn.com",
];

/// GDPR/DSGVO checks: detect third-party transfers that send visitor IPs abroad
/// without consent (Google Fonts, YouTube, Google Maps, public CDNs, external images).
fn check_gdpr(
    page: &crate::discovery::PageInfo,
    html: &scraper::Html,
    index: &SiteIndex,
    findings: &mut Vec<Finding>,
) {
    let url_sel = Selector::parse("[src], [href]").unwrap();
    let iframe_sel = Selector::parse("iframe[src]").unwrap();

    let mut push = |rule: &str, selector: String, message: String, help: &str| {
        findings.push(
            Finding::review(rule, message)
                .with_severity(Severity::Medium)
                .at(Location::file(page.rel_path.clone()).with_selector(selector))
                .with_help(help),
        );
    };

    // 1. Google Fonts + 4. CDNs + 5. external images: scan all resource URLs once.
    let mut google_fonts = false;
    let mut cdn_hosts: HashSet<String> = HashSet::new();
    let mut external_image_hosts: HashSet<String> = HashSet::new();

    for el in html.select(&url_sel) {
        let value = el
            .value()
            .attr("src")
            .or_else(|| el.value().attr("href"))
            .unwrap_or("");
        let Some(host) = host_from_url(value) else {
            continue;
        };

        if host == "fonts.googleapis.com" || host == "fonts.gstatic.com" {
            google_fonts = true;
        }
        if CDN_HOSTS
            .iter()
            .any(|c| host == *c || host.ends_with(&format!(".{c}")))
        {
            cdn_hosts.insert(host.clone());
        }
        if el.value().name() == "img" && is_third_party_host(&host, index.base_url.as_deref()) {
            external_image_hosts.insert(host);
        }
    }

    if google_fonts {
        push(
            "privacy-security/google-fonts-external",
            "link[href*='fonts.googleapis.com']".into(),
            "Page loads fonts from Google servers (fonts.googleapis.com/gstatic.com)".into(),
            "Self-host your fonts using `@fontsource` to prevent external requests to Google servers.",
        );
    }
    if !cdn_hosts.is_empty() {
        push(
            "privacy-security/cdn-resources",
            "script[src], link[href]".into(),
            format!(
                "Page loads resources from public CDN(s): {}",
                join_limited(&cdn_hosts, 4)
            ),
            "Install the package via npm and bundle it locally using Astro/Vite instead of using a public CDN.",
        );
    }
    if !external_image_hosts.is_empty() {
        push(
            "privacy-security/external-images",
            "img[src]".into(),
            format!(
                "Page embeds images from external domain(s): {}",
                join_limited(&external_image_hosts, 4)
            ),
            "Downloading images from external servers transfers user IPs. Download the image and host it locally in `src/assets/`.",
        );
    }

    // 2. YouTube embeds + 3. Google Maps embeds.
    let mut youtube = false;
    let mut maps = false;
    for el in html.select(&iframe_sel) {
        let Some(src) = el.value().attr("src") else {
            continue;
        };
        let Some(host) = host_from_url(src) else {
            continue;
        };
        if (host == "youtube.com" || host == "www.youtube.com") && !youtube {
            youtube = true;
        }
        let is_maps = host == "maps.google.com"
            || host == "maps.googleapis.com"
            || (host.ends_with(".google.com") && src.contains("/maps"))
            || (host == "google.com" && src.contains("/maps"));
        if is_maps {
            maps = true;
        }
    }

    if youtube {
        push(
            "privacy-security/youtube-direct-embed",
            "iframe[src*='youtube.com']".into(),
            "YouTube iframe uses youtube.com instead of the privacy-enhanced domain".into(),
            "Use youtube-nocookie.com or implement a consent wrapper/lazy-loading placeholder for video embeds.",
        );
    }
    if maps {
        push(
            "privacy-security/google-maps-embed",
            "iframe[src*='google.com/maps']".into(),
            "Page embeds Google Maps directly via iframe".into(),
            "Direct Google Maps embeds transfer IP addresses to Google without consent. Use a static preview image or gate it behind a cookie banner.",
        );
    }
}

/// URLs an element loads: `src`, `poster`, `data`, every `srcset` candidate, and the `href`
/// of a `<link>` whose `rel` fetches something.
fn resource_urls(el: &scraper::node::Element) -> Vec<&str> {
    if el.name() == "link" {
        let rel = el.attr("rel").unwrap_or("").to_ascii_lowercase();
        let loads = rel
            .split_ascii_whitespace()
            .any(|token| LOADING_LINK_RELS.contains(&token));
        return if loads {
            el.attr("href").into_iter().collect()
        } else {
            Vec::new()
        };
    }
    let mut urls: Vec<&str> = ["src", "poster", "data"]
        .iter()
        .filter_map(|attr| el.attr(attr))
        .collect();
    if let Some(srcset) = el.attr("srcset") {
        urls.extend(
            srcset
                .split(',')
                .filter_map(|candidate| candidate.split_ascii_whitespace().next()),
        );
    }
    urls
}

fn host_from_url(value: &str) -> Option<String> {
    Url::parse(value)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.to_lowercase()))
}

fn is_third_party_host(host: &str, base_url: Option<&str>) -> bool {
    let Some(base_url) = base_url else {
        return true;
    };
    let Ok(base) = Url::parse(base_url) else {
        return true;
    };
    let Some(base_host) = base.host_str() else {
        return true;
    };
    host != base_host && !host.ends_with(&format!(".{}", base_host))
}

/// Known CMP (Consent Management Platform) indicators.
/// Each pattern must be specific enough to avoid false positives on unrelated
/// content (e.g. a `.cookie-recipe` class on a food blog).
const CONSENT_ID_CLASS_PATTERNS: &[&str] = &[
    "cookie-consent",
    "cookie-banner",
    "cookie-notice",
    "cookie-policy",
    "cookie-popup",
    "cookie-modal",
    "cookie-bar",
    "cookieconsent",
    "cookiebanner",
    "cookienotice",
    "consent-banner",
    "consent-modal",
    "consent-popup",
    "consent-notice",
    "consent-manager",
    "gdpr",
    "cmp-container",
    "cc-banner",
    "cc-window",
];

/// The `'sha256-…'`, `'sha384-…'` and `'sha512-…'` sources of the `script-src` directive of every
/// `<meta http-equiv="content-security-policy">` (`default-src` when there is no `script-src`).
fn meta_csp_script_hashes(html: &scraper::Html) -> HashSet<String> {
    let mut hashes = HashSet::new();
    for meta in html.select(&META_CSP_SEL) {
        let value = meta.value();
        if !value
            .attr("http-equiv")
            .is_some_and(|h| h.eq_ignore_ascii_case("content-security-policy"))
        {
            continue;
        }
        let policy = value.attr("content").unwrap_or("");
        let directive = |name: &str| {
            policy.split(';').map(str::trim).find(|d| {
                d.split_whitespace()
                    .next()
                    .is_some_and(|n| n.eq_ignore_ascii_case(name))
            })
        };
        let Some(directive) = directive("script-src").or_else(|| directive("default-src")) else {
            continue;
        };
        for source in directive.split_whitespace().skip(1) {
            let source = source.trim_matches('\'');
            if ["sha256-", "sha384-", "sha512-"]
                .iter()
                .any(|p| source.len() > p.len() && source.starts_with(p))
            {
                hashes.insert(source.to_string());
            }
        }
    }
    hashes
}

/// The CSP hash source of an inline script's exact text, in the form the CSP lists it.
/// Only SHA-256 is computed here; the other algorithms are listed but never match.
fn script_hash_sources(text: &str) -> String {
    format!("sha256-{}", base64_encode(&Sha256::digest(text.as_bytes())))
}

fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(TABLE[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn has_consent_indicator(html: &scraper::Html) -> bool {
    let Ok(sel) = Selector::parse(
        "[data-consent], [data-cookie-consent], [data-cookieconsent], script[src], script[type]",
    ) else {
        return false;
    };

    // Check data-attributes and script elements
    if html.select(&sel).any(|el| {
        // data-consent / data-cookie-consent attributes are strong signals by themselves
        if el.value().attr("data-consent").is_some()
            || el.value().attr("data-cookie-consent").is_some()
            || el.value().attr("data-cookieconsent").is_some()
        {
            return true;
        }
        let src = el.value().attr("src").unwrap_or("").to_lowercase();
        let typ = el.value().attr("type").unwrap_or("").to_lowercase();
        src.contains("onetrust")
            || src.contains("cookiebot")
            || src.contains("consentmanager")
            || src.contains("cookie-consent")
            || src.contains("cookieconsent")
            || typ.contains("consent")
    }) {
        return true;
    }

    // Check id/class with specific CMP-related patterns (not bare "cookie")
    let Ok(id_class_sel) = Selector::parse("[id], [class]") else {
        return false;
    };
    html.select(&id_class_sel).any(|el| {
        let id = el.value().attr("id").unwrap_or("").to_lowercase();
        let class = el.value().attr("class").unwrap_or("").to_lowercase();
        CONSENT_ID_CLASS_PATTERNS
            .iter()
            .any(|pattern| id.contains(pattern) || class.contains(pattern))
    })
}

fn join_limited(values: &HashSet<String>, max: usize) -> String {
    let mut vec: Vec<&str> = values.iter().map(|s| s.as_str()).collect();
    vec.sort_unstable();
    if vec.len() <= max {
        vec.join(", ")
    } else {
        format!("{}, ...", vec[..max].join(", "))
    }
}
