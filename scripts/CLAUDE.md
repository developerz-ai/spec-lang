# developerz-ai/spec-lang — scripts

> Workspace brain — established by the developerz.ai maintainer agent for the maintainers of this repository from this workspace, then owned by
> its maintainers. Correct it in place; setup never overwrites a brain that exists.

Bun and TypeScript tooling workspace supporting the repository gate, queue and comparison harnesses.

The gate is the repo root’s: `bin/check` (see the root `CLAUDE.md`).

## Structure

- `package.json`, `bun.lock`: tooling dependencies.
- `gate/`: leg definitions, selection, execution and tests.
- `setup/`: tool detection and dependency installation helpers.
- `poc/`, `lib/`: shared POC orchestration.

## Conventions

- Use `scripts/biome.json` and `scripts/tsconfig.json`.
- Add gate behavior tests alongside the existing `gate/*.test.ts` files.
- Keep per-leg cache inputs complete and temporary directories clean.
- Use shared POC helpers rather than duplicating setup logic.
