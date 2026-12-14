use std::collections::HashMap;
use std::collections::HashSet;
use std::time::Duration;

use rayon::prelude::*;

use crate::config::Config;
use crate::discovery::SiteIndex;
use crate::normalize;
use crate::report::{Finding, Location, Severity};

/// Collect all unique external URLs across all pages, then check them via HEAD requests.
pub fn check_all(index: &SiteIndex, config: &Config) -> Vec<Finding> {
    if !config.external_links.enabled {
        return Vec::new();
    }

    let timeout = Duration::from_millis(config.external_links.timeout_ms);
    // Phase 1: Collect all external URLs and which pages reference them
    let mut url_to_pages: HashMap<String, HashSet<(String, String)>> = HashMap::new();
    let ignore =
        super::links::ignore_patterns(&config.links.ignore).expect("validated links.ignore");
    let images = config
        .external_links
        .check_images
        .then(|| scraper::Selector::parse("img, source[srcset]").unwrap());
    for page in &index.pages {
        let mut collect = |raw: &str, selector: &str| {
            let Ok(target) = super::links::configured_target(raw, &page.route, index, config)
            else {
                return;
            };
            let href = target.trim();
            let protocol_relative;
            let href = if href.starts_with("//") {
                let scheme = index
                    .base_url
                    .as_deref()
                    .and_then(|url| url.split_once(':'))
                    .map_or("https", |(s, _)| s);
                protocol_relative = format!("{scheme}:{href}");
                &protocol_relative
            } else {
                href
            };
            if !(href.starts_with("https://") || href.starts_with("http://"))
                || normalize::is_internal(href, index.base_url.as_deref())
                || super::links::ignored(&ignore, raw, &page.route, index)
                || ignore.is_match(href)
            {
                return;
            }
            let check_url = href.split('#').next().unwrap_or(href);
            if let Ok(parsed) = url::Url::parse(check_url) {
                if let Some(host) = parsed.host_str() {
                    let matches = |d: &String| host == d || host.ends_with(&format!(".{d}"));
                    if (!config.external_links.allow_domains.is_empty()
                        && !config.external_links.allow_domains.iter().any(matches))
                        || config.external_links.block_domains.iter().any(matches)
                    {
                        return;
                    }
                }
            }
            url_to_pages
                .entry(check_url.to_owned())
                .or_default()
                .insert((page.rel_path.clone(), selector.to_owned()));
        };
        for href in &page.anchor_hrefs {
            collect(href, &format!("a[href='{href}']"));
        }
        if let Some(images) = &images {
            for el in page.parse_html().select(images) {
                let tag = el.value().name();
                if tag == "img" {
                    if let Some(src) = el.attr("src") {
                        collect(src, &format!("img[src='{src}']"));
                    }
                }
                if let Some(value) = el.attr("srcset") {
                    for src in super::assets::srcset_urls(value) {
                        collect(src, &format!("{tag}[srcset]"));
                    }
                }
            }
        }
    }

    if url_to_pages.is_empty() {
        return Vec::new();
    }

    // Phase 2: Check URLs in parallel (bounded by max_concurrent via rayon thread pool)
    let agent = ureq::config::Config::builder()
        .timeout_global(Some(timeout))
        .http_status_as_error(false)
        .build()
        .new_agent();

    // Use a custom thread pool to limit concurrency
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(config.external_links.max_concurrent)
        .build();

    let execute = || {
        url_to_pages
            .par_iter()
            .flat_map(|(url, pages)| {
                let Some((status, message)) = check_url(&agent, url) else {
                    return Vec::new();
                };
                let schwere = if config.external_links.fail_on_broken {
                    Severity::High
                } else {
                    Severity::Medium
                };

                pages
                    .iter()
                    .map(|(page, selector)| {
                        Finding::fail(
                            "external-links/broken",
                            format!("{} (status: {})", message, status),
                        )
                        .with_severity(schwere)
                        .at(Location::file(page.clone()).with_selector(selector.clone()))
                        .with_help("Fix or remove this broken external link")
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    };

    if let Ok(p) = pool {
        p.install(execute)
    } else {
        execute()
    }
}

/// Check a single URL. Returns Some((status_code, message)) if broken, None if OK.
fn check_url(agent: &ureq::Agent, url: &str) -> Option<(String, String)> {
    let request = || {
        let response = agent.head(url).call()?;
        if should_retry_with_get(response.status().as_u16()) {
            return agent.get(url).call().map(|r| r.status().as_u16());
        }
        Ok(response.status().as_u16())
    };
    match retry_transient(request, std::thread::sleep) {
        Ok(status) if status >= 400 => Some((
            status.to_string(),
            format!("External link '{url}' returned HTTP {status}"),
        )),
        Ok(_) => None,
        Err(e) => Some((
            "timeout/error".into(),
            format!("External link '{url}' failed: {e}"),
        )),
    }
}

fn retry_transient<T>(
    mut request: impl FnMut() -> Result<T, ureq::Error>,
    sleep: impl Fn(Duration),
) -> Result<T, ureq::Error> {
    for delay_ms in [500, 1000] {
        match request() {
            Err(ureq::Error::Timeout(_)) => (),
            Err(ureq::Error::Io(e))
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::ConnectionReset | std::io::ErrorKind::TimedOut
                ) =>
            {
                ()
            }
            result => return result,
        }
        sleep(Duration::from_millis(delay_ms));
    }
    request()
}

fn should_retry_with_get(status_code: u16) -> bool {
    matches!(status_code, 403 | 405 | 429)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retries_resets_but_returns_permanent_results_immediately() {
        let mut calls = 0;
        let result = retry_transient(
            || {
                calls += 1;
                if calls == 1 {
                    Err(ureq::Error::Io(std::io::ErrorKind::ConnectionReset.into()))
                } else {
                    Ok(404)
                }
            },
            |_| {},
        );
        assert_eq!(result.unwrap(), 404);
        assert_eq!(calls, 2);
        let mut calls = 0;
        let result: Result<(), _> = retry_transient(
            || {
                calls += 1;
                Err(ureq::Error::Io(std::io::ErrorKind::TimedOut.into()))
            },
            |_| {},
        );
        assert!(result.is_err());
        assert_eq!(calls, 3);
    }

    #[test]
    fn retry_with_get_for_head_blocker_statuses() {
        assert!(should_retry_with_get(403));
        assert!(should_retry_with_get(405));
        assert!(should_retry_with_get(429));
        assert!(!should_retry_with_get(404));
        assert!(!should_retry_with_get(500));
    }
}
