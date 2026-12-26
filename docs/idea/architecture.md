# Architecture

> established by the developerz.ai maintainer agent for the maintainers of this repository from what onboarding read and ran in this repo, then owned by
> its maintainers. Correct it in place; setup never overwrites a page that exists.

- `src/Cargo.toml` defines the Rust toolchain workspace. Checked programs flow through the interpreter and LIR into language-specific printers.
- `src/corpus/` supplies executable cross-language cases; `src/bin/corpus` compares engine and emitted behavior.
- `libs/` separates vocabulary and contracts from pretend behavior and real language runtimes.
- `scripts/gate/legs.ts` owns checks and their input boundaries. `.github/workflows/ci.yml` dispatches the shared gate rather than maintaining independent check implementations.
- `play/` hosts the interpreter in WebAssembly; `site/` assembles public documentation and examples.

## Limits

This survey did not exhaustively trace every crate dependency.
