# developerz-ai/spec-lang — pocs

> Workspace brain — established by the developerz.ai maintainer agent for the maintainers of this repository from this workspace, then owned by
> its maintainers. Correct it in place; setup never overwrites a brain that exists.

Seven runnable proofs of the language, each with generated backends and its own gate; consumes the toolchain built from src/.

The gate is the repo root’s: `bin/check` (see the root `CLAUDE.md`).

## Structure

`pocs/{chess,consensus,drone,platformer,sheet,todo-app,together}/`, each with `src/` (spec source), `gen/` or `out/` (generated backends), `bin/check` (printed, checks, apps), `poc.json` (tools and programs), `CLAUDE.md`, `findings.md` and `vectors/`. platformer also has `assets/` with its own gate and raylib vendor dir. `scripts/poc/` and `scripts/lib/poc.sh` hold what all POCs share; `scripts/poc/template/` is the green skeleton.

## Conventions

Each POC's own CLAUDE.md governs. Edit `src/` first, then `bin/regen`; never edit generated `gen/`/`out/` code. Laws first: plant the mistake each law is for and see it caught. Vectors state `# from:` and are never edited to pass. Findings about the language or toolchain go to `findings.md`. Gates: per-POC `bin/check printed|checks|apps` and root `bin/check <name>-spec|-checks|-apps`. platformer assets need raylib, Xvfb and X11/GL headers.
