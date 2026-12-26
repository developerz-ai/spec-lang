#!/bin/sh
# Installs one release of spec-lang: finds the file for this machine, checks its sum, puts one binary in place.
#
#   SPEC_LANG_VERSION  the release, `0.1.0`; the latest one when it is not set
#   SPEC_LANG_DIR      where the binary goes; ~/.local/bin when it is not set
#   SPEC_LANG_FROM     a URL that has the files of a release, instead of GitHub
#   SPEC_LANG_ATTESTED 1 asks GitHub too whether the release workflow of the repository built the file; needs `gh`
#
# Everything is inside a function, so that a download that broke off runs nothing.
set -eu

fail() {
  echo "error: $*" >&2
  exit 1
}

target() {
  case "$(uname -s)" in
    Linux) system=unknown-linux-musl ;;
    Darwin) system=apple-darwin ;;
    MINGW* | MSYS* | CYGWIN*) system=pc-windows-msvc ;;
    *) fail "there is no release for $(uname -s): build it from the source, see the README" ;;
  esac
  case "$(uname -m)" in
    x86_64 | amd64) machine=x86_64 ;;
    aarch64 | arm64) machine=aarch64 ;;
    *) fail "there is no release for $(uname -m): build it from the source, see the README" ;;
  esac
  # Windows on arm64 runs x86-64.
  [ "$system" != pc-windows-msvc ] || machine=x86_64
  echo "$machine-$system"
}

get() {
  if command -v curl > /dev/null; then
    curl -fsSL --proto '=https,file' --tlsv1.2 -o "$2" "$1" || fail "cannot get $1"
  elif command -v wget > /dev/null; then
    wget -q --https-only -O "$2" "$1" || fail "cannot get $1"
  else
    fail "this needs curl or wget"
  fi
}

sum() {
  if command -v sha256sum > /dev/null; then
    sha256sum "$1"
  elif command -v shasum > /dev/null; then
    shasum -a 256 "$1"
  else
    fail "this needs sha256sum or shasum: without one the file cannot be checked"
  fi | cut -d ' ' -f 1
}

main() {
  target=$(target)
  repo=developerz-ai/spec-lang
  releases=https://github.com/$repo/releases
  if [ -n "${SPEC_LANG_FROM:-}" ]; then
    from=$SPEC_LANG_FROM
  elif [ -n "${SPEC_LANG_VERSION:-}" ]; then
    from=$releases/download/v${SPEC_LANG_VERSION#v}
  else
    from=$releases/latest/download
  fi
  dir=${SPEC_LANG_DIR:-$HOME/.local/bin}
  file=spec-lang-$target.tar.gz
  bin=spec-lang
  case "$target" in *windows*) bin=spec-lang.exe ;; esac

  tmp=$(mktemp -d)
  trap 'rm -rf "$tmp"' EXIT
  get "$from/SHA256SUMS" "$tmp/SHA256SUMS"
  get "$from/$file" "$tmp/$file"
  want=$(awk -v file="$file" '$2 == file || $2 == "*" file { print $1 }' "$tmp/SHA256SUMS")
  [ -n "$want" ] || fail "$from/SHA256SUMS does not name $file"
  found=$(sum "$tmp/$file")
  [ "$want" = "$found" ] || fail "$file is not what was released: its sum is $found, and SHA256SUMS says $want"
  if [ "${SPEC_LANG_ATTESTED:-}" = 1 ]; then
    # The file of another version was built there too, and its name does not say so.
    [ -z "${SPEC_LANG_VERSION:-}" ] || set -- --source-ref "refs/tags/v${SPEC_LANG_VERSION#v}"
    gh attestation verify "$tmp/$file" --repo "$repo" --signer-workflow "$repo/.github/workflows/release.yml" "$@" ||
      fail "nobody can say that $file was built by the release workflow of $repo${SPEC_LANG_VERSION:+ from the tag of $SPEC_LANG_VERSION}"
  fi

  tar -xzf "$tmp/$file" -C "$tmp" "$bin"
  "$tmp/$bin" --version > /dev/null || fail "$file does not run on this machine"
  mkdir -p "$dir"
  # Beside its place and then into it, so that a binary that runs is not written over.
  cp "$tmp/$bin" "$dir/.$bin.new"
  mv -f "$dir/.$bin.new" "$dir/$bin"
  echo "$("$dir/$bin" --version) is $dir/$bin"
  case ":$PATH:" in
    *":$dir:"*) ;;
    *) echo "next: export PATH=\"$dir:\$PATH\"" && echo "      and the same line in the profile of your shell" ;;
  esac
  echo "next: spec-lang init hello"
}

main
