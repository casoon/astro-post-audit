import type { AstroIntegration } from "astro";
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

/** A single content-style heuristic rule for the `content_style` check. */
export interface StyleRule {
  /** Stable identifier, used as `content-style/{id}` in the finding's rule_id and as the key for `severity`. */
  id: string;
  /** Which comparison this rule performs. */
  type: "density_per_1000_words" | "presence" | "sentence_length_uniformity";
  /** Regex pattern to match. Required for `density_per_1000_words` and `presence`; ignored for `sentence_length_uniformity`. */
  pattern?: string;
  /**
   * `density_per_1000_words`: max matches per 1000 words before flagging.
   * `sentence_length_uniformity`: minimum coefficient of variation before flagging.
   * Ignored for `presence`.
   */
  threshold?: number;
  /**
   * Minimum sentence count required before `sentence_length_uniformity` evaluates a page
   * (too few sentences make the statistic meaningless). Ignored for other rule types. @default 8
   */
  min_sentences?: number;
  /** Severity of findings from this rule. `off` disables the rule without removing it. @default "info" */
  level?: "error" | "warning" | "info" | "off";
  /** Override the default finding message. Supports `{count}`/`{word_count}`/`{density}`/`{threshold}`/`{cv}`/`{sentences}` placeholders. */
  message?: string;
  /** Override the default help text. */
  help?: string;
  /** Restrict this rule to primary page languages (for example `de` or `en`). Empty means every page. */
  languages?: string[];
}

/**
 * Inline rules config that mirrors the Rust config structure.
 * All sections and fields are optional — only set what you want to override.
 */
