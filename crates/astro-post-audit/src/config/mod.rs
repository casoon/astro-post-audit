use anyhow::Result;
use globset::Glob;
use scraper::Selector;
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Preset {
    Strict,
    Relaxed,
    Seo,
    Accessibility,
    Performance,
    Production,
    Standard,
    Editorial,
}

/// Speed mode, orthogonal to `preset`. `fast` forcibly disables checks known
/// to be expensive on large sites (currently `html_validation`), regardless
/// of their own `enabled` setting. `full` runs everything as configured.
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Fast,
    Full,
}

/// Colour policy for terminal output. `auto` styles only an interactive
/// terminal (and honours `NO_COLOR`); `always` forces ANSI and Unicode symbols
/// for piped logs that are still rendered in a colour-capable terminal.
#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum ColorChoice {
    #[default]
    Auto,
    Always,
    Never,
}

impl From<ColorChoice> for runemark::ColorMode {
    fn from(choice: ColorChoice) -> Self {
        match choice {
            ColorChoice::Auto => runemark::ColorMode::Auto,
            ColorChoice::Always => runemark::ColorMode::Always,
            ColorChoice::Never => runemark::ColorMode::Never,
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Preset to apply before user overrides.
    pub preset: Option<Preset>,
    /// Speed mode: "fast" skips checks known to be expensive on large sites
    /// (currently html_validation) no matter how they're configured; "full"
    /// runs everything as configured. Unset behaves like "full".
    pub mode: Option<Mode>,
    /// Treat warnings as errors (exit code 1).
    pub strict: bool,
    /// Maximum number of errors before truncating output.
    pub max_errors: Option<usize>,
    /// Maximum number of warnings before returning exit code 1.
    pub max_warnings: Option<usize>,
    /// Show page properties overview instead of running checks.
    pub page_overview: bool,
    /// Output format: "text" (default), "json", "markdown", "sarif", or "html".
    pub format: Option<String>,
    /// Print per-check timing benchmarks.
    pub benchmark: bool,
    /// Show a live progress bar on stderr. None = auto (on when stderr is a TTY and format is text).
    pub progress: Option<bool>,
    /// Show each check as a line on stderr as it completes, with findings count and timing.
    pub progress_verbose: bool,
    /// Colour policy for the text report and progress output on the terminal.
    pub color: ColorChoice,
    /// Emit verbose diagnostics on stderr: resolved config, discovery stats, per-check counts.
    pub debug: bool,
    pub site: SiteConfig,
    pub filters: FilterConfig,
    pub url_normalization: UrlNormalizationConfig,
    pub canonical: CanonicalConfig,
    pub robots_meta: RobotsMetaConfig,
    pub links: LinksConfig,
    pub sitemap: SitemapConfig,
    pub html_basics: HtmlBasicsConfig,
    pub headings: HeadingsConfig,
    pub a11y: A11yConfig,
    pub assets: AssetsConfig,
    pub opengraph: OpenGraphConfig,
    pub structured_data: StructuredDataConfig,
    pub hreflang: HreflangConfig,
    pub security: SecurityConfig,
    pub content_quality: ContentQualityConfig,
    pub content_style: ContentStyleConfig,
    pub external_links: ExternalLinksConfig,
    pub robots_txt: RobotsTxtConfig,
    pub i18n_audit: I18nAuditConfig,
    pub crawl_budget: CrawlBudgetConfig,
    pub css_architecture: CssArchitectureConfig,
    pub render_blocking: RenderBlockingConfig,
    pub privacy_security: PrivacySecurityConfig,
    pub structured_data_graph: StructuredDataGraphConfig,
    pub redirects: RedirectsConfig,
    pub asset_cache: AssetCacheConfig,
    pub js_bloat: JsBloatConfig,
    pub content_sync: ContentSyncConfig,
    pub error_pages: ErrorPagesConfig,
    pub html_validation: HtmlValidationConfig,
    pub images: ImagesConfig,
    pub c2pa: C2paConfig,
    pub ai_visibility: AiVisibilityConfig,
    pub ux_heuristics: UxHeuristicsConfig,
    pub fonts: FontsConfig,
    pub view_transitions: ViewTransitionsConfig,
    /// Opt-in static analysis of Astro/Tailwind source files.
    pub source_analysis: SourceAnalysisConfig,
    pub severity: SeverityConfig,
    pub hints: HintsConfig,
    /// Project root directory, used for source-file hint resolution.
    pub project_root: Option<String>,
    /// Baseline file path. Existing findings in this file are suppressed.
    pub baseline: Option<String>,
    /// Write the current findings to the baseline file and exit successfully.
    pub write_baseline: bool,
    /// Additional report formats to write to disk in a single audit run.
    pub extra_reports: Vec<ExtraReport>,
    /// Check modules of rule groups set to `'warn'`: their findings are capped at
    /// warning severity unless `severity` names the rule explicitly.
    pub warn_modules: Vec<String>,
    /// Severities set by `groups: 'warn'`; any entry in `severity` goes first.
    pub group_severity: SeverityConfig,
    pub go_live: GoLiveConfig,
}

/// Custom severity overrides per rule ID.
/// Maps rule IDs (e.g. "links/orphan-page") to severity levels.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct SeverityConfig {
    #[serde(flatten)]
    pub overrides: HashMap<String, SeverityLevel>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum SeverityLevel {
    Error,
    Warning,
    Info,
    Off,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct SiteConfig {
    pub redirects: HashMap<String, String>,
    pub base_url: Option<String>,
    /// Astro `base` (e.g. `/docs`): pages are served under it, but sit at the root of dist.
    pub base_path: Option<String>,
}

/// File include/exclude patterns (merged with CLI --include/--exclude).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct FilterConfig {
    pub include: Vec<String>,
    pub exclude: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct UrlNormalizationConfig {
    pub trailing_slash: TrailingSlash,
    pub index_html: IndexHtml,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum TrailingSlash {
    Always,
    Never,
    Ignore,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum IndexHtml {
    Forbid,
    Allow,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct CanonicalConfig {
    pub require: bool,
    pub absolute: bool,
    pub same_origin: bool,
    pub self_reference: bool,
    pub detect_clusters: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct RobotsMetaConfig {
    pub allow_noindex: bool,
    pub fail_if_noindex: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct LinksConfig {
    pub check_internal: bool,
    pub fail_on_broken: bool,
    pub forbid_query_params_internal: bool,
    pub check_fragments: bool,
    pub check_empty_fragments: bool,
    pub detect_orphan_pages: bool,
    pub check_mixed_content: bool,
    /// Warn when a page's URL depth (path segments) exceeds this value. None = disabled.
    pub max_url_depth: Option<usize>,
    /// Glob patterns for routes that are known to be dynamic/SSR (e.g. `prerender = false`)
    /// and therefore never produce a static file in `dist/`. Matching routes are excluded
    /// from the `links/broken` and `sitemap/entry-not-in-dist` checks.
    pub known_routes: Vec<String>,
    pub ignore: Vec<String>,
    /// Follow the rules of a `_redirects` file in dist (Cloudflare, Netlify). @default true
    pub follow_redirects_file: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct SitemapConfig {
    pub require: bool,
    pub canonical_must_be_in_sitemap: bool,
    pub forbid_noncanonical_in_sitemap: bool,
    pub entries_must_exist_in_dist: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct HtmlBasicsConfig {
    pub lang_attr_required: bool,
    pub title_required: bool,
    pub meta_description_required: bool,
    pub viewport_required: bool,
    pub title_max_length: Option<usize>,
    pub meta_description_max_length: Option<usize>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct HeadingsConfig {
    pub require_h1: bool,
    pub single_h1: bool,
    pub no_skip: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct A11yConfig {
    pub img_alt_required: bool,
    pub allow_decorative_images: bool,
    pub a_accessible_name_required: bool,
    pub button_name_required: bool,
    pub label_for_required: bool,
    pub warn_generic_link_text: bool,
    pub aria_hidden_focusable_check: bool,
    pub require_skip_link: bool,
    /// Check for semantic landmark elements (main, nav, header, footer). @default true
    pub check_landmarks: bool,
    /// Detect duplicate id attributes on a page. @default true
    pub check_duplicate_ids: bool,
    /// Validate ARIA role values and required role attributes. @default true
    pub check_aria_roles: bool,
    /// Flag low-quality alt text (filename, placeholder words, too short). @default true
    pub check_alt_quality: bool,
    /// List the `manual/*` checklist items (criteria only a human can judge). @default false
    pub manual_checklist: bool,
    /// Run the display-mode convention rules (`viz/*`, `display/*`). @default false
    pub viz_alternatives: bool,
    /// Compute styles from the stylesheets in `dist/` and run the rules that need them
    /// (`contrast/*`, `focus/outline-removed`, `motion/reduced-motion-ignored`, `text/*` and
    /// others). A stylesheet that is not on disk keeps the affected rules `untested`, with a note
    /// in the report. Off under `mode: "fast"`. @default true
    pub stylesheets: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct AssetsConfig {
    pub check_broken_assets: bool,
    pub check_image_dimensions: bool,
    pub max_image_size_kb: Option<u64>,
    pub max_js_size_kb: Option<u64>,
    pub max_css_size_kb: Option<u64>,
    pub require_hashed_filenames: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct C2paConfig {
    /// Validate embedded C2PA Content Credentials in local image assets. @default false
    pub enabled: bool,
    /// Dist-relative image globs for which an embedded manifest is expected.
    pub require_for: Vec<String>,
    /// Also flag manifests that are cryptographically valid but not signed by a certificate
    /// chaining to a trusted root (i.e. `Valid` but not `Trusted`). @default false
    pub require_trusted: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct OpenGraphConfig {
    pub require_og_title: bool,
    pub require_og_description: bool,
    pub require_og_image: bool,
    pub require_twitter_card: bool,
    /// Require og:type meta tag (e.g. "website", "article"). @default false
    pub require_og_type: bool,
    /// Require og:url canonical property. @default false
    pub require_og_url: bool,
    /// Error if og:image value is a relative URL. @default true
    pub og_image_absolute_url: bool,
    /// Require twitter:image meta tag. @default false
    pub require_twitter_image: bool,
    /// Require og:image:alt when og:image is present. @default false
    pub require_og_image_alt: bool,
    /// Require twitter:image:alt (or og:image:alt as fallback) when twitter:image is present. @default false
    pub require_twitter_image_alt: bool,
    /// Validate twitter:card value against allowed set. @default true
    pub twitter_card_valid_values: bool,
    /// Warn when og:title and <title> differ by more than 50% in length. @default false
    pub og_title_consistency: bool,
    /// Verify that a local og:image (own domain / relative) exists in dist. @default false
    pub check_image_exists: bool,
    /// Warn if a local og:image does not match recommended dimensions (1200x630). @default false
    pub check_image_dimensions: bool,
    /// Warn if a local og:image file exceeds this size in KB. None = disabled.
    pub og_image_max_size_kb: Option<u64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct StructuredDataConfig {
    pub check_json_ld: bool,
    pub require_json_ld: bool,
    pub detect_duplicate_types: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct HreflangConfig {
    pub check_hreflang: bool,
    pub require_x_default: bool,
    pub require_self_reference: bool,
    pub require_reciprocal: bool,
    /// Warn when an internal hreflang target does not exist in the build. @default false
    pub require_target_exists: bool,
    /// Warn on hreflang values that are not a language code (ISO 639, optional script and region) or x-default. @default true
    pub require_valid_code: bool,
}

impl Default for HreflangConfig {
    fn default() -> Self {
        Self {
            check_hreflang: false,
            require_x_default: false,
            require_self_reference: false,
            require_reciprocal: false,
            require_target_exists: false,
            require_valid_code: true,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct SecurityConfig {
    pub check_target_blank: bool,
    pub check_mixed_content: bool,
    pub warn_inline_scripts: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ContentQualityConfig {
    pub detect_duplicate_titles: bool,
    pub detect_duplicate_descriptions: bool,
    pub detect_duplicate_h1: bool,
    pub detect_duplicate_pages: bool,
}

/// Which comparison a style rule performs.
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum StyleRuleType {
    /// Flag when regex matches per 1000 words of content exceed `threshold`.
    #[serde(rename = "density_per_1000_words")]
    DensityPer1000Words,
    /// Flag when the regex matches at all, anywhere in the content.
    Presence,
    /// Flag when the coefficient of variation (stddev / mean) of sentence
    /// word-lengths falls *below* `threshold` — i.e. sentences are unusually uniform.
    SentenceLengthUniformity,
}

fn default_rule_level() -> SeverityLevel {
    SeverityLevel::Info
}

/// A single content-style heuristic rule. The engine is generic — new AI-writing
/// tells discovered during manual review become a config entry here, not a code change.
#[derive(Debug, Clone, Deserialize)]
pub struct StyleRule {
    /// Stable identifier, used as `content-style/{id}` in the finding's rule_id
    /// and as the key for `severity.overrides`.
    pub id: String,
    #[serde(rename = "type")]
    pub rule_type: StyleRuleType,
    /// Regex pattern to match. Required for `density_per_1000_words` and `presence`;
    /// ignored for `sentence_length_uniformity`.
    #[serde(default)]
    pub pattern: Option<String>,
    /// `density_per_1000_words`: max matches per 1000 words before flagging.
    /// `sentence_length_uniformity`: minimum coefficient of variation before flagging.
    /// Ignored for `presence`.
    #[serde(default)]
    pub threshold: Option<f64>,
    /// Minimum sentence count required before `sentence_length_uniformity` evaluates a page
    /// (too few sentences make the statistic meaningless). Ignored for other rule types. @default 8
    #[serde(default = "default_min_sentences")]
    pub min_sentences: usize,
    /// Severity of findings from this rule. `off` disables the rule without removing it. @default info
    #[serde(default = "default_rule_level")]
    pub level: SeverityLevel,
    /// Override the default finding message.
    #[serde(default)]
    pub message: Option<String>,
    /// Override the default help text.
    #[serde(default)]
    pub help: Option<String>,
    /// Restrict this rule to primary page languages (for example `de` or `en`).
    /// An empty list applies the rule to every page.
    #[serde(default)]
    pub languages: Vec<String>,
}

fn default_min_sentences() -> usize {
    8
}

/// Configurable heuristic checks for recurring "reads like AI" writing patterns
/// (em-dash overuse, contrast-formula repetition, uniform sentence rhythm, etc.).
/// Disabled by default — this is a stylistic signal, not a correctness check.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct ContentStyleConfig {
    /// Enable content style checks. @default false
    pub enabled: bool,
    /// CSS selector scoping which part of the page counts as "content".
    /// The default convention prefers an `<article>`, then `<main>`, then `.prose`,
    /// and omits layout chrome and repeated linked card groups.
    pub content_selector: String,
    /// Dist-relative path globs to skip for content style checks only.
    /// Other audit checks continue to run on matching pages.
    pub exclude: Vec<String>,
    /// Replaces the built-in default ruleset entirely when set (even to `[]`).
    /// Leave unset to use the built-in defaults ported from the anti-ai-copy skill.
    pub rules: Option<Vec<StyleRule>>,
    /// Always appended to whichever ruleset is in effect (built-in or `rules`).
    /// Use this to add one pattern without redefining the whole list.
    pub extra_rules: Vec<StyleRule>,
    /// Overrides thresholds of built-in density rules without replacing their regexes.
    pub thresholds: ContentStyleThresholds,
    /// Rule IDs to disable without copying and replacing the built-in ruleset.
    /// Use the short ID (for example `em-dash-density`), not `content-style/...`.
    pub disabled_rules: Vec<String>,
    /// Heuristic that compares common language signal words with `<html lang>`.
    pub language_detection: LanguageDetectionConfig,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ContentStyleThresholds {
    pub em_dash_density: Option<f64>,
    pub contrast_formula_density: Option<f64>,
    pub contrast_formula_density_en: Option<f64>,
}

/// Lightweight language-consistency heuristic for German and English content.
/// It intentionally uses common function words instead of a language-model dependency.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct LanguageDetectionConfig {
    /// Enable language-signal checks when content style checks are enabled. @default true
    pub enabled: bool,
    /// Minimum count of another language's signal words before reporting. @default 12
    pub min_signal_words: usize,
    /// Other-language signals must exceed expected-language signals by this factor. @default 2
    pub mismatch_ratio: f64,
}

/// Built-in ruleset, kept in sync with the `anti-ai-copy` skill's checklist.
/// Used whenever `content_style.rules` is unset.
pub fn default_style_rules() -> Vec<StyleRule> {
    vec![
        StyleRule {
            id: "em-dash-density".into(),
            rule_type: StyleRuleType::DensityPer1000Words,
            pattern: Some("—".into()),
            threshold: Some(12.0),
            min_sentences: default_min_sentences(),
            level: SeverityLevel::Info,
            message: Some(
                "Em-dash density is {density} per 1000 words ({count} in {word_count} words) — above the {threshold} threshold".into(),
            ),
            help: Some(
                "Vary sentence connectors — replace some em-dashes with a comma, period, or subordinate clause.".into(),
            ),
            languages: Vec::new(),
        },
        StyleRule {
            id: "contrast-formula-density".into(),
            rule_type: StyleRuleType::DensityPer1000Words,
            pattern: Some(r"\b(nicht|kein|keine)\b[^.!?]{0,80}sondern".into()),
            threshold: Some(4.0),
            min_sentences: default_min_sentences(),
            level: SeverityLevel::Info,
            message: Some(
                "\"nicht/kein X, sondern Y\" contrast formula appears {count} times in {word_count} words ({density} per 1000) — above the {threshold} threshold".into(),
            ),
            help: Some(
                "Each instance may be content-valid, but repeating the same contrast formula reads as a rhythm tick. Vary the sentence structure.".into(),
            ),
            languages: vec!["de".into()],
        },
        StyleRule {
            id: "chatbot-leftover".into(),
            rule_type: StyleRuleType::Presence,
            pattern: Some(r"(?i)ich hoffe,? das hilft|gerne!|lass uns eintauchen".into()),
            threshold: None,
            min_sentences: default_min_sentences(),
            level: SeverityLevel::Warning,
            message: Some("Chatbot leftover phrase found ({count}x)".into()),
            help: Some("Remove — this reads as an unedited AI response, not authored copy.".into()),
            languages: vec!["de".into()],
        },
        StyleRule {
            id: "contrast-formula-density-en".into(),
            rule_type: StyleRuleType::DensityPer1000Words,
            pattern: Some(r"\bnot\b[^.!?]{0,80}\bbut\b".into()),
            threshold: Some(4.0),
            min_sentences: default_min_sentences(),
            level: SeverityLevel::Info,
            message: Some(
                "\"not X, but Y\" contrast formula appears {count} times in {word_count} words ({density} per 1000) — above the {threshold} threshold".into(),
            ),
            help: Some(
                "Each instance may be content-valid, but repeating the same contrast formula reads as a rhythm tick. Vary the sentence structure.".into(),
            ),
            languages: vec!["en".into()],
        },
        StyleRule {
            id: "chatbot-leftover-en".into(),
            rule_type: StyleRuleType::Presence,
            pattern: Some(r"(?i)i hope this helps|happy to help!|let['’]s dive in".into()),
            threshold: None,
            min_sentences: default_min_sentences(),
            level: SeverityLevel::Warning,
            message: Some("Chatbot leftover phrase found ({count}x)".into()),
            help: Some("Remove — this reads as an unedited AI response, not authored copy.".into()),
            languages: vec!["en".into()],
        },
    ]
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct ExternalLinksConfig {
    pub check_images: bool,
    pub enabled: bool,
    pub timeout_ms: u64,
    pub max_concurrent: usize,
    pub fail_on_broken: bool,
    pub allow_domains: Vec<String>,
    pub block_domains: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct RobotsTxtConfig {
    pub require: bool,
    pub require_sitemap_link: bool,
    /// Error if User-agent: * with Disallow: / blocks all crawlers. @default true
    pub check_disallow_all: bool,
    /// Warn if Crawl-delay exceeds this value in seconds. 0 = disabled. @default 10
    pub max_crawl_delay: u32,
    /// Warn if AI citation bots (PerplexityBot, OAI-SearchBot …) are blocked; note allowed AI training bots (GPTBot, CCBot …). @default false
    pub ai_bot_policy: bool,
    /// Error when a page is Disallow'd in robots.txt yet also carries a noindex meta. @default false
    pub check_noindex_contradiction: bool,
    /// Warn when a sitemap URL is blocked by robots.txt. @default false
    pub check_sitemap_blocked: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct I18nAuditConfig {
    pub enabled: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct CrawlBudgetConfig {
    pub enabled: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RenderBlockingConfig {
    pub enabled: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct CssArchitectureConfig {
    /// Enable per-route CSS payload checks. @default false
    pub enabled: bool,
    /// Warn when directly referenced local and inline CSS exceeds this size. @default 50
    pub max_route_kb: u64,
    /// Report routes whose CSS payload is much larger than the site median. @default true
    pub detect_route_outliers: bool,
    /// Required multiple of the median for an outlier. @default 2
    pub outlier_factor: f64,
    /// Ignore small outliers below this absolute size. @default 20
    pub min_outlier_kb: u64,
}

impl Default for CssArchitectureConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            max_route_kb: 50,
            detect_route_outliers: true,
            outlier_factor: 2.0,
            min_outlier_kb: 20,
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct PrivacySecurityConfig {
    pub enabled: bool,
    /// Enable GDPR/DSGVO third-party transfer checks (Google Fonts, YouTube, Maps, CDNs, external images). @default false
    pub gdpr: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct StructuredDataGraphConfig {
    pub enabled: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct RedirectsConfig {
    /// Analyze static meta-refresh redirects (chains, loops, links to redirect pages). Silent without meta-refresh pages. @default true
    pub enabled: bool,
}

impl Default for RedirectsConfig {
    fn default() -> Self {
        Self { enabled: true }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct AssetCacheConfig {
    /// Compare the `_headers` cache rules with the static asset directories in dist. Silent without a `_headers` file. @default false
    pub enabled: bool,
    /// Report directories with more than this many static files and no Cache-Control rule. @default 3
    pub min_files: usize,
}

impl Default for AssetCacheConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            min_files: 3,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct JsBloatConfig {
    /// Enable client-side JS bloat detection per route. @default false
    pub enabled: bool,
    /// Warn when a route's total local JS exceeds this size in KB. @default 100
    pub max_kb: u64,
}

impl Default for JsBloatConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            max_kb: 100,
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ContentSyncConfig {
    /// Warn about content collection items (src/content) with no generated page. @default false
    pub enabled: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct ErrorPagesConfig {
    /// Check that the build ships a usable root 404.html. @default true
    pub enabled: bool,
    /// Report a 404.html with fewer words. @default 30
    pub min_words: usize,
    /// Report a 404.html with fewer internal links. @default 1
    pub min_links: usize,
}

impl Default for ErrorPagesConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            min_words: 30,
            min_links: 1,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct HtmlValidationConfig {
    /// Report HTML5 conformance findings from `html-conform` (vnu-comparable: tree construction, content-model schema, ARIA, attribute microsyntaxes, table integrity). @default true
    pub enabled: bool,
    /// Maximum distinct findings reported per page. @default 20
    pub max_per_page: Option<usize>,
    /// Reuse results for pages whose HTML is unchanged since the last run. @default true
    pub cache: bool,
    /// Cache file, set by the Astro integration. Without it nothing is cached.
    pub cache_path: Option<String>,
}

impl Default for HtmlValidationConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            max_per_page: Some(20),
            cache: true,
            cache_path: None,
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct HintsConfig {
    /// Show heuristic source-file hints in output (e.g. "Likely source: src/content/blog/post.mdx").
    pub source_files: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ExtraReport {
    /// Output format: "json", "markdown", "sarif", or "html"
    pub format: String,
    /// Absolute path to write the report to
    pub path: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct ImagesConfig {
    /// Error if <img> is missing both width and height (causes CLS). @default true
    pub check_missing_dimensions: bool,
    /// Warn if <img> beyond the first on a page lacks loading="lazy". @default true
    pub warn_missing_lazy: bool,
    /// Info if <img> has no srcset (no responsive image markup). @default true
    pub info_missing_srcset: bool,
    /// Info if <img> src uses legacy format (.jpg/.jpeg/.png/.gif). @default false
    pub format_hints: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct AiVisibilityConfig {
    /// Enable AI visibility scoring module. @default false
    pub enabled: bool,
    /// Validate dist/llms.txt existence and internal links. @default true
    pub require_llms_txt: bool,
}

impl Default for AiVisibilityConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            require_llms_txt: true,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct FontsConfig {
    /// Enable font audit checks. @default false
    pub enabled: bool,
    /// Check for missing font-display in @font-face rules. @default true when enabled
    pub check_font_display: bool,
    /// Check for missing preload link headers for self-hosted fonts. @default true when enabled
    pub require_font_preload: bool,
}

impl Default for FontsConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            check_font_display: true,
            require_font_preload: true,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct ViewTransitionsConfig {
    /// Enable View Transitions audit checks. Silent on pages without transition names or ClientRouter. @default true
    pub enabled: bool,
    /// Check for duplicate transition:name attributes. @default true when enabled
    pub check_duplicate_names: bool,
    /// Deprecated, no effect: Astro's ClientRouter never intercepts cross-origin links, so
    /// `view-transitions/missing-reload-hint` is no longer reported. Kept so existing configs stay valid.
    pub check_external_reload: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct SourceAnalysisConfig {
    /// Enable source-aware checks. Existing dist-only audits are unaffected when false.
    pub enabled: bool,
    /// Additional source file extensions to inspect (without the leading dot).
    pub extensions: Vec<String>,
    /// Glob patterns relative to project_root to exclude from source analysis.
    pub exclude: Vec<String>,
    /// Emit a compact Tailwind utility inventory. @default true when enabled
    pub tailwind_inventory: bool,
    /// Report exact repeated static class signatures. @default true when enabled
    pub duplicate_signatures: bool,
    /// Report provable duplicate and mutually exclusive utility tokens. @default true when enabled
    pub utility_conflicts: bool,
    /// Report Astro components crossing static complexity thresholds. @default true when enabled
    pub component_complexity: bool,
    /// Minimum exact occurrences before a repeated signature is reported. @default 3
    pub min_duplicate_occurrences: usize,
    /// Advisory source-line threshold for an Astro component. @default 300
    pub max_component_lines: usize,
    /// Advisory declared Props member threshold for an Astro component. @default 12
    pub max_component_props: usize,
    /// Advisory named-slot threshold for an Astro component. @default 6
    pub max_component_slots: usize,
}

impl Default for SourceAnalysisConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            extensions: Vec::new(),
            exclude: Vec::new(),
            tailwind_inventory: true,
            duplicate_signatures: true,
            utility_conflicts: true,
            component_complexity: true,
            min_duplicate_occurrences: 3,
            max_component_lines: 300,
            max_component_props: 12,
            max_component_slots: 6,
        }
    }
}

impl Default for ViewTransitionsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            check_duplicate_names: true,
            check_external_reload: true,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct UxHeuristicsConfig {
    /// Enable UX heuristics module. @default false
    pub enabled: bool,
    /// Warn if a page has more than this many links (cognitive load). @default 80
    pub max_links_per_page: usize,
    /// Warn if a page has fewer than this many CTA-like elements. @default 1
    pub min_cta_per_page: usize,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct GoLiveConfig {
    pub enabled: bool,
    pub expected_site: Option<String>,
    pub forbidden_domains: Vec<String>,
    /// Hosts besides the production host and its subdomains that may serve og:image.
    pub image_hosts: Vec<String>,
}

// --- Defaults (only for structs with non-zero defaults) ---

impl Default for UrlNormalizationConfig {
    fn default() -> Self {
        Self {
            trailing_slash: TrailingSlash::Always,
            index_html: IndexHtml::Forbid,
        }
    }
}

impl Default for CanonicalConfig {
    fn default() -> Self {
        Self {
            require: true,
            absolute: true,
            same_origin: true,
            self_reference: false,
            detect_clusters: true,
        }
    }
}

impl Default for RobotsMetaConfig {
    fn default() -> Self {
        Self {
            allow_noindex: true,
            fail_if_noindex: false,
        }
    }
}

impl Default for LinksConfig {
    fn default() -> Self {
        Self {
            check_internal: true,
            fail_on_broken: true,
            forbid_query_params_internal: true,
            check_fragments: false,
            check_empty_fragments: false,
            detect_orphan_pages: false,
            check_mixed_content: true,
            max_url_depth: None,
            known_routes: Vec::new(),
            ignore: Vec::new(),
            follow_redirects_file: true,
        }
    }
}

impl Default for SitemapConfig {
    fn default() -> Self {
        Self {
            require: false,
            canonical_must_be_in_sitemap: true,
            forbid_noncanonical_in_sitemap: false,
            entries_must_exist_in_dist: true,
        }
    }
}

impl Default for HtmlBasicsConfig {
    fn default() -> Self {
        Self {
            lang_attr_required: true,
            title_required: true,
            meta_description_required: false,
            viewport_required: true,
            title_max_length: Some(60),
            meta_description_max_length: Some(160),
        }
    }
}

impl Default for HeadingsConfig {
    fn default() -> Self {
        Self {
            require_h1: true,
            single_h1: true,
            no_skip: false,
        }
    }
}

impl Default for A11yConfig {
    fn default() -> Self {
        Self {
            img_alt_required: true,
            allow_decorative_images: true,
            a_accessible_name_required: true,
            button_name_required: true,
            label_for_required: true,
            warn_generic_link_text: true,
            aria_hidden_focusable_check: true,
            require_skip_link: false,
            check_landmarks: true,
            check_duplicate_ids: true,
            check_aria_roles: true,
            check_alt_quality: true,
            manual_checklist: false,
            viz_alternatives: false,
            stylesheets: true,
        }
    }
}

impl Default for OpenGraphConfig {
    fn default() -> Self {
        Self {
            require_og_title: false,
            require_og_description: false,
            require_og_image: false,
            require_twitter_card: false,
            require_og_type: false,
            require_og_url: false,
            og_image_absolute_url: true,
            require_twitter_image: false,
            require_og_image_alt: false,
            require_twitter_image_alt: false,
            twitter_card_valid_values: true,
            og_title_consistency: false,
            check_image_exists: false,
            check_image_dimensions: false,
            og_image_max_size_kb: None,
        }
    }
}

impl Default for ImagesConfig {
    fn default() -> Self {
        Self {
            check_missing_dimensions: true,
            warn_missing_lazy: true,
            info_missing_srcset: true,
            format_hints: false,
        }
    }
}

impl Default for UxHeuristicsConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            max_links_per_page: 80,
            min_cta_per_page: 1,
        }
    }
}

impl Default for SecurityConfig {
    fn default() -> Self {
        Self {
            check_target_blank: true,
            check_mixed_content: true,
            warn_inline_scripts: false,
        }
    }
}

impl Default for RobotsTxtConfig {
    fn default() -> Self {
        Self {
            require: false,
            require_sitemap_link: false,
            check_disallow_all: true,
            max_crawl_delay: 10,
            ai_bot_policy: false,
            check_noindex_contradiction: false,
            check_sitemap_blocked: false,
        }
    }
}

impl Default for ContentStyleConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            content_selector: "article, main, .prose".into(),
            exclude: Vec::new(),
            rules: None,
            extra_rules: Vec::new(),
            thresholds: ContentStyleThresholds::default(),
            disabled_rules: Vec::new(),
            language_detection: LanguageDetectionConfig::default(),
        }
    }
}

impl Default for LanguageDetectionConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            min_signal_words: 12,
            mismatch_ratio: 2.0,
        }
    }
}

impl Default for ExternalLinksConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            check_images: false,
            timeout_ms: 3000,
            max_concurrent: 10,
            fail_on_broken: false,
            allow_domains: Vec::new(),
            block_domains: Vec::new(),
        }
    }
}

impl Config {
    pub fn from_json(json_str: &str) -> Result<Self> {
        // Two-pass deserialization: check which fields the user set,
        // then inject preset defaults for missing fields.
        let mut raw: serde_json::Value = serde_json::from_str(json_str)?;

        if let Some(preset_val) = raw.get("preset").and_then(|v| v.as_str()) {
            let preset_defaults = match preset_val {
                "strict" => Self::strict_preset_json(),
                "relaxed" => Self::relaxed_preset_json(),
                "seo" => Self::seo_preset_json(),
                "accessibility" => Self::accessibility_preset_json(),
                "performance" => Self::performance_preset_json(),
                "production" => Self::production_preset_json(),
                "standard" => Self::standard_preset_json(),
                "editorial" => Self::editorial_preset_json(),
                _ => serde_json::Value::Object(serde_json::Map::new()),
            };

            // Merge: preset defaults first, user values override
            if let (Some(defaults), Some(user)) = (preset_defaults.as_object(), raw.as_object_mut())
            {
                for (key, default_val) in defaults {
                    if !user.contains_key(key) {
                        user.insert(key.clone(), default_val.clone());
                    } else if let (Some(default_obj), Some(user_obj)) = (
                        default_val.as_object(),
                        user.get_mut(key).and_then(|v| v.as_object_mut()),
                    ) {
                        // Merge nested objects (e.g. canonical, links)
                        for (k, v) in default_obj {
                            if !user_obj.contains_key(k) {
                                user_obj.insert(k.clone(), v.clone());
                            }
                        }
                    }
                }
            }
        }

        if raw.get("a11y").and_then(|a| a.get("contrast")).is_some() {
            eprintln!(
                "warning: `rules.a11y.contrast` was replaced by `rules.a11y.stylesheets`, \
                 which is on by default. The old option is ignored; remove it."
            );
        }

        let mut config: Config = serde_json::from_value(raw)?;

        // `mode: "fast"` is an unconditional override: it disables known-expensive
        // checks regardless of preset defaults or explicit user config.
        if matches!(config.mode, Some(Mode::Fast)) {
            config.html_validation.enabled = false;
            config.a11y.stylesheets = false;
        }

        Ok(config)
    }

    /// The modules that have an `enabled` switch, with their resolved state.
    /// Always-on modules (seo, links, a11y_core, ...) are not listed.
    pub fn module_states(&self) -> Vec<(&'static str, bool)> {
        vec![
            ("html_validation", self.html_validation.enabled),
            ("redirects", self.redirects.enabled),
            ("view_transitions", self.view_transitions.enabled),
            ("error_pages", self.error_pages.enabled),
            ("content_sync", self.content_sync.enabled),
            ("asset_cache", self.asset_cache.enabled),
            ("render_blocking", self.render_blocking.enabled),
            ("privacy_security", self.privacy_security.enabled),
            ("structured_data_graph", self.structured_data_graph.enabled),
            ("i18n_audit", self.i18n_audit.enabled),
            ("crawl_budget", self.crawl_budget.enabled),
            ("fonts", self.fonts.enabled),
            ("external_links", self.external_links.enabled),
            ("js_bloat", self.js_bloat.enabled),
            ("css_architecture", self.css_architecture.enabled),
            ("c2pa", self.c2pa.enabled),
            ("content_style", self.content_style.enabled),
            ("ux_heuristics", self.ux_heuristics.enabled),
            ("ai_visibility", self.ai_visibility.enabled),
            ("source_analysis", self.source_analysis.enabled),
            ("a11y.stylesheets", self.a11y.stylesheets),
            ("go_live", self.go_live.enabled),
        ]
    }

    /// One-line summary of the optional modules for the build output.
    pub fn module_summary(&self) -> String {
        let states = self.module_states();
        let off: Vec<&str> = states
            .iter()
            .filter(|(_, on)| !on)
            .map(|(n, _)| *n)
            .collect();
        let active = states.len() - off.len();
        if off.is_empty() {
            format!(
                "post-audit: {active} of {} optional modules active",
                states.len()
            )
        } else {
            format!(
                "post-audit: {active} of {} optional modules active; off: {} (set `debug: true` for the resolved config)",
                states.len(),
                off.join(", ")
            )
        }
    }

    pub fn validate(&self) -> Result<()> {
        if matches!(self.max_errors, Some(0)) {
            anyhow::bail!("max_errors must be greater than 0 when set");
        }
        if self.write_baseline && self.baseline.is_none() {
            anyhow::bail!("baseline must be set when write_baseline is true");
        }
        if matches!(self.html_basics.title_max_length, Some(0)) {
            anyhow::bail!("html_basics.title_max_length must be greater than 0 when set");
        }
        if matches!(self.html_basics.meta_description_max_length, Some(0)) {
            anyhow::bail!(
                "html_basics.meta_description_max_length must be greater than 0 when set"
            );
        }
        crate::checks::links::ignore_patterns(&self.links.ignore)?;
        for pattern in &self.links.known_routes {
            if let Err(e) = Glob::new(pattern) {
                anyhow::bail!("links.known_routes contains an invalid glob '{pattern}': {e}");
            }
        }
        if self.external_links.enabled {
            if self.external_links.timeout_ms == 0 {
                anyhow::bail!("external_links.timeout_ms must be greater than 0 when enabled");
            }
            if self.external_links.max_concurrent == 0 {
                anyhow::bail!("external_links.max_concurrent must be greater than 0 when enabled");
            }
        }
        if self.css_architecture.enabled {
            if self.css_architecture.max_route_kb == 0 {
                anyhow::bail!("css_architecture.max_route_kb must be greater than 0 when enabled");
            }
            if self.css_architecture.detect_route_outliers
                && self.css_architecture.outlier_factor <= 1.0
            {
                anyhow::bail!("css_architecture.outlier_factor must be greater than 1");
            }
        }
        if self.content_style.enabled {
            if self.content_style.content_selector.trim().is_empty() {
                anyhow::bail!("content_style.content_selector must not be empty when enabled");
            }
            if let Err(e) = Selector::parse(&self.content_style.content_selector) {
                anyhow::bail!("content_style.content_selector is invalid: {e}");
            }
            for pattern in &self.content_style.exclude {
                if let Err(e) = Glob::new(pattern) {
                    anyhow::bail!(
                        "content_style.exclude contains an invalid glob '{pattern}': {e}"
                    );
                }
            }
            let language_detection = &self.content_style.language_detection;
            if language_detection.enabled && language_detection.min_signal_words == 0 {
                anyhow::bail!(
                    "content_style.language_detection.min_signal_words must be greater than 0"
                );
            }
            if language_detection.enabled && language_detection.mismatch_ratio <= 1.0 {
                anyhow::bail!(
                    "content_style.language_detection.mismatch_ratio must be greater than 1"
                );
            }
            let mut user_rules: Vec<&StyleRule> = Vec::new();
            if let Some(rules) = &self.content_style.rules {
                user_rules.extend(rules.iter());
            }
            user_rules.extend(self.content_style.extra_rules.iter());
            for rule in user_rules {
                if rule.id.trim().is_empty() {
                    anyhow::bail!("content_style rule has an empty id");
                }
                match rule.rule_type {
                    StyleRuleType::DensityPer1000Words | StyleRuleType::Presence => {
                        match &rule.pattern {
                            None => {
                                anyhow::bail!("content_style rule '{}' requires a pattern", rule.id)
                            }
                            Some(p) => {
                                if let Err(e) = regex::Regex::new(p) {
                                    anyhow::bail!(
                                        "content_style rule '{}' has an invalid regex: {}",
                                        rule.id,
                                        e
                                    );
                                }
                            }
                        }
                    }
                    StyleRuleType::SentenceLengthUniformity => {}
                }
                match rule.rule_type {
                    StyleRuleType::DensityPer1000Words
                    | StyleRuleType::SentenceLengthUniformity => match rule.threshold {
                        None => {
                            anyhow::bail!("content_style rule '{}' requires a threshold", rule.id)
                        }
                        Some(t) if t <= 0.0 => anyhow::bail!(
                            "content_style rule '{}' threshold must be greater than 0",
                            rule.id
                        ),
                        Some(_) => {}
                    },
                    StyleRuleType::Presence => {}
                }
            }
        }
        if self.source_analysis.enabled {
            if self.project_root.as_deref().is_none_or(str::is_empty) {
                anyhow::bail!("source_analysis.enabled requires project_root");
            }
            if self.source_analysis.min_duplicate_occurrences < 2 {
                anyhow::bail!("source_analysis.min_duplicate_occurrences must be at least 2");
            }
            for pattern in &self.source_analysis.exclude {
                if let Err(e) = Glob::new(pattern) {
                    anyhow::bail!(
                        "source_analysis.exclude contains an invalid glob '{pattern}': {e}"
                    );
                }
            }
        }
        Ok(())
    }

    /// Preset: strict — documented production checks enabled, strict mode on.
    fn strict_preset_json() -> serde_json::Value {
        serde_json::json!({
            "strict": true,
            "canonical": {
                "require": true,
                "absolute": true,
                "same_origin": true,
                "self_reference": true,
                "detect_clusters": true
            },
            "links": {
                "check_internal": true,
                "fail_on_broken": true,
                "forbid_query_params_internal": true,
                "check_fragments": true,
                "check_empty_fragments": true,
                "detect_orphan_pages": true,
                "check_mixed_content": true
            },
            "html_basics": {
                "lang_attr_required": true,
                "title_required": true,
                "meta_description_required": true,
                "viewport_required": true,
                "title_max_length": 60,
                "meta_description_max_length": 160
            },
            "headings": {
                "require_h1": true,
                "single_h1": true,
                "no_skip": true
            },
            "a11y": {
                "img_alt_required": true,
                "allow_decorative_images": true,
                "a_accessible_name_required": true,
                "button_name_required": true,
                "label_for_required": true,
                "warn_generic_link_text": true,
                "aria_hidden_focusable_check": true,
                "require_skip_link": true,
                "check_landmarks": true,
                "check_duplicate_ids": true,
                "check_aria_roles": true
            },
            "assets": {
                "check_broken_assets": true,
                "check_image_dimensions": true
            },
            "opengraph": {
                "require_og_title": true,
                "require_og_description": true,
                "require_og_image": true,
                "require_twitter_card": true,
                "require_og_type": true,
                "require_og_url": true,
                "og_image_absolute_url": true,
                "twitter_card_valid_values": true,
                "require_og_image_alt": true,
                "require_twitter_image_alt": true
            },
            "structured_data": {
                "check_json_ld": true,
                "detect_duplicate_types": true
            },
            "hreflang": {
                "check_hreflang": true,
                "require_x_default": true,
                "require_self_reference": true,
                "require_reciprocal": true
            },
            "security": {
                "check_target_blank": true,
                "check_mixed_content": true,
                "warn_inline_scripts": true
            },
            "content_quality": {
                "detect_duplicate_titles": true,
                "detect_duplicate_descriptions": true,
                "detect_duplicate_h1": true,
                "detect_duplicate_pages": true
            },
            "sitemap": {
                "require": true,
                "canonical_must_be_in_sitemap": true,
                "forbid_noncanonical_in_sitemap": true,
                "entries_must_exist_in_dist": true
            },
            "robots_txt": {
                "require": true,
                "require_sitemap_link": true,
                "check_noindex_contradiction": true,
                "check_sitemap_blocked": true
            },
            "i18n_audit": {
                "enabled": true
            },
            "crawl_budget": {
                "enabled": true
            },
            "render_blocking": {
                "enabled": true
            },
            "privacy_security": {
                "enabled": true
            },
            "structured_data_graph": {
                "enabled": true
            },
            "html_validation": {
                "enabled": true
            },
            "redirects": {
                "enabled": true
            },
            "view_transitions": {
                "enabled": true
            },
            "error_pages": {
                "enabled": true
            },
            "fonts": {
                "enabled": true
            },
            "asset_cache": {
                "enabled": true
            }
        })
    }

    /// Preset: relaxed — core SEO only, lenient settings.
    fn relaxed_preset_json() -> serde_json::Value {
        serde_json::json!({
            "strict": false,
            "canonical": {
                "require": true,
                "absolute": true,
                "same_origin": true,
                "self_reference": false,
                "detect_clusters": false
            },
            "links": {
                "check_internal": true,
                "fail_on_broken": false,
                "forbid_query_params_internal": false,
                "check_fragments": false,
                "detect_orphan_pages": false,
                "check_mixed_content": true
            },
            "html_basics": {
                "lang_attr_required": true,
                "title_required": true,
                "meta_description_required": false,
                "viewport_required": true
            },
            "headings": {
                "require_h1": true,
                "single_h1": false,
                "no_skip": false
            },
            "a11y": {
                "img_alt_required": true,
                "allow_decorative_images": true,
                "a_accessible_name_required": true,
                "button_name_required": false,
                "label_for_required": false,
                "warn_generic_link_text": false,
                "aria_hidden_focusable_check": false,
                "require_skip_link": false
            },
            "security": {
                "check_target_blank": true,
                "check_mixed_content": true,
                "warn_inline_scripts": false
            }
        })
    }

    /// Preset: SEO-focused checks.
    fn seo_preset_json() -> serde_json::Value {
        serde_json::json!({
            "canonical": {
                "require": true,
                "absolute": true,
                "same_origin": true,
                "self_reference": true,
                "detect_clusters": true
            },
            "html_basics": {
                "lang_attr_required": true,
                "title_required": true,
                "meta_description_required": true,
                "viewport_required": true,
                "title_max_length": 60,
                "meta_description_max_length": 160
            },
            "opengraph": {
                "require_og_title": true,
                "require_og_description": true,
                "require_og_image": true,
                "require_twitter_card": true
            },
            "structured_data": {
                "check_json_ld": true,
                "detect_duplicate_types": true
            },
            "sitemap": {
                "require": true,
                "canonical_must_be_in_sitemap": true,
                "forbid_noncanonical_in_sitemap": true,
                "entries_must_exist_in_dist": true
            },
            "robots_txt": {
                "check_noindex_contradiction": true,
                "check_sitemap_blocked": true
            }
        })
    }

    /// Preset: accessibility-focused checks.
    fn accessibility_preset_json() -> serde_json::Value {
        serde_json::json!({
            "html_basics": {
                "lang_attr_required": true,
                "title_required": true,
                "viewport_required": true
            },
            "headings": {
                "require_h1": true,
                "single_h1": true,
                "no_skip": true
            },
            "a11y": {
                "img_alt_required": true,
                "allow_decorative_images": true,
                "a_accessible_name_required": true,
                "button_name_required": true,
                "label_for_required": true,
                "warn_generic_link_text": true,
                "aria_hidden_focusable_check": true,
                "require_skip_link": true
            },
            "links": {
                "check_fragments": true
            }
        })
    }

    /// Preset: static performance checks.
    fn performance_preset_json() -> serde_json::Value {
        serde_json::json!({
            "assets": {
                "check_broken_assets": true,
                "check_image_dimensions": true,
                "require_hashed_filenames": true
            },
            "render_blocking": {
                "enabled": true
            }
        })
    }

    /// Preset: production gate. Equivalent to strict.
    fn production_preset_json() -> serde_json::Value {
        Self::strict_preset_json()
    }

    /// Preset: standard — comprehensive quality checks without aggressive extras.
    /// Covers SEO, a11y, hreflang, content quality, assets and structured data.
    /// Does NOT enable orphan-page detection, inline-script warnings, CSP readiness,
    /// or strict mode (warnings remain warnings).
    fn standard_preset_json() -> serde_json::Value {
        serde_json::json!({
            "canonical": {
                "self_reference": true
            },
            "headings": {
                "no_skip": true
            },
            "html_basics": {
                "meta_description_required": true
            },
            "opengraph": {
                "require_og_title": true,
                "require_og_description": true,
                "require_og_image": true,
                "og_image_absolute_url": true,
                "twitter_card_valid_values": true
            },
            "a11y": {
                "require_skip_link": true,
                "img_alt_required": true,
                "button_name_required": true,
                "label_for_required": true,
                "check_landmarks": true,
                "check_duplicate_ids": true,
                "check_aria_roles": true
            },
            "links": {
                "check_fragments": true
            },
            "sitemap": {
                "require": true,
                "canonical_must_be_in_sitemap": true,
                "forbid_noncanonical_in_sitemap": true,
                "entries_must_exist_in_dist": true
            },
            "robots_txt": {
                "check_noindex_contradiction": true,
                "check_sitemap_blocked": true
            },
            "security": {
                "check_target_blank": true
            },
            "hreflang": {
                "check_hreflang": true,
                "require_x_default": true,
                "require_self_reference": true,
                "require_reciprocal": true
            },
            "assets": {
                "check_broken_assets": true
            },
            "structured_data": {
                "check_json_ld": true
            },
            "content_quality": {
                "detect_duplicate_titles": true,
                "detect_duplicate_descriptions": true,
                "detect_duplicate_h1": true
            },
            "render_blocking": {
                "enabled": true
            }
        })
    }

    /// Preset: editorial — enables the `content_style` module with its built-in
    /// ruleset (kept in sync with the `anti-ai-copy` skill). Does not touch any
    /// other check; combine with `standard`/`seo` via `rules` overrides as needed.
    fn editorial_preset_json() -> serde_json::Value {
        serde_json::json!({
            "content_style": {
                "enabled": true
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_json_uses_documented_runtime_defaults() {
        let config = Config::from_json("{}").unwrap();

        assert!(!config.strict);
        assert_eq!(
            config.url_normalization.trailing_slash,
            TrailingSlash::Always
        );
        assert_eq!(config.url_normalization.index_html, IndexHtml::Forbid);
        assert!(config.canonical.require);
        assert!(config.canonical.absolute);
        assert!(config.canonical.same_origin);
        assert!(!config.canonical.self_reference);
        assert!(config.links.check_internal);
        assert!(config.links.fail_on_broken);
        assert_eq!(config.html_basics.title_max_length, Some(60));
        assert_eq!(config.html_basics.meta_description_max_length, Some(160));
        assert!(config.headings.require_h1);
        assert!(config.a11y.check_alt_quality);
        assert!(config.security.check_target_blank);
        assert_eq!(config.external_links.timeout_ms, 3000);
        assert_eq!(config.external_links.max_concurrent, 10);
        assert_eq!(config.robots_txt.max_crawl_delay, 10);
        assert!(config.images.check_missing_dimensions);
        assert_eq!(config.html_validation.max_per_page, Some(20));
        assert_eq!(config.js_bloat.max_kb, 100);
        assert_eq!(config.css_architecture.max_route_kb, 50);
        assert_eq!(config.css_architecture.outlier_factor, 2.0);
        assert_eq!(config.css_architecture.min_outlier_kb, 20);
        assert_eq!(config.ux_heuristics.max_links_per_page, 80);
        assert_eq!(config.ux_heuristics.min_cta_per_page, 1);
        assert_eq!(config.source_analysis.min_duplicate_occurrences, 3);
        assert_eq!(config.source_analysis.max_component_lines, 300);
        assert_eq!(config.source_analysis.max_component_props, 12);
        assert_eq!(config.source_analysis.max_component_slots, 6);

        assert!(!config.external_links.enabled);
        assert!(!config.c2pa.enabled);
        assert!(!config.ai_visibility.enabled);
        assert!(!config.content_style.enabled);
        assert!(!config.source_analysis.enabled);
    }

    #[test]
    fn deterministic_modules_are_on_by_default() {
        let config = Config::from_json("{}").unwrap();
        for name in [
            "html_validation",
            "redirects",
            "view_transitions",
            "error_pages",
        ] {
            let on = config
                .module_states()
                .iter()
                .any(|(n, on)| *n == name && *on);
            assert!(on, "{name} should be on by default");
        }
        assert!(!config.content_sync.enabled);
        assert!(!config.asset_cache.enabled);
        assert!(!config.js_bloat.enabled);
        assert!(!config.css_architecture.enabled);
    }

    fn true_leaves(value: &serde_json::Value, path: String, out: &mut Vec<(String, bool)>) {
        match value {
            serde_json::Value::Object(map) => {
                for (k, v) in map {
                    true_leaves(v, format!("{path}.{k}"), out);
                }
            }
            serde_json::Value::Bool(b) => out.push((path, *b)),
            _ => {}
        }
    }

    #[test]
    fn preset_ladder_is_monotone() {
        let ladder = ["relaxed", "standard", "production", "strict"];
        let config_of = |p: &str| Config::from_json(&format!(r#"{{"preset":"{p}"}}"#)).unwrap();
        let json_of = |p: &str| match p {
            "relaxed" => Config::relaxed_preset_json(),
            "standard" => Config::standard_preset_json(),
            "production" => Config::production_preset_json(),
            _ => Config::strict_preset_json(),
        };
        for pair in ladder.windows(2) {
            let (lower, higher) = (pair[0], pair[1]);
            let higher_states = config_of(higher).module_states();
            for (name, on) in config_of(lower).module_states() {
                if on {
                    assert!(
                        higher_states.iter().any(|(n, h)| *n == name && *h),
                        "{name} is on in {lower} but off in {higher}"
                    );
                }
            }
            let (mut low, mut high) = (Vec::new(), Vec::new());
            true_leaves(&json_of(lower), String::new(), &mut low);
            true_leaves(&json_of(higher), String::new(), &mut high);
            for (path, on) in low.iter().filter(|(_, on)| *on) {
                let contradicted = high.iter().any(|(p, h)| p == path && *h != *on);
                assert!(
                    !contradicted,
                    "{path} is true in {lower} but false in {higher}"
                );
            }
        }
    }

    #[test]
    fn strict_enables_new_opt_in_rules() {
        let c = Config::from_json(r#"{"preset":"strict"}"#).unwrap();
        assert!(c.links.check_empty_fragments);
        assert!(c.opengraph.require_og_image_alt);
        assert!(c.opengraph.require_twitter_image_alt);
        assert!(c.error_pages.enabled);
    }
}
