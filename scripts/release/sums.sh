#!/usr/bin/env bash
# sums.sh <dir>: writes <dir>/SHA256SUMS over the files in it.
set -euo pipefail
cd "$1"
rm -f SHA256SUMS
sums=$(sha256sum -- *)
echo "$sums" | tee SHA256SUMS
