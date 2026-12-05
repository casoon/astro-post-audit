# Project Rules

## Distribution Model
- This tool is ONLY distributed as an Astro integration plugin
- End users configure it exclusively via `astro.config.mjs`
- The Rust binary is an internal implementation detail — it receives parameters from the Astro integration only
- `@casoon/astro-post-audit` is published to npm only by the `publish-npm` job in `release.yml` (trusted publishing via OIDC, with provenance, gated by the `npm` environment's required reviewer) when a `v*` tag is pushed — never with a stored npm token, from another workflow or by a manual `npm publish`
- The crate `astro-post-audit` is published to crates.io the same way, by the `publish-crates` job in `release.yml` (trusted publishing, `crates-io` environment) — never with a stored crates.io token or a manual `cargo publish`
- Do NOT propose, design, or implement standalone CLI features, flags, or workflows for end users
- No `npx astro-post-audit` usage, no extra CLI flags, no standalone config files
- Every new feature must be configurable through the Astro integration options in `astro.config.mjs`

## Scope Boundaries
- Contrast (WCAG 1.4.3) runs only through barrierlab's browser-free cascade (`style-cascade`) over the stylesheets in `dist/`, on by default via `rules.a11y.stylesheets` (off under `mode: "fast"`). Never guess a colour: a stylesheet that is not on disk, a background image or a gradient makes the result `untested` with an input note, not a pass. Do not add geometry or size heuristics here; those stay `capability_missing`.