export interface RulesConfig {
  /** Site-level settings. */
  site?: {
    /** Base URL for canonical/sitemap checks. The `site` option goes first; without either, Astro's `site` config applies. */
    base_url?: string;
  };
  /** File filters — glob patterns to include or exclude pages from all checks. */
  filters?: {
    /** Only check files matching these glob patterns. @default [] */
    include?: string[];
    /** Skip files matching these glob patterns (e.g. `["404.html", "drafts/**"]`). @default [] */
    exclude?: string[];
  };
  /** URL normalization rules for internal link and canonical consistency. */
  url_normalization?: {
    /** Trailing slash policy. `"always"`: require trailing slash, `"never"`: forbid, `"ignore"`: no check. @default "always" */
    trailing_slash?: "always" | "never" | "ignore";
    /** Whether `index.html` in URLs is allowed. `"forbid"`: warn on `/page/index.html` links, `"allow"`: permit them. @default "forbid" */
    index_html?: "forbid" | "allow";
  };
  /** Canonical `<link rel="canonical">` tag checks. */
  canonical?: {
    /** Every page must have a canonical tag. @default true */
    require?: boolean;
    /** Canonical URL must be absolute (not relative). @default true */
    absolute?: boolean;
    /** Canonical must point to the same origin as `site`. @default true */
    same_origin?: boolean;
    /** Canonical must be a self-reference (point to the page itself). @default false */
    self_reference?: boolean;
    /** Warn when multiple pages share the same canonical URL (cluster detection). @default true */
    detect_clusters?: boolean;
  };
  /** Robots meta tag checks. */
  robots_meta?: {
    /** Don't warn on pages with `noindex`. @default true */
    allow_noindex?: boolean;
    /** Treat any `noindex` page as an error. @default false */
    fail_if_noindex?: boolean;
  };
  /** Internal link consistency checks. */
  links?: {
    /** Check that internal links resolve to existing pages. @default true */
    check_internal?: boolean;
    /** Broken internal links are errors (not just warnings). @default true */
    fail_on_broken?: boolean;
    /** Warn on query parameters (`?foo=bar`) in internal links. @default true */
    forbid_query_params_internal?: boolean;
    /** Validate that `#fragment` targets exist in the linked page. @default false */
    check_fragments?: boolean;
    /** Warn on links that do not navigate (`href="#"`, `href=""`, `href="javascript:…"`). @default false */
    check_empty_fragments?: boolean;
    /** Warn about pages with no incoming internal links (orphan pages). @default false */
    detect_orphan_pages?: boolean;
    /** Warn on `http://` in internal links (mixed content). @default true */
    check_mixed_content?: boolean;
    /** Warn when a page's URL nesting depth (path segments) exceeds this value. Disabled when unset. */
    max_url_depth?: number;
    /**
     * Glob patterns for routes known to be dynamic/SSR (e.g. `prerender = false`) that
     * never produce a static file in `dist/`. Matching routes are excluded from the
     * `links/broken` and `sitemap/entry-not-in-dist` checks. @default []
     */
    known_routes?: string[];
    /** URL globs skipped by link and broken-asset checks. * matches within a path segment. */
    ignore?: string[];
    /**
     * Follow the rules of a `_redirects` file in the build output (Cloudflare, Netlify) and
     * check their target. Silent without such a file. @default true
     */
    follow_redirects_file?: boolean;
  };
  /** Sitemap cross-reference checks. */
  sitemap?: {
    /** `sitemap.xml` must exist in `dist/`. @default false */
    require?: boolean;
    /** Canonical URLs should appear in the sitemap. @default true */
    canonical_must_be_in_sitemap?: boolean;
    /** Sitemap must not contain non-canonical URLs. @default false */
    forbid_noncanonical_in_sitemap?: boolean;
    /** Every sitemap URL must correspond to a page in `dist/`. @default true */
    entries_must_exist_in_dist?: boolean;
  };
  /** `robots.txt` file checks. */
  robots_txt?: {
    /** `robots.txt` must exist. @default false */
    require?: boolean;
    /** `robots.txt` must contain a link to the sitemap. @default false */
    require_sitemap_link?: boolean;
    /** Error if `User-agent: *` with `Disallow: /` blocks all crawlers. @default true */
    check_disallow_all?: boolean;
    /** Warn if `Crawl-delay` exceeds this value in seconds (0 = disabled). @default 10 */
    max_crawl_delay?: number;
    /** Warn if AI citation bots (PerplexityBot, OAI-SearchBot …) are blocked; note AI training bots (GPTBot, CCBot …) that are allowed. @default false */
    ai_bot_policy?: boolean;
    /** Error when a page is `Disallow`'d in robots.txt yet also has a `noindex` meta tag. @default false */
    check_noindex_contradiction?: boolean;
    /** Warn when a URL listed in the sitemap is blocked by robots.txt. @default false */
    check_sitemap_blocked?: boolean;
  };
  /** Image HTML attribute checks for CLS prevention and responsive image best practices. */
  images?: {
    /** Error if `<img>` is missing both `width` and `height` (causes Cumulative Layout Shift). @default true */
    check_missing_dimensions?: boolean;
    /** Warn if `<img>` beyond the first on a page has no `loading` attribute. @default true */
    warn_missing_lazy?: boolean;
    /** Info if an image wider than 1,000 px has no `srcset`; unknown-width local assets are flagged above 100 KiB. @default true */
    info_missing_srcset?: boolean;
    /** Info if `<img>` uses a legacy format (`.jpg`, `.png`, `.gif`) — suggests WebP/AVIF. @default false */
    format_hints?: boolean;
  };
  /** AI visibility scoring — checks static signals that influence AI search citation probability. */
  ai_visibility?: {
    /** Enable AI visibility checks. @default false */
    enabled?: boolean;
    /** Validate dist/llms.txt existence and internal link integrity. @default true */
    require_llms_txt?: boolean;
  };
  /** UX heuristic checks — CTA clarity, trust signals, cognitive load. */
  ux_heuristics?: {
    /** Enable UX heuristics module. @default false */
    enabled?: boolean;
    /** Warn if a page exceeds this many links (cognitive load). @default 80 */
    max_links_per_page?: number;
    /** Warn if a page has fewer than this many CTA-like elements. @default 1 */
    min_cta_per_page?: number;
  };
  /** Basic HTML structure checks. */
  html_basics?: {
    /** `<html lang="...">` attribute is required. @default true */
    lang_attr_required?: boolean;
    /** `<title>` tag is required and must be non-empty. @default true */
    title_required?: boolean;
    /** `<meta name="description">` is required. @default false */
    meta_description_required?: boolean;
    /** `<meta name="viewport">` is required. @default true */
    viewport_required?: boolean;
    /** Warn if `<title>` exceeds this character length. @default 60 */
    title_max_length?: number;
    /** Warn if meta description exceeds this character length. @default 160 */
    meta_description_max_length?: number;
  };
  /** Heading hierarchy checks. */
  headings?: {
    /** Page must have at least one `<h1>`. @default true */
    require_h1?: boolean;
    /** Only one `<h1>` per page. @default true */
    single_h1?: boolean;
    /** No heading level gaps (e.g. `<h2>` followed by `<h4>`). @default false */
    no_skip?: boolean;
  };
  /** Accessibility (a11y) heuristics — static checks, no layout computation. */
  a11y?: {
    /** `<img>` elements must have an `alt` attribute. @default true */
    img_alt_required?: boolean;
    /**
     * @deprecated No effect since the switch to `a11y-rules`: images with `role="presentation"`,
     * `role="none"` or `aria-hidden="true"` never need `alt`. Kept so existing configs stay valid.
     * @default true
     */
    allow_decorative_images?: boolean;
    /** `<a>` elements must have an accessible name (text, `aria-label`, or `aria-labelledby`). @default true */
    a_accessible_name_required?: boolean;
    /** `<button>` elements must have an accessible name. @default true */
    button_name_required?: boolean;
    /** Form controls must have an associated `<label>`. @default true */
    label_for_required?: boolean;
    /** Warn on generic link text like "click here", "mehr", "weiter". @default true */
    warn_generic_link_text?: boolean;
    /** Warn if `aria-hidden="true"` is set on a focusable element. @default true */
    aria_hidden_focusable_check?: boolean;
    /** Require a skip navigation link (e.g. `<a href="#main-content">`). @default false */
    require_skip_link?: boolean;
    /** Check for semantic landmark elements (`<main>`, `<nav>`, `<header>`, `<footer>`). @default true */
    check_landmarks?: boolean;
    /** Detect duplicate `id` attributes on a page. Duplicate ids break ARIA references. @default true */
    check_duplicate_ids?: boolean;
    /** Validate ARIA `role` values against the WAI-ARIA spec. @default true */
    check_aria_roles?: boolean;
    /** Flag low-quality `alt` text (file names, placeholder words like "image"/"logo", too short). @default true */
    check_alt_quality?: boolean;
    /** List the `manual/*` checklist items: criteria no machine can decide, once per page where they apply. They count by severity like any finding. @default false */
    manual_checklist?: boolean;
    /** Run the display-mode convention rules (`viz/*`, `display/*`); see `groups.viz_alternatives`. @default false */
    viz_alternatives?: boolean;
    /**
     * Compute styles from the stylesheets in `dist/` (linked, inline, local `@import`) and run the rules that need them: `contrast/*`, `focus/outline-removed`, `motion/reduced-motion-ignored`, `text/*` and others. Contrast is checked in the light scheme, and in the dark one when a stylesheet uses `prefers-color-scheme`. A stylesheet that is not on disk (remote URL, missing file) keeps the affected rules `untested`, with a note under `inputs` in the JSON report. To keep the other rules but not fail the build on contrast, set `severity: { "contrast/*": "warning" }`. The AAA rule `contrast/text-enhanced` (7:1) runs only when `severity` names it. Off under `mode: "fast"`.
     * @default true
     */
    stylesheets?: boolean;
  };
  /** Asset reference and size checks. */
  assets?: {
    /** Check that `<img>`, `<script>`, `<link>` references resolve to files in `dist/`. @default false */
    check_broken_assets?: boolean;
    /** Warn if `<img>` is missing `width`/`height` attributes (CLS prevention). @default false */
    check_image_dimensions?: boolean;
    /** Warn if any image file exceeds this size in KB. Off by default. */
    max_image_size_kb?: number;
    /** Warn if any JS file exceeds this size in KB. Off by default. */
    max_js_size_kb?: number;
    /** Warn if any CSS file exceeds this size in KB. Off by default. */
    max_css_size_kb?: number;
    /** Warn if asset filenames lack a cache-busting hash. @default false */
    require_hashed_filenames?: boolean;
  };
  /** C2PA Content Credentials validation for local JPEG, PNG, and WebP assets. */
  c2pa?: {
    /** Validate embedded Content Credentials without fetching remote manifests. @default false */
    enabled?: boolean;
    /** Dist-relative image globs for which embedded credentials are expected. Missing credentials otherwise remain silent. @default [] */
    require_for?: string[];
    /** Also flag manifests that are cryptographically valid but not signed by a certificate chaining to a trusted root. @default false */
    require_trusted?: boolean;
  };
  /** Open Graph and Twitter Card meta tag checks. */
  opengraph?: {
    /** Require `og:title` meta tag. @default false */
    require_og_title?: boolean;
    /** Require `og:description` meta tag. @default false */
    require_og_description?: boolean;
    /** Require `og:image` meta tag. @default false */
    require_og_image?: boolean;
    /** Require `twitter:card` meta tag. @default false */
    require_twitter_card?: boolean;
    /** Require `og:type` meta tag (e.g. `"website"`, `"article"`). @default false */
    require_og_type?: boolean;
    /** Require `og:url` canonical property. @default false */
    require_og_url?: boolean;
    /** Error if `og:image` is a relative URL (must be absolute for social sharing). @default true */
    og_image_absolute_url?: boolean;
    /** Require `twitter:image` meta tag. @default false */
    require_twitter_image?: boolean;
    /** Require `og:image:alt` when `og:image` is present. @default false */
    require_og_image_alt?: boolean;
    /** Require `twitter:image:alt` (or `og:image:alt` as fallback) when `twitter:image` is present. @default false */
    require_twitter_image_alt?: boolean;
    /** Validate `twitter:card` value against the allowed set (`summary`, `summary_large_image`, `app`, `player`). @default true */
    twitter_card_valid_values?: boolean;
    /** Warn when `og:title` and `<title>` differ significantly in length. @default false */
    og_title_consistency?: boolean;
    /** Verify that a local `og:image` (own domain or relative) exists in `dist/`. @default false */
    check_image_exists?: boolean;
    /** Warn if a local `og:image` is below the recommended 1200x630 dimensions. @default false */
    check_image_dimensions?: boolean;
    /** Warn if a local `og:image` file exceeds this size in KB. Disabled when unset. */
    og_image_max_size_kb?: number;
  };
  /** Structured data (JSON-LD) validation. */
  structured_data?: {
    /** Validate JSON-LD syntax and semantics (`@context`, `@type`, required properties). @default false */
    check_json_ld?: boolean;
    /** Every page must contain at least one JSON-LD block. @default false */
    require_json_ld?: boolean;
    /** Warn if a page has multiple JSON-LD blocks with the same `@type`. @default false */
    detect_duplicate_types?: boolean;
  };
  /** Hreflang checks for multilingual sites. */
  hreflang?: {
    /** Enable hreflang link checks. @default false */
    check_hreflang?: boolean;
    /** Require an `x-default` hreflang entry. @default false */
    require_x_default?: boolean;
    /** Hreflang must include a self-referencing entry. @default false */
    require_self_reference?: boolean;
    /** Hreflang links must be reciprocal (A→B and B→A). @default false */
    require_reciprocal?: boolean;
    /** Warn when an internal hreflang target does not exist in the build. @default false */
    require_target_exists?: boolean;
    /** Warn on `hreflang` values that are not a language code (ISO 639, optional script and region, e.g. `de`, `de-AT`, `zh-Hant-TW`) or `x-default`. @default true */
    require_valid_code?: boolean;
  };
  /** Security heuristic checks. */
  security?: {
    /** Warn on `target="_blank"` without `rel="noopener"`. @default true */
    check_target_blank?: boolean;
    /** Warn on `http://` resource URLs (mixed content). @default true */
    check_mixed_content?: boolean;
    /** Warn on inline `<script>` tags. @default false */
    warn_inline_scripts?: boolean;
  };
  /** Duplicate content detection. */
  content_quality?: {
    /** Warn if multiple pages share the same `<title>`. @default false */
    detect_duplicate_titles?: boolean;
    /** Warn if multiple pages share the same meta description. @default false */
    detect_duplicate_descriptions?: boolean;
    /** Warn if multiple pages share the same `<h1>`. @default false */
    detect_duplicate_h1?: boolean;
    /** Warn if pages have identical content (by hash). @default false */
    detect_duplicate_pages?: boolean;
  };
  /**
   * Configurable heuristic checks for recurring "reads like AI" writing patterns
   * (em-dash overuse, contrast-formula repetition, uniform sentence rhythm).
   * Disabled by default — this is a stylistic signal, not a correctness check, so every finding comes back as `outcome: "review"`.
   * New patterns can be added as config entries, no code change or new release needed.
   */
  content_style?: {
    /** Enable content style checks. @default false */
    enabled?: boolean;
    /**
     * CSS selector scoping which part of the page counts as "content". The default convention
     * prefers `<article>`, then `<main>`, then `.prose`, and omits layout chrome plus repeated
     * linked card groups. Set a custom selector to use its outermost matches directly.
     * @default "article, main, .prose"
     */
    content_selector?: string;
    /** Dist-relative path globs to skip for content style checks only (for example `tags/**`). @default [] */
    exclude?: string[];
    /**
     * Replaces the built-in default ruleset entirely when set (even to `[]`).
     * Leave unset to use the built-in defaults ported from the `anti-ai-copy` skill
     * (em-dash density, "nicht/kein X, sondern Y" contrast-formula density, chatbot leftovers).
     */
    rules?: StyleRule[];
    /**
     * Always appended to whichever ruleset is in effect (built-in or `rules`).
     * Use this to add one pattern without redefining the whole list.
     * @default []
     */
    extra_rules?: StyleRule[];
    /** Override built-in density thresholds without replacing the default ruleset. */
    thresholds?: {
      em_dash_density?: number;
      contrast_formula_density?: number;
      contrast_formula_density_en?: number;
    };
    /** Built-in or custom rule IDs to disable (for example `em-dash-density`). @default [] */
    disabled_rules?: string[];
    /** Language consistency heuristic for German and English content. */
    language_detection?: {
      /** Enable language-signal checks. @default true */
      enabled?: boolean;
      /** Minimum other-language signal words before reporting. @default 12 */
      min_signal_words?: number;
      /** Other-language signals must exceed expected-language signals by this factor. @default 2 */
      mismatch_ratio?: number;
    };
  };
  /**
   * Opt-in static analysis of Astro/Tailwind source files. Dynamic expressions are
   * not evaluated; findings are advisory and leave normal dist-only audits unchanged.
   */
  source_analysis?: {
    /** Enable source analysis and pass Astro's project root to the binary. @default false */
    enabled?: boolean;
    /** Additional source file extensions to inspect (without `.`). @default [] */
    extensions?: string[];
    /** Additional project-root-relative globs. Build and dependency directories are always excluded. @default [] */
    exclude?: string[];
    /** Emit a Tailwind utility-family inventory. @default true */
    tailwind_inventory?: boolean;
    /** Report exact repeated static utility signatures. @default true */
    duplicate_signatures?: boolean;
    /** Report only duplicate or mutually exclusive utilities in the same variant scope. @default true */
    utility_conflicts?: boolean;
    /** Report Astro components that cross advisory static complexity thresholds. @default true */
    component_complexity?: boolean;
    /** Minimum occurrences before an exact repeated signature is reported. @default 3 */
    min_duplicate_occurrences?: number;
    /** Advisory source-line threshold for an Astro component. @default 300 */
    max_component_lines?: number;
    /** Advisory declared Props member threshold. @default 12 */
    max_component_props?: number;
    /** Advisory named-slot threshold. @default 6 */
    max_component_slots?: number;
  };
  /**
   * Override severity per rule ID. A key ending in `*` covers every rule id with that prefix
   * (`"contrast/*"`); an exact id wins over a prefix, a longer prefix over a shorter one.
   * @example `{ "html/title-too-long": "off", "contrast/*": "warning" }`
   */
  severity?: Record<string, "error" | "warning" | "info" | "off">;
  /** External link checking (HEAD requests to verify URLs return 2xx). */
  external_links?: {
    /** Enable external link checking. @default false */
    enabled?: boolean;
    /** Include external img src and img/source srcset candidates when enabled. @default false */
    check_images?: boolean;
    /** Timeout per request in milliseconds. @default 3000 */
    timeout_ms?: number;
    /** Maximum concurrent requests. @default 10 */
    max_concurrent?: number;
    /** Broken external links are errors (not just warnings). @default false */
    fail_on_broken?: boolean;
    /** Only check links to these domains (empty = all). @default [] */
    allow_domains?: string[];
    /** Skip links to these domains. @default [] */
    block_domains?: string[];
  };
  /** I18n consistency audit across route locale, lang, hreflang, and canonical signals. */
  i18n_audit?: {
    /** Enable i18n consistency checks in dist output. @default false */
    enabled?: boolean;
  };
  /** Crawl budget audit for URL variants, indexability mismatches, and duplicate clusters. */
  crawl_budget?: {
    /** Enable crawl budget checks in dist output. @default false */
    enabled?: boolean;
  };
  /** Per-route CSS payload and route-outlier checks against generated HTML and local dist assets. */
  css_architecture?: {
    /** Enable CSS architecture checks. @default false */
    enabled?: boolean;
    /** Warn when a route's directly referenced local and inline CSS exceeds this size in KB. @default 50 */
    max_route_kb?: number;
    /** Report routes whose CSS payload is much larger than the site median. @default true */
    detect_route_outliers?: boolean;
    /** Required multiple of the median for an outlier. @default 2 */
    outlier_factor?: number;
    /** Ignore route outliers below this absolute size in KB. @default 20 */
    min_outlier_kb?: number;
  };
  /** Static render-blocking audit for critical resources and connection hints. */
  render_blocking?: {
    /** Enable render-blocking checks in dist output. @default false */
    enabled?: boolean;
  };
  /** Static privacy and security posture audit (third-party, SRI, CSP readiness, consent indicators). */
  privacy_security?: {
    /** Enable privacy/security checks in dist output. @default false */
    enabled?: boolean;
    /** Enable GDPR/DSGVO third-party transfer checks (Google Fonts, YouTube, Maps, public CDNs, external images). @default false */
    gdpr?: boolean;
  };
  /** Cross-page structured-data graph consistency checks. */
  structured_data_graph?: {
    /** Enable cross-page JSON-LD consistency checks in dist output. @default false */
    enabled?: boolean;
  };
  /** Static meta-refresh redirect analysis (links to redirects, chains, loops). */
  redirects?: {
    /** Enable redirect analysis in dist output. @default true */
    enabled?: boolean;
  };
  /** Compare the `_headers` cache rules (Cloudflare/Netlify) with the static asset directories in dist. Silent without a `_headers` file. */
  asset_cache?: {
    /** Enable the cache-rule check. @default false */
    enabled?: boolean;
    /** Report directories with more than this many static files and no Cache-Control rule. @default 3 */
    min_files?: number;
  };
  /** Client-side JavaScript bloat detection per route. */
  js_bloat?: {
    /** Enable JS bloat detection. @default false */
    enabled?: boolean;
    /** Warn when a route's total local JS exceeds this size in KB. @default 100 */
    max_kb?: number;
  };
  /**
   * Cross-check `src/content/` collection items against generated pages.
   * Requires the project root, which the integration passes automatically.
   */
  content_sync?: {
    /** Warn about content items with no corresponding build page. @default false */
    enabled?: boolean;
  };
  /**
   * Checks that the build ships a usable root `404.html`. Reads the file from
   * the output directly, so `filters.exclude` does not hide it. The project
   * root is passed automatically to read the Wrangler config.
   */
  error_pages?: {
    /** Enable error page checks. @default true */
    enabled?: boolean;
    /** Report a 404.html with fewer words. @default 30 */
    min_words?: number;
    /** Report a 404.html with fewer internal links. @default 1 */
    min_links?: number;
  };
  /** Font loading and preloading optimization checks. */
  fonts?: {
    /** Enable font audit checks. @default false */
    enabled?: boolean;
    /** Check for missing font-display (e.g. font-display: swap) in @font-face rules. @default true */
    check_font_display?: boolean;
    /** Check for missing preload link headers for self-hosted fonts. @default true */
    require_font_preload?: boolean;
  };
  /** View Transitions and Astro Client Router checks. */
  view_transitions?: {
    /** Enable View Transitions audit checks. @default true */
    enabled?: boolean;
    /** Check for duplicate transition:name attributes. @default true */
    check_duplicate_names?: boolean;
    /**
     * @deprecated No effect: Astro's ClientRouter never intercepts cross-origin links, so external
     * links need no `data-astro-reload` and `view-transitions/missing-reload-hint` is no longer
     * reported. Kept so existing configs stay valid.
     * @default true
     */
    check_external_reload?: boolean;
  };
  /** Native HTML5 conformance validation via html-conform (vnu-comparable, offline). */
  html_validation?: {
    /** Report HTML5 conformance findings (tree construction, content-model schema, ARIA, attribute microsyntaxes, table integrity). Set `enabled: false` to turn it off. @default true */
    enabled?: boolean;
    /** Maximum distinct findings reported per page. @default 20 */
    max_per_page?: number;
    /**
     * Reuse validation results for pages whose HTML is unchanged since the last build. The cache lives in
     * `node_modules/.cache/astro-post-audit/`; without it (e.g. a fresh CI checkout) every page is validated. @default true
     */
    cache?: boolean;
  };
}

