use rayon::prelude::*;
use scraper::Selector;
use std::collections::HashSet;
use std::sync::LazyLock;

use crate::config::Config;
use crate::discovery::SiteIndex;
use crate::report::{Finding, Location, Severity};

static TRANSITION_NAME_SEL: LazyLock<Selector> = LazyLock::new(|| {
    Selector::parse("[transition\\:name], [data-astro-transition-name]").expect("valid selector")
});

pub fn check_all(index: &SiteIndex, config: &Config) -> Vec<Finding> {
    if !config.view_transitions.enabled {
        return Vec::new();
    }

    index
        .pages
        .par_iter()
        .flat_map(|page| {
            let mut findings = Vec::new();
            let html = page.parse_html();

            // 1. Check for duplicate transition:name attributes on the same page
            if config.view_transitions.check_duplicate_names {
                let mut seen_names = HashSet::new();
                for el in html.select(&TRANSITION_NAME_SEL) {
                    let name_val = el
                        .value()
                        .attr("transition:name")
                        .or_else(|| el.value().attr("data-astro-transition-name"))
                        .unwrap_or("");
                    if !name_val.is_empty() && !seen_names.insert(name_val.to_string()) {
                        findings.push(Finding::fail("view-transitions/duplicate-name", format!("Duplicate transition:name '{}' on page — View Transitions require unique names per page", name_val))
.with_severity(Severity::High)
.at(Location::file(page.rel_path.clone()).with_selector(format!("[transition:name='{}']", name_val)))
.with_help("Ensure transition:name values are unique across all elements on the same page."));
                    }
                }
            }

            // No check for `data-astro-reload` on external links: Astro's ClientRouter
            // never intercepts cross-origin navigation (`location.origin !== to.origin`
            // falls back to a full page load), so the attribute changes nothing there.

            findings
        })
        .collect()
}
