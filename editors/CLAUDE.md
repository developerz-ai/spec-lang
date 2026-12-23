# developerz-ai/spec-lang — editors

> Workspace brain — established by the developerz.ai maintainer agent for the maintainers of this repository from this workspace, then owned by
> its maintainers. Correct it in place; setup never overwrites a brain that exists.

Editor integration for spec-lang: VS Code extension and tree-sitter grammar; consumes the grammar in docs/idea/25-grammar.md.

The gate is the repo root’s: `bin/check` (see the root `CLAUDE.md`).

## Structure

`vscode/` extension (TextMate grammar, themes, snippets, language client), `tree-sitter-slg/` grammar and generated parser, `test/`, `bin/check`, `package.json` + `bun.lock`.

## Conventions

Bun workspace, frozen-lockfile installs via bin/setup. `editors/bin/check` is the gate; `bun run build` compiles the extension; `bun run generate` regenerates the tree-sitter parser. Every .slg file and slg fence must be coloured and parsed. Grammar source of truth is `docs/idea/25-grammar.md`.
