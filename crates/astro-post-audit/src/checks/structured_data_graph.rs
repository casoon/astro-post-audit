use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use scraper::Selector;
use serde_json::Value;

use crate::checks::links::build_known_routes_set;
use crate::config::Config;
use crate::discovery::SiteIndex;
use crate::normalize;
use crate::report::{Finding, Location, Severity};

static SCRIPT_SEL: LazyLock<Selector> = LazyLock::new(|| {
    Selector::parse("script[type='application/ld+json']").expect("valid selector")
});

#[derive(Debug, Clone)]
struct EntitySnapshot {
    file: String,
    entity_id: String,
    type_name: Option<String>,
    name: Option<String>,
    url: Option<String>,
}

pub fn check_all(index: &SiteIndex, config: &Config) -> Vec<Finding> {
    if !config.structured_data_graph.enabled {
        return Vec::new();
    }

    let mut findings = Vec::new();
    let mut snapshots: Vec<EntitySnapshot> = Vec::new();

    let mut defined_ids: HashSet<String> = HashSet::new();
    let mut referenced_ids: Vec<(String, String)> = Vec::new();

    for page in &index.pages {
        let html = page.parse_html();
        for script in html.select(&SCRIPT_SEL) {
            let content = script.text().collect::<String>();
            let trimmed = content.trim();
            if trimmed.is_empty() {
                continue;
            }
            let Ok(json) = serde_json::from_str::<Value>(trimmed) else {
                continue;
            };
            collect_entity_snapshots(&json, &page.rel_path, &mut snapshots);
            let self_urls: Vec<&str> = page
                .absolute_url
                .iter()
                .chain(page.canonical.iter())
                .map(String::as_str)
                .collect();
            collect_id_refs(
                &json,
                &page.rel_path,
                &self_urls,
                &mut defined_ids,
                &mut referenced_ids,
            );
        }
    }

    let mut reported_dangling: HashSet<String> = HashSet::new();
    for (file, ref_id) in referenced_ids {
        if !defined_ids.contains(&ref_id) && reported_dangling.insert(ref_id.clone()) {
            findings.push(
                Finding::review(
                    "structured-data-graph/dangling-id",
                    format!(
                        "JSON-LD references @id '{}' which is not defined as a full node on any page",
                        ref_id
                    ),
                )
                .with_severity(Severity::Low)
                .at(Location::file(file).with_selector("script[type='application/ld+json']"))
                .with_help("Define a matching node with this @id (e.g. Organization, WebSite, or Person) or remove the dangling reference."),
            );
        }
    }

    let mut by_id: HashMap<String, Vec<&EntitySnapshot>> = HashMap::new();
    for snap in &snapshots {
        by_id.entry(snap.entity_id.clone()).or_default().push(snap);
    }

    for (entity_id, refs) in by_id {
        if refs.len() < 2 {
            continue;
        }
        let Some(first_ref) = refs.first() else {
            continue;
        };

        let types: HashSet<String> = refs.iter().filter_map(|r| r.type_name.clone()).collect();
        if types.len() > 1 {
            findings.push(
                Finding::review(
                    "structured-data-graph/type-conflict",
                    format!(
                        "Entity '{}' appears with conflicting @type values across pages: {}",
                        entity_id,
                        {
                            let mut sorted: Vec<_> = types.into_iter().collect();
                            sorted.sort_unstable();
                            sorted.join(", ")
                        }
                    ),
                )
                .with_severity(Severity::Medium)
                .at(Location::file(first_ref.file.clone())
                    .with_selector("script[type='application/ld+json']"))
                .with_help("Use a consistent @type for the same @id entity across the site"),
            );
        }

        let names: HashSet<String> = refs.iter().filter_map(|r| r.name.clone()).collect();
        if names.len() > 1 {
            findings.push(
                Finding::review(
                    "structured-data-graph/name-conflict",
                    format!(
                        "Entity '{}' has inconsistent 'name' values across pages",
                        entity_id
                    ),
                )
                .with_severity(Severity::Medium)
                .at(Location::file(first_ref.file.clone())
                    .with_selector("script[type='application/ld+json']"))
                .with_help("Keep core entity fields (name/url/type) consistent across pages"),
            );
        }

        let urls: HashSet<String> = refs.iter().filter_map(|r| r.url.clone()).collect();
        if urls.len() > 1 {
            findings.push(
                Finding::review(
                    "structured-data-graph/url-conflict",
                    format!(
                        "Entity '{}' has conflicting 'url' values across pages",
                        entity_id
                    ),
                )
                .with_severity(Severity::Medium)
                .at(Location::file(first_ref.file.clone())
                    .with_selector("script[type='application/ld+json']"))
                .with_help("Use one canonical URL value for the same entity across pages"),
            );
        }
    }

    let known_routes = build_known_routes_set(&config.links.known_routes);
    for snap in snapshots {
        let Some(entity_url) = &snap.url else {
            continue;
        };
        if !normalize::is_internal(entity_url, index.base_url.as_deref()) {
            continue;
        }
        if let Some(route) = normalize::resolve_href(entity_url, "/", index.base_url.as_deref()) {
            let norm = normalize::normalize_path(&route, &config.url_normalization);
            // Eine Route außerhalb der `base` dieses Builds (die Entität einer
            // anderen App derselben Domain) liegt nicht in diesem dist; und was
            // `links.known_routes` kennt, gilt hier wie bei den Links.
            let outside_base = index.dist_path_for(&route).is_none();
            let is_known_route = known_routes.as_ref().is_some_and(|set| set.is_match(&norm));
            if !outside_base && !is_known_route && !index.route_exists(&norm) {
                findings.push(Finding::review("structured-data-graph/internal-url-missing", format!(
                        "Structured data entity '{}' references internal URL '{}' that is missing in dist",
                        snap.entity_id, entity_url
                    ))
.with_severity(Severity::Medium)
.at(Location::file(snap.file.clone()).with_selector("script[type='application/ld+json']"))
.with_help("Point structured-data URLs to existing canonical pages"));
            }
        }
    }

    findings
}

