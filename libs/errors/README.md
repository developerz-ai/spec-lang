# `errors`

A refusal the caller can act on ([29](../../docs/idea/29-first-vocabularies.md#errors)). `use errors;` gives one kind and three notes:

```slg
use errors;

@status(409)
@fix("wait until {until}, or hold another seat")
@retryable
error Taken(seat: Int, until: Time) = "seat {seat} is held until {until}";

test whoever_is_refused_knows_what_to_do = {
  assert Taken.fix(7, until: 10min) == "wait until 10min, or hold another seat";
  assert Taken.status == 409 and Taken.retryable;
}
```

`fail Taken(7, until: 10min)` raises it, and one whose data may be left out stands behind the `else` of a guard: `@guard(open else Closed)`. Whoever answers with it asks:

| Part | Is | Without its note |
|---|---|---|
| `Taken(seat, until: ..)` | the error, a record of its data | |
| `Taken.code` | `"seats.Taken"`, the module and the name | |
| `Taken.status` | what `@status` says, 400 to 599 | by where the program raises it: 404 for an `@access`, 409 for a guard and for a `fail` in a body |
| `Taken.retryable` | whether it has `@retryable` | `false` |
| `Taken.cause(7, until: ..)` | the text behind the `=`: the sentence of the error | |
| `Taken.fix(7, until: ..)` | the text of `@fix` | not there |

**Whoever is refused reads the sentence**, in an app printed in any language: at a shell `error: Taken: seat 7 is held until 10min`, from a server as `why` ([`http`](../http/README.md#what-an-answer-is)). `run` and `story` say it too. So it is made of the data of its error and of constants, and of nothing that has a label ([decision 022](../../docs/decisions/022-an-error-says-its-sentence.md)):

| Refused | Code |
|---|---|
| a sentence that reads a state or asks a handler | `E-EFFECT-KIND` |
| a sentence with a `@pii` or `@secret` value in it | `E-LABEL-FLOW` |
| data with a `@secret` in it: a field, its type, or what that holds | `E-LABEL-FLOW`, where the error is declared |

`errors.status_of(sites)` ([`contract.slg`](contract.slg)) is that default. Everything is ordinary spec-lang, so every backend prints it and no runtime is needed.

## Limits

- [`http`](../http/README.md) answers with the status, the name, the data and the sentence, not with `code` or `fix`; `cli` prints the name and the sentence.
- A sentence that stops, `"{cents.div(among, floor)}"` with nobody there, is left out and nobody is told: only a test that asks for `Taken.cause(..)` finds it.
- An app takes one error of a name: where two modules have a `Taken` that a call can end with, and one has a sentence, `spec-lang build` refuses it.
- `@retry` does not read `@retryable`; a program writes `on:`.
- The code has the name in it, so a rename changes it. Nothing keeps the old one as an alias.
