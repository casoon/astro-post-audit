//! Integration tests for all check modules.
//!
//! Strategy: use tempfile to create dist directories with specific HTML content,
//! build a SiteIndex, run checks, and assert on the findings.

use std::fs;
use std::path::Path;
use tempfile::TempDir;

mod common;
use common::{run_audit, run_audit_json, write_valid_page};

// ==========================================================================
// Good fixtures: zero findings under default config
// ==========================================================================

#[test]
fn good_fixtures_pass_clean() {
    let fixture_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/good");
    let (json, code) = run_audit_json(
        &fixture_path,
        r#"{"site":{"base_url":"https://example.com"}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    // Good fixtures should produce no errors under default config.
    // They may produce canonical/target-missing warnings since canonicals point
    // to https://example.com/... but the fixture dist doesn't include all routes.
    let errors: Vec<_> = findings
        .iter()
        .filter(|f| f["severity"] == "high")
        .collect();
    assert!(
        errors.is_empty(),
        "Expected no errors on good fixtures, got: {:?}",
        errors
    );
    assert_eq!(code, 0);
}

// ==========================================================================
// Bad fixtures: should detect many errors
// ==========================================================================

#[test]
fn bad_fixtures_detect_errors() {
    let fixture_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/bad");
    let (json, code) = run_audit_json(&fixture_path, "{}");
    let findings = json["findings"].as_array().unwrap();
    let rule_ids: Vec<&str> = findings
        .iter()
        .map(|f| f["rule_id"].as_str().unwrap())
        .collect();

    // Should detect these errors on the bad fixture
    assert!(
        rule_ids.contains(&"document/lang-missing"),
        "Missing lang detection"
    );
    assert!(
        rule_ids.contains(&"document/title-empty"),
        "Empty title detection"
    );
    assert!(
        rule_ids.contains(&"zoom/viewport-missing"),
        "Missing viewport"
    );
    assert!(rule_ids.contains(&"canonical/missing"), "Missing canonical");
    assert!(rule_ids.contains(&"images/alt-missing"), "Missing img alt");
    assert!(rule_ids.contains(&"links/name-missing"), "Empty link name");
    assert!(
        rule_ids.contains(&"buttons/name-missing"),
        "Empty button name"
    );
    assert!(
        rule_ids.contains(&"forms/label-missing"),
        "Missing form label"
    );
    assert!(rule_ids.contains(&"headings/h1-missing"), "Missing h1");

    assert_eq!(code, 1, "Should exit with code 1 on errors");
}

// ==========================================================================
// SEO / Canonical checks
// ==========================================================================

#[test]
fn seo_canonical_missing() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title></head><body><h1>Test</h1></body></html>"#,
    ).unwrap();
    let (json, code) = run_audit_json(dir.path(), "{}");
    let findings = json["findings"].as_array().unwrap();
    let rule_ids: Vec<&str> = findings
        .iter()
        .map(|f| f["rule_id"].as_str().unwrap())
        .collect();
    assert!(rule_ids.contains(&"canonical/missing"));
    assert_eq!(code, 1);
}

#[test]
fn seo_canonical_multiple() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"><link rel="canonical" href="https://example.com/other/"></head><body><h1>Test</h1></body></html>"#,
    ).unwrap();
    let (json, code) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    let rule_ids: Vec<&str> = findings
        .iter()
        .map(|f| f["rule_id"].as_str().unwrap())
        .collect();
    assert!(rule_ids.contains(&"canonical/multiple"));
    assert_eq!(code, 1);
}

#[test]
fn seo_canonical_empty() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href=""></head><body><h1>Test</h1></body></html>"#,
    ).unwrap();
    let (json, code) = run_audit_json(dir.path(), "{}");
    let findings = json["findings"].as_array().unwrap();
    let rule_ids: Vec<&str> = findings
        .iter()
        .map(|f| f["rule_id"].as_str().unwrap())
        .collect();
    assert!(rule_ids.contains(&"canonical/empty"));
    assert_eq!(code, 1);
}

#[test]
fn seo_canonical_not_absolute() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="/about/"></head><body><h1>Test</h1></body></html>"#,
    ).unwrap();
    let (json, code) = run_audit_json(dir.path(), "{}");
    let findings = json["findings"].as_array().unwrap();
    let rule_ids: Vec<&str> = findings
        .iter()
        .map(|f| f["rule_id"].as_str().unwrap())
        .collect();
    assert!(rule_ids.contains(&"canonical/not-absolute"));
    assert_eq!(code, 1);
}

#[test]
fn seo_canonical_cross_origin() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://other-site.com/"></head><body><h1>Test</h1></body></html>"#,
    ).unwrap();
    let (json, code) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    let rule_ids: Vec<&str> = findings
        .iter()
        .map(|f| f["rule_id"].as_str().unwrap())
        .collect();
    assert!(rule_ids.contains(&"canonical/cross-origin"));
    assert_eq!(code, 1);
}

#[test]
fn seo_noindex_detection() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"><meta name="robots" content="noindex"></head><body><h1>Test</h1></body></html>"#,
    ).unwrap();
    // Default: allow_noindex=true, fail_if_noindex=false -> no finding
    let (json, _code) =
        run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    let has_noindex = findings.iter().any(|f| f["rule_id"] == "robots/noindex");
    assert!(!has_noindex, "Default config should allow noindex");
}

// ==========================================================================
// HTML Basics checks
// ==========================================================================

#[test]
fn html_basics_lang_missing() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><h1>Test</h1></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(findings
        .iter()
        .any(|f| f["rule_id"] == "document/lang-missing"));
}

#[test]
fn html_basics_title_missing() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><link rel="canonical" href="https://example.com/"></head><body><h1>Test</h1></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(findings
        .iter()
        .any(|f| f["rule_id"] == "document/title-missing"));
}

#[test]
fn html_basics_title_too_long() {
    let dir = TempDir::new().unwrap();
    let long_title = "A".repeat(80);
    fs::write(
        dir.path().join("index.html"),
        format!(
            r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>{}</title><link rel="canonical" href="https://example.com/"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Test</h1></main><footer><a href="/">Home</a></footer></body></html>"#,
            long_title
        ),
    ).unwrap();
    let (json, code) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(findings
        .iter()
        .any(|f| f["rule_id"] == "html/title-too-long"));
    assert_eq!(code, 0, "title-too-long is a warning, not error");
}

/// Gezählt wird in Zeichen (web-checks 0.3): 60 Zeichen mit Umlauten sind 70
/// Bytes und waren vorher „zu lang".
#[test]
fn html_basics_title_length_counts_characters() {
    let dir = TempDir::new().unwrap();
    let title = format!("{}{}", "ä".repeat(10), "a".repeat(50));
    fs::write(
        dir.path().join("index.html"),
        format!(
            r#"<!DOCTYPE html><html lang="de"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>{}</title><link rel="canonical" href="https://example.com/"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Test</h1></main><footer><a href="/">Home</a></footer></body></html>"#,
            title
        ),
    ).unwrap();
    let (json, _) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(!findings
        .iter()
        .any(|f| f["rule_id"] == "html/title-too-long"));
}

#[test]
fn html_basics_viewport_missing() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><h1>Test</h1></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(findings
        .iter()
        .any(|f| f["rule_id"] == "zoom/viewport-missing"));
}

// ==========================================================================
// Heading checks
// ==========================================================================

#[test]
fn headings_no_h1() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><h2>Not an H1</h2></body></html>"#,
    ).unwrap();
    let (json, code) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(findings
        .iter()
        .any(|f| f["rule_id"] == "headings/h1-missing"));
    assert_eq!(code, 1);
}

#[test]
fn headings_multiple_h1() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>First</h1><h1>Second</h1></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let (json, code) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(findings
        .iter()
        .any(|f| f["rule_id"] == "headings/h1-multiple"));
    assert_eq!(code, 0, "multiple-h1 is a warning");
}

// ==========================================================================
// A11y checks
// ==========================================================================

#[test]
fn a11y_img_alt_missing() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><h1>Test</h1><img src="/photo.jpg"></body></html>"#,
    ).unwrap();
    let (json, code) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(findings
        .iter()
        .any(|f| f["rule_id"] == "images/alt-missing"));
    assert_eq!(code, 1);
}

#[test]
fn a11y_decorative_image_no_error() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><h1>Test</h1><img src="/spacer.gif" role="presentation"><img src="/bg.jpg" aria-hidden="true"></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    let img_alt_findings: Vec<_> = findings
        .iter()
        .filter(|f| f["rule_id"] == "images/alt-missing")
        .collect();
    assert!(
        img_alt_findings.is_empty(),
        "Decorative images should not trigger img-alt error"
    );
}

#[test]
fn a11y_link_name_empty() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><h1>Test</h1><a href="/page/"></a></body></html>"#,
    ).unwrap();
    let (json, code) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(findings
        .iter()
        .any(|f| f["rule_id"] == "links/name-missing"));
    assert_eq!(code, 1);
}

#[test]
fn a11y_link_with_aria_label_ok() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><h1>Test</h1><a href="/settings/" aria-label="Settings"></a></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"] == "links/name-missing"),
        "aria-label should satisfy link-name"
    );
}

#[test]
fn a11y_generic_link_text() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><h1>Test</h1><a href="/page/">click here</a><a href="/other/">mehr</a></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    let generic: Vec<_> = findings
        .iter()
        .filter(|f| f["rule_id"] == "links/generic-name")
        .collect();
    assert_eq!(
        generic.len(),
        2,
        "Should detect both 'click here' and 'mehr' as generic"
    );
}

#[test]
fn a11y_button_name_missing() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><h1>Test</h1><button></button><button aria-label="OK"></button></body></html>"#,
    ).unwrap();
    let (json, code) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    let button_findings: Vec<_> = findings
        .iter()
        .filter(|f| f["rule_id"] == "buttons/name-missing")
        .collect();
    assert_eq!(
        button_findings.len(),
        1,
        "Only the empty button, not the one with aria-label"
    );
    assert_eq!(code, 1);
}

#[test]
fn a11y_form_label_missing() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><h1>Test</h1><input type="text" name="q"><input type="hidden" name="secret"><label for="email">Email</label><input type="email" id="email" name="email"></body></html>"#,
    ).unwrap();
    let (json, code) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    let label_findings: Vec<_> = findings
        .iter()
        .filter(|f| f["rule_id"] == "forms/label-missing")
        .collect();
    assert_eq!(
        label_findings.len(),
        1,
        "Only the text input without label, not hidden or labeled ones"
    );
    assert_eq!(code, 1);
}

#[test]
fn a11y_form_label_wrapped_input_ok() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Test</h1><label>Search<input type="text" name="q"></label></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let (json, code) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    let has_form_label = findings
        .iter()
        .any(|f| f["rule_id"] == "forms/label-missing");
    assert!(!has_form_label, "Wrapped input should count as labeled");
    assert_eq!(code, 0);
}

#[test]
fn a11y_viz_alternatives_is_opt_in() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>T</title></head><body><main><h1>T</h1><figure data-viz><canvas width="10" height="10"></canvas></figure></main></body></html>"#,
    ).unwrap();
    let viz_ids = |json: &serde_json::Value| -> Vec<String> {
        json["findings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["rule_id"].as_str().unwrap().to_string())
            .filter(|id| id.starts_with("viz/") || id.starts_with("display/"))
            .collect()
    };

    let (json, _) = run_audit_json(dir.path(), "{}");
    assert!(viz_ids(&json).is_empty(), "{:?}", viz_ids(&json));

    let (json, _) = run_audit_json(dir.path(), r#"{"a11y":{"viz_alternatives":true}}"#);
    assert!(viz_ids(&json).contains(&"viz/text-missing".to_string()));
}

#[test]
fn a11y_manual_checklist_is_opt_in() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Test</h1><form action="/s"><label>Search<input type="text" name="q"></label><button>Go</button></form></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let is_manual = |f: &serde_json::Value| f["rule_id"].as_str().unwrap().starts_with("manual/");

    let (json, _) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    assert!(!json["findings"].as_array().unwrap().iter().any(is_manual));

    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"a11y":{"manual_checklist":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(findings.iter().any(is_manual), "{findings:?}");
    assert!(findings
        .iter()
        .filter(|f| is_manual(f))
        .all(|f| f["outcome"] == "untested"));
}

#[test]
fn a11y_aria_hidden_focusable() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><h1>Test</h1><button aria-hidden="true">Bad</button><span aria-hidden="true">OK</span><div tabindex="0" aria-hidden="true">Bad div</div><div tabindex="-1" aria-hidden="true">OK div</div></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    let aria_findings: Vec<_> = findings
        .iter()
        .filter(|f| f["rule_id"] == "keyboard/hidden-focusable")
        .collect();
    assert_eq!(
        aria_findings.len(),
        2,
        "Button and tabindex=0 div, but not span or tabindex=-1 div"
    );
}

// ==========================================================================
// Link checks
// ==========================================================================

#[test]
fn links_broken_internal() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    // Add a link to a page that doesn't exist
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Home</title><link rel="canonical" href="https://example.com/"></head><body><h1>Home</h1><a href="/nonexistent/">Bad link</a></body></html>"#,
    ).unwrap();
    let (json, code) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(findings.iter().any(|f| f["rule_id"] == "links/broken"));
    assert_eq!(code, 1);
}

#[test]
fn links_broken_internal_suppressed_by_known_routes() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    // Link to an SSR route that never produces a static file in dist/
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Home</title><link rel="canonical" href="https://example.com/"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Home</h1><a href="/dashboard/">Dashboard</a></main><footer></footer></body></html>"#,
    ).unwrap();
    let (json, code) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"links":{"known_routes":["/dashboard/"]}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings.iter().any(|f| f["rule_id"] == "links/broken"),
        "Known dynamic route should not be reported as broken"
    );
    assert_eq!(code, 0);
}

#[test]
fn links_broken_fragment_suppressed_by_known_routes() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Home</title><link rel="canonical" href="https://example.com/"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Home</h1><a href="/dashboard/#stats">Dashboard stats</a></main><footer></footer></body></html>"#,
    ).unwrap();
    // Target page exists in dist/ but never has the "stats" id — mirrors an
    // SSR/dynamic route whose real markup can't be verified from dist/.
    write_valid_page(
        dir.path(),
        "dashboard/index.html",
        "Dashboard",
        "Dashboard",
        "/dashboard/",
    );
    let (json, code) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"links":{"check_fragments":true,"known_routes":["/dashboard/"]}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"] == "links/broken-fragment"),
        "Known dynamic route should not be reported as broken-fragment, findings: {:?}",
        findings
    );
    assert_eq!(code, 0);
}

#[test]
fn links_broken_fragment_reported_without_known_routes() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Home</title><link rel="canonical" href="https://example.com/"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Home</h1><a href="/dashboard/#stats">Dashboard stats</a></main><footer></footer></body></html>"#,
    ).unwrap();
    write_valid_page(
        dir.path(),
        "dashboard/index.html",
        "Dashboard",
        "Dashboard",
        "/dashboard/",
    );
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"links":{"check_fragments":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "links/broken-fragment"),
        "Missing fragment on an indexed target without known_routes should still be reported"
    );
}

fn write_empty_fragment_page(dir: &Path, body: &str) {
    write_valid_page(dir, "index.html", "Home", "Home", "/");
    fs::write(
        dir.join("index.html"),
        format!(
            r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Home</title><link rel="canonical" href="https://example.com/"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Home</h1>{}</main><footer></footer></body></html>"#,
            body
        ),
    )
    .unwrap();
}

#[test]
fn links_empty_fragment_reported_when_enabled() {
    let dir = TempDir::new().unwrap();
    write_empty_fragment_page(
        dir.path(),
        r##"<a href="#">Top</a><a href="">Nothing</a><a href="javascript:void(0)">Run</a>"##,
    );
    let (json, code) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"links":{"check_empty_fragments":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    let n = findings
        .iter()
        .filter(|f| f["rule_id"] == "links/empty-fragment")
        .count();
    assert_eq!(n, 3, "findings: {:?}", findings);
    assert_eq!(code, 0, "warning must not fail the build");
}

#[test]
fn links_empty_fragment_off_by_default() {
    let dir = TempDir::new().unwrap();
    write_empty_fragment_page(dir.path(), r##"<a href="#">Top</a>"##);
    let (json, _) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(!findings
        .iter()
        .any(|f| f["rule_id"] == "links/empty-fragment"));
}

#[test]
fn links_empty_fragment_ignores_real_targets_and_missing_href() {
    let dir = TempDir::new().unwrap();
    write_empty_fragment_page(
        dir.path(),
        r##"<h2 id="x">X</h2><a href="#x">X</a><a name="y">anchor</a>"##,
    );
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"links":{"check_empty_fragments":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(!findings
        .iter()
        .any(|f| f["rule_id"] == "links/empty-fragment"));
}

#[test]
fn links_query_params() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    write_valid_page(dir.path(), "about/index.html", "About", "About", "/about/");
    // Overwrite index with a query-param link
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Home</title><link rel="canonical" href="https://example.com/"></head><body><h1>Home</h1><a href="/about/?ref=nav">About</a></body></html>"#,
    ).unwrap();
    let (json, code) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(findings
        .iter()
        .any(|f| f["rule_id"] == "links/query-params"));
    assert_eq!(code, 1);
}

#[test]
fn links_valid_internal_no_error() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    write_valid_page(dir.path(), "about/index.html", "About", "About", "/about/");
    // Overwrite with a valid link
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Home</title><link rel="canonical" href="https://example.com/"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Home</h1><a href="/about/">About</a></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let (json, code) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(!findings.iter().any(|f| f["rule_id"] == "links/broken"));
    assert_eq!(code, 0);
}

// ==========================================================================
// Security checks
// ==========================================================================

#[test]
fn security_target_blank_noopener() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><h1>Test</h1><a href="https://ext.com" target="_blank">External</a><a href="https://safe.com" target="_blank" rel="noopener">Safe</a></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    let target_blank: Vec<_> = findings
        .iter()
        .filter(|f| f["rule_id"] == "security/target-blank-noopener")
        .collect();
    assert_eq!(target_blank.len(), 1, "Only the one without rel=noopener");
}

#[test]
fn security_mixed_content() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><h1>Test</h1><img src="http://insecure.com/img.jpg" alt="mixed"><img src="https://secure.com/img.jpg" alt="fine"></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    let mixed: Vec<_> = findings
        .iter()
        .filter(|f| f["rule_id"] == "security/mixed-content")
        .collect();
    assert_eq!(mixed.len(), 1, "Only the http:// image");
}

#[test]
fn security_inline_scripts() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><h1>Test</h1><script>alert(1);</script><script type="application/ld+json">{"@type":"test"}</script></body></html>"#,
    ).unwrap();
    // inline scripts warning is off by default; need a config file to enable it
    // Enable security checks via config-stdin (which doesn't toggle inline scripts)
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"security":{"check_target_blank":true,"check_mixed_content":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    // Default security config doesn't enable warn_inline_scripts
    let inline: Vec<_> = findings
        .iter()
        .filter(|f| f["rule_id"] == "security/inline-scripts")
        .collect();
    assert!(inline.is_empty(), "warn_inline_scripts defaults to false");
}

// ==========================================================================
// Structured data checks
// ==========================================================================

#[test]
fn structured_data_invalid_json() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"><script type="application/ld+json">{bad json}</script></head><body><h1>Test</h1></body></html>"#,
    ).unwrap();
    let (json, code) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"structured_data":{"check_json_ld":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(findings
        .iter()
        .any(|f| f["rule_id"] == "structured-data/invalid-json"));
    assert_eq!(code, 1);
}

#[test]
fn structured_data_empty_script() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"><script type="application/ld+json">  </script></head><body><h1>Test</h1></body></html>"#,
    ).unwrap();
    let (json, code) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"structured_data":{"check_json_ld":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(findings
        .iter()
        .any(|f| f["rule_id"] == "structured-data/empty"));
    assert_eq!(code, 1);
}

#[test]
fn structured_data_valid_json_ld() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"><script type="application/ld+json">{"@context":"https://schema.org","@type":"WebPage"}</script></head><body><h1>Test</h1></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"structured_data":{"check_json_ld":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(!findings.iter().any(|f| f["rule_id"]
        .as_str()
        .unwrap()
        .starts_with("structured-data/")));
}

// ==========================================================================
// Content quality checks
// ==========================================================================

#[test]
fn content_quality_duplicate_titles() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Same Title", "Home", "/");
    write_valid_page(
        dir.path(),
        "about/index.html",
        "Same Title",
        "About",
        "/about/",
    );
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"content_quality":{"detect_duplicate_titles":true,"detect_duplicate_descriptions":true,"detect_duplicate_h1":true,"detect_duplicate_pages":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(findings
        .iter()
        .any(|f| f["rule_id"] == "content/duplicate-title"));
}

#[test]
fn content_quality_unique_titles_no_warning() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    write_valid_page(dir.path(), "about/index.html", "About", "About", "/about/");
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"content_quality":{"detect_duplicate_titles":true,"detect_duplicate_descriptions":true,"detect_duplicate_h1":true,"detect_duplicate_pages":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(!findings
        .iter()
        .any(|f| f["rule_id"] == "content/duplicate-title"));
}

// ==========================================================================
// Assets checks
// ==========================================================================

#[test]
fn assets_broken_img() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><h1>Test</h1><img src="/missing.jpg" alt="gone"></body></html>"#,
    ).unwrap();
    let (json, code) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"assets":{"check_broken_assets":true,"check_image_dimensions":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(findings.iter().any(|f| f["rule_id"] == "assets/broken"));
    assert_eq!(code, 1);
}

#[test]
fn assets_img_dimensions_missing() {
    let dir = TempDir::new().unwrap();
    // Create a real image file so it's not reported as broken
    fs::write(dir.path().join("photo.jpg"), "fake image").unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><h1>Test</h1><img src="/photo.jpg" alt="photo"><img src="/photo.jpg" alt="sized" width="100" height="100"></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"assets":{"check_broken_assets":true,"check_image_dimensions":true},"images":{"check_missing_dimensions":false}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    let dim_findings: Vec<_> = findings
        .iter()
        .filter(|f| f["rule_id"] == "assets/img-dimensions")
        .collect();
    assert_eq!(dim_findings.len(), 1, "Only the img without width/height");
}

#[test]
fn assets_existing_img_no_broken_error() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("photo.jpg"), "fake image data").unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><h1>Test</h1><img src="/photo.jpg" alt="exists" width="100" height="100"></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"assets":{"check_broken_assets":true,"check_image_dimensions":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings.iter().any(|f| f["rule_id"] == "assets/broken"),
        "Existing asset should not be broken"
    );
}

// ==========================================================================
// Robots.txt checks
// ==========================================================================

#[test]
fn robots_txt_missing_when_required() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"robots_txt":{"require":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(findings
        .iter()
        .any(|f| f["rule_id"] == "robots-txt/missing"));
}

#[test]
fn robots_txt_no_sitemap_link() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    fs::write(dir.path().join("robots.txt"), "User-agent: *\nAllow: /\n").unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"robots_txt":{"require":true,"require_sitemap_link":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(findings
        .iter()
        .any(|f| f["rule_id"] == "robots-txt/no-sitemap"));
}

#[test]
fn robots_txt_with_sitemap_ok() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    fs::write(
        dir.path().join("robots.txt"),
        "User-agent: *\nAllow: /\nSitemap: https://example.com/sitemap.xml\n",
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"robots_txt":{"require":true,"require_sitemap_link":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(!findings
        .iter()
        .any(|f| f["rule_id"].as_str().unwrap().starts_with("robots-txt/")));
}

#[test]
fn robots_txt_empty_disallow_is_not_disallow_all() {
    // "Disallow:" with an empty value means "allow everything" per RFC 9309.
    // It must NOT trigger the disallow-all error.
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    fs::write(
        dir.path().join("robots.txt"),
        "User-agent: *\nDisallow:\n\nSitemap: https://example.com/sitemap.xml\n",
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"robots_txt":{"check_disallow_all":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"] == "robots-txt/disallow-all"),
        "Empty Disallow: must not trigger disallow-all, got: {:?}",
        findings
    );
}

#[test]
fn robots_txt_disallow_slash_is_disallow_all() {
    // "Disallow: /" must still trigger the disallow-all error.
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    fs::write(
        dir.path().join("robots.txt"),
        "User-agent: *\nDisallow: /\n",
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"robots_txt":{"check_disallow_all":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "robots-txt/disallow-all"),
        "Disallow: / must trigger disallow-all"
    );
}

// ==========================================================================
// Edge cases: empty file, whitespace, malformed HTML
// ==========================================================================

#[test]
fn edge_case_empty_file() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("index.html"), "").unwrap();
    let (json, code) = run_audit_json(dir.path(), "{}");
    let findings = json["findings"].as_array().unwrap();
    // Empty file should trigger many missing checks
    let rule_ids: Vec<&str> = findings
        .iter()
        .map(|f| f["rule_id"].as_str().unwrap())
        .collect();
    assert!(rule_ids.contains(&"canonical/missing"));
    assert!(rule_ids.contains(&"document/lang-missing"));
    assert!(rule_ids.contains(&"document/title-missing"));
    // headings/h1-missing setzt voraus, dass es ueberhaupt Ueberschriften
    // gibt. Eine leere Datei hat keine Gliederung, der sie fehlen koennte --
    // sie meldet document/title-missing und, seit a11y-rules 0.27, statt
    // landmarks/main-missing den Befund headings/none (weder Ueberschriften noch
    // main-Landmark noch Sprunglink).
    assert!(rule_ids.contains(&"headings/none"));
    assert_eq!(code, 1);
    // Should NOT crash
}

#[test]
fn edge_case_whitespace_only_file() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("index.html"), "   \n\n  \n").unwrap();
    let (_json, code) = run_audit_json(dir.path(), "{}");
    // Should not crash, should have errors
    assert_eq!(code, 1);
}

#[test]
fn edge_case_malformed_html() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><title>Malformed</title><link rel="canonical" href="https://example.com/"></head><body><h1>OK</h1><p>Unclosed <div>mismatched</span></body></html>"#,
    ).unwrap();
    // Should not crash; scraper is tolerant of malformed HTML
    let (_json, _code) =
        run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
}

