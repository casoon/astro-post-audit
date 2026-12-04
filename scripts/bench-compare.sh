#!/usr/bin/env bash
# Compare astro-post-audit with standalone tools on a generated static site (#121).
#
# Maintainer script, run locally before a release. Not part of CI.
#
# Requirements: hyperfine, jq, cargo. Optional comparison tools (skipped when
# not found on PATH): lychee, htmltest, linkinator, html-validate. Extra tool
# directories (e.g. an npm prefix's node_modules/.bin) can be prepended with
# BENCH_PATH.
#
# Environment:
#   BENCH_PAGES   number of generated pages            (default 500)
#   BENCH_RUNS    hyperfine runs per command           (default 50)
#   BENCH_WARMUP  hyperfine warmup runs per command    (default 5)
#   BENCH_DIR     work directory (corpus and results)  (default: mktemp)
#   BENCH_PATH    directories prepended to PATH
#
# Method: every command is measured in two consecutive hyperfine rounds
# (--warmup/--runs/--ignore-failure, JSON export). The medians of both rounds
# must agree within 10 %; otherwise the row is marked "unstable". `uptime` is
# printed before every round: a busy machine invalidates the run.
set -euo pipefail

PAGES=${BENCH_PAGES:-500}
RUNS=${BENCH_RUNS:-50}
WARMUP=${BENCH_WARMUP:-5}
ROOT=$(cd "$(dirname "$0")/.." && pwd)
WORK=${BENCH_DIR:-$(mktemp -d "${TMPDIR:-/tmp}/aap-bench.XXXXXX")}
DIST="$WORK/dist"
RES="$WORK/results"
SITE="https://example.com"
if [ -n "${BENCH_PATH:-}" ]; then PATH="$BENCH_PATH:$PATH"; fi

need() { command -v "$1" >/dev/null 2>&1 || { echo "error: $1 not found" >&2; exit 1; }; }
have() { command -v "$1" >/dev/null 2>&1; }
need hyperfine
need jq
need cargo

rm -rf "$DIST" "$RES"
mkdir -p "$WORK" "$RES"
set -f # commands below are word-split; their patterns must not glob

# ---------------------------------------------------------------------------
# Corpus: deterministic static site with four planted defects
# ---------------------------------------------------------------------------
# Defect pages (one defect each, everything else identical to normal pages):
#   defect-broken-link       links to /does-not-exist/
#   defect-missing-alt       <img> without alt
#   defect-duplicate-id      two elements with id="dup"
#   defect-missing-canonical no <link rel="canonical">
DEFECTS="broken-link missing-alt duplicate-id missing-canonical"
IMAGES=20

page() { # slug title body-extra canonical(yes|no) img-alt(yes|no) page-number
  local slug=$1 title=$2 extra=$3 canon=$4 alt=$5 n=$6
  local prev=$(( (n + PAGES - 2) % PAGES + 1 )) next=$(( n % PAGES + 1 )) far=$(( (n * 7) % PAGES + 1 ))
  local img=$(( n % IMAGES + 1 ))
  local alt_attr=" alt=\"Diagram $img\""
  [ "$alt" = no ] && alt_attr=""
  local canon_tag="<link rel=\"canonical\" href=\"$SITE/$slug/\">"
  [ "$canon" = no ] && canon_tag=""
  mkdir -p "$DIST/$slug"
  cat > "$DIST/$slug/index.html" <<EOF
<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>$title | Bench site</title>
<meta name="description" content="$title of the generated benchmark site: internal links, images and plain text content for tool comparison.">
$canon_tag
</head>
<body>
<a href="#main">Skip to content</a>
<header><nav aria-label="Main"><a href="/">Home</a> <a href="/$slug/" aria-current="page">$title</a> <a href="/page-$prev/">Page $prev</a> <a href="/page-$next/">Page $next</a> <a href="/page-$far/">Page $far</a></nav></header>
<main id="main">
<h1>$title</h1>
<p>This page belongs to a generated site that is used to compare build audit tools. It contains a few paragraphs, links to other pages and one image.</p>
<img src="/images/img-$img.svg"$alt_attr width="320" height="180">
<h2>Details for $title</h2>
<p>Paragraph text for $title. The content is static and deterministic, so every run sees the same input.</p>
$extra
</main>
<footer><p>Benchmark corpus</p></footer>
</body>
</html>
EOF
}

