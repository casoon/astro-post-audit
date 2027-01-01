# astro-post-audit

Fast, offline post-build auditor for Astro sites — SEO signals, internal link consistency, and lightweight WCAG heuristics against your `dist/` output, with 32 check modules covering structured data, performance, privacy, and more. Static analysis only: no browser, and no network calls unless opt-in external-link checking is enabled — runs in <1s on typical sites. Optional checks cover per-route CSS payloads, Astro/Tailwind source patterns, HTML5 conformance and C2PA Content Credentials.

**Website and documentation:** [casoon.github.io/astro-post-audit](https://casoon.github.io/astro-post-audit/)

Release history and upgrade notes are in the [Changelog](https://casoon.github.io/astro-post-audit/changelog/).

<p align="center"><img src=".github/readme/demo.svg" alt="astro-post-audit dist reports two errors for a small site: a broken internal link to /contact/ and an image without an alt attribute." width="1015"></p>

## Installation

```bash
npm i -D @casoon/astro-post-audit
```

The package downloads the audit binary for your platform from the [GitHub releases](https://github.com/casoon/astro-post-audit/releases) and checks it against the published SHA-256 first. Official binaries come only from there, built by the release workflow. To verify an archive by hand:

```bash
shasum -a 256 -c <archive>.sha256
gh attestation verify <archive> --repo casoon/astro-post-audit
```

## Setup

```js
// astro.config.mjs
import { defineConfig } from 'astro/config';
import postAudit from '@casoon/astro-post-audit';

export default defineConfig({
  site: 'https://example.com',
  integrations: [postAudit()],
});
```

That's it. The audit runs automatically after every `astro build`.

> **Note:** If you use `@astrojs/sitemap`, make sure `postAudit()` comes **after** `sitemap()` in the integrations array. Both plugins use the `astro:build:done` hook and run in array order — the sitemap file needs to exist before the audit can check it.

## Skipping the audit

Set the `SKIP_AUDIT` environment variable to skip the audit for a single build. Useful for quick dev builds when external link checking would slow things down:

```bash
SKIP_AUDIT=1 astro build
```

Or add a dedicated script to your `package.json`:

```json
{
  "scripts": {
    "build": "astro build",
    "build:fast": "SKIP_AUDIT=1 astro build"
  }
}
```

Then run `npm run build:fast` (or `pnpm build:fast`) when you want to skip the audit.

You can also disable the audit permanently via config: `postAudit({ disable: true })`.

## Presets

Use a preset to start with a predefined configuration. Individual `rules` override preset defaults.

```js
postAudit({ preset: 'standard' })

// Preset + custom overrides
postAudit({
  preset: 'seo',
  rules: {
    headings: { no_skip: true },   // add a rule on top of the preset
  },
})
```

| Preset | What it enables |
|--------|----------------|
| `standard` | Comprehensive quality checks without aggressive extras. Canonical self-reference, heading gaps, meta description, Open Graph (title/description/image + absolute image URL + twitter card validation), a11y (skip link, img alt, button/label names, landmark structure, duplicate IDs, ARIA roles), image dimensions/lazy loading, fragment validation, sitemap, security (target-blank), hreflang, assets, JSON-LD, content quality (duplicate titles/descriptions/H1). Warnings stay warnings. |
| `strict` | Everything in `standard` plus orphan detection, extended robots.txt (disallow-all, crawl-delay), inline-script warnings, Twitter Card, OG type/url requirements, structured data property completeness, i18n audit, crawl budget, render blocking, privacy/security, structured data graph. Sets `strict: true` (warnings become errors). |
| `production` | Alias for `strict`. |
| `seo` | SEO signals only — canonical (self-reference, clusters), html basics (lang, title, meta description, viewport, length limits), Open Graph (all four tags), JSON-LD syntax, sitemap. |
| `accessibility` | WCAG heuristics — lang attr, title, viewport, heading hierarchy (H1 required, single, no gaps), full a11y ruleset (img alt, link/button names, form labels, generic link text, aria-hidden, skip link, landmark structure, duplicate IDs, ARIA roles), fragment validation. |
| `performance` | Static performance signals — broken asset references, missing image dimensions (CLS), lazy loading, srcset hints, hashed filenames, render blocking scripts. |
| `relaxed` | Core SEO and link checks only. No heading gaps, no Open Graph, no structured data, no content quality. Broken links are warnings, not errors. Good starting point for existing sites with known issues. |
| `editorial` | Enables the `content_style` module with its built-in ruleset (em-dash density, contrast-formula repetition, chatbot leftovers). Doesn't touch any other check — combine with `standard`/`seo` via `rules` overrides. See [Content style](#content-style). |

## Speed mode

`mode` is orthogonal to `preset`: it's a speed switch, not a rule-set choice. On large sites, `rules.html_validation` (full HTML5 conformance validation, on by default) can dominate build time — it runs a RELAX NG content-model check per page and scales with page count. `mode: 'fast'` disables it unconditionally, even though it is enabled by default, which makes it a safe one-line override for local/dev builds without touching the rest of the config. `mode: 'full'` (the default) leaves your config untouched.

```js
// astro.config.mjs
postAudit({
  preset: 'seo',
  mode: process.env.POST_AUDIT_FAST === '1' ? 'fast' : 'full',
  rules: {
    html_validation: { max_per_page: 10 }, // still off when mode: 'fast'
  },
})
```

```bash
POST_AUDIT_FAST=1 pnpm build   # fast: skips html_validation
pnpm build                     # full: runs everything as configured
```

### Comparison with other tools

`scripts/bench-compare.sh` is a maintainer script, run locally before a release and not in CI. It generates a static `dist/` (500 pages with internal links and images, a 404 page, a sitemap) with four planted defects, runs the binary with the JSON config the integration sends in `mode: 'fast'` and `mode: 'full'`, and runs each other tool on the same directory with external links switched off. Timing uses hyperfine (5 warmup and 50 runs, two rounds); the defect table records which planted defect each tool reports.

| Tool | Configuration | Comparable checks |
|---|---|---|
| lychee | `--offline --root-dir dist --index-files index.html` | `links/broken` for links and image sources |
| htmltest | `CheckExternal: false` | `links/broken`, `images/alt-missing` |
| linkinator | crawls `dist/` from `index.html`, every other host skipped | `links/broken` |
| html-validate | `html-validate:standard` plus `wcag/h37` | `html_validation` (`mode: 'full'` only), `images/alt-missing` |

Not comparable:

- The timed astro-post-audit runs are not reduced to the other tool's checks. Both run every default module (canonical, sitemap, robots, Open Graph, structured data, accessibility, redirects, error pages and more), so their times include work the other tools do not do.
- Canonical, sitemap, robots.txt, hreflang and structured data checks have no counterpart in these tools.
- External URL checking (lychee, htmltest, linkinator) is off; the comparison covers files in `dist/` only.
- An unreferenced duplicate `id` is an HTML conformance error, reported by `html_validation` in `mode: 'full'`. The accessibility rule in `mode: 'fast'` reports a duplicate `id` only when an IDREF (`for`, `aria-labelledby` and others) points to it, since WCAG 2.2 removed success criterion 4.1.1.
- The Nu HTML Checker is not measured: it needs a Java runtime.

Measured run on an Apple M4 Pro (14 cores, 48 GB), macOS 27.3, hyperfine 2.0.0, astro-post-audit 0.11.1, lychee 0.24.2, htmltest 0.17.0, linkinator 8.1.0, html-validate 11.25.0. The machine was not idle (load average 7.6 to 12.2 during the run); `mode: 'full'` runs its checks in parallel across cores and its two rounds differed by 11 %.

| Command | Median | Peak RSS |
|---|---:|---:|
| astro-post-audit, `mode: 'fast'` | 52.3 ms | 15.7 MB |
| astro-post-audit, `mode: 'full'` | 273.6 ms | 49.4 MB |
| lychee | 48.1 ms | 18.8 MB |
| htmltest | 33.9 ms | 19.3 MB |
| linkinator | 807.3 ms | 209.1 MB |
| html-validate | 1293.7 ms | 219.9 MB |

| Tool | Broken link | Missing alt | Duplicate id | Missing canonical |
|---|---|---|---|---|
| astro-post-audit, `mode: 'fast'` | found | found | missed | found |
| astro-post-audit, `mode: 'full'` | found | found | found | found |
| lychee | found | not checked | not checked | not checked |
| htmltest | found | found | not checked | not checked |
| linkinator | found | not checked | not checked | not checked |
| html-validate | not checked | found | found | not checked |

Outside the planted defects, astro-post-audit reports two findings on the generated `404.html` (no canonical link, navigation without `aria-current`); the other tools report none.

## Example configurations

A working reference implementation can be found in [casoon/astro-v7-template](https://github.com/casoon/astro-v7-template).

### Simple site

Minimal config for a small personal or marketing site — the `relaxed` preset covers core SEO with lenient settings, then we add a meta description requirement on top.

```js
postAudit({
  preset: 'relaxed',
  failOn: 'errors',
  rules: {
    filters: { exclude: ['404.html'] },
    html_basics: { meta_description_required: true },
    sitemap: { require: true },
  },
})
```

### Blog with Content Collections

The `seo` preset handles canonical, html basics, Open Graph, JSON-LD and sitemap. Source-file hints show MDX paths next to `dist/` findings.

```js
postAudit({
  preset: 'seo',
  failOn: 'errors',
  hints: { sourceFiles: true },
  rules: {
    filters: { exclude: ['404.html', 'blog/index.html'] },
    headings: { no_skip: true },
    content_quality: {
      detect_duplicate_titles: true,
      detect_duplicate_descriptions: true,
    },
  },
})
```

### Multilingual site (hreflang)

The `standard` preset already includes hreflang (valid codes, self-reference, x-default, reciprocal). Code validation and the self-reference come from the shared [`web-checks`](https://crates.io/crates/web-checks) crate: `x-default` does not count as a page's reference to itself — every language version must name itself under its own code. Only exclusions and `failOn` need to be set.

```js
postAudit({
  preset: 'standard',
  failOn: 'errors',
  rules: {
    filters: { exclude: ['404.html'] },
  },
})
```

### Accessibility-focused

The `accessibility` preset covers the full WCAG heuristic ruleset. Add `seo` rules on top if needed.

```js
postAudit({
  preset: 'accessibility',
  failOn: 'errors',
  rules: {
    filters: { exclude: ['404.html'] },
    html_basics: { meta_description_required: true },
    sitemap: { require: true },
  },
})
```

### Strict production gate

`production` (= `strict`) enables everything. Only additional opt-in checks and output config need to be specified.

```js
postAudit({
  preset: 'production',
  failOn: 'errors',
  maxWarnings: 0,
  hints: { sourceFiles: true },
  reports: {
    json: 'audit-report.json',
    sarif: 'audit.sarif',
  },
  rules: {
    filters: { exclude: ['404.html'] },
    external_links: { enabled: true, fail_on_broken: true },
  },
})
```

### AI-optimised content

Enable AI visibility checks for content that should surface well in LLM-generated answers. Useful for documentation, blogs, and product pages targeting AI-assisted search.

```js
postAudit({
  preset: 'seo',
  failOn: 'errors',
  aiVisibility: true,
  rules: {
    filters: { exclude: ['404.html'] },
    headings: { no_skip: true },
    structured_data: { check_json_ld: true },
  },
})
```

`aiVisibility: true` enables the opt-in AI visibility module, which checks LLM-readability (word count, lang attribute), citability (og:title, og:description, canonical, author schema), chunk quality (semantic sectioning, heading structure on long pages), and AI bot policy in robots.txt.

### UX heuristics for marketing sites

Enable UX heuristics to catch missing calls-to-action, generic link text, and missing trust signals:

```js
postAudit({
  preset: 'standard',
  failOn: 'errors',
  uxHeuristics: {
    maxLinksPerPage: 60,
    minCtaPerPage: 2,
  },
  rules: {
    filters: { exclude: ['404.html'] },
  },
})
```

Pass `uxHeuristics: true` to use the defaults (`maxLinksPerPage: 80`, `minCtaPerPage: 1`), or pass an object to override them. Values in `rules.ux_heuristics` are kept; `uxHeuristics: false` switches the check off.

### Environment-based gate (dev / staging / prod)

Use plain JavaScript in `astro.config.mjs` — no profile system needed. The `goLive` option automatically uses Astro's `site` as the expected production origin so you don't have to repeat the domain.

```js
const isProd = process.env.DEPLOY_CONTEXT === 'production'

postAudit({
  preset: isProd ? 'production' : 'relaxed',
  failOn: isProd ? 'errors' : 'never',
  maxWarnings: isProd ? 0 : undefined,
  goLive: {
    enabled: isProd,
    forbiddenDomains: ['staging.example.com', 'localhost'],
  },
})
```

When `goLive.enabled` is `true`, the integration verifies that the expected production origin matches:
1. `goLive.expectedSite` — only needed when the go-live target differs from Astro's `site` config
2. `Astro config.site` — used automatically otherwise

If neither is set and `goLive.enabled` is `true`, the audit fails with a config error.

Environment selection always belongs in `astro.config.mjs` via normal JavaScript — the plugin does not have a built-in profile system. If you find yourself duplicating a lot of config across environments, a profile system may be worth revisiting in a future release.

## Production rollout

The new dist-only audits (`i18n_audit`, `crawl_budget`, `render_blocking`, `privacy_security`, `structured_data_graph`) are intentionally heuristic. They are useful in production, but best rolled out in two steps.

### Step 1: Recommended baseline (warn-first)

```js
postAudit({
  failOn: 'never',
  reports: { json: 'audit-report.json' },
  rules: {
    i18n_audit: { enabled: true },
    crawl_budget: { enabled: true },
    render_blocking: { enabled: true },
    privacy_security: { enabled: true },
    structured_data_graph: { enabled: true },
    severity: {
      'privacy-security/third-party-domains': 'info',
      'crawl-budget/noindex-with-internal-demand': 'info',
    },
  },
})
```

### Step 2: Strict gate (after tuning)

```js
postAudit({
  failOn: 'errors',
  maxErrors: 50,
  rules: {
    i18n_audit: { enabled: true },
    crawl_budget: { enabled: true },
    render_blocking: { enabled: true },
    privacy_security: { enabled: true },
    structured_data_graph: { enabled: true },
    severity: {
      'privacy-security/missing-sri-script': 'error',
      'privacy-security/missing-sri-stylesheet': 'error',
      'structured-data-graph/type-conflict': 'error',
      'crawl-budget/redirect-target-missing': 'error',
    },
  },
})
```

## Configuration

All options are optional. Your editor provides autocomplete with descriptions and concrete defaults where a field has one.

```js
postAudit({
  preset: 'standard',        // Apply a predefined config (see Presets)
  failOn: 'errors',          // Fail the build on errors (or 'warnings' / 'never')
  maxErrors: 20,             // Stop after 20 errors
  reports: {                 // Write report files (multiple formats at once)
    json: 'audit-report.json',
    markdown: 'audit-summary.md',
    sarif: 'audit.sarif',
  },
  benchmark: true,           // Print per-check timing breakdown
  pageOverview: true,        // Show page properties overview instead of checks
  rules: {
    filters: { exclude: ['404.html', 'drafts/**'] },
    canonical: { self_reference: true },
    a11y: { require_skip_link: true },
    assets: { check_broken_assets: true, check_image_dimensions: true },
    structured_data: { check_json_ld: true },
    security: { check_target_blank: true },
    content_quality: { detect_duplicate_titles: true },
    opengraph: { require_og_title: true, require_og_image: true },
    external_links: { enabled: true, timeout_ms: 5000 },
    headings: { no_skip: true },
    severity: {
      'html/title-too-long': 'off',
      'images/alt-missing': 'error',
    },
  },
})
```

### Top-level options reference

| Option | Type | Default | Description |
|--------|------|---------|-------------|
| `preset` | `'standard' \| 'strict' \| 'production' \| 'seo' \| 'accessibility' \| 'performance' \| 'relaxed' \| 'editorial'` | — | Apply a predefined config before your `rules` overrides. See [Presets](#presets). |
| `mode` | `'fast' \| 'full'` | `'full'` | Orthogonal to `preset`. `'fast'` forcibly disables checks known to be expensive on large sites (currently `rules.html_validation`), regardless of how they're configured. See [Speed mode](#speed-mode). |
| `strict` | `boolean` | `false` | Treat warnings as errors (exit code 1). |
| `throwOnError` | `boolean` | `false` | Throw an error (fail the build) when the audit finds issues. Ignored when `failOn` is set. |
| `failOn` | `'errors' \| 'warnings' \| 'never'` | — | Fail on errors only, on warnings and errors, or never. Takes precedence over `throwOnError`; `'warnings'` always implies strict mode, `'errors'` switches off the strict mode of the `strict` and `production` presets unless `strict: true` is set. |
| `maxErrors` | `number` | — | Stop after this many errors; the report is then marked truncated. Errors known from the baseline do not count, and `writeBaseline` ignores the limit. |
| `maxWarnings` | `number` | — | Fail the build if the warning count exceeds this number. Activates build gating unless `failOn: 'never'` is set. |
| `site` | `string` | auto | Base URL — auto-detected from Astro's `site` config. Astro's `base` is applied too: links, canonicals and sitemap URLs carry it, files in `dist/` do not. |
| `reports` | `ReportsConfig` | — | Write report files. See [Report files](#report-files). |
| `output` | `string` | — | Write a JSON report to this path. Legacy alias for `reports.json`. |
| `outputMarkdown` | `string` | — | Write a Markdown report to this path. Legacy alias for `reports.markdown`. |
| `baseline` | `string` | — | Path to a baseline file. Only new findings since the baseline are reported. |
| `writeBaseline` | `boolean` | `false` | Write current findings as the new baseline and exit 0. Run once to adopt the plugin on a site with existing issues. |
| `hints.sourceFiles` | `boolean` | `false` | Show likely source file paths (e.g. `src/content/blog/post.mdx`) next to `dist/` findings. Heuristic — may not always match. |
| `groups` | `GroupsConfig` | — | Enable rule groups: `seo`, `a11y`, `links`, `performance`, `privacy`, `viz_alternatives`. `true` enables the group, `"warn"` enables but downgrades all findings to warnings. See [Display-mode convention](#display-mode-convention) for `viz_alternatives`. |
| `goLive` | `GoLiveConfig` | — | Production readiness gate. See [Go-live gate](#go-live-gate). |
| `pageOverview` | `boolean` | `false` | Print a page properties table (title, description, canonical, OG, H1, lang, JSON-LD) instead of running checks. `reports.json` receives the same data; other reports are skipped. |
| `benchmark` | `boolean` | `false` | Print per-check timing breakdown. |
| `progress` | `boolean \| 'verbose'` | auto | Live progress bar on stderr while checks run. Auto-on in an interactive terminal, silent in CI. Set `true`/`false` to force; `'verbose'` lists every check with its finding count and time. |
| `color` | `'auto' \| 'always' \| 'never'` | `'auto'` | Colour for the text report and progress output. `auto` styles only an interactive terminal and honours `NO_COLOR`; `always` forces colour and Unicode symbols for piped logs shown in a colour-capable terminal. |
| `debug` | `boolean` | `false` | Verbose diagnostics on stderr (resolved config, discovery stats, per-check counts/timings). Never touches the stdout report; replaces the progress bar. See [Diagnostics](#diagnostics). |
| `aiVisibility` | `boolean` | `false` | Enable AI visibility checks (LLM-readability, citability, chunk quality). See [AI visibility](#ai-visibility). |
| `uxHeuristics` | `boolean \| { maxLinksPerPage?: number, minCtaPerPage?: number }` | `false` | Enable UX heuristic checks (CTAs, generic link text, trust signals). See [UX heuristics](#ux-heuristics). |
| `contentStyle` | `boolean` | `false` | Enable content style checks (recurring "reads like AI" writing patterns). See [Content style](#content-style). |
| `disable` | `boolean` | `false` | Disable the integration entirely. |
| `rules` | `RulesConfig` | — | Inline check configuration — see full reference below. |

#### Baseline workflow

Use `baseline` + `writeBaseline` to adopt the plugin on a site that already has findings:

```js
// Step 1: write the current state as a baseline (run once)
postAudit({ writeBaseline: true, baseline: '.audit-baseline.json' })

// Step 2: from now on, only new findings are reported
postAudit({ baseline: '.audit-baseline.json' })
```

Commit `.audit-baseline.json` to version control. Delete entries from it to bring findings back. Every entry stands for one finding, so a second problem of the same rule in the same file is reported as new.

#### Groups shorthand

```js
postAudit({
  groups: {
    seo: true,           // enable all SEO rules
    a11y: 'warn',        // enable a11y rules but never block the build
    performance: true,
  },
})
```

#### Go-live gate

The `goLive` option adds a set of production-readiness checks that run only when `enabled: true`. These checks catch staging/dev leftovers before a build goes to production.

| Field | Type | Default | Description |
|-------|------|---------|-------------|
| `goLive.enabled` | `boolean` | `false` | Enable go-live checks. |
| `goLive.expectedSite` | `string` | auto | Expected production origin. Defaults to Astro's `site` config. Only set this when the go-live target differs from Astro `site`. |
| `goLive.forbiddenDomains` | `string[]` | `[]` | Domains that must not appear in canonical URLs, sitemaps, OG tags, or absolute links. |
| `goLive.imageHosts` | `string[]` | `[]` | Further hosts that may serve `og:image`, e.g. an image CDN on another domain. The production host and its subdomains are always allowed. |

**What it checks (rule IDs prefixed with `golive/`):**

| Rule ID | Description |
|---------|-------------|
| `golive/noindex` | Page has a `noindex` robots directive |
| `golive/canonical-origin` | Canonical URL uses the wrong origin |
| `golive/og-origin` | `og:url` uses the wrong origin, or `og:image` comes from a host that is neither the production host, one of its subdomains nor listed in `goLive.imageHosts` |
| `golive/sitemap-origin` | Sitemap entry uses the wrong origin |
| `golive/forbidden-domain` | Absolute link, script, canonical, or sitemap entry contains a forbidden domain |
| `golive/robots-blocked` | `robots.txt` globally blocks crawlers with `Disallow: /` |
| `golive/config-missing-site` | `goLive.enabled` is `true` but no expected site could be resolved |

All go-live findings are errors (exit code 1). They cannot be downgraded via `severity` overrides — they are explicit production gates.

### Full rules reference

The [integration options reference](https://casoon.github.io/astro-post-audit/docs/reference/api/#full-rules-reference)
lists every rule setting with its default. The package also exports a JSON Schema at
`@casoon/astro-post-audit/schema`.

## What it checks

- **Note on signal type** — Most checks are deterministic (broken links, missing tags). The five dist-only audits are heuristic by design and should be tuned via `severity` for your project.
- **SEO** — Canonical tags (including cluster detection), robots meta, URL normalization (trailing slash, index.html)
- **Links** — Broken internal links (followed through Astro's `redirects` and a Cloudflare/Netlify `_redirects` file), query parameters, fragment validation, orphan pages, URL depth, links pointing at redirect pages
- **External Links** — HEAD requests to verify external URLs return 2xx, with domain filtering and concurrency control
- **Sitemap** — Cross-reference with canonical URLs, stale entries, missing pages
- **robots.txt** — Existence check, sitemap link, disallow-all detection, crawl-delay threshold, AI bot policy (citation bots such as PerplexityBot/OAI-SearchBot blocked, training bots such as GPTBot/CCBot allowed), noindex/Disallow contradiction, sitemap entries blocked by robots
- **Redirects** — Static meta-refresh redirect chains, loops, and internal links that point at redirect pages
- **Asset cache** *(opt-in)* — Reads a `_headers` file (Cloudflare/Netlify format, all matching rules applied in order, `! Name` detaches) and reports asset directories without a Cache-Control rule, fingerprinted files without a one-year `immutable` cache, and `immutable` on files without content hashes. Silent when there is no `_headers` file
- **HTML** — `<html lang>`, `<title>`, viewport, meta description, heading hierarchy, native HTML5 conformance validation *(opt-in)*
- **Accessibility** — img alt + alt-text quality heuristics, link/button names, form labels (including wrapping labels), generic link text, skip link, aria-hidden on focusable elements, landmark structure (`<main>`, `<nav>`, `<header>`, `<footer>`), duplicate IDs, WAI-ARIA role validation, text contrast from the stylesheets in `dist/` *(see [Contrast](#contrast-computed-styles-without-a-browser))*
- **Open Graph** — og:title, og:description, og:image (absolute URL + existence/dimensions/size), og:type, og:url, twitter:card (valid values), twitter:image, title consistency
- **Structured Data** — JSON-LD syntax, semantics, duplicate type detection, property completeness (author, datePublished, image, publisher, breadcrumb positions …)
- **Images** — Missing `width`/`height` attributes (CLS), missing `loading="lazy"`, missing `srcset`, modern format hints
- **Hreflang** — Multilingual link validation, x-default, self-reference, reciprocal links, target existence
- **Security** — target="_blank" without noopener, mixed content, inline scripts
- **Assets** — Broken references, image dimensions, file size limits, cache-busting hashes
- **Performance** — Client-side JS and CSS payloads per route and font-loading hints *(opt-in)*
- **Content Quality** — Duplicate titles, descriptions, H1s, near-identical pages
- **Content Sync** *(opt-in)* — `src/content/` collection items with no corresponding generated page
- **Source Analysis** *(opt-in)* — Static Astro/Tailwind source inventory: utility-family usage, exact duplicate class signatures, mutually exclusive utilities, and oversized components. Never executes JavaScript or guesses dynamic classes.
- **I18n Audit** — Consistency between localized routes, `html[lang]`, `hreflang`, and canonical
- **Crawl Budget** — Query/variant URL dilution, duplicate canonical clusters, and indexability mismatches
- **Render Blocking** — Sync `<head>` scripts and missing `preconnect` hints for critical third-party resources
- **Privacy/Security (Static)** — Third-party domain inventory, missing SRI, CSP-readiness, consent signals, GDPR/DSGVO transfers *(opt-in: Google Fonts, YouTube, Maps, public CDNs, external images)*
- **Structured Data Graph** — Cross-page JSON-LD entity conflicts (`@id`, type/name/url) and missing internal entity URLs
- **AI Visibility** *(opt-in)* — LLM readability (word count, lang), citability (OG metadata, canonical, author schema), semantic structure, AI bot policy, and `llms.txt` / `llms-full.txt` link integrity
- **UX Heuristics** *(opt-in)* — Missing CTAs, generic link text ("click here", "mehr"), missing trust signals (Impressum, Datenschutz, contact), link density, interactive element density
- **Content Style** *(opt-in)* — Configurable heuristics for recurring "reads like AI" writing patterns: em-dash overuse, contrast-formula repetition ("nicht/kein X, sondern Y"), chatbot leftovers, uniform sentence rhythm
- **View Transitions** *(opt-in)* — Duplicate `transition:name` values on one page
- **C2PA Provenance** *(opt-in)* — Local validation of embedded C2PA Content Credentials in JPEG, PNG, and WebP assets

### HTML5 conformance validation

`rules.html_validation` (on by default; set `enabled: false` to turn it off) runs offline content-model, parser, ARIA, attribute, and table validation. Astro's generated client-island runtime style (`astro-island,astro-slot,astro-static-slot{display:contents}`) is ignored automatically; other `<style>` elements in body content remain findings. Under the [current HTML standard](https://html.spec.whatwg.org/multipage/semantics.html#the-style-element), `<style>` is metadata content and belongs in `<head>` (or a `<noscript>` in `<head>`), even when it is the first child of a body-level container. In Astro and MDX, use Astro's normal component-scoped `<style>` handling instead of emitting a raw body-level `<style>` tag.

Validation is the most expensive check on large sites, so results are cached per page in `node_modules/.cache/astro-post-audit/html-validation.json`, keyed by a hash of the page's HTML and the plugin version. An incremental build only validates the pages whose HTML changed; a layout change or a plugin update validates everything again. The cache stores the validator's raw output, so changing `max_per_page` or `severity` takes effect without a rerun. Without a persisted cache (e.g. a fresh CI checkout) every page is validated, as before: a cold run costs roughly 0.3–0.5 s per page, so about 1.5 minutes for 1,000 pages. In CI, persist `node_modules/.cache/astro-post-audit/` between runs (for example with `actions/cache`) to skip the unchanged pages. Set `rules.html_validation.cache: false` to switch it off; `debug: true` prints how many pages were validated and how many came from the cache.

`html/assertion.roles.unnecessary-list` reports an explicit `role="list"` on `<ul>`/`<ol>` as redundant according to ARIA-in-HTML. If the role is intentional to retain VoiceOver/Safari list semantics when CSS removes list markers, keep the workaround and tune only that finding:

```js
rules: {
  html_validation: { enabled: true },
  severity: {
    "html/assertion.roles.unnecessary-list": "off",
  },
}
```

## AI visibility

Enable via `aiVisibility: true` (top-level option) or `rules.ai_visibility.enabled: true`.

By default this also looks for `dist/llms.txt` or `dist/llms-full.txt` and validates their internal Markdown links. Set `rules.ai_visibility.require_llms_txt: false` to keep the other AI visibility checks without this file check.

Findings that only rest on a heuristic carry the outcome `review` (see [Rule ids come from the shared core](#rule-ids-come-from-the-shared-core)): they do not change how severity gates the build. The module no longer repeats what other modules already report: a missing `lang`, `og:title`, `og:description` or canonical shows up as `document/lang-missing`, `opengraph/title-missing`, `opengraph/description-missing` and `canonical/missing`. Turn on `rules.opengraph.require_og_title` and `require_og_description` if you want the Open Graph ones.

| Rule ID | Level | Description |
|---------|-------|-------------|
| `ai-visibility/missing-llms-txt` | Info | Neither `llms.txt` nor `llms-full.txt` exists in `dist/` |
| `ai-visibility/llms-txt-broken-link` | Warning | An internal Markdown link in an LLM context file has no published target |
| `ai-visibility/low-word-count` | Info, review | Fewer than 300 words of visible text (script and style excluded); a rule of thumb, short pages can be intentional |
| `ai-visibility/missing-author-schema` | Info, review | No `author`, `publisher` or `creator` in JSON-LD; depends on the page type |
| `ai-visibility/no-semantic-sections` | Info, review | No `<article>`, `<section>` or `<nav>` element |
| `ai-visibility/no-subheadings` | Warning, review | More than 600 words of visible text and no H2/H3 |
| `ai-visibility/noindex-page` | Info | Page has a noindex robots meta tag |

## UX heuristics

Enable via `uxHeuristics: true` (top-level option) or `rules.ux_heuristics.enabled: true`. Pass an object to configure thresholds: `uxHeuristics: { maxLinksPerPage: 60, minCtaPerPage: 2 }`.

These checks infer quality from keywords and counts, so their findings carry the outcome `review`. Generic link text is reported by `links/generic-name`, not by this module.

| Rule ID | Level | Description |
|---------|-------|-------------|
| `ux/no-cta` | Warning, review | Fewer than `minCtaPerPage` links or buttons with a call-to-action keyword |
| `ux/no-trust-signals` | Warning, review | No link to an Impressum, privacy, contact or about page and no `<address>` (keyword match) |
| `ux/high-link-density` | Info, review | Link count exceeds `max_links_per_page` (default 80) |
| `ux/high-interactive-density` | Info, review | More than 20 buttons, inputs, selects and textareas on a page |

## Source analysis (Astro + Tailwind)

Enable via `rules.source_analysis.enabled: true`. Runs entirely offline against your Astro/Tailwind source files (needs the project root, which the integration passes automatically) and only evaluates quoted static `class` and `class:list` entries — it never executes JavaScript or guesses dynamic classes. `.git`, `.astro`, `dist`, `node_modules`, and `target` are always excluded; `exclude` adds project-specific globs. All findings are advisory `info`.

```js
rules: {
  source_analysis: {
    enabled: true,
    exclude: ["src/components/generated/**"],
    min_duplicate_occurrences: 3,
    max_component_lines: 300,
  },
}
```

| Rule ID | Description |
|---------|--------------|
| `source-analysis/tailwind-inventory` | Utility-family inventory across quoted static class lists |
| `source-analysis/duplicate-signature` | An exact class signature repeats at least `min_duplicate_occurrences` times (default 3) |
| `source-analysis/utility-conflict` | Duplicate or mutually exclusive utilities within the same variant scope (e.g. `p-2 p-4`, `block hidden`) |
| `source-analysis/component-complexity` | An Astro component exceeds `max_component_lines` (default 300), `max_component_props` (default 12), or `max_component_slots` (default 6) |

## CSS architecture

Enable via `rules.css_architecture.enabled: true`. The check measures every route's directly referenced local stylesheets and inline `<style>` blocks. Repeated references to the same file on one page count once. External stylesheets and CSS loaded later by JavaScript are excluded because their size cannot be established reliably from `dist/` alone.

```js
rules: {
  css_architecture: {
    enabled: true,
    max_route_kb: 50,
    detect_route_outliers: true,
    outlier_factor: 2,
    min_outlier_kb: 20,
  },
}
```

| Rule ID | Level | Description |
|---------|-------|-------------|
| `css-architecture/route-payload` | Warning | Direct local and inline CSS exceeds `max_route_kb` |
| `css-architecture/route-outlier` | Info | A route above `min_outlier_kb` exceeds the site median by `outlier_factor` |

## Content style

Configurable heuristics for recurring "reads like AI" writing patterns. This is a stylistic signal, not a correctness check — every finding comes back as `outcome: "review"`. Info-level findings do not affect `--strict`; the built-in chatbot-leftover rule is a warning and therefore does. Regex-based findings include a short excerpt around the first match so they can be reviewed in context.

Enable via `contentStyle: true` (top-level option), `rules.content_style.enabled: true`, or `preset: 'editorial'`. With the default `content_selector` (`article, main, .prose`), the audit prefers a semantic `<article>`, otherwise `<main>`, then `.prose`. It omits header, nav, aside and footer content as well as repeated linked card groups (three or more equal sibling cards with a link and H2/H3), so article teasers and a small related-content hub do not distort one continuous writing sample. A custom `content_selector` uses its outermost matches directly.

For archive or taxonomy pages whose card structure cannot be recognised reliably, use `exclude` with dist-relative globs. It only disables content-style checks for those pages; link, accessibility, SEO and all other checks still run. For example: `exclude: ["tags/**", "serien/**"]`.

Tune built-in density rules without copying their regexes:

```ts
rules: {
  content_style: {
    enabled: true,
    thresholds: {
      em_dash_density: 16,
      contrast_formula_density: 6,
      contrast_formula_density_en: 6,
    },
  },
}
```

The built-in ruleset is kept in sync with the [`anti-ai-copy` skill](https://github.com/casoon/casoon-agent-skills)'s checklist:

| Rule ID | Level | Description |
|---------|-------|-------------|
| `content-style/em-dash-density` | Info | More than 12 em-dashes (`—`) per 1000 words |
| `content-style/contrast-formula-density` | Info | German: more than 4 "nicht/kein X, sondern Y" contrast constructions per 1000 words |
| `content-style/chatbot-leftover` | Warning | German: unedited chatbot phrases ("Ich hoffe, das hilft", "Gerne!", "Lass uns eintauchen") |
| `content-style/contrast-formula-density-en` | Info | English: more than 4 "not X, but Y" contrast constructions per 1000 words |
| `content-style/chatbot-leftover-en` | Warning | English: unedited chatbot phrases ("I hope this helps", "Happy to help!", "Let's dive in") |
| `content-style/language-mismatch` | Info | `<html lang>` conflicts with a strong German/English function-word signal |

New patterns discovered during manual review become a config entry, not a code change — the engine supports three generic rule types:

- **`density_per_1000_words`** — flags when regex matches per 1000 words exceed `threshold`
- **`presence`** — flags when the regex matches at all, anywhere in the content
- **`sentence_length_uniformity`** — flags when sentence word-lengths are unusually uniform (coefficient of variation below `threshold`); not in the default ruleset since it needs per-project tuning to avoid false positives on reference-style content

Rule types are validated at runtime as well as by TypeScript. This catches misspellings in plain `astro.config.mjs` files and stops the build instead of silently disabling the affected rule.

The German and English built-in rule packs are selected from the primary `<html lang>` value (`de-AT` selects German, `en-US` English). Language-neutral rules always run; pages without `lang` run both language-specific packs so a missing language signal does not hide findings. Custom rules can use `languages: ["de"]` or `languages: ["en"]` for the same behavior.

The built-in language-consistency heuristic compares common German and English function words with `<html lang>`. It only reports a clear mismatch (at least 12 signal words and a 2:1 advantage), always as `review`; it does not attempt to classify other languages or mixed-language pages. Tune or disable it with `language_detection`.

```js
contentStyle: true, // or, for fine-grained control:
rules: {
  content_style: {
    enabled: true,
    disabled_rules: ["em-dash-density"], // Disable a built-in rule by its short ID
    exclude: ["tags/**", "serien/**"], // Skip only content-style checks on archive hubs
    language_detection: {
      enabled: true,              // Compare German/English signal words with html[lang]
      min_signal_words: 12,
      mismatch_ratio: 2,
    },
    // Replaces the built-in defaults entirely when set (even to []):
    rules: [
      { id: "unleash", type: "presence", pattern: "(?i)entfesseln|unleash", languages: ["de", "en"], level: "warning" },
    ],
    // Or keep the defaults and just add one pattern:
    extra_rules: [
      { id: "tapestry-metaphor", type: "presence", pattern: "(?i)geflecht aus|mosaik aus", level: "info" },
    ],
  },
},
```

Each rule supports `message`/`help` overrides with `{count}`/`{word_count}`/`{density}`/`{threshold}`/`{cv}`/`{sentences}` placeholders, `languages` for language-scoping, and `level: "off"` to disable a rule without removing it from the list. Use `disabled_rules` to switch off a built-in rule without copying the default ruleset.

## C2PA provenance

Enable via `rules.c2pa.enabled: true`. Validates embedded [C2PA Content Credentials](https://c2pa.org) in local JPEG, PNG, and WebP assets found in `dist/` — entirely offline, no remote manifest fetching.

By default, a missing manifest is silent: most images simply don't carry Content Credentials, and that's not a signal of anything. Set `require_for` to a list of dist-relative globs to require credentials on specific assets (e.g. AI-generated illustrations you want to keep provenance metadata on):

```js
rules: {
  c2pa: {
    enabled: true,
    require_for: ["blog/**/*.jpg", "og/*.png"],
    require_trusted: true,
  },
}
```

| Rule ID | Level | Description |
|---------|-------|--------------|
| `c2pa/invalid` | Warning | An embedded manifest exists but failed validation |
| `c2pa/missing-required` | Warning | No readable manifest found on an asset matched by `require_for` |
| `c2pa/untrusted` | Warning | Manifest is cryptographically valid but its signing certificate does not chain to a trusted root (only reported when `require_trusted: true`) |

Missing credentials never imply that an image is AI-generated or otherwise non-compliant — they only mean no Content Credentials were embedded or none could be read.

By default, a `Valid` manifest passes even if it wasn't signed by a certificate chaining to a trusted root — a self-signed certificate produces `Valid`, never `Trusted`. That's fine for local testing but not sufficient as a compliance signal, since no real-world C2PA verifier (browser viewer, Adobe Content Credentials) would display it as trustworthy. Set `require_trusted: true` to flag `Valid`-but-not-`Trusted` manifests too. Keep it off if you intentionally sign with an in-house or test CA that isn't in the C2PA default trust list — you'd otherwise start failing your own legitimate manifests.

## GDPR / DSGVO

Enable via `rules.privacy_security.gdpr: true`. Detects third-party transfers that send visitor IPs abroad without consent — particularly relevant in the DACH region. All findings are warnings.

| Rule ID | Description |
|---------|-------------|
| `privacy-security/google-fonts-external` | Loads fonts from `fonts.googleapis.com` / `fonts.gstatic.com` — self-host with `@fontsource` |
| `privacy-security/youtube-direct-embed` | YouTube iframe uses `youtube.com` instead of `youtube-nocookie.com` / a consent wrapper |
| `privacy-security/google-maps-embed` | Direct Google Maps iframe — use a static preview or gate behind consent |
| `privacy-security/cdn-resources` | Scripts/styles from public CDNs (unpkg, jsDelivr, cdnjs, …) — bundle locally instead |
| `privacy-security/external-images` | `<img>` from a third-party domain — host the image locally in `src/assets/` |

## Diagnostics

Two stderr-only diagnostics help you see what the audit is doing — neither touches the report on stdout, so JSON/SARIF output stays clean.

### Progress bar

A live single-line progress bar over the check phases. Auto-enabled when stderr is an interactive terminal and silent in CI / when piped. Force it with `progress: true` / `false`.

```
  Auditing 770 pages…
  [███████████░░░░░░░░░░░] 17/32  crawl_budget
```

### Debug mode

`debug: true` prints verbose diagnostics on stderr and replaces the progress bar:

```js
postAudit({ debug: true })
```

```
[debug] effective config:
Config { preset: None, strict: false, ... }            ← resolved config after preset merge
[debug] discovery: 770 HTML file(s) found, 2 excluded by filters, 768 parsed into pages (180 ms)
[debug] sitemap.xml: 768 URL(s)
[debug]  1/32 seo                        12 finding(s)  40 ms
[debug]  2/32 links                       3 finding(s)  95 ms
...
[debug] 32/32 source_analysis             0 finding(s)   2 ms
```

Use it to confirm which config actually applies, what discovery found/filtered, and which check produces (or misses) findings and how long it takes.

## Output

Text output is rendered by Runemark with semantic severity markers, grouped findings, metrics, and remedies. It uses colors in an interactive terminal and deterministic ASCII output when piped or in CI. The remedies reference Astro idioms (`BaseHead`, `astro:assets`, Content Collections, `Astro.site`) so fixes are actionable in context:

```
[FAIL] astro-post-audit

  Errors: 1   Warnings: 1   Info: 0   Files: 12

* blog/post/index.html (2)
  - Missing canonical tag [canonical/missing] at `head`
    Remedy: Set `site` in astro.config.mjs and render <link rel="canonical" ... /> in BaseHead.
  - <img> missing alt attribute [images/alt-missing] at `img[src='/photo.jpg']`
    Remedy: Add an `alt` prop to <Image>/<Picture> or the <img> tag.
```

When the result set is large (20 or more findings), the report prepends a top-rule summary so you get an at-a-glance view before the per-file detail:

```
  Top issue rules:
       8x  html/meta-description-missing
       3x  canonical/missing
       2x  images/alt-missing
       1x  links/broken
```

### Rule ids come from the shared core

The accessibility and document rules are not implemented here. They come from
[`a11y-rules`](https://crates.io/crates/a11y-rules), the shared core in
[barrierlab](https://github.com/casoon/barrierlab) that also backs `auditmysite`
and LiveAudit, so a finding has the same id on every
surface: `images/alt-missing`, not `a11y/img-alt`.

Older ids still work in `severity` overrides and in baseline files — they are
translated on read, with one warning per id. Writing always uses the new ones.

A finding carries two axes, never one merged number: `outcome` says how certain
the statement is (`fail`, `review`, `pass`, `untested`), `severity` how heavy
the problem is (`low` … `critical`). The JSON report also lists `rule_runs` for
rules this tool could not serve at all — with `rules.a11y.stylesheets: false` there
are no computed styles, so the contrast rules appear there with `capability_missing`
rather than silently counting as passed.

Findings with outcome `review` are heuristic and need a human to confirm them; their
`severity` still decides whether they fail the build, so use `severity` overrides
if one doesn't apply to your site. The `manual/*` checklist — criteria no machine
can decide, such as whether alt texts fit their context — is off by default.
Enable it with `rules.a11y.manual_checklist: true`; its items carry outcome
`untested` and count by severity like any finding, so tune them with `severity`.

Findings that only concern WCAG AAA criteria (such as `links/new-window-unannounced`,
3.2.5) are reported once per element pattern across the site, not once per page: a
`target="_blank"` link in the footer yields one finding whose message says how often
and on how many pages it occurs. Findings for level A and AA stay per page.

### Contrast: computed styles without a browser

Built output has all its CSS on disk, so the tool can compute styles itself with
[`style-cascade`](https://crates.io/crates/style-cascade) from barrierlab: selector matching with
specificity, inheritance, `var()`, `@media` and the browser's default styles. This is on by
default (`rules.a11y.stylesheets`) and off under `mode: "fast"`.

What is read: `<link rel="stylesheet" href>` resolved against the page file or `dist/`
(root-relative paths honour `site.base`), every `<style>`, and `@import` of a local file
(with `layer()`, `supports()` and media lists). Each file is parsed once per run, however many pages
share it. What runs on top of the styles: `contrast/*` (1.4.3, 1.4.6, 1.4.11), the stylesheet rules
`focus/outline-removed`, `motion/reduced-motion-ignored`, `orientation/content-hidden`,
`text/justified`, `text/line-height-tight`, and `display: none` / `visibility: hidden` are respected
by the other rules. Contrast is checked in the light scheme, and again in the dark one when a
stylesheet mentions `prefers-color-scheme`; a finding that only occurs there says so.

What stays unchecked, and how it shows:

- **A stylesheet that is not on disk** (remote URL, file missing from `dist/`, a path outside
  `dist/`) or an `@import` that cannot be resolved: the page's contrast findings come out
  `untested` (`contrast/text-undetermined`, one per page with the number of elements), never as
  a pass, and the report lists the stylesheet under `inputs` with the reason and the number of
  pages. A remote `@import` of a web font stylesheet counts as unresolved too.
- **Background images, gradients, blend modes**: `untested`.
- **Geometry** (target size, spacing, overlap, focus indicators), animation timing: not measured,
  listed in `rule_runs` as `capability_missing`, no per-page finding.
- **JavaScript-built content and class-toggled themes** (`.dark` set by a script): not seen.

Contrast failures (`contrast/text-insufficient`) have severity `high` and fail the build. A page
with a remote stylesheet adds `untested` warnings, which trip `strict`. A `severity` key ending
in `*` covers a whole rule family; an exact id wins over it.

The AAA rule `contrast/text-enhanced` (1.4.6, 7:1) is off by default. It runs when `severity`
names it explicitly; a prefix such as `contrast/*` does not switch it on.

```js
astroPostAudit({
  rules: {
    severity: {
      'contrast/*': 'warning',               // report contrast, don't fail the build on it
      'contrast/text-enhanced': 'warning',   // also check AAA
    },
  },
})
```

To skip computed styles entirely, set `rules: { a11y: { stylesheets: false } }`.

### Display-mode convention

Sites that follow barrierlab's [display-mode convention](https://github.com/casoon/barrierlab/blob/main/docs/a11y/concepts/darstellungsmodi.md)
(`figure[data-viz]` with text, still and live layers; `html[data-display]` with a toggle) can
have it checked with `groups: { viz_alternatives: true }` (or `rules.a11y.viz_alternatives: true`).
Pages that don't use the convention produce no findings.

| Rule ID | Severity | Checks |
|---------|----------|--------|
| `viz/text-missing` | High | A `figure[data-viz]` has no non-empty text layer |
| `viz/caption-missing` | Low | A `figure[data-viz]` has no `<figcaption>` |
| `viz/static-missing` | Medium | A live visualisation has no still image |
| `viz/table-missing` | Low (review) | A chart has no data table |
| `display/text-hidden` | High | The text layer is hidden from assistive technology |
| `display/toggle-missing` | Medium | The page uses display modes but offers no toggle |
| `display/init-missing` | Low (review) | No sign that `data-display` is set before first paint |

### Report files

Use `reports` to write one or more report files alongside the terminal output. All four formats can be active at the same time:

```js
postAudit({
  reports: {
    json:     'audit-report.json',   // Machine-readable, one finding per entry
    markdown: 'audit-summary.md',    // Human-readable table, useful as CI artifact or PR comment
    sarif:    'audit.sarif',         // SARIF 2.1.0 — consumed by GitHub Code Scanning
    html:     'audit-report.html',   // Standalone, human-readable HTML report
  },
})
```

The legacy `output` option (JSON only) remains supported for backwards compatibility.

#### GitHub Code Scanning (SARIF)

Upload the SARIF file with the `github/codeql-action/upload-sarif` action to get inline PR annotations:

```yaml
- name: Build
  run: npm run build

- name: Upload SARIF
  if: always()
  uses: github/codeql-action/upload-sarif@v3
  with:
    sarif_file: audit.sarif
```

Set `benchmark: true` to see a per-check timing breakdown — useful for identifying slow checks on large sites.

## Maintainer release process

The tag workflow builds the binaries, attaches them to the GitHub release and then publishes the npm package and the crate through trusted publishing. The two publish jobs wait in the `npm` and `crates-io` environments until a maintainer approves them in the GitHub UI; no npm or crates.io token exists anywhere, and the npm package gets a provenance statement.

The Cargo package, npm package, lockfiles and `vX.Y.Z` tag must use the same version. The release workflow rejects mismatches before building artifacts.

## Author

Built and maintained by [Jörn Seidel](https://www.casoon.de/joern-seidel/) ([CASOON](https://www.casoon.de/)). Background and design decisions are described in an article on Insights (in German): [astro-post-audit: SEO- und Accessibility-Checks direkt nach dem Build](https://insights.casoon.de/artikel/astro-post-audit-seo-a11y-checks-nach-dem-build/).

## License

MIT
