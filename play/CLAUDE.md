# developerz-ai/spec-lang — play

> Workspace brain — established by the developerz.ai maintainer agent for the maintainers of this repository from this workspace, then owned by
> its maintainers. Correct it in place; setup never overwrites a brain that exists.

The browser playground: the interpreter compiled to WebAssembly in one self-contained page; consumes the Rust play crate.

The gate is the repo root’s: `bin/check` (see the root `CLAUDE.md`).

## Structure

`src/engine/` worker pool, interpreter, and `src/page/` rendering; `scripts/build.ts`, `bin/build`, `bin/check`, `package.json` + `bun.lock`, `dist/index.html` output.

## Conventions

Bun workspace. `play/bin/build` compiles `spec-lang-play` to wasm32-unknown-unknown and writes `play/dist/index.html`; no server or network needed to open it. `play/bin/check` is the gate: every example ends in the page as in the native binary, check by check. Needs the wasm32 Rust target (added on demand by bin/build).
