//! `a11y.stylesheets`: berechnete Stile aus den Stylesheets im Build.
//!
//! Die Seiten liegen in `tests/fixtures/styles`. Geprüft wird über das Binary,
//! wie es der Astro-Integration begegnet.

use std::path::Path;

mod common;
use common::run_audit_json;

fn fixture() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/styles")
}

fn run(config: &str) -> serde_json::Value {
    run_audit_json(&fixture(), config).0
}

/// Die Befunde einer Regel-Familie je Datei.
fn contrast<'a>(json: &'a serde_json::Value, file: &str) -> Vec<&'a serde_json::Value> {
    json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| {
            f["rule_id"].as_str().unwrap().starts_with("contrast/") && f["location"]["file"] == file
        })
        .collect()
}

fn ids(findings: &[&serde_json::Value]) -> Vec<String> {
    findings
        .iter()
        .map(|f| f["rule_id"].as_str().unwrap().to_string())
        .collect()
}

const AN: &str = r#"{}"#;

fn assert_not_run(json: &serde_json::Value) {
    let alle: Vec<_> = json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule_id"].as_str().unwrap().starts_with("contrast/"))
        .collect();
    assert!(alle.is_empty(), "{alle:?}");
    let runs = json["rule_runs"].as_array().unwrap();
    assert!(runs
        .iter()
        .any(|r| r["rule_id"] == "contrast/text-insufficient"
            && r["not_run"] == "capability_missing"));
    assert!(json.get("inputs").is_none());
}

