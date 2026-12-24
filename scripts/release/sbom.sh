#!/usr/bin/env bash
# sbom.sh <file>: what the toolchain is built from, as CycloneDX in JSON: its crates and those of others, with versions, sums and licences.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
to=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
cd "$here/../../src"
# It writes one beside each manifest of the workspace; the binary's names them all.
cargo cyclonedx --quiet --format json --spec-version 1.5 --all --all-features --override-filename bom
# Not one path of the machine that builds, here either.
sed "s#file://$PWD/#file:///#g" crates/cli/bom.json > "$to"
for other in crates/*/bom.json; do rm "$other"; done
