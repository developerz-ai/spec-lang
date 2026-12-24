# Data model

> established by the developerz.ai maintainer agent for the maintainers of this repository from what onboarding read and ran in this repo, then owned by
> its maintainers. Correct it in place; setup never overwrites a page that exists.

One declaration shape: `{@note(args)} [pub] kind Name[generics](data) -> Result = body` (`docs/idea/01-language-card.md`). Core kinds include `type`, `const`, `state`, `fn`, `rule`, `task`, `event`, `flow`, `test`, `law`; notes carry claims and policy, `( )` carries data. A rule is `state + event -> new state + effects + reply`, atomic. Types, units and claims: `docs/idea/03-types-and-claims.md`; core signatures: `docs/idea/28-standard-library.md`; grammar: `docs/idea/25-grammar.md`.

## Limits

Kinds listed here are the core set; what the engine runs is listed in `docs/idea/README.md#what-runs`.
