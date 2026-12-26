# shellcheck shell=bash
# The generated backends of a POC: source it from the POC's bin/regen, in the POC's folder.
# shellcheck source=scripts/lib/help.sh
source "$(dirname "${BASH_SOURCE[0]}")/help.sh"

# regen [--check] [backend]...
# Prints gen/<backend> again with the compiler built from src/: every backend, or those named. src/apps/<backend>.slg holds
# the app it prints. Build output inside the folders and the lock of Bundler stay, which is made where it is missing. With
# --check it writes nothing and fails if a committed file differs from a fresh print.
regen() (
  local check=0
  if [ "${1:-}" = --check ]; then check=1; shift; fi
  local -A app=()
  local b file k slg scratch stale=0
  for file in src/apps/*.slg; do
    b=$(basename "$file" .slg)
    app[$b]=$(sed -nE 's/^(pub )?app ([A-Za-z0-9_]+).*/\2/p' "$file")
    [[ ${app[$b]} =~ ^[A-Za-z0-9_]+$ ]] || { echo "$file: one app, to print as gen/$b" >&2; return 1; }
  done
  local backends=("$@")
  [ ${#backends[@]} -gt 0 ] || mapfile -t backends < <(printf '%s\n' "${!app[@]}" | sort)
  for b in "${backends[@]}"; do
    [ -n "${app[$b]:-}" ] || { echo "no backend $b: one of ${!app[*]}" >&2; return 2; }
  done

  slg=$(../../bin/toolchain) || return 1
  scratch=$(mktemp -d)
  trap 'rm -rf "$scratch"' EXIT # of this function, which is a shell of its own
  local outside=() unnamed=()
  for k in target build build.lock node_modules dist .bundle vendor Gemfile.lock; do
    outside+=(-x "$k")
    unnamed+=(-not -name "$k")
  done
  for b in "${backends[@]}"; do
    "$slg" build src --app "${app[$b]}" --out "$scratch/$b" >/dev/null || return 1
    if [ "$check" = 1 ]; then
      diff -rq "${outside[@]}" "$scratch/$b" "gen/$b" >"$scratch/diff" && continue
      echo "gen/$b is stale: \`bin/check --fix --list\` in the repository prints all that is, or here bin/regen $b" >&2
      head -5 "$scratch/diff" >&2
      stale=1
    else
      mkdir -p "gen/$b"
      find "gen/$b" -mindepth 1 -maxdepth 1 "${unnamed[@]}" -exec rm -rf {} +
      cp -a "$scratch/$b/." "gen/$b/"
      lock_versions "gen/$b" || return 1
      echo "gen/$b printed"
    fi
  done
  return "$stale"
)

# lock_versions <project>: writes the lock file that a printed project lacks: one in Ruby is printed without.
lock_versions() {
  if [ -f "$1/Gemfile" ] && [ ! -f "$1/Gemfile.lock" ]; then
    (cd "$1" && bundle lock >/dev/null)
  fi
}
