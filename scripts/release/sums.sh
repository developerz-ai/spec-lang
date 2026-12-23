#!/usr/bin/env bash
# sums.sh <dir>: writes <dir>/SHA256SUMS over the files in it, and puts the installer beside them.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
cd "$1"
cp "$here/install.sh" install.sh
rm -f SHA256SUMS
sums=$(sha256sum -- *)
echo "$sums" | tee SHA256SUMS
