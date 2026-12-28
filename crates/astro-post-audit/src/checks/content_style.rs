use ego_tree::NodeId;
use globset::{Glob, GlobSet, GlobSetBuilder};
use rayon::prelude::*;
use regex::Regex;
use scraper::{ElementRef, Html, Selector};
use std::collections::HashMap;

use crate::config::{self, Config, SeverityLevel, StyleRule, StyleRuleType};
use crate::discovery::{PageInfo, SiteIndex};
use crate::report::{Finding, Location, Severity};

struct CompiledRule<'a> {
    rule: &'a StyleRule,
    regex: Option<Regex>,
}

const DEFAULT_CONTENT_SELECTOR: &str = "article, main, .prose";

pub fn check_all(index: &SiteIndex, config: &Config) -> Vec<Finding> {
    let cs = &config.content_style;
    if !cs.enabled {
        return Vec::new();
    }

    let Ok(content_sel) = Selector::parse(&cs.content_selector) else {
        return Vec::new();
    };
    let Ok(exclude_set) = build_exclude_set(&cs.exclude) else {
        return Vec::new();
    };

    let mut all_rules: Vec<StyleRule> = cs.rules.clone().unwrap_or_else(|| {
        let mut rules = config::default_style_rules();
        for rule in &mut rules {
            let threshold = match rule.id.as_str() {
                "em-dash-density" => cs.thresholds.em_dash_density,
                "contrast-formula-density" => cs.thresholds.contrast_formula_density,
                "contrast-formula-density-en" => cs.thresholds.contrast_formula_density_en,
                _ => None,
            };
            if let Some(threshold) = threshold {
                rule.threshold = Some(threshold);
            }
        }
        rules
    });
    all_rules.extend(cs.extra_rules.iter().cloned());

    let compiled: Vec<CompiledRule> = all_rules
        .iter()
        .filter(|r| {
            r.level != SeverityLevel::Off && !cs.disabled_rules.iter().any(|id| id == &r.id)
        })
        .map(|r| {
            let regex = r.pattern.as_deref().and_then(|p| Regex::new(p).ok());
            CompiledRule { rule: r, regex }
        })
        .collect();

    if compiled.is_empty() {
        return Vec::new();
    }

    index
        .pages
        .par_iter()
        .filter(|page| {
            !exclude_set
                .as_ref()
                .is_some_and(|set| set.is_match(&page.rel_path))
        })
        .flat_map(|page| {
            let default_selector = cs.content_selector == DEFAULT_CONTENT_SELECTOR;
            let content = content_text(page, &content_sel, default_selector);
            let text = content.all.join(" ");
            let word_count = text.split_whitespace().count();
            if word_count == 0 {
                return Vec::new();
            }

            let mut findings: Vec<Finding> = compiled
                .iter()
                .filter(|cr| rule_applies_to_page_language(cr.rule, page.html_lang.as_deref()))
                .filter_map(|cr| evaluate_rule(cr, &text, word_count, page, &cs.content_selector))
                .collect();
            // Die Spracherkennung zählt nur Text in der Seitensprache.
            let own_language = content.own_language.join(" ");
            if let Some(finding) = language_mismatch_finding(page, &own_language, cs) {
                findings.push(finding);
            }
            findings
        })
        .collect()
}

fn build_exclude_set(patterns: &[String]) -> Result<Option<GlobSet>, globset::Error> {
    if patterns.is_empty() {
        return Ok(None);
    }

    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        builder.add(Glob::new(pattern)?);
    }
    Ok(Some(builder.build()?))
}

/// The text of the content roots of a page.
#[derive(Default)]
struct ContentText {
    all: Vec<String>,
    /// Without passages marked with another `lang` than the page (`<li lang="en">`).
    own_language: Vec<String>,
}

fn content_text(
    page: &PageInfo,
    content_selector: &Selector,
    use_default_conventions: bool,
) -> ContentText {
    let html = page.parse_html();
    let page_language = primary_language(page.html_lang.as_deref());
    let mut text = ContentText::default();
    if use_default_conventions {
        if let Some(root) = primary_content_root(&html) {
            text.collect(root, true, page_language.as_deref());
        }
        return text;
    }

    for root in html.select(content_selector) {
        // Custom selectors retain their existing behavior: only extract
        // outermost matches so nested containers are not counted twice.
        let nested = root
            .ancestors()
            .filter_map(ElementRef::wrap)
            .any(|ancestor| content_selector.matches(&ancestor));
        if !nested {
            text.collect(root, false, page_language.as_deref());
        }
    }
    text
}