#[test]
fn edge_case_no_doctype() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<html><head><title>No DOCTYPE</title></head><body><h1>Test</h1></body></html>"#,
    )
    .unwrap();
    let (json, code) = run_audit_json(dir.path(), "{}");
    let findings = json["findings"].as_array().unwrap();
    // Should detect missing lang and canonical at minimum
    let rule_ids: Vec<&str> = findings
        .iter()
        .map(|f| f["rule_id"].as_str().unwrap())
        .collect();
    assert!(rule_ids.contains(&"document/lang-missing"));
    assert!(rule_ids.contains(&"canonical/missing"));
    assert_eq!(code, 1);
}

// ==========================================================================
// CLI flags: --strict
// ==========================================================================

#[test]
fn strict_mode_warnings_become_errors() {
    let dir = TempDir::new().unwrap();
    // Eine Seite mit genau einem Warnbefund: doppelte ID (medium), auf die ein
    // aria-describedby zeigt -- ohne Verweis waere sie seit a11y-rules 0.12
    // kein Befund. Zwei h1 taugen dafuer nicht -- der Kern stuft
    // headings/h1-multiple als low ein, weil mehrere h1 in HTML zulaessig sind.
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1 aria-describedby="x">Test</h1><div id="x">A</div><div id="x">B</div></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    // Without strict: exit 0 (only warnings)
    let (_, _, code_normal) = run_audit(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"format":"json","html_validation":{"enabled":false},"error_pages":{"enabled":false}}"#,
    );
    assert_eq!(code_normal, 0, "Warnings should exit 0 without strict");

    // With strict: exit 1
    let (_, _, code_strict) = run_audit(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"strict":true,"format":"json"}"#,
    );
    assert_eq!(code_strict, 1, "Warnings should exit 1 with strict");
}

// ==========================================================================
// CLI: --format json produces valid JSON
// ==========================================================================

#[test]
fn json_output_structure() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    let (json, _) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    assert!(json["findings"].is_array(), "findings should be array");
    assert!(json["summary"].is_object(), "summary should be object");
    assert!(json["summary"]["errors"].is_number());
    assert!(json["summary"]["warnings"].is_number());
    assert!(json["summary"]["files_checked"].is_number());
    assert_eq!(json["summary"]["files_checked"].as_u64().unwrap(), 1);
}

// ==========================================================================
// CLI: exit code 2 on bad dist path
// ==========================================================================

#[test]
fn exit_code_2_on_bad_dist_path() {
    let (_, stderr, code) = run_audit(Path::new("/nonexistent/dist/path"), "{}");
    assert_eq!(code, 2);
    assert!(stderr.contains("does not exist") || stderr.contains("Error"));
}

// ==========================================================================
// Include/Exclude glob filters
// ==========================================================================

#[test]
fn exclude_glob_skips_files() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    // Create a bad page
    fs::write(
        dir.path().join("bad.html"),
        r#"<!DOCTYPE html><html><head><title></title></head><body></body></html>"#,
    )
    .unwrap();
    // Exclude bad.html
    let (json, code) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"filters":{"exclude":["bad.html"]}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    // bad.html should be excluded, so no findings from it
    assert!(
        !findings
            .iter()
            .any(|f| f["location"]["file"].as_str().unwrap() == "bad.html"),
        "Excluded file should not have findings"
    );
    assert_eq!(code, 0);
}

#[test]
fn config_exclude_filters_files() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    // Create pages that should be excluded via config
    fs::write(
        dir.path().join("404.html"),
        r#"<!DOCTYPE html><html><head><title>Not Found</title></head><body><h1>404</h1></body></html>"#,
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("drafts")).unwrap();
    fs::write(
        dir.path().join("drafts/index.html"),
        r#"<!DOCTYPE html><html><head><title>Draft</title></head><body><h1>Draft</h1></body></html>"#,
    )
    .unwrap();
    // Config excludes 404.html and drafts/**
    let (json, code) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"filters":{"exclude":["404.html","drafts/**"]},"error_pages":{"enabled":false}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings
            .iter()
            .any(|f| f["location"]["file"].as_str().unwrap().contains("404")),
        "Config-excluded 404.html should not have findings"
    );
    assert!(
        !findings
            .iter()
            .any(|f| f["location"]["file"].as_str().unwrap().contains("drafts")),
        "Config-excluded drafts/** should not have findings"
    );
    assert_eq!(code, 0);
}

#[test]
fn include_glob_limits_files() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    // bad page in another dir
    fs::create_dir_all(dir.path().join("blog")).unwrap();
    fs::write(
        dir.path().join("blog/index.html"),
        r#"<!DOCTYPE html><html><head><title></title></head><body></body></html>"#,
    )
    .unwrap();
    // Include only index.html at root
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"filters":{"include":["index.html"]}}"#,
    );
    let summary = &json["summary"];
    assert_eq!(summary["files_checked"].as_u64().unwrap(), 1);
}

// ==========================================================================
// Sitemap checks
// ==========================================================================

#[test]
fn sitemap_missing_when_required() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    let (json, code) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"sitemap":{"require":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(findings.iter().any(|f| f["rule_id"] == "sitemap/missing"));
    assert_eq!(code, 1);
}

#[test]
fn sitemap_stale_entry() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    // Sitemap references a page that doesn't exist
    fs::write(
        dir.path().join("sitemap.xml"),
        r#"<?xml version="1.0" encoding="UTF-8"?><urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9"><url><loc>https://example.com/</loc></url><url><loc>https://example.com/deleted-page/</loc></url></urlset>"#,
    ).unwrap();
    let (json, _) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(findings
        .iter()
        .any(|f| f["rule_id"] == "sitemap/entry-not-in-dist"));
}

#[test]
fn sitemap_entry_suppressed_by_known_routes() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    // Sitemap references an SSR route that never produces a static file in dist/
    fs::write(
        dir.path().join("sitemap.xml"),
        r#"<?xml version="1.0" encoding="UTF-8"?><urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9"><url><loc>https://example.com/</loc></url><url><loc>https://example.com/dashboard/</loc></url></urlset>"#,
    ).unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"links":{"known_routes":["/dashboard/"]}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"] == "sitemap/entry-not-in-dist"),
        "Known dynamic route in sitemap should not be reported as a stale entry"
    );
}

#[test]
fn sitemap_parse_error_reported() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    fs::write(
        dir.path().join("sitemap.xml"),
        r#"<?xml version="1.0" encoding="UTF-8"?><urlset><url><loc>https://example.com/</loc></url"#,
    )
    .unwrap();

    let (json, code) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"sitemap":{"require":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(findings
        .iter()
        .any(|f| f["rule_id"] == "sitemap/parse-error"));
    assert_eq!(
        code, 1,
        "With sitemap.require=true parse errors should fail"
    );
}

#[test]
fn no_sitemap_check_via_config() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    let (json, code) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"sitemap":{"require":false,"canonical_must_be_in_sitemap":false,"forbid_noncanonical_in_sitemap":false,"entries_must_exist_in_dist":false}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(!findings
        .iter()
        .any(|f| f["rule_id"].as_str().unwrap().starts_with("sitemap/")));
    assert_eq!(code, 0);
}

// ==========================================================================
// Max-errors cap
// ==========================================================================

#[test]
fn max_errors_caps_output() {
    let dir = TempDir::new().unwrap();
    // Create a page with many errors (missing lang, title, viewport, canonical = 4+ errors)
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html><head></head><body><img src="/a.jpg"><img src="/b.jpg"><a href="/x/"></a><button></button><input type="text" name="q"></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(dir.path(), r#"{"max_errors":2}"#);
    let findings = json["findings"].as_array().unwrap();
    let error_count = findings.iter().filter(|f| f["severity"] == "high").count();
    // With --max-errors=2, at most 2 errors
    assert!(
        error_count <= 2,
        "Should have at most 2 errors, got {}",
        error_count
    );
}

#[test]
fn max_errors_exact_count() {
    let dir = TempDir::new().unwrap();
    // Create many pages each with a broken link (all discovered in a single check_all run)
    // This ensures the post-processing cap works even when one check returns many errors
    for i in 0..5 {
        let page_dir = dir.path().join(format!("page{}", i));
        fs::create_dir_all(&page_dir).unwrap();
        fs::write(
            page_dir.join("index.html"),
            format!(
                r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Page {i}</title>
  <link rel="canonical" href="https://example.com/page{i}/">
</head>
<body>
  <h1>Page {i}</h1>
  <a href="/nonexistent{i}/">broken</a>
</body>
</html>"#
            ),
        )
        .unwrap();
    }
    // Also add root page
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");

    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"max_errors":2}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    let error_count = findings.iter().filter(|f| f["severity"] == "high").count();
    assert!(
        error_count <= 2,
        "With --max-errors=2, should have at most 2 errors, got {}",
        error_count
    );
}

#[test]
fn max_errors_truncated_in_json() {
    let dir = TempDir::new().unwrap();
    // Create multiple pages that each produce errors in the same check module (seo)
    for i in 0..5 {
        let page_dir = dir.path().join(format!("p{}", i));
        fs::create_dir_all(&page_dir).unwrap();
        // Each page missing canonical = 1 error each from seo::check_all
        fs::write(
            page_dir.join("index.html"),
            format!(
                r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Page {i}</title>
</head>
<body><h1>Page {i}</h1></body>
</html>"#
            ),
        )
        .unwrap();
    }

    let (json, _) = run_audit_json(dir.path(), r#"{"max_errors":1}"#);
    let findings = json["findings"].as_array().unwrap();
    let error_count = findings.iter().filter(|f| f["severity"] == "high").count();
    // The seo check runs in parallel and returns 5 errors,
    // then the post-processing caps to exactly 1
    assert!(
        error_count <= 1,
        "With --max-errors=1, should have at most 1 error, got {}",
        error_count
    );
    // truncated should be true when errors were actually removed
    if error_count == 1 {
        assert!(
            json["summary"]["truncated"].as_bool().unwrap_or(false),
            "Summary should indicate truncation when errors were capped"
        );
    }
}

#[test]
fn max_errors_respects_severity_overrides_before_early_stop() {
    let fixture_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/bad");
    let (json, _code) = run_audit_json(
        &fixture_path,
        r#"{"max_errors":1,"severity":{"canonical/missing":"off"}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings.is_empty(),
        "max_errors should not hide unrelated findings after severity override"
    );
    assert!(
        !findings.iter().any(|f| f["rule_id"] == "canonical/missing"),
        "severity=off must still suppress canonical/missing"
    );
}

#[test]
fn config_validation_rejects_zero_max_errors() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    let (_stdout, stderr, code) = run_audit(dir.path(), r#"{"max_errors":0}"#);
    assert_eq!(code, 2);
    assert!(stderr.contains("max_errors must be greater than 0"));
}

#[test]
fn config_validation_rejects_invalid_external_links_settings() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    let (_stdout, stderr, code) = run_audit(
        dir.path(),
        r#"{"external_links":{"enabled":true,"timeout_ms":0,"max_concurrent":10}}"#,
    );
    assert_eq!(code, 2);
    assert!(stderr.contains("external_links.timeout_ms must be greater than 0"));
}

// ==========================================================================
// Config file auto-discovery
// ==========================================================================

// ==========================================================================
// Config file loading (explicit)
// ==========================================================================

#[test]
fn config_disables_checks() {
    let dir = TempDir::new().unwrap();
    // Page with missing lang - normally an error
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><h1>Test</h1></body></html>"#,
    ).unwrap();
    // Config that disables lang check
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"html_basics":{"lang_attr_required":false}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"] == "document/lang-missing"),
        "Disabled check should not fire"
    );
}

// ==========================================================================
// Snapshot test: text output format
// ==========================================================================

#[test]
fn text_output_format_structure() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    let (stdout, _, code) = run_audit(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    assert_eq!(code, 0);
    assert!(stdout.contains("All checks passed") || stdout.contains("Errors: 0"));
}

#[test]
fn text_output_with_errors() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("index.html"), "").unwrap();
    let (stdout, _, code) = run_audit(dir.path(), "{}");
    assert_eq!(code, 1);
    assert!(
        stdout.contains("[FAIL]") && stdout.contains("Errors:"),
        "Output should contain the Runemark failure verdict and error metric"
    );
    assert!(
        stdout.contains("Files:"),
        "Output should mention the checked-file metric"
    );
}

#[test]
fn text_output_includes_top_issues_when_many_findings() {
    // Generate enough empty pages to exceed the 20-finding threshold
    // and trigger the "Top issues" summary block.
    let dir = TempDir::new().unwrap();
    for i in 0..15 {
        let sub = dir.path().join(format!("p{}", i));
        fs::create_dir_all(&sub).unwrap();
        fs::write(sub.join("index.html"), "").unwrap();
    }
    let (stdout, _, _) = run_audit(dir.path(), "{}");
    assert!(
        stdout.contains("Top issue rules:"),
        "Should include Runemark's top-rule summary when finding count exceeds threshold"
    );
}

#[test]
fn text_output_skips_top_issues_when_few_findings() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("index.html"), "").unwrap();
    let (stdout, _, _) = run_audit(dir.path(), "{}");
    assert!(
        !stdout.contains("Top issue rules:"),
        "Should not include Runemark's top-rule summary for small result sets"
    );
}

// ==========================================================================
// JSON snapshot test: verify structure of findings
// ==========================================================================

#[test]
fn json_finding_structure() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("index.html"), "").unwrap();
    let (json, _) = run_audit_json(dir.path(), "{}");
    let findings = json["findings"].as_array().unwrap();
    assert!(!findings.is_empty());
    let f = &findings[0];
    // Zwei Achsen, kein zusammengefasster Level: outcome sagt, wie sicher die
    // Aussage ist, severity, wie schwer das Problem wiegt.
    assert!(
        f["level"].is_null(),
        "level ist durch outcome + severity ersetzt"
    );
    assert!(f["outcome"].is_string());
    assert!(f["severity"].is_string());
    assert!(f["rule_id"].is_string());
    assert!(f["location"]["file"].is_string());
    assert!(f["message"].is_string());
    assert!(f["help"].is_string());
}

/// Eine heuristisch belegte Regel liefert `review`, nicht `fail` mit
/// abgesenkter Gewissheit — eine dritte Achse gibt es bewusst nicht.
#[test]
fn json_heuristische_regel_liefert_review() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><title>T</title></head><body><h1>T</h1><img src="a.png" alt="image"></body></html>"#,
    )
    .unwrap();
    let (json, _) = run_audit_json(dir.path(), r#"{"a11y":{"invalid_img_alt":true}}"#);
    let findings = json["findings"].as_array().unwrap();
    let alt = findings
        .iter()
        .find(|f| f["rule_id"] == "images/alt-suspicious");
    if let Some(alt) = alt {
        assert_eq!(alt["outcome"], "review");
        assert_ne!(alt["severity"], "high", "Review traegt hoechstens Medium");
    }
}

// ==========================================================================
// Assets: require_hashed_filenames
// ==========================================================================

#[test]
fn assets_unhashed_filename_warns() {
    let dir = TempDir::new().unwrap();
    // Page references a script without hash in filename
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Test</title>
  <link rel="canonical" href="https://example.com/">
  <link rel="stylesheet" href="/styles/main.css">
</head>
<body>
  <h1>Test</h1>
  <script src="/js/app.js"></script>
</body>
</html>"#,
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("styles")).unwrap();
    fs::write(dir.path().join("styles/main.css"), "body {}").unwrap();
    fs::create_dir_all(dir.path().join("js")).unwrap();
    fs::write(dir.path().join("js/app.js"), "console.log('hi')").unwrap();

    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"assets":{"require_hashed_filenames":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    let unhashed: Vec<_> = findings
        .iter()
        .filter(|f| f["rule_id"] == "assets/unhashed-filename")
        .collect();
    assert_eq!(
        unhashed.len(),
        2,
        "Should warn for both unhashed JS and CSS"
    );
}

#[test]
fn assets_hashed_filename_no_warning() {
    let dir = TempDir::new().unwrap();
    // Page references assets WITH hashed filenames
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Test</title>
  <link rel="canonical" href="https://example.com/">
  <link rel="stylesheet" href="/_astro/style.DfQ4EE2a.css">
</head>
<body>
  <h1>Test</h1>
  <script src="/_astro/main.a1b2c3d4.js"></script>
</body>
</html>"#,
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("_astro")).unwrap();
    fs::write(dir.path().join("_astro/style.DfQ4EE2a.css"), "body {}").unwrap();
    fs::write(
        dir.path().join("_astro/main.a1b2c3d4.js"),
        "console.log('hi')",
    )
    .unwrap();

    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"assets":{"require_hashed_filenames":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"] == "assets/unhashed-filename"),
        "Hashed filenames should not trigger warning"
    );
}

#[test]
fn assets_astro_directory_treated_as_hashed() {
    // Even when the filename itself looks unhashed, files under /_astro/
    // are Astro's hashed bundle output and should not be flagged.
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Test</title>
  <link rel="canonical" href="https://example.com/">
  <link rel="stylesheet" href="/_astro/main.css">
</head>
<body>
  <h1>Test</h1>
  <script src="/_astro/main.js"></script>
</body>
</html>"#,
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("_astro")).unwrap();
    fs::write(dir.path().join("_astro/main.css"), "body {}").unwrap();
    fs::write(dir.path().join("_astro/main.js"), "console.log('hi')").unwrap();

    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"assets":{"require_hashed_filenames":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"] == "assets/unhashed-filename"),
        "Assets under /_astro/ should be treated as hashed"
    );
}

// ==========================================================================
// External links checking
// ==========================================================================

#[test]
fn external_links_disabled_by_default() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><h1>Test</h1><a href="https://httpstat.us/404">Bad</a></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings.iter().any(|f| f["rule_id"]
            .as_str()
            .unwrap()
            .starts_with("external-links/")),
        "External link checks should not run when disabled (default)"
    );
}

#[test]
fn external_links_no_findings_when_no_external_links() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><h1>Test</h1><a href="/about/">Internal</a></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"external_links":{"enabled":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings.iter().any(|f| f["rule_id"]
            .as_str()
            .unwrap()
            .starts_with("external-links/")),
        "No external link findings when page has no external links"
    );
}

// ==========================================================================
// Meta description: length check decoupled from required
// ==========================================================================

#[test]
fn meta_description_length_checked_even_when_not_required() {
    let dir = TempDir::new().unwrap();
    // Page with a too-long description, but description is NOT required
    let long_desc = "A".repeat(200);
    fs::write(
        dir.path().join("index.html"),
        format!(
            r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Test</title>
  <meta name="description" content="{long_desc}">
  <link rel="canonical" href="https://example.com/">
</head>
<body><h1>Test</h1></body>
</html>"#
        ),
    )
    .unwrap();

    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"html_basics":{"meta_description_required":false,"meta_description_max_length":160}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "html/meta-description-too-long"),
        "Length should be checked even when meta_description_required = false"
    );
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"] == "html/meta-description-missing"),
        "Should NOT warn about missing description when required = false"
    );
}

#[test]
fn meta_description_missing_no_warning_when_not_required() {
    let dir = TempDir::new().unwrap();
    // Page WITHOUT description, and required = false
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Test</title>
  <link rel="canonical" href="https://example.com/">
</head>
<body><h1>Test</h1></body>
</html>"#,
    )
    .unwrap();

    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"html_basics":{"meta_description_required":false}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"] == "html/meta-description-missing"),
        "Should NOT warn about missing description when required = false"
    );
}

// ==========================================================================
// Severity mapping
// ==========================================================================

#[test]
fn severity_mapping_downgrades_error_to_warning() {
    let dir = TempDir::new().unwrap();
    // Page missing lang (normally an error)
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Test</h1></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let (json, code) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"severity":{"document/lang-missing":"warning"}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    let lang = findings
        .iter()
        .find(|f| f["rule_id"] == "document/lang-missing");
    assert!(lang.is_some(), "Should still report lang-missing");
    assert_eq!(
        lang.unwrap()["severity"],
        "medium",
        "Severity should be downgraded to warning"
    );
    // Without --strict, warnings don't cause exit code 1
    assert_eq!(code, 0, "Downgraded to warning should not cause error exit");
}

#[test]
fn severity_mapping_off_suppresses_finding() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Test</h1></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let (json, code) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"severity":{"document/lang-missing":"off"}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"] == "document/lang-missing"),
        "Rule with severity=off should be suppressed entirely"
    );
    assert_eq!(code, 0, "No errors should mean exit code 0");
}

#[test]
fn severity_mapping_upgrades_warning_to_error() {
    let dir = TempDir::new().unwrap();
    let long_title = "A".repeat(80);
    fs::write(
        dir.path().join("index.html"),
        format!(
            r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>{long_title}</title>
  <link rel="canonical" href="https://example.com/">
</head>
<body><h1>Test</h1></body>
</html>"#
        ),
    )
    .unwrap();
    let (json, code) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"severity":{"html/title-too-long":"error"}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    let title = findings
        .iter()
        .find(|f| f["rule_id"] == "html/title-too-long");
    assert!(title.is_some(), "Should still report title-too-long");
    assert_eq!(
        title.unwrap()["severity"],
        "high",
        "Severity should be upgraded to error"
    );
    assert_eq!(code, 1, "Upgraded to error should cause exit code 1");
}

// ==========================================================================
// Structured data: semantic checks
// ==========================================================================

#[test]
fn structured_data_missing_context() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Test</title>
  <link rel="canonical" href="https://example.com/">
  <script type="application/ld+json">{"@type": "Article", "headline": "Test"}</script>
</head>
<body><h1>Test</h1></body>
</html>"#,
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"structured_data":{"check_json_ld":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "structured-data/missing-context"),
        "Should warn about missing @context"
    );
}

#[test]
fn structured_data_missing_required_property() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Test</title>
  <link rel="canonical" href="https://example.com/">
  <script type="application/ld+json">{"@context": "https://schema.org", "@type": "Product", "offers": {"@type": "Offer", "price": "10", "priceCurrency": "EUR"}}</script>
</head>
<body><h1>Test</h1></body>
</html>"#,
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"structured_data":{"check_json_ld":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "structured-data/missing-property"
                && f["message"].as_str().unwrap_or("").contains("'name'")),
        "Should warn about missing 'name' for Product type"
    );
}

/// web-checks 0.4 (Google's tables): Article has no required properties, so a
/// missing `headline` is no longer a `missing-property` finding.
#[test]
fn structured_data_article_headline_is_not_required() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"><script type="application/ld+json">{"@context": "https://schema.org", "@type": "Article"}</script></head><body><h1>Test</h1></body></html>"#,
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"structured_data":{"check_json_ld":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(!findings
        .iter()
        .any(|f| f["rule_id"] == "structured-data/missing-property"));
}

/// web-checks 0.4: a top-level array is expanded into its nodes instead of
/// counting as a missing @context, and a breadcrumb name may come from
/// `item.name`.
#[test]
fn structured_data_top_level_array_and_breadcrumb_item_name() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"><script type="application/ld+json">[{"@context": "https://schema.org", "@type": "BreadcrumbList", "itemListElement": [{"@type": "ListItem", "position": 1, "item": {"@id": "https://example.com/", "name": "Home"}}, {"@type": "ListItem", "position": 2, "name": "Page"}]}]</script></head><body><h1>Test</h1></body></html>"#,
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"structured_data":{"check_json_ld":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    let ids: Vec<&str> = findings
        .iter()
        .filter_map(|f| f["rule_id"].as_str())
        .filter(|id| id.starts_with("structured-data/"))
        .collect();
    assert!(
        ids.is_empty(),
        "unexpected structured-data findings: {ids:?}"
    );
}

/// Issue #122: Google retired Sitelinks Searchbox (SearchAction) in Nov 2024,
/// so WebSite without potentialAction must not be flagged.
#[test]
fn structured_data_website_no_longer_requires_search_action() {
    let dir = TempDir::new().unwrap();
    let page = |canonical: &str| {
        format!(
            r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="{canonical}"><script type="application/ld+json">{{"@context": "https://schema.org", "@type": "WebSite", "name": "Example", "url": "https://example.com/"}}</script></head><body><h1>Test</h1></body></html>"#
        )
    };
    fs::write(dir.path().join("index.html"), page("https://example.com/")).unwrap();
    fs::create_dir_all(dir.path().join("about")).unwrap();
    fs::write(
        dir.path().join("about/index.html"),
        page("https://example.com/about/"),
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"structured_data":{"check_json_ld":true}}"#,
    );
    let files: Vec<&str> = json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule_id"] == "structured-data/website-missing-search-action")
        .filter_map(|f| f["location"]["file"].as_str())
        .collect();
    assert!(files.is_empty());
}

#[test]
fn structured_data_flags_relative_urls() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><title>Test</title><link rel="canonical" href="https://example.com/"><script type="application/ld+json">{"@context":"https://schema.org","@type":"Organization","name":"Example","url":"https://example.com/","logo":{"@type":"ImageObject","url":"/logo.png"}}</script></head><body><h1>Test</h1></body></html>"#,
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"structured_data":{"check_json_ld":true}}"#,
    );
    assert!(json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["rule_id"] == "structured-data/relative-url"));
}

#[test]
fn structured_data_valid_article_no_semantic_warning() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Test</title>
  <link rel="canonical" href="https://example.com/">
  <script type="application/ld+json">{"@context": "https://schema.org", "@type": "Article", "headline": "Test Article"}</script>
</head>
<body><h1>Test</h1></body>
</html>"#,
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"structured_data":{"check_json_ld":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings.iter().any(|f| {
            let rid = f["rule_id"].as_str().unwrap_or("");
            rid.starts_with("structured-data/missing") || rid == "structured-data/unusual-context"
        }),
        "Valid Article should produce no semantic warnings"
    );
}

#[test]
fn structured_data_duplicate_type_warns() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Test</title>
  <link rel="canonical" href="https://example.com/">
  <script type="application/ld+json">{"@context":"https://schema.org","@type":"Article","headline":"First"}</script>
  <script type="application/ld+json">{"@context":"https://schema.org","@type":"Article","headline":"Second"}</script>
