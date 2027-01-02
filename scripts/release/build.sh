#!/usr/bin/env bash
# build.sh <target> <dir>: the toolchain for one target as <dir>/spec-lang-<target>.tar.gz, and in it LICENSES.txt with the notices of what it holds. A binary this machine can run is tried first.
set -euo pipefail
cd "$(dirname "$0")/../.."
target=$1
mkdir -p "$2"
dir=$(cd "$2" && pwd)

# Not one path of the machine that builds in what it builds.
flags=("--remap-path-prefix=$PWD=." "--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo")
export CARGO_ENCODED_RUSTFLAGS
CARGO_ENCODED_RUSTFLAGS=$(IFS=$'\x1f' && echo "${flags[*]}")
export CARGO_PROFILE_RELEASE_STRIP=symbols
# A third smaller and some percent faster, for a minute or two more: README.md, The allocator on Linux.
export CARGO_PROFILE_RELEASE_LTO=fat CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1
SPEC_LANG_COMMIT=${SPEC_LANG_COMMIT:-$(git rev-parse HEAD)}
export SPEC_LANG_COMMIT
features=
[[ $target != *musl* ]] || features=mimalloc # README.md, The allocator on Linux
(cd src && cargo build --release --locked -p spec-lang-cli --target "$target" ${features:+--features "$features"})

file=spec-lang
[[ $target != *windows* ]] || file=spec-lang.exe
built=${CARGO_TARGET_DIR:-src/target}/$target/release/$file
if [[ $target == *linux* ]] && ldd "$built" 2>/dev/null | grep '=>' > /dev/null; then
  echo "error: $built needs libraries of the system it runs on" >&2
  exit 1
fi

scripts/release/try.sh "$built"
bun scripts/release/licenses.ts > "$(dirname "$built")/LICENSES.txt"
tar -czf "$dir/spec-lang-$target.tar.gz" -C "$(dirname "$built")" "$file" LICENSES.txt
echo "$dir/spec-lang-$target.tar.gz"
