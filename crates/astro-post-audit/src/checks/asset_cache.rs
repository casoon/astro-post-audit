use std::collections::BTreeMap;

use regex::Regex;
use walkdir::WalkDir;

use crate::checks::assets::has_hash_in_filename;
use crate::config::Config;
use crate::discovery::SiteIndex;
use crate::report::{Finding, Location, Severity};

const STATIC_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "webp", "avif", "svg", "ico", "woff", "woff2", "ttf", "otf",
    "eot", "mp4", "webm", "mp3", "ogg", "wav", "m4a", "css", "js", "mjs",
];

const ONE_YEAR: u64 = 31_536_000;

enum Op {
    Set(String, String),
    Detach(String),
}

struct Rule {
    pattern: Regex,
    ops: Vec<Op>,
}

/// Parse a Cloudflare/Netlify `_headers` file: unindented lines are URL patterns,
/// indented lines are `Name: value` or `! Name` (detach).
fn parse_headers(content: &str) -> Vec<Rule> {
    let mut rules: Vec<Rule> = Vec::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if !line.starts_with([' ', '\t']) {
            let path = match trimmed.split_once("://") {
                Some((_, rest)) => rest.find('/').map_or("/", |i| &rest[i..]),
                None => trimmed,
            };
            if let Some(pattern) = pattern_to_regex(path) {
                rules.push(Rule {
                    pattern,
                    ops: Vec::new(),
                });
            }
        } else if let Some(rule) = rules.last_mut() {
            if let Some(name) = trimmed.strip_prefix('!') {
                rule.ops.push(Op::Detach(name.trim().to_ascii_lowercase()));
            } else if let Some((name, value)) = trimmed.split_once(':') {
                rule.ops.push(Op::Set(
                    name.trim().to_ascii_lowercase(),
                    value.trim().to_string(),
                ));
            }
        }
    }
    rules
}

/// `*` matches anything (including `/`), `:name` matches one path segment.
fn pattern_to_regex(pattern: &str) -> Option<Regex> {
    let mut re = String::from("(?s)^");
    let chars: Vec<char> = pattern.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '*' {
            re.push_str(".*");
        } else if c == ':' && chars.get(i + 1).is_some_and(|n| n.is_ascii_alphabetic()) {
            while chars
                .get(i + 1)
                .is_some_and(|n| n.is_ascii_alphanumeric() || *n == '_')
            {
                i += 1;
            }
            re.push_str("[^/]+");
        } else {
            re.push_str(&regex::escape(&c.to_string()));
        }
        i += 1;
    }
    re.push('$');
    Regex::new(&re).ok()
}

/// Effective `Cache-Control` for a path: all matching rules apply in file order,
/// repeated headers are joined with ", ", and `! Name` removes earlier values.
fn effective_cache_control(rules: &[Rule], path: &str) -> Option<String> {
    let mut value: Option<String> = None;
    for rule in rules.iter().filter(|r| r.pattern.is_match(path)) {
        for op in &rule.ops {
            match op {
                Op::Detach(name) if name == "cache-control" => value = None,
                Op::Set(name, v) if name == "cache-control" => {
                    value = Some(match value.take() {
                        Some(prev) => format!("{prev}, {v}"),
                        None => v.clone(),
                    });
                }
                _ => {}
            }
        }
    }
    value
}

fn max_age(cache_control: &str) -> Option<u64> {
    cache_control
        .split(',')
        .filter_map(|d| {
            let (k, v) = d.trim().split_once('=')?;
            if k.trim().eq_ignore_ascii_case("max-age") {
                v.trim().trim_matches('"').parse::<u64>().ok()
            } else {
                None
            }
        })
        .next_back()
}

fn is_immutable(cache_control: &str) -> bool {
    cache_control
        .split(',')
        .any(|d| d.trim().eq_ignore_ascii_case("immutable"))
}

/// Compare the `_headers` cache rules with the static asset directories in dist.
pub fn check_all(index: &SiteIndex, config: &Config) -> Vec<Finding> {
    if !config.asset_cache.enabled {
        return Vec::new();
    }
    let Ok(content) = std::fs::read_to_string(index.dist_path.join("_headers")) else {
        return Vec::new();
    };
    let rules = parse_headers(&content);

    // Directory (dist-relative, "" = root) -> static file names.
    let mut dirs: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for entry in WalkDir::new(&index.dist_path)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
    {
        let path = entry.path();
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !STATIC_EXTENSIONS.contains(&ext.as_str()) {
            continue;
        }
        let Ok(rel) = path.strip_prefix(&index.dist_path) else {
            continue;
        };
        let dir = rel
            .parent()
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .unwrap_or_default();
        let name = entry.file_name().to_string_lossy().to_string();
        dirs.entry(dir).or_default().push(name);
    }

    let mut findings = Vec::new();
    for (dir, mut files) in dirs {
        files.sort();
        let prefix = if dir.is_empty() {
            "/".to_string()
        } else {
            format!("/{dir}/")
        };
        let representative = format!("{prefix}{}", files[0]);
        let cache_control = effective_cache_control(&rules, &representative);
        let hashed = files
            .iter()
            .filter(|f| has_hash_in_filename(&format!("{prefix}{f}")))
            .count();
        let all_hashed = hashed == files.len();
        let none_hashed = hashed == 0;
        let location = || Location::file("_headers");

        let Some(cc) = cache_control else {
            if all_hashed {
                findings.push(
                    Finding::review(
                        "assets/hashed-without-immutable",
                        format!(
                            "Fingerprinted files in '{prefix}' have no Cache-Control rule in _headers"
                        ),
                    )
                    .with_severity(Severity::Low)
                    .at(location())
                    .with_help(format!(
                        "Add '{prefix}*' with 'Cache-Control: public, max-age=31536000, immutable'."
                    )),
                );
            } else if files.len() > config.asset_cache.min_files {
                findings.push(
                    Finding::review(
                        "assets/no-cache-rule",
                        format!(
                            "{} static files in '{prefix}' have no Cache-Control rule in _headers",
                            files.len()
                        ),
                    )
                    .with_severity(Severity::Low)
                    .at(location())
                    .with_help(format!(
                        "Add a '{prefix}*' rule with a Cache-Control header; the host default revalidates on every request."
                    )),
                );
            }
            continue;
        };

        let age = max_age(&cc);
        let immutable = is_immutable(&cc);
        if all_hashed && !(immutable && age.is_some_and(|a| a >= ONE_YEAR)) {
            findings.push(
                Finding::review(
                    "assets/hashed-without-immutable",
                    format!(
                        "Fingerprinted files in '{prefix}' are cached with '{cc}', not for a year as immutable"
                    ),
                )
                .with_severity(Severity::Low)
                .at(location())
                .with_help("Use 'Cache-Control: public, max-age=31536000, immutable' for content-hashed files."),
            );
        } else if none_hashed && (immutable || age.is_some_and(|a| a >= ONE_YEAR)) {
            findings.push(
                Finding::review(
                    "assets/unhashed-immutable",
                    format!(
                        "Files without content hashes in '{prefix}' are cached long-term ('{cc}')"
                    ),
                )
                .with_severity(Severity::Medium)
                .at(location())
                .with_help("A replaced file stays stuck in browser caches for the full TTL. Add content hashes to the filenames or shorten the cache lifetime."),
            );
        }
    }
    findings
}