generate() {
  mkdir -p "$DIST/images"
  local i
  for i in $(seq 1 $IMAGES); do
    printf '<svg xmlns="http://www.w3.org/2000/svg" width="320" height="180"><rect width="320" height="180" fill="#%02x%02x%02x"/></svg>\n' \
      $(( i * 11 % 256 )) $(( i * 37 % 256 )) $(( i * 73 % 256 )) > "$DIST/images/img-$i.svg"
  done
  local nav="" sitemap=""
  for i in $(seq 1 "$PAGES"); do
    page "page-$i" "Page $i" "" yes yes "$i"
    nav+="<li><a href=\"/page-$i/\">Page $i</a></li>"
    sitemap+="<url><loc>$SITE/page-$i/</loc></url>"
  done
  page defect-broken-link "Broken link" '<p><a href="/does-not-exist/">Archived article</a></p>' yes yes 1
  page defect-missing-alt "Missing alt" "" yes no 2
  page defect-duplicate-id "Duplicate id" '<p id="dup">First</p><p id="dup">Second</p>' yes yes 3
  page defect-missing-canonical "Missing canonical" "" no yes 4
  for d in $DEFECTS; do
    nav+="<li><a href=\"/defect-$d/\">Defect $d</a></li>"
    sitemap+="<url><loc>$SITE/defect-$d/</loc></url>"
  done
  cat > "$DIST/index.html" <<EOF
<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Home | Bench site</title>
<meta name="description" content="Index of the generated benchmark site with links to every page, used to compare build audit tools.">
<link rel="canonical" href="$SITE/">
</head>
<body>
<a href="#main">Skip to content</a>
<header><nav aria-label="Main"><a href="/" aria-current="page">Home</a></nav></header>
<main id="main">
<h1>Bench site</h1>
<ul>$nav</ul>
</main>
<footer><p>Benchmark corpus</p></footer>
</body>
</html>
EOF
  cat > "$DIST/404.html" <<EOF
<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Not found | Bench site</title>
<meta name="robots" content="noindex">
</head>
<body>
<a href="#main">Skip to content</a>
<header><nav aria-label="Main"><a href="/">Home</a></nav></header>
<main id="main">
<h1>Page not found</h1>
<p>The page you requested does not exist on this site. It may have been moved or removed, or the address contains a typo. The start page lists every page of the generated benchmark site.</p>
<p><a href="/">Back to the start page</a></p>
</main>
<footer><p>Benchmark corpus</p></footer>
</body>
</html>
EOF
  printf '<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9"><url><loc>%s/</loc></url>%s</urlset>\n' "$SITE" "$sitemap" > "$DIST/sitemap.xml"
  printf 'User-agent: *\nAllow: /\nSitemap: %s/sitemap.xml\n' "$SITE" > "$DIST/robots.txt"
}

# ---------------------------------------------------------------------------
# Tools and their configurations
# ---------------------------------------------------------------------------
echo "Building astro-post-audit (release)…"
(cd "$ROOT" && cargo build --release -q -p astro-post-audit)
BIN="$(cd "$ROOT" && cargo metadata --format-version 1 --no-deps | jq -r .target_directory)/release/astro-post-audit"

generate
html_count=$(find "$DIST" -name '*.html' | wc -l | tr -d ' ')

# astro-post-audit gets its config as JSON on stdin, as the Astro integration
# sends it (`<dist> --config-stdin`). No html_validation cache_path: the
# integration's cache would turn repeated runs into cache hits.
printf '{"site":{"base_url":"%s"},"mode":"fast","format":"json"}' "$SITE" > "$WORK/aap-fast.json"
printf '{"site":{"base_url":"%s"},"mode":"full","format":"json"}' "$SITE" > "$WORK/aap-full.json"

cat > "$WORK/htmltest.yml" <<EOF
DirectoryPath: "$DIST"
CheckExternal: false
OutputDir: "$WORK/htmltest-out"
EOF

# html-validate: standards-compliance preset plus the img-alt rule.
cat > "$WORK/htmlvalidate.json" <<'EOF'
{ "extends": ["html-validate:standard"], "rules": { "wcag/h37": "error" } }
EOF

# name|command|stdin-file|output format for detection
TOOLS=()
TOOLS+=("astro-post-audit fast|$BIN $DIST --config-stdin|$WORK/aap-fast.json")
TOOLS+=("astro-post-audit full|$BIN $DIST --config-stdin|$WORK/aap-full.json")
SKIPPED=()
if have lychee; then
  TOOLS+=("lychee|lychee --offline --no-progress --root-dir $DIST --index-files index.html --format json $DIST|")
else SKIPPED+=("lychee (not installed)"); fi
if have htmltest; then
  TOOLS+=("htmltest|htmltest --conf $WORK/htmltest.yml|")
else SKIPPED+=("htmltest (not installed)"); fi
if have linkinator; then
  # Serves dist/ on localhost and crawls it from index.html; every other host is
  # skipped (offline).
  TOOLS+=("linkinator|linkinator $DIST --recurse --format json --skip ^https?://(?!localhost)(?!127\.0\.0\.1)|")
