# `vocab`

What the template of a `kind` is written with ([09](../../docs/idea/09-vocabularies.md#a-kind-is-a-template)). A library or a module that declares a kind says `use vocab;`; a program that only uses kinds does not.

| Word | Answers, when a use is opened |
|---|---|
| `given(note)` | whether the use has the note, one that `@allows` the kind |
| `path(this)` | the module and the name of the use, `"seats.Taken"` |
| `raised(this)` | where the program raises this error: a set of `"access"`, `"guard"` and `"fail"` |
| `@when(p)` | the use has this part only where `p`, made of what is known, holds |

Each is bound to a meaning of the toolchain by its symbol (`foreign expand "given"`), so another library could give it another name. Only a template calls them.

## Limits

- `@each`, `@requires`, `@explain`, `@reads`, `@writes`, `@bridges` and `@repeats` of the design are not here.
- `raised` sees a guard and a `fail` in a rule or a function of the program, each by the name of the error. An error that only reaches the caller through a value, `Err(e)`, is not seen.