</head>
<body><h1>Test</h1></body>
</html>"#,
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"structured_data":{"detect_duplicate_types":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "structured-data/duplicate-type"),
        "Should warn about duplicate Article @type on same page"
    );
}

#[test]
fn structured_data_different_types_no_warning() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Test</title>
  <link rel="canonical" href="https://example.com/">
  <script type="application/ld+json">{"@context":"https://schema.org","@type":"Article","headline":"Test"}</script>
  <script type="application/ld+json">{"@context":"https://schema.org","@type":"BreadcrumbList","itemListElement":[]}</script>
</head>
<body><h1>Test</h1></body>
</html>"#,
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"structured_data":{"detect_duplicate_types":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"] == "structured-data/duplicate-type"),
        "Different @types should not trigger duplicate warning"
    );
}

// ==========================================================================
// Innovative dist-only audits
// ==========================================================================

#[test]
fn i18n_audit_detects_route_lang_mismatch() {
    let dir = TempDir::new().unwrap();
    let de_dir = dir.path().join("de");
    fs::create_dir_all(&de_dir).unwrap();
    fs::write(
        de_dir.join("index.html"),
        r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Deutsch</title>
  <link rel="canonical" href="https://example.com/de/">
  <link rel="alternate" hreflang="en" href="https://example.com/de/">
</head>
<body><h1>Deutsch</h1></body>
</html>"#,
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"i18n_audit":{"enabled":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "i18n/lang-locale-mismatch"),
        "Should detect mismatch between /de/ route and lang='en'"
    );
}

#[test]
fn crawl_budget_detects_query_and_variant_links() {
    let dir = TempDir::new().unwrap();
    let about_dir = dir.path().join("about");
    fs::create_dir_all(&about_dir).unwrap();
    fs::write(
        about_dir.join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>About</title><link rel="canonical" href="https://example.com/about/"></head><body><h1>About</h1></body></html>"#,
    )
    .unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Home</title><link rel="canonical" href="https://example.com/"></head><body><h1>Home</h1><a href="/about/?ref=nav">About</a><a href="/about/index.html">About variant</a></body></html>"#,
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"crawl_budget":{"enabled":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(findings
        .iter()
        .any(|f| f["rule_id"] == "crawl-budget/query-variants"));
    assert!(findings
        .iter()
        .any(|f| f["rule_id"] == "crawl-budget/non-canonical-link-variant"));
}

#[test]
fn crawl_budget_ignores_files_and_non_http_links() {
    // `mailto:`, `tel:` and file links have no URL variants (#148).
    let dir = TempDir::new().unwrap();
    let about_dir = dir.path().join("about");
    fs::create_dir_all(&about_dir).unwrap();
    fs::write(
        about_dir.join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>About</title><link rel="canonical" href="https://example.com/about/"></head><body><h1>About</h1></body></html>"#,
    )
    .unwrap();
    fs::write(dir.path().join("doc.pdf"), "%PDF-1.4").unwrap();
    fs::write(
        dir.path().join("index.html"),
        r##"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Home</title><link rel="canonical" href="https://example.com/"></head><body><h1>Home</h1><a href="/about/">About</a><a href="/doc.pdf">PDF</a><a href="/vendor/diagram.svg">SVG</a><a href="mailto:info@example.com?subject=Hi">Mail</a><a href="tel:+491234">Call</a><a href="#main">Skip</a></body></html>"##,
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"crawl_budget":{"enabled":true},"url_normalization":{"trailing_slash":"always"}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(!findings.iter().any(|f| {
        f["rule_id"] == "crawl-budget/non-canonical-link-variant"
            || f["rule_id"] == "crawl-budget/query-variants"
    }));
}

#[test]
fn render_blocking_detects_sync_scripts_and_missing_connection_hints() {
    let dir = TempDir::new().unwrap();
    fs::create_dir_all(dir.path().join("styles")).unwrap();
    fs::write(dir.path().join("styles/main.css"), "body{}").unwrap();
    fs::create_dir_all(dir.path().join("js")).unwrap();
    fs::write(dir.path().join("js/app.js"), "console.log('x');").unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Home</title>
  <link rel="canonical" href="https://example.com/">
  <script src="/js/app.js"></script>
  <script src="https://cdn.jsdelivr.net/npm/alpinejs@3.x.x/dist/cdn.min.js"></script>
  <link rel="stylesheet" href="/styles/main.css">
</head>
<body><h1>Home</h1></body>
</html>"#,
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"render_blocking":{"enabled":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(findings
        .iter()
        .any(|f| f["rule_id"] == "render-blocking/sync-head-scripts"));
    assert!(findings
        .iter()
        .any(|f| f["rule_id"] == "render-blocking/missing-preconnect"));
}

#[test]
fn css_architecture_measures_route_payload_and_outliers() {
    let dir = TempDir::new().unwrap();
    fs::create_dir_all(dir.path().join("styles")).unwrap();
    fs::write(dir.path().join("styles/base.css"), vec![b'a'; 1024]).unwrap();
    fs::write(dir.path().join("styles/shop.css"), vec![b'b'; 24 * 1024]).unwrap();

    for (route, extra) in [
        ("index.html", ""),
        ("about/index.html", ""),
        (
            "shop/index.html",
            "<link rel=\"stylesheet\" href=\"/styles/shop.css\">",
        ),
    ] {
        let path = dir.path().join(route);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, format!(r#"<!doctype html><html lang="en"><head><title>Page</title><link rel="stylesheet" href="/styles/base.css">{extra}</head><body><h1>Page</h1></body></html>"#)).unwrap();
    }

    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"css_architecture":{"enabled":true,"max_route_kb":20,"min_outlier_kb":20,"outlier_factor":2}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(findings.iter().any(|finding| {
        finding["rule_id"] == "css-architecture/route-payload"
            && finding["location"]["file"] == "shop/index.html"
    }));
    assert!(findings.iter().any(|finding| {
        finding["rule_id"] == "css-architecture/route-outlier"
            && finding["location"]["file"] == "shop/index.html"
    }));
}

#[test]
fn privacy_security_detects_third_party_sri_and_consent_gaps() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Home</title>
  <link rel="canonical" href="https://example.com/">
  <script src="https://www.googletagmanager.com/gtm.js"></script>
  <script>window.inline = true;</script>
</head>
<body><h1>Home</h1></body>
</html>"#,
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"privacy_security":{"enabled":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(findings
        .iter()
        .any(|f| f["rule_id"] == "privacy-security/third-party-domains"));
    assert!(findings
        .iter()
        .any(|f| f["rule_id"] == "privacy-security/missing-sri-script"));
    assert!(findings
        .iter()
        .any(|f| f["rule_id"] == "privacy-security/csp-readiness-inline-script"));
    assert!(findings
        .iter()
        .any(|f| f["rule_id"] == "privacy-security/missing-consent-indicator"));
}

#[test]
fn privacy_security_inline_script_covered_by_meta_csp_hash_is_not_reported() {
    // A meta CSP that lists the sha256 of an inline script allows exactly that script (#146).
    let page = |csp: &str| {
        let dir = TempDir::new().unwrap();
        fs::write(
            dir.path().join("index.html"),
            format!(
                r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Home</title>
  <link rel="canonical" href="https://example.com/">
  {csp}
  <script>window.inline = true;</script>
  <script>window.other = true;</script>
</head>
<body><h1>Home</h1></body>
</html>"#
            ),
        )
        .unwrap();
        let (json, _) = run_audit_json(
            dir.path(),
            r#"{"site":{"base_url":"https://example.com"},"privacy_security":{"enabled":true}}"#,
        );
        json["findings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| f["rule_id"] == "privacy-security/csp-readiness-inline-script")
            .map(|f| f["message"].as_str().unwrap().to_string())
            .collect::<Vec<_>>()
    };
    let one = "sha256-5n2DSRDGaWy2SggN68iONM84vDSa6opmut5FktFmjLE=";
    // Only one of the two scripts is listed: the other is still reported.
    let found = page(&format!(
        r#"<meta http-equiv="Content-Security-Policy" content="default-src 'self'; script-src 'self' '{one}'">"#
    ));
    assert_eq!(found.len(), 1);
    assert!(found[0].starts_with("Found 1 inline script"), "{found:?}");
    // No meta CSP: both are reported.
    assert!(page("")[0].starts_with("Found 2 inline script"));
    // `unsafe-inline` alone is not a hash.
    assert_eq!(
        page(r#"<meta http-equiv="content-security-policy" content="script-src 'unsafe-inline'">"#)
            .len(),
        1
    );
}

#[test]
fn privacy_security_third_party_domains_count_only_loaded_resources() {
    // Hyperlinks and the canonical host are not resource loads (#152).
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Home</title>
  <link rel="canonical" href="https://canonical.example.net/">
  <link rel="alternate" hreflang="de" href="https://de.example.net/">
  <link rel="preconnect" href="https://fonts.example.org">
</head>
<body><h1>Home</h1>
<p><a href="https://pubmed.example.org/123/">Study</a></p>
<img src="/local.webp" srcset="https://cdn.example.org/a.webp 1x, https://img.example.org/a@2x.webp 2x" alt="">
</body>
</html>"#,
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"privacy_security":{"enabled":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    let finding = findings
        .iter()
        .find(|f| f["rule_id"] == "privacy-security/third-party-domains")
        .expect("third-party-domains finding");
    let message = finding["message"].as_str().unwrap();
    assert!(message.contains("3 third-party domain(s)"), "{message}");
    for host in ["fonts.example.org", "cdn.example.org", "img.example.org"] {
        assert!(message.contains(host), "{message}");
    }
    for host in [
        "pubmed.example.org",
        "canonical.example.net",
        "de.example.net",
    ] {
        assert!(!message.contains(host), "{message}");
    }

    // A page that only links out has no finding at all.
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Home</title><link rel="canonical" href="https://example.com/"></head><body><h1>Home</h1><a href="https://other.example.org/">Other</a></body></html>"#,
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"privacy_security":{"enabled":true}}"#,
    );
    assert!(!json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["rule_id"] == "privacy-security/third-party-domains"));
}

#[test]
fn structured_data_graph_detects_cross_page_conflicts() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Home</title>
  <link rel="canonical" href="https://example.com/">
  <script type="application/ld+json">{"@context":"https://schema.org","@id":"https://example.com/#org","@type":"Organization","name":"Example Org","url":"https://example.com/"}</script>
</head>
<body><h1>Home</h1></body>
</html>"#,
    )
    .unwrap();
    let about_dir = dir.path().join("about");
    fs::create_dir_all(&about_dir).unwrap();
    fs::write(
        about_dir.join("index.html"),
        r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>About</title>
  <link rel="canonical" href="https://example.com/about/">
  <script type="application/ld+json">{"@context":"https://schema.org","@id":"https://example.com/#org","@type":"Person","name":"Example Person","url":"https://example.com/missing/"}</script>
</head>
<body><h1>About</h1></body>
</html>"#,
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"structured_data_graph":{"enabled":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(findings
        .iter()
        .any(|f| f["rule_id"] == "structured-data-graph/type-conflict"));
    assert!(findings
        .iter()
        .any(|f| f["rule_id"] == "structured-data-graph/internal-url-missing"));
}

#[test]
fn structured_data_graph_accepts_main_entity_of_page_stub() {
    // #142: `mainEntityOfPage: {"@type": "WebPage", "@id": <this page>}` names the document the
    // markup sits on. It is not a dangling reference; a typed stub to another page still is.
    let dir = TempDir::new().unwrap();
    let post_dir = dir.path().join("artikel").join("post");
    fs::create_dir_all(&post_dir).unwrap();
    fs::write(
        post_dir.join("index.html"),
        r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Post</title>
  <link rel="canonical" href="https://example.com/artikel/post/">
  <script type="application/ld+json">{"@context":"https://schema.org","@graph":[{"@type":"BlogPosting","@id":"https://example.com/artikel/post/#article","headline":"Post","mainEntityOfPage":{"@type":"WebPage","@id":"https://example.com/artikel/post/"},"isPartOf":{"@type":"WebSite","@id":"https://example.com/elsewhere/"}}]}</script>
</head>
<body><h1>Post</h1></body>
</html>"#,
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"structured_data_graph":{"enabled":true}}"#,
    );
    let dangling: Vec<&str> = json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule_id"] == "structured-data-graph/dangling-id")
        .filter_map(|f| f["message"].as_str())
        .collect();
    assert!(
        !dangling
            .iter()
            .any(|m| m.contains("'https://example.com/artikel/post/'")),
        "self reference reported as dangling: {dangling:?}"
    );
    assert!(
        dangling
            .iter()
            .any(|m| m.contains("'https://example.com/elsewhere/'")),
        "typed stub to another page no longer reported: {dangling:?}"
    );
}

// ==========================================================================
// Canonical cluster detection
// ==========================================================================

#[test]
fn canonical_cluster_detected() {
    let dir = TempDir::new().unwrap();
    // Two pages sharing the same canonical URL
    let pages = dir.path().join("index.html");
    fs::write(
        &pages,
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Home</title><link rel="canonical" href="https://example.com/"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Home</h1></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let dup_dir = dir.path().join("duplicate");
    fs::create_dir_all(&dup_dir).unwrap();
    fs::write(
        dup_dir.join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Duplicate</title><link rel="canonical" href="https://example.com/"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Duplicate</h1></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let (json, code) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    assert_eq!(code, 0, "Clusters are warnings, not errors");
    let findings = json["findings"].as_array().unwrap();
    let cluster_findings: Vec<_> = findings
        .iter()
        .filter(|f| f["rule_id"] == "canonical/cluster")
        .collect();
    assert_eq!(
        cluster_findings.len(),
        2,
        "Both pages should get a cluster warning"
    );
}

#[test]
fn canonical_cluster_disabled() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Home</title><link rel="canonical" href="https://example.com/"></head><body><h1>Home</h1></body></html>"#,
    ).unwrap();
    let dup_dir = dir.path().join("duplicate");
    fs::create_dir_all(&dup_dir).unwrap();
    fs::write(
        dup_dir.join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Duplicate</title><link rel="canonical" href="https://example.com/"></head><body><h1>Duplicate</h1></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"canonical":{"detect_clusters":false}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings.iter().any(|f| f["rule_id"] == "canonical/cluster"),
        "Cluster detection should be suppressed when disabled"
    );
}

#[test]
fn canonical_no_cluster_when_unique() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Home</title><link rel="canonical" href="https://example.com/"></head><body><h1>Home</h1></body></html>"#,
    ).unwrap();
    let about_dir = dir.path().join("about");
    fs::create_dir_all(&about_dir).unwrap();
    fs::write(
        about_dir.join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>About</title><link rel="canonical" href="https://example.com/about/"></head><body><h1>About</h1></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings.iter().any(|f| f["rule_id"] == "canonical/cluster"),
        "Unique canonicals should not trigger cluster warning"
    );
}

// ==========================================================================
// Fragment check: percent-encoded umlauts (e.g. rehype-slug + MDX)
// ==========================================================================

#[test]
fn fragment_percent_encoded_umlaut_same_page() {
    // Href uses percent-encoded umlaut (%C3%A4 = ä), ID uses raw umlaut (rehype-slug behavior)
    let dir = TempDir::new().unwrap();
    // Build HTML with umlaut in ID but percent-encoded in href
    let html = "<!DOCTYPE html><html lang=\"de\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>Test</title><link rel=\"canonical\" href=\"https://example.com/\"></head><body><h1>Test</h1><a href=\"#n%C3%A4chste-schritte\">Link</a><h2 id=\"n\u{00E4}chste-schritte\">N\u{00E4}chste Schritte</h2></body></html>";
    fs::write(dir.path().join("index.html"), html).unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"links":{"check_fragments":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"] == "links/broken-fragment"),
        "Percent-encoded umlaut fragment should match decoded ID, findings: {:?}",
        findings
            .iter()
            .filter(|f| f["rule_id"] == "links/broken-fragment")
            .collect::<Vec<_>>()
    );
}

#[test]
fn fragment_percent_encoded_umlaut_cross_page() {
    let dir = TempDir::new().unwrap();
    // Page with umlaut heading (ü = \u{00FC})
    let target_dir = dir.path().join("target");
    fs::create_dir_all(&target_dir).unwrap();
    let target_html = "<!DOCTYPE html><html lang=\"de\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>Target</title><link rel=\"canonical\" href=\"https://example.com/target/\"></head><body><h1>Target</h1><h2 id=\"\u{00FC}ber-uns\">\u{00DC}ber uns</h2></body></html>";
    fs::write(target_dir.join("index.html"), target_html).unwrap();
    // Page linking to it with percent-encoded fragment (%C3%BC = ü)
    let home_html = "<!DOCTYPE html><html lang=\"de\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>Home</title><link rel=\"canonical\" href=\"https://example.com/\"></head><body><h1>Home</h1><a href=\"/target/#%C3%BCber-uns\">Link</a></body></html>";
    fs::write(dir.path().join("index.html"), home_html).unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"links":{"check_fragments":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"] == "links/broken-fragment"),
        "Cross-page percent-encoded umlaut fragment should match decoded ID"
    );
}

// ==========================================================================
// Presets
// ==========================================================================

#[test]
fn preset_strict_enables_documented_production_checks() {
    let dir = TempDir::new().unwrap();
    // Valid page but missing OG, structured data, skip-link etc.
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"preset":"strict"}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    // Strict should flag missing OG tags
    assert!(
        findings.iter().any(|f| f["rule_id"]
            .as_str()
            .unwrap_or("")
            .starts_with("opengraph/")),
        "Strict preset should enable opengraph checks"
    );
    // Strict should flag missing skip link
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "keyboard/skip-link-missing"),
        "Strict preset should enable skip-link check"
    );
}

#[test]
fn preset_relaxed_is_lenient() {
    let dir = TempDir::new().unwrap();
    // Page missing meta description — relaxed should not require it
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    let (json, code) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"preset":"relaxed"}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"] == "html/meta-description-missing"),
        "Relaxed preset should not require meta description"
    );
    assert_eq!(code, 0, "Relaxed preset on valid page should exit 0");
}

#[test]
fn preset_with_user_override() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    // Use strict preset but disable opengraph
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"preset":"strict","opengraph":{"require_og_title":false,"require_og_description":false,"require_og_image":false,"require_twitter_card":false,"require_og_type":false,"require_og_url":false,"og_image_absolute_url":false,"twitter_card_valid_values":false}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings.iter().any(|f| f["rule_id"]
            .as_str()
            .unwrap_or("")
            .starts_with("opengraph/")),
        "User override should disable opengraph even with strict preset"
    );
}

#[test]
fn preset_seo_is_supported() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    let (json, code) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"preset":"seo"}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert_eq!(code, 1, "SEO preset should run without config parse errors");
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "html/meta-description-missing"),
        "SEO preset should require meta descriptions"
    );
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "opengraph/title-missing"),
        "SEO preset should enable Open Graph checks"
    );
}

#[test]
fn preset_accessibility_is_supported() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    let (json, code) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"preset":"accessibility"}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert_eq!(
        code, 0,
        "Accessibility preset should run without config parse errors"
    );
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "keyboard/skip-link-missing"),
        "Accessibility preset should require skip links"
    );
}

#[test]
fn max_warnings_fails_when_threshold_exceeded() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>This title is intentionally much longer than sixty characters to trigger warning</title><link rel="canonical" href="https://example.com/"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Home</h1></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let (json, code) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"max_warnings":0,"error_pages":{"enabled":false}}"#,
    );
    assert_eq!(json["summary"]["warnings"].as_u64(), Some(1));
    assert_eq!(code, 1, "max_warnings=0 should fail on any warning");
}

#[test]
fn baseline_write_and_filter() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html><head><title></title></head><body><img src="/x.png"></body></html>"#,
    ).unwrap();
    let baseline_path = dir.path().join("baseline.json");
    let baseline_str = baseline_path.to_string_lossy().replace('\\', "/");

    let (_, _, write_code) = run_audit(
        dir.path(),
        &format!(
            r#"{{"format":"json","baseline":"{}","write_baseline":true}}"#,
            baseline_str
        ),
    );
    assert_eq!(write_code, 0, "writing a baseline should exit successfully");
    assert!(baseline_path.exists(), "baseline file should be written");

    let (json, code) = run_audit_json(dir.path(), &format!(r#"{{"baseline":"{}"}}"#, baseline_str));
    assert_eq!(
        json["findings"].as_array().unwrap().len(),
        0,
        "baseline should suppress existing findings"
    );
    assert_eq!(code, 0, "baseline-suppressed findings should not fail");
}

#[test]
fn hreflang_self_reference_not_checked_without_base_url() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Home</title>
  <link rel="canonical" href="https://example.com/">
  <link rel="alternate" hreflang="en" href="/">
</head>
<body><h1>Home</h1></body>
</html>"#,
    )
    .unwrap();

    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"hreflang":{"check_hreflang":true,"require_self_reference":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"] == "hreflang/no-self-reference"),
        "Self-reference hreflang check should be skipped without site.base_url"
    );
}

// ==========================================================================
// Fix suggestions in JSON output
// ==========================================================================

#[test]
fn json_suggestion_present_for_lang_missing() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><h1>Test</h1></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    let lang = findings
        .iter()
        .find(|f| f["rule_id"] == "document/lang-missing");
    assert!(lang.is_some());
    assert!(
        lang.unwrap()["suggestion"].is_string(),
        "document/lang-missing should have a suggestion"
    );
}

#[test]
fn benchmark_json_output() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"benchmark":true}"#,
    );
    assert!(
        json["benchmark"].is_object(),
        "benchmark should be present when enabled"
    );
    assert!(json["benchmark"]["total_ms"].is_number());
    assert!(json["benchmark"]["pages_checked"].is_number());
    assert!(json["benchmark"]["pages_per_second"].is_number());
    assert!(json["benchmark"]["discovery_ms"].is_number());
    assert!(json["benchmark"]["check_timings"].is_array());
}

#[test]
fn benchmark_absent_by_default() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    let (json, _) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    assert!(
        json.get("benchmark").is_none() || json["benchmark"].is_null(),
        "benchmark should not be present by default"
    );
}

#[test]
fn json_suggestion_absent_for_broken_link() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><h1>Test</h1><a href="/nonexistent/">Bad</a></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    let broken = findings.iter().find(|f| f["rule_id"] == "links/broken");
    assert!(broken.is_some());
    assert!(
        broken.unwrap().get("suggestion").is_none() || broken.unwrap()["suggestion"].is_null(),
        "links/broken should not have a suggestion"
    );
}

// ==========================================================================
// Go-live gate checks (#11)
// ==========================================================================

#[test]
fn golive_disabled_no_findings() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    let (json, code) = run_audit_json(
        dir.path(),
        r#"{"go_live":{"enabled":false},"site":{"base_url":"https://example.com"}}"#,
    );
    let rule_ids: Vec<&str> = json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["rule_id"].as_str().unwrap())
        .filter(|id| id.starts_with("golive/"))
        .collect();
    assert!(
        rule_ids.is_empty(),
        "go-live disabled should emit no golive findings"
    );
    assert_eq!(code, 0);
}

#[test]
fn golive_enabled_no_site_emits_config_error() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    let (json, code) = run_audit_json(dir.path(), r#"{"go_live":{"enabled":true}}"#);
    let rule_ids: Vec<&str> = json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["rule_id"].as_str().unwrap())
        .collect();
    assert!(
        rule_ids.contains(&"golive/config-missing-site"),
        "Should emit config-missing-site when no expected site, got: {:?}",
        rule_ids
    );
    assert_eq!(code, 1);
}

#[test]
fn golive_findings_ignore_severity_overrides() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    let (json, code) = run_audit_json(
        dir.path(),
        r#"{"go_live":{"enabled":true},"severity":{"golive/config-missing-site":"off"}}"#,
    );
    assert!(json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["rule_id"] == "golive/config-missing-site"));
    assert_eq!(code, 1);
}

#[test]
fn golive_noindex_fails_when_enabled() {
    let dir = TempDir::new().unwrap();
    let html = r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width,initial-scale=1">
  <meta name="robots" content="noindex">
  <title>Test</title>
  <link rel="canonical" href="https://prod.example.com/">
</head>
<body><h1>Test</h1></body>
</html>"#;
    fs::write(dir.path().join("index.html"), html).unwrap();
    let (json, code) = run_audit_json(
        dir.path(),
        r#"{"go_live":{"enabled":true},"site":{"base_url":"https://prod.example.com"}}"#,
    );
    let rule_ids: Vec<&str> = json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["rule_id"].as_str().unwrap())
        .collect();
    assert!(
        rule_ids.contains(&"golive/noindex"),
        "Should flag noindex pages"
    );
    assert_eq!(code, 1);
}

#[test]
fn golive_canonical_wrong_origin_fails() {
    let dir = TempDir::new().unwrap();
    let html = r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width,initial-scale=1">
  <title>Test</title>
  <link rel="canonical" href="https://staging.example.com/">
</head>
<body><h1>Test</h1></body>
</html>"#;
    fs::write(dir.path().join("index.html"), html).unwrap();
    let (json, code) = run_audit_json(
        dir.path(),
        r#"{"go_live":{"enabled":true},"site":{"base_url":"https://prod.example.com"}}"#,
    );
    let rule_ids: Vec<&str> = json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["rule_id"].as_str().unwrap())
        .collect();
    assert!(
        rule_ids.contains(&"golive/canonical-origin"),
        "Should flag canonical pointing to staging origin, got: {:?}",
        rule_ids
    );
    assert_eq!(code, 1);
}