export type GroupValue = boolean | "warn";

export interface GroupsConfig {
  /** Enable SEO-focused rules (canonical, meta description, OG tags, structured data). */
  seo?: GroupValue;
  /** Enable accessibility rules (a11y, headings, lang attribute). */
  a11y?: GroupValue;
  /** Enable link-integrity rules (broken links, fragments, orphan pages). */
  links?: GroupValue;
  /** Enable performance rules (image dimensions, hashed filenames, render blocking). */
  performance?: GroupValue;
  /** Enable privacy/security rules (third-party domains, SRI, inline scripts). */
  privacy?: GroupValue;
  /**
   * Check pages that use the display-mode convention (`figure[data-viz]`, `html[data-display]`):
   * every chart has a text layer, a still image and a caption, and a display-mode toggle exists.
   * Pages without the convention produce no findings.
   */
  viz_alternatives?: GroupValue;
}

export interface ReportsConfig {
  /** Write a JSON report to this file path (relative to project root). */
  json?: string;
  /** Write a Markdown summary report to this file path (relative to project root). */
  markdown?: string;
  /** Write a SARIF 2.1.0 report to this file path (relative to project root). For use with GitHub Code Scanning. */
  sarif?: string;
  /** Write a standalone dark-mode HTML report to this file path (relative to project root). */
  html?: string;
}

