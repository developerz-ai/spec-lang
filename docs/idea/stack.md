# Stack

> established by the developerz.ai maintainer agent for the maintainers of this repository from what onboarding read and ran in this repo, then owned by
> its maintainers. Correct it in place; setup never overwrites a page that exists.

Toolchain in Rust via Cargo (`src/Cargo.toml`, `rust-toolchain.toml`, 1.100.1), tests with cargo-nextest; gate and scripts in Bun/TypeScript (`scripts/package.json`, `.bun-version` 1.5.0), lint with biome and tsc; grammar check with uv + Python (`scripts/slg/check.py`); editors use tree-sitter and a VS Code extension (`editors/package.json`); playground compiles Rust to wasm32 (`play/package.json`, `play/bin/build`); POC backends build Rust, Bun, Ruby and C++ (`pocs/*/poc.json`).

## Limits

Versions are those of this snapshot; the pinned manifests and `bin/setup` decide what runs here.
