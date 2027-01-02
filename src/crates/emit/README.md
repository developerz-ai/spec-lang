# spec-lang-emit: what the printers share

A printer (`emit-rust`, `emit-ts`, `emit-ruby`, `emit-cpp`) turns the LIR into one language. What a program does is worked out in `spec_lang_lir::facts`; what is the same in every language's project is here; a printer keeps the spelling. Nothing here knows a library or a language by name.

## Order of work in a printer
1. `Facts::of(&lir)` once per program. Every question of the kind "can this fail, does it need the machine, does it write" is answered there; a printer has no analysis of its own.
2. Names: spell each declaration with `names`, made different with `distinct` or `Unique`.
3. Bodies: one `Scopes` per body, `Text` for expressions, `Marks` around declarations and statements.
4. A program: its files into a `Project`, `finish()`.
5. An app: `Runtimes::of` for the libraries, `AppModel::of` for the manifest, then 1 to 4.

## Ask `lir`, not the text
| Question | Answer |
|---|---|
| does it need the world or a handler | `facts.fns[f.index()].needs_machine()`, `facts.expr(e)`, `facts.check(&dty)` for a type's claims |
| can it fail, and how | `Effects.fails` (names), `stops`, `blocks`; `can_fail()` for what `else` handles, `halts()` for any end |
| may the arguments be evaluated in the target's own order | `any_order(&[Effects])` |
| does a type need a check | `facts.check_is_trivial(&dty)` |
| does a field need a pointer | `facts.is_boxed(ty, tag, field)` |
| does a rule need an undo | `facts.commit(rule)`: `ReadOnly`, `NoUndo`, `Undo` |
| can a call recurse | `facts.is_recursive(Callee::Fn(f))` |
| is a `var` ever assigned | `walk::locals(&stmts[i + 1..]).written`; `walk::assigned` goes by name and joins the locals of two blocks |
| does code after this statement run | `walk::diverges`; `walk::returns` for a `return` that leaves a loop's body |

## Modules
| Module | Use |
|---|---|
| `text` | `Text::new(s, prec)`, `Text::atom(s)`, `.at(min)` puts parentheses where needed; `indent` |
| `names` | `camel pascal snake kebab screaming`; `unreserved(name, WORDS)`; `Unique` for names in one place; `distinct(infos, join, spell)` for declarations; `state_names`; `type_word`, `value_word` for a helper per type |
| `scope` | `Scopes<T>`: `bind`, `bind_as`, `fresh`, `lookup`; `pop` frees a scope's names, `merge` keeps them taken |
| `library` | `Runtimes::of(&lir, &facts, app, "rust")`: `runner`, `others`, `executable`, `variables()`, `provider(role)`; `Runtime`: `get(key)`, `all(key)`, `files(into)` |
| `model` | `AppModel::of(&lir, &facts, app)`: types by index, rules, `fn`s, foreign declarations, states, notes |
| `project` | `Project`: `text`, `script`, `add`, `extend`, `finish`; `location(&lir, span)` for `todo/board.slg:16` |
| `marks`, `provenance` | which printed lines come from which declaration |

### Names
A reserved word gets `_` after it, and then it is a name like any other: a program may declare `new_` beside `new`. So take names through `Unique` or `distinct` after `unreserved`, not before. Two declarations spelled alike take their qualified names; no declaration's name depends on another's place in the file.

`join` is what stands before a number: `""` gives `base2`, `"_"` gives `base_2`.

### An app's libraries
`Runtimes::of` gives the libraries in this order, each once: the shape's, the notes', the triggers' of the rules the app reaches, the handlers' the program performs, those the program's `foreign` declarations name, and what their runtimes `require`. The handlers and foreign declarations are the whole program's, because a printed project holds the whole program.

A library's runtime is `real/<lang>/` in the library's directory, and has a `runtime.conf`:

