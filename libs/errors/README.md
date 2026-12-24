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
| `Taken.cause(7, until: ..)` | the text behind the `=` | |
| `Taken.fix(7, until: ..)` | the text of `@fix` | not there |

`errors.status_of(sites)` ([`contract.slg`](contract.slg)) is that default. Everything is ordinary spec-lang, so every backend prints it and no runtime is needed.

## Limits

- [`http`](../http/README.md) answers with the status, the name and the data, not with `code`, `cause` or `fix`; `cli` prints an error by its name.
- `@retry` does not read `@retryable`; a program writes `on:`.
- The code has the name in it, so a rename changes it. Nothing keeps the old one as an alias.