fn collect_entity_snapshots(value: &Value, file: &str, out: &mut Vec<EntitySnapshot>) {
    if let Some(graph) = value.get("@graph").and_then(|g| g.as_array()) {
        for item in graph {
            collect_entity_snapshots(item, file, out);
        }
    }
    if let Some(arr) = value.as_array() {
        for item in arr {
            collect_entity_snapshots(item, file, out);
        }
    }
    let Some(obj) = value.as_object() else {
        return;
    };
    if obj.is_empty() {
        return;
    }
    let entity_id = obj
        .get("@id")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .or_else(|| {
            obj.get("url")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
        });
    let Some(entity_id) = entity_id else {
        return;
    };

    let type_name = obj
        .get("@type")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .or_else(|| {
            obj.get("@type")
                .and_then(|v| v.as_array())
                .and_then(|arr| arr.first())
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
        });
    let name = obj
        .get("name")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let url = obj
        .get("url")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    out.push(EntitySnapshot {
        file: file.to_string(),
        entity_id,
        type_name,
        name,
        url,
    });
}

/// Collects defined and referenced `@id`s of one page.
///
/// A node with data besides `@id`/`@type`/`@context` defines its id. A bare `{"@id": …}` is a
/// reference. A typed stub whose `@id` is the URL of the page it sits on
/// (`"mainEntityOfPage": {"@type": "WebPage", "@id": "<this page>"}`) names the document itself,
/// which exists, so it counts as defined (#142).
fn collect_id_refs(
    value: &Value,
    file: &str,
    self_urls: &[&str],
    defined: &mut HashSet<String>,
    referenced: &mut Vec<(String, String)>,
) {
    match value {
        Value::Array(arr) => {
            for item in arr {
                collect_id_refs(item, file, self_urls, defined, referenced);
            }
        }
        Value::Object(map) => {
            if let Some(id) = map.get("@id").and_then(Value::as_str) {
                let has_data = map
                    .keys()
                    .any(|k| k != "@id" && k != "@type" && k != "@context");
                let names_this_page = map.contains_key("@type") && is_self_url(id, self_urls);
                if has_data || names_this_page {
                    defined.insert(id.to_string());
                } else if !id.is_empty() {
                    referenced.push((file.to_string(), id.to_string()));
                }
            }
            for (k, v) in map {
                if k != "@id" && k != "@type" && k != "@context" {
                    collect_id_refs(v, file, self_urls, defined, referenced);
                }
            }
        }
        _ => {}
    }
}

/// `id` is the page's own URL (ignoring a trailing slash). An id with a fragment
/// (`…/#organization`) names an entity on the page, not the page, and never matches.
fn is_self_url(id: &str, self_urls: &[&str]) -> bool {
    if id.contains('#') {
        return false;
    }
    let id = id.trim_end_matches('/');
    self_urls.iter().any(|url| url.trim_end_matches('/') == id)
}
