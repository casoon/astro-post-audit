use anyhow::Result;
use clap::Parser;
use std::io::{IsTerminal, Read, Write};
use std::path::PathBuf;
use std::process;
use std::time::Instant;

mod adapter;
mod baseline;
mod checks;
mod config;
mod discovery;
mod hints;
mod normalize;
mod overview;
mod report;
mod rule_ids;
mod styles;

use config::Config;
use discovery::SiteIndex;
use report::{Finding, Reporter, Summary};
use runemark::{ColorMode, Console, PlainProgress, ProgressSink, Tone, Verdict};

#[derive(Parser, Debug)]
#[command(name = "astro-post-audit")]
#[command(
    about = "Fast post-build auditor for Astro sites: SEO, links, and lightweight WCAG checks"
)]
#[command(version)]
struct Cli {
    /// Path to the dist/ directory to audit
    #[arg(default_value = "dist")]
    dist_path: PathBuf,

    /// Read JSON config from stdin (all options are passed via JSON)
    #[arg(long)]
    config_stdin: bool,
}

fn main() {
    // Install miette's fancy graphical handler for any unhandled errors
    let _ = miette::set_hook(Box::new(|_| {
        Box::new(
            miette::GraphicalReportHandler::new().with_theme(miette::GraphicalTheme::unicode()),
        )
    }));

    match run() {
        Ok(code) => process::exit(code),
        Err(e) => {
            eprintln!("Error: {e:#}");
            process::exit(2);
        }
    }
}

/// Width of the textual progress bar (in cells).
const PROGRESS_BAR_WIDTH: usize = 22;

/// Build the progress line, clamped to `max_cols` so it never wraps the
/// terminal (a wrapped line can't be fully erased by a single `\x1b[2K`).
fn render_progress_line(done: usize, total: usize, label: &str, max_cols: usize) -> String {
    let filled = (done * PROGRESS_BAR_WIDTH)
        .checked_div(total)
        .unwrap_or(PROGRESS_BAR_WIDTH)
        .min(PROGRESS_BAR_WIDTH);
    let bar: String = "█".repeat(filled) + &"░".repeat(PROGRESS_BAR_WIDTH - filled);
    let line = format!("  [{bar}] {done}/{total}  {label}");
    // Leave one spare column so the cursor never lands past the last cell.
    let limit = max_cols.saturating_sub(1);
    line.chars().take(limit).collect()
}

/// Terminal width of stderr (where the bar is drawn), falling back to 80.
fn stderr_width() -> usize {
    terminal_size::terminal_size_of(std::io::stderr())
        .map(|(w, _)| usize::from(w.0))
        .filter(|&w| w > 0)
        .unwrap_or(80)
}

/// Redraw the single-line progress bar on stderr. `done` checks of `total` are
/// complete; `label` names the check about to run.
fn draw_progress(done: usize, total: usize, label: &str) {
    let line = render_progress_line(done, total, label, stderr_width());
    let mut err = std::io::stderr();
    // \r returns to column 0, \x1b[2K clears the line before redrawing.
    if write!(err, "\r\x1b[2K{line}").is_ok() {
        let _ = err.flush();
    }
}

/// The override for a rule id: an exact key wins, otherwise the longest
/// prefix key ending in `*` (`contrast/*` covers every contrast rule).
fn severity_override<'a>(
    overrides: &'a std::collections::HashMap<String, config::SeverityLevel>,
    rule_id: &str,
) -> Option<&'a config::SeverityLevel> {
    overrides.get(rule_id).or_else(|| {
        overrides
            .iter()
            .filter_map(|(key, level)| {
                let prefix = key.strip_suffix('*')?;
                rule_id.starts_with(prefix).then_some((prefix.len(), level))
            })
            .max_by_key(|(len, _)| *len)
            .map(|(_, level)| level)
    })
}

/// The overrides keyed by current rule ids as well. They come from astro.config.mjs and
/// can still carry old ids; where both name the same rule, the current id wins.
fn translated_overrides(
    config: &config::SeverityConfig,
) -> std::collections::HashMap<String, config::SeverityLevel> {
    let mut entries: Vec<_> = config.overrides.iter().collect();
    entries.sort_by_key(|(id, _)| (rule_ids::uebersetzen(id) == id.as_str(), id.as_str()));
    entries
        .into_iter()
        .flat_map(|(id, level)| {
            rule_ids::beide_kennungen(id, "severity config")
                .into_iter()
                .map(move |id| (id, level.clone()))
        })
        .collect()
}

