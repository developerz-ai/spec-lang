# API

> established by the developerz.ai maintainer agent for the maintainers of this repository from what onboarding read and ran in this repo, then owned by
> its maintainers. Correct it in place; setup never overwrites a page that exists.

The toolchain binary is built by `bin/toolchain`. Commands: `spec-lang test`, `run`, `check`, `lint`, `build`, `edit`, `view`, `diff`, `story`, `fmt`, `parse`, `explain`, `mcp`, `lsp` (full list in `src/README.md`). One table, `src/crates/cli/src/commands.rs`, drives the binary, help and completions. Agents reach the same verbs through `spec-lang mcp <project>` (`src/crates/mcp/src/tools.json`) and editors through `spec-lang lsp`. CI installs releases with `.github/actions/setup/action.yml`.

## Limits

The command list is partial; `src/README.md` and the CLI's own help are authoritative.
