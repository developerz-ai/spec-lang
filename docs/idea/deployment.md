# Deployment

> established by the developerz.ai maintainer agent for the maintainers of this repository from what onboarding read and ran in this repo, then owned by
> its maintainers. Correct it in place; setup never overwrites a page that exists.

No services: `spec-lang test` runs in memory with no database, disk or network; the playground is one self-contained page built by `play/bin/build`. CI is `.github/workflows/ci.yml`, whose scope job hashes each leg's inputs from `scripts/gate/legs.ts`, builds the toolchain once, and gates on the final `check` job. CI pins Rust via `rust-toolchain.toml` (1.100.1), Ruby 4.0, nextest 0.9.152 and clang-format 22.1.8; a leg needing std::expected uses Clang 20. Releases are built and installed by `scripts/release/` and `.github/actions/setup/action.yml`. Local gate: `bin/setup` then `bin/check`.

## Limits

Tool versions are what CI pins at the date above; the pinned files are authoritative when they move.