else SKIPPED+=("linkinator (not installed)"); fi
if have html-validate; then
  TOOLS+=("html-validate|html-validate --config $WORK/htmlvalidate.json --formatter json $DIST|")
else SKIPPED+=("html-validate (not installed)"); fi
SKIPPED+=("Nu validator (vnu.jar needs a Java runtime; not measured)")

slug() { echo "$1" | tr ' ' '-'; }

version_of() {
  case "$1" in
    astro-post-audit*) "$BIN" --version ;;
    lychee) lychee --version ;;
    htmltest) htmltest --version ;;
    linkinator) echo "linkinator $(linkinator --version)" ;;
    html-validate) html-validate --version ;;
  esac
}

# ---------------------------------------------------------------------------
# Detection run: one run per tool, findings normalised to "rule<TAB>file<TAB>detail"
# ---------------------------------------------------------------------------
normalise() { # name raw-file
  case "$1" in
    astro-post-audit*) jq -r '.findings[] | "\(.rule_id)\t\(.location.file // "")\t\(.message)"' "$2" ;;
    lychee) jq -r '(.error_map // .fail_map // {}) | to_entries[] | .key as $f | .value[] | "link\t\($f)\t\(.url)"' "$2" ;;
    htmltest) grep -- ' --- ' "$2" | sed -e $'s/\x1b\\[[0-9;]*m//g' -e 's/^ *//' |awk -F' --- ' '{print "htmltest\t" $2 "\t" $1}' ;;
    linkinator) jq -r '.links[] | select(.state == "BROKEN") | "link\t\(.parent)\t\(.url)"' "$2" ;;
    html-validate) jq -r '.[] | .filePath as $f | .messages[] | "\(.ruleId)\t\($f)\t\(.message)"' "$2" ;;
  esac
}

found() { # defect findings-file
  case "$1" in
    broken-link) grep -q 'does-not-exist' "$2" ;;
    # The finding must name the defect page and the defect on the same line.
    missing-alt) grep -qiE 'defect-missing-alt.*[^-]alt[^-]|[^-]alt[^-].*defect-missing-alt' "$2" ;;
    duplicate-id) grep -qiE 'defect-duplicate-id.*dup.*|dup.*defect-duplicate-id' "$2" ;;
    missing-canonical) grep -qiE 'defect-missing-canonical.*[^-]canonical|canonical[^-].*defect-missing-canonical' "$2" ;;
  esac
}

in_scope() { # tool defect
  case "$1" in
    astro-post-audit*) return 0 ;;
    lychee|linkinator) [ "$2" = broken-link ] ;;
    htmltest) [ "$2" = broken-link ] || [ "$2" = missing-alt ] ;;
    html-validate) [ "$2" = missing-alt ] || [ "$2" = duplicate-id ] ;;
  esac
}

for entry in "${TOOLS[@]}"; do
  IFS='|' read -r name cmd input <<< "$entry"
  s=$(slug "$name")
  # shellcheck disable=SC2086
  if [ -n "$input" ]; then $cmd < "$input" > "$RES/$s.raw" 2>"$RES/$s.err" || true
  else $cmd > "$RES/$s.raw" 2>"$RES/$s.err" || true; fi
  normalise "$name" "$RES/$s.raw" > "$RES/$s.findings" 2>/dev/null || : > "$RES/$s.findings"
done

# ---------------------------------------------------------------------------
# Timing: two hyperfine rounds per command
# ---------------------------------------------------------------------------
for round in 1 2; do
  for entry in "${TOOLS[@]}"; do
    IFS='|' read -r name cmd input <<< "$entry"
    s=$(slug "$name")
    echo
    echo "== round $round: $name"
    echo "uptime: $(uptime)"
    args=(-N --warmup "$WARMUP" --runs "$RUNS" --ignore-failure --style basic
          --export-json "$RES/$s-r$round.json" -n "$name")
    [ -n "$input" ] && args+=(--input "$input")
    hyperfine "${args[@]}" "$cmd" > "$RES/$s-r$round.log" 2>&1 \
      || { echo "hyperfine failed, see $RES/$s-r$round.log"; continue; }
    grep -E 'Time \(|Wall Time' "$RES/$s-r$round.log" || true
  done
done

median_ms() { jq -r '.results[0] | (.summary.time_wall_clock.median // .median) * 1000' "$1"; }
peak_mb() { jq -r '.results[0].summary.memory_peak_resident.max // empty | . / 1048576' "$1"; }

