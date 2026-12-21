# shellcheck shell=bash
# The generated backends of a POC: source it from the POC's bin/regen, in the POC's folder.

# regen <backend=App>... -- [--check] [backend]...
# Prints gen/<backend> again with the compiler built from src/ (every backend, or those named); build output inside the
# folders and lock files stay. With --check it writes nothing and fails if a committed file differs from a fresh print.
regen() {
  local -A app=()
  while [ "$1" != -- ]; do app[${1%%=*}]=${1#*=}; shift; done
  shift
  local check=0
  if [ "${1:-}" = --check ]; then check=1; shift; fi
  local backends=("$@") b k slg scratch stale=0
  [ ${#backends[@]} -gt 0 ] || mapfile -t backends < <(printf '%s\n' "${!app[@]}" | sort)
  for b in "${backends[@]}"; do
    [ -n "${app[$b]:-}" ] || { echo "no backend $b: one of ${!app[*]}" >&2; return 2; }
  done

  slg=$(../../bin/toolchain) || return 1
  scratch=$(mktemp -d)
  local outside=() unnamed=()
  for k in target build node_modules dist .bundle vendor '*.lock'; do
    outside+=(-x "$k")
    unnamed+=(-not -name "$k")
  done
  for b in "${backends[@]}"; do
    "$slg" build src --app "${app[$b]}" --out "$scratch/$b" >/dev/null || return 1
    if [ "$check" = 1 ]; then
      diff -rq "${outside[@]}" "$scratch/$b" "gen/$b" >"$scratch/diff" && continue
      echo "gen/$b is stale: run bin/regen $b in $PWD" >&2
      head -5 "$scratch/diff" >&2
      stale=1
    else
      mkdir -p "gen/$b"
      find "gen/$b" -mindepth 1 -maxdepth 1 "${unnamed[@]}" -exec rm -rf {} +
      cp -a "$scratch/$b/." "gen/$b/"
      echo "gen/$b printed"
    fi
  done
  rm -rf "$scratch"
  return "$stale"
}