#[test]
fn switched_off_contrast_stays_not_run() {
    assert_not_run(&run(r#"{"a11y":{"stylesheets":false}}"#));
}

#[test]
fn fast_mode_switches_stylesheets_off() {
    assert_not_run(&run(r#"{"mode":"fast"}"#));
}

#[test]
fn on_by_default() {
    assert!(!contrast(&run("{}"), "index.html").is_empty());
}

#[test]
fn severity_prefix_covers_a_rule_family() {
    let json = run(r#"{"severity":{"contrast/*":"off"}}"#);
    let alle: Vec<_> = json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule_id"].as_str().unwrap().starts_with("contrast/"))
        .collect();
    assert!(alle.is_empty(), "{alle:?}");
    // Eine genaue Kennung gewinnt gegen das Präfix.
    let json = run(r#"{"severity":{"contrast/*":"off","contrast/text-insufficient":"warning"}}"#);
    let f = contrast(&json, "index.html");
    assert!(!f.is_empty());
    assert!(f
        .iter()
        .all(|f| f["rule_id"] == "contrast/text-insufficient"));
}

#[test]
fn linked_stylesheet_gives_failing_and_passing_text() {
    let json = run(AN);
    let f = contrast(&json, "index.html");
    // Genau ein Text ist zu hell: `.low`. `.good` besteht und meldet nichts.
    assert_eq!(ids(&f), ["contrast/text-insufficient"], "{f:?}");
    assert_eq!(f[0]["outcome"], "fail");
    assert!(f[0]["message"].as_str().unwrap().contains("1.9"), "{f:?}");
}

#[test]
fn root_relative_link_resolves_against_dist() {
    let json = run(AN);
    let f = contrast(&json, "nested/root-relative.html");
    assert_eq!(ids(&f), ["contrast/text-insufficient"], "{f:?}");
}

#[test]
fn query_and_fragment_do_not_hide_the_file() {
    // clean.html links `/assets/site.css?v=3#top`; the readable text passes.
    let json = run(AN);
    assert!(contrast(&json, "clean.html").is_empty());
}

#[test]
fn a_link_leaving_dist_is_not_read() {
    let json = run(AN);
    let f = contrast(&json, "escape.html");
    assert_eq!(ids(&f), ["contrast/text-undetermined"], "{f:?}");
    let inputs = json["inputs"].as_array().unwrap();
    assert!(inputs.iter().any(|n| n["subject"] == "../outside.css"
        && n["detail"]
            .as_str()
            .unwrap()
            .contains("outside the dist directory")));
}

#[test]
fn inline_style_element_and_attribute_count() {
    let json = run(AN);
    let f = contrast(&json, "inline.html");
    assert_eq!(
        ids(&f),
        ["contrast/text-insufficient", "contrast/text-insufficient"],
        "{f:?}"
    );
}

#[test]
fn local_import_is_followed() {
    let json = run(AN);
    let f = contrast(&json, "imported.html");
    assert_eq!(ids(&f), ["contrast/text-insufficient"], "{f:?}");
    let inputs = json["inputs"].as_array().unwrap();
    assert!(
        !inputs
            .iter()
            .any(|n| n["subject"].as_str().unwrap_or("").contains("imported.css")),
        "{inputs:?}"
    );
}

#[test]
fn dark_scheme_is_checked_when_a_sheet_asks_for_it() {
    let json = run(AN);
    let f = contrast(&json, "dark.html");
    // Heading and paragraph are #444444 on #111111 in the dark scheme; both
    // pass in the light one, so only the dark pass reports them.
    assert_eq!(ids(&f), ["contrast/text-insufficient"; 2], "{f:?}");
    assert!(f
        .iter()
        .all(|f| f["message"].as_str().unwrap().contains("dark color scheme")));
    // site.css hat ein dunkles Schema, das besteht: kein dunkler Zusatzbefund.
    let clean = contrast(&json, "clean.html");
    assert!(clean.is_empty(), "{clean:?}");
}

#[test]
fn missing_and_remote_stylesheets_keep_contrast_untested_with_a_note() {
    let json = run(AN);
    let f = contrast(&json, "missing.html");
    assert_eq!(ids(&f), ["contrast/text-undetermined"], "{f:?}");
    assert_eq!(f[0]["outcome"], "untested");

    let inputs = json["inputs"].as_array().expect("inputs note");
    let note = |subject: &str| {
        inputs
            .iter()
            .find(|n| n["subject"] == subject)
            .unwrap_or_else(|| panic!("no note for {subject}: {inputs:?}"))
    };
    let missing = note("/assets/not-built.css");
    assert_eq!(missing["kind"], "stylesheet_unavailable");
    assert!(missing["detail"].as_str().unwrap().contains("not found"));
    let remote = note("https://cdn.example.com/remote.css");
    assert_eq!(remote["kind"], "stylesheet_unavailable");
    assert!(remote["detail"].as_str().unwrap().contains("not on disk"));
}

#[test]
fn remote_import_is_unresolved_and_never_a_silent_pass() {
    let json = run(AN);
    let f = contrast(&json, "remote-import.html");
    assert_eq!(ids(&f), ["contrast/text-undetermined"], "{f:?}");
    let inputs = json["inputs"].as_array().unwrap();
    assert!(inputs.iter().any(|n| n["kind"] == "stylesheet_unresolved"
        && n["subject"].as_str().unwrap().contains("fonts.example.com")));
}

#[test]
fn rules_that_need_geometry_are_listed_as_not_run_not_as_findings() {
    let json = run(AN);
    let runs = json["rule_runs"].as_array().unwrap();
    let ids: Vec<_> = runs
        .iter()
        .map(|r| r["rule_id"].as_str().unwrap())
        .collect();
    assert!(!ids.contains(&"contrast/text-insufficient"), "{ids:?}");
    assert!(ids.contains(&"focus/obscured"), "{ids:?}");
    // Kein `untested`-Befund am Fokus: Eine Host-Lücke trüge Schwere `high` und
    // ließe jeden Build scheitern.
    assert!(!json["findings"].as_array().unwrap().iter().any(
        |f| f["outcome"] == "untested" && f["rule_id"].as_str().unwrap().starts_with("focus/")
    ));
}

#[test]
fn shared_stylesheet_notes_are_reported_once_with_a_page_count() {
    let json = run(AN);
    let inputs = json["inputs"].as_array().unwrap();
    let n = inputs
        .iter()
        .filter(|n| n["subject"] == "/assets/not-built.css")
        .count();
    assert_eq!(n, 1);
}

#[test]
fn aaa_contrast_runs_only_when_named_in_severity() {
    let aaa = |json: &serde_json::Value| {
        contrast(json, "enhanced.html")
            .iter()
            .filter(|f| f["rule_id"] == "contrast/text-enhanced")
            .count()
    };
    assert_eq!(aaa(&run("{}")), 0);
    assert_eq!(aaa(&run(r#"{"severity":{"contrast/*":"warning"}}"#)), 0);
    assert_eq!(
        aaa(&run(r#"{"severity":{"contrast/text-enhanced":"warning"}}"#)),
        1
    );
}

#[test]
fn screen_reader_only_text_is_not_measured() {
    // `.sr-only` (1 px, overflow hidden, clip-path) has no visible contrast;
    // its colour is unresolvable, which would otherwise be undetermined.
    let json = run(AN);
    let f = contrast(&json, "sr-only.html");
    assert!(f.is_empty(), "{f:?}");
}

#[test]
fn color_mix_with_calc_percentage_is_resolved() {
    let json = run(AN);
    let f = contrast(&json, "color-mix-calc.html");
    assert!(f.is_empty(), "{f:?}");
}

#[test]
fn svg_text_is_measured_by_fill() {
    // `color` is dark (inherited), `fill` is white on a dark ground.
    let json = run(AN);
    let f = contrast(&json, "svg-text.html");
    assert!(f.is_empty(), "{f:?}");
}

#[test]
fn unmeasurable_contrast_identifies_the_visible_element_as_info() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("index.html"),
        r#"
        <style>.theme {color:color-mix(in hsl, red, blue)}
        .clip {position:absolute;clip:rect(0,0,0,0);overflow:hidden;width:1px;height:1px}</style>
        <p class="clip theme">Hidden label</p><p class="theme">Visible label</p>
    "#,
    )
    .unwrap();
    let json = run_audit_json(dir.path(), "{}").0;
    let findings = contrast(&json, "index.html");
    assert_eq!(ids(&findings), ["contrast/text-undetermined"]);
    assert_eq!(findings[0]["severity"], "low");
    let message = findings[0]["message"].as_str().unwrap();
    assert!(
        message.contains("p.theme") && message.contains("Visible label"),
        "{message}"
    );
    assert!(!message.contains("reported once"), "{message}");
}

#[test]
fn svg_fill_attribute_is_measured_against_the_nearest_painted_ancestor() {
    // `fill` as a presentation attribute, dark panel (a class) inside a white figure.
    let json = run(AN);
    let f = contrast(&json, "svg-text-attribute.html");
    assert!(f.is_empty(), "{f:?}");
}

#[test]
fn text_with_opacity_is_measured_not_undetermined() {
    // `opacity: .85` on dark text over white still passes; the host hands the
    // colour pairs to the rule instead of leaving the colour open.
    let json = run(AN);
    let f = contrast(&json, "opacity.html");
    assert!(f.is_empty(), "{f:?}");
}

#[test]
fn has_selector_decides_the_sibling_background() {
    // `.banner:has(.stage)~:not(main)` paints the footer black with white text;
    // the selector engine reads `:has()` instead of leaving the ground open.
    let json = run(AN);
    let f = contrast(&json, "has-sibling.html");
    assert!(f.is_empty(), "{f:?}");
}