#[test]
fn golive_forbidden_domain_in_link_fails() {
    let dir = TempDir::new().unwrap();
    let html = r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width,initial-scale=1">
  <title>Test</title>
  <link rel="canonical" href="https://prod.example.com/">
</head>
<body>
  <h1>Test</h1>
  <a href="https://staging.example.com/page">staging link</a>
</body>
</html>"#;
    fs::write(dir.path().join("index.html"), html).unwrap();
    let (json, code) = run_audit_json(
        dir.path(),
        r#"{"go_live":{"enabled":true,"forbidden_domains":["staging.example.com"]},"site":{"base_url":"https://prod.example.com"}}"#,
    );
    let rule_ids: Vec<&str> = json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["rule_id"].as_str().unwrap())
        .collect();
    assert!(
        rule_ids.contains(&"golive/forbidden-domain"),
        "Should flag forbidden domain in link, got: {:?}",
        rule_ids
    );
    assert_eq!(code, 1);
}

#[test]
fn golive_robots_txt_global_disallow_fails() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    fs::write(
        dir.path().join("robots.txt"),
        "User-agent: *\nDisallow: /\n",
    )
    .unwrap();
    let (json, code) = run_audit_json(
        dir.path(),
        r#"{"go_live":{"enabled":true},"site":{"base_url":"https://prod.example.com"}}"#,
    );
    let rule_ids: Vec<&str> = json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["rule_id"].as_str().unwrap())
        .collect();
    assert!(
        rule_ids.contains(&"golive/robots-blocked"),
        "Should flag robots.txt global disallow, got: {:?}",
        rule_ids
    );
    assert_eq!(code, 1);
}

#[test]
fn golive_robots_txt_partial_disallow_passes() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    fs::write(
        dir.path().join("robots.txt"),
        "User-agent: *\nDisallow: /admin/\n",
    )
    .unwrap();
    let (json, _code) = run_audit_json(
        dir.path(),
        r#"{"go_live":{"enabled":true},"site":{"base_url":"https://prod.example.com"}}"#,
    );
    let golive_rules: Vec<&str> = json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["rule_id"].as_str().unwrap())
        .filter(|id| *id == "golive/robots-blocked")
        .collect();
    assert!(
        golive_rules.is_empty(),
        "Partial disallow should not trigger robots-blocked"
    );
}

// ==========================================================================
// Config parity: TS ↔ Rust option surface (#15)
// ==========================================================================

#[test]
fn config_parity_fixture_deserializes_cleanly() {
    // Verifies that the full config JSON (matching the TypeScript API surface)
    // round-trips through Rust deserialization without unknown-field errors.
    let fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/config-parity.json");
    let json = fs::read_to_string(&fixture)
        .unwrap_or_else(|_| panic!("missing parity fixture: {}", fixture.display()));

    // Deserialize without error
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    // Run with format=json to capture output; go_live.enabled=true will check
    // origin and may find canonical/sitemap issues — we only care that it
    // doesn't crash or produce a parse error (exit code 2).
    let mut config: serde_json::Value = serde_json::from_str(&json).unwrap();
    // Patch go_live.expected_site to match the canonical in write_valid_page
    config["go_live"]["expected_site"] = serde_json::json!("https://example.com");
    config["go_live"]["enabled"] = serde_json::json!(false);
    config["format"] = serde_json::json!("json");
    // Remove extra_reports paths that don't exist in the test environment
    config["extra_reports"] = serde_json::json!([]);

    let (_stdout, _stderr, code) = run_audit(dir.path(), &config.to_string());
    assert_ne!(
        code, 2,
        "Config must parse without error (exit code 2 = parse/runtime error)"
    );
}

#[test]
fn config_parity_all_preset_names_valid() {
    // Verifies that every preset name documented in the TypeScript API is accepted by Rust.
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    for preset in &[
        "strict",
        "relaxed",
        "seo",
        "accessibility",
        "performance",
        "production",
        "standard",
    ] {
        let config = format!(r#"{{"preset":"{}","format":"json"}}"#, preset);
        let (_stdout, _stderr, code) = run_audit(dir.path(), &config);
        assert_ne!(
            code, 2,
            "Preset '{}' should be recognized by Rust config parser",
            preset
        );
    }
}

#[test]
fn config_parity_severity_level_names_valid() {
    // Verifies that all severity level names from the TypeScript API parse in Rust.
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    let config = r#"{
        "format": "json",
        "severity": {
            "html/title-too-long": "error",
            "images/alt-missing": "warning",
            "links/orphan-page": "info",
            "canonical/missing": "off"
        }
    }"#;
    let (_stdout, _stderr, code) = run_audit(dir.path(), config);
    assert_ne!(code, 2, "All severity level names must be accepted");
}

// ==========================================================================
// A11y: Landmark structure (#20)
// ==========================================================================

#[test]
fn a11y_landmark_main_missing() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><h1>Test</h1></body></html>"#,
    ).unwrap();
    let (json, code) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "landmarks/main-missing"),
        "Missing <main> should be reported"
    );
    assert_eq!(code, 1);
}

#[test]
fn a11y_landmark_main_duplicate() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>First</h1></main><main><p>Second</p></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let (json, code) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "landmarks/main-duplicate"),
        "Two <main> elements should be reported"
    );
    assert_eq!(code, 1);
}

#[test]
fn a11y_landmark_nav_missing() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><main><h1>Test</h1></main></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "landmarks/navigation-missing"),
        "Missing <nav> should be a warning"
    );
}

#[test]
fn a11y_landmark_all_present_no_landmark_errors() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Test</h1></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    let landmark_errors: Vec<_> = findings
        .iter()
        .filter(|f| {
            f["rule_id"]
                .as_str()
                .unwrap_or("")
                .starts_with("a11y/landmark-")
        })
        .collect();
    assert!(
        landmark_errors.is_empty(),
        "Complete landmark structure should produce no landmark findings"
    );
}

// ==========================================================================
// A11y: Landmark false positives with div wrappers (#31, #32)
// ==========================================================================

#[test]
fn a11y_landmark_header_inside_div_no_false_positive() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><div id="site-content"><header><nav><a href="/">Home</a></nav></header><main><h1>Test</h1></main><footer><a href="/">Home</a></footer></div></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"] == "landmarks/banner-missing"),
        "<header> inside <div> must not trigger landmark-header-missing (false positive #31)"
    );
}

#[test]
fn a11y_landmark_footer_inside_div_no_false_positive() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><div id="site-content"><header><nav><a href="/">Home</a></nav></header><main><h1>Test</h1></main><footer><a href="/">Home</a></footer></div></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"] == "a11y/landmark-footer-missing"),
        "<footer> inside <div> must not trigger landmark-footer-missing (false positive #32)"
    );
}

// ==========================================================================
// A11y: Duplicate ID detection (#21)
// ==========================================================================

#[test]
fn a11y_unreferenced_duplicate_id_is_not_reported() {
    // WCAG 2.2 hat 4.1.1 gestrichen: Seit a11y-rules 0.12 ist eine doppelte ID
    // nur noch ein Befund, wenn ein IDREF auf sie zeigt (siehe
    // a11y_duplicate_id_aria_ref). Ohne Verweis bleibt der Bericht leer.
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Test</h1><div id="foo">First</div><div id="foo">Second</div></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let (json, code) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"html_validation":{"enabled":false},"error_pages":{"enabled":false}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings.iter().any(|f| f["rule_id"] == "ids/duplicate"),
        "An unreferenced duplicate id is no longer a finding"
    );
    assert_eq!(code, 0);
}

#[test]
fn a11y_duplicate_id_aria_ref() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Test</h1><span id="label">Label</span><span id="label">Dupe</span><button aria-labelledby="label">Click</button></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let (json, code) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"html_validation":{"enabled":false},"error_pages":{"enabled":false}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings.iter().any(|f| f["rule_id"] == "ids/duplicate"),
        "Duplicate id referenced by ARIA should be reported"
    );
    // Genau dieser Fall ist seit a11y-rules 0.12 ein Befund (4.1.2). Der Kern
    // stuft ihn als medium ein, damit faellt der Exit-Code auf 0. Wer das
    // anders haelt, setzt severity in astro.config.mjs.
    assert_eq!(code, 0);
}

#[test]
fn a11y_unique_ids_pass() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Test</h1><div id="unique1">A</div><div id="unique2">B</div></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings.iter().any(|f| f["rule_id"]
            .as_str()
            .unwrap_or("")
            .starts_with("ids/duplicate")),
        "Unique ids should produce no duplicate-id findings"
    );
}

// ==========================================================================
// A11y: ARIA role validation (#22)
// ==========================================================================

#[test]
fn a11y_aria_role_invalid() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Test</h1><div role="buttton">Typo</div></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let (json, code) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings.iter().any(|f| f["rule_id"] == "aria/role-invalid"),
        "Typo in role name should be reported"
    );
    assert_eq!(code, 1);
}

#[test]
fn a11y_aria_role_abstract() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Test</h1><div role="widget">Abstract</div></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let (json, code) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "aria/role-abstract"),
        "Abstract role should be reported"
    );
    assert_eq!(code, 1);
}

#[test]
fn a11y_aria_checkbox_missing_checked() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Test</h1><div role="checkbox">No aria-checked</div></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let (json, code) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "aria/required-attribute-missing"),
        "role=checkbox without aria-checked should be reported"
    );
    assert_eq!(code, 1);
}

#[test]
fn a11y_aria_valid_roles_pass() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Test</h1><div role="alert">Valid</div><span role="status">Also valid</span><div role="checkbox" aria-checked="false">Checked</div></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings.iter().any(|f| f["rule_id"]
            .as_str()
            .unwrap_or("")
            .starts_with("a11y/aria-role")),
        "Valid ARIA roles should produce no role findings"
    );
}

// ==========================================================================
// SEO: Open Graph extended (#23)
// ==========================================================================

#[test]
fn og_type_missing() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Test</h1></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"opengraph":{"require_og_type":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "opengraph/type-missing"),
        "Missing og:type should be reported when required"
    );
}

#[test]
fn og_url_missing() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Test</h1></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"opengraph":{"require_og_url":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "opengraph/url-missing"),
        "Missing og:url should be reported when required"
    );
}

#[test]
fn og_image_relative_url() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"><meta property="og:image" content="/images/hero.jpg"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Test</h1></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let (json, code) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "opengraph/image-not-absolute"),
        "Relative og:image should be reported as error"
    );
    assert_eq!(code, 1);
}

#[test]
fn twitter_card_invalid_value() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"><meta name="twitter:card" content="large_image"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Test</h1></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let (json, code) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "opengraph/twitter-card-invalid"),
        "Invalid twitter:card value should be reported"
    );
    assert_eq!(code, 1);
}

#[test]
fn og_type_present_pass() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"><meta property="og:type" content="website"><meta property="og:url" content="https://example.com/"><meta name="twitter:card" content="summary_large_image"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Test</h1></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"opengraph":{"require_og_type":true,"require_og_url":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"] == "opengraph/type-missing"),
        "Present og:type should not be reported"
    );
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"] == "opengraph/twitter-card-invalid"),
        "Valid twitter:card should not be reported"
    );
}

// ==========================================================================
// Structured Data: property completeness (#24)
// ==========================================================================

#[test]
fn structured_data_article_no_author() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"><script type="application/ld+json">{"@context":"https://schema.org","@type":"Article","headline":"Test"}</script></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Test</h1></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"structured_data":{"check_json_ld":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "structured-data/article-missing-author"),
        "Article without author should be reported"
    );
}

#[test]
fn structured_data_faqpage_no_answer() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"><script type="application/ld+json">{"@context":"https://schema.org","@type":"FAQPage","mainEntity":[{"@type":"Question","name":"What?"}]}</script></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Test</h1></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let (json, code) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"structured_data":{"check_json_ld":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "structured-data/faq-missing-answer"),
        "FAQPage without acceptedAnswer should be reported"
    );
    assert_eq!(code, 1);
}

#[test]
fn structured_data_breadcrumb_no_position() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"><script type="application/ld+json">{"@context":"https://schema.org","@type":"BreadcrumbList","itemListElement":[{"@type":"ListItem","name":"Home"}]}</script></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Test</h1></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let (json, code) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"structured_data":{"check_json_ld":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "structured-data/breadcrumb-missing-position"),
        "BreadcrumbList item without position should be reported"
    );
    assert_eq!(code, 1);
}

// ==========================================================================
// Images: CLS & efficiency (#25)
// ==========================================================================

#[test]
fn image_missing_width_height() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Test</h1><img src="/photo.jpg" alt="Photo"></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let (json, code) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "images/missing-dimensions"),
        "Image without width/height should be reported as error"
    );
    assert_eq!(code, 1);
}

#[test]
fn image_missing_lazy_loading() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Test</h1><img src="/hero.jpg" alt="Hero" width="800" height="600"><img src="/second.jpg" alt="Second" width="400" height="300"></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "images/missing-lazy"),
        "Second image without loading=lazy should be warned"
    );
}

#[test]
fn image_format_hint_jpeg() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Test</h1><img src="/photo.jpg" alt="Photo" width="400" height="300" loading="lazy"></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"images":{"format_hints":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "images/legacy-format"),
        "JPEG image should suggest WebP when format_hints is enabled"
    );
}

#[test]
fn image_complete_pass() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Test</h1><img src="/hero.webp" alt="Hero" width="800" height="600" loading="eager" srcset="/hero-400.webp 400w, /hero.webp 800w"></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"images":{"format_hints":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"].as_str().unwrap_or("").starts_with("images/")),
        "Complete image markup should produce no image findings"
    );
}

// ==========================================================================
// robots.txt: extended audit (#26)
// ==========================================================================

#[test]
fn robots_global_disallow_all() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    fs::write(
        dir.path().join("robots.txt"),
        "User-agent: *\nDisallow: /\n",
    )
    .unwrap();
    let (json, code) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "robots-txt/disallow-all"),
        "Global Disallow: / should be reported as error"
    );
    assert_eq!(code, 1);
}

/// GPTBot sammelt Trainingsdaten; die Suche von OpenAI heisst OAI-SearchBot.
/// Eine Sperre fuer GPTBot ist verbreitet und darf nicht als verlorene
/// KI-Sichtbarkeit gemeldet werden. Bis zur Umstellung auf web-checks tat sie
/// das — hier stand GPTBot in einer eigenen Citation-Liste.
#[test]
fn robots_gptbot_gesperrt_ist_kein_citation_befund() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    fs::write(
        dir.path().join("robots.txt"),
        "User-agent: *\nAllow: /\n\nUser-agent: GPTBot\nDisallow: /\n",
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"robots_txt":{"ai_bot_policy":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"] == "robots-txt/ai-citation-bot-blocked"),
        "Eine Sperre fuer GPTBot ist Trainingsschutz, kein Verlust an Zitierbarkeit"
    );
}

#[test]
fn robots_ai_citation_bot_blocked() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    fs::write(
        dir.path().join("robots.txt"),
        "User-agent: *\nAllow: /\n\nUser-agent: PerplexityBot\nDisallow: /\n",
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"robots_txt":{"ai_bot_policy":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "robots-txt/ai-citation-bot-blocked"),
        "Blocked AI citation bot should be warned when ai_bot_policy is true"
    );
}

#[test]
fn robots_clean_pass() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    fs::write(
        dir.path().join("robots.txt"),
        "User-agent: *\nAllow: /\nSitemap: https://example.com/sitemap.xml\n",
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"robots_txt":{"require":true,"require_sitemap_link":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings.iter().any(|f| f["rule_id"]
            .as_str()
            .unwrap_or("")
            .starts_with("robots-txt/")),
        "Clean robots.txt should produce no findings"
    );
}

// ==========================================================================
// AI Visibility module (#27)
// ==========================================================================

#[test]
fn ai_visibility_disabled_by_default() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    let (json, _) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings.iter().any(|f| f["rule_id"]
            .as_str()
            .unwrap_or("")
            .starts_with("ai-visibility/")),
        "AI visibility checks should not run without aiVisibility:true"
    );
}

#[test]
fn ai_visibility_rich_page_pass() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test Article</title><link rel="canonical" href="https://example.com/"><meta property="og:title" content="Test Article"><meta property="og:description" content="A rich article with good AI visibility signals."><script type="application/ld+json">{"@context":"https://schema.org","@type":"Article","headline":"Test","author":{"@type":"Person","name":"Author"}}</script></head><body><header><nav><a href="/">Home</a></nav></header><main><article><h1>Test Article</h1><h2>Section 1</h2><p>This is a well structured article with enough content to satisfy AI visibility requirements. It has multiple paragraphs and clear semantic structure with headings. The content is substantive and provides real value to readers.</p><h2>Section 2</h2><p>More content here to ensure the word count is above the minimum threshold for AI citation systems to consider this page worth indexing and referencing.</p></article></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"ai_visibility":{"enabled":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    let ai_errors: Vec<_> = findings
        .iter()
        .filter(|f| {
            f["rule_id"]
                .as_str()
                .unwrap_or("")
                .starts_with("ai-visibility/")
                && f["severity"] == "high"
        })
        .collect();
    assert!(
        ai_errors.is_empty(),
        "Rich page should produce no AI visibility errors"
    );
}

// ==========================================================================
// UX Heuristics module (#28)
// ==========================================================================

#[test]
fn ux_disabled_by_default() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    let (json, _) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"].as_str().unwrap_or("").starts_with("ux/")),
        "UX checks should not run without uxHeuristics:true"
    );
}

#[test]
fn ux_no_cta_found() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Test</h1><p>No calls to action here.</p></main><footer><a href="/impressum/">Impressum</a></footer></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"ux_heuristics":{"enabled":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings.iter().any(|f| f["rule_id"] == "ux/no-cta"),
        "Page without CTA should be reported"
    );
}

#[test]
fn ux_no_trust_signals() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Test</h1><a href="/products/">Buy now</a></main><footer></footer></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"ux_heuristics":{"enabled":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "ux/no-trust-signals"),
        "Page without trust signal links should be reported"
    );
}

// ==========================================================================
// URL depth (#35)
// ==========================================================================

#[test]
fn links_url_depth_exceeded() {
    let dir = TempDir::new().unwrap();
    write_valid_page(
        dir.path(),
        "blog/seo/technical/crawl-budget/index.html",
        "Deep",
        "Deep",
        "/blog/seo/technical/crawl-budget/",
    );
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"links":{"max_url_depth":3}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings.iter().any(|f| f["rule_id"] == "links/url-depth"),
        "Deeply nested URL should be flagged"
    );
}

#[test]
fn links_url_depth_within_limit_ok() {
    let dir = TempDir::new().unwrap();
    write_valid_page(
        dir.path(),
        "blog/post/index.html",
        "Post",
        "Post",
        "/blog/post/",
    );
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"links":{"max_url_depth":3}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings.iter().any(|f| f["rule_id"] == "links/url-depth"),
        "Shallow URL should not be flagged"
    );
}

// ==========================================================================
// Alt-text quality heuristics (#39)
// ==========================================================================

#[test]
fn a11y_invalid_alt_filename() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><main><h1>Test</h1><img src="/a.png" alt="DSC_0281.jpg" width="10" height="10"><img src="/b.png" alt="image" width="10" height="10"><img src="/c.png" alt="x" width="10" height="10"></main></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    let count = findings
        .iter()
        .filter(|f| f["rule_id"] == "images/alt-suspicious")
        .count();
    assert!(
        count >= 3,
        "Filename, placeholder, and too-short alts should all be flagged, got {count}"
    );
}

#[test]
fn a11y_good_alt_not_flagged() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><main><h1>Test</h1><img src="/a.png" alt="A red bicycle leaning on a wall" width="10" height="10"><img src="/spacer.png" alt="" width="10" height="10"></main></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"] == "images/alt-suspicious"),
        "Descriptive and empty (decorative) alts should not be flagged"
    );
}

// ==========================================================================
// Hreflang target existence (#38)
// ==========================================================================

#[test]
fn hreflang_target_missing() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Home</title><link rel="canonical" href="https://example.com/"><link rel="alternate" hreflang="fr" href="https://example.com/fr/"></head><body><main><h1>Home</h1></main></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"hreflang":{"check_hreflang":true,"require_target_exists":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "hreflang/target-missing"),
        "Missing hreflang target should be flagged"
    );
}

fn hreflang_ids(links: &str, rules: &str) -> Vec<String> {
    let dir = TempDir::new().unwrap();
    fs::create_dir_all(dir.path().join("en")).unwrap();
    for (path, lang) in [("index.html", "de"), ("en/index.html", "en")] {
        fs::write(
            dir.path().join(path),
            format!(r#"<!DOCTYPE html><html lang="{lang}"><head><meta charset="utf-8"><title>T</title>{links}</head><body><main><h1>T</h1></main></body></html>"#),
        )
        .unwrap();
    }
    let (json, _) = run_audit_json(
        dir.path(),
        &format!(
            r#"{{"site":{{"base_url":"https://example.com"}},"hreflang":{{"check_hreflang":true,{rules}}}}}"#
        ),
    );
    json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["location"]["file"] == "index.html")
        .map(|f| f["rule_id"].as_str().unwrap().to_string())
        .filter(|id| id.starts_with("hreflang/"))
        .collect()
}

#[test]
fn hreflang_reciprocal_links() {
    let rules = r#""require_reciprocal":true"#;
    // Both pages carry the same pair: de → /, en → /en/.
    let both = hreflang_ids(
        r#"<link rel="alternate" hreflang="de" href="/"><link rel="alternate" hreflang="en" href="/en/">"#,
        rules,
    );
    assert!(both.is_empty(), "{both:?}");

    // Both pages only name /en/: / points to /en/, which never points back.
    let one_way = hreflang_ids(r#"<link rel="alternate" hreflang="en" href="/en/">"#, rules);
    assert_eq!(one_way, ["hreflang/no-reciprocal"]);
}

#[test]
fn hreflang_invalid_code_reported_by_default() {
    let ids = hreflang_ids(
        r#"<link rel="alternate" hreflang="de_DE" href="/"><link rel="alternate" hreflang="zh-Hant-TW" href="/en/">"#,
        r#""require_x_default":false"#,
    );
    assert_eq!(ids, ["hreflang/invalid-code"]);
}

#[test]
fn hreflang_relative_self_reference_counts_but_x_default_does_not() {
    let rules = r#""require_self_reference":true,"require_x_default":true"#;
    let relative = hreflang_ids(
        r#"<link rel="alternate" hreflang="de" href="/"><link rel="alternate" hreflang="X-Default" href="/">"#,
        rules,
    );
    assert!(relative.is_empty(), "{relative:?}");

    let only_x_default = hreflang_ids(
        r#"<link rel="alternate" hreflang="en" href="/en/"><link rel="alternate" hreflang="x-default" href="/">"#,
        rules,
    );
    assert_eq!(only_x_default, ["hreflang/no-self-reference"]);
}

// ==========================================================================
// robots.txt contradictions (#36)
// ==========================================================================

#[test]
fn robots_noindex_contradiction() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("robots.txt"),
        "User-agent: *\nDisallow: /secret/\n",
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("secret")).unwrap();
    fs::write(
        dir.path().join("secret/index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Secret</title><meta name="robots" content="noindex"><link rel="canonical" href="https://example.com/secret/"></head><body><main><h1>Secret</h1></main></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"robots_txt":{"check_noindex_contradiction":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "robots/blocked-noindex-contradiction"),
        "Disallowed + noindex page should be flagged"
    );
}

#[test]
fn robots_sitemap_entry_blocked() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("robots.txt"),
        "User-agent: *\nDisallow: /private/\n",
    )
    .unwrap();
    fs::write(
        dir.path().join("sitemap.xml"),
        r#"<?xml version="1.0" encoding="UTF-8"?><urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9"><url><loc>https://example.com/private/page/</loc></url></urlset>"#,
    ).unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"robots_txt":{"check_sitemap_blocked":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "sitemap/entry-blocked-by-robots"),
        "Sitemap URL blocked by robots.txt should be flagged"
    );
}

// ==========================================================================
// GDPR / DSGVO (#41)
// ==========================================================================

#[test]
fn gdpr_third_party_transfers() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"><link rel="stylesheet" href="https://fonts.googleapis.com/css?family=Roboto"><script src="https://unpkg.com/foo@1/dist/foo.js"></script></head><body><main><h1>Test</h1><iframe src="https://www.youtube.com/embed/abc"></iframe><iframe src="https://www.google.com/maps/embed?pb=1"></iframe><img src="https://cdn.othersite.com/pic.png" alt="external picture" width="10" height="10"></main></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"privacy_security":{"gdpr":true}}"#,
    );
    let ids: Vec<&str> = json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["rule_id"].as_str().unwrap())
        .collect();
    assert!(
        ids.contains(&"privacy-security/google-fonts-external"),
        "google fonts"
    );
    assert!(ids.contains(&"privacy-security/cdn-resources"), "cdn");
    assert!(
        ids.contains(&"privacy-security/youtube-direct-embed"),
        "youtube"
    );
    assert!(ids.contains(&"privacy-security/google-maps-embed"), "maps");
    assert!(
        ids.contains(&"privacy-security/external-images"),
        "external images"
    );
}

// ==========================================================================
// OG image existence and dimensions (#34)
// ==========================================================================

/// Minimal valid 1x1 RGBA PNG.
const PNG_1X1: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00,
    0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE,
    0x42, 0x60, 0x82,
];

#[test]
fn opengraph_image_broken() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"><meta property="og:image" content="https://example.com/missing.png"></head><body><main><h1>Test</h1></main></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"opengraph":{"check_image_exists":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "opengraph/image-broken"),
        "Missing local og:image should be flagged"
    );
}

#[test]
fn opengraph_image_invalid_dimensions() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("og.png"), PNG_1X1).unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"><meta property="og:image" content="/og.png"></head><body><main><h1>Test</h1></main></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"opengraph":{"check_image_exists":true,"check_image_dimensions":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "opengraph/image-invalid-dimensions"),
        "1x1 og:image should be flagged as below recommended dimensions"
    );
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"] == "opengraph/image-broken"),
        "Existing og:image should not be reported as broken"
    );
}

// ==========================================================================
// Redirect analysis (#33)
// ==========================================================================

fn write_redirect(dir: &Path, rel: &str, target: &str) {
    let full = dir.join(rel);
    if let Some(parent) = full.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(
        &full,
        format!(
            r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta http-equiv="refresh" content="0;url={target}"><title>Redirecting</title></head><body></body></html>"#
        ),
    )
    .unwrap();
}

