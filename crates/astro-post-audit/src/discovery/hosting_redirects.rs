//! The `_redirects` file of Cloudflare and Netlify. The build does not say which of the two
//! serves the site, so where they differ, the reading that reports less wins.

use globset::GlobSet;
use regex::{Captures, Regex};
use std::collections::HashMap;
use std::path::Path;
use std::sync::LazyLock;

use crate::config::Config;
use crate::normalize::{decode_path, strip_fragment_and_query};

static PLACEHOLDER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r":([A-Za-z]\w*)").unwrap());

#[derive(Debug)]
struct Rule {
    /// `None`: the rule matches, but does not lead to another page (status 404, or a
    /// catch-all such as `/* /index.html 200`, which would hide every broken link).
    target: Option<String>,
    rewrite: bool,
    force: bool,
}

/// Where a matching rule leads.
#[derive(Debug, PartialEq)]
pub struct Hit {
    pub target: String,
    /// Status 200: the target is served in place, no further rule applies to it.
    pub rewrite: bool,
    /// `301!`: the rule applies even if a page exists at the path.
    pub force: bool,
}

#[derive(Debug, Default)]
pub struct HostingRedirects {
    rules: Vec<Rule>,
    /// Source path without trailing slash -> rule.
    exact: HashMap<String, usize>,
    /// Sources with `*` or `:placeholder`, in file order.
    patterns: Vec<(usize, Regex)>,
    /// `links.known_routes`: a server-rendered route answers there, not the rule.
    pub known_routes: Option<GlobSet>,
}

impl HostingRedirects {
    pub fn load(dist: &Path, config: &Config) -> Option<Self> {
        if !config.links.follow_redirects_file {
            return None;
        }
        let content = std::fs::read_to_string(dist.join("_redirects")).ok()?;
        let mut redirects = Self::parse(&content);
        redirects.known_routes =
            crate::checks::links::build_known_routes_set(&config.links.known_routes);
        Some(redirects)
    }

    fn parse(content: &str) -> Self {
        let mut redirects = Self::default();
        for (source, rule) in content.lines().filter_map(parse_line) {
            let i = redirects.rules.len();
            if source.contains('*') || PLACEHOLDER.is_match(&source) {
                let Some(pattern) = source_pattern(&source) else {
                    continue;
                };
                redirects.patterns.push((i, pattern));
            } else {
                let source = source.trim_end_matches('/').to_string();
                redirects.exact.entry(source).or_insert(i);
            }
            redirects.rules.push(rule);
        }
        redirects
    }

    /// The first rule that matches a decoded URL path, with or without trailing slash.
    pub fn find(&self, path: &str) -> Option<Hit> {
        let exact = self.exact.get(path.trim_end_matches('/')).copied();
        let pattern = self
            .patterns
            .iter()
            .take_while(|(i, _)| exact.is_none_or(|exact| *i < exact))
            .find_map(|(i, pattern)| Some((*i, pattern.captures(path)?)));
        let (rule, captures) = match pattern {
            Some((i, captures)) => (&self.rules[i], Some(captures)),
            None => (&self.rules[exact?], None),
        };
        let target = rule.target.as_deref()?;
        Some(Hit {
            target: match captures {
                Some(captures) => expand(target, &captures),
                None => target.to_string(),
            },
            rewrite: rule.rewrite,
            force: rule.force,
        })
    }
}

/// `source target [status[!]]`. Rules with query parameters or conditions (`Country=de`)
/// apply to some requests only and are skipped, as are sources on another domain.
fn parse_line(line: &str) -> Option<(String, Rule)> {
    let mut tokens = line
        .split_whitespace()
        .take_while(|token| !token.starts_with('#'));
    let (source, target) = (tokens.next()?, tokens.next()?);
    let status = tokens.next().unwrap_or("301");
    if tokens.next().is_some()
        || !source.starts_with('/')
        || !["/", "http://", "https://"]
            .iter()
            .any(|start| target.starts_with(start))
    {
        return None;
    }
    let force = status.ends_with('!');
    let status: u16 = status.trim_end_matches('!').parse().ok()?;
    let source = decode_path(strip_fragment_and_query(source)).into_owned();
    let leads_on =
        matches!(status, 200 | 300..=399) && (source != "/*" || target.contains(":splat"));
    Some((
        source,
        Rule {
            target: leads_on.then(|| target.to_string()),
            rewrite: status == 200,
            force,
        },
    ))
}

