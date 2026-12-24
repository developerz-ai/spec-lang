# Architecture

> established by the developerz.ai maintainer agent for the maintainers of this repository from what onboarding read and ran in this repo, then owned by
> its maintainers. Correct it in place; setup never overwrites a page that exists.

The engine is the meaning; printers must match it check by check. `src/crates/{syntax,ir,types,check}` parse, lower and check; `src/crates/{engine,testing,cache}` run laws and sampling; `src/crates/lir` is the printers' API, read by `src/crates/emit-{rust,ts,ruby,cpp}`. `src/crates/{verbs,cli,mcp,lsp,play}` are surfaces. No model runs in the build (`docs/decisions/002-no-model-in-the-build.md`); libraries ship their spec (`docs/decisions/008-libraries-ship-their-spec.md`). `scripts/gate/legs.ts` is the gate table shared by `bin/check` and `.github/workflows/ci.yml`. Details: `src/README.md`, `docs/idea/10-compiler-and-ir.md`, `docs/idea/11-backends-and-parity.md`.

## Limits

Crate names are a map, not a contract; the code and the linked design pages are authoritative.