#[test]
fn redirects_chain_and_link() {
    let dir = TempDir::new().unwrap();
    write_redirect(dir.path(), "old/index.html", "/mid/");
    write_redirect(dir.path(), "mid/index.html", "/new/");
    write_valid_page(dir.path(), "new/index.html", "New", "New", "/new/");
    // A page linking to the first redirect.
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Home</title><link rel="canonical" href="https://example.com/"></head><body><main><h1>Home</h1><a href="/old/">Old</a></main></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"redirects":{"enabled":true}}"#,
    );
    let ids: Vec<&str> = json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["rule_id"].as_str().unwrap())
        .collect();
    assert!(
        ids.contains(&"redirects/chain"),
        "redirect chain should be flagged"
    );
    assert!(
        ids.contains(&"links/redirect-target"),
        "link to redirect should be flagged"
    );
}

#[test]
fn redirects_loop() {
    let dir = TempDir::new().unwrap();
    write_redirect(dir.path(), "x/index.html", "/y/");
    write_redirect(dir.path(), "y/index.html", "/x/");
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"redirects":{"enabled":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings.iter().any(|f| f["rule_id"] == "redirects/loop"),
        "redirect loop should be flagged"
    );
}

/// Findings of `rule` for a home page with `body`, an `/about/` page and a `_redirects` file.
fn redirects_file_findings(rules: &str, body: &str, config: &str, rule: &str) -> Vec<String> {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "about/index.html", "About", "About", "/about/");
    fs::write(dir.path().join("logo.png"), "x").unwrap();
    fs::write(dir.path().join("_redirects"), rules).unwrap();
    fs::write(
        dir.path().join("index.html"),
        format!(r#"<!DOCTYPE html><html lang="en"><head><title>Home</title></head><body><main><h1 id="top">Home</h1>{body}</main></body></html>"#),
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        &format!(r#"{{"site":{{"base_url":"https://example.com"}},{config}}}"#),
    );
    json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule_id"] == rule)
        .map(|f| f["message"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn redirects_file_links_are_checked_to_their_target() {
    let broken = |rules: &str, href: &str| {
        let body = format!(r#"<a href="{href}">Link</a>"#);
        redirects_file_findings(rules, &body, r#""links":{}"#, "links/broken")
    };
    for (rules, href) in [
        ("/old /about/ 301", "/old"),
        ("/old /about/ 301", "https://example.com/old/?a=1#x"),
        ("/old /mid\n/mid /about", "/old"),
        ("/team/* /about/ 200", "/team/x"),
        ("/old https://example.org/", "/old"),
        // The page exists; the rule only applies to paths without one.
        ("/about /gone", "/about/"),
        ("/api/* /.netlify/functions/:splat 200", "/api/hello"),
        ("/about /gone 301!", "#top"),
    ] {
        assert_eq!(broken(rules, href), Vec::<String>::new(), "{rules} {href}");
    }
    for (rules, href, missing) in [
        ("/old /gone 301", "/old", "'/gone'"),
        ("/old /mid\n/mid /gone", "/old", "'/gone'"),
        ("/blog/* /news/:splat", "/blog/a", "'/news/a'"),
        ("/about /gone 301!", "/about/", "'/gone'"),
        ("/old /mid 200\n/mid /about/", "/old", "'/mid'"),
        ("/old /old/ 301", "/old", "'/old'"),
        ("/* /index.html 200", "/typo", "'/typo'"),
        ("/old /about/ 404", "/old", "'/old'"),
        ("/a /b\n/b /a", "/a", "Redirect loop"),
        ("/a/* /a/b/:splat", "/a/x", "Redirect loop"),
    ] {
        let found = broken(rules, href);
        assert_eq!(found.len(), 1, "{rules} {href}: {found:?}");
        assert!(found[0].contains(missing), "{rules} {href}: {found:?}");
    }
}

#[test]
fn redirects_file_respects_options_and_other_link_checks() {
    let link = r#"<a href="/old">Link</a>"#;
    let off = r#""links":{"follow_redirects_file":false}"#;
    let found = redirects_file_findings("/old /about/", link, off, "links/broken");
    assert_eq!(found.len(), 1, "{found:?}");

    // A server-rendered route answers before the rule does.
    let known = r#""links":{"known_routes":["/old/"]}"#;
    assert!(redirects_file_findings("/old /gone", link, known, "links/broken").is_empty());

    // The query of the target is not in the link; one in the link still is.
    let query = |href: &str| {
        let body = format!(r#"<a href="{href}">Link</a>"#);
        redirects_file_findings(
            "/old /about/?a=1",
            &body,
            r#""links":{}"#,
            "links/query-params",
        )
        .len()
    };
    assert_eq!((query("/old"), query("/old?b=2")), (0, 1));

    let http = r#"<a href="http://example.com/old">Link</a>"#;
    let found =
        redirects_file_findings("/old /about/", http, r#""links":{}"#, "links/mixed-content");
    assert_eq!(found.len(), 1, "{found:?}");
}

#[test]
fn redirects_file_applies_to_assets() {
    let rules = "/img/* /:splat\n/cdn/* /.netlify/images?url=/:splat 200";
    let body = r#"<img src="/img/logo.png" alt="Logo"><img src="/cdn/x.png" alt="X"><img src="/img/gone.png" alt="Gone">"#;
    let found = redirects_file_findings(
        rules,
        body,
        r#""assets":{"check_broken_assets":true}"#,
        "assets/broken",
    );
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("/gone.png"), "{found:?}");
}

/// The page Astro writes for an entry in `redirects` (core/routing/3xx.js).
fn write_astro_redirect(dir: &Path, rel: &str, target: &str) {
    let full = dir.join(rel);
    fs::create_dir_all(full.parent().unwrap()).unwrap();
    fs::write(
        &full,
        format!(
            "<!doctype html>\n<title>Redirecting to: {target}</title>\n<meta http-equiv=\"refresh\" content=\"0;url={target}\">\n<meta name=\"robots\" content=\"noindex\">\n<link rel=\"canonical\" href=\"https://example.com{target}\">\n<body>\n\t<a href=\"{target}\">Redirecting from <code>/x/</code> to <code>{target}</code></a>\n</body>"
        ),
    )
    .unwrap();
}

/// `rule_id` and message of the findings on `file`.
fn findings_on(json: &serde_json::Value, file: &str) -> Vec<String> {
    json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["location"]["file"] == file)
        .map(|f| {
            format!(
                "{}: {}",
                f["rule_id"].as_str().unwrap(),
                f["message"].as_str().unwrap()
            )
        })
        .collect()
}

#[test]
fn astro_redirect_pages_are_not_audited_as_content() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    write_valid_page(dir.path(), "new/index.html", "New", "New", "/new/");
    write_astro_redirect(dir.path(), "old/index.html", "/new/");
    write_astro_redirect(dir.path(), "older/index.html", "/new/");
    write_astro_redirect(dir.path(), "dead/index.html", "/gone/");
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"go_live":{"enabled":true}}"#,
    );
    assert!(findings_on(&json, "old/index.html").is_empty(), "{json}");
    assert!(findings_on(&json, "older/index.html").is_empty(), "{json}");
    assert!(
        !findings_on(&json, "new/index.html")
            .iter()
            .any(|f| f.starts_with("canonical/cluster")),
        "{json}"
    );
    // The target is still checked.
    let dead = findings_on(&json, "dead/index.html");
    assert!(
        dead.len() == 1 && dead[0].starts_with("links/broken"),
        "{dead:?}"
    );
    assert_eq!(json["summary"]["files_checked"], 5);
}

#[test]
fn redirect_page_to_a_forbidden_domain_fails_golive() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    fs::create_dir_all(dir.path().join("old")).unwrap();
    fs::write(
        dir.path().join("old/index.html"),
        r#"<meta http-equiv="refresh" content="0;url=https://staging.example.net/"><body><a href="https://staging.example.net/">Go</a></body>"#,
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"go_live":{"enabled":true,"forbidden_domains":["staging.example.net"]}}"#,
    );
    let found = findings_on(&json, "old/index.html");
    assert!(
        found.len() == 1 && found[0].starts_with("golive/forbidden-domain"),
        "{found:?}"
    );
}

#[test]
fn page_with_content_and_meta_refresh_is_still_audited() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html><head><title>News</title><meta http-equiv="refresh" content="300;url=/"></head><body><h1>News</h1><p>Ticker</p></body></html>"#,
    )
    .unwrap();
    let (json, _) = run_audit_json(dir.path(), "{}");
    assert!(
        findings_on(&json, "index.html")
            .iter()
            .any(|f| f.starts_with("document/lang-missing")),
        "{json}"
    );
}

// ==========================================================================
// URL paths and the pages they address
// ==========================================================================

#[test]
fn percent_encoded_urls_find_non_ascii_files() {
    let dir = TempDir::new().unwrap();
    write_valid_page(
        dir.path(),
        "über-uns/index.html",
        "Über uns",
        "Über uns",
        "/%C3%BCber-uns/",
    );
    fs::create_dir_all(dir.path().join("bilder")).unwrap();
    fs::write(dir.path().join("bilder/große datei.png"), b"x").unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="de"><head><meta charset="utf-8"><title>Start</title><link rel="canonical" href="https://example.com/"><meta property="og:image" content="https://example.com/bilder/gro%C3%9Fe%20datei.png"></head><body><main><h1>Start</h1><a href="/%C3%BCber-uns/">Page 1</a><a href="/über-uns/">Page 2</a><a href="https://example.com/über-uns/">Page 3</a><a href="/%C3%BCber-euch/">Page 4</a><img src="/bilder/gro%C3%9Fe%20datei.png" alt="Schiff"><img src="bilder/gro%C3%9Fe%20datei.png" alt="Schiff"></main></body></html>"#,
    )
    .unwrap();
    fs::write(
        dir.path().join("sitemap.xml"),
        r#"<?xml version="1.0"?><urlset><url><loc>https://example.com/</loc></url><url><loc>https://example.com/%C3%BCber-uns/</loc></url></urlset>"#,
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"assets":{"check_broken_assets":true},"opengraph":{"check_image_exists":true},"links":{"detect_orphan_pages":true}}"#,
    );
    let hits: Vec<String> = ["index.html", "über-uns/index.html", "sitemap.xml"]
        .iter()
        .flat_map(|file| findings_on(&json, file))
        .filter(|f| {
            [
                "links/",
                "canonical/",
                "sitemap/",
                "assets/broken",
                "opengraph/image-broken",
            ]
            .iter()
            .any(|p| f.starts_with(p))
        })
        .collect();
    assert!(
        hits.len() == 1 && hits[0].contains("%C3%BCber-euch"),
        "only the missing page is broken: {hits:?}"
    );
}

#[test]
fn trailing_slash_ignore_accepts_both_forms_of_a_page() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "about/index.html", "About", "About", "/about");
    write_valid_page(dir.path(), "neu.html", "Neu", "Neu", "/neu.html");
    write_valid_page(dir.path(), "404.html", "Lost", "Lost", "/404/");
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><title>Home</title><link rel="canonical" href="https://example.com/"></head><body><main><h1>Home</h1><a href="/about">Page 1</a><a href="/neu.html">Page 2</a><a href="/404/">Page 3</a><a href="/about.html">Page 4</a><a href="/gone">Page 5</a></main></body></html>"#,
    )
    .unwrap();
    fs::write(
        dir.path().join("sitemap.xml"),
        r#"<?xml version="1.0"?><urlset><url><loc>https://example.com/</loc></url><url><loc>https://example.com/about</loc></url><url><loc>https://example.com/neu</loc></url></urlset>"#,
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"url_normalization":{"trailing_slash":"ignore"},"canonical":{"self_reference":true},"links":{"detect_orphan_pages":true},"sitemap":{"canonical_must_be_in_sitemap":false,"forbid_noncanonical_in_sitemap":false}}"#,
    );
    let hits: Vec<String> = [
        "index.html",
        "about/index.html",
        "neu.html",
        "404.html",
        "sitemap.xml",
    ]
    .iter()
    .flat_map(|file| findings_on(&json, file))
    .filter(|f| {
        ["links/", "canonical/", "sitemap/"]
            .iter()
            .any(|p| f.starts_with(p))
    })
    .collect();
    // `/about.html` is not `about/index.html`.
    assert_eq!(hits.len(), 2, "{hits:?}");
    assert!(hits.iter().any(|f| f.contains("'/about.html'")), "{hits:?}");
    assert!(hits.iter().any(|f| f.contains("'/gone'")), "{hits:?}");
}

// ==========================================================================
// JS bloat (#37)
// ==========================================================================

#[test]
fn js_bloat_over_threshold() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("app.js"), vec![b'a'; 120 * 1024]).unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><main><h1>Test</h1></main><script src="/app.js"></script></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"js_bloat":{"enabled":true,"max_kb":100}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "performance/js-bloat"),
        "Heavy client JS should be flagged"
    );
}

// ==========================================================================
// Content collection sync (#40)
// ==========================================================================

#[test]
fn content_sync_missing_page() {
    let proj = TempDir::new().unwrap();
    let content = proj.path().join("src/content/blog");
    fs::create_dir_all(&content).unwrap();
    fs::write(
        content.join("hidden-post.md"),
        "---\ntitle: Hidden\n---\nbody",
    )
    .unwrap();
    fs::write(
        content.join("visible-post.md"),
        "---\ntitle: Visible\n---\nbody",
    )
    .unwrap();

    let dist = proj.path().join("dist");
    fs::create_dir_all(&dist).unwrap();
    write_valid_page(
        &dist,
        "blog/visible-post/index.html",
        "Visible",
        "Visible",
        "/blog/visible-post/",
    );

    // Build via serde_json so the (possibly backslashed Windows) path is escaped correctly.
    let cfg = serde_json::json!({
        "site": {"base_url": "https://example.com"},
        "content_sync": {"enabled": true},
        "project_root": proj.path().to_str().unwrap(),
    })
    .to_string();
    let (json, _) = run_audit_json(&dist, &cfg);
    let findings = json["findings"].as_array().unwrap();
    let missing: Vec<&str> = findings
        .iter()
        .filter(|f| f["rule_id"] == "content/missing-page")
        .map(|f| f["location"]["file"].as_str().unwrap())
        .collect();
    assert!(
        missing.iter().any(|f| f.contains("hidden-post")),
        "Unrendered content item should be flagged, got {missing:?}"
    );
    assert!(
        !missing.iter().any(|f| f.contains("visible-post")),
        "Rendered content item should not be flagged"
    );
}

// ==========================================================================
// HTML5 conformance validation (#42)
// ==========================================================================

#[test]
fn html_validation_cache_reuses_results_and_prunes() {
    let dir = TempDir::new().unwrap();
    let cache_dir = TempDir::new().unwrap();
    let cache = cache_dir.path().join("nested/html-validation.json");
    let page = |id: &str| {
        format!(
            r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><title>T</title></head><body><main><h1 id="{id}" id="x">T</h1></main></body></html>"#
        )
    };
    fs::write(dir.path().join("index.html"), page("a")).unwrap();
    fs::write(dir.path().join("other.html"), page("b")).unwrap();
    let config = format!(
        r#"{{"html_validation":{{"enabled":true,"cache_path":{}}}}}"#,
        serde_json::to_string(cache.to_str().unwrap()).unwrap()
    );
    let html_ids = |json: &serde_json::Value| {
        let mut ids: Vec<String> = json["findings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| f["rule_id"].as_str().unwrap().starts_with("html/parser"))
            .map(|f| format!("{} {}", f["location"]["file"], f["message"]))
            .collect();
        ids.sort();
        ids
    };
    let entries = || {
        let cache: serde_json::Value = serde_json::from_slice(&fs::read(&cache).unwrap()).unwrap();
        cache["entries"].as_object().unwrap().len()
    };

    let (cold, _) = run_audit_json(dir.path(), &config);
    assert!(!html_ids(&cold).is_empty());
    assert_eq!(entries(), 2);

    let (warm, _) = run_audit_json(dir.path(), &config);
    assert_eq!(html_ids(&cold), html_ids(&warm));

    // A removed page drops out of the cache.
    fs::remove_file(dir.path().join("other.html")).unwrap();
    run_audit_json(dir.path(), &config);
    assert_eq!(entries(), 1);

    // A corrupt cache is treated as empty, not as a failure.
    fs::write(&cache, "{not json").unwrap();
    let (json, _) = run_audit_json(dir.path(), &config);
    assert!(!html_ids(&json).is_empty());
    assert_eq!(entries(), 1);

    // cache: false neither reads nor writes.
    fs::remove_file(&cache).unwrap();
    let off = config.replace(r#""enabled":true"#, r#""enabled":true,"cache":false"#);
    run_audit_json(dir.path(), &off);
    assert!(!cache.exists());
}

#[test]
fn html_validation_reports_conformance_error_with_location() {
    let dir = TempDir::new().unwrap();
    // Duplicate attribute reliably triggers an HTML5 parser finding.
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><main><h1 id="a" id="b">Test</h1></main></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"html_validation":{"enabled":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings.iter().any(|f| f["rule_id"] == "html/parser.html5"),
        "Malformed HTML should produce a conformance finding"
    );
    let finding = findings
        .iter()
        .find(|f| f["rule_id"] == "html/parser.html5")
        .expect("parser finding");
    assert!(
        finding["message"]
            .as_str()
            .is_some_and(|message| message.contains("at line ")),
        "Conformance finding should include its source location: {finding:?}"
    );
}

#[test]
fn mode_fast_overrides_explicit_html_validation_enabled() {
    let dir = TempDir::new().unwrap();
    // Same malformed page as html_validation_reports_conformance_error_with_location.
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><main><h1 id="a" id="b">Test</h1></main></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"mode":"fast","html_validation":{"enabled":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings.iter().any(|f| f["rule_id"] == "html/parser.html5"),
        "mode: fast should disable html_validation even when explicitly enabled"
    );
}

#[test]
fn mode_full_keeps_explicit_html_validation_enabled() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><main><h1 id="a" id="b">Test</h1></main></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"mode":"full","html_validation":{"enabled":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings.iter().any(|f| f["rule_id"] == "html/parser.html5"),
        "mode: full should leave explicit html_validation config untouched"
    );
}

#[test]
fn html_validation_can_be_disabled() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><main><h1 id="a" id="b">Test</h1></main></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"html_validation":{"enabled":false}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings.iter().any(|f| f["rule_id"] == "html/parser.html5"),
        "HTML validation should be off with enabled: false"
    );
}

#[test]
fn html_validation_ignores_astro_island_runtime_style() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><main><h1>Test</h1><astro-island><p>Hydrated content</p></astro-island><style>astro-island,astro-slot,astro-static-slot{display:contents}</style><script>customElements.define('astro-island',class extends HTMLElement{})</script></main></body></html>"#,
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"html_validation":{"enabled":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings.iter().any(|finding| {
            finding["rule_id"] == "html/schema.html5"
                && finding["message"]
                    .as_str()
                    .is_some_and(|message| message.contains("style"))
        }),
        "Astro's generated island runtime style should not produce a finding: {findings:?}"
    );
}

#[test]
fn html_validation_accepts_svg2_path_length_on_basic_shapes() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><main><h1>Test</h1><svg viewBox="0 0 10 10" aria-hidden="true"><circle cx="5" cy="5" r="4" pathLength="100"/><rect width="2" height="2" pathLength="10"/></svg></main></body></html>"#,
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"html_validation":{"enabled":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings.iter().any(|finding| finding["message"]
            .as_str()
            .is_some_and(|message| message.contains("pathLength"))),
        "SVG 2 allows pathLength on basic shapes (#134): {findings:?}"
    );
}

#[test]
fn html_validation_still_reports_author_style_as_first_body_child() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><main><style>.diagram{display:grid}</style><h1>Test</h1></main></body></html>"#,
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"html_validation":{"enabled":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings.iter().any(|finding| {
            finding["rule_id"] == "html/schema.html5"
                && finding["message"]
                    .as_str()
                    .is_some_and(|message| message.contains("style"))
        }),
        "An author-provided style in body flow content must remain a conformance finding: {findings:?}"
    );
}

#[test]
fn html_validation_meta_csp_hash_source_is_not_a_warning() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta http-equiv="Content-Security-Policy" content="script-src 'sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU='"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><main><h1>Test</h1><script>console.log("hi")</script></main></body></html>"#,
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"html_validation":{"enabled":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"] == "html/csp.meta-enforcement"),
        "inline script allowed by a hash source must not surface as a finding: {findings:?}"
    );
}

// ==========================================================================
// Debug mode
// ==========================================================================

#[test]
fn debug_mode_writes_diagnostics_to_stderr_only() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    let (stdout, stderr, _) = run_audit(
        dir.path(),
        r#"{"debug":true,"format":"json","site":{"base_url":"https://example.com"}}"#,
    );
    // stdout must stay clean, parseable JSON
    let parsed: serde_json::Value = serde_json::from_str(&stdout)
        .unwrap_or_else(|e| panic!("stdout not valid JSON: {e}\n{stdout}"));
    assert!(parsed.get("summary").is_some());
    // diagnostics go to stderr
    assert!(stderr.contains("[debug] effective config"), "config dump");
    assert!(stderr.contains("[debug] discovery:"), "discovery stats");
    assert!(stderr.contains("[debug]  1/"), "per-check lines");
}

// ==========================================================================
// Content Style module
// ==========================================================================

fn write_article_page(dir: &std::path::Path, rel_path: &str, article_body: &str) {
    write_article_page_with_lang(dir, rel_path, article_body, "de");
}

fn write_article_page_with_lang(
    dir: &std::path::Path,
    rel_path: &str,
    article_body: &str,
    lang: &str,
) {
    let full = dir.join(rel_path);
    if let Some(parent) = full.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(
        &full,
        format!(
            r#"<!DOCTYPE html><html lang="{lang}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test Article</title><link rel="canonical" href="https://example.com/{rel_path}"></head><body><header><nav><a href="/">Home</a></nav></header><main><article><h1>Test</h1><p>{article_body}</p></article></main><footer><a href="/">Home</a></footer></body></html>"#
        ),
    )
    .unwrap();
}

#[test]
fn content_style_disabled_by_default() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    let (json, _) = run_audit_json(dir.path(), r#"{"site":{"base_url":"https://example.com"}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings.iter().any(|f| f["rule_id"]
            .as_str()
            .unwrap_or("")
            .starts_with("content-style/")),
        "content_style checks should not run without content_style.enabled:true"
    );
}

#[test]
fn content_style_em_dash_density_triggers() {
    let dir = TempDir::new().unwrap();
    let mut body = String::new();
    for i in 0..30 {
        body.push_str(&format!(
            "Dies ist Satz Nummer {i} mit einem Gedankenstrich — und noch mehr Text danach. "
        ));
    }
    write_article_page(dir.path(), "post.html", &body);
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"content_style":{"enabled":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "content-style/em-dash-density"),
        "Dense em-dash usage should trigger the default em-dash-density rule: {findings:?}"
    );
}

#[test]
fn content_style_long_technical_text_allows_normal_contrast_and_dash_usage() {
    let dir = TempDir::new().unwrap();
    let filler =
        "fundierte technische Analyse mit Kontext und nachvollziehbaren Details ".repeat(210);
    let contrasts = (0..4)
        .map(|_| {
            "Diese Entscheidung ist nicht beliebig, sondern durch die Schnittstelle begründet. "
        })
        .collect::<String>();
    let dashes = (0..10)
        .map(|_| "Der Vergleich — mit allen Randbedingungen — bleibt dokumentiert. ")
        .collect::<String>();
    write_article_page(dir.path(), "post.html", &(filler + &contrasts + &dashes));
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"content_style":{"enabled":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"] == "content-style/contrast-formula-density"
                || f["rule_id"] == "content-style/em-dash-density"),
        "normal technical prose must not trigger the conservative defaults: {findings:?}"
    );
}

#[test]
fn content_style_clean_article_no_findings() {
    let dir = TempDir::new().unwrap();
    let mut body = String::new();
    for i in 0..30 {
        body.push_str(&format!(
            "Dies ist Satz Nummer {i}, er beschreibt einen normalen Sachverhalt ohne besondere Muster. "
        ));
    }
    write_article_page(dir.path(), "post.html", &body);
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"content_style":{"enabled":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"].as_str().unwrap_or("").starts_with("content-style/")),
        "Plain prose without AI-writing tells should produce no content-style findings: {findings:?}"
    );
}

#[test]
fn content_style_ignores_repeated_link_cards_in_main() {
    let dir = TempDir::new().unwrap();
    let cards = (0..4)
        .map(|index| {
            format!(
                r#"<a class="teaser-card" href="/artikel/{index}/"><h2>Artikel {index}</h2><p>Dieser Teaser ist nicht beliebig, sondern beschreibt einen einzelnen eigenständigen Gedanken mit etwas Kontext.</p></a>"#
            )
        })
        .collect::<String>();
    fs::write(
        dir.path().join("tags.html"),
        format!(
            r#"<!DOCTYPE html><html lang="de"><head><title>Tag</title></head><body><main><h1>Kubernetes</h1><p>Eine Übersicht der Artikel zum Thema.</p>{cards}</main></body></html>"#
        ),
    )
    .unwrap();

    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"content_style":{"enabled":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"] == "content-style/contrast-formula-density"),
        "Repeated teaser cards must not be concatenated into one style sample: {findings:?}"
    );
}