/// `/news/*` also matches `/news`; a placeholder stands for one path segment.
fn source_pattern(source: &str) -> Option<Regex> {
    let (body, end) = match source.strip_suffix("/*") {
        Some(body) => (body, "(?:/(?<splat>.*))?"),
        None => (source.trim_end_matches('/'), "/?"),
    };
    let escaped = regex::escape(body).replace(r"\*", "(?<splat>.*)");
    let named = PLACEHOLDER.replace_all(&escaped, "(?<$1>[^/]+)");
    Regex::new(&format!("^{named}{end}$")).ok()
}

fn expand(target: &str, captures: &Captures) -> String {
    PLACEHOLDER
        .replace_all(target, |name: &Captures| match captures.name(&name[1]) {
            Some(value) => value.as_str().to_string(),
            None if &name[1] == "splat" => String::new(),
            None => name[0].to_string(),
        })
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(file: &str, path: &str) -> Option<String> {
        HostingRedirects::parse(file)
            .find(path)
            .map(|hit| hit.target)
    }

    #[test]
    fn reads_the_file_format() {
        let file = "# comment\r\n\r\n/old /new 301 # moved\r\n/%C3%BCber /about\n/ext https://example.org/x 302\n\
                    /gone /404.html 404\n/geo /de 302 Country=de\n/shop id=:id /blog/:id 301\nhttps://a.example/* /:splat\n/half\n/old /later\n";
        assert_eq!(target(file, "/old").as_deref(), Some("/new"));
        assert_eq!(target(file, "/old/").as_deref(), Some("/new"));
        assert_eq!(target(file, "/über").as_deref(), Some("/about"));
        assert_eq!(
            target(file, "/ext").as_deref(),
            Some("https://example.org/x")
        );
        for path in ["/gone", "/geo", "/shop", "/half", "/Old", "/other"] {
            assert_eq!(target(file, path), None, "{path}");
        }
    }

    #[test]
    fn splats_and_placeholders() {
        let file = "/news/:year/:slug /blog/:slug?y=:year\n/docs/* /help/:splat\n/a.b/* /c/:splat\n/x/:id https://example.org:8080/:id";
        assert_eq!(
            target(file, "/news/2024/hi/").as_deref(),
            Some("/blog/hi?y=2024")
        );
        assert_eq!(target(file, "/news/2024"), None);
        assert_eq!(target(file, "/docs/a/b/").as_deref(), Some("/help/a/b/"));
        assert_eq!(target(file, "/docs").as_deref(), Some("/help/"));
        assert_eq!(target(file, "/docsearch"), None);
        assert_eq!(target(file, "/aXb/1"), None);
        assert_eq!(
            target(file, "/x/1").as_deref(),
            Some("https://example.org:8080/1")
        );
    }

    #[test]
    fn first_matching_rule_wins() {
        let file = "/jobs/a /careers/a\n/jobs/* /careers/:splat\n/jobs/b /never";
        assert_eq!(target(file, "/jobs/a").as_deref(), Some("/careers/a"));
        assert_eq!(target(file, "/jobs/b").as_deref(), Some("/careers/b"));
        // The 404 rule ends the search, as on the host.
        assert_eq!(target("/en/* /en/404.html 404\n/en/a /b", "/en/a"), None);
    }

    #[test]
    fn a_catch_all_to_one_page_is_not_followed() {
        assert_eq!(target("/* /index.html 200", "/typo"), None);
        assert_eq!(
            target("/* /en/:splat 302", "/typo").as_deref(),
            Some("/en/typo")
        );
        assert_eq!(
            target("/app/* /app/ 200", "/app/x").as_deref(),
            Some("/app/")
        );
    }

    #[test]
    fn status_decides_on_rewrite_and_force() {
        let hit = |file: &str| HostingRedirects::parse(file).find("/a").unwrap();
        assert!(!hit("/a /b").rewrite && !hit("/a /b").force);
        assert!(hit("/a /b 200").rewrite && !hit("/a /b 200").force);
        assert!(hit("/a /b 200!").rewrite && hit("/a /b 200!").force);
    }
}
