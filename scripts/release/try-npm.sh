#!/usr/bin/env bash
# try-npm.sh <packages>: the starter by npx and by bunx, from a registry on this machine that has the packages of a release.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
package=$(bun "$here/npm.ts" --names | tail -1)@$("$here/version.sh")
dir=$(mktemp -d)
bun "$here/registry.ts" "$1" > "$dir/url" &
server=$!
trap 'kill "$server"; rm -rf "$dir"' EXIT
# It reads every package before it answers. Without an address npx would ask the real npm.
for _ in $(seq 600); do [ -s "$dir/url" ] && break; sleep 0.1; done
url=$(cat "$dir/url")
[ -n "$url" ] || { echo "error: the registry on this machine has not started within a minute" >&2; exit 1; }
mkdir "$dir/work"
cd "$dir/work"
npm_config_registry=$url npx --yes "$package" init hello --app cli
cd hello
npm_config_registry=$url npx --yes "$package" test
BUN_CONFIG_REGISTRY=$url bunx "$package" test