#[test]
fn content_style_exclude_skips_only_matching_pages() {
    let dir = TempDir::new().unwrap();
    let tags_dir = dir.path().join("tags/kubernetes");
    fs::create_dir_all(&tags_dir).unwrap();
    fs::write(
        tags_dir.join("index.html"),
        r#"<!DOCTYPE html><html lang="de"><head><title>Tag</title></head><body><main><h1>Kubernetes</h1><p>NEEDLE</p><img src="cover.jpg"></main></body></html>"#,
    )
    .unwrap();
    write_article_page(
        dir.path(),
        "post.html",
        "Dieser Artikel enthält NEEDLE als bewusstes Testwort.",
    );

    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"content_style":{"enabled":true,"exclude":["tags/**"],"rules":[{"id":"test-word","type":"presence","pattern":"NEEDLE","level":"warning"}]}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings.iter().any(|f| {
            f["location"]["file"] == "tags/kubernetes/index.html"
                && f["rule_id"] == "content-style/test-word"
        }),
        "matching paths must skip content style checks: {findings:?}"
    );
    assert!(
        findings.iter().any(|f| {
            f["location"]["file"] == "post.html" && f["rule_id"] == "content-style/test-word"
        }),
        "non-matching pages must still receive content style findings: {findings:?}"
    );
    assert!(
        findings.iter().any(|f| {
            f["location"]["file"] == "tags/kubernetes/index.html"
                && f["rule_id"] == "images/alt-missing"
        }),
        "excluding content style must not suppress other checks: {findings:?}"
    );
}

#[test]
fn content_style_uses_article_without_its_related_card_hub() {
    let dir = TempDir::new().unwrap();
    let cards = (0..4)
        .map(|index| {
            format!(
                r#"<a class="related-card" href="/artikel/{index}/"><h2>Weiterer Artikel {index}</h2><p>Dieser Teaser ist nicht beliebig, sondern beschreibt einen einzelnen eigenständigen Gedanken mit etwas Kontext.</p></a>"#
            )
        })
        .collect::<String>();
    fs::write(
        dir.path().join("post.html"),
        format!(
            r#"<!DOCTYPE html><html lang="de"><head><title>Artikel</title></head><body><main><article><h1>Ein Artikel</h1><p>Dieser eigenständige Text erklärt das Thema mit abwechslungsreichen Sätzen und klaren Beispielen.</p><section aria-label="Weitere Artikel">{cards}</section></article></main></body></html>"#
        ),
    )
    .unwrap();

    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"content_style":{"enabled":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"] == "content-style/contrast-formula-density"),
        "A related-card hub inside an article must not affect the article's style result: {findings:?}"
    );
}

#[test]
fn content_style_chatbot_leftover_presence() {
    let dir = TempDir::new().unwrap();
    let body = "Hier folgt der erste Teil der Antwort mit ausreichend Kontext drumherum. Ich hoffe, das hilft! Und hier geht der Text danach weiter mit mehr Inhalt.";
    write_article_page(dir.path(), "post.html", body);
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"content_style":{"enabled":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "content-style/chatbot-leftover" && f["severity"] == "medium"),
        "Chatbot leftover phrase should trigger a warning-level finding: {findings:?}"
    );
    let finding = findings
        .iter()
        .find(|f| f["rule_id"] == "content-style/chatbot-leftover")
        .unwrap();
    assert!(
        finding["message"].as_str().unwrap().contains("(1x)"),
        "Nested main/article selectors must not count the phrase twice: {finding:?}"
    );
    assert!(
        finding["message"].as_str().unwrap().contains("Example: \"")
            && finding["message"]
                .as_str()
                .unwrap()
                .contains("Ich hoffe, das hilft"),
        "Regex findings should include a short text excerpt: {finding:?}"
    );
}

#[test]
fn content_style_english_rule_pack_uses_page_language() {
    let dir = TempDir::new().unwrap();
    write_article_page_with_lang(
        dir.path(),
        "post.html",
        "This paragraph has enough surrounding text to resemble a complete article. I hope this helps! The article continues with more useful information for the reader.",
        "en-US",
    );
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"content_style":{"enabled":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "content-style/chatbot-leftover-en"),
        "English pages should use the English built-in rule pack: {findings:?}"
    );
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"] == "content-style/chatbot-leftover"),
        "German-only rules must not run on English pages: {findings:?}"
    );
}

#[test]
fn content_style_disabled_rules_disable_built_in_rules() {
    let dir = TempDir::new().unwrap();
    let body = (0..30)
        .map(|_| "Dieser Artikel enthält einen Gedankenstrich — und genug Text. ")
        .collect::<String>();
    write_article_page(dir.path(), "post.html", &body);
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"content_style":{"enabled":true,"disabled_rules":["em-dash-density"]}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"] == "content-style/em-dash-density"),
        "disabled_rules must suppress built-in rules without replacing the whole ruleset: {findings:?}"
    );
}

#[test]
fn content_style_language_mismatch_detects_conflicting_content_language() {
    let dir = TempDir::new().unwrap();
    let body = (0..8)
        .map(|_| {
            "This is an English article and it is written for the reader with clear examples. "
        })
        .collect::<String>();
    write_article_page(dir.path(), "post.html", &body);
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"content_style":{"enabled":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings.iter().any(|f| {
            f["rule_id"] == "content-style/language-mismatch"
                && f["severity"] == "low"
                && f["message"].as_str().unwrap_or("").contains("English signal words")
        }),
        "English content with html lang=de should produce a low-confidence language mismatch: {findings:?}"
    );
}

#[test]
fn content_style_language_mismatch_can_be_disabled() {
    let dir = TempDir::new().unwrap();
    let body = (0..8)
        .map(|_| {
            "This is an English article and it is written for the reader with clear examples. "
        })
        .collect::<String>();
    write_article_page(dir.path(), "post.html", &body);
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"content_style":{"enabled":true,"language_detection":{"enabled":false}}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"] == "content-style/language-mismatch"),
        "language_detection.enabled:false must suppress language mismatch findings: {findings:?}"
    );
}

#[test]
fn content_style_rules_override_replaces_defaults() {
    let dir = TempDir::new().unwrap();
    let mut body = String::new();
    for i in 0..30 {
        body.push_str(&format!(
            "Dies ist Satz Nummer {i} mit einem Gedankenstrich — und noch mehr Text danach. "
        ));
    }
    write_article_page(dir.path(), "post.html", &body);
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"content_style":{"enabled":true,"rules":[]}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings.iter().any(|f| f["rule_id"]
            .as_str()
            .unwrap_or("")
            .starts_with("content-style/")),
        "Explicit empty rules array should replace the built-in defaults entirely: {findings:?}"
    );
}

#[test]
fn content_style_extra_rules_append_to_defaults() {
    let dir = TempDir::new().unwrap();
    let mut body = String::new();
    for i in 0..30 {
        body.push_str(&format!(
            "Dies ist Satz Nummer {i} mit einem Gedankenstrich — und dann noch das Wort Leuchtturm im Text. "
        ));
    }
    write_article_page(dir.path(), "post.html", &body);
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"content_style":{"enabled":true,"extra_rules":[{"id":"custom-word","type":"presence","pattern":"Leuchtturm","level":"warning"}]}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "content-style/em-dash-density"),
        "Built-in default rule should still run alongside extra_rules: {findings:?}"
    );
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "content-style/custom-word"),
        "Custom extra_rules entry should also fire: {findings:?}"
    );
}

#[test]
fn content_style_severity_off_disables_rule() {
    let dir = TempDir::new().unwrap();
    let body = "Hier folgt der Text mit etwas Kontext. Ich hoffe, das hilft! Und hier geht es weiter im Artikel mit mehr Inhalt.";
    write_article_page(dir.path(), "post.html", body);
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"content_style":{"enabled":true,"extra_rules":[{"id":"chatbot-leftover-off","type":"presence","pattern":"Ich hoffe, das hilft","level":"off"}]}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"] == "content-style/chatbot-leftover-off"),
        "A rule with level 'off' must never produce findings: {findings:?}"
    );
}

#[test]
fn content_style_sentence_length_uniformity_triggers() {
    let dir = TempDir::new().unwrap();
    // 10 sentences, each exactly 6 words -> coefficient of variation == 0
    let mut body = String::new();
    for _ in 0..10 {
        body.push_str("Das ist ein sehr kurzer Satz. ");
    }
    write_article_page(dir.path(), "post.html", &body);
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"content_style":{"enabled":true,"rules":[{"id":"uniform-rhythm","type":"sentence_length_uniformity","threshold":0.3,"min_sentences":8,"level":"info"}]}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "content-style/uniform-rhythm"),
        "Perfectly uniform sentence lengths should trigger sentence_length_uniformity: {findings:?}"
    );
}

#[test]
fn content_style_sentence_length_uniformity_ignores_varied_prose() {
    let dir = TempDir::new().unwrap();
    let body = "Kurzer Satz hier. Dies hier ist ein deutlich längerer Satz mit vielen zusätzlichen Wörtern und Nebensatz. Mittel. Und wieder ein anderer Satz mit anderer Länge und Struktur als die vorherigen Beispiele hier. Kurz. Ein ausführlicherer Satz mit Aufzählungen, Kommas und einem Nebensatz, der die Länge deutlich erhöht.";
    write_article_page(dir.path(), "post.html", body);
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"content_style":{"enabled":true,"rules":[{"id":"uniform-rhythm","type":"sentence_length_uniformity","threshold":0.3,"min_sentences":4,"level":"info"}]}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"] == "content-style/uniform-rhythm"),
        "Varied sentence lengths should not trigger sentence_length_uniformity: {findings:?}"
    );
}

#[test]
fn content_style_invalid_regex_rejected_by_config_validation() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    let (_stdout, stderr, code) = run_audit(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"content_style":{"enabled":true,"extra_rules":[{"id":"broken","type":"presence","pattern":"("}]}}"#,
    );
    assert_eq!(code, 2, "invalid regex must fail config validation");
    assert!(
        stderr.contains("broken"),
        "error should mention the offending rule id: {stderr}"
    );
}

#[test]
fn content_style_density_rule_uses_documented_type_name() {
    let dir = TempDir::new().unwrap();
    write_article_page(
        dir.path(),
        "post.html",
        "This short article contains one em dash — and enough surrounding words for the rule.",
    );
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"content_style":{"enabled":true,"rules":[{"id":"custom-density","type":"density_per_1000_words","pattern":"—","threshold":1}]}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|finding| finding["rule_id"] == "content-style/custom-density"),
        "the documented density rule type should deserialize and run: {findings:?}"
    );
}

#[test]
fn content_style_invalid_rule_type_rejected_during_deserialization() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    let (_stdout, stderr, code) = run_audit(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"content_style":{"enabled":true,"rules":[{"id":"typoed-density","type":"density_per1000_words","pattern":"—","threshold":12}]}}"#,
    );
    assert_eq!(code, 2, "invalid rule types must fail config parsing");
    assert!(
        stderr.contains("density_per1000_words") && stderr.contains("density_per_1000_words"),
        "error should show the invalid value and a valid alternative: {stderr}"
    );
}

#[test]
fn content_style_invalid_selector_rejected_by_config_validation() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    let (_stdout, stderr, code) = run_audit(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"content_style":{"enabled":true,"content_selector":"article["}}"#,
    );
    assert_eq!(
        code, 2,
        "invalid content selector must fail config validation"
    );
    assert!(
        stderr.contains("content_style.content_selector"),
        "error should name the invalid option: {stderr}"
    );
}

#[test]
fn content_style_invalid_exclude_glob_rejected_by_config_validation() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    let (_stdout, stderr, code) = run_audit(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"content_style":{"enabled":true,"exclude":["["]}}"#,
    );
    assert_eq!(
        code, 2,
        "invalid content style exclude glob must fail validation"
    );
    assert!(
        stderr.contains("content_style.exclude"),
        "error should name the invalid option: {stderr}"
    );
}

#[test]
fn content_style_editorial_preset_enables_defaults() {
    let dir = TempDir::new().unwrap();
    let mut body = String::new();
    for i in 0..30 {
        body.push_str(&format!(
            "Dies ist Satz Nummer {i} mit einem Gedankenstrich — und noch mehr Text danach. "
        ));
    }
    write_article_page(dir.path(), "post.html", &body);
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"preset":"editorial"}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "content-style/em-dash-density"),
        "The editorial preset should enable content_style with its built-in defaults: {findings:?}"
    );
}

#[test]
fn content_style_extra_rules_append_under_preset() {
    let dir = TempDir::new().unwrap();
    let mut body = String::new();
    for i in 0..30 {
        body.push_str(&format!(
            "Dies ist Satz Nummer {i} mit einem Gedankenstrich — und dann noch das Wort Leuchtturm im Text. "
        ));
    }
    write_article_page(dir.path(), "post.html", &body);
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"preset":"editorial","content_style":{"extra_rules":[{"id":"custom-word","type":"presence","pattern":"Leuchtturm","level":"warning"}]}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "content-style/em-dash-density"),
        "editorial preset defaults must survive alongside a user-set extra_rules field: {findings:?}"
    );
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "content-style/custom-word"),
        "extra_rules must append even when content_style.enabled comes from a preset: {findings:?}"
    );
}

// ==========================================================================
// New Feature Tests (Fonts, View Transitions, llms.txt, HTML Report)
// ==========================================================================

#[test]
fn fonts_missing_font_display() {
    let dir = TempDir::new().unwrap();
    let html = r#"<!DOCTYPE html><html lang="en"><head><title>Font Test</title><style>@font-face { font-family: 'MyFont'; src: url('/font.woff2'); }</style></head><body><h1>Hello</h1></body></html>"#;
    fs::write(dir.path().join("index.html"), html).unwrap();

    let (json, _) = run_audit_json(dir.path(), r#"{"fonts":{"enabled":true}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(findings
        .iter()
        .any(|f| f["rule_id"] == "fonts/missing-font-display"));
}

#[test]
fn fonts_only_require_preload_for_self_hosted_fonts() {
    let dir = TempDir::new().unwrap();
    let html = r#"<!DOCTYPE html><html lang="en"><head><title>Font Test</title><link rel="stylesheet" href="/styles.css"></head><body><h1>Hello</h1></body></html>"#;
    fs::write(dir.path().join("index.html"), html).unwrap();
    fs::write(dir.path().join("styles.css"), "body { color: black; }").unwrap();

    let (json, _) = run_audit_json(dir.path(), r#"{"fonts":{"enabled":true}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(!findings
        .iter()
        .any(|f| f["rule_id"] == "fonts/missing-preload"));
}

#[test]
fn view_transitions_duplicate_name() {
    let dir = TempDir::new().unwrap();
    let html = r#"<!DOCTYPE html><html lang="en"><head><title>VT Test</title></head><body><h1 data-astro-transition-scope="astro-a-1">Title 1</h1><h2 data-astro-transition-scope="astro-b-2">Title 2</h2><p data-astro-transition-scope="astro-c-3">Text</p></body></html>"#;
    // As Astro writes it: the name is in a style rule, not on the element.
    let html = html.replace(
        "</head>",
        r#"<style>[data-astro-transition-scope="astro-a-1"] { view-transition-name: hero; }@layer astro { ::view-transition-old(hero) { animation: none } }</style><style>[data-astro-transition-scope="astro-b-2"] { view-transition-name: hero; }</style><style>[data-astro-transition-scope="astro-c-3"] { view-transition-name: astro-c-3; }</style></head>"#,
    );
    fs::write(dir.path().join("index.html"), html).unwrap();

    let (json, _) = run_audit_json(dir.path(), r#"{"view_transitions":{"enabled":true}}"#);
    let duplicates: Vec<&str> = json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule_id"] == "view-transitions/duplicate-name")
        .map(|f| f["location"]["selector"].as_str().unwrap())
        .collect();
    assert_eq!(duplicates, ["[data-astro-transition-scope='astro-b-2']"]);
}

#[test]
fn view_transitions_do_not_infer_client_router_from_astro_assets() {
    let dir = TempDir::new().unwrap();
    let html = r#"<!DOCTYPE html><html lang="en"><head><title>VT Test</title><script src="/_astro/client.js"></script></head><body><h1>Title</h1><a href="https://example.org">External</a></body></html>"#;
    fs::write(dir.path().join("index.html"), html).unwrap();

    let (json, _) = run_audit_json(dir.path(), r#"{"view_transitions":{"enabled":true}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(!findings
        .iter()
        .any(|f| f["rule_id"] == "view-transitions/missing-reload-hint"));
}

#[test]
fn view_transitions_external_links_need_no_reload_hint() {
    // Astro's ClientRouter never intercepts cross-origin links (#154).
    let dir = TempDir::new().unwrap();
    let html = r#"<!DOCTYPE html><html lang="en"><head><title>VT Test</title></head><body><nav data-astro-transition-persist="nav">Nav</nav><h1>Title</h1><a href="https://example.org/source">Source</a></body></html>"#;
    fs::write(dir.path().join("index.html"), html).unwrap();

    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"view_transitions":{"enabled":true,"check_external_reload":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(!findings
        .iter()
        .any(|f| f["rule_id"] == "view-transitions/missing-reload-hint"));
}

#[test]
fn html_validation_reports_one_problem_once() {
    // html-conform names an unnecessary rowgroup role under two rule ids (#153).
    let dir = TempDir::new().unwrap();
    let html = r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><title>Table</title></head><body><main><h1>Table</h1><table aria-label="Hours"><tbody role="rowgroup"><tr><th scope="row">Mon</th><td>9-5</td></tr></tbody></table></main></body></html>"#;
    fs::write(dir.path().join("index.html"), html).unwrap();

    let (json, _) = run_audit_json(dir.path(), r#"{"html_validation":{"enabled":true}}"#);
    let rowgroup: Vec<_> = json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| {
            f["message"]
                .as_str()
                .is_some_and(|m| m.contains("\"rowgroup\" role is unnecessary"))
        })
        .collect();
    assert_eq!(rowgroup.len(), 1, "{rowgroup:?}");
}

#[test]
fn ai_visibility_missing_llms_txt() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");

    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"ai_visibility":{"enabled":true,"require_llms_txt":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(findings
        .iter()
        .any(|f| f["rule_id"] == "ai-visibility/missing-llms-txt"));
}

#[test]
fn ai_visibility_reports_broken_llms_txt_links() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    fs::write(
        dir.path().join("llms.txt"),
        "# Site\n\n[Missing page](/missing/)",
    )
    .unwrap();

    let (json, _) = run_audit_json(dir.path(), r#"{"ai_visibility":{"enabled":true}}"#);
    let findings = json["findings"].as_array().unwrap();
    assert!(findings
        .iter()
        .any(|f| f["rule_id"] == "ai-visibility/llms-txt-broken-link"));
}

#[test]
fn ai_visibility_llms_full_source_lines() {
    // #143: only URL values after `Source:` are link targets; prose such as
    // "Source: not public." in a page's text is not.
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    fs::write(
        dir.path().join("llms-full.txt"),
        "# Site\n\n# Home\n\nSource: /\n\nSource: not public.\n\n# Gone\n\nSource: /gone/\n",
    )
    .unwrap();

    let (json, _) = run_audit_json(dir.path(), r#"{"ai_visibility":{"enabled":true}}"#);
    let broken: Vec<String> = json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule_id"] == "ai-visibility/llms-txt-broken-link")
        .map(|f| f["message"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(broken.len(), 1, "{broken:?}");
    assert!(broken[0].contains("'/gone/'"));
}

#[test]
fn html_format_renders_html_to_stdout() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");

    let (stdout, _, code) = run_audit(dir.path(), r#"{"format":"html"}"#);
    assert_eq!(code, 0);
    assert!(stdout.starts_with("<!DOCTYPE html>"));
}

// ==========================================================================
// Migration der Regelkennungen auf a11y-rules
// ==========================================================================

/// Eine Baseline, die noch die alte Kennung trägt, unterdrückt den Befund
/// weiterhin. Das ist der Migrationspfad: Wer eine Baseline committet hat,
/// soll nicht beim nächsten Update einen Schwall neuer Fehler sehen.
#[test]
fn baseline_mit_alter_kennung_unterdrueckt_weiterhin() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><title>T</title></head><body><h1>T</h1><img src="/x.png"></body></html>"#,
    )
    .unwrap();
    let baseline_path = dir.path().join("baseline.json");
    let baseline_str = baseline_path.to_string_lossy().replace('\\', "/");

    // Von Hand geschrieben, mit der Kennung von vor der Umstellung.
    fs::write(
        &baseline_path,
        r#"{"version":1,"findings":[{"rule_id":"a11y/img-alt","file":"index.html","selector":""}]}"#,
    )
    .unwrap();

    let (json, _) = run_audit_json(dir.path(), &format!(r#"{{"baseline":"{}"}}"#, baseline_str));
    let alt_befunde = json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule_id"] == "images/alt-missing" || f["rule_id"] == "images/alt-missing")
        .count();
    assert_eq!(
        alt_befunde, 0,
        "die alte Baseline-Kennung muss weiter greifen"
    );
}

/// Dasselbe für `severity`-Overrides aus `astro.config.mjs`.
#[test]
fn severity_override_mit_alter_kennung_greift_weiterhin() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><title>T</title></head><body><h1>T</h1><img src="/x.png"></body></html>"#,
    )
    .unwrap();

    let (json, _) = run_audit_json(dir.path(), r#"{"severity":{"a11y/img-alt":"off"}}"#);
    let vorhanden = json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["rule_id"] == "a11y/img-alt" || f["rule_id"] == "images/alt-missing");
    assert!(!vorhanden, "off unter der alten Kennung muss abschalten");
}

// ==========================================================================
// Terminal output: colour policy and verbose progress (#56)
// ==========================================================================

#[test]
fn color_always_styles_piped_report() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");

    let (stdout, _, _) = run_audit(dir.path(), r#"{"color":"always"}"#);
    assert!(
        stdout.contains("\x1b["),
        "expected ANSI styles, got:\n{stdout}"
    );
    assert!(
        !stdout.contains("[OK]"),
        "expected Unicode symbols, got:\n{stdout}"
    );
}

#[test]
fn color_auto_stays_plain_when_piped() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");

    let (stdout, _, _) = run_audit(dir.path(), "{}");
    assert!(
        !stdout.contains("\x1b["),
        "expected no ANSI styles, got:\n{stdout}"
    );
}

#[test]
fn verbose_progress_uses_runemark_lifecycle() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");

    let (_, stderr, _) = run_audit(dir.path(), r#"{"progress_verbose":true}"#);
    assert!(
        stderr.starts_with("Auditing 1 pages (0/"),
        "unexpected start line:\n{stderr}"
    );
    assert!(
        stderr.contains("html_basics"),
        "missing per-check line:\n{stderr}"
    );
    assert!(
        stderr.contains("[INFO] Checks complete"),
        "missing finish line:\n{stderr}"
    );
}

#[test]
fn a11y_findings_identify_exact_elements_in_every_report_format() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!doctype html><html lang="en"><head><title>Test</title></head><body>
        <!-- whitespace and comments do not affect CSS positions -->
        <main><h1>Test</h1><input type="text"><svg><title>Map</title></svg></main>
        <nav><a href="/about/">About</a></nav></body></html>"#,
    )
    .unwrap();
    let (json, _) = run_audit_json(dir.path(), "{}");
    let finding = json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["rule_id"] == "forms/label-missing")
        .unwrap();
    let selector = finding["location"]["selector"].as_str().unwrap();
    let html =
        scraper::Html::parse_document(&fs::read_to_string(dir.path().join("index.html")).unwrap());
    let parsed = scraper::Selector::parse(selector).unwrap();
    let matches: Vec<_> = html.select(&parsed).collect();
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].value().name(), "input");
    let navigation = json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["rule_id"] == "navigation/location-missing")
        .unwrap();
    assert!(navigation["help"].as_str().unwrap().contains("home/logo"));
    for format in ["text", "markdown", "sarif"] {
        let config = serde_json::json!({"format": format}).to_string();
        let (output, _, _) = run_audit(dir.path(), &config);
        assert!(
            output.contains(selector),
            "{format} omitted {selector}: {output}"
        );
    }
}

