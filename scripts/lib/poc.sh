# shellcheck shell=bash
# What the scripts of a proof of concept share. pocs/<name>/bin/check sources it in the POC's folder and calls `gate "$@"`;
# before that it may replace `apps_need`, `assets_need` and `parity`, the steps that differ from one POC to the next.
# shellcheck source=scripts/lib/steps.sh
source "$(dirname "${BASH_SOURCE[0]}")/steps.sh"
# shellcheck source=scripts/lib/help.sh
source "$(dirname "${BASH_SOURCE[0]}")/help.sh"

# What the backends need before they build: a library, a display.
apps_need() { :; }

# What the gate in assets/ needs, for a POC that has one.
assets_need() { :; }

# The judge across the backends: the answers in vectors/, asked of every program poc.json names.
parity() {
  step "vectors: every program gives the known answers" bun ../../scripts/poc/vectors.ts
}

# gate [spec|assets|apps]: one part of the gate, or all it has.
gate() {
  case "${1:-all}" in
    spec) poc_spec ;;
    assets) poc_assets ;;
    apps) poc_apps ;;
    all) poc_spec; [ ! -x assets/bin/check ] || poc_assets; poc_apps ;;
    *) echo "usage: bin/check [spec|assets|apps]" >&2; return 2 ;;
  esac
}

poc_spec() {
  local slg texts=(src README.md findings.md)
  slg=$(../../bin/toolchain)
  [ ! -d docs ] || texts+=(docs)
  step "spec parses" ../../bin/slg-check "${texts[@]}"
  step "spec checks, lints and tests, in a minute" checks "$slg"
  [ ! -x bin/regen ] || step "generated code is current" bin/regen --check
  [ -f scripts/package.json ] || return 0
  step "scripts: deps" bash -c 'cd scripts && bun install --frozen-lockfile --silent'
  together "scripts" "cd scripts && bunx biome check ." "cd scripts && bunx tsc -p ." "cd scripts && bun test --timeout 60000"
}

# Somebody waits for these checks after every change, so they get a minute of processor time.
checks() {
  local code=0
  (ulimit -t 60 && exec "$1" test src --deny warnings) || code=$?
  [ "$code" -lt 128 ] || echo "the checks were ended: they take more than 60 seconds of processor time" >&2
  return "$code"
}

poc_assets() {
  assets_need
  step "assets: what the recipes make is what is committed, and it loads" assets/bin/check
}

poc_apps() {
  local gates rubies
  apps_need
  mapfile -t gates < <(compgen -G '*/*/bin/check' | grep -E '^(out|gen)/')
  mapfile -t rubies < <(compgen -G '*/ruby/Gemfile' | grep -E '^(out|gen)/' | xargs -rn1 dirname)
  [ ${#gates[@]} -gt 0 ] || { echo "no backend in gen/: run bin/regen" >&2; return 1; }
  [ ${#rubies[@]} -eq 0 ] || step "gems" ruby_deps "${rubies[@]}"
  together "backends: each builds and passes its own gate" "${gates[@]}"
  parity
}

# program <folder of the POC> [backend]: the path of that backend's built program, as poc.json names it.
program() {
  local exe
  # shellcheck disable=SC2016 # JavaScript's own variables
  exe=$(bun -e 'const { programs } = require(process.argv[1]); const of = process.argv[2];
    if (programs[of]) console.log(programs[of]);
    else { console.error(`usage: bin/<name> <${Object.keys(programs).join("|")}> [argument]...`); process.exit(2); }' "$1/poc.json" "${2:-}") || return
  [ -x "$1/$exe" ] || { echo "$exe is not built: run ${exe%%/*}/$(cut -d/ -f2 <<<"$exe")/bin/build in $1" >&2; return 1; }
  echo "$1/$exe"
}
