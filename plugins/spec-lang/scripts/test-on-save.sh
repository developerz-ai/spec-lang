#!/bin/sh
# After a .slg file is written: tests its project, up to the first check that fails. What is red goes to the model
# (exit 2), green says nothing.
set -u
command -v spec-lang >/dev/null 2>&1 || exit 0
file=$(sed -n 's/.*"file_path"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1)
case $file in *.slg) ;; *) exit 0 ;; esac
# The project is the nearest directory upward with a spec-lang.lock; without one, what lies beside the file.
cd "$(dirname "$file")" 2>/dev/null || exit 0
report=$(spec-lang test --fail-fast 2>&1) && exit 0
printf '%s\n' "$report" | grep -v '^ *pass ' | head -c 6000 >&2
exit 2
