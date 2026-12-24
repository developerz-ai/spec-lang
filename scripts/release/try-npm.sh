#!/usr/bin/env bash
# try-npm.sh <packages>: `npx spec-lang` and `bunx spec-lang`, from a registry on this machine that has the packages of a release.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
version=$("$here/version.sh")
dir=$(mktemp -d)
bun "$here/registry.ts" "$1" > "$dir/url" &
server=$!
trap 'kill "$server"; rm -rf "$dir"' EXIT
for _ in $(seq 50); do [ -s "$dir/url" ] && break; sleep 0.1; done
url=$(cat "$dir/url")
mkdir "$dir/work"
cd "$dir/work"
npm_config_registry=$url npx --yes "spec-lang@$version" init hello --app cli
cd hello
npm_config_registry=$url npx --yes "spec-lang@$version" test
BUN_CONFIG_REGISTRY=$url bunx "spec-lang@$version" test
