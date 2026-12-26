# developerz-ai/spec-lang — editors

> Workspace brain — established by the developerz.ai maintainer agent for the maintainers of this repository from this workspace, then owned by
> its maintainers. Correct it in place; setup never overwrites a brain that exists.

Editor integration workspace providing grammar, VS Code tooling and integrations for other editors.

The gate is the repo root’s: `bin/check` (see the root `CLAUDE.md`).

## Structure

- `package.json`: shared development dependencies and TypeScript configuration commands.
- `tree-sitter-slg/`: grammar and parser artifacts.
- `vscode/`: extension package.
- `test/`: grammar and integration tests.
- `zed/`: Rust extension.

## Conventions

- Keep language-server behavior aligned with the Rust toolchain.
- Exercise grammar behavior through `editors/test/tree-sitter.ts` and the editors gate leg.
- Keep generated parser files reproducible from the grammar.
- Use the scripts declared in `editors/package.json`, not a guessed `bun dev`.
