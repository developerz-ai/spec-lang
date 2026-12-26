# developerz-ai/spec-lang — play

> Workspace brain — established by the developerz.ai maintainer agent for the maintainers of this repository from this workspace, then owned by
> its maintainers. Correct it in place; setup never overwrites a brain that exists.

Bun and TypeScript browser playground using the interpreter as WebAssembly.

The gate is the repo root’s: `bin/check` (see the root `CLAUDE.md`).

## Structure

- `src/engine/`: interpreter loading, checking and worker protocol.
- `src/page/`: editor, results, traces and world rendering.
- `bin/build`: playground build entry point.
- `examples/`: programs used by the playground.

## Conventions

- Preserve the worker protocol between page and engine.
- Keep browser examples synchronized with documented behavior.
- Build with `play/bin/build`; the output is a static page, not a Bun development server.
- Exercise the `play` gate leg for browser-runtime changes.
