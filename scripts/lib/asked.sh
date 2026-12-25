# shellcheck shell=bash
# asked <number> <what>: says how much a check asked, in words that are the same in every run; fails when that was nothing.
# The same for TypeScript: asked.ts.
asked() {
  [[ ${1:-} =~ ^[1-9][0-9]*$ ]] || { echo "nothing asked: there were no $2" >&2; return 1; }
  echo "asked: $1 $2"
}