#[test]
fn localized_breadcrumb_without_a_list_marks_the_current_location() {
    let dir = TempDir::new().unwrap();
    let page = dir.path().join("index.html");
    for (label, expect_missing) in [("Brotkrumen", false), ("Hauptnavigation", true)] {
        fs::write(&page, format!(
            r#"<html lang="de"><body><nav aria-label="{label}"><a href="/">Startseite</a> / <span>Kontakt</span></nav></body></html>"#
        )).unwrap();
        let (json, _) = run_audit_json(dir.path(), r#"{"preset":"standard"}"#);
        let missing = json["findings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["rule_id"] == "navigation/location-missing");
        assert_eq!(missing, expect_missing, "{label}");
    }
}

#[test]
fn published_a11y_rules_avoid_quiz_search_and_marked_language_false_positives() {
    let dir = TempDir::new().unwrap();
    let german = "Die Daten und die Informationen sind für die Menschen und werden mit den Quellen auf der Seite als Grundlage für die weiteren Untersuchungen bereitgestellt.";
    fs::write(dir.path().join("index.html"), format!(r#"<!doctype html><html lang="en"><head><title>Test</title></head><body><main><h1>Test</h1>
        <label><input id="quiz-radio" type="radio">Das Datum einer wichtigen Erfindung</label>
        <label><input id="quiz-checkbox" type="checkbox">The date of an important invention</label>
        <label><input id="real-date" type="text" autocomplete="bday">Date of birth</label>
        <input id="search" type="search" aria-label="Country">
        <div role="search"><input id="search-region" type="text" aria-label="Country"></div>
        <input id="combobox" type="text" role="combobox" aria-label="Country">
        <input id="personal" type="text" aria-label="Country">
        <ul><li id="marked"><cite lang="de">{german}</cite> · licence: CC BY 4.0 · retrieved 29 September 2026</li>
        <li id="unmarked"><cite>{german}</cite></li></ul>
        </main></body></html>"#)).unwrap();
    let (json, _) = run_audit_json(dir.path(), "{}");
    let html =
        scraper::Html::parse_document(&fs::read_to_string(dir.path().join("index.html")).unwrap());
    for (rule, expected) in [
        ("forms/instructions-missing", "real-date"),
        ("forms/purpose-missing", "personal"),
        ("language/part-unmarked", "unmarked"),
    ] {
        let findings: Vec<_> = json["findings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| f["rule_id"] == rule)
            .collect();
        assert_eq!(findings.len(), 1, "{rule}: {findings:?}");
        let selector =
            scraper::Selector::parse(findings[0]["location"]["selector"].as_str().unwrap())
                .unwrap();
        assert_eq!(
            html.select(&selector).next().unwrap().value().attr("id"),
            Some(expected)
        );
    }
}

fn rule_files<'a>(json: &'a serde_json::Value, rule: &str) -> Vec<&'a str> {
    json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule_id"] == rule)
        .filter_map(|f| f["location"]["file"].as_str())
        .collect()
}

/// A page whose only errors are a missing canonical (seo, first module) and
/// the given broken links (links, second module).
fn write_page_without_canonical(dir: &Path, rel_path: &str, broken_links: &[&str]) {
    let links: String = broken_links
        .iter()
        .map(|href| format!(r#"<a href="{href}">Broken</a>"#))
        .collect();
    let full = dir.join(rel_path);
    if let Some(parent) = full.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(
        full,
        format!(
            r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Page</title></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Page</h1>{links}</main></body></html>"#
        ),
    )
    .unwrap();
}

/// Issue #93: findings suppressed by the baseline must not use up the
/// max_errors budget and hide new errors.
#[test]
fn baseline_suppressed_errors_do_not_stop_the_audit_early() {
    let dir = TempDir::new().unwrap();
    let baseline = dir.path().join("baseline.json");
    write_page_without_canonical(dir.path(), "index.html", &["/missing-1/"]);
    let config = |extra: &str| {
        format!(
            r#"{{"site":{{"base_url":"https://example.com"}},"canonical":{{"require":true}},"baseline":"{}"{extra}}}"#,
            baseline.display().to_string().replace('\\', "\\\\")
        )
    };
    let (_, code) = run_audit_json(dir.path(), &config(r#","write_baseline":true"#));
    assert_eq!(code, 0, "writing the baseline succeeds");

    write_page_without_canonical(dir.path(), "index.html", &["/missing-1/", "/missing-2/"]);
    let (json, code) = run_audit_json(dir.path(), &config(r#","max_errors":1"#));
    let broken: Vec<&str> = json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule_id"] == "links/broken")
        .filter_map(|f| f["message"].as_str())
        .collect();
    assert_eq!(broken.len(), 1, "only the new broken link: {broken:?}");
    assert!(broken[0].contains("/missing-2/"));
    assert_eq!(code, 1);
}

/// Issue #93: recording a baseline ignores max_errors, so the snapshot is complete.
#[test]
fn writing_a_baseline_ignores_max_errors() {
    let dir = TempDir::new().unwrap();
    let baseline = dir.path().join("baseline.json");
    write_page_without_canonical(dir.path(), "index.html", &["/missing-1/"]);
    let (_, code) = run_audit_json(
        dir.path(),
        &format!(
            r#"{{"site":{{"base_url":"https://example.com"}},"canonical":{{"require":true}},"baseline":"{}","write_baseline":true,"max_errors":1}}"#,
            baseline.display().to_string().replace('\\', "\\\\")
        ),
    );
    assert_eq!(code, 0);
    let written = fs::read_to_string(&baseline).unwrap();
    assert!(written.contains("links/broken"), "{written}");
}

/// Issue #94: stopping at exactly max_errors skips later checks, so the run is truncated.
#[test]
fn max_errors_reached_exactly_marks_the_run_truncated() {
    let dir = TempDir::new().unwrap();
    write_page_without_canonical(dir.path(), "index.html", &["/missing/"]);
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"canonical":{"require":true},"max_errors":1}"#,
    );
    assert!(
        rule_files(&json, "links/broken").is_empty(),
        "links check skipped"
    );
    assert_eq!(json["summary"]["truncated"], true);
}

/// Issue #95: @astrojs/sitemap writes sitemap-index.xml plus child sitemaps.
#[test]
fn sitemap_index_children_are_read() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    fs::write(
        dir.path().join("sitemap-index.xml"),
        r#"<?xml version="1.0" encoding="UTF-8"?><sitemapindex xmlns="http://www.sitemaps.org/schemas/sitemap/0.9"><sitemap><loc>https://example.com/sitemap-0.xml</loc></sitemap></sitemapindex>"#,
    )
    .unwrap();
    fs::write(
        dir.path().join("sitemap-0.xml"),
        r#"<?xml version="1.0" encoding="UTF-8"?><urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9"><url><loc>https://example.com/</loc></url><url><loc>https://example.com/gone/?a=1&amp;b=2</loc></url></urlset>"#,
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"sitemap":{"require":true,"entries_must_exist_in_dist":true}}"#,
    );
    assert!(rule_files(&json, "sitemap/missing").is_empty());
    assert!(rule_files(&json, "sitemap/canonical-missing").is_empty());
    let stale: Vec<&str> = json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule_id"] == "sitemap/entry-not-in-dist")
        .filter_map(|f| f["message"].as_str())
        .collect();
    assert_eq!(stale.len(), 1, "{stale:?}");
    assert!(
        stale[0].contains("https://example.com/gone/?a=1&b=2"),
        "entity decoded: {stale:?}"
    );
    assert_eq!(
        rule_files(&json, "sitemap/entry-not-in-dist"),
        ["sitemap-0.xml"]
    );
}

/// Issue #95: a child sitemap missing from dist is reported, not silently skipped.
#[test]
fn sitemap_index_missing_child_is_reported() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    fs::write(
        dir.path().join("sitemap-index.xml"),
        r#"<?xml version="1.0" encoding="UTF-8"?><sitemapindex><sitemap><loc>https://example.com/sitemap-9.xml</loc></sitemap></sitemapindex>"#,
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"sitemap":{"require":true}}"#,
    );
    assert_eq!(
        rule_files(&json, "sitemap/parse-error"),
        ["sitemap-index.xml"]
    );
}

/// Issue #99: with both dimension checks on, an image gets one finding.
#[test]
fn image_dimensions_reported_once() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("image.png"), b"png").unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><title>T</title></head><body><main><h1>T</h1><img src="/image.png" alt="Image"></main></body></html>"#,
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"assets":{"check_image_dimensions":true},"images":{"check_missing_dimensions":true}}"#,
    );
    assert_eq!(
        rule_files(&json, "images/missing-dimensions"),
        ["index.html"]
    );
    assert!(rule_files(&json, "assets/img-dimensions").is_empty());
}

/// Issue #100: og:image may come from a CDN; og:url must use the production origin.
#[test]
fn golive_og_image_from_cdn() {
    let dir = TempDir::new().unwrap();
    let page = |image: &str, url: &str| {
        format!(
            r#"<!DOCTYPE html><html lang="en"><head><title>T</title><meta property="og:url" content="{url}"><meta property="og:image" content="{image}"></head><body><main><h1>T</h1></main></body></html>"#
        )
    };
    let write = |name: &str, html: String| {
        let path = dir.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, html).unwrap();
    };
    write(
        "index.html",
        page("https://example.com/a.jpg", "https://example.com/"),
    );
    write(
        "cdn/index.html",
        page("https://cdn.example.com/a.jpg", "https://example.com/cdn/"),
    );
    write(
        "listed/index.html",
        page(
            "https://images.example.net/a.jpg",
            "https://example.com/listed/",
        ),
    );
    write(
        "other/index.html",
        page("https://elsewhere.org/a.jpg", "https://example.com/other/"),
    );
    write(
        "staging/index.html",
        page(
            "https://staging.example.com/a.jpg",
            "https://example.com/staging/",
        ),
    );
    write(
        "wrong-url/index.html",
        page("https://example.com/a.jpg", "https://cdn.example.com/x/"),
    );
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"go_live":{"enabled":true,"forbidden_domains":["staging.example.com"],"image_hosts":["images.example.net"]}}"#,
    );
    let mut origin = rule_files(&json, "golive/og-origin");
    origin.sort();
    assert_eq!(origin, ["other/index.html", "wrong-url/index.html"]);
    assert_eq!(
        rule_files(&json, "golive/forbidden-domain"),
        ["staging/index.html"]
    );
}

/// Issue #102: min_cta_per_page is a count, not a switch.
#[test]
fn ux_min_cta_per_page_counts_elements() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><title>T</title></head><body><main><h1>T</h1><a href="/contact/">Contact us and get started</a></main></body></html>"#,
    )
    .unwrap();
    let run = |min: usize| {
        let (json, _) = run_audit_json(
            dir.path(),
            &format!(r#"{{"ux_heuristics":{{"enabled":true,"min_cta_per_page":{min}}}}}"#),
        );
        rule_files(&json, "ux/no-cta").len()
    };
    assert_eq!(run(0), 0, "zero disables the check");
    assert_eq!(run(1), 0, "one CTA, even matching two keywords");
    assert_eq!(run(2), 1, "one CTA is fewer than two");
}

/// Issue #98: a group set to 'warn' caps all findings of its modules.
#[test]
fn warn_modules_cap_severity() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("image.png"), b"png").unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><title>T</title></head><body><main><h1>T</h1><img src="/image.png" alt="Image"></main></body></html>"#,
    )
    .unwrap();
    let severity = |config: &str| {
        let (json, _) = run_audit_json(dir.path(), config);
        json["findings"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["rule_id"] == "images/missing-dimensions")
            .map(|f| f["severity"].as_str().unwrap().to_string())
    };
    let images = r#""images":{"check_missing_dimensions":true}"#;
    assert_eq!(severity(&format!("{{{images}}}")).as_deref(), Some("high"));
    assert_eq!(
        severity(&format!(r#"{{{images},"warn_modules":["images"]}}"#)).as_deref(),
        Some("medium")
    );
    assert_eq!(
        severity(&format!(
            r#"{{{images},"warn_modules":["images"],"severity":{{"images/missing-dimensions":"error"}}}}"#
        ))
        .as_deref(),
        Some("high"),
        "an explicit per-rule override wins"
    );
}

/// Issue #97: with an Astro `base`, public URLs carry the prefix while the
/// files sit at the root of dist.
#[test]
fn astro_base_maps_public_urls_to_dist() {
    let dir = TempDir::new().unwrap();
    let page = |canonical: &str, body: &str| {
        format!(
            r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>T</title><link rel="canonical" href="{canonical}"><link rel="stylesheet" href="/site/_astro/a.css"></head><body><header><nav><a href="/site/">Home</a></nav></header><main><h1>T</h1>{body}</main></body></html>"#
        )
    };
    fs::create_dir_all(dir.path().join("_astro")).unwrap();
    fs::write(dir.path().join("_astro/a.css"), "body{}").unwrap();
    fs::write(
        dir.path().join("index.html"),
        page(
            "https://example.com/site/",
            r#"<a href="/site/about/">About</a><a href="about/">Relative</a><a href="/about/">No base</a><img src="/_astro/missing-base.png" alt="x" width="1" height="1">"#,
        ),
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("about")).unwrap();
    fs::write(
        dir.path().join("about/index.html"),
        page("https://example.com/site/about/", ""),
    )
    .unwrap();
    fs::write(
        dir.path().join("sitemap-index.xml"),
        r#"<?xml version="1.0" encoding="UTF-8"?><sitemapindex><sitemap><loc>https://example.com/site/sitemap-0.xml</loc></sitemap></sitemapindex>"#,
    )
    .unwrap();
    fs::write(
        dir.path().join("sitemap-0.xml"),
        r#"<?xml version="1.0" encoding="UTF-8"?><urlset><url><loc>https://example.com/site/</loc></url><url><loc>https://example.com/site/about/</loc></url></urlset>"#,
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com","base_path":"/site"},"assets":{"check_broken_assets":true},"sitemap":{"require":true,"entries_must_exist_in_dist":true}}"#,
    );
    let messages = |rule: &str| -> Vec<String> {
        json["findings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| f["rule_id"] == rule)
            .map(|f| f["message"].as_str().unwrap().to_string())
            .collect()
    };
    let broken = messages("links/broken");
    assert_eq!(broken.len(), 1, "only the link without base: {broken:?}");
    assert!(broken[0].contains("'/about/'"), "{broken:?}");
    let assets = messages("assets/broken");
    assert_eq!(assets.len(), 1, "{assets:?}");
    assert!(assets[0].contains("/_astro/missing-base.png"), "{assets:?}");
    for rule in [
        "canonical/not-self",
        "canonical/target-missing",
        "sitemap/missing",
        "sitemap/parse-error",
        "sitemap/canonical-missing",
        "sitemap/entry-not-in-dist",
    ] {
        assert!(messages(rule).is_empty(), "{rule}: {:?}", messages(rule));
    }
}

/// Issue #103: the word count covers visible text, not inline script or style.
#[test]
fn ai_word_count_ignores_script_and_style_text() {
    let dir = TempDir::new().unwrap();
    let script = "word ".repeat(500);
    fs::write(
        dir.path().join("index.html"),
        format!(
            r#"<!DOCTYPE html><html lang="en"><head><title>T</title><style>{script}</style></head><body><main><h1>T</h1><p>Only four visible words.</p><script>{script}</script></main></body></html>"#
        ),
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"ai_visibility":{"enabled":true,"require_llms_txt":false}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    let low = findings
        .iter()
        .find(|f| f["rule_id"] == "ai-visibility/low-word-count")
        .expect("a page with six visible words is short");
    assert_eq!(low["outcome"], "review");
    assert!(
        low["message"].as_str().unwrap().contains("~6 words"),
        "{}",
        low["message"]
    );
}

/// Issue #103: the AI and UX heuristics ask for review, they do not fail.
#[test]
fn heuristic_ai_and_ux_findings_are_review() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><title>T</title></head><body><main><h1>T</h1><p>Short.</p></main></body></html>"#,
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"ai_visibility":{"enabled":true,"require_llms_txt":false},"ux_heuristics":{"enabled":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    for id in [
        "ai-visibility/low-word-count",
        "ai-visibility/no-semantic-sections",
        "ai-visibility/missing-author-schema",
        "ux/no-cta",
        "ux/no-trust-signals",
    ] {
        let f = findings
            .iter()
            .find(|f| f["rule_id"] == id)
            .unwrap_or_else(|| panic!("{id} missing"));
        assert_eq!(f["outcome"], "review", "{id}");
    }
    let noindex_dir = TempDir::new().unwrap();
    fs::write(
        noindex_dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><title>T</title><meta name="robots" content="noindex"></head><body><main><h1>T</h1></main></body></html>"#,
    )
    .unwrap();
    let (json, _) = run_audit_json(
        noindex_dir.path(),
        r#"{"ai_visibility":{"enabled":true,"require_llms_txt":false},"robots_meta":{"allow_noindex":false,"fail_if_noindex":true}}"#,
    );
    let noindex = json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["rule_id"] == "ai-visibility/noindex-page")
        .expect("noindex is reported when allow_noindex is false");
    assert_eq!(noindex["outcome"], "fail", "noindex is observed markup");
}

/// Issue #103: the removed duplicates still work in overrides and baselines.
#[test]
fn removed_duplicate_rule_ids_translate() {
    for (old, new) in [
        ("ai-visibility/lang-missing", "document/lang-missing"),
        ("ai-visibility/missing-og-title", "opengraph/title-missing"),
        (
            "ai-visibility/missing-og-description",
            "opengraph/description-missing",
        ),
        ("ai-visibility/missing-canonical", "canonical/missing"),
        ("ux/generic-link-text", "links/generic-name"),
    ] {
        let dir = TempDir::new().unwrap();
        fs::write(
            dir.path().join("index.html"),
            r#"<!DOCTYPE html><html><head><title>T</title></head><body><main><h1>T</h1><a href="/">read more</a></main></body></html>"#,
        )
        .unwrap();
        let config = |overrides: &str| {
            format!(
                r#"{{"ai_visibility":{{"enabled":true,"require_llms_txt":false}},"ux_heuristics":{{"enabled":true}},"opengraph":{{"require_og_title":true,"require_og_description":true}},"canonical":{{"require":true}},"severity":{{{overrides}}}}}"#
            )
        };
        let (json, _) = run_audit_json(dir.path(), &config(""));
        let has = |json: &serde_json::Value, id: &str| {
            json["findings"]
                .as_array()
                .unwrap()
                .iter()
                .any(|f| f["rule_id"] == id)
        };
        assert!(has(&json, new), "{new} reports what {old} used to");
        assert!(!has(&json, old), "{old} is gone");
        let (json, _) = run_audit_json(dir.path(), &config(&format!(r#""{old}":"off""#)));
        assert!(
            !has(&json, new),
            "an override on {old} also applies to {new}"
        );
    }
}

// ==========================================================================
// Error pages (#132)
// ==========================================================================

fn error_page_ids(json: &serde_json::Value) -> Vec<String> {
    json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["rule_id"].as_str().unwrap().to_string())
        .filter(|r| r.starts_with("error-pages/"))
        .collect()
}

const GOOD_404: &str = r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta name="robots" content="noindex"><title>Not found</title></head><body><main><h1>Page not found</h1><p>The page you were looking for does not exist or has moved to a new address. Please check the address for typing errors, or use the link below to get back to the start page of this site and find what you need from there.</p><a href="/">Home</a></main></body></html>"#;

#[test]
fn error_pages_missing_even_with_exclude_filter_and_on_by_default() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    let (json, _) = run_audit_json(dir.path(), "{}");
    assert_eq!(error_page_ids(&json), vec!["error-pages/404-missing"]);
    let (json, _) = run_audit_json(dir.path(), r#"{"error_pages":{"enabled":false}}"#);
    assert!(error_page_ids(&json).is_empty());

    let cfg = r#"{"error_pages":{"enabled":true},"filters":{"exclude":["404.html"]}}"#;
    let (json, _) = run_audit_json(dir.path(), cfg);
    assert_eq!(error_page_ids(&json), vec!["error-pages/404-missing"]);
}

#[test]
fn error_pages_good_404_is_clean_and_exclude_does_not_hide_problems() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    fs::write(dir.path().join("404.html"), GOOD_404).unwrap();
    let cfg = r#"{"error_pages":{"enabled":true},"filters":{"exclude":["404.html"]}}"#;
    let (json, _) = run_audit_json(dir.path(), cfg);
    assert!(error_page_ids(&json).is_empty(), "{json}");

    fs::write(
        dir.path().join("404.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><title>x</title></head><body><main><h1>Gone</h1></main></body></html>"#,
    )
    .unwrap();
    let (json, _) = run_audit_json(dir.path(), cfg);
    let ids = error_page_ids(&json);
    assert!(
        ids.contains(&"error-pages/404-sparse".to_string()),
        "{ids:?}"
    );
    assert!(
        ids.contains(&"error-pages/404-not-noindex".to_string()),
        "{ids:?}"
    );
}

#[test]
fn error_pages_in_sitemap() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    fs::write(dir.path().join("404.html"), GOOD_404).unwrap();
    fs::write(
        dir.path().join("sitemap.xml"),
        r#"<?xml version="1.0"?><urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9"><url><loc>https://example.com/</loc></url><url><loc>https://example.com/404/</loc></url></urlset>"#,
    )
    .unwrap();
    let cfg = r#"{"site":{"base_url":"https://example.com"},"error_pages":{"enabled":true}}"#;
    let (json, _) = run_audit_json(dir.path(), cfg);
    assert_eq!(error_page_ids(&json), vec!["error-pages/404-in-sitemap"]);
}

#[test]
fn error_pages_not_wired_in_wrangler() {
    let proj = TempDir::new().unwrap();
    let dist = proj.path().join("dist");
    fs::create_dir_all(&dist).unwrap();
    write_valid_page(&dist, "index.html", "Home", "Home", "/");
    fs::write(dist.join("404.html"), GOOD_404).unwrap();
    let cfg = serde_json::json!({
        "error_pages": {"enabled": true},
        "project_root": proj.path().to_str().unwrap(),
    })
    .to_string();

    fs::write(
        proj.path().join("wrangler.toml"),
        "name = \"x\"\n[assets]\ndirectory = \"./dist\"\n",
    )
    .unwrap();
    let (json, _) = run_audit_json(&dist, &cfg);
    assert_eq!(error_page_ids(&json), vec!["error-pages/404-not-wired"]);

    fs::write(
        proj.path().join("wrangler.toml"),
        "name = \"x\"\n[assets]\ndirectory = \"./dist\"\nnot_found_handling = \"404-page\"\n",
    )
    .unwrap();
    let (json, _) = run_audit_json(&dist, &cfg);
    assert!(error_page_ids(&json).is_empty());

    fs::remove_file(proj.path().join("wrangler.toml")).unwrap();
    fs::write(
        proj.path().join("wrangler.jsonc"),
        "{ // c\n \"assets\": { \"directory\": \"./dist\", \"not_found_handling\": \"single-page-application\" } }",
    )
    .unwrap();
    let (json, _) = run_audit_json(&dist, &cfg);
    assert_eq!(error_page_ids(&json), vec!["error-pages/404-not-wired"]);

    // A Worker script (`main`) decides what unknown paths return (#147).
    fs::write(
        proj.path().join("wrangler.toml"),
        "name = \"x\"\nmain = \"./src/worker.ts\"\n[assets]\ndirectory = \"./dist\"\n",
    )
    .unwrap();
    let (json, _) = run_audit_json(&dist, &cfg);
    assert!(error_page_ids(&json).is_empty());
    fs::remove_file(proj.path().join("wrangler.toml")).unwrap();
    fs::write(
        proj.path().join("wrangler.jsonc"),
        "{ \"main\": \"./src/worker.ts\", \"assets\": { \"directory\": \"./dist\" } }",
    )
    .unwrap();
    let (json, _) = run_audit_json(&dist, &cfg);
    assert!(error_page_ids(&json).is_empty());
}

// ---- asset_cache (#133) ----

fn asset_cache_dist(headers: Option<&str>) -> TempDir {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    fs::create_dir_all(dir.path().join("images")).unwrap();
    for n in ["a", "b", "c", "d"] {
        fs::write(dir.path().join(format!("images/{n}.png")), b"x").unwrap();
    }
    fs::create_dir_all(dir.path().join("_astro")).unwrap();
    fs::write(dir.path().join("_astro/main.a1b2c3d4.js"), b"x").unwrap();
    if let Some(h) = headers {
        fs::write(dir.path().join("_headers"), h).unwrap();
    }
    dir
}

fn asset_cache_ids(dir: &TempDir) -> Vec<String> {
    let (json, _) = run_audit_json(dir.path(), r#"{"asset_cache":{"enabled":true}}"#);
    json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["rule_id"].as_str().unwrap().to_string())
        .filter(|id| {
            matches!(
                id.as_str(),
                "assets/no-cache-rule"
                    | "assets/hashed-without-immutable"
                    | "assets/unhashed-immutable"
            )
        })
        .collect()
}

#[test]
fn asset_cache_silent_without_headers_file() {
    let dir = asset_cache_dist(None);
    assert!(asset_cache_ids(&dir).is_empty());
}

#[test]
fn asset_cache_disabled_by_default() {
    let dir = asset_cache_dist(Some("/_astro/*\n  Cache-Control: max-age=60\n"));
    let (json, _) = run_audit_json(dir.path(), "{}");
    assert!(!json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["rule_id"] == "assets/hashed-without-immutable"));
}

#[test]
fn asset_cache_no_cache_rule_for_uncovered_directory() {
    let dir = asset_cache_dist(Some(
        "/_astro/*\n  Cache-Control: public, max-age=31536000, immutable\n",
    ));
    assert_eq!(asset_cache_ids(&dir), vec!["assets/no-cache-rule"]);
}

#[test]
fn asset_cache_hashed_without_immutable() {
    let dir = asset_cache_dist(Some(
        "/_astro/*\n  Cache-Control: public, max-age=3600\n/images/*\n  Cache-Control: public, max-age=86400\n",
    ));
    assert_eq!(
        asset_cache_ids(&dir),
        vec!["assets/hashed-without-immutable"]
    );
}

#[test]
fn asset_cache_plain_word_is_not_hashed() {
    // #141: `helpdesk` (8 letters) was taken for a content hash.
    let dir = asset_cache_dist(Some(
        "/_astro/*\n  Cache-Control: public, max-age=31536000, immutable\n/images/*\n  Cache-Control: public, max-age=86400\n",
    ));
    fs::write(dir.path().join("images/helpdesk.webp"), b"x").unwrap();
    assert!(asset_cache_ids(&dir).is_empty());
}

#[test]
fn asset_cache_unhashed_immutable() {
    let dir = asset_cache_dist(Some(
        "/*\n  Cache-Control: public, max-age=31536000, immutable\n",
    ));
    let ids = asset_cache_ids(&dir);
    assert!(ids.contains(&"assets/unhashed-immutable".to_string()));
    assert!(!ids.contains(&"assets/hashed-without-immutable".to_string()));
}

#[test]
fn asset_cache_later_rule_overrides_by_joining() {
    // Both rules match /_astro/*: values are joined, so the later rule's
    // max-age and immutable are present and the directory is fully covered.
    let dir = asset_cache_dist(Some(
        "/_astro/*\n  Cache-Control: public\n/_astro/*.js\n  Cache-Control: max-age=31536000, immutable\n/images/*\n  Cache-Control: public, max-age=60\n",
    ));
    assert!(asset_cache_ids(&dir).is_empty());
}

#[test]
fn asset_cache_detach_removes_earlier_value() {
    // The splat sets an immutable cache for everything; the later rule detaches it
    // for /images/*, which is then uncovered.
    let dir = asset_cache_dist(Some(
        "/*\n  Cache-Control: public, max-age=31536000, immutable\n/images/*\n  ! Cache-Control\n",
    ));
    let ids = asset_cache_ids(&dir);
    assert!(ids.contains(&"assets/no-cache-rule".to_string()));
    assert!(!ids.contains(&"assets/unhashed-immutable".to_string()));
}

#[test]
fn asset_cache_placeholder_pattern() {
    let dir = asset_cache_dist(Some(
        "/_astro/*\n  Cache-Control: public, max-age=31536000, immutable\n/images/:file\n  Cache-Control: public, max-age=60\n",
    ));
    // /images/a.png matches /images/:file, so the directory is covered.
    assert!(asset_cache_ids(&dir).is_empty());
}

#[test]
fn og_image_alt_missing() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"><meta property="og:image" content="https://example.com/a.jpg"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Test</h1></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"opengraph":{"require_og_image_alt":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "opengraph/image-alt-missing"),
        "opengraph/image-alt-missing should be reported"
    );
}