/// Choose the semantic content root used by the built-in selector. An article
/// is more specific than main, so related-card hubs surrounding an article do
/// not become part of its editorial text. Generic pages fall back to main.
fn primary_content_root(html: &Html) -> Option<ElementRef<'_>> {
    let article = Selector::parse("article").expect("valid article selector");
    let main = Selector::parse("main").expect("valid main selector");
    let prose = Selector::parse(".prose").expect("valid prose selector");

    html.select(&article)
        .next()
        .or_else(|| html.select(&main).next())
        .or_else(|| html.select(&prose).next())
}

impl ContentText {
    /// Walks down from `root` and leaves out whole subtrees, so every node is visited once.
    fn collect(&mut self, root: ElementRef<'_>, exclude_layout: bool, page_language: Option<&str>) {
        let mut cards = LinkCards::default();
        let ancestors = || root.ancestors().filter_map(ElementRef::wrap);
        if exclude_layout && ancestors().any(|el| is_non_content_element(&el, &mut cards)) {
            return;
        }
        let foreign = |el: &ElementRef<'_>| {
            let language = primary_language(el.attr("lang").or_else(|| el.attr("xml:lang")))?;
            Some(page_language.is_some_and(|page| !language.is_empty() && language != page))
        };
        let inherited = ancestors().find_map(|el| foreign(&el)).unwrap_or(false);

        let mut stack = vec![(*root, inherited)];
        while let Some((node, mut is_foreign)) = stack.pop() {
            if let Some(text) = node.value().as_text() {
                self.all.push(text.to_string());
                if !is_foreign {
                    self.own_language.push(text.to_string());
                }
            }
            if let Some(el) = ElementRef::wrap(node) {
                if exclude_layout && is_non_content_element(&el, &mut cards) {
                    continue;
                }
                is_foreign = foreign(&el).unwrap_or(is_foreign);
            }
            stack.extend(node.children().rev().map(|child| (child, is_foreign)));
        }
    }
}

/// Whether the siblings with this parent, tag and class are repeated link cards.
type LinkCards<'a> = HashMap<(NodeId, &'a str, &'a str), bool>;

fn is_non_content_element<'a>(element: &ElementRef<'a>, cards: &mut LinkCards<'a>) -> bool {
    matches!(
        element.value().name(),
        "aside" | "footer" | "header" | "nav" | "noscript" | "script" | "style" | "template"
    ) || is_repeated_link_card(element, cards)
}

/// Exclude a repeated group of linked cards from the surrounding content root.
/// A repeated card is identified structurally rather than by route or project
/// class name: at least three sibling elements share its tag and class and each
/// contains a link plus an H2/H3 heading.
fn is_repeated_link_card<'a>(element: &ElementRef<'a>, cards: &mut LinkCards<'a>) -> bool {
    let name = element.value().name();
    let Some(class) = element.value().attr("class") else {
        return false;
    };
    let Some(parent) = element.parent().and_then(ElementRef::wrap) else {
        return false;
    };

    // One answer for the whole group: asking per sibling would be quadratic.
    *cards.entry((parent.id(), name, class)).or_insert_with(|| {
        parent
            .child_elements()
            .filter(|sibling| {
                sibling.value().name() == name
                    && sibling.attr("class") == Some(class)
                    && is_link_card(sibling)
            })
            .take(3)
            .count()
            == 3
    })
}

fn is_link_card(element: &ElementRef<'_>) -> bool {
    let has_link = (element.value().name() == "a" && element.attr("href").is_some())
        || element
            .descendent_elements()
            .any(|child| child.value().name() == "a" && child.attr("href").is_some());
    let has_heading = element
        .descendent_elements()
        .any(|child| matches!(child.value().name(), "h2" | "h3"));

    has_link && has_heading
}

