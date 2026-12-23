#!/usr/bin/env bash
# try-brew.sh <release>: installs the formula of these files from a tap on this machine, runs its test and lets brew read it.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
release=$(cd "$1" && pwd)
export HOMEBREW_NO_AUTO_UPDATE=1 HOMEBREW_NO_INSTALL_CLEANUP=1
brew tap-new --no-git spec-lang/rehearsal
tap=$(brew --repository spec-lang/rehearsal)
trap 'brew uninstall --force spec-lang || true; brew untap --force spec-lang/rehearsal' EXIT
bun "$here/homebrew.ts" "$release" "file://$release" > "$tap/Formula/spec-lang.rb"
brew style spec-lang/rehearsal/spec-lang
brew install --formula spec-lang/rehearsal/spec-lang
brew test spec-lang/rehearsal/spec-lang