| Key | Says |
|---|---|
| `entry` | the file the project loads the runtime by, when the language has no fixed one |
| `module` | what that file defines |
| `executable` | `note.param`, the app note whose text names the executable; without the note it is the app's name in kebab case. A library with this key can run an app |
| `starts` | with `executable`: the arguments by which the built executable does something at once and leaves no trace, `--help`. The project's `bin/check` starts it by them |
| `requires` | a role another runtime provides, or a library to bring along; may repeat |
| `provides` | a role it fills; may repeat. Every runtime fills the role of its library's name |
| `link` | what the build links |
| `package` | a package of the language's registry and its version, `ffi 1.17.4`; may repeat |
| `build` | a file the build runs or includes |
| `commands` | the trigger whose rules a shell calls, each by the text of its first argument, `cli` |
| `waits` | the directory of what only an app needs in which something waits. The project loads it by `index.ts`, `mod.rs`, `main.rb` or the `entry` in it. `.`: every app of this runtime stays, and all of it is for that |
| `calls` | the directory of what only an app needs that asks somebody outside: what makes the calls that `serves` says. Without it the runtime itself makes them; may repeat, and then the first has the entry |
| `stays` | `trigger.text`, `cli.serve`: a command that an app has itself which stays; may repeat |
| `paths` | the triggers whose first argument is a path from outside, `http.get http.post`. A declaration that the app names is then asked for, and `answers` says what of |
| `words` | those of them whose other parameters stand behind the path in words, `http.get` |
| `callers` | the triggers of a `fn` that is given a key and says whose it is, `http.bearer` |
| `keeps` | the app note without which nothing is kept between two runs, as somebody writes it who has no wish: `store(file(".{bin}.json"))`, `{bin}` being the executable. Of an app without the note `spec-lang build` says which states it forgets. Where the runtime that runs the app has no such key nothing is meant to stay, and nothing is said |
| `serves` | a handler of the library whose operations of kind `task` this runtime makes in an app, `http` ([how](../../../libs/cli/real/README.md#a-library-that-calls-the-outside)); may repeat |

An app without a shape is run by the library with an `executable` that no other such library `requires`: `http`, which builds on `cli`.

A line that starts with `#` is a comment. Any other key is `E-UNSUPPORTED`. So are a missing runtime, a role nobody provides, an app no library runs, a foreign symbol without `<library>#`, and an executable that is not a plain file name. Without the note, the executable is the app's name in kebab case.

`Runtimes::files` leaves out `runtime.conf`, dotfiles and every `README.md`, `waits` when nothing waits in the app, and `calls` when this runtime makes none of its calls; it keeps the executable bit. `takes` refuses two rules with one command, and a parameter of a command that no word says: a record, a list, a sum with data. An app in which something waits it refuses where the runtime that runs it has no `waits`, a rule has the command of `stays`, or a task has no note of `keeps`.

With `paths` (`paths.rs`) it refuses a second declaration at one path and method, one path with two names for a part, a parameter in a path or behind it that is no word, a `by` that a path has or that no caller says, and a `fn` that the app names and nothing asks for.

### The app as data
`AppModel::of` has `waits` for an app in which something waits, falls due, reads the clock, takes from chance or keeps a reply: the kernel's states, which a store keeps beside the app's, `falls`, whether the app can stay, and for each task the hash of what a pass evaluates by itself ([what waits](../../../libs/cli/real/README.md#what-waits)). `asks` are the operations that its tasks ask of the outside, each made by a runtime that `serves` its handler, and `journal` says by which types a store reads what the steps of a run gave. It refuses a task that a command calls, one that waits for the run of another, and a timer that the app does not name.

`AppModel` holds only plain data: no event and no trace. A rule the app names, or one with a trigger, must take and give plain data, and so must every state: otherwise `E-UNSUPPORTED` at the declaration. A rule that only other rules call is left out instead.

- `Callable.writes` and `reads` are what a call does, through everything it calls. `uses` is what the author wrote, for messages: `check` asks for `@uses` only on `pub` rules, so an empty one says nothing.
- `TypeShape.word` is different for each type of the model; `shown` is for messages.
- `fns` holds the `fn`s the app names, and those of one parameter whose type a foreign declaration takes: a library calls such a `fn` to name an asset.
- A note's text is the text itself. The escapes are read when the program is lowered; escape it again for the language it is printed in. `spec_lang_lir::print::text::note` gives a note as it is written.

`AppModel::answers`, where a runtime has `paths`: for each declaration that the app names, the errors that a call can end with and the schemas of its parameters and its result, and for each error with a status or data what they are (`errors.rs`). A schema is JSON Schema of what [the store](../../../libs/cli/real/README.md#the-store) writes (`schema.rs`), so whoever answers in JSON hands it on.

### Provenance
```rust
let printed = marks.around(Mark { level: Level::Decl, kind: "rule", decl, origin }, &item);
let taken = marks.take(&file_text)?;     // before the formatter
let formatted = format(&taken.text)?;
let lines = taken.place(&formatted)?;    // after it
project.add(provenance::file([(path, lines.as_slice())], &lir.checks));
```
`place` counts words (letters, digits, `_`), so a formatter may move anything else. One that adds, drops or cuts a word is an error. One `Marks` per file. A text literal must not hold a mark's characters raw: escape every `c` with `marks::is_mark(c)`.

`provenance.json` is `{"spans": [{"file", "start", "end", "level", "kind", "decl", "origin"}]}`, a span on a line; the `view` crate links a program's declarations to it ([`view/README.md`](../view/README.md)).

## What a printed gate asks
An app is printed with a `bin/check`, and whoever takes the code over has it as their gate. The legs `<poc>-apps` run it for every app of `pocs/`, in all four languages. Each builds the app and starts it, runs the program's checks and the tests of the libraries' runtimes. It is red for a check that is printed and not asked any more: the tests and laws that `provenance.json` names have to be among the answers of `bin/test`. And for one that failed, whatever `bin/test` ends with, and where the disk has no room for what it says. What reads the code differs by what the language has:

| Language | Style and lint | Types and warnings | Not in it |
|---|---|---|---|
| TypeScript | `biome check`, its recommended rules but those that judge the program and not how it is printed; a warning is an error | `tsc`, strict | |
| Rust | `clippy` on all targets: everything of the runtimes, and of the program what says how it is printed (`src/lints.rs` of the printer) | the compiler's; any warning of either is an error | `cargo fmt --check`: the printer lays out with `prettyplease`, which `rustfmt` would change |
| C++ | `clang-format --Werror` | `-Wall -Wextra -Wpedantic -Werror`, but for what a program may mean: a value compared with itself, a comparison that is always so, a call without end | `clang-tidy` |
| Ruby | | `ruby -wc` on every file, and no warning while the checks and the tests run | a linter: no `rubocop` |

The leg `printed` plants mistakes in a printed app, one at a time, and holds each gate to a sentence that names the place ([`scripts/printed/`](../../../scripts/printed/README.md)).

What it does not see:
- **A runtime that was changed by hand**, where no test of the runtimes and no check of the program meets the change. Nothing in a project says what the printer wrote: print it again, and `git diff --exit-code` says what differs.
- **A check written by hand that never ends.** It has no limit of time. The printed ones end, for the runtimes count their turns.
- **A test of a runtime taken out of its file.** A file that is gone is seen.

The checks of a program printed with `--tests` have no such gate, so the judge asks these tools about every program of the corpus and of the hunt ([what a strict reader says](../../../scripts/corpus/README.md#what-a-strict-reader-says)).

## Limits
- **That a printed project passes its own gate is measured, not guaranteed.** Of 300 random programs, `src/bin/hunt --only 0` to `299`, every one that the checker takes does in all four languages (2026-12-25), and so does every program of the corpus and every app of `pocs/`. Others were asked about once, on the same day: 995 as TypeScript, 995 as Ruby and 120 as C++, and every one passed; 749 as Rust, of which two did not build and three met a rule of `clippy`, each mended since. The hunt asks others every week.
- A `Mark` names a declaration and a level, not the strategy that printed it.
- `Facts` say what can happen, never that it does: `stops` is true of every `Int` addition, because a sum can leave the range.
- A `foreign` declaration's library is found beside a library the program `use`s; a program without any has no place to look.
