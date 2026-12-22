# `cli` runtimes

One directory per language: `rust`, `ts`, `ruby`, `cpp` ([decision 009](../../../docs/decisions/009-one-compiler-any-language.md)).

## What a runtime implements

It reads the **app manifest** `spec-lang build` emits beside the program's code: the app, its library notes with their arguments by parameter name, its rules with their parameters, types and triggers. The program's code is printed from the LIR; the runtime adds:

| From the manifest | The runtime does |
|---|---|
| each rule with trigger `cli(command)` | a command `<bin> command ...`; parameters become arguments by the derivation table of the [card](../../../pocs/todo-app/docs/cli-vocabulary.md); `--help` lists every command |
| `@bin(name)` | the executable's name |
| `@store(file(path))` | load [the store](#the-store) before the rule, one lock around it, an atomic replace after it; an unreadable one exits 3 and is never written over |
| a refusal `fail E` | `error: E` on standard error, exit 1; a usage error exits 2 |
| handler `out`: `line(text)` | one line on standard output, sent only after the rule commits |
| handler `out`: `text` | in the printed tests, every line sent in that test, each ending in a newline |

The arguments and messages are the [contract](../../../pocs/todo-app/docs/contract.md)'s. A runtime is right when the program's own checks, printed with it, report what `spec-lang test` reports, check by check, and when the POC's parity suite passes.

## The store

One format, so that the app of one language reads what another wrote. `src/corpus/app-store` plays the same app in every language against the same bytes.

**Which states.** Those of the modules that hold a rule the app can reach: only a rule of its own module writes a state, so every other keeps its initial value in any run of the app. `AppModel.states` (`src/crates/emit/src/model.rs`) says which and by which key; a runtime takes both from the manifest. The key is the state's name, or its whole path (`shelf.books.count`) when two stored states share the name, or when it is `version`.

**Where.** At the path of `@store`, from the working directory, or where the variable `<BIN>_STORE` says when it is set and not empty: `BOOK_SHELF_STORE` for `@bin("book-shelf")`. A message names the path as it was given. An app without `@store` keeps nothing, whatever the variable says: each run begins at the first value of every state.

**The lock.** `flock(2)` on `<path>.lock`, which is created when missing and never deleted: shared for a rule that only reads, exclusive for one that writes, held from before the read until after the write. A command tries without blocking for up to 30 s and then ends with `error: Contended` and exit code 1, having changed nothing. The pause between two tries is 1 ms at first and twice as long each time, up to 50 ms; of each a random part is slept, from half to all, so that those who wait do not all try at once. The same rule in every language, since programs of all of them wait for one lock.

**The document.** `{"version":1,<states>}` and a line feed: first the states that are not a `List`, a `Set` or a `Map`, then those that are, each group in declared order. No other white space.

| Type | JSON |
|---|---|
| `Int`, a range | a number without a fraction or an exponent, at most 2^53 either way; a larger value is `full` |
| `Text` | a string: `\"`, `\\`, and U+0000 to U+001F as `\u000a` with small hex digits; everything else raw UTF-8 |
| `Bool`, `()` | `true` or `false`; `null` |
| a sum | `"Name"` for a variant without data, else `{"Name":{<field>:<value>}}` |
| a record | an object of its fields, in declared order |
| `Option[T]` | `null` or the value; where `T` is itself an `Option` or `()`, `null` or `{"some":<value>}` |
| `List`, `Set`, a tuple | an array; a `Set` ascending |
| `Map[K, V]` | an array, ascending by key: of the values, when `V` is a record whose first field is declared of type `K` and every value holds its own key there; else of `[<key>,<value>]` |
| an alias, a claim | as the type it names |

**Read.** Any valid JSON of that shape, whatever its white space, the order of its keys and entries, and its escapes. A `Map` of such records takes values and pairs. No key twice in an object, no value twice in a `Set`, no key twice in a `Map`; every value is of its declared type, claims included; every law that [binds a stored world](../../../src/crates/lir/README.md) holds, the states that are not in the file at their initial value.

**Refused**, with exit code 3, and the file stays as it is:

| The file | Message after `error: store <path>: ` |
|---|---|
| holds a state the app does not store: the first in the file | `unreadable: unknown state "x"` |
| lacks a state the app stores: the first in the order above | `unreadable: no state "count"` |
| is anything else but such a document | `unreadable` |

A document has at most 64 arrays and objects one in another. A world that needs more is not written, as one with a larger `Int` is not: `error: store <path>: full`, and the file stays as it is.

The first two ask for a document that is JSON and whose `version` is 1, and go before any look at a value. They are another app of the same program, or another version of this one: what it wrote is not this app's to drop.

## Limits

- The manifest's shape is each printer's own data; the LIR fixes what it carries, not how a runtime reads it. The four runtimes were lifted from the todo POC's hand-written backends, so a second `cli` program will find what they lack.
- A state added, renamed or taken away makes the old file one of another version: refused by name, and nothing here moves it over.
- A `Shape` of the app model is what a store can hold: a state of another type (`Time`, `Decimal[2]`, `Bytes`) refuses the app with `E-UNSUPPORTED`.
