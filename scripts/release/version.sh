#!/usr/bin/env bash
# version.sh: prints the version this commit releases, the one in src/Cargo.toml.
set -euo pipefail
sed -n 's/^version = "\(.*\)"$/\1/p' "$(dirname "$0")/../../src/Cargo.toml"
