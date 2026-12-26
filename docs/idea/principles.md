# Principles

> established by the developerz.ai maintainer agent for the maintainers of this repository from what onboarding read and ran in this repo, then owned by
> its maintainers. Correct it in place; setup never overwrites a page that exists.

- Keep the interpreter authoritative; compare printed behavior with `src/bin/corpus`.
- Make unsupported behavior an explicit refusal, not a guessed interpretation.
- Keep one gate in `scripts/gate/legs.ts`; share it between local checks and CI.
- Keep language design grounded in `docs/idea/01-language-card.md`; record one-way decisions in `docs/decisions/`.
- Keep generated examples reproducible and measurements honest, as required by `CLAUDE.md`.

## Limits

Principles describe repository rules, not a claim that all checks passed in this run.