export interface GoLiveConfig {
  /** Enable go-live production gate checks. @default false */
  enabled?: boolean;
  /**
   * Expected production origin. Auto-detected from Astro's `site` config if not set.
   * Only set this when the go-live target intentionally differs from Astro `site`.
   */
  expectedSite?: string;
  /** Domains that must not appear in canonical URLs, sitemaps, OG tags, or absolute links. @default [] */
  forbiddenDomains?: string[];
  /**
   * Further hosts that may serve `og:image` (e.g. an image CDN such as `images.example.net`).
   * The production host and its subdomains are always allowed. @default []
   */
  imageHosts?: string[];
}

export interface PostAuditOptions {
  /** Inline rules config — all check settings go here. */
  rules?: RulesConfig;
  /** Preset to apply before user overrides. `"strict"` enables the documented production checks, `"relaxed"` is lenient. */
  preset?:
    | "strict"
    | "relaxed"
    | "seo"
    | "accessibility"
    | "performance"
    | "production"
    | "standard"
    | "editorial";
  /**
   * Speed mode, orthogonal to `preset`. `"fast"` forcibly disables checks known to be
   * expensive on large sites (currently `rules.html_validation` and `rules.a11y.stylesheets`) no matter how they're
   * configured — useful for local/dev builds. `"full"` runs everything as configured.
   * @default "full"
   */
  mode?: "fast" | "full";
  /** Base URL (auto-detected from Astro's `site` config if not set). */
  site?: string;
  /** Treat warnings as errors. @default false */
  strict?: boolean;
  /** Maximum number of errors before aborting. */
  maxErrors?: number;
  /** Show page properties overview instead of running checks. @default false */
  pageOverview?: boolean;
  /** Write the JSON report to this file path (relative to project root). */
  output?: string;
  /** Write a Markdown summary report to this file path (relative to project root). */
  outputMarkdown?: string;
  /**
   * Write one or more report files. Supports `json`, `markdown`, `sarif` (SARIF 2.1.0), and `html` formats.
   * Multiple formats can be active simultaneously and can be combined with `output`/`outputMarkdown`.
   */
  reports?: ReportsConfig;
  /** Heuristic hints for source file locations in Content Collections / MDX projects. */
  hints?: {
    /** Show likely source file paths next to dist/ findings. Heuristic — may not always match. @default false */
    sourceFiles?: boolean;
  };
  /** Print per-check timing benchmarks in the output. @default false */
  benchmark?: boolean;
  /**
   * Show a live progress bar on stderr while checks run.
   * Defaults to auto: on in an interactive terminal, silent in CI.
   * Set `true`/`false` to force, or `'verbose'` to print each check as its
   * own line with findings count and timing instead of an animated bar.
   */
  progress?: boolean | 'verbose';
  /**
   * Colour policy for the text report and progress output.
   * `'auto'` styles only an interactive terminal and honours `NO_COLOR`;
   * `'always'` forces ANSI colour and Unicode symbols, e.g. for piped build
   * logs that are still shown in a colour-capable terminal. @default 'auto'
   */
  color?: 'auto' | 'always' | 'never';
  /**
   * Verbose diagnostics on stderr: the resolved config (after preset merge),
   * discovery stats (files found / excluded by filters / parsed, sitemap status),
   * and per-check finding counts + timings. Never touches the report on stdout.
   * Replaces the progress bar when enabled. @default false
   */
  debug?: boolean;
  /** Disable the integration (useful for dev mode). @default false */
  disable?: boolean;
  /** Throw an error when the audit finds issues (fails the build). Ignored when `failOn` is set. @default false */
  throwOnError?: boolean;
  /**
   * Path to a baseline file (relative to project root). When set, only findings that are
   * *new* since the baseline was written will be reported. If the file does not exist,
   * a warning is logged and the audit runs normally.
   */
  baseline?: string;
  /**
   * Write current findings as the new baseline and exit with code 0.
   * Use this once to adopt the plugin on a site with existing issues.
   * @default false
   */
  writeBaseline?: boolean;
  /**
   * Build fail strategy. Takes precedence over `throwOnError`. `'errors'`: fail on errors only
   * (default when `throwOnError` is true), also with the `production` and `strict` presets, whose
   * strict mode it switches off unless `strict: true` is set. `'warnings'`: fail on any warning or
   * error (always implies `strict`). `'never'`: never fail the build.
   */
  failOn?: "never" | "errors" | "warnings";
  /** Fail the build if the warning count exceeds this number. Activates build gating unless `failOn` is `"never"`. */
  maxWarnings?: number;
  /** Shorthand rule groups. `true` enables the group, `"warn"` enables but downgrades all findings to warnings. */
  groups?: GroupsConfig;
  /**
   * Production readiness gate. Catches staging/dev leftovers before a build goes live.
   * Use `process.env.DEPLOY_CONTEXT === "production"` to enable only in production.
   * @example
   * goLive: { enabled: process.env.DEPLOY_CONTEXT === "production", forbiddenDomains: ["staging.example.com"] }
   */
  goLive?: GoLiveConfig;
  /**
   * Enable AI visibility scoring. Checks static signals (word count, schema, OG tags, semantic HTML)
   * that influence how AI search systems (Perplexity, ChatGPT Search, Claude) cite your content.
   * @default false
   */
  aiVisibility?: boolean;
  /**
   * Enable UX heuristic checks. Evaluates CTA clarity, trust signals, and cognitive load.
   * Pass `true` to enable with defaults, or an object for fine-grained control.
   * @default false
   */
  uxHeuristics?: boolean | { maxLinksPerPage?: number; minCtaPerPage?: number };
  /**
   * Enable content style checks — heuristics for recurring "reads like AI" writing
   * patterns (em-dash overuse, contrast-formula repetition, chatbot leftovers).
   * Pass `true` to enable with defaults, or use `rules.content_style` for fine-grained control.
   * @default false
   */
  contentStyle?: boolean;
}

