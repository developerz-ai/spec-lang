#!/usr/bin/env bash
# deny.sh: what the toolchain takes from others, and what a printed app does, against src/deny.toml. It gets the cargo-deny pinned here into tmp/tools/ once,
# checked by its sum, so that it is the same one on every machine and nobody has to install it.
set -euo pipefail
cd "$(dirname "$0")/../.."
# shellcheck source=scripts/lib/asked.sh
source scripts/lib/asked.sh

VERSION=0.22.3
case "$(uname -sm)" in
  "Linux x86_64") target=x86_64-unknown-linux-musl sum=f035cdae94653ba549241b4ef9e442b35649e9f7f5c1ee462381571763a9ff8c ;;
  "Linux aarch64") target=aarch64-unknown-linux-musl sum=7058ed596d0c395c793f8b9da2a5f9c1701bcf80988bead0e3774b30fc15b68d ;;
  "Darwin arm64") target=aarch64-apple-darwin sum=be9bf38764d7b87998a27cd1897e507161bd6ac18fca12609cb292b6853ba4c9 ;;
  *) echo "error: no cargo-deny $VERSION is pinned for $(uname -sm): scripts/gate/deny.sh" >&2; exit 1 ;;
esac
name=cargo-deny-$VERSION-$target
tool=tmp/tools/$name

if [[ ! -x $tool ]]; then
  work=$(mktemp -d)
  trap 'rm -rf "$work"' EXIT
  curl -fsSL --retry 3 -o "$work/it.tar.gz" "https://github.com/EmbarkStudios/cargo-deny/releases/download/$VERSION/$name.tar.gz"
  has=$(if command -v sha256sum >/dev/null; then sha256sum "$work/it.tar.gz"; else shasum -a 256 "$work/it.tar.gz"; fi)
  [[ ${has%% *} == "$sum" ]] || { echo "error: $name.tar.gz is not the file that is pinned" >&2; exit 1; }
  tar -xzf "$work/it.tar.gz" -C "$work"
  mkdir -p tmp/tools
  # Under its name only when it is whole: another run may ask for it at the same time.
  cp "$work/$name/cargo-deny" "$tool.$$"
  mv "$tool.$$" "$tool"
fi
"$tool" --manifest-path src/Cargo.toml --locked check
manifests=(libs/*/real/rust/*/Cargo.toml)
asked "${#manifests[@]}" "runtimes with crates of others"
for manifest in "${manifests[@]}"; do
  "$tool" --config src/deny.toml --manifest-path "$manifest" --locked check
done
