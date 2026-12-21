# shellcheck shell=bash
# Steps of a gate script: source it. `step` runs one command after a heading; `together` runs several at once.

step() {
  printf '\n\033[1m▸ %s\033[0m\n' "$1"
  shift
  "$@"
}

# together <heading> <command>...: each argument is one command line; all run at once and every one finishes.
# A command's output is shown only when it fails. Fails when any of them did.
together() {
  printf '\n\033[1m▸ %s\033[0m\n' "$1"
  shift
  local logs pids=() names=() i failed=0
  logs=$(mktemp -d)
  for i in "$@"; do
    bash -c "set -euo pipefail; $i" >"$logs/${#pids[@]}" 2>&1 &
    pids+=($!)
    names+=("$i")
  done
  for i in "${!pids[@]}"; do
    if wait "${pids[$i]}"; then
      echo "  ✔ ${names[$i]}"
    else
      failed=1
      echo "  ✗ ${names[$i]}"
      sed 's/^/    /' "$logs/$i"
    fi
  done
  rm -rf "$logs"
  return "$failed"
}

# ruby_deps <project>...: installs each project's gems, one project after the other (they share one gem directory), with
# the bundler that is installed and the versions the lock file names, which it never rewrites.
ruby_deps() {
  export BUNDLE_VERSION=system BUNDLE_FROZEN=true
  local dir
  for dir in "$@"; do
    (cd "$dir" && { bundle check >/dev/null 2>&1 || bundle install --quiet; })
  done
}
