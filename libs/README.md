# Libraries

What `use <name>;` loads when no module of the project has that name ([decision 008](../docs/decisions/008-libraries-ship-their-spec.md), [009](../docs/decisions/009-one-compiler-any-language.md)). The toolchain knows no library by name but `core`, which is part of it: everything below is read from these files.

`cli` is the one that [1.x promises](../docs/STABILITY.md) to keep as it is. Every other may change in a minor version, `game` and `http` too, and the changelog says what to change.

| Library | Adds |
|---|---|
| [`core`](core/README.md) | what every program has without a `use`: the members of the built-in types, `clock`, `random`, `tasks` and the faults a test can set |
| [`cli`](cli/README.md) | a program run from a shell: trigger `cli`, app notes `@bin` `@store`, handler `out` |
| [`game`](game/README.md) | a fixed-tick game with a window: kinds `component` and `system`, trigger `tick`, app notes `@bin` `@window`, an app shape, handlers `screen` `keys`; offers `cli`'s `out` |
| [`errors`](errors/README.md) | the kind `error`, with `@status` `@fix` `@retryable`: a refusal with a cause, a code and a status |
| [`infra`](infra/README.md) | the kinds `database`, with backups that a drill reads back, `service` and `network`; a cloud and a cluster that can go wrong |
| [`jobs`](jobs/README.md) | triggers of the calendar, `daily` and `cron`; what a task asks of its run, `run.attempt`, `run.due` and `run.key` |
| [`ml`](ml/README.md) | the kind `dataset`, with `@split`: rows to learn from and rows to judge on that share no key; `accuracy`, the effect `gpu` |
| [`vocab`](vocab/README.md) | what the template of a kind is written with: `given`, `path`, `raised`, `@when`; and what says by which parameter a call is known when it is asked twice: `@known_by`, `@only_asks` |
| [`control`](control/README.md) | the kind `controller` with `@period`, and the run of a plant under one: `control.simulate` |
| [`science`](science/README.md) | what moves by a law of motion: `science.solve` with a step of `verlet` or `rk4`, and `sin` and `cos` |
| [`fs`](fs/README.md) | the files of whoever runs the program: handler `fs`, pretends `Files` `Locked` |
| [`storage`](storage/README.md) | the kind `log`: what is written, what is on the disk, and what a power cut leaves |
| [`web`](web/README.md) | the kinds `entity`, rows of one shape, `query`, a question about them, and `page`, what is seen and can be pressed |
| [`http`](http/README.md) | an app that listens: triggers `http.get` to `http.delete`, and `http.bearer`, `http.cookie`, `http.header` that say who asks; its document in OpenAPI. And what a task asks of another machine: `http.call` |
| [`mobile`](mobile/README.md) | a program on a phone: `@sync`, rows that several devices change; trigger `location.update`, `@permission` |
| [`payments`](payments/README.md) | money from a card, once for a key, through a provider that may not answer |
| [`text`](text/README.md) | parts of a `Text` by position: `text.slice`, `text.splice` |
| [`kernel`](kernel/README.md) | code without an operating system below it: devices, `@on(irq(n))`, a bitmap, a ring between two contexts |
| [`desktop`](desktop/README.md) | a program in a window of its platform: trigger `key` |
| [`embedded`](embedded/README.md) | a program on a chip without an operating system: trigger `irq` |
| [`raylib`](raylib/README.md) | raylib 5.5's calls as `foreign` declarations; offers `game`'s `screen` and `keys` |

## One library

| File | Holds | Read as |
|---|---|---|
| `vocab.slg` | `kind` with the declarations a use stands for, `@allows(...) note` (a trigger with `@allows(on)`), `handler` with its operations and triggers, `type` and `fn` that these are made of, at most one `app` shape, `use other.word;` to offer another library's handler, note or kind | words: checked against. Whoever uses the library has them, and each `pub` type and `fn` here, by the bare name |
| `contract.slg` | ordinary declarations, `foreign` ones for a C library, and what the parts of a kind call when they run | the module `<name>`: `text.slice(...)` |
| `pretend.slg` | `handler Name(told: A = a, state: mut T = start) = { handler.op(x) -> reply; }` | what the engine runs for each operation in tests: the only one that needs to be told nothing, or the one a test names, `@given(Name(told: 3))` |
| `tests/` | the suite, a program that `use`s the library | `spec-lang test libs/<name>/tests`, and by [`src/bin/corpus`](../src/corpus/README.md) in every backend |
| `real/` | one runtime per language, over the app manifest ([`real/README.md`](cli/real/README.md)) | by a build |
| `README.md` | what it adds, ending with Limits | people and agents |

A program can call each operation of a handler by its name. One that has to stand behind a check takes a type which only that check makes and which is not `pub`: `http.answer` takes a `Permitted`, and no program can name one ([`http/contract.slg`](http/contract.slg)).

A library has a `vocab.slg` or a `contract.slg`; the rest where it needs it. `spec-lang explain <name>` and `spec-lang explain <word>` answer from these files: the first comment says what the library is for, each `@why` what a word means, and `tests/` shows a program that uses it: `tests/call.slg` for the word `http.call`, and for the library `http`, where it has at most 50 lines; else the smallest one there is. A program needs no library to add words: a module of it declares kinds, notes, triggers, handlers and pretends the same way, in any file, and `use that.module;` gives them to another.

## What an app shape asks for

`app Game(start: rule, @on(tick) tick: rule, pages: [rule, fn] = []);` says what an app of this library names: a declaration of a kind, a rule that carries a trigger of the library, or a list. A kind may be a library's too, its own or one of a library it uses: with `app Infra(services: [service] = []);`, `services: [Api]` names the use `service Api(..)`. Only a list may be left out, and it is empty then. `rules: [...]` goes with any shape.

## Where `use` looks

For `use cli;` with no module `cli` in the project, the first directory that holds `cli/vocab.slg` or `cli/contract.slg`, in this order:

1. `libs/` beside the project, then in each directory above it, nearest first (for `pocs/todo-app/src`: `pocs/todo-app/libs`, `pocs/libs`, then this directory);
2. each directory in `SPEC_LANG_LIBS`, separated like `PATH`;
3. the toolchain: every file of this directory that `use` or a build reads is in the binary, runtimes included, so it needs no checkout.

Nothing else is ever read: no install step, no code runs at load.

## Limits

- Steps 1 and 2 are a stopgap. A lock file with a commit and a hash per library ([35](../docs/idea/35-packages.md)) replaces them; until then, two checkouts can see different libraries under one name.
- `cli`, `game` and `raylib` are written for two POCs, `text`, `desktop`, `embedded`, `fs` and `kernel` for one example of the docs each. A second program of each kind will find what they lack.
- `cli`, `game` and `http` have a runtime for Rust, TypeScript, Ruby and C++, the first two lifted from one POC's hand-written backends; `desktop`, `embedded`, `fs`, `kernel` and `mobile` have none.
- A note may say that it stands on any kind. Only a runtime reads what it says, and the four that exist read the notes of an `app` alone.
- `@exposed` in an app shape is refused (`E-UNSUPPORTED`). So is a layout that is no device.
- An app that names a use of a kind which is neither a rule nor a `fn` runs on the engine alone: the LIR and the printers refuse it.
- A trigger that falls due by itself (`note daily(at: Time) = next_daily;`) takes times, numbers and values of a claimed type; a choice, as a day of the week, is refused. Its `fn` counts from the beginning of time and not from the time it is given, and leaves out no time on the way (`E-CLAIM-NEXT`); a test finds one that does not where it lets the time pass, by nine questions a ring, and a printed app does not ask twice.
