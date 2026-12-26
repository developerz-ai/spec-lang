#!/usr/bin/env bash
# publish-npm.sh <tag>: puts the packages of a published release on npm: first those that hold a program and then, once npm serves
# them, the one that starts it, so that nobody installs a starter without its program. It passes over what npm has already, so one
# that broke off is run again. publish.yml runs it; for the first release somebody does, after `npm login`, for npm lets no
# workflow make a package that is not there.
set -euo pipefail
[ $# = 1 ] || { echo "usage: scripts/release/publish-npm.sh v<version>" >&2; exit 2; }
tag=$1
repo=developerz-ai/spec-lang
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT

[ "$(gh release view "$tag" --repo "$repo" --json isDraft --jq .isDraft)" = false ] || { echo "error: $tag is not published yet: npm comes after it" >&2; exit 1; }
gh release download "$tag" --repo "$repo" --pattern '*.tgz' --dir "$dir"
programs=() starters=()
for file in "$dir"/*.tgz; do
  gh attestation verify "$file" --repo "$repo" --signer-workflow "$repo/.github/workflows/release.yml" > /dev/null
  if tar -tzf "$file" package/spec-lang.cjs > /dev/null 2>&1; then starters+=("$file"); else programs+=("$file"); fi
done
if [ ${#programs[@]} = 0 ] || [ ${#starters[@]} != 1 ]; then echo "error: $tag has ${#programs[@]} programs for npm and ${#starters[@]} starters, not one" >&2; exit 1; fi
echo "$tag: ${#programs[@]} programs and their starter, all built by release.yml"

# <name>@<version>, as the package says itself.
spec() { tar -xzOf "$1" package/package.json | node -p 'const is = JSON.parse(require("fs").readFileSync(0, "utf8")); is.name + "@" + is.version'; }
served() { [ "$(npm view "$1" version --prefer-online 2> /dev/null)" = "${1##*@}" ]; }
publish() {
  local package
  package=$(spec "$1")
  if served "$package"; then echo "$package is there already"; else npm publish "$1" --access public; fi
}

for file in "${programs[@]}"; do publish "$file"; done
# npm takes a version at once and serves it some minutes later.
for file in "${programs[@]}"; do
  package=$(spec "$file")
  for wait in $(seq 81); do
    if served "$package"; then break; fi
    [ "$wait" != 81 ] || { echo "error: npm took $package and does not serve it after 20 minutes. Run this again later: it goes on from here" >&2; exit 1; }
    [ "$wait" != 1 ] || echo "waiting until npm serves $package"
    sleep 15
  done
done
publish "${starters[0]}"
echo "done: npx $(spec "${starters[0]}") --version"