const GERMAN_SIGNAL_WORDS: &[&str] = &[
    "der", "die", "das", "und", "ist", "ein", "eine", "mit", "für", "nicht", "auf", "von", "zu",
    "den", "dem", "des", "im", "in",
];
const ENGLISH_SIGNAL_WORDS: &[&str] = &[
    "the", "and", "is", "a", "an", "this", "that", "with", "for", "not", "of", "to", "in", "on",
    "from", "are", "it", "as",
];

fn language_mismatch_finding(
    page: &PageInfo,
    text: &str,
    content_style: &config::ContentStyleConfig,
) -> Option<Finding> {
    let detection = &content_style.language_detection;
    if !detection.enabled
        || content_style
            .disabled_rules
            .iter()
            .any(|id| id == "language-mismatch")
    {
        return None;
    }
    let expected = primary_language(page.html_lang.as_deref())?;
    let (expected_name, expected_signals, other_name, other_signals) = match expected.as_str() {
        "de" => (
            "German",
            GERMAN_SIGNAL_WORDS,
            "English",
            ENGLISH_SIGNAL_WORDS,
        ),
        "en" => (
            "English",
            ENGLISH_SIGNAL_WORDS,
            "German",
            GERMAN_SIGNAL_WORDS,
        ),
        _ => return None,
    };
    let (expected_count, _) = count_signal_words(text, expected_signals);
    let (other_count, examples) = count_signal_words(text, other_signals);
    if other_count < detection.min_signal_words
        || (other_count as f64) < expected_count as f64 * detection.mismatch_ratio
    {
        return None;
    }

    Some(Finding::review("content-style/language-mismatch", format!(
            "html lang declares {expected_name}, but {other_name} signal words dominate ({other_count} vs {expected_count}); examples: {}",
            examples.join(", ")
        ))
.with_severity(Severity::Low)
.at(Location::file(page.rel_path.clone()).with_selector("html[lang]"))
.with_help("Confirm the page language manually, then align html lang or exclude mixed-language content from this heuristic."))
}

fn count_signal_words(text: &str, signals: &[&str]) -> (usize, Vec<String>) {
    let mut count = 0;
    let mut examples = Vec::new();
    for word in text.split(|c: char| !c.is_alphabetic()) {
        let normalized = word.to_ascii_lowercase();
        if signals.contains(&normalized.as_str()) {
            count += 1;
            if examples.len() < 5 && !examples.contains(&normalized) {
                examples.push(normalized);
            }
        }
    }
    (count, examples)
}

fn rule_applies_to_page_language(rule: &StyleRule, page_language: Option<&str>) -> bool {
    if rule.languages.is_empty() {
        return true;
    }
    let Some(primary_language) = primary_language(page_language) else {
        // Do not silently lose coverage on pages that omit html[lang].
        return true;
    };
    rule.languages
        .iter()
        .any(|rule_language| rule_language.eq_ignore_ascii_case(&primary_language))
}

fn primary_language(page_language: Option<&str>) -> Option<String> {
    page_language.map(|language| {
        language
            .trim()
            .split(['-', '_'])
            .next()
            .unwrap_or("")
            .to_ascii_lowercase()
    })
}

/// Die Konfiguration in `astro.config.mjs` spricht weiter von error/warning/
/// info — das ist die Oberflaeche zum Anwender. Intern wird daraus die Schwere.
fn severity_from_config(level: &SeverityLevel) -> Severity {
    match level {
        SeverityLevel::Error => Severity::High,
        SeverityLevel::Warning => Severity::Medium,
        // Off is filtered out before evaluation; default to Info if it ever reaches here.
        SeverityLevel::Info | SeverityLevel::Off => Severity::Low,
    }
}

