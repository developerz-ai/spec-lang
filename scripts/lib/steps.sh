# shellcheck shell=bash
# Steps of a gate script: source it. `step` runs one command after a heading; `together` runs several at once.

step() {
  printf '\n\033[1m▸ %s\033[0m\n' "$1"
  shift
  "$@"
}

# together <heading> <command>...: each argument is one command line. They run at once, as many as half the cores: every
# one of them uses several itself, and a test that draws frames in software must not starve. All of them finish, and a
# command's output is shown only when it fails. Fails when any of them did.
together() (
  printf '\n\033[1m▸ %s\033[0m\n' "$1"
  shift
  local logs limit i running=0 failed=0
  logs=$(mktemp -d)
  trap 'rm -rf "$logs"' EXIT # of this function, which is a shell of its own
  limit=$(($(nproc) / 2))
  [ "$limit" -gt 0 ] || limit=1
  for i in $(seq 1 $#); do
    if [ "$running" -ge "$limit" ]; then
      wait -n || true
      running=$((running - 1))
    fi
    {
      SECONDS=0
      bash -c "set -euo pipefail; ${!i}" >"$logs/$i" 2>&1 && touch "$logs/$i.ok"
      echo "${SECONDS}s" >"$logs/$i.took"
    } &
    running=$((running + 1))
  done
  wait
  for i in $(seq 1 $#); do
    if [ -e "$logs/$i.ok" ]; then
      echo "  ✔ ${!i} $(<"$logs/$i.took")"
    else
      failed=1
      echo "  ✗ ${!i} $(<"$logs/$i.took")"
      sed 's/^/    /' "$logs/$i"
    fi
  done
  return "$failed"
)

# ruby_deps <project>...: installs each project's gems, one project after the other (they share one gem directory), with
# the bundler that is installed and the versions the lock file names, which it never rewrites.
ruby_deps() {
  export BUNDLE_VERSION=system BUNDLE_FROZEN=true
  local dir
  for dir in "$@"; do
    (cd "$dir" && { bundle check >/dev/null 2>&1 || bundle install --quiet; })
  done
}
