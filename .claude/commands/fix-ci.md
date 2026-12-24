---
description: Pull the failing CI job, reproduce it with the scoped local gate, fix the cause, rerun.
---

# /fix-ci

1. `bin/pr failures` → each failed leg, the end of its log, and the command that reproduces it. On `main`: `gh run list --limit 5`, `gh run view <id> --log-failed` → the first real error, not the last line.
2. A job is one or a few legs of `bin/check` and has their names: `bin/check rust-verbs`, `bin/check corpus-cpp.2of3` for one part of three.
3. Run it locally. Green locally but red in CI → the difference is the bug (a tool version, a missing setup step, a path); fix the setup, not the test.
4. Red for code that the change does not have → something left over from another run: a folder that a test keeps, a cache that answers for an old state. Mend what left it; do not only clear it.
5. Fix the cause. Never loosen a check, skip a case, or add `continue-on-error` to go green.
6. Rerun the leg, then `bin/check`. Push, then `bin/pr wait`.