interface RuntimeDeps {
  execFileSync: typeof execFileSync;
  existsSync: typeof existsSync;
  readFileSync: (path: string, encoding: "utf-8") => string;
}

const defaultDeps: RuntimeDeps = {
  execFileSync,
  existsSync,
  readFileSync,
};

function resolveBinaryPath(exists: RuntimeDeps["existsSync"]): string | null {
  const binDir = join(dirname(fileURLToPath(import.meta.url)), "..", "bin");
  const binaryName =
    process.platform === "win32" ? "astro-post-audit.exe" : "astro-post-audit";
  const binaryPath = join(binDir, binaryName);
  return exists(binaryPath) ? binaryPath : null;
}

function supportsConfigStdin(
  binaryPath: string,
  run: RuntimeDeps["execFileSync"],
): boolean {
  try {
    const help = run(binaryPath, ["--help"], {
      stdio: ["ignore", "pipe", "ignore"],
      encoding: "utf-8",
    });
    return typeof help === "string" && help.includes("--config-stdin");
  } catch {
    return false;
  }
}

function logJsonSummary(
  json: string,
  logger: { info: (msg: string) => void; warn: (msg: string) => void },
): void {
  try {
    const report = JSON.parse(json) as {
      summary?: {
        errors?: number;
        warnings?: number;
        info?: number;
        files_checked?: number;
      };
    };
    const s = report.summary;
    if (!s) return;
    const parts: string[] = [];
    if (s.errors) parts.push(`${s.errors} error${s.errors === 1 ? "" : "s"}`);
    if (s.warnings)
      parts.push(`${s.warnings} warning${s.warnings === 1 ? "" : "s"}`);
    if (s.info) parts.push(`${s.info} info`);
    const filesMsg =
      s.files_checked !== undefined ? ` (${s.files_checked} files checked)` : "";
    if (parts.length === 0) {
      logger.info(`Audit passed${filesMsg}.`);
    } else {
      logger.warn(`Audit: ${parts.join(", ")}${filesMsg}.`);
    }
  } catch {
    // non-JSON output, skip summary
  }
}

