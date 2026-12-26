# developerz-ai/spec-lang — editors/zed

> Workspace brain — established by the developerz.ai maintainer agent for the maintainers of this repository from this workspace, then owned by
> its maintainers. Correct it in place; setup never overwrites a brain that exists.

Rust Zed extension for spec-lang editor support.

The gate is the repo root’s: `bin/check` (see the root `CLAUDE.md`).

## Structure

- `Cargo.toml`: separate extension crate and Zed API dependency.

## Conventions

- Treat this as an editor extension, not a runnable Cargo server.
- Keep its supported language-server integration aligned with the other editor clients.
