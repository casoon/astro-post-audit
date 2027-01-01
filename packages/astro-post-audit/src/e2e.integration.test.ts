import { describe, it } from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import {
  existsSync,
  mkdtempSync,
  mkdirSync,
  readFileSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
const here = dirname(fileURLToPath(import.meta.url));
const packageRoot = dirname(here);
const packageNodeModules = join(packageRoot, "node_modules");
const astroCli = join(packageNodeModules, "astro", "bin", "astro.mjs");
const integrationUrl = pathToFileURL(join(here, "integration.js")).href;

function writeProject(
  root: string,
  pageContent: string,
  optionsLiteral: string,
  astroOptions = "",
): void {
  mkdirSync(join(root, "src", "pages"), { recursive: true });
  symlinkSync(packageNodeModules, join(root, "node_modules"), "junction");
  writeFileSync(
    join(root, "astro.config.mjs"),
    `import { defineConfig } from "astro/config";
import postAudit from "${integrationUrl}";

export default defineConfig({
  site: "https://example.com",
  integrations: [postAudit(${optionsLiteral})],
  ${astroOptions}
});`,
  );
  writeFileSync(join(root, "src", "pages", "index.astro"), pageContent);
}

function runAstroBuild(
  cwd: string,
  envOverrides: Record<string, string> = {},
): { ok: boolean; output: string } {
  try {
    const out = execFileSync(process.execPath, [astroCli, "build"], {
      cwd,
      stdio: ["ignore", "pipe", "pipe"],
      encoding: "utf-8",
      env: { ...process.env, NO_COLOR: "1", ...envOverrides },
    });
    return { ok: true, output: out };
  } catch (err: unknown) {
    const stdout =
      err && typeof err === "object" && "stdout" in err
        ? String((err as { stdout: string | Buffer }).stdout ?? "")
        : "";
    const stderr =
      err && typeof err === "object" && "stderr" in err
        ? String((err as { stderr: string | Buffer }).stderr ?? "")
        : "";
    return { ok: false, output: `${stdout}\n${stderr}` };
  }
}

/** A page without findings of its own around `body`. */
function page(title: string, path: string, body: string): string {
  return `<html lang="en">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <title>${title}</title>
    <link rel="canonical" href="https://example.com${path}" />
  </head>
  <body><main><h1>${title}</h1>${body}</main></body>
</html>`;
}

describe("postAudit e2e", () => {
  for (const [name, astroOptions, base, about] of [
    ["the default format", "", "", "/%C3%BCber-uns/"],
    ["a base path", 'base: "/docs",', "/docs", "/docs/%C3%BCber-uns/"],
    ["build.format file", 'build: { format: "file" },', "", "/%C3%BCber-uns.html"],
  ]) {
    it(`accepts redirects and non-ASCII URLs with ${name}`, () => {
      const root = mkdtempSync(join(tmpdir(), "astro-post-audit-urls-"));
      writeProject(
        root,
        page("Home", `${base}/`, `<a href="${base}/über-uns">About us</a><a href="${base}/old">Old page</a>`),
        "{ throwOnError: true, reports: { json: 'report.json' } }",
        `${astroOptions} redirects: { "/old": "${base}/über-uns" },`,
      );
      writeFileSync(
        join(root, "src", "pages", "über-uns.astro"),
        page("About us", about, `<a href="${base}/">Home page</a>`),
      );

      const result = runAstroBuild(root);
      assert.equal(result.ok, true, result.output);
      const report = JSON.parse(readFileSync(join(root, "report.json"), "utf-8"));
      const ids = report.findings.map((f: { rule_id: string }) => f.rule_id);
      for (const id of ["links/broken", "canonical/target-missing"]) {
        assert.equal(ids.includes(id), false, JSON.stringify(report.findings, null, 1));
      }
    });
  }

  it("follows a _redirects file from public/", () => {
    const root = mkdtempSync(join(tmpdir(), "astro-post-audit-redirects-file-"));
    writeProject(
      root,
      page("Home", "/", '<a href="/old">Moved page</a><a href="/lost">Lost page</a>'),
      "{ reports: { json: 'report.json' } }",
    );
    writeFileSync(join(root, "src", "pages", "new.astro"), page("New", "/new/", '<a href="/">Home page</a>'));
    mkdirSync(join(root, "public"), { recursive: true });
    writeFileSync(join(root, "public", "_redirects"), "/old /new/ 301\n/lost /gone/ 301\n");

    const result = runAstroBuild(root);
    const report = JSON.parse(readFileSync(join(root, "report.json"), "utf-8"));
    const broken = report.findings.filter((f: { rule_id: string }) => f.rule_id === "links/broken");
    assert.equal(broken.length, 1, result.output);
    assert.match(broken[0].message, /'\/gone\/'/);
  });

  it("finds a transition:name used twice", () => {
    const root = mkdtempSync(join(tmpdir(), "astro-post-audit-transitions-"));
    writeProject(
      root,
      page(
        "Home",
        "/",
        '<p transition:name="hero">One</p><p transition:name="hero">Two</p><p transition:name="other">Three</p>',
      ),
      "{ rules: { view_transitions: { enabled: true } }, reports: { json: 'report.json' } }",
    );

    const result = runAstroBuild(root);
    assert.equal(result.ok, true, result.output);
    const report = JSON.parse(readFileSync(join(root, "report.json"), "utf-8"));
    const duplicates = report.findings.filter(
      (f: { rule_id: string }) => f.rule_id === "view-transitions/duplicate-name",
    );
    assert.equal(duplicates.length, 1, JSON.stringify(report.findings, null, 1));
    assert.match(duplicates[0].message, /'hero'/);
  });

  it("passes on a valid Astro build fixture", () => {
    const root = mkdtempSync(join(tmpdir(), "astro-post-audit-good-"));
    writeProject(
      root,
      `---
const title = "Home";
---
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <title>{title}</title>
    <link rel="canonical" href="https://example.com/" />
  </head>
  <body>
    <main>
      <h1>Home</h1>
      <a href="/">Home</a>
    </main>
  </body>
</html>`,
      "{ throwOnError: true }",
    );

    const result = runAstroBuild(root);
    assert.equal(result.ok, true, result.output);
  });

  it("fails build on invalid fixture when throwOnError is enabled", () => {
    const root = mkdtempSync(join(tmpdir(), "astro-post-audit-bad-"));
    writeProject(
      root,
      `---
const title = "";
---
<html>
  <head>
    <meta charset="utf-8" />
    <title>{title}</title>
  </head>
  <body>
    <h1></h1>
    <img src="/x.png" />
  </body>
</html>`,
      "{ throwOnError: true }",
    );

    const result = runAstroBuild(root);
    assert.equal(result.ok, false, "build should fail for invalid fixture");
    assert.match(result.output, /astro-post-audit found issues/i);
  });

  it("writes JSON report when output option is set", () => {
    const root = mkdtempSync(join(tmpdir(), "astro-post-audit-output-"));
    writeProject(
      root,
      `---
const title = "";
---
<html>
  <head>
    <meta charset="utf-8" />
    <title>{title}</title>
  </head>
  <body><h1>Home</h1></body>
</html>`,
      "{ throwOnError: false, output: 'audit-report.json' }",
    );

    const result = runAstroBuild(root);
    assert.equal(result.ok, true, result.output);
    const reportPath = join(root, "audit-report.json");
    assert.equal(existsSync(reportPath), true, "report should exist");
    const report = JSON.parse(readFileSync(reportPath, "utf-8"));
    assert.ok(report.summary);
    assert.ok(Array.isArray(report.findings));
  });

  it("fails on warnings when strict is enabled", () => {
    const root = mkdtempSync(join(tmpdir(), "astro-post-audit-strict-"));
    writeProject(
      root,
      `---
const title = "This title is intentionally much longer than sixty characters to trigger warning";
---
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <title>{title}</title>
    <link rel="canonical" href="https://example.com/" />
  </head>
  <body><h1>Home</h1></body>
</html>`,
      "{ throwOnError: true, strict: true }",
    );

    const result = runAstroBuild(root);
    assert.equal(result.ok, false, "strict mode should fail on warning");
    assert.match(result.output, /found issues/i);
  });

  it("skips audit when SKIP_AUDIT=1", () => {
    const root = mkdtempSync(join(tmpdir(), "astro-post-audit-skip-"));
    writeProject(
      root,
      `---
const title = "";
---
<html>
  <head>
    <title>{title}</title>
  </head>
  <body><img src="/x.png" /></body>
</html>`,
      "{ throwOnError: true }",
    );

    const result = runAstroBuild(root, { SKIP_AUDIT: "1" });
    assert.equal(result.ok, true, result.output);
    assert.match(result.output, /Audit skipped/i);
  });
});
