# Changelog

All notable changes to this project are documented in this file. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Entries before 0.7.0 were
reconstructed from the git history and the README release notes.

## [Unreleased]

### Added

- **Links:** link and asset checks follow a `_redirects` file in the build output (Cloudflare, Netlify) and report a missing final target; `rules.links.follow_redirects_file: false` turns it off (#181). Details: [Link targets](https://casoon.github.io/astro-post-audit/docs/reference/api/#link-targets).

### Changed

- **Links:** for a redirected link, `links/query-params` looks at the link itself, no longer at the redirect target.

## [0.16.0] - 2026-12-28

### Changed

- **Baseline:** every entry covers one finding. A new problem of the same rule in the same file is reported; before, one entry without an exact place hid all of them. A hand-written entry without `selector` therefore no longer switches a rule off for the whole file. Details: [Baseline](https://casoon.github.io/astro-post-audit/docs/guides/rollout/#baseline).
- **Links:** a link to a folder without an index page is broken. If a server-rendered route answers there, list it in `rules.links.known_routes`.
- **Links:** `http://` links to the own HTTPS site count as internal: their target is checked and `links/mixed-content` reports them.

### Fixed

- **Assets:** `rules.assets.check_image_dimensions` works without `check_broken_assets`. It reports `assets/img-dimensions` when `rules.images.check_missing_dimensions` is off.
- **Configuration:** with `groups: { … : 'warn' }`, a `severity` entry under an old rule id applies in every run instead of at random.
- **Configuration:** `rules.site.base_url` is no longer overwritten by Astro's `site`; the `site` option still goes first.
- **Content style:** large tables and lists no longer slow the check down; a table with 500 rows took seconds.
- **Images:** `images/missing-dimensions` skips SVG files with a query string (`logo.svg?v=2`) and images inside `<template>`.
- **Installation:** a stalled or cut-off download of the binary is reported instead of ending without a message.
- **Page overview:** `pageOverview` works together with `reports.json`, and long paths with non-ASCII characters no longer crash it.
- **Reports:** missing folders for reports and the baseline are created, an error names the path, and the JSON file contains `rule_runs` like the output on stdout.
- **View transitions:** `view-transitions/duplicate-name` reads the names Astro writes to its style rules; it never matched real builds before.

## [0.15.0] - 2026-12-27

### Added

- **Links:** URL globs in `rules.links.ignore` exclude matching targets from link and broken-asset checks.
- **Links:** link checks follow configured Astro redirects with static source paths, including redirects without an emitted HTML page.
- **External links:** `rules.external_links.check_images` includes external image URLs from `src` and `srcset` in the HTTP check.

### Changed

- **Dependencies:** `a11y-rules` 0.32 and `style-cascade` 0.5. The contrast check reads `:has()` selectors and SVG `fill` attributes.
- **External links:** timeouts and connection resets trigger up to two retries with backoff.
- **Pages:** the project site uses the current shared theme (0.30.4).

### Fixed

- **Accessibility:** unmeasurable text contrast is informational. Findings identify the element by tag, classes and a short text excerpt (#179).
- **Accessibility:** clipped screen-reader text is skipped in contrast checks (#179), and localized breadcrumb labels are recognized without a list (#180).
- **Accessibility:** `color-mix()` with `calc()` and text with `opacity` are measured, and `forced-colors` or `prefers-contrast` blocks no longer make a colour undetermined.
- **Content style:** `content-style/language-mismatch` skips text marked with a different `lang`.
- **Links:** `sms:`, `whatsapp:`, `geo:` and other non-HTTP schemes, in any letter case, are no longer reported as broken internal links.
- **Motion:** `motion/reduced-motion-ignored` accepts `display: none` under `prefers-reduced-motion: reduce` as switching the animation off.
- **Redirects:** pages Astro generates for `redirects` are no longer audited as content pages, which reported five errors each. Their target is still checked, also against `goLive.forbiddenDomains`.
- **Structured data:** `structured-data-graph/internal-url-missing` skips routes outside Astro's `base` and those in `rules.links.known_routes`.
- **URLs:** percent-encoded paths match files with non-ASCII names or spaces, in links, canonicals, sitemap entries, `hreflang`, images and `og:image`.
- **URLs:** with `trailingSlash: 'ignore'`, a page is found with and without the trailing slash; `/about.html` finds `about.html`. Canonicals on `404.astro` and sites with `build.format: 'file'` no longer report `canonical/target-missing`. In return `links/redirect-target` also finds links to a redirect page written without its slash.

### Security

- **Dependencies:** `serde_json`, `url`, `p521` and `curve25519-dalek` 5 are updated to versions without known advisories.

## [0.14.2] - 2026-12-11

### Changed

- **Structured data:** a missing required property reads as what it is, a precondition of the rich result, not a schema error: `JSON-LD SoftwareApplication: Google shows no software application rich result without 'offers.price'` (alternatives as `one of 'aggregateRating', 'review'`; features that depend on the page add `(applies if …)`). Rule ids, severities and the help text are unchanged.

## [0.14.1] - 2026-12-11

### Changed

- **Dependencies:** `web-checks` 0.12 to 0.13: an `ItemList` entry may carry its URL in the embedded `item` (`item.url`), and `bestRating`/`worstRating` are no longer recommended for a `ratingValue` from 1 to 5.
- **Structured data:** a `{"@id": …}` reference to a node of the same page (any block, also in `@graph`) is read as that node, so `mainEntity` pointing at a `Person` on the page no longer reports a missing `mainEntity.name`.
- **Dependencies:** `web-checks` 0.10 to 0.12 (structured-data ruleset `2026-12-11`: new Google profiles for image metadata, paywalled content, discussion forum, Q&A page, course list, employer aggregate rating and review snippet; `ImageObject`, `QAPage`, `DiscussionForumPosting` and review markup are now checked against them; FAQ is classed as retired by Google).
- **Pages:** the project site uses the current shared theme (0.27.0).
- **Pages:** the footer links the matching CASOON service page.


## [0.14.0] - 2026-12-10

### Changed

- **Structured data:** `structured-data/date-invalid`, `structured-data/date-time-missing` and `structured-data/date-timezone-missing` are errors instead of warnings, so the build fails on JSON-LD dates that Google reports as invalid. `severity` overrides still lower them. `@casoon/astro-structured-data` 2.11.0 completes such dates with its `timeZone` option.
- **Structured data:** `structured-data/date-time-missing` no longer applies to `Event`: Google accepts a date alone for an all-day event. `BroadcastEvent` still needs a date-time, and an `Event` time without zone is still reported by `date-timezone-missing`.

## [0.13.2] - 2026-12-10

### Added

- **Structured data:** `check_json_ld` checks date values in every JSON-LD node and nested entity: `structured-data/date-invalid` (not ISO 8601 or a day that does not exist, e.g. `2026-02-30`), `structured-data/date-time-missing` (date without time where Google expects a date-time: `datePublished`, `dateModified` and `dateCreated` on `Article`, `BlogPosting`, `NewsArticle`, `ProfilePage` and similar, `uploadDate` on `VideoObject`, `startDate` and `endDate` on `Event`), `structured-data/date-timezone-missing` (time without `Z` or offset) and `structured-data/date-order` (`dateModified` before `datePublished`, `endDate` before `startDate`). All are warnings (#167).

### Changed

- **Contributors:** the unused dependency `thiserror` is removed (#162).

### Fixed

- **Accessibility:** a closed overlay written as `<div role="dialog" aria-modal="true" aria-label="…" inert>` passes: `inert/dialog-inert` fires only for an open `<dialog open>`, and `landmarks/content-outside` skips content inside an inert subtree (#149).
- **Accessibility:** `a11y.stylesheets` resolves custom properties declared in `:root,:host{…}`, which Tailwind v4 writes for its whole theme; every such page reported `contrast/text-undetermined` before (#163). Rules for pseudo-elements such as `::placeholder` or `::-webkit-calendar-picker-indicator` no longer change the style of the element itself, which made `text/line-height-tight` report every paragraph on a Tailwind site (#164).
- **ARIA:** `aria/required-children-missing` accepts a `menubar` that owns a `menuitem` next to a submenu or other elements (#150).
- **Links:** `links/generic-name` no longer flags the German home link "Start" (#156).
- **Motion:** `motion/reduced-motion-ignored` recognises a `prefers-reduced-motion` guard that matches the animated element through another of its classes (#151).
- **Error pages:** `error-pages/404-not-wired` is no longer reported when the Wrangler config has a Worker script (`main`): the Worker decides what unknown paths return, and `not_found_handling = "404-page"` would answer them before it runs (#147).
- **Privacy and security:** `privacy-security/csp-readiness-inline-script` no longer counts an inline script whose `sha256-` hash a `<meta http-equiv="content-security-policy">` lists in `script-src` (or `default-src`), as Astro's `security.csp` writes it (#146).
- **HTML validation:** `list` on an `<input>` that points at a `<datalist>` by id and `headers` on a cell that names `<th>` ids are no longer reported as broken references; html-conform 0.9.2 resolves the ids (casoon/barrierlab#324).

## [0.13.1] - 2026-12-09

### Removed

- **View Transitions:** `view-transitions/missing-reload-hint` is gone: Astro's ClientRouter never intercepts links to another origin, so external links need no `data-astro-reload`. `rules.view_transitions.check_external_reload` is still accepted and has no effect (#154).

### Fixed

- **Crawl budget:** `mailto:`, `tel:` and `javascript:` links, same-page fragments and links to files such as `/doc.pdf` or `/logo.svg` no longer count as non-canonical URL variants or query variants (#148).
- **HTML validation:** a problem that html-conform names under two rule ids at the same position, such as an unnecessary `rowgroup` role, is reported once (#153).
- **Privacy and security:** `privacy-security/third-party-domains` counts only what the page loads (scripts, images and `srcset` candidates, media, frames, embeds, and `<link>` with a loading `rel` such as `stylesheet` or `preconnect`), no longer hyperlinks or the hosts of `rel="canonical"` and `rel="alternate"` (#152).
- **Structured data graph:** `structured-data-graph/dangling-id` no longer reports a typed stub whose `@id` is the URL of the page it sits on, such as `"mainEntityOfPage": {"@type": "WebPage", "@id": "<this page>"}` from Article markup; it names the document itself. Stubs pointing at other pages and bare `@id` references are still checked (#142).

## [0.13.0] - 2026-12-05

### Breaking

- **Accessibility:** `rules.a11y.contrast` is replaced by `rules.a11y.stylesheets`, which is on by default: contrast, focus, reduced motion and the other style-dependent rules now run on every build, and contrast failures fail it. The old option is ignored with a warning; set `stylesheets: false` to switch the rules off (`mode: "fast"` does too). The AAA rule `contrast/text-enhanced` runs only when `severity` names it. Details: [Contrast](https://github.com/casoon/astro-post-audit#contrast-computed-styles-without-a-browser).

### Added

- **Severity:** a `severity` key ending in `*` covers every rule id with that prefix, e.g. `{ "contrast/*": "warning" }`; an exact id wins over a prefix.

## [0.12.1] - 2026-12-05

### Changed

- **Pages:** the project site uses the current shared theme (0.23.2).
- **Contributors:** the release workflow publishes the crate to crates.io through trusted publishing, after the GitHub release and approved in the `crates-io` environment, instead of a manual `cargo publish` before the tag; `cargo package` runs in the verify job.
- **Contributors:** `scripts/bench-compare.sh` generates a static site with planted defects and compares run time, peak memory and detected defects with lychee, htmltest, linkinator and html-validate; results are in the README under [Comparison with other tools](https://github.com/casoon/astro-post-audit#comparison-with-other-tools) (#121).

### Fixed

- **AI visibility:** only a URL after `Source:` in `llms.txt` and `llms-full.txt` counts as a link, so a sentence such as "Source: not public." in a page's text no longer reports `ai-visibility/llms-txt-broken-link` (#143).
- **Assets and asset cache:** a file name segment counts as a content hash only if it has a digit or an uppercase letter inside it, so plain words such as `helpdesk.webp` or `rostock-stadthafen.webp` are no longer taken for hashed files in `assets/hashed-without-immutable` and the other `assets/*` checks (#141).
- **Build gating:** `failOn: 'errors'` no longer fails the build on warnings with the `strict` and `production` presets; set `strict: true` to keep that (#145).
- **Report:** on Astro 7 server builds the log names the audited `dist/client/` instead of claiming it is missing (#144).

## [0.12.0] - 2026-12-04

### Breaking

- **Defaults:** `rules.html_validation`, `rules.redirects`, `rules.view_transitions` and `rules.error_pages` are now on by default. Existing projects will see new findings on their next build, for example `html/*` conformance findings and `error-pages/404-missing` on a site without `404.html`. To keep the old behaviour set `enabled: false` per module, e.g. `rules: { html_validation: { enabled: false } }`. `content_sync`, `asset_cache`, `external_links`, `js_bloat`, `css_architecture`, `a11y.contrast` and the heuristic modules stay opt-in (#135).
- **Presets:** `strict` and `production` additionally enable `links.check_empty_fragments`, `opengraph.require_og_image_alt`, `opengraph.require_twitter_image_alt`, `fonts` and `asset_cache`; `standard` (and with it `production` and `strict`) now enables `render_blocking`, which `relaxed` already had. Builds on these presets can report new findings (#135).

### Added

- **Asset cache:** opt-in `rules.asset_cache` reads the `_headers` file in `dist/` and reports asset directories without a Cache-Control rule (`assets/no-cache-rule`), fingerprinted files without a one-year `immutable` cache (`assets/hashed-without-immutable`) and `immutable` on files without content hashes (`assets/unhashed-immutable`). Silent without a `_headers` file (#133).
- **Error pages:** new `rules.error_pages` module (on by default) checks the root `404.html` of the build output: `error-pages/404-missing`, `404-sparse`, `404-not-noindex`, `404-in-sitemap` and `404-not-wired` (Wrangler `assets.not_found_handling`). The file is read from the output directly, so `filters.exclude: ['404.html']` does not hide it (#132).
- **Links:** new rule `links/empty-fragment` (warning) reports links that do not navigate (`href="#"`, `href=""`, `href="javascript:…"`) and points to `<button type="button">`. Opt in with `links.check_empty_fragments` (default `false`) (#130).
- **Open Graph:** `opengraph/image-alt-missing` and `opengraph/twitter-image-alt-missing` report a preview image without alternative text; enable them with `opengraph.require_og_image_alt` and `opengraph.require_twitter_image_alt` (#131).
- **Pages:** the project site has a German start page at `/de/`, linked from the English one with `hreflang` and a language switch in the header.
- **Report:** every text-format run prints one line on stderr with the number of optional modules that are active and the ones that are off; `debug: true` prints the resolved config (#135).

### Changed

- **Accessibility and HTML validation:** the barrierlab crates are updated (`a11y-*` and `accname` 0.28 to 0.31, `html-conform` 0.3 to 0.9, `style-cascade` 0.1 to 0.4); new findings may appear on existing pages, for example from the ACT-aligned rules and the stricter schema and parser checks (#120). A meta CSP with hash sources no longer produces an `html/csp.meta-enforcement` finding, since hash matching is not evaluated.
- **Pages:** the project site uses the current shared theme (0.23.0).
- **Presets:** the ladder is monotone, `strict` ⊇ `production` ⊇ `standard` ⊇ `relaxed`; a unit test enforces it (#135).

### Fixed

- **HTML validation:** `pathLength` on `circle`, `ellipse`, `rect`, `line`, `polyline` and `polygon` is accepted as in SVG 2 instead of being reported as an invalid attribute (`html-conform` 0.9.1) (#134).

## [0.11.1] - 2026-11-30

### Changed

- **robots.txt:** checks use `web-checks` 0.10 (was 0.9). Fetches triggered by a user's request (`ChatGPT-User`, `Claude-User`, `Perplexity-User`, `DuckAssistBot`, `MistralAI-User`) no longer count as citation bots, so blocking them no longer reports `robots-txt/ai-citation-bot-blocked`. Web archives (`ia_archiver`, `archive.org_bot`) are a class of their own.

## [0.11.0] - 2026-11-28

### Breaking

- **Presets:** `standard`, `seo` and `strict` now enable `check_noindex_contradiction`, `check_sitemap_blocked` and `forbid_noncanonical_in_sitemap`; builds on these presets can report new failures (#124).

### Added

- **Accessibility:** `rules.a11y.contrast` checks text contrast and other style-dependent rules without a browser, computing styles from the stylesheets in `dist/`. A stylesheet that is not on disk keeps the affected rules `untested` (#115). Off by default; see [Contrast](https://github.com/casoon/astro-post-audit#contrast-computed-styles-without-a-browser).
- **AI visibility:** `ai-visibility/snippet-restricted` reports pages that limit snippets (`nosnippet`, `max-snippet:0`, `noai`), and `Source:` URLs in `llms-full.txt` are checked (#123).
- **robots.txt:** `robots-txt/ai-posture` summarises how citation and training crawlers are treated and whether a `Content-Signal` is set, also for a robots.txt with only a `User-agent: *` group (#123).
- **Sitemap:** `sitemap/uniform-lastmod` hints when every entry carries the same `lastmod` (#124).
- **Structured data:** `structured-data/relative-url` flags JSON-LD URL properties that are not absolute, and `structured-data-graph/dangling-id` flags `@id` references that no node defines (#122).
- **Report:** the JSON report gains `inputs`, one note per stylesheet that could not be read (remote URL, missing file, unresolved `@import`) with the number of pages affected; the text and Markdown reports list them under "Stylesheets not read".
- **Performance:** with `rules.a11y.contrast` on, 1000 generated pages sharing two stylesheets take about 1.5 s in the accessibility check instead of 0.1 s; without the option nothing changes.

### Changed

- **Accessibility:** rules come from `a11y-rules` 0.28 (was 0.26). An empty page now reports `headings/none` instead of `landmarks/main-missing`; the full list of upstream changes is in the `a11y-rules` changelog.
- **AI visibility and robots.txt:** `ai-citation-bot-blocked`, `ai-training-bot-allowed` and `missing-llms-txt` are policy choices and report `review` instead of `fail` (#123).
- **Pages:** the project site uses the current shared theme (0.19.0).
- **robots.txt:** checks use `web-checks` 0.9 (was 0.5). AI bots follow the operators' current documentation: `ClaudeBot` counts as a training bot and can now trigger `robots-txt/ai-training-bot-allowed`, `ChatGPT-User` as a citation bot, `Applebot` and `GoogleOther` as search engines; newer AI crawlers are recognised. A comment line no longer ends a `User-agent` group, end-of-line comments are stripped, and an empty `Disallow:` blocks nothing (RFC 9309).
- **Robots meta:** `meta[name="googlebot"]` is read alongside `meta[name="robots"]` (#124).
- **Structured data:** missing recommended properties report `review` instead of `fail` (#122).
- **Report:** runemark 0.10: with `color: 'auto'`, an empty `NO_COLOR` counts as unset and `TERM=dumb` gives plain output without colour or Unicode symbols. Everything else renders as before.
- **Performance:** measured on a real site (insights.casoon.de, 1092 HTML pages, `html_validation` on, cache cold): 0.9.0 takes 73–81 s, 0.10.0 takes 4.5–4.8 s (#109, #113). Errors (0) and warnings (5583) are identical; the info count drops from 1100 to 23 because `structured-data/website-missing-search-action` is no longer reported (1088 pages), while 11 info findings from the new link rules appear.

### Removed

- **Structured data:** `structured-data/website-missing-search-action` is gone; Google retired the Sitelinks Searchbox in November 2024 (#122).

### Fixed

- **AI visibility:** `ai-visibility/noindex-page` respects `robots_meta.allow_noindex` (#123).

## [0.10.0] - 2026-10-31

### Changed

- **Performance:** `html-conform` 0.3.4 (relax-ng 0.2.3, schematron-engine 0.2.1, xpath-eval 0.2.3) cuts `html_validation` from about 0.5 s to roughly 15–20 ms CPU per page when the cache is cold; findings are unchanged (#109, #113).
- **Site:** the footer follows the page language instead of always showing German text, and the start page now carries a release teaser and an FAQ (theme 0.11.1).
- **Accessibility:** rules come from `a11y-rules` 0.26. Several heuristic rules now report `review` instead of `fail`, landmark and heading-structure rules count as best practice, and new link rules (`links/new-window-unannounced`, `links/purpose-link-only`, URL and single-character link names) are added.
- **Accessibility:** findings that only concern WCAG AAA criteria are reported once per element pattern across the site instead of once per page; the message gives the number of occurrences and pages.
- **AI visibility and UX:** heuristic findings carry the outcome `review` instead of `fail`: `ai-visibility/low-word-count`, `no-semantic-sections`, `no-subheadings`, `missing-author-schema`, `ux/no-cta`, `ux/no-trust-signals`, `ux/high-link-density` and `ux/high-interactive-density`. Severity and build gating are unchanged. Messages say what was found, not what AI systems or users supposedly prefer (#103).

- **Documentation:** the README states the cold-cache cost of `rules.html_validation` and recommends persisting `node_modules/.cache/astro-post-audit/` in CI (#109).

### Removed

- **AI visibility and UX:** five rules that repeated other modules are gone: `ai-visibility/lang-missing`, `missing-og-title`, `missing-og-description`, `missing-canonical` and `ux/generic-link-text`. `document/lang-missing`, `opengraph/title-missing`, `opengraph/description-missing`, `canonical/missing` and `links/generic-name` report the same. Old ids keep working in `severity` overrides and baselines. Enable `rules.opengraph.require_og_title` and `require_og_description` to keep the Open Graph checks (#103).

### Fixed

- **AI visibility:** the word count no longer includes the text of `<script>`, `<style>`, `<noscript>` and `<template>`; `ai-visibility/low-word-count` and `no-subheadings` counted inline code before (#103).

## [0.9.3] - 2026-10-27

### Added

- **Go-live:** `goLive.imageHosts` lists further hosts that may serve `og:image`, such as an image CDN on another domain (#100).

### Changed

- **Go-live:** `og:image` may come from a subdomain of the production host without a `golive/og-origin` finding; `og:url` still has to use the production origin. `og:url` and `og:image` on a forbidden domain are reported as `golive/forbidden-domain` (#100).
- **Groups:** a group set to `'warn'` caps every finding of its check modules at warning, including rules added later through `a11y-rules`; an explicit `severity` entry still wins (#98).
- **Docs:** release history lives in the changelog, and the full rules reference lives in the integration options documentation.

### Fixed

- **Links:** sites with an Astro `base` are audited against their public URLs: links, canonicals, sitemap entries and assets under the base resolve to the files at the root of `dist/`, and a root-relative link that misses the base is reported as broken (#97).
- **Sitemap:** a `sitemap-index.xml` (as written by `@astrojs/sitemap`) and its child sitemaps are read, so sitemap, robots and go-live checks see their URLs instead of reporting `sitemap/missing` (#95).
- **Reports:** the binary writes the JSON report itself, so large reports no longer fail with `ENOBUFS` (#96).
- **Baseline:** errors already in the baseline no longer count towards `maxErrors`, which could stop the audit before new errors were found; `writeBaseline` ignores `maxErrors` so the snapshot is complete (#93).
- **Reports:** a run that `maxErrors` stopped early is marked truncated even when no finding was dropped (#94).
- **Images:** a missing `width`/`height` is reported once as `images/missing-dimensions`; `assets/img-dimensions` only reports when the images check is off (#99).
- **Structured data:** `structured-data/website-missing-search-action` only reports on the start
  page; `WebSite` reference nodes on subpages no longer produce one hint per page (#88).
- **UX heuristics:** `minCtaPerPage` compares the number of CTAs on a page with the minimum instead of only checking for one (#102).
- **UX heuristics:** `uxHeuristics: false` switches the check off, and `true` or an object keep the other settings from `rules.ux_heuristics` (#101).
- **Docs:** historical changelog entries use flat lists so their details render on the project site.
- **Docs:** the project site's version badge and metadata read the npm package version instead of a separately maintained value.
- **npm:** published packages exclude compiled unit and end-to-end test files and their declarations.

### Security

- **Dependencies:** updated `rustls`, `rustls-webpki` and `webpki-roots` (external link checks), `quick-xml` 0.42 (sitemap parsing) and `c2pa` 0.91 (pulls in `zip` 9); `cargo audit` reports one remaining advisory (`rsa`, no fix available, only affects private-key operations, which this tool does not perform).

## [0.9.2] - 2026-10-26

### Added

- **Releases:** the Release workflow publishes the npm package through trusted publishing, after approval in the `npm` environment — no npm token is stored anywhere and the package carries a provenance statement. Every release archive carries a signed build provenance attestation (`gh attestation verify <archive> --repo casoon/astro-post-audit`).

### Changed

- **Docs:** the start page of the [project site](https://casoon.github.io/astro-post-audit/)
  opens with an excerpt of a real report next to the install commands instead of the full
  report.

## [0.9.1] - 2026-10-04

### Fixed

- Update the shared accessibility crates to 0.19.1: quiz radios and checkboxes no longer request format instructions, search controls no longer request personal autocomplete, and language detection respects marked descendants (#75–#77).
- Accessibility findings include unique CSS selectors in text, JSON, Markdown and SARIF reports (#80).
- Missing-srcset hints only flag images wider than 1,000 px, or assets above 100 KiB when width is unknown (#79).
- The navigation-location remedy explains that the home/logo link can indicate the current home page (#78).

## [0.9.0] - 2026-10-03

### Added

- Rule group `viz_alternatives` (`groups: { viz_alternatives: true }`, or
  `rules.a11y.viz_alternatives`) checks barrierlab's display-mode convention: `viz/*` for
  `figure[data-viz]` (text layer, still image, caption, data table) and `display/*` for
  `html[data-display]` (toggle, early init, hidden text layer). Off by default; pages without the
  convention produce no findings (#69).
- `html_validation` caches its results per page, keyed by a hash of the page's HTML, in
  `node_modules/.cache/astro-post-audit/html-validation.json`. Incremental builds validate only
  the pages whose HTML changed (1,000 pages: 34 s → under 10 ms when nothing changed). On by
  default; `rules.html_validation.cache: false` switches it off (#70).
- `rules.a11y.manual_checklist` (default `false`) lists the `manual/*` checklist items from
  `a11y-rules`, once per page where they apply, with outcome `untested`. Like any finding they
  count by severity — items with severity `high` fail the build; tune them with `severity`.

### Changed

- **Hreflang:** checks use `web-checks` 0.5 (shared with auditmysite).
- **Hreflang:** new `hreflang/invalid-code` for values that are not a language code (ISO 639, optional
  script and region) or `x-default`, e.g. `de_DE` or `deutsch`. On by default when
  `check_hreflang` is on; `hreflang.require_valid_code: false` switches it off.
- **Hreflang:** `x-default` no longer counts as a page's self-reference, so a page that names
  itself only as `x-default` now gets `hreflang/no-self-reference`. `x-default` is matched
  case-insensitively.
- **Hreflang:** relative `href` values are resolved against the page URL, so a relative
  self-reference (`href="/"`) counts. Query strings are kept when comparing URLs, so
  `?lang=de` versions are no longer mistaken for the page itself.

- Accessibility rules come from `a11y-rules` 0.18 (was 0.12), HTML validation from
  `html-conform` 0.3.1 (was 0.2). Finding counts change on upgrade — fewer false positives
  (hidden subtrees are skipped, lists, `listbox`, `name` next to RDFa `property`, skip-link
  detection by target), and new rule ids from the auditmysite migration (B1–B7): ARIA
  attributes (`aria/*`), accessible names (`names/*`, `dialog/*`, `summary/*`, `status/*`,
  `label-in-name/*`), forms (`forms/*`, `context/*`, `auth/*`), landmarks and structure
  (`landmarks/not-unique`, `landmarks/not-top-level`, `landmarks/banner-duplicate`,
  `landmarks/contentinfo-duplicate`, `landmarks/content-outside`, `headings/none`,
  `keyboard/focusable-no-role`, `keyboard/interactive-not-focusable`,
  `dialog/focusable-missing`, `patterns/accordion-controls-missing`), links and pointer
  (`keyboard/click-handler-not-focusable`, `links/used-as-button`,
  `navigation/location-missing`), images and media (`images/area-alt-missing`,
  `images/input-alt-missing`, `objects/alt-missing`, `images/server-side-map`,
  `media/audio-autoplay`, `frames/name-missing`), tables, document and language
  (`tables/header-without-data`, `tables/data-undetermined`, `tables/headers-attr-invalid`,
  `document/lang-mismatch`, `language/*`, `timing/meta-refresh`,
  `headings/section-without-heading`, `aria/role-redundant`, `names/title-only`,
  `patterns/tooltip-unreferenced`). New `landmarks/*` ids
  follow `rules.a11y.check_landmarks`; the others run by default and can be switched off
  per id with `severity`.
- The JSON report's `rule_runs` now also lists the other rules that need rendering (focus
  indicator, target size, reflow, motion, visual order) as `capability_missing`.

### Fixed

- `groups.seo` and `groups.a11y` with `'warn'` used pre-0.7 rule ids, which triggered legacy-id
  warnings the user never wrote; they now use the current ids.
- `golive/*` findings can no longer be downgraded or switched off with `severity`, as
  documented.
- Docs: `outputMarkdown` and `progress: 'verbose'` documented, check count (32), the
  `ai_bot_policy` bot classes, `links/broken` in the sample output, and the npm badge on the
  project page corrected. `rules.a11y.allow_decorative_images` is marked deprecated — it has
  had no effect since the switch to `a11y-rules`.

## [0.8.0] - 2026-09-28

### Added

- `color` option (`'auto'`, `'always'`, `'never'`) for the text report and progress output, so a
  piped build log can still get colour and Unicode symbols (#56).

### Changed

- **Structured data:** JSON-LD is evaluated by `web-checks` 0.4 (`structured_data`), shared with auditmysite.
  The rule tables follow Google's structured-data docs, so finding counts change.
- **Structured data:** no longer reported: Article/BlogPosting/NewsArticle `headline`, Organization/Person
  `name` and WebSite `name`/`url` as `structured-data/missing-property` (Google lists no required
  properties for these types).
- **Structured data:** now reported: missing required properties of Event, Recipe, VideoObject, JobPosting,
  SoftwareApplication, ProfilePage, ItemList and Product (`name` plus one of
  `offers`/`review`/`aggregateRating`) as `structured-data/missing-property`; BreadcrumbList with
  fewer than 2 items or without `item` on a non-last entry; `structured-data/invalid-structure`
  for a non-object root, a non-array `@graph` or an empty array/`@graph`.
- **Structured data:** severity changed: `structured-data/news-article-missing-publisher` High → Medium
  (recommended, not required); `structured-data/local-business-missing-address` Low → Medium
  (required by Google).
- **Structured data:** behaviour: empty values (`""`, `null`, `[]`, `{}`) count as missing; `@context` must be
  exactly `http(s)://schema.org` (also as array entry or `@vocab`) and is inherited into
  `@graph`; top-level arrays are expanded instead of reported as missing context; every `@type`
  entry is assessed, full IRIs included; `structured-data/duplicate-type` counts blocks, not
  repeats inside one block.
- Title and meta description length come from `web-checks` 0.3 and count **characters**, not
  bytes: before, every umlaut counted twice, so a 60-character German title could be reported as
  too long. Whitespace is collapsed as in the browser before counting.
- OpenGraph / Twitter Card presence, `twitter:card` values and the absolute-`og:image` rule come
  from `web-checks` (shared with auditmysite). `opengraph/image-missing` and
  `opengraph/twitter-card-missing` now also fire when the tag exists with empty `content`, like
  the other presence checks already did.
- robots.txt is evaluated by the shared `web-checks` crate instead of a local copy.
- `a11y-*` crates updated to 0.12.0. Accessibility finding texts now come in English from
  `a11y-rules`, and a duplicate `id` is only reported when an IDREF (e.g. `aria-describedby`,
  `for`) points to it, since WCAG 2.2 removed 4.1.1.
- `progress: 'verbose'` prints its per-check lines through runemark instead of raw stderr output.
- runemark updated from 0.1.1 to 0.9.0.

## [0.7.0] - 2026-09-23

### Breaking

- Accessibility and document rules come from `a11y-rules` (a11y-core), shared with auditmysite
  and LiveAudit. Rule ids changed (`images/alt-missing` instead of `a11y/img-alt`); old ids are
  still accepted in `severity` overrides and baseline files and translated with one warning per id.
- Findings carry two axes, `outcome` (`fail`, `review`, `pass`, `untested`) and `severity`
  (`low` … `critical`). The JSON report gained `rule_runs`, which lists rules static HTML cannot
  serve, such as contrast, as `capability_missing`.
- Intel macOS (`darwin-x64`) is no longer built or shipped.

## [0.6.0] - 2026-09-09

### Added

- `mode: 'fast' | 'full'` option. `'fast'` disables `rules.html_validation` regardless of the
  rest of the configuration.

### Fixed

- `links.known_routes` is honoured for cross-page fragment checks.

## [0.5.7] - 2026-09-09

### Added

- CSS architecture check: local and inline CSS per route with payload limits and median-based
  outlier detection (`css-architecture/route-payload`, `css-architecture/route-outlier`).

### Changed

- Tailwind source analysis handles `class:list`, ignores build and dependency directories and
  detects same-axis spacing conflicts.
- Runtime, TypeScript and JSON Schema defaults are aligned and covered by regression tests.
- Render blocking no longer recommends preloading every stylesheet.

## [0.5.6] - 2026-09-04

### Changed

- crates.io publishing moved to a manual maintainer step.

## [0.5.5] - 2026-09-03

### Fixed

- `density_per_1000_words` matches the documented TypeScript and schema value; invalid rule
  types fail early.
- Astro's client-island runtime style no longer produces HTML conformance findings.

## [0.5.4] - 2026-09-03

### Added

- Opt-in C2PA Content Credentials validation (`rules.c2pa`) with `require_trusted`.
- `links.known_routes` to exclude SSR and dynamic routes from broken-link checks.
- Configurable content style thresholds.

## [0.5.2] - 2026-07-29

### Fixed

- Content style text extraction.

## [0.5.0] - 2026-07-29

### Added

- Content style heuristics for recurring "reads like AI" writing patterns (`contentStyle`,
  `preset: 'editorial'`).

## [0.4.6] - 2026-06-23

### Added

- Astro 7 compatibility and end-to-end tests of the integration.

## [0.4.5] - 2026-06-01

### Added

- `progress: 'verbose'`, which prints each check as its own line with finding count and timing.

### Fixed

- The progress bar stays visible after the run.

## [0.4.4] - 2026-06-01

### Fixed

- The progress bar fills up to total/total.

## [0.4.3] - 2026-06-01

### Fixed

- The progress bar is clamped to the terminal width.

## [0.4.2] - 2026-06-01

### Added

- `debug` option with verbose diagnostics on stderr.

## [0.4.1] - 2026-06-01

### Added

- Live progress bar on stderr during the audit.

## [0.4.0] - 2026-06-01

### Added

- New check modules: meta-refresh redirects, client-side JS weight per route, content sync
  (collection items without a page) and HTML5 parse errors.
- Open Graph image existence, dimensions and file size; URL depth limit; robots.txt
  noindex/Disallow contradictions; hreflang target existence; alt-text quality heuristics;
  GDPR third-party transfers.

## [0.3.2] - 2026-05-26

### Fixed

- An empty `Disallow:` no longer counts as disallow-all (RFC 9309).
- Landmark false positives when header or footer sit inside a wrapper `div`.

## [0.3.0] - 2026-05-25

### Added

- Landmark, ARIA and image checks, AI visibility, UX heuristics, extended Open Graph and
  robots.txt checks.
- Go-live gate, several report formats in one run, SSR detection, Astro 7 support.

## [0.2.11] - 2026-05-11

### Added

- Top-issue summary for large result sets and Astro-specific remedies.

### Changed

- Files under `/_astro/` are exempt from hashed-filename checks.

## [0.2.10] - 2026-05-09

### Added

- `standard` preset.

## [0.2.9] - 2026-05-09

### Added

- Presets `seo`, `accessibility`, `performance` and `production`, `maxWarnings` and
  selector-based baselines.

## [0.2.7] - 2026-05-09

### Added

- Markdown and SARIF reports, baselines, source file hints and rule groups.

## [0.2.6] - 2026-03-06

### Added

- Crawl budget, i18n audit, privacy/security, render blocking and structured data graph checks.

## [0.2.5] - 2026-03-06

### Added

- Presets, benchmark output, fix suggestions and a JSON Schema for the options.

## [0.2.4] - 2026-03-05

### Added

- `SKIP_AUDIT` environment variable, canonical cluster detection, external link checking.

### Fixed

- Fragment check false positives with percent-encoded umlauts.

## [0.2.2] - 2026-03-05

### Added

- JSON-LD duplicate type check.

### Removed

- TOML configuration; options are passed as JSON by the integration.

## [0.2.0] - 2026-03-05

### Added

- Astro integration, page overview and skip-link check.

## [0.1.3] - 2026-02-25

### Changed

- Package renamed to `@casoon/astro-post-audit`.