fn evaluate_rule(
    cr: &CompiledRule,
    text: &str,
    word_count: usize,
    page: &PageInfo,
    content_selector: &str,
) -> Option<Finding> {
    let rule = cr.rule;
    match rule.rule_type {
        StyleRuleType::Presence => {
            let regex = cr.regex.as_ref()?;
            let (count, excerpt) = match_count_and_excerpt(regex, text)?;
            let message = rule
                .message
                .clone()
                .unwrap_or_else(|| "Pattern matched {count} time(s)".into())
                .replace("{count}", &count.to_string());
            Some(build_finding(
                rule,
                page,
                content_selector,
                message,
                Some(excerpt),
            ))
        }
        StyleRuleType::DensityPer1000Words => {
            let regex = cr.regex.as_ref()?;
            let threshold = rule.threshold?;
            let (count, excerpt) = match_count_and_excerpt(regex, text)?;
            let density = count as f64 / word_count as f64 * 1000.0;
            if density <= threshold {
                return None;
            }
            let message = rule
                .message
                .clone()
                .unwrap_or_else(|| {
                    "Pattern density is {density} per 1000 words ({count} in {word_count} words) — above the {threshold} threshold".into()
                })
                .replace("{count}", &count.to_string())
                .replace("{word_count}", &word_count.to_string())
                .replace("{density}", &format!("{density:.1}"))
                .replace("{threshold}", &format!("{threshold:.1}"));
            Some(build_finding(
                rule,
                page,
                content_selector,
                message,
                Some(excerpt),
            ))
        }
        StyleRuleType::SentenceLengthUniformity => {
            let threshold = rule.threshold?;
            let sentence_lengths = sentence_word_counts(text);
            if sentence_lengths.len() < rule.min_sentences {
                return None;
            }
            let n = sentence_lengths.len() as f64;
            let mean = sentence_lengths.iter().sum::<f64>() / n;
            if mean <= 0.0 {
                return None;
            }
            let variance = sentence_lengths
                .iter()
                .map(|v| (v - mean).powi(2))
                .sum::<f64>()
                / n;
            let cv = variance.sqrt() / mean;
            if cv >= threshold {
                return None;
            }
            let message = rule
                .message
                .clone()
                .unwrap_or_else(|| {
                    "Sentence lengths are unusually uniform: coefficient of variation {cv} across {sentences} sentences (below the {threshold} threshold)".into()
                })
                .replace("{cv}", &format!("{cv:.2}"))
                .replace("{sentences}", &sentence_lengths.len().to_string())
                .replace("{threshold}", &format!("{threshold:.2}"));
            Some(build_finding(rule, page, content_selector, message, None))
        }
    }
}

fn build_finding(
    rule: &StyleRule,
    page: &PageInfo,
    content_selector: &str,
    message: String,
    excerpt: Option<String>,
) -> Finding {
    Finding::review(format!("content-style/{}", rule.id), match excerpt {
            Some(excerpt) => format!("{message} — Example: \"{excerpt}\""),
            None => message,
        })
.with_severity(severity_from_config(&rule.level))
.at(Location::file(page.rel_path.clone()).with_selector(content_selector))
.with_help(rule.help.clone().unwrap_or_else(|| {
            "Heuristic content-style finding — confirm manually, then adjust wording or override the rule's threshold/severity in config.".into()
        }))
}

fn match_count_and_excerpt(regex: &Regex, text: &str) -> Option<(usize, String)> {
    let mut matches = regex.find_iter(text);
    let first_match = matches.next()?;
    Some((
        1 + matches.count(),
        excerpt_around(text, first_match.start(), first_match.end()),
    ))
}

fn excerpt_around(text: &str, start: usize, end: usize) -> String {
    const CONTEXT_CHARS: usize = 72;

    let before: String = text[..start]
        .chars()
        .rev()
        .take(CONTEXT_CHARS)
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    let after: String = text[end..].chars().take(CONTEXT_CHARS).collect();
    let prefix = if text[..start].chars().count() > CONTEXT_CHARS {
        "…"
    } else {
        ""
    };
    let suffix = if text[end..].chars().count() > CONTEXT_CHARS {
        "…"
    } else {
        ""
    };
    format!("{prefix}{before}{}{after}{suffix}", &text[start..end])
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Naive sentence splitter: splits on `.`/`!`/`?`, filters fragments under 3 words
/// (headings, list items). Doesn't special-case abbreviations or decimals — a
/// stylistic heuristic, not a linguistic parser.
fn sentence_word_counts(text: &str) -> Vec<f64> {
    text.split(['.', '!', '?'])
        .map(|s| s.split_whitespace().count())
        .filter(|&words| words >= 3)
        .map(|words| words as f64)
        .collect()
}
