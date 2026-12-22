#!/usr/bin/env bash
# editor.sh <dir>: the extension for VS Code as <dir>/spec-lang-vscode.vsix.
set -euo pipefail
cd "$(dirname "$0")/../.."
mkdir -p "$1"
dir=$(cd "$1" && pwd)
cd editors
bun install --frozen-lockfile --silent
cd vscode
bunx @vscode/vsce@4.1.1 package --out "$dir/spec-lang-vscode.vsix"
