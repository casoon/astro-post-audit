import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";
const defaultDeps = {
    execFileSync,
    existsSync,
    readFileSync,
};
function resolveBinaryPath(exists) {
    const binDir = join(dirname(fileURLToPath(import.meta.url)), "..", "bin");
    const binaryName = process.platform === "win32" ? "astro-post-audit.exe" : "astro-post-audit";
    const binaryPath = join(binDir, binaryName);
    return exists(binaryPath) ? binaryPath : null;
}
function supportsConfigStdin(binaryPath, run) {
    try {
        const help = run(binaryPath, ["--help"], {
            stdio: ["ignore", "pipe", "ignore"],
            encoding: "utf-8",
        });
        return typeof help === "string" && help.includes("--config-stdin");
    }
    catch {
        return false;
    }
}
function logJsonSummary(json, logger) {
    try {
        const report = JSON.parse(json);
        const s = report.summary;
        if (!s)
            return;
        const parts = [];
        if (s.errors)
            parts.push(`${s.errors} error${s.errors === 1 ? "" : "s"}`);
        if (s.warnings)
            parts.push(`${s.warnings} warning${s.warnings === 1 ? "" : "s"}`);
        if (s.info)
            parts.push(`${s.info} info`);
        const filesMsg = s.files_checked !== undefined ? ` (${s.files_checked} files checked)` : "";
        if (parts.length === 0) {
            logger.info(`Audit passed${filesMsg}.`);
        }
        else {
            logger.warn(`Audit: ${parts.join(", ")}${filesMsg}.`);
        }
    }
    catch {
        // non-JSON output, skip summary
    }
}
const GROUP_DEFS = {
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
function deepMerge(base, override) {
    const result = { ...base };
    for (const [key, val] of Object.entries(override)) {
        if (val !== null &&
            typeof val === "object" &&
            !Array.isArray(val) &&
            typeof result[key] === "object" &&
            result[key] !== null) {
            result[key] = deepMerge(result[key], val);
        }
        else {
            result[key] = val;
        }
    }
    return result;
}
function expandGroups(groups, userRules) {
    let accumulated = {};
    for (const [name, value] of Object.entries(groups)) {
        if (!value)
            continue;
        accumulated = deepMerge(accumulated, GROUP_DEFS[name].rules);
    }
    return deepMerge(accumulated, userRules);
}
/** Rule ids of the groups set to 'warn', as severity overrides. */
function warnSeverity(groups) {
    return Object.fromEntries(warnGroups(groups)
        .flatMap((name) => GROUP_DEFS[name].ruleIds)
        .map((id) => [id, "warning"]));
}
/** Check modules of the groups set to 'warn' (see GROUP_DEFS). */
function warnModules(groups) {
    return warnGroups(groups).flatMap((name) => GROUP_DEFS[name].modules);
}
function warnGroups(groups) {
    return Object.keys(groups).filter((name) => groups[name] === "warn");
}
const STYLE_RULE_TYPES = [
    "density_per_1000_words",
    "presence",
    "sentence_length_uniformity",
];
function validateStyleRuleTypes(rules) {
    const contentStyle = rules.content_style;
    if (!contentStyle)
        return;
    for (const key of ["rules", "extra_rules"]) {
        const configuredRules = contentStyle[key];
        if (!configuredRules)
            continue;
        configuredRules.forEach((rule, index) => {
            if (!STYLE_RULE_TYPES.includes(rule.type)) {
                throw new Error(`astro-post-audit: rules.content_style.${key}[${index}].type must be one of ${STYLE_RULE_TYPES.map((type) => `"${type}"`).join(", ")}; received "${String(rule.type)}".`);
            }
        });
    }
}
export default function postAudit(options = {}, deps = defaultDeps) {
    let siteUrl;
    let rootDir;
    let astroTrailingSlash;
    let astroRedirects = {};
    let astroBase;
    let astroOutput;
    let astroClientDir;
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
                astroRedirects = Object.fromEntries(Object.entries(config.redirects ?? {})
                    .filter(([route]) => !route.includes("["))
                    .map(([route, redirect]) => {
                    const dest = typeof redirect === "string" ? redirect : redirect.destination;
                    // Astro prefixes the source with `base`, but emits the destination as written.
                    return [prefix + route, dest];
                }));
                // buildOutput (Astro v7+) is resolved after adapter overrides; fall back
                // to config.output for Astro v5/v6 where buildOutput is not provided.
                astroOutput = buildOutput ?? config.output;
                // Astro 7 passes this directory as `dir` to astro:build:done for server builds.
                astroClientDir = config.build?.client ? fileURLToPath(config.build.client) : undefined;
            },
            "astro:build:done": ({ dir, logger }) => {
                if (options.disable ||
                    process.env.SKIP_AUDIT === "1" ||
                    process.env.SKIP_AUDIT === "true") {
                    if (process.env.SKIP_AUDIT) {
                        logger.info("Audit skipped (SKIP_AUDIT is set).");
                    }
                    return;
                }
                const shouldFail = options.failOn !== undefined
                    ? options.failOn !== "never"
                    : options.throwOnError === true || options.maxWarnings != null;
                const resolvedRules = options.groups
                    ? expandGroups(options.groups, options.rules ?? {})
                    : (options.rules ?? {});
                // Plain astro.config.mjs files do not get TypeScript enum checking.
                // Reject typoed rule types before they can turn a configured check into a no-op.
                validateStyleRuleTypes(resolvedRules);
                // Validate that rules is a non-empty object if provided
                if (options.rules &&
                    typeof options.rules === "object" &&
                    Object.keys(options.rules).length === 0) {
                    logger.warn('astro-post-audit: "rules" is an empty object — using default config.');
                }
                // Warn: `site` missing but canonical/sitemap checks active
                const effectiveSite = options.site ?? resolvedRules.site?.base_url ?? siteUrl;
                if (!effectiveSite) {
                    const canonicalActive = resolvedRules.canonical?.require !== false;
                    const sitemapActive = resolvedRules.sitemap?.canonical_must_be_in_sitemap !== false;
                    if (canonicalActive || sitemapActive) {
                        logger.warn("`site` is not set in astro.config.mjs. Canonical and sitemap URL checks will be limited — set `site` to enable full URL verification.");
                    }
                }
                const binaryPath = resolveBinaryPath(deps.existsSync);
                if (!binaryPath) {
                    const msg = 'astro-post-audit binary not found. Run "npm rebuild @casoon/astro-post-audit".';
                    if (shouldFail)
                        throw new Error(msg);
                    logger.warn(msg);
                    return;
                }
                if (!supportsConfigStdin(binaryPath, deps.execFileSync)) {
                    const msg = 'astro-post-audit binary is outdated and does not support --config-stdin. Run "npm rebuild @casoon/astro-post-audit".';
                    if (shouldFail)
                        throw new Error(msg);
                    logger.error(msg);
                    return;
                }
                let distPath = fileURLToPath(dir);
                // For SSR/hybrid builds, static HTML lives under dist/client/ (adapter convention).
                // Astro 7 already passes that directory as `dir`; Astro 5/6 pass dist/ (#144).
                if (astroOutput === "server" || astroOutput === "hybrid") {
                    const clientPath = join(distPath, "client");
                    if (astroClientDir && resolve(distPath) === resolve(astroClientDir)) {
                        logger.info(`SSR/hybrid build detected: auditing static output in ${rootDir ? relative(rootDir, distPath) : distPath}/`);
                    }
                    else if (deps.existsSync(clientPath)) {
                        distPath = clientPath;
                        logger.info("SSR/hybrid build detected: auditing static output in dist/client/");
                    }
                    else {
                        logger.info("SSR/hybrid build detected: no dist/client/ found, auditing dist/ directly.");
                    }
                }
                const args = [distPath, "--config-stdin"];
                // Info: sitemap checks active but no sitemap.xml in dist
                const sitemapChecksActive = resolvedRules.sitemap?.canonical_must_be_in_sitemap !== false ||
                    resolvedRules.sitemap?.entries_must_exist_in_dist !== false;
                if (sitemapChecksActive &&
                    !deps.existsSync(join(distPath, "sitemap.xml")) &&
                    !deps.existsSync(join(distPath, "sitemap-index.xml"))) {
                    logger.info("No sitemap.xml found in dist/. Sitemap checks are limited. Add @astrojs/sitemap or @casoon/astro-sitemap to generate a sitemap.");
                }
                // Build the full JSON config for the Rust binary
                const site = effectiveSite;
                const stdinConfig = {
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
                    if (modules.length > 0)
                        stdinConfig.warn_modules = modules;
                    // Kept apart from `severity`, so that entries of the user always go first.
                    const severity = warnSeverity(options.groups);
                    if (Object.keys(severity).length > 0)
                        stdinConfig.group_severity = severity;
                }
                // The binary only caches when it gets a path; it is unused unless html_validation runs.
                if (rootDir && resolvedRules.html_validation?.cache !== false) {
                    stdinConfig.html_validation = {
                        ...(stdinConfig.html_validation ?? {}),
                        cache_path: resolve(rootDir, "node_modules/.cache/astro-post-audit/html-validation.json"),
                    };
                }
                if (options.preset)
                    stdinConfig.preset = options.preset;
                if (options.mode)
                    stdinConfig.mode = options.mode;
                // Auto-bridge trailingSlash from Astro config if not explicitly set in rules
                if (astroTrailingSlash &&
                    !options.rules?.url_normalization?.trailing_slash) {
                    stdinConfig.url_normalization = {
                        ...(stdinConfig.url_normalization ??
                            {}),
                        trailing_slash: astroTrailingSlash,
                    };
                }
                if (options.failOn === "warnings") {
                    stdinConfig.strict = true;
                }
                else if (options.failOn === "errors") {
                    // The production and strict presets switch strict mode on; an explicit failOn
                    // decides what fails the build, so only `strict: true` keeps it (#145).
                    stdinConfig.strict = options.strict ?? false;
                }
                else if (options.strict !== undefined) {
                    stdinConfig.strict = options.strict;
                }
                if (options.benchmark !== undefined)
                    stdinConfig.benchmark = options.benchmark;
                if (options.progress === 'verbose') {
                    stdinConfig.progress_verbose = true;
                }
                else if (options.progress !== undefined) {
                    stdinConfig.progress = options.progress;
                }
                if (options.color)
                    stdinConfig.color = options.color;
                if (options.debug !== undefined)
                    stdinConfig.debug = options.debug;
                if (options.maxWarnings != null)
                    stdinConfig.max_warnings = options.maxWarnings;
                if (options.baseline)
                    stdinConfig.baseline = resolve(rootDir ?? process.cwd(), options.baseline);
                if (options.writeBaseline)
                    stdinConfig.write_baseline = true;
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
                if (options.pageOverview !== undefined)
                    stdinConfig.page_overview = options.pageOverview;
                if (options.aiVisibility !== undefined) {
                    stdinConfig.ai_visibility = {
                        ...(stdinConfig.ai_visibility ?? {}),
                        enabled: options.aiVisibility === true,
                    };
                }
                if (options.uxHeuristics !== undefined) {
                    // Like aiVisibility: the shorthand switches the check, thresholds given here
                    // override `rules.ux_heuristics`, everything else from there is kept.
                    const ux = options.uxHeuristics;
                    stdinConfig.ux_heuristics = {
                        ...(stdinConfig.ux_heuristics ?? {}),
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
                        ...(stdinConfig.content_style ?? {}),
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
                if (captured)
                    stdinConfig.format = "json";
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
                const extraReports = [];
                if (outputMarkdownPath)
                    extraReports.push({ format: "markdown", path: outputMarkdownPath });
                if (outputSarifPath)
                    extraReports.push({ format: "sarif", path: outputSarifPath });
                if (outputHtmlPath)
                    extraReports.push({ format: "html", path: outputHtmlPath });
                if (overview && extraReports.length > 0) {
                    logger.warn("pageOverview writes only the JSON report; the other reports are skipped.");
                    extraReports.length = 0;
                }
                // The binary writes the JSON report itself: a large report would overflow the
                // capture buffer of execFileSync (ENOBUFS).
                const binaryReports = outputPath
                    ? [...extraReports, { format: "json", path: outputPath }]
                    : extraReports;
                if (binaryReports.length > 0)
                    stdinConfig.extra_reports = binaryReports;
                const stdinInput = JSON.stringify(stdinConfig);
                logger.info("Running post-build audit...");
                const logJsonReport = () => {
                    if (!outputPath)
                        return;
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
                    if (!overview)
                        logger.info("All checks passed!");
                }
                catch (err) {
                    const exitCode = err && typeof err === "object" && "status" in err
                        ? err.status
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
                            throw new Error("astro-post-audit found issues. See output above.");
                        }
                        logger.warn("Audit found issues. See output above.");
                    }
                    else {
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