fn run() -> Result<i32> {
    let cli = Cli::parse();

    // Load config: --config-stdin (JSON) or defaults
    let config = if cli.config_stdin {
        let mut buf = String::new();
        std::io::stdin().read_to_string(&mut buf)?;
        Config::from_json(&buf)?
    } else {
        Config::default()
    };
    config.validate()?;

    let debug = config.debug;
    if debug {
        eprintln!("[debug] effective config:\n{config:#?}");
    }

    // Validate dist path
    if !cli.dist_path.is_dir() {
        anyhow::bail!(
            "dist path '{}' does not exist or is not a directory",
            cli.dist_path.display()
        );
    }

    // Discover HTML files and build site index
    let bench = config.benchmark;
    let t_start = Instant::now();
    let include = &config.filters.include;
    let exclude = &config.filters.exclude;
    let site_index = SiteIndex::build(&cli.dist_path, &config, include, exclude)?;
    let discovery_ms = t_start.elapsed().as_millis();

    if debug {
        let filtered = site_index
            .html_total
            .saturating_sub(site_index.html_matched);
        eprintln!(
            "[debug] discovery: {} HTML file(s) found, {} excluded by filters, {} parsed into pages ({} ms)",
            site_index.html_total,
            filtered,
            site_index.pages.len(),
            discovery_ms
        );
        let sitemap = site_index.sitemap_file.as_deref().unwrap_or("sitemap");
        match &site_index.sitemap_parse_error {
            Some(err) => eprintln!("[debug] {sitemap}: parse error: {err}"),
            None if site_index.sitemap_urls.is_empty() => {
                eprintln!("[debug] {sitemap}: not found or empty")
            }
            None => eprintln!(
                "[debug] {sitemap}: {} URL(s)",
                site_index.sitemap_urls.len()
            ),
        }
    }

    // Parse format from config.
    let format = match config.format.as_deref() {
        Some(value) => value
            .parse()
            .map_err(|e: String| anyhow::anyhow!("format: {e}"))?,
        None => report::Format::Text,
    };

    // Live progress is drawn on stderr so it never corrupts stdout reports
    // (works with any output format). Auto-enabled only in an interactive
    // terminal (silent in CI / when piped).
    let show_verbose = !config.page_overview && !debug && config.progress_verbose;
    let show_bar = !config.page_overview
        && !debug
        && !config.progress_verbose
        && config
            .progress
            .unwrap_or_else(|| std::io::stderr().is_terminal());
    let color = ColorMode::from(config.color);

    // Page properties overview mode (informational, exits before checks)
    if config.page_overview {
        let ov = overview::collect(&site_index);
        let reporter = Reporter::new(format, color);
        reporter.print_overview(&ov)?;
        for extra in config.extra_reports.iter().filter(|r| r.format == "json") {
            report::write_file(&extra.path, &serde_json::to_string_pretty(&ov)?)?;
        }
        return Ok(0);
    }

    // Run all checks, with early stop if --max-errors is exceeded
    let mut findings: Vec<Finding> = Vec::new();
    let recording_baseline = config.baseline.is_some() && config.write_baseline;
    // A baseline is a complete snapshot, so recording one ignores the cap.
    let max_errors = config.max_errors.filter(|_| !recording_baseline);
    // Known findings are dropped per check, so they do not use up the error
    // budget of the early stop.
    let mut baseline = match &config.baseline {
        Some(path) if !recording_baseline => baseline::Baseline::load(path)?,
        _ => None,
    };
    let mut error_count: usize = 0;
    let mut stopped_early = false;
    let mut check_timings: Vec<report::CheckTiming> = Vec::new();

    type CheckFn = fn(&SiteIndex, &Config) -> Vec<Finding>;
    let registry: &[(&str, CheckFn)] = &[
        ("seo", checks::seo::check_all),
        ("links", checks::links::check_all),
        // Der gemeinsame Regelbestand aus a11y-rules, ueber dem Adapter.
        // Loest die frueheren Module a11y und headings vollstaendig ab.
        ("a11y_core", checks::a11y_core::check_all),
        ("html_basics", checks::html_basics::check_all),
        ("sitemap", checks::sitemap::check_all),
        ("robots_txt", checks::robots_txt::check_all),
        ("assets", checks::assets::check_all),
        ("opengraph", checks::opengraph::check_all),
        ("structured_data", checks::structured_data::check_all),
        ("hreflang", checks::hreflang::check_all),
        ("security", checks::security::check_all),
        ("content_quality", checks::content_quality::check_all),
        ("content_style", checks::content_style::check_all),
        ("c2pa", checks::c2pa::check_all),
        ("i18n_audit", checks::i18n_audit::check_all),
        ("crawl_budget", checks::crawl_budget::check_all),
        ("css_architecture", checks::css_architecture::check_all),
        ("render_blocking", checks::render_blocking::check_all),
        ("privacy_security", checks::privacy_security::check_all),
        (
            "structured_data_graph",
            checks::structured_data_graph::check_all,
        ),
        ("golive", checks::golive::check_all),
        ("external_links", checks::external_links::check_all),
        ("images", checks::images::check_all),
        ("ai_visibility", checks::ai_visibility::check_all),
        ("ux_heuristics", checks::ux_heuristics::check_all),
        ("fonts", checks::fonts::check_all),
        ("view_transitions", checks::view_transitions::check_all),
        ("redirects", checks::redirects::check_all),
        ("asset_cache", checks::asset_cache::check_all),
        ("js_bloat", checks::js_bloat::check_all),
        ("content_sync", checks::content_sync::check_all),
        ("error_pages", checks::error_pages::check_all),
        ("html_validation", checks::html_validation::check_all),
        ("source_analysis", checks::source_analysis::check_all),
    ];

    let severity_overrides = translated_overrides(&config.severity);
    let group_overrides = translated_overrides(&config.group_severity);
    let override_for = |rule_id: &str| {
        severity_override(&severity_overrides, rule_id)
            .or_else(|| severity_override(&group_overrides, rule_id))
    };

    let total_checks = registry.len();
    // The per-check lines go through runemark, like the report on stdout, so
    // a verbose run speaks one presentation style.
    let verbose_progress =
        show_verbose.then(|| PlainProgress::new(Console::stderr(color), std::io::stderr()));
    if let Some(progress) = &verbose_progress {
        progress.start(
            total_checks as u64,
            &format!("Auditing {} pages", site_index.pages.len()),
        );
    } else if show_bar {
        eprintln!("  Auditing {} pages…", site_index.pages.len());
    }

    for (idx, &(name, check_fn)) in registry.iter().enumerate() {
        if max_errors.is_some_and(|m| error_count >= m) {
            stopped_early = true;
            break;
        }
        if show_bar {
            // 1-based: the bar fills to total/total on the last check.
            draw_progress(idx + 1, total_checks, name);
        }
        let t = Instant::now();
        let mut new_findings = check_fn(&site_index, &config);
        let elapsed_ms = t.elapsed().as_millis();
        if !severity_overrides.is_empty() || !group_overrides.is_empty() {
            use config::SeverityLevel;
            new_findings.retain_mut(|f| {
                // Go-live findings are production gates: not downgradable.
                if f.rule_id.starts_with("golive/") {
                    return true;
                }
                if let Some(override_level) = override_for(&f.rule_id) {
                    match override_level {
                        SeverityLevel::Off => return false,
                        SeverityLevel::Error => f.severity = report::Severity::High,
                        SeverityLevel::Warning => f.severity = report::Severity::Medium,
                        SeverityLevel::Info => f.severity = report::Severity::Low,
                    }
                }
                true
            });
        }
        if config.warn_modules.iter().any(|m| m == name) {
            for f in &mut new_findings {
                if report::is_error(f)
                    && !f.rule_id.starts_with("golive/")
                    && override_for(&f.rule_id).is_none()
                {
                    f.severity = report::Severity::Medium;
                }
            }
        }
        if let Some(baseline) = &mut baseline {
            baseline.suppress(&mut new_findings);
        }
        if bench {
            check_timings.push(report::CheckTiming {
                name: name.to_string(),
                duration_ms: elapsed_ms,
            });
        }
        if let Some(progress) = &verbose_progress {
            let n = new_findings.len();
            let tone = if n == 0 { Tone::Muted } else { Tone::Warning };
            progress.notice(
                tone,
                &format!("  {name:<24}  {n:>5} finding(s)   {elapsed_ms:>5}ms"),
            );
        }
        if debug {
            eprintln!(
                "[debug] {:>2}/{} {:<24} {:>4} finding(s)  {} ms",
                idx + 1,
                total_checks,
                name,
                new_findings.len(),
                elapsed_ms
            );
        }
        error_count += new_findings.iter().filter(|f| report::is_error(f)).count();
        findings.extend(new_findings);
    }

    if let Some(progress) = &verbose_progress {
        progress.finish(Verdict::Info, "Checks complete");
    }

    if show_bar {
        // Keep the completed bar visible instead of erasing it.
        let _ = writeln!(std::io::stderr());
    }

    // Populate source-file hints when enabled
    if config.hints.source_files {
        if let Some(ref root) = config.project_root {
            // Build hint map per unique file to avoid redundant filesystem lookups
            let mut hint_cache: std::collections::HashMap<String, Option<String>> =
                std::collections::HashMap::new();
            for f in &mut findings {
                let datei = report::datei_von(f).to_string();
                let hint = hint_cache
                    .entry(datei.clone())
                    .or_insert_with(|| hints::find_source(&datei, root));
                f.location.source_hint = hint.clone();
            }
        }
    }

    let baseline_written = match &config.baseline {
        Some(baseline_path) if recording_baseline => {
            baseline::write(&findings, baseline_path)?;
            true
        }
        _ => false,
    };

    // Enforce exact --max-errors cap: keep only the first N errors (plus all non-errors before them).
    // A run that skipped checks counts as truncated even if no finding was dropped.
    let dropped_errors = if let Some(max) = max_errors {
        let total_errors = findings.iter().filter(|f| report::is_error(f)).count();
        if total_errors > max {
            let mut error_seen = 0usize;
            findings.retain(|f| {
                if report::is_error(f) {
                    error_seen += 1;
                    error_seen <= max
                } else {
                    true // keep all warnings/info
                }
            });
            true
        } else {
            false
        }
    } else {
        false
    };
    let truncated = stopped_early || dropped_errors;

    // Generate report
    let mut summary = Summary::from_findings(&findings);
    summary.files_checked = site_index.all_pages().count();
    summary.truncated = truncated;

    let benchmark_data = if bench {
        let total_ms = t_start.elapsed().as_millis();
        let pages = site_index.pages.len();
        Some(report::BenchmarkData {
            discovery_ms,
            check_timings,
            total_ms,
            pages_checked: pages,
            pages_per_second: if total_ms > 0 {
                pages as f64 / (total_ms as f64 / 1000.0)
            } else {
                0.0
            },
        })
    } else {
        None
    };

    let run_info = report::RunInfo {
        rule_runs: checks::a11y_core::nicht_gelaufen(&config),
        inputs: site_index.styles.vermerke(),
    };
    // One line on stderr so a build always shows which optional modules ran.
    if !config.page_overview && !debug && matches!(format, report::Format::Text) {
        eprintln!("{}", config.module_summary());
    }
    let reporter = Reporter::new(format, color).with_run(run_info);
    reporter.print(&findings, &summary, benchmark_data.as_ref())?;

    // Write extra report files (all formats from a single audit run)
    for extra in &config.extra_reports {
        let fmt = extra
            .format
            .parse::<report::Format>()
            .map_err(|e| anyhow::anyhow!("extra_reports: {e}"))?;
        let extra_reporter = Reporter::new(fmt, color).with_run(report::RunInfo {
            rule_runs: checks::a11y_core::nicht_gelaufen(&config),
            inputs: site_index.styles.vermerke(),
        });
        let content =
            extra_reporter.render_to_string(&findings, &summary, benchmark_data.as_ref())?;
        report::write_file(&extra.path, &content)?;
    }

    // Determine exit code
    if baseline_written {
        Ok(0)
    } else if summary.errors > 0
        || (config.strict && summary.warnings > 0)
        || config
            .max_warnings
            .is_some_and(|max| summary.warnings > max)
    {
        Ok(1)
    } else {
        Ok(0)
    }
}

#[cfg(test)]
mod tests {
    use super::render_progress_line;

    #[test]
    fn progress_line_clamped_to_terminal_width() {
        // Long check name in a narrow terminal must not exceed the width.
        let line = render_progress_line(17, 27, "structured_data_graph", 51);
        assert!(line.chars().count() <= 50, "line too wide: {:?}", line);
    }

    #[test]
    fn progress_line_full_on_wide_terminal() {
        let line = render_progress_line(17, 27, "structured_data_graph", 120);
        assert!(line.contains("17/27"));
        assert!(line.ends_with("structured_data_graph"));
    }
}
