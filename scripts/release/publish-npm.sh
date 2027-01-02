#!/usr/bin/env bash
# publish-npm.sh <tag>: puts the packages of a published release on npm: first those that hold a program and then, once npm serves
# them, the one that starts it, so that nobody installs a starter without its program. Before the first goes up all of them are
# there, are of that tag and built by release.yml from its commit, and npm has no others by their names. It passes over what npm
# has already, so one that broke off is run again. publish.yml runs it; for the first release somebody does, after `npm login`,
# for npm lets no workflow make a package that is not there.
set -euo pipefail
[ $# = 1 ] || { echo "usage: scripts/release/publish-npm.sh v<version>" >&2; exit 2; }
tag=$1
repo=developerz-ai/spec-lang
here=$(cd "$(dirname "$0")" && pwd)
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT

[ "$(gh release view "$tag" --repo "$repo" --json isDraft --jq .isDraft)" = false ] || { echo "error: $tag is not published yet: npm comes after it" >&2; exit 1; }
gh release download "$tag" --repo "$repo" --pattern '*.tgz' --dir "$dir"
# A tag may have been made twice, so its name alone does not say what was built.
commit=$(gh api "repos/$repo/commits/tags/$tag" --jq .sha)
for file in "$dir"/*.tgz; do
  gh attestation verify "$file" --repo "$repo" --signer-workflow "$repo/.github/workflows/release.yml" \
    --source-ref "refs/tags/$tag" --source-digest "$commit" > /dev/null
done
set=$(node "$here/npm-set.cjs" "${tag#v}" "$dir"/*.tgz)
packages=() sums=() files=()
while read -r package sum file; do packages+=("$package") sums+=("$sum") files+=("$file"); done <<< "$set"
starter=$((${#packages[@]} - 1))
echo "$tag: $starter programs and their starter, all built by release.yml from $commit"

# served <n>: whether npm serves a package: 1 when it has none of that version, 2 when it does not say.
served() {
  local sum
  if ! sum=$(npm view "${packages[$1]}" dist.integrity --prefer-online --loglevel=error 2> "$dir/view"); then
    grep -q E404 "$dir/view" && return 1
    return 2
  fi
  [ -n "$sum" ] || return 1 # what an older npm says of a version that is not there
  [ "$sum" = "${sums[$1]}" ] || { echo "error: npm has another ${packages[$1]} than the one of $tag, and takes no version twice" >&2; exit 1; }
}
is_there=()
for n in "${!packages[@]}"; do
  code=0
  served "$n" || code=$?
  [ "$code" != 2 ] || { cat "$dir/view" >&2; echo "error: npm does not say whether it has ${packages[$n]}. Nothing was published by this run" >&2; exit 1; }
  is_there+=("$code")
done

# publish <n>: npm asks for the second factor on standard output, and only where that is a terminal: its log alone is read here.
publish() {
  if [ "${is_there[$1]}" = 0 ]; then echo "${packages[$1]} is there already"; return; fi
  if { npm publish "${files[$1]}" --access public 2>&1 >&3 | tee "$dir/publish" >&2; } 3>&1; then return; fi
  grep -qiE 'cannot publish over|EPUBLISHCONFLICT|E409' "$dir/publish" || { echo "error: npm does not say that it took ${packages[$1]}. Run this again: it goes on from here" >&2; exit 1; }
  # Not before it is known to be the same one: with another by that name nothing more may go up.
  echo "npm has ${packages[$1]} from a run before this one"
  wait_for "$1"
}
# wait_for <n>: npm takes a version at once and serves it some minutes later.
wait_for() {
  local look
  for look in $(seq 81); do
    if served "$1"; then return; fi
    [ "$look" != 1 ] || echo "waiting until npm serves ${packages[$1]}"
    [ "$look" = 81 ] || sleep 15
  done
  echo "error: npm took ${packages[$1]} and does not serve it after 20 minutes. Run this again later: it goes on from here" >&2
  exit 1
}

for ((n = 0; n < starter; n++)); do publish "$n"; done
for ((n = 0; n < starter; n++)); do wait_for "$n"; done
publish "$starter"
wait_for "$starter"
echo "done: npx ${packages[$starter]} --version"
