use rayon::prelude::*;
use regex::Regex;
use scraper::{Html, Selector};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use crate::config::Config;
use crate::discovery::SiteIndex;
use crate::report::{Finding, Location, Severity};

const SCOPE_ATTR: &str = "data-astro-transition-scope";

static STYLE_SEL: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("style").expect("valid selector"));
static SCOPED_SEL: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("[data-astro-transition-scope]").expect("valid selector"));
static SCOPE_RULE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"\[data-astro-transition-scope="?([^"\]]+)"?\]\s*\{\s*view-transition-name:\s*([^;}]+)"#,
    )
    .expect("valid regex")
});

pub fn check_all(index: &SiteIndex, config: &Config) -> Vec<Finding> {
    if !config.view_transitions.enabled || !config.view_transitions.check_duplicate_names {
        return Vec::new();
    }

    // No check for `data-astro-reload` on external links: Astro's ClientRouter
    // never intercepts cross-origin navigation (`location.origin !== to.origin`
    // falls back to a full page load), so the attribute changes nothing there.
    index
        .pages
        .par_iter()
        .flat_map(|page| {
            let html = page.parse_html();
            let names = transition_names(&html);
            let mut seen = HashSet::new();
            html.select(&SCOPED_SEL)
                .filter_map(|el| {
                    let scope = el.attr(SCOPE_ATTR)?;
                    let name = names.get(scope)?;
                    (!seen.insert(name)).then(|| {
                        Finding::fail("view-transitions/duplicate-name", format!("Duplicate transition:name '{name}' on page — View Transitions require unique names per page"))
                            .with_severity(Severity::High)
                            .at(Location::file(page.rel_path.clone()).with_selector(format!("[{SCOPE_ATTR}='{scope}']")))
                            .with_help("Ensure transition:name values are unique across all elements on the same page.")
                    })
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Astro compiles `transition:name` to a scope attribute on the element and a style rule
/// that gives this scope its `view-transition-name`.
fn transition_names(html: &Html) -> HashMap<String, String> {
    html.select(&STYLE_SEL)
        .flat_map(|style| {
            let css: String = style.text().collect();
            SCOPE_RULE
                .captures_iter(&css)
                .map(|c| (c[1].to_string(), c[2].trim().to_string()))
                .collect::<Vec<_>>()
        })
        .collect()
}
