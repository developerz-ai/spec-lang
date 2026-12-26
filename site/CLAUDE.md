# developerz-ai/spec-lang — site

> Workspace brain — established by the developerz.ai maintainer agent for the maintainers of this repository from this workspace, then owned by
> its maintainers. Correct it in place; setup never overwrites a brain that exists.

Static public website built from repository documentation and playground assets.

The gate is the repo root’s: `bin/check` (see the root `CLAUDE.md`).

## Structure

- `bin/build`: static-site generation.
- `bin/serve`, `scripts/serve.ts`: local static HTTP server.
- `printed/`: emitted-language examples checked against sources.
- `test/serve.test.ts`: serving behavior tests.

## Conventions

- Keep printed examples reproducible and source-backed.
- Use `site/bin/serve` to inspect the built site locally; this run returned HTTP 200 at its root.
- Preserve the `/spec-lang/` base-path behavior.
- Run the site gate leg for generation and browser checks; browser checks failed on this box.