const GROUP_DEFS: Record<
  keyof GroupsConfig,
  // `modules`: check modules whose findings a 'warn' group caps at warning, so rules
  // added later (e.g. from a11y-rules) are covered without listing their ids.
  { rules: Partial<RulesConfig>; ruleIds: string[]; modules: string[] }
> = {
  seo: {
    rules: {
      html_basics: { meta_description_required: true },
      opengraph: {
        require_og_title: true,
        require_og_description: true,
        require_og_image: true,
      },
      structured_data: { check_json_ld: true },
    },
    ruleIds: [
      "canonical/missing", "canonical/multiple", "canonical/empty",
      "canonical/not-absolute", "canonical/cross-origin", "canonical/not-self",
      "canonical/target-missing", "canonical/cluster", "robots/noindex",
      "sitemap/missing", "sitemap/canonical-missing", "sitemap/entry-not-in-dist",
      "sitemap/non-canonical-entry", "opengraph/title-missing",
      "opengraph/description-missing", "opengraph/image-missing",
      "document/title-missing", "html/meta-description-missing",
      "html/meta-description-too-long", "structured-data/missing",
      "structured-data/invalid-json",
    ],
    modules: ["seo", "sitemap", "opengraph", "structured_data"],
  },
  a11y: {
    rules: {
      a11y: { require_skip_link: true },
      headings: { no_skip: true },
    },
    ruleIds: [
      "images/alt-missing", "links/name-missing", "links/generic-name",
      "buttons/name-missing", "forms/label-missing", "keyboard/skip-link-missing",
      "keyboard/hidden-focusable", "headings/h1-missing", "headings/h1-multiple",
      "headings/skip-level", "document/lang-missing",
    ],
    modules: ["a11y_core"],
  },
  links: {
    rules: {
      links: { detect_orphan_pages: true, check_fragments: true },
    },
    ruleIds: [
      "links/broken", "links/broken-fragment", "links/query-params",
      "links/mixed-content", "links/orphan-page", "external-links/broken",
    ],
    modules: ["links", "external_links"],
  },
  performance: {
    rules: {
      assets: { check_image_dimensions: true, require_hashed_filenames: true },
      render_blocking: { enabled: true },
    },
    ruleIds: [
      "assets/img-dimensions", "assets/unhashed-filename", "assets/large-image",
      "assets/large-js", "assets/large-css", "render-blocking/sync-head-scripts",
      "render-blocking/missing-preconnect",
    ],
    modules: ["assets", "images", "render_blocking"],
  },
  privacy: {
    rules: {
      privacy_security: { enabled: true },
      security: { warn_inline_scripts: true },
    },
    ruleIds: [
      "privacy-security/third-party-domains", "privacy-security/missing-sri-script",
      "privacy-security/missing-sri-stylesheet",
      "privacy-security/csp-readiness-inline-script",
      "privacy-security/missing-consent-indicator",
      "security/target-blank-noopener", "security/inline-scripts",
      "security/mixed-content",
    ],
    modules: ["privacy_security", "security"],
  },
  viz_alternatives: {
    rules: {
      a11y: { viz_alternatives: true },
    },
    ruleIds: [
      "viz/text-missing", "viz/caption-missing", "viz/static-missing",
      "viz/table-missing", "display/text-hidden", "display/toggle-missing",
      "display/init-missing",
    ],
    // Part of a11y_core; the ids above are the whole group.
    modules: [],
  },
};

function deepMerge(
  base: Record<string, unknown>,
  override: Record<string, unknown>,
): Record<string, unknown> {
  const result = { ...base };
  for (const [key, val] of Object.entries(override)) {
    if (
      val !== null &&
      typeof val === "object" &&
      !Array.isArray(val) &&
      typeof result[key] === "object" &&
      result[key] !== null
    ) {
      result[key] = deepMerge(
        result[key] as Record<string, unknown>,
        val as Record<string, unknown>,
      );
    } else {
      result[key] = val;
    }
  }
  return result;
}

function expandGroups(
  groups: GroupsConfig,
  userRules: RulesConfig,
): RulesConfig {
  let accumulated: Record<string, unknown> = {};

  for (const [name, value] of Object.entries(groups) as [
    keyof GroupsConfig,
    GroupValue | undefined,
  ][]) {
    if (!value) continue;
    accumulated = deepMerge(accumulated, GROUP_DEFS[name].rules as Record<string, unknown>);
  }

  return deepMerge(accumulated, userRules as Record<string, unknown>) as RulesConfig;
}

/** Rule ids of the groups set to 'warn', as severity overrides. */
function warnSeverity(groups: GroupsConfig): Record<string, "warning"> {
  return Object.fromEntries(
    warnGroups(groups)
      .flatMap((name) => GROUP_DEFS[name].ruleIds)
      .map((id) => [id, "warning"]),
  );
}

/** Check modules of the groups set to 'warn' (see GROUP_DEFS). */
function warnModules(groups: GroupsConfig): string[] {
  return warnGroups(groups).flatMap((name) => GROUP_DEFS[name].modules);
}

function warnGroups(groups: GroupsConfig): (keyof GroupsConfig)[] {
  return (Object.keys(groups) as (keyof GroupsConfig)[]).filter((name) => groups[name] === "warn");
}

const STYLE_RULE_TYPES = [
  "density_per_1000_words",
  "presence",
  "sentence_length_uniformity",
] as const;

function validateStyleRuleTypes(rules: RulesConfig): void {
  const contentStyle = rules.content_style;
  if (!contentStyle) return;

  for (const key of ["rules", "extra_rules"] as const) {
    const configuredRules = contentStyle[key];
    if (!configuredRules) continue;

    configuredRules.forEach((rule, index) => {
      if (!(STYLE_RULE_TYPES as readonly string[]).includes(rule.type)) {
        throw new Error(
          `astro-post-audit: rules.content_style.${key}[${index}].type must be one of ${STYLE_RULE_TYPES.map((type) => `"${type}"`).join(", ")}; received "${String(rule.type)}".`,
        );
      }
    });
  }
}

