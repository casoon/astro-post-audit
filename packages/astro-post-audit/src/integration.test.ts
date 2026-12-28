import { describe, it } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import postAudit from "./integration.js";
import type { PostAuditOptions } from "./integration.js";
import type { execFileSync as ExecFileSync } from "node:child_process";

function makeLogger() {
  const info: string[] = [];
  const warn: string[] = [];
  const error: string[] = [];
  return {
    logger: {
      info: (msg: string) => info.push(msg),
      warn: (msg: string) => warn.push(msg),
      error: (msg: string) => error.push(msg),
    },
    info,
    warn,
    error,
  };
}

function makeExecMock(
  impl: (_file: string, args: string[], options?: unknown) => string,
): typeof ExecFileSync {
  return ((file: string, argsOrOptions?: unknown, options?: unknown) => {
    const args = Array.isArray(argsOrOptions) ? argsOrOptions : [];
    return impl(file, args as string[], options);
  }) as typeof ExecFileSync;
}

// ==========================================================================
// postAudit integration factory
// ==========================================================================

describe("postAudit", () => {
  it("publishes type-correct documented defaults in the JSON schema", () => {
    const schema = JSON.parse(
      readFileSync(new URL("../schema.json", import.meta.url), "utf-8"),
    ) as {
      properties: Record<string, { default?: unknown }>;
      definitions: {
        RulesConfig: {
          properties: Record<string, {
            default?: unknown;
            properties?: Record<string, { default?: unknown }>;
          }>;
        };
      };
    };
    const rules = schema.definitions.RulesConfig.properties;

    for (const section of ["ai_visibility", "c2pa", "content_style", "ux_heuristics"]) {
      assert.equal(rules[section].default, undefined);
    }
    assert.equal(schema.properties.strict.default, false);
    assert.equal(schema.properties.benchmark.default, false);
    assert.equal(schema.properties.pageOverview.default, false);
    assert.equal(schema.properties.disable.default, false);
    assert.equal(schema.properties.throwOnError.default, false);
    assert.equal(schema.properties.writeBaseline.default, false);
    assert.equal(rules.source_analysis.properties?.min_duplicate_occurrences.default, 3);
    assert.equal(rules.source_analysis.properties?.max_component_lines.default, 300);
    assert.equal(rules.source_analysis.properties?.max_component_props.default, 12);
    assert.equal(rules.source_analysis.properties?.max_component_slots.default, 6);
  });

  it("returns an AstroIntegration with correct name", () => {
    const integration = postAudit();
    assert.equal(integration.name, "astro-post-audit");
    assert.ok(integration.hooks);
  });

  it("accepts empty options", () => {
    const integration = postAudit({});
    assert.equal(integration.name, "astro-post-audit");
  });

  it("accepts all option types", () => {
    const options: PostAuditOptions = {
      strict: true,
      maxErrors: 5,
      pageOverview: false,
      output: "audit-report.json",
      disable: false,
      throwOnError: true,
      rules: {
        canonical: { require: true },
        css_architecture: {
          enabled: true,
          max_route_kb: 60,
          detect_route_outliers: true,
          outlier_factor: 2.5,
          min_outlier_kb: 25,
        },
      },
    };
    const integration = postAudit(options);
    assert.equal(integration.name, "astro-post-audit");
  });

  it("does not throw when only rules is set", () => {
    const execCalls: Array<{ args: string[] }> = [];
    const deps = {
      existsSync: () => true,
      readFileSync: () => "",
      execFileSync: makeExecMock((_file: string, args: string[]) => {
        execCalls.push({ args });
        if (args[0] === "--help") return "Usage: ... --config-stdin ...";
        return "";
      }),
    };
    const integration = postAudit(
      {
        rules: { canonical: { require: true } },
      },
      deps,
    );
    const hook = integration.hooks["astro:build:done"] as Function;
    const { logger, error } = makeLogger();
    assert.doesNotThrow(() =>
      hook({
        dir: new URL("file:///tmp/dist/"),
        logger,
      }),
    );
    assert.equal(error.length, 0);
    assert.ok(execCalls.some((c) => c.args[0] === "--help"));
    assert.ok(execCalls.some((c) => c.args.includes("--config-stdin")));
  });

  it("merges contentStyle with detailed content-style rules", () => {
    let auditConfig: Record<string, unknown> | undefined;
    const deps = {
      existsSync: () => true,
      readFileSync: () => "",
      execFileSync: makeExecMock((_file, args, execOptions) => {
        if (args[0] === "--help") return "Usage: ... --config-stdin ...";
        auditConfig = JSON.parse(
          (execOptions as { input: string }).input,
        ) as Record<string, unknown>;
        return "";
      }),
    };
    const integration = postAudit(
      {
        contentStyle: true,
        rules: {
          content_style: {
            content_selector: ".article-copy",
            extra_rules: [
              { id: "custom", type: "presence", pattern: "Leuchtturm" },
            ],
          },
        },
      },
      deps,
    );
    const hook = integration.hooks["astro:build:done"] as Function;

    hook({
      dir: new URL("file:///tmp/dist/"),
      logger: { info: () => {}, warn: () => {}, error: () => {} },
    });

    assert.deepEqual(auditConfig?.content_style, {
      content_selector: ".article-copy",
      extra_rules: [
        { id: "custom", type: "presence", pattern: "Leuchtturm" },
      ],
      enabled: true,
    });
  });

  it("rejects invalid content-style rule types from JavaScript config", () => {
    const integration = postAudit({
      rules: {
        content_style: {
          rules: [
            {
              id: "typoed-density",
              type: "density_per1000_words",
              pattern: "—",
              threshold: 12,
            },
          ],
        },
      } as unknown as PostAuditOptions["rules"],
    });
    const hook = integration.hooks["astro:build:done"] as Function;
    const { logger } = makeLogger();

    assert.throws(
      () => hook({ dir: new URL("file:///tmp/dist/"), logger }),
      /content_style\.rules\[0\]\.type.*density_per_1000_words.*density_per1000_words/,
    );
  });

  it("skips execution when disabled", () => {
    const integration = postAudit({ disable: true });
    const hook = integration.hooks["astro:build:done"] as Function;
    // Should return immediately without doing anything
    assert.doesNotThrow(() =>
      hook({
        dir: new URL("file:///tmp/dist/"),
        logger: {
          info: () => {},
          warn: () => {},
          error: () => {},
        },
      }),
    );
  });

  it("logs an error and skips when binary is outdated", () => {
    const execCalls: Array<{ args: string[] }> = [];
    const deps = {
      existsSync: () => true,
      readFileSync: () => "",
      execFileSync: makeExecMock((_file: string, args: string[]) => {
        execCalls.push({ args });
        if (args[0] === "--help") return "Usage: ... --config <CONFIG> ...";
        return "";
      }),
    };
    const integration = postAudit({}, deps);
    const hook = integration.hooks["astro:build:done"] as Function;
    const { logger, error } = makeLogger();

    hook({
      dir: new URL("file:///tmp/dist/"),
      logger,
    });

    assert.equal(execCalls.filter((c) => c.args[0] === "--help").length, 1);
    assert.equal(
      execCalls.filter((c) => c.args.includes("--config-stdin")).length,
      0,
    );
    assert.equal(error.length, 1);
    assert.match(error[0], /outdated/i);
  });

  it("throws on binary failures when build failure is enabled", () => {
    const deps = {
      existsSync: () => true,
      readFileSync: () => "",
      execFileSync: makeExecMock((_file: string, args: string[]) => {
        if (args[0] === "--help") return "Usage: ... --config-stdin ...";
        throw Object.assign(new Error("binary failed"), { status: 2 });
      }),
    };
    const integration = postAudit({ throwOnError: true }, deps);
    const hook = integration.hooks["astro:build:done"] as Function;
    const { logger } = makeLogger();

    assert.throws(
      () => hook({ dir: new URL("file:///tmp/dist/"), logger }),
      /exit code 2/i,
    );
  });

  it("only logs binary failures when build failure is disabled", () => {
    const deps = {
      existsSync: () => true,
      readFileSync: () => "",
      execFileSync: makeExecMock((_file: string, args: string[]) => {
        if (args[0] === "--help") return "Usage: ... --config-stdin ...";
        throw Object.assign(new Error("binary failed"), { status: 2 });
      }),
    };
    const integration = postAudit({ failOn: "never" }, deps);
    const hook = integration.hooks["astro:build:done"] as Function;
    const { logger, error } = makeLogger();

    assert.doesNotThrow(() =>
      hook({ dir: new URL("file:///tmp/dist/"), logger }),
    );
    assert.deepEqual(error, ["Audit failed with exit code 2"]);
  });

  it("lets failOn never override throwOnError", () => {
    const deps = {
      existsSync: () => true,
      readFileSync: () => "",
      execFileSync: makeExecMock((_file: string, args: string[]) => {
        if (args[0] === "--help") return "Usage: ... --config-stdin ...";
        throw Object.assign(new Error("findings"), { status: 1 });
      }),
    };
    const integration = postAudit(
      {
        site: "https://example.com",
        failOn: "never",
        throwOnError: true,
      },
      deps,
    );
    const hook = integration.hooks["astro:build:done"] as Function;
    const { logger, warn } = makeLogger();

    assert.doesNotThrow(() =>
      hook({ dir: new URL("file:///tmp/dist/"), logger }),
    );
    assert.deepEqual(warn, ["Audit found issues. See output above."]);
  });

  it("makes failOn warnings imply strict even when strict is false", () => {
    let auditConfig: Record<string, unknown> | undefined;
    const deps = {
      existsSync: () => true,
      readFileSync: () => "",
      execFileSync: makeExecMock((_file, args, execOptions) => {
        if (args[0] === "--help") return "Usage: ... --config-stdin ...";
        auditConfig = JSON.parse(
          (execOptions as { input: string }).input,
        ) as Record<string, unknown>;
        throw Object.assign(new Error("warnings"), { status: 1 });
      }),
    };
    const integration = postAudit(
      {
        site: "https://example.com",
        failOn: "warnings",
        strict: false,
      },
      deps,
    );
    const hook = integration.hooks["astro:build:done"] as Function;
    const { logger } = makeLogger();

    assert.throws(
      () => hook({ dir: new URL("file:///tmp/dist/"), logger }),
      /found issues/i,
    );
    assert.equal(auditConfig?.strict, true);
  });

  it("makes failOn errors switch off the strict mode of a preset", () => {
    // #145: preset production turns strict on; failOn errors must not fail on warnings.
    const configs: Record<string, unknown>[] = [];
    const deps = {
      existsSync: () => true,
      readFileSync: () => "",
      execFileSync: makeExecMock((_file, args, execOptions) => {
        if (args[0] === "--help") return "Usage: ... --config-stdin ...";
        configs.push(JSON.parse((execOptions as { input: string }).input) as Record<string, unknown>);
        return "";
      }),
    };
    for (const options of [
      { preset: "production", failOn: "errors" },
      { preset: "production", failOn: "errors", strict: true },
      { preset: "production" },
    ] as PostAuditOptions[]) {
      const hook = postAudit({ site: "https://example.com", ...options }, deps).hooks[
        "astro:build:done"
      ] as Function;
      hook({ dir: new URL("file:///tmp/dist/"), logger: makeLogger().logger });
    }
    assert.equal(configs[0].strict, false);
    assert.equal(configs[1].strict, true);
    assert.equal("strict" in configs[2], false);
  });

  it("audits Astro 7's client directory without reporting it missing", () => {
    // #144: Astro 7 passes dist/client/ as dir for server builds.
    const deps = {
      existsSync: (path: unknown) => !String(path).endsWith("/client/client"),
      readFileSync: () => "",
      execFileSync: makeExecMock((_file, args) => {
        if (args[0] === "--help") return "Usage: ... --config-stdin ...";
        return "";
      }),
    };
    const integration = postAudit({}, deps);
    (integration.hooks["astro:config:done"] as Function)({
      config: {
        site: new URL("https://example.com"),
        root: new URL("file:///tmp/site/"),
        build: { client: new URL("file:///tmp/site/dist/client/") },
      },
      buildOutput: "server",
    });
    const { logger, info } = makeLogger();
    (integration.hooks["astro:build:done"] as Function)({
      dir: new URL("file:///tmp/site/dist/client/"),
      logger,
    });
    assert.ok(info.includes("SSR/hybrid build detected: auditing static output in dist/client/"), info.join("\n"));
    assert.ok(!info.some((line) => line.includes("no dist/client/ found")));
  });

  it("expands groups.viz_alternatives and warn groups to current rule ids", () => {
    let auditConfig: Record<string, unknown> | undefined;
    const deps = {
      existsSync: () => true,
      readFileSync: () => "",
      execFileSync: makeExecMock((_file, args, execOptions) => {
        if (args[0] === "--help") return "Usage: ... --config-stdin ...";
        auditConfig = JSON.parse(
          (execOptions as { input: string }).input,
        ) as Record<string, unknown>;
        return "";
      }),
    };
    const integration = postAudit(
      {
        site: "https://example.com",
        groups: { viz_alternatives: true, a11y: "warn" },
      },
      deps,
    );
    const hook = integration.hooks["astro:build:done"] as Function;
    const { logger } = makeLogger();
    hook({ dir: new URL("file:///tmp/dist/"), logger });

    const a11y = auditConfig?.a11y as Record<string, unknown>;
    assert.equal(a11y.viz_alternatives, true);
    assert.equal(auditConfig?.severity, undefined);
    const severity = auditConfig?.group_severity as Record<string, string>;
    assert.equal(severity["images/alt-missing"], "warning");
    assert.equal(
      Object.keys(severity).some((id) => id.startsWith("a11y/")),
      false,
    );
  });

  it("makes maxWarnings enable build failure unless failOn is never", () => {
    const deps = {
      existsSync: () => true,
      readFileSync: () => "",
      execFileSync: makeExecMock((_file: string, args: string[]) => {
        if (args[0] === "--help") return "Usage: ... --config-stdin ...";
        throw Object.assign(new Error("warning threshold exceeded"), {
          status: 1,
        });
      }),
    };
    const integration = postAudit(
      { site: "https://example.com", maxWarnings: 0 },
      deps,
    );
    const hook = integration.hooks["astro:build:done"] as Function;
    const { logger } = makeLogger();

    assert.throws(
      () => hook({ dir: new URL("file:///tmp/dist/"), logger }),
      /found issues/i,
    );

    const neverIntegration = postAudit(
      {
        site: "https://example.com",
        maxWarnings: 0,
        failOn: "never",
      },
      deps,
    );
    const neverHook = neverIntegration.hooks[
      "astro:build:done"
    ] as Function;
    assert.doesNotThrow(() =>
      neverHook({ dir: new URL("file:///tmp/dist/"), logger }),
    );
  });

  /** Runs the build hook with `options` and returns the config sent to the binary. */
  function auditConfigFor(
    options: PostAuditOptions,
    readReport: () => string = () => "",
  ): { config: Record<string, unknown>; stdio: unknown; info: string[] } {
    let config: Record<string, unknown> = {};
    let stdio: unknown;
    const deps = {
      existsSync: () => true,
      readFileSync: readReport,
      execFileSync: makeExecMock((_file, args, execOptions) => {
        if (args[0] === "--help") return "Usage: ... --config-stdin ...";
        const opts = execOptions as { input: string; stdio: unknown };
        config = JSON.parse(opts.input) as Record<string, unknown>;
        stdio = opts.stdio;
        return "";
      }),
    };
    const integration = postAudit({ site: "https://example.com", ...options }, deps);
    const hook = integration.hooks["astro:build:done"] as Function;
    const { logger, info } = makeLogger();
    hook({ dir: new URL("file:///tmp/dist/"), logger });
    return { config, stdio, info };
  }

  it("lets uxHeuristics switch the check without dropping rules.ux_heuristics (#101)", () => {
    const rules = { ux_heuristics: { enabled: true, max_links_per_page: 20 } };
    assert.deepEqual(auditConfigFor({ rules, uxHeuristics: false }).config.ux_heuristics, {
      enabled: false,
      max_links_per_page: 20,
    });
    assert.deepEqual(auditConfigFor({ rules, uxHeuristics: true }).config.ux_heuristics, {
      enabled: true,
      max_links_per_page: 20,
    });
    assert.deepEqual(
      auditConfigFor({ rules, uxHeuristics: { minCtaPerPage: 2 } }).config.ux_heuristics,
      { enabled: true, max_links_per_page: 20, min_cta_per_page: 2 },
    );
  });

  it("passes the check modules of warn groups (#98)", () => {
    assert.deepEqual(
      auditConfigFor({ groups: { a11y: "warn", performance: true } }).config.warn_modules,
      ["a11y_core"],
    );
    assert.equal(auditConfigFor({ groups: { a11y: true } }).config.warn_modules, undefined);
  });

  it("lets the binary write the JSON report instead of capturing stdout (#96)", () => {
    const { config, stdio, info } = auditConfigFor(
      { reports: { json: "audit-report.json" } },
      () => JSON.stringify({ summary: { errors: 0, files_checked: 3 } }),
    );
    const reports = config.extra_reports as Array<{ format: string; path: string }>;
    assert.equal(reports.length, 1);
    assert.equal(reports[0].format, "json");
    assert.ok(reports[0].path.endsWith("audit-report.json"));
    assert.deepEqual(stdio, ["pipe", "ignore", "inherit"]);
    assert.ok(info.includes("Audit passed (3 files checked)."));
  });

  it("keeps the user's severity apart from the warn groups", () => {
    const { config } = auditConfigFor({
      groups: { a11y: "warn" },
      rules: { severity: { "a11y/img-alt": "off" } },
    });
    assert.deepEqual(config.severity, { "a11y/img-alt": "off" });
    assert.equal(
      (config.group_severity as Record<string, string>)["images/alt-missing"],
      "warning",
    );
  });

  it("prints the page overview and writes only its JSON report", () => {
    const { config, stdio, info } = auditConfigFor(
      { pageOverview: true, reports: { json: "overview.json", html: "overview.html" } },
      () => JSON.stringify({ pages: [], stats: { total_pages: 0 } }),
    );
    assert.equal(config.format, undefined);
    assert.deepEqual(stdio, ["pipe", "inherit", "inherit"]);
    assert.deepEqual(
      (config.extra_reports as { format: string }[]).map((r) => r.format),
      ["json"],
    );
    assert.equal(info.includes("All checks passed!"), false);
  });

  it("uses rules.site.base_url unless the site option is set", () => {
    const rules = { site: { base_url: "https://rules.example" } };
    const site = (options: PostAuditOptions) =>
      (auditConfigFor(options).config.site as { base_url: string }).base_url;
    assert.equal(site({ site: undefined, rules }), "https://rules.example");
    assert.equal(site({ site: "https://option.example", rules }), "https://option.example");
  });

  it("passes Astro's base to the binary (#97)", () => {
    let config: Record<string, unknown> = {};
    const deps = {
      existsSync: () => true,
      readFileSync: () => "",
      execFileSync: makeExecMock((_file, args, execOptions) => {
        if (args[0] === "--help") return "Usage: ... --config-stdin ...";
        config = JSON.parse((execOptions as { input: string }).input) as Record<string, unknown>;
        return "";
      }),
    };
    const integration = postAudit({}, deps);
    const configDone = integration.hooks["astro:config:done"] as Function;
    configDone({
      config: { site: new URL("https://example.com"), base: "/site/", redirects: { "/old": { status: 301, destination: "/new" }, "/ext": "https://example.org", "/[id]": "/item/[id]" }, root: new URL("file:///tmp/") },
      buildOutput: "static",
    });
    const hook = integration.hooks["astro:build:done"] as Function;
    hook({ dir: new URL("file:///tmp/dist/"), logger: makeLogger().logger });
    assert.deepEqual(config.site, { base_url: "https://example.com/", base_path: "/site", redirects: { "/site/old": "/new", "/site/ext": "https://example.org" } });
  });
});