# Per command: "<median ms>|<peak RSS>|<rounds within 10 %>" in $RES/<slug>.stats
for entry in "${TOOLS[@]}"; do
  IFS='|' read -r name _ _ <<< "$entry"
  s=$(slug "$name")
  [ -f "$RES/$s-r1.json" ] && [ -f "$RES/$s-r2.json" ] || continue
  m1=$(median_ms "$RES/$s-r1.json"); m2=$(median_ms "$RES/$s-r2.json")
  med=$(awk -v a="$m1" -v b="$m2" 'BEGIN { printf "%.1f", (a + b) / 2 }')
  stable=$(awk -v a="$m1" -v b="$m2" 'BEGIN { d = (a > b ? a - b : b - a) / (a < b ? a : b); print (d <= 0.10 ? "yes" : "no (" int(d * 100) " %)") }')
  p=$(peak_mb "$RES/$s-r2.json")
  echo "$med|${p:+$(printf '%.1f MB' "$p")}|$stable" > "$RES/$s.stats"
done
stat() { # name field (1 = median, 2 = peak RSS, 3 = rounds within 10 %)
  local f
  f="$RES/$(slug "$1").stats"
  [ -f "$f" ] && cut -d'|' -f"$2" "$f"
}

# ---------------------------------------------------------------------------
# Report
# ---------------------------------------------------------------------------
echo
echo "## Environment"
echo
echo "- Machine: $( (sysctl -n machdep.cpu.brand_string 2>/dev/null || grep -m1 'model name' /proc/cpuinfo | cut -d: -f2) | sed 's/^ *//'), $(getconf _NPROCESSORS_ONLN) cores, $( (sysctl -n hw.memsize 2>/dev/null || awk '/MemTotal/ {print $2 * 1024}' /proc/meminfo) | awk '{printf "%d GB", $1 / 1073741824}') RAM"
echo "- OS: $( (sw_vers -productName 2>/dev/null && sw_vers -productVersion 2>/dev/null) | paste -sd' ' - || uname -sr) ($(uname -sm))"
echo "- $(hyperfine --version)"
for entry in "${TOOLS[@]}"; do
  IFS='|' read -r name _ _ <<< "$entry"
  case "$name" in "astro-post-audit full") continue ;; esac
  echo "- $(version_of "$name" | head -1)"
done
echo "- Corpus: $html_count HTML files ($PAGES pages, index, 404, 4 defect pages), $IMAGES images; $WARMUP warmup + $RUNS runs, 2 rounds"
for s in "${SKIPPED[@]}"; do echo "- Skipped: $s"; done

table() { # title tool...
  echo
  echo "### $1"
  shift
  echo
  echo "| Command | Median | Factor | Peak RSS | Rounds within 10 % |"
  echo "|---|---:|---:|---:|---|"
  local best="" t m p
  for t in "$@"; do
    m=$(stat "$t" 1) || continue
    if [ -z "$best" ] || awk -v a="$m" -v b="$best" 'BEGIN { exit !(a < b) }'; then best=$m; fi
  done
  for t in "$@"; do
    m=$(stat "$t" 1) || continue
    p=$(stat "$t" 2)
    printf '| %s | %s ms | %s× | %s | %s |\n' "$t" "$m" \
      "$(awk -v a="$m" -v b="$best" 'BEGIN { printf "%.1f", a / b }')" "${p:-n/a}" "$(stat "$t" 3)"
  done
}

echo
echo "## Timing"
for entry in "${TOOLS[@]}"; do
  IFS='|' read -r name _ _ <<< "$entry"
  case "$name" in astro-post-audit*) continue ;; esac
  table "astro-post-audit vs $name" "astro-post-audit fast" "astro-post-audit full" "$name"
done

echo
echo "## Planted defects"
echo
echo "found = reported, missed = in the tool's scope but not reported, n/a = the tool does not check this."
echo
printf '| Tool |'; for d in $DEFECTS; do printf ' %s |' "$d"; done; echo ' Other findings |'
printf '|---|'; for _ in $DEFECTS; do printf -- '---|'; done; printf -- '---:|\n'
for entry in "${TOOLS[@]}"; do
  IFS='|' read -r name _ _ <<< "$entry"
  f="$RES/$(slug "$name").findings"
  printf '| %s |' "$name"
  for d in $DEFECTS; do
    if found "$d" "$f"; then printf ' found |'
    elif in_scope "$name" "$d"; then printf ' missed |'
    else printf ' n/a |'; fi
  done
  other=$(grep -viE 'does-not-exist|defect-missing-alt|defect-duplicate-id|defect-missing-canonical' "$f" | grep -c . || true)
  printf ' %s |\n' "$other"
done
echo
echo "Findings per tool (rule, file, detail): $RES/<tool>.findings; raw output: $RES/<tool>.raw"