export default function postAudit(
  options: PostAuditOptions = {},
  deps: RuntimeDeps = defaultDeps,
): AstroIntegration {
  let siteUrl: string | undefined;
  let rootDir: string | undefined;
  let astroTrailingSlash: "always" | "never" | "ignore" | undefined;
  let astroRedirects: Record<string, string> = {};
  let astroBase: string | undefined;
  let astroOutput: string | undefined;
  let astroClientDir: string | undefined;

  return {
    name: "astro-post-audit",
    hooks: {
      "astro:config:done": ({ config, buildOutput }) => {
        siteUrl = config.site?.toString();
        rootDir = fileURLToPath(config.root);
        // Bridge Astro's trailingSlash config automatically
        if (config.trailingSlash) {
          astroTrailingSlash = config.trailingSlash;
        }
        // Bridge Astro's base: pages live under it in public URLs, at the root of dist/
        astroBase = config.base;
        const prefix = astroBase?.replace(/\/+$/, "") ?? "";
        astroRedirects = Object.fromEntries(
          Object.entries(config.redirects ?? {})
            .filter(([route]) => !route.includes("["))
            .map(([route, redirect]) => {
              const dest = typeof redirect === "string" ? redirect : redirect.destination;
              // Astro prefixes the source with `base`, but emits the destination as written.
              return [prefix + route, dest];
            }),
        );
        // buildOutput (Astro v7+) is resolved after adapter overrides; fall back
        // to config.output for Astro v5/v6 where buildOutput is not provided.
        astroOutput = (buildOutput as string | undefined) ?? config.output;
        // Astro 7 passes this directory as `dir` to astro:build:done for server builds.
        astroClientDir = config.build?.client ? fileURLToPath(config.build.client) : undefined;
      },

      "astro:build:done": ({ dir, logger }) => {
        if (
          options.disable ||
          process.env.SKIP_AUDIT === "1" ||
          process.env.SKIP_AUDIT === "true"
        ) {
          if (process.env.SKIP_AUDIT) {
            logger.info("Audit skipped (SKIP_AUDIT is set).");
          }
          return;
        }

        const shouldFail =
          options.failOn !== undefined
            ? options.failOn !== "never"
            : options.throwOnError === true || options.maxWarnings != null;

        const resolvedRules: RulesConfig = options.groups
          ? expandGroups(options.groups, options.rules ?? {})
          : (options.rules ?? {});

        // Plain astro.config.mjs files do not get TypeScript enum checking.
        // Reject typoed rule types before they can turn a configured check into a no-op.
        validateStyleRuleTypes(resolvedRules);

        // Validate that rules is a non-empty object if provided
        if (
          options.rules &&
          typeof options.rules === "object" &&
          Object.keys(options.rules).length === 0
        ) {
          logger.warn(
            'astro-post-audit: "rules" is an empty object — using default config.',
          );
        }

        // Warn: `site` missing but canonical/sitemap checks active
        const effectiveSite = options.site ?? resolvedRules.site?.base_url ?? siteUrl;
        if (!effectiveSite) {
          const canonicalActive = resolvedRules.canonical?.require !== false;
          const sitemapActive =
            resolvedRules.sitemap?.canonical_must_be_in_sitemap !== false;
          if (canonicalActive || sitemapActive) {
            logger.warn(
              "`site` is not set in astro.config.mjs. Canonical and sitemap URL checks will be limited — set `site` to enable full URL verification.",
            );
          }
        }

        const binaryPath = resolveBinaryPath(deps.existsSync);
        if (!binaryPath) {
          const msg =
            'astro-post-audit binary not found. Run "npm rebuild @casoon/astro-post-audit".';
          if (shouldFail) throw new Error(msg);
          logger.warn(msg);
          return;
        }
        if (!supportsConfigStdin(binaryPath, deps.execFileSync)) {
          const msg =
            'astro-post-audit binary is outdated and does not support --config-stdin. Run "npm rebuild @casoon/astro-post-audit".';
          if (shouldFail) throw new Error(msg);
          logger.error(msg);
          return;
        }

        let distPath = fileURLToPath(dir);

        // For SSR/hybrid builds, static HTML lives under dist/client/ (adapter convention).
        // Astro 7 already passes that directory as `dir`; Astro 5/6 pass dist/ (#144).
        if (astroOutput === "server" || astroOutput === "hybrid") {
          const clientPath = join(distPath, "client");
          if (astroClientDir && resolve(distPath) === resolve(astroClientDir)) {
            logger.info(
              `SSR/hybrid build detected: auditing static output in ${rootDir ? relative(rootDir, distPath) : distPath}/`,
            );
          } else if (deps.existsSync(clientPath)) {
            distPath = clientPath;
            logger.info(
              "SSR/hybrid build detected: auditing static output in dist/client/",
            );
          } else {
            logger.info(
              "SSR/hybrid build detected: no dist/client/ found, auditing dist/ directly.",
            );
          }
        }

        const args: string[] = [distPath, "--config-stdin"];

        // Info: sitemap checks active but no sitemap.xml in dist
        const sitemapChecksActive =
          resolvedRules.sitemap?.canonical_must_be_in_sitemap !== false ||
          resolvedRules.sitemap?.entries_must_exist_in_dist !== false;
        if (
          sitemapChecksActive &&
          !deps.existsSync(join(distPath, "sitemap.xml")) &&
          !deps.existsSync(join(distPath, "sitemap-index.xml"))
        ) {
          logger.info(
            "No sitemap.xml found in dist/. Sitemap checks are limited. Add @astrojs/sitemap or @casoon/astro-sitemap to generate a sitemap.",
          );
        }

        // Build the full JSON config for the Rust binary
        const site = effectiveSite;
        const stdinConfig: Record<string, unknown> = {
          ...resolvedRules,
        };
        const basePath = astroBase?.replace(/\/+$/, "");
        if (site || basePath || Object.keys(astroRedirects).length) {
          stdinConfig.site = {
            ...(Object.keys(astroRedirects).length ? { redirects: astroRedirects } : {}),
            ...(site ? { base_url: site } : {}),
            ...(basePath ? { base_path: basePath } : {}),
          };
        }
        if (options.groups) {
          const modules = warnModules(options.groups);
          if (modules.length > 0) stdinConfig.warn_modules = modules;
          // Kept apart from `severity`, so that entries of the user always go first.
          const severity = warnSeverity(options.groups);
          if (Object.keys(severity).length > 0) stdinConfig.group_severity = severity;
        }
        // The binary only caches when it gets a path; it is unused unless html_validation runs.
        if (rootDir && resolvedRules.html_validation?.cache !== false) {
          stdinConfig.html_validation = {
            ...((stdinConfig.html_validation as Record<string, unknown>) ?? {}),
            cache_path: resolve(rootDir, "node_modules/.cache/astro-post-audit/html-validation.json"),
          };
        }
        if (options.preset) stdinConfig.preset = options.preset;
        if (options.mode) stdinConfig.mode = options.mode;
        // Auto-bridge trailingSlash from Astro config if not explicitly set in rules
        if (
          astroTrailingSlash &&
          !options.rules?.url_normalization?.trailing_slash
        ) {
          stdinConfig.url_normalization = {
            ...((stdinConfig.url_normalization as Record<string, unknown>) ??
              {}),
            trailing_slash: astroTrailingSlash,
          };
        }
        if (options.failOn === "warnings") {
          stdinConfig.strict = true;
        } else if (options.failOn === "errors") {
          // The production and strict presets switch strict mode on; an explicit failOn
          // decides what fails the build, so only `strict: true` keeps it (#145).
          stdinConfig.strict = options.strict ?? false;
        } else if (options.strict !== undefined) {
          stdinConfig.strict = options.strict;
        }
        if (options.benchmark !== undefined) stdinConfig.benchmark = options.benchmark;
        if (options.progress === 'verbose') {
          stdinConfig.progress_verbose = true;
        } else if (options.progress !== undefined) {
          stdinConfig.progress = options.progress;
        }
        if (options.color) stdinConfig.color = options.color;
        if (options.debug !== undefined) stdinConfig.debug = options.debug;
        if (options.maxWarnings != null) stdinConfig.max_warnings = options.maxWarnings;
        if (options.baseline)
          stdinConfig.baseline = resolve(
            rootDir ?? process.cwd(),
            options.baseline,
          );
        if (options.writeBaseline) stdinConfig.write_baseline = true;
        if (options.hints?.sourceFiles && rootDir) {
          stdinConfig.hints = { source_files: true };
          stdinConfig.project_root = rootDir;
        }
        // content_sync (opt-in) and error_pages (default on) need the project root (src/content/, Wrangler config).
        if ((resolvedRules.content_sync?.enabled || resolvedRules.error_pages?.enabled !== false) && rootDir && !stdinConfig.project_root) {
          stdinConfig.project_root = rootDir;
        }
        // Source analysis is opt-in: only then expose the project root to the binary.
        if (resolvedRules.source_analysis?.enabled && rootDir) {
          stdinConfig.project_root = rootDir;
        }
        if (options.maxErrors != null)
          stdinConfig.max_errors = options.maxErrors;
        if (options.pageOverview !== undefined) stdinConfig.page_overview = options.pageOverview;
        if (options.aiVisibility !== undefined) {
          stdinConfig.ai_visibility = {
            ...((stdinConfig.ai_visibility as Record<string, unknown>) ?? {}),
            enabled: options.aiVisibility === true,
          };
        }
        if (options.uxHeuristics !== undefined) {
          // Like aiVisibility: the shorthand switches the check, thresholds given here
          // override `rules.ux_heuristics`, everything else from there is kept.
          const ux = options.uxHeuristics;
          stdinConfig.ux_heuristics = {
            ...((stdinConfig.ux_heuristics as Record<string, unknown>) ?? {}),
            enabled: ux !== false,
            ...(typeof ux === "object" && ux.maxLinksPerPage !== undefined
              ? { max_links_per_page: ux.maxLinksPerPage }
              : {}),
            ...(typeof ux === "object" && ux.minCtaPerPage !== undefined
              ? { min_cta_per_page: ux.minCtaPerPage }
              : {}),
          };
        }
        if (options.contentStyle !== undefined) {
          stdinConfig.content_style = {
            ...((stdinConfig.content_style as Record<string, unknown>) ?? {}),
            enabled: options.contentStyle === true,
          };
        }
        if (options.goLive) {
          stdinConfig.go_live = {
            enabled: options.goLive.enabled ?? false,
            ...(options.goLive.expectedSite
              ? { expected_site: options.goLive.expectedSite }
              : effectiveSite
                ? { expected_site: effectiveSite }
                : {}),
            forbidden_domains: options.goLive.forbiddenDomains ?? [],
            image_hosts: options.goLive.imageHosts ?? [],
          };
        }
        const root = rootDir ?? process.cwd();
        const outputPath = options.reports?.json
          ? resolve(root, options.reports.json)
          : options.output
            ? resolve(root, options.output)
            : undefined;
        // The overview is a table for the terminal, plus the JSON report if one is set.
        const overview = options.pageOverview === true;
        const captured = outputPath !== undefined && !overview;
        if (captured) stdinConfig.format = "json";
        const outputMarkdownPath = options.reports?.markdown
          ? resolve(root, options.reports.markdown)
          : options.outputMarkdown
            ? resolve(root, options.outputMarkdown)
            : undefined;
        const outputSarifPath = options.reports?.sarif
          ? resolve(root, options.reports.sarif)
          : undefined;
        const outputHtmlPath = options.reports?.html
          ? resolve(root, options.reports.html)
          : undefined;

        // Pass extra report formats to the binary so a single run produces all outputs
        const extraReports: Array<{ format: string; path: string }> = [];
        if (outputMarkdownPath) extraReports.push({ format: "markdown", path: outputMarkdownPath });
        if (outputSarifPath) extraReports.push({ format: "sarif", path: outputSarifPath });
        if (outputHtmlPath) extraReports.push({ format: "html", path: outputHtmlPath });
        if (overview && extraReports.length > 0) {
          logger.warn("pageOverview writes only the JSON report; the other reports are skipped.");
          extraReports.length = 0;
        }
        // The binary writes the JSON report itself: a large report would overflow the
        // capture buffer of execFileSync (ENOBUFS).
        const binaryReports = outputPath
          ? [...extraReports, { format: "json", path: outputPath }]
          : extraReports;
        if (binaryReports.length > 0) stdinConfig.extra_reports = binaryReports;

        const stdinInput = JSON.stringify(stdinConfig);

        logger.info("Running post-build audit...");

        const logJsonReport = () => {
          if (!outputPath) return;
          logger.info(`Report written to ${outputPath}`);
          logJsonSummary(deps.readFileSync(outputPath, "utf-8"), logger);
        };

        try {
          deps.execFileSync(binaryPath, args, {
            // With a JSON report, stdout carries the same JSON again; it is not needed.
            stdio: ["pipe", captured ? "ignore" : "inherit", "inherit"],
            input: stdinInput,
          });

          logJsonReport();
          for (const r of extraReports) {
            logger.info(`${r.format.charAt(0).toUpperCase() + r.format.slice(1)} report written to ${r.path}`);
          }

          if (!overview) logger.info("All checks passed!");
        } catch (err: unknown) {
          const exitCode =
            err && typeof err === "object" && "status" in err
              ? (err as { status: number }).status
              : undefined;

          // Reports are written by the binary directly; log them on any non-crash exit
          if (exitCode === 1) {
            logJsonReport();
            for (const r of extraReports) {
              logger.info(`${r.format.charAt(0).toUpperCase() + r.format.slice(1)} report written to ${r.path}`);
            }
          }

          if (exitCode === 1) {
            if (shouldFail) {
              throw new Error(
                "astro-post-audit found issues. See output above.",
              );
            }
            logger.warn("Audit found issues. See output above.");
          } else {
            const message = `Audit failed with exit code ${exitCode ?? "unknown"}`;
            if (shouldFail) {
              throw new Error(message, { cause: err });
            }
            logger.error(message);
          }
        }
      },
    },
  };
}
