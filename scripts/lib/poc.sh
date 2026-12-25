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

# gate [spec|planted|assets|apps]: one part of the gate, or all it has. The two halves of `spec` are legs of their own: `printed`, which
# the queue asks before every landing, and `checks`. So is `libs`, what the queue asks of the apps where a proof of concept has
# runtimes of its own; `apps` builds the same and more.
gate() {
  case "${1:-all}" in
    spec) poc_spec ;;
    printed) poc_printed ;;
    checks) poc_checks ;;
    libs) poc_libs ;;
    planted) poc_planted "${@:2}" ;;
    assets) poc_assets ;;
    apps) poc_apps ;;
    all) poc_spec; [ ! -f mistakes/table.json ] || poc_planted; [ ! -x assets/bin/check ] || poc_assets; poc_apps ;;
    *) echo "usage: bin/check [spec|planted|assets|apps]" >&2; return 2 ;;
  esac
}

poc_spec() { poc_printed; poc_checks; }

poc_printed() {
  local texts=(src README.md findings.md)
  [ ! -d docs ] || texts+=(docs)
  step "spec parses" ../../bin/slg-check "${texts[@]}"
  [ ! -x bin/regen ] || step "generated code is current" bin/regen --check
  # Two seconds, and most of what a change of the printer gets wrong; the other languages wait for `apps`.
  [ ! -f gen/bun/package.json ] || step "generated TypeScript passes its linter and its compiler" \
    bash -c 'cd gen/bun && bun install --frozen-lockfile --silent && bunx biome check --error-on-warnings . && bunx tsc --noEmit -p .'
  [ -f scripts/package.json ] || return 0
  step "scripts: deps" bash -c 'cd scripts && bun install --frozen-lockfile --silent'
  together "scripts" "cd scripts && bunx biome check --error-on-warnings ." "cd scripts && bunx tsc -p ." "cd scripts && bun test --timeout 60000"
}

poc_checks() {
  local slg
  slg=$(../../bin/toolchain)
  step "spec checks, lints and tests, in a minute" in_a_minute "$slg" test src --deny warnings
}

# poc_planted [part of a name]... [--seeds n]: the known mistakes of mistakes/table.json, planted one by one.
poc_planted() { step "planted: the checks that are there for a mistake see it" bun ../../scripts/poc/planted.ts "$@"; }

# Somebody waits for these checks after every change, so they get a minute of processor time.
in_a_minute() {
  local code=0
  (ulimit -t 60 && exec "$@") || code=$?
  [ "$code" -lt 128 ] || echo "the checks were ended: they take more than 60 seconds of processor time" >&2
  return "$code"
}

poc_assets() {
  assets_need
  step "assets: what the recipes make is what is committed, and it loads" assets/bin/check
}

poc_libs() {
  step "printed Rust passes its type checker" rust_types
  step "printed C++ of the libraries passes its type checker" cpp_types
  # In Ruby a call that fits no longer is only seen when it is made; TypeScript, whose types `spec` has asked, costs a second.
  step "printed TypeScript is built" gen/bun/bin/build
  step "vectors: Ruby and TypeScript give the known answers" bun ../../scripts/poc/vectors.ts --only ruby,bun
}

rust_types() (cd gen/rust && cargo check --quiet --locked)

# Every file of a runtime, and `main`, which calls them; the program itself the judge has compiled.
cpp_types() (
  cd gen/cpp || exit
  find lib src/main.cpp -name '*.cpp' -print0 |
    xargs -0 -P 4 -n 1 "${CXX:-c++}" -std=c++23 -fsyntax-only -I include -I . -include include/rt/prelude.hpp
)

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