#[test]
fn og_image_alt_empty() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"><meta property="og:image" content="https://example.com/a.jpg"><meta property="og:image:alt" content=" "></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Test</h1></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"opengraph":{"require_og_image_alt":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "opengraph/image-alt-missing"),
        "opengraph/image-alt-missing should be reported"
    );
}

#[test]
fn og_image_alt_present_pass() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"><meta property="og:image" content="https://example.com/a.jpg"><meta property="og:image:alt" content="A hero"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Test</h1></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"opengraph":{"require_og_image_alt":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"] == "opengraph/image-alt-missing"),
        "opengraph/image-alt-missing should be not reported"
    );
}

#[test]
fn og_image_alt_no_image_pass() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Test</h1></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"opengraph":{"require_og_image_alt":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"] == "opengraph/image-alt-missing"),
        "opengraph/image-alt-missing should be not reported"
    );
}

#[test]
fn og_image_alt_disabled_by_default() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"><meta property="og:image" content="https://example.com/a.jpg"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Test</h1></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"opengraph":{}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"] == "opengraph/image-alt-missing"),
        "opengraph/image-alt-missing should be not reported"
    );
}

#[test]
fn twitter_image_alt_missing() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"><meta name="twitter:image" content="https://example.com/a.jpg"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Test</h1></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"opengraph":{"require_twitter_image_alt":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule_id"] == "opengraph/twitter-image-alt-missing"),
        "opengraph/twitter-image-alt-missing should be reported"
    );
}

#[test]
fn twitter_image_alt_present_pass() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"><meta name="twitter:image" content="https://example.com/a.jpg"><meta name="twitter:image:alt" content="A hero"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Test</h1></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"opengraph":{"require_twitter_image_alt":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"] == "opengraph/twitter-image-alt-missing"),
        "opengraph/twitter-image-alt-missing should be not reported"
    );
}

#[test]
fn twitter_image_alt_og_fallback_pass() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"><meta name="twitter:image" content="https://example.com/a.jpg"><meta property="og:image:alt" content="A hero"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Test</h1></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"opengraph":{"require_twitter_image_alt":true}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"] == "opengraph/twitter-image-alt-missing"),
        "opengraph/twitter-image-alt-missing should be not reported"
    );
}

#[test]
fn twitter_image_alt_disabled_by_default() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Test</title><link rel="canonical" href="https://example.com/"><meta name="twitter:image" content="https://example.com/a.jpg"></head><body><header><nav><a href="/">Home</a></nav></header><main><h1>Test</h1></main><footer><a href="/">Home</a></footer></body></html>"#,
    ).unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"opengraph":{}}"#,
    );
    let findings = json["findings"].as_array().unwrap();
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"] == "opengraph/twitter-image-alt-missing"),
        "opengraph/twitter-image-alt-missing should be not reported"
    );
}

#[test]
fn text_run_prints_module_summary_line() {
    let dir = TempDir::new().unwrap();
    write_valid_page(dir.path(), "index.html", "Home", "Home", "/");
    let (_, stderr, _) = run_audit(dir.path(), "{}");
    assert!(
        stderr.contains("optional modules active; off: ") && stderr.contains("content_sync"),
        "missing module summary:\n{stderr}"
    );
    assert!(!stderr.contains("off: html_validation"), "{stderr}");
}

// ---- barrierlab fixes: style-cascade 0.4.4, a11y-rules 0.31.7 (#163, #164, #150, #156, #151) ----

/// One page with `body` as its main content and `css` as `/s.css`; returns the rule ids of
/// the findings, with the given extra config merged in.
fn rule_ids_for(body: &str, css: &str, config: &str, lang: &str) -> Vec<String> {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        format!(
            r#"<!doctype html><html lang="{lang}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Test page title here</title><link rel="canonical" href="https://example.com/"><link rel="stylesheet" href="/s.css"></head><body><main><h1>Heading</h1>{body}</main></body></html>"#
        ),
    )
    .unwrap();
    fs::write(dir.path().join("s.css"), css).unwrap();
    let (json, _) = run_audit_json(dir.path(), config);
    json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["rule_id"].as_str().unwrap().to_string())
        .collect()
}

const PARA: &str =
    "<p>Some paragraph text that is long enough to be checked by the audit tool here.</p>";
const BASE_CFG: &str = r#"{"site":{"base_url":"https://example.com"}}"#;

#[test]
fn stylesheets_host_in_a_selector_list_does_not_hide_theme_variables() {
    // Tailwind v4 writes `:root,:host{…}`; `:host` matches nothing, `:root` still applies (#163).
    let css = ":root,:host{--bg:#fafafa;--fg:#222}body{color:var(--fg);background-color:var(--bg)}";
    let ids = rule_ids_for(PARA, css, BASE_CFG, "en");
    assert!(
        !ids.iter().any(|id| id == "contrast/text-undetermined"),
        "{ids:?}"
    );
}

#[test]
fn stylesheets_pseudo_element_rules_do_not_style_the_element() {
    // `::placeholder{line-height:1}` styles the placeholder only (#164).
    let cfg = r#"{"site":{"base_url":"https://example.com"},"content_style":{"enabled":true}}"#;
    for pseudo in ["::placeholder", "::-webkit-calendar-picker-indicator"] {
        let css = format!("body{{line-height:1.6}}{pseudo}{{line-height:1}}");
        let ids = rule_ids_for(PARA, &css, cfg, "en");
        assert!(
            !ids.iter().any(|id| id == "text/line-height-tight"),
            "{pseudo}: {ids:?}"
        );
    }
    // The element's own rule still counts.
    let ids = rule_ids_for(PARA, "p{line-height:1}", cfg, "en");
    assert!(
        ids.iter().any(|id| id == "text/line-height-tight"),
        "{ids:?}"
    );
}

#[test]
fn aria_menubar_with_submenu_or_sibling_has_children() {
    // A menubar owns menuitems even when other elements sit beside them (#150).
    let menubars = [
        r#"<ul role="menubar"><li role="none"><a href="/a/" role="menuitem">A</a></li><li role="none"><button type="button" role="menuitem" aria-expanded="false" aria-haspopup="true">More</button><ul role="menu" aria-label="More"><li role="none"><a href="/b/" role="menuitem">B</a></li></ul></li></ul>"#,
        r#"<ul role="menubar"><li role="none"><a href="/a/" role="menuitem">A</a><span>x</span></li></ul>"#,
        r#"<div role="menubar"><a href="/a/" role="menuitem">A</a><span>x</span></div>"#,
    ];
    for menubar in menubars {
        let ids = rule_ids_for(menubar, "", BASE_CFG, "en");
        assert!(
            !ids.iter().any(|id| id == "aria/required-children-missing"),
            "{menubar}: {ids:?}"
        );
    }
}

#[test]
fn links_german_start_is_not_a_generic_name() {
    // "Start" is the ordinary label of the home link on a German site (#156).
    let link = r#"<nav aria-label="Hauptnavigation"><a href="/">Start</a></nav>"#;
    let ids = rule_ids_for(link, "", BASE_CFG, "de");
    assert!(!ids.iter().any(|id| id == "links/generic-name"), "{ids:?}");
}

#[test]
fn motion_guard_through_another_class_of_the_element_is_recognised() {
    // `.wave` guards `.wave-1` through the same element, later and with equal specificity (#151).
    let body = r#"<div class="waves"><div class="wave wave-1"></div></div>"#;
    let anim = ".wave-1{animation:drift 10s linear infinite}@keyframes drift{from{transform:translateX(0)}to{transform:translateX(-100px)}}";
    let guarded =
        format!("{anim}@media (prefers-reduced-motion:reduce){{.wave{{animation:none}}}}");
    let ids = rule_ids_for(body, &guarded, BASE_CFG, "en");
    assert!(
        !ids.iter().any(|id| id == "motion/reduced-motion-ignored"),
        "{ids:?}"
    );
    // A guard that never matches the animated element does not count.
    let wrong = format!("{anim}@media (prefers-reduced-motion:reduce){{.other{{animation:none}}}}");
    let ids = rule_ids_for(body, &wrong, BASE_CFG, "en");
    assert!(
        ids.iter().any(|id| id == "motion/reduced-motion-ignored"),
        "{ids:?}"
    );
}

#[test]
fn closed_overlay_in_static_html_passes_with_inert() {
    // A scripted overlay rests as `inert` in the markup; `role="dialog"`, its name and
    // `aria-hidden` must not make the closed state fail (#149).
    let overlays = [
        r#"<div id="mobile-menu" role="dialog" aria-modal="true" aria-label="Navigation" inert><p>Contact us</p><a href="/">Start</a></div>"#,
        r#"<div id="mobile-menu" role="dialog" aria-modal="true" aria-label="Navigation" aria-hidden="true" inert><a href="/">Start</a></div>"#,
    ];
    for overlay in overlays {
        let ids = rule_ids_for(overlay, "", BASE_CFG, "en");
        for rule in [
            "inert/dialog-inert",
            "keyboard/hidden-focusable",
            "landmarks/content-outside",
        ] {
            assert!(
                !ids.iter().any(|id| id == rule),
                "{overlay}: {rule} in {ids:?}"
            );
        }
    }
    // An open native dialog that is inert is still a mistake.
    let ids = rule_ids_for(
        r#"<dialog open inert aria-label="Menu"><a href="/">Start</a></dialog>"#,
        "",
        BASE_CFG,
        "en",
    );
    assert!(ids.iter().any(|id| id == "inert/dialog-inert"), "{ids:?}");
}

// ---- JSON-LD dates (#167) ----

fn json_ld_date_ids(ld: &str) -> Vec<String> {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        format!(
            r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Test page title here</title><link rel="canonical" href="https://example.com/"><script type="application/ld+json">{ld}</script></head><body><main><h1>Heading</h1></main></body></html>"#
        ),
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"structured_data":{"check_json_ld":true}}"#,
    );
    json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["rule_id"].as_str().unwrap().to_string())
        .filter(|id| id.starts_with("structured-data/date-"))
        .collect()
}

#[test]
fn json_ld_dates_are_checked_in_every_node_and_nested_entity() {
    // Date only where Google expects a date-time, in a @graph node (#167).
    let ids = json_ld_date_ids(
        r#"{"@context":"https://schema.org","@graph":[{"@type":"ProfilePage","dateModified":"2026-11-15"}]}"#,
    );
    assert_eq!(ids, ["structured-data/date-time-missing"]);
    // Complete values: no finding.
    assert!(json_ld_date_ids(
        r#"{"@context":"https://schema.org","@type":"Article","datePublished":"2026-11-15T10:00:00+01:00","dateModified":"2026-11-16T08:00:00Z"}"#
    )
    .is_empty());
    // A date is fine where Google does not ask for a time.
    assert!(json_ld_date_ids(
        r#"{"@context":"https://schema.org","@type":"Organization","foundingDate":"1999-05-01"}"#
    )
    .is_empty());
    // Nested entity: an Event inside an Article.
    let ids = json_ld_date_ids(
        r#"{"@context":"https://schema.org","@type":"Article","about":{"@type":"Event","startDate":"2026-11-15T10:00:00"}}"#,
    );
    assert_eq!(ids, ["structured-data/date-timezone-missing"]);
}

/// Messages of the `structured-data/missing-property` findings for one JSON-LD block.
fn json_ld_missing_properties(ld: &str) -> Vec<String> {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        format!(
            r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Test page title here</title><link rel="canonical" href="https://example.com/"><script type="application/ld+json">{ld}</script></head><body><main><h1>Heading</h1></main></body></html>"#
        ),
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"structured_data":{"check_json_ld":true}}"#,
    );
    json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule_id"] == "structured-data/missing-property")
        .map(|f| f["message"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn missing_required_property_is_worded_as_a_rich_result_precondition() {
    let missing = json_ld_missing_properties(
        r#"{"@context":"https://schema.org","@type":"SoftwareApplication","name":"App"}"#,
    );
    assert!(
        missing.iter().any(|m| m
            == "JSON-LD SoftwareApplication: Google shows no software application rich result without 'offers.price'"),
        "{missing:?}"
    );
    assert!(
        missing
            .iter()
            .any(|m| m.contains("without one of 'aggregateRating', 'review'")),
        "{missing:?}"
    );
}

#[test]
fn json_ld_reference_to_a_node_of_the_same_graph_counts_as_that_node() {
    let graph = |main_entity: &str| {
        format!(
            r##"{{"@context":"https://schema.org","@graph":[{{"@type":"ProfilePage","name":"Ada","mainEntity":{main_entity}}},{{"@type":"Person","@id":"https://example.com/#person","name":"Ada"}}]}}"##
        )
    };
    // The person is on the page: its name and type count for `mainEntity`.
    assert!(
        json_ld_missing_properties(&graph(r##"{"@id":"https://example.com/#person"}"##)).is_empty()
    );
    // A reference to a node that is not on the page still lacks the name.
    let missing = json_ld_missing_properties(&graph(r##"{"@id":"https://example.com/#nobody"}"##));
    assert!(
        missing.iter().any(|m| m.contains("mainEntity.name")),
        "{missing:?}"
    );
}

#[test]
fn json_ld_event_may_have_a_date_only_but_other_date_times_may_not() {
    // All-day event: Google accepts a date alone.
    assert!(json_ld_date_ids(
        r#"{"@context":"https://schema.org","@type":"Event","startDate":"2026-12-24","endDate":"2026-12-24"}"#
    )
    .is_empty());
    // A broadcast event is a publication: it needs a date-time.
    assert_eq!(
        json_ld_date_ids(
            r#"{"@context":"https://schema.org","@type":"BroadcastEvent","startDate":"2026-12-24"}"#
        ),
        ["structured-data/date-time-missing"]
    );
    // Other types: a date without time and a time without zone both fail.
    for (ld, rule) in [
        (
            r#"{"@context":"https://schema.org","@type":"VideoObject","uploadDate":"2026-11-15"}"#,
            "structured-data/date-time-missing",
        ),
        (
            r#"{"@context":"https://schema.org","@type":"BlogPosting","datePublished":"2026-11-15T10:00"}"#,
            "structured-data/date-timezone-missing",
        ),
        (
            r#"{"@context":"https://schema.org","@type":"Article","dateModified":"15.11.2026"}"#,
            "structured-data/date-invalid",
        ),
    ] {
        assert_eq!(json_ld_date_ids(ld), [rule]);
    }
}

#[test]
fn json_ld_date_format_problems_are_errors() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Test page title here</title><link rel="canonical" href="https://example.com/"><script type="application/ld+json">{"@context":"https://schema.org","@type":"ProfilePage","dateModified":"2026-11-15"}</script></head><body><main><h1>Heading</h1></main></body></html>"#,
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"structured_data":{"check_json_ld":true}}"#,
    );
    let finding = json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["rule_id"] == "structured-data/date-time-missing")
        .expect("date-time-missing finding");
    assert_eq!(finding["severity"], "high");
}

#[test]
fn json_ld_invalid_dates_and_wrong_order_are_reported() {
    let ids = json_ld_date_ids(
        r#"{"@context":"https://schema.org","@type":"Product","offers":{"@type":"Offer","priceValidUntil":"2026-02-30"}}"#,
    );
    assert_eq!(ids, ["structured-data/date-invalid"]);
    let ids = json_ld_date_ids(
        r#"{"@context":"https://schema.org","@type":"Article","datePublished":"2026-11-16T10:00:00Z","dateModified":"2026-11-15T10:00:00Z"}"#,
    );
    assert_eq!(ids, ["structured-data/date-order"]);
    let ids = json_ld_date_ids(
        r#"{"@context":"https://schema.org","@type":"Event","startDate":"2026-11-15T10:00:00+01:00","endDate":"2026-11-15T08:00:00Z"}"#,
    );
    assert_eq!(ids, ["structured-data/date-order"]);
    // Same day, date-only against a date-time: not an order error.
    assert!(json_ld_date_ids(
        r#"{"@context":"https://schema.org","@type":"WebPage","datePublished":"2026-11-15T10:00:00Z","dateModified":"2026-11-15"}"#
    )
    .is_empty());
}

#[test]
fn content_style_language_mismatch_ignores_passages_marked_with_other_lang() {
    let dir = TempDir::new().unwrap();
    let english =
        "This is an English source and it is written for the reader with clear examples. ";
    // German page; the English passages are marked up correctly.
    let marked = (0..8)
        .map(|_| format!("<span lang=\"en\">{english}</span>"))
        .collect::<String>();
    let german = "Dies ist ein deutscher Text und er ist für die Leser mit klaren Beispielen. ";
    let body = format!("{german}{german}{marked}");
    write_article_page(dir.path(), "marked.html", &body);
    // Same English text without `lang` still counts.
    let unmarked = (0..8).map(|_| english).collect::<String>();
    write_article_page(dir.path(), "unmarked.html", &unmarked);
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"content_style":{"enabled":true}}"#,
    );
    let flagged = |file: &str| {
        json["findings"].as_array().unwrap().iter().any(|f| {
            f["rule_id"] == "content-style/language-mismatch" && f["location"]["file"] == file
        })
    };
    assert!(!flagged("marked.html"), "{json:?}");
    assert!(flagged("unmarked.html"), "{json:?}");
}

#[test]
fn structured_data_graph_skips_urls_outside_base_and_known_routes() {
    let dir = TempDir::new().unwrap();
    let ld = |url: &str| {
        format!(
            r#"<script type="application/ld+json">{{"@context":"https://schema.org","@id":"{url}#x","@type":"WebSite","name":"X","url":"{url}"}}</script>"#
        )
    };
    let page = |ld: String| {
        format!(
            r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Home</title><link rel="canonical" href="https://example.com/app/">{ld}</head><body><h1>Home</h1></body></html>"#
        )
    };
    // One page per entity URL: the site root (another app on the same domain),
    // a route the integration declares, and one that is simply missing.
    let cases = [
        ("a", "https://example.com/"),
        ("b", "https://example.com/app/shared/"),
        ("c", "https://example.com/app/missing/"),
    ];
    for (name, url) in cases {
        fs::create_dir_all(dir.path().join(name)).unwrap();
        fs::write(dir.path().join(name).join("index.html"), page(ld(url))).unwrap();
    }
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com","base_path":"/app"},"links":{"known_routes":["/app/shared/**"]},"structured_data_graph":{"enabled":true}}"#,
    );
    let missing: Vec<_> = json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule_id"] == "structured-data-graph/internal-url-missing")
        .map(|f| f["message"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(missing.len(), 1, "{missing:?}");
    assert!(missing[0].contains("/app/missing/"), "{missing:?}");
}

// ---- Review findings after 0.15.0 ----

fn messages(json: &serde_json::Value, rule_id: &str) -> Vec<String> {
    json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule_id"] == rule_id)
        .map(|f| f["message"].as_str().unwrap().to_string())
        .collect()
}

fn json_path(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

/// One baseline entry covers one finding, also where the rule gives no exact place.
#[test]
fn baseline_reports_a_second_problem_of_the_same_rule_in_a_file() {
    let dir = TempDir::new().unwrap();
    let baseline = json_path(&dir.path().join("baseline.json"));
    let write = |body: &str| {
        fs::write(
            dir.path().join("index.html"),
            format!(
                r#"<!DOCTYPE html><html lang="en"><head><title>T</title></head><body><main><h1>T</h1>{body}</main></body></html>"#
            ),
        )
        .unwrap();
    };
    let config = |extra: &str| {
        format!(r#"{{"assets":{{"check_broken_assets":true}},"baseline":"{baseline}"{extra}}}"#)
    };
    let known = r#"<img src="/known.png" alt="A tree" width="1" height="1"><ul><p>x</p></ul>"#;
    write(known);
    run_audit_json(dir.path(), &config(r#","write_baseline":true"#));
    let (json, code) = run_audit_json(dir.path(), &config(""));
    assert_eq!(json["findings"].as_array().unwrap().len(), 0, "{json}");
    assert_eq!(code, 0);

    // The new problems come first in the file and move the known ones down.
    write(&format!(
        "\n\n<img src=\"/new.png\" alt=\"A house\" width=\"1\" height=\"1\"><dl><b>y</b></dl>{known}"
    ));
    let (json, code) = run_audit_json(dir.path(), &config(""));
    let assets = messages(&json, "assets/broken");
    assert_eq!(assets.len(), 1, "{assets:?}");
    assert!(assets[0].contains("/new.png"), "{assets:?}");
    // HTML findings carry no selector, which used to hide every further one.
    let html = messages(&json, "html/schema.html5");
    assert_eq!(html.len(), 1, "{html:?}");
    assert!(html[0].contains("}b`"), "{html:?}");
    assert_eq!(code, 1);
}

/// `groups: 'warn'` and an old rule id in `severity` name the same rule; the entry of the
/// user goes first in every run.
#[test]
fn user_severity_with_an_old_id_beats_the_warn_group() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><title>T</title></head><body><main><h1>T</h1><img src="/x.png" width="1" height="1"></main></body></html>"#,
    )
    .unwrap();
    let severity = |user: &str| {
        let (json, _) = run_audit_json(
            dir.path(),
            &format!(
                r#"{{"severity":{{{user}}},"group_severity":{{"images/alt-missing":"warning"}},"warn_modules":["a11y_core"]}}"#
            ),
        );
        json["findings"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["rule_id"] == "images/alt-missing")
            .map(|f| f["severity"].as_str().unwrap().to_string())
    };
    assert_eq!(severity("").as_deref(), Some("medium"));
    assert_eq!(severity(r#""images/*":"error""#).as_deref(), Some("high"));
    for _ in 0..12 {
        assert_eq!(severity(r#""a11y/img-alt":"off""#), None);
        assert_eq!(
            severity(r#""a11y/img-alt":"off","images/alt-missing":"error""#).as_deref(),
            Some("high"),
            "the current id wins over the old one"
        );
    }
}

#[test]
fn json_report_file_matches_stdout_and_its_folder_is_created() {
    let dir = TempDir::new().unwrap();
    let dist = dir.path().join("dist");
    fs::create_dir(&dist).unwrap();
    write_valid_page(&dist, "index.html", "Home", "Home", "/");
    let report = dir.path().join("reports/audit/report.json");
    let (json, _) = run_audit_json(
        &dist,
        &format!(
            r#"{{"a11y":{{"stylesheets":false}},"extra_reports":[{{"format":"json","path":"{}"}}]}}"#,
            json_path(&report)
        ),
    );
    let written: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&report).unwrap()).unwrap();
    assert!(!written["rule_runs"].as_array().unwrap().is_empty());
    assert_eq!(written, json);

    // A path that cannot be written is named.
    let blocked = json_path(&dist.join("index.html/report.json"));
    let (_, stderr, code) = run_audit(
        &dist,
        &format!(r#"{{"extra_reports":[{{"format":"json","path":"{blocked}"}}]}}"#),
    );
    assert_eq!(code, 2);
    assert!(stderr.contains("index.html"), "{stderr}");
}

#[test]
fn page_overview_handles_long_umlaut_paths_and_writes_the_json_report() {
    let dir = TempDir::new().unwrap();
    for prefix in ["a", "aa"] {
        let folder = dir.path().join(format!("{prefix}{}", "ü".repeat(60)));
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join("index.html"), "<title>T</title>").unwrap();
    }
    let report = dir.path().join("out/overview.json");
    let (stdout, stderr, code) = run_audit(
        dir.path(),
        &format!(
            r#"{{"page_overview":true,"extra_reports":[{{"format":"json","path":"{}"}}]}}"#,
            json_path(&report)
        ),
    );
    assert_eq!(code, 0, "{stderr}");
    assert!(stdout.contains("ü/index.html"), "{stdout}");
    let written: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&report).unwrap()).unwrap();
    assert_eq!(written["stats"]["total_pages"], 2);
}

#[test]
fn folders_without_a_page_and_http_links_to_the_own_site_are_checked() {
    let dir = TempDir::new().unwrap();
    write_valid_page(
        dir.path(),
        "blog/post/index.html",
        "Post",
        "Post",
        "/blog/post/",
    );
    write_valid_page(
        dir.path(),
        "hidden/index.html",
        "Hidden",
        "Hidden",
        "/hidden/",
    );
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><title>T</title></head><body><main><h1>T</h1><a href="/blog/">Folder</a><a href="/blog/post/">Post</a><a href="/hidden/">Filtered page</a><a href="http://example.com/gone/">Gone</a><a href="http://example.com/blog/post/">Old</a><a href="http://example.com:8080/x/">Other port</a></main></body></html>"#,
    )
    .unwrap();
    let (json, _) = run_audit_json(
        dir.path(),
        r#"{"site":{"base_url":"https://example.com"},"filters":{"exclude":["hidden/**"]}}"#,
    );
    let broken = messages(&json, "links/broken");
    assert_eq!(broken.len(), 2, "{broken:?}");
    assert!(broken[0].contains("'/blog/'"), "{broken:?}");
    assert!(broken[1].contains("http://example.com/gone/"), "{broken:?}");
    assert_eq!(messages(&json, "links/mixed-content").len(), 2);
}

#[test]
fn image_dimensions_skip_svg_with_query_and_templates() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("index.html"),
        r#"<!DOCTYPE html><html lang="en"><head><title>T</title></head><body><main><h1>T</h1><img src="/logo.svg?v=2" alt="Logo"><template><img src="/later.png" alt="Later"></template><img src="/photo.png?v=2" alt="Photo"></main></body></html>"#,
    )
    .unwrap();
    for (config, rule) in [
        (
            r#"{"images":{"check_missing_dimensions":true}}"#,
            "images/missing-dimensions",
        ),
        (
            r#"{"images":{"check_missing_dimensions":false},"assets":{"check_image_dimensions":true}}"#,
            "assets/img-dimensions",
        ),
    ] {
        let (json, _) = run_audit_json(dir.path(), config);
        let found = messages(&json, rule);
        assert!(!found.iter().any(|m| m.contains("later.png")), "{found:?}");
        assert!(found.iter().any(|m| m.contains("photo.png")), "{found:?}");
        if rule == "images/missing-dimensions" {
            assert_eq!(found.len(), 1, "{found:?}");
        }
    }
}
