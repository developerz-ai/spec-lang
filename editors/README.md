# Editor support

A language server for `.slg` files, and what each editor needs to use it: colours, folding, indentation, snippets, a place for checks. Nothing here is published: each part installs from a checkout of this repository, and the commands below run from its root.

| Path | Holds | For |
|---|---|---|
| `vscode/` | an extension: the client of the language server, the test explorer, diagrams, a walkthrough, a TextMate grammar and one more for fences in Markdown, brackets, indentation, snippets | VS Code and editors that take its extensions |
| `tree-sitter-slg/` | a tree-sitter grammar with its generated parser, and the queries that the editors below share | Neovim, Helix, Zed |
| `neovim/`, `helix/`, `zed/` | a plugin, the queries, an extension | each editor by its name |
| `fixtures/`, `test/`, `bin/check`, `latency.ts` | a file with every form of the [language card](../docs/idea/01-language-card.md), the tests, a clock for the server | working on the above |

## What works where

| | VS Code | Neovim | Helix | Zed, [not tried](#limits) |
|---|---|---|---|---|
| **Errors, lints and red checks** while you write | yes | yes | yes | yes |
| **Edits that mend** a mistake, one or all of its kind | yes | yes | yes | yes |
| Hover, definition, references, rename, formatting, outline, completion, signature help | yes | yes | yes | yes |
| Names of all open projects | yes | yes | yes | yes |
| The run that breaks a law, told as a story | on hover, and beside the text | on hover | on hover | on hover |
| Uses of the name under the cursor | yes | `document_highlight()` | `space h` | yes |
| Names coloured by what they mean | yes | yes | no: by syntax | no: by syntax |
| Types, parameters and effects between the words | yes | from 0.10, not tried | `display-inlay-hints` | `inlay_hints` |
| Who calls whom | yes | `incoming_calls()` | no | no |
| A line above each check that runs it | yes | `codelens` | no | no: a button at the check runs `spec-lang test` |
| Folding | by the server | by tree-sitter | no | by indentation |
| Selection that grows | by the server | no | by tree-sitter | by tree-sitter |
| Text objects | no | with a plugin that reads them | yes | yes |
| Links from a `use` to its file | yes | no: definition goes there | no: likewise | no: likewise |
| Indentation, brackets, comments | yes | yes | yes | yes |
| `slg` fences in Markdown | yes | with the Markdown parser | yes | yes |
| Every check in a tree, run from there, with coverage | yes | no | no | no |
| Diagrams, walkthrough, `spec-lang test` as a task with its problems | yes | no | no | no |

The column of Zed says what its documentation promises for what is here; nobody has run it.

## The language server

`spec-lang lsp` speaks the [Language Server Protocol](https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/) 3.17 on standard input and output. The editors below start it by its name, so it has to be on the `PATH`:

```bash
cargo install --locked --path src/crates/cli
spec-lang doctor   # it is there, and so are the compilers a build needs
```

| It gives | What |
|---|---|
| Diagnostics | errors and lints at each change, for the text the editor has. When a file is opened or saved every check is run too, and a red one shows where it failed as soon as it is found; a check whose inputs are as they were comes from the cache. A broken law shows the world it starts in, the calls, the one that broke it and what that changed. The code leads to its page |
| Code actions | the edits a diagnostic brings, among them the arms a `match` lacks; for a red check the edits that were run and make it green, some moments after it turned red; `Mend all .. in this file`, and `source.fixAll` for whoever mends on saving. For a broken law `Keep this run as a test`, which puts the counterexample below it. At a hole, `?price`, the search for bodies that pass every check, and then each of them and a row for each answer where they differ. At the name of a `fn` or a rule, the rows that pin its edges; at the name of a declaration, its move to another module of the project, with every word that names it. Whether the program still checks there is asked when somebody picks it, and not at every move of the cursor: where `spec-lang edit` refuses the move, nothing is written and the editor shows why |
| A line above each check | how the `@cases`, the test or the law below it do: `passes, sampled(200 ..)`, `1 of 3 checks fails`. Choosing it runs them now, on the text as it stands, saved or not |
| Hover | a declaration, its `@why`, how many checks reach it and how many declarations name it; for a local its type and the line that declares it, for a field or a parameter that line; for a member, `tasks.size`, its type. At a red check the run that makes it so, step by step |
| Definition, references, highlights | declarations, modules, variants, fields, parameters, locals; also the state in `w.tasks` of a trace and the argument in `s.event.no`. A highlight says whether the word writes |
| Call hierarchy | who calls a `fn`, a rule, a task or an event, tests and laws too, and what it calls |
| Rename | the one of [`spec-lang edit`](../src/README.md#editing): every file, and refused where a word would then mean something else or the program would not check any more: `by` is who calls. The lock file of a project that has one is changed with it: save it too |
| Semantic tokens | each name by what it means. `static` is a state, `modification` a word that writes and the name of a rule, `defaultLibrary` what a library or the language gives |
| Inlay hints | the type of a `let` or a `for` that writes none and does not say it, the parameter of an argument that is not called like it, the `@uses` of what writes none. The editor can write the first and the last into the text |
| Signature help | what a call takes, of a declaration, a variant, a handler or a member of a value, and which of it is next; also while the text does not parse |
| Completion | the names that mean something at a place, the kinds where a declaration begins, those of the used libraries too, the notes after `@`, modules in a `use`; after a dot the members of the type that stands before it, with their form, also while the line lacks its end |
| Formatting | the one layout, as `spec-lang fmt` |
| Outline, workspace symbols | what a text declares, and what all open projects do, by some letters of the name |
| Folding, selection, links | brackets, declarations, comments, the `use` items, `// #region`; a selection grows from the word to the declaration; a `use` leads to its file |

The project of a file is the nearest directory upward with a `spec-lang.lock`, which `spec-lang init` makes. Without one it is the directory, no higher than the folder that is open, in which the modules are that the files beside it `use`.

## VS Code

```bash
(cd editors && bun install && cd vscode && bunx @vscode/vsce@4.1.1 package --out spec-lang.vsix)
code --install-extension editors/vscode/spec-lang.vsix && rm editors/vscode/spec-lang.vsix
```

Reload the window. After a pull, do it again. When the server is not on the `PATH`, the setting `spec-lang.server.path` says where it is. *Welcome: Open Walkthrough..* has the first minutes with spec-lang. The extension reaches no network.

| Beside what the server gives | How |
|---|---|
| Test explorer | every row, test, property and law by module, as the server ran them or when you run them; *Which ways no check went* is the run with coverage: bodies, guards, `if`, `while` and arms |
| `spec-lang: Show a diagram of the program` | modules, calls, effects, states, types, tests as sequences. A box leads to its declaration |
| `Show the run that breaks this`, an action at a red check | the story of it, as Markdown beside the text |
| `spec-lang: New project` | `spec-lang init` in a directory of your choice |
| Tasks | `spec-lang: test`, with coverage, and `fmt --check`; the problem matcher `$spec-lang` reads what they say |
| Colours without the server | a kind and the name it declares, also a kind a library adds; notes; texts with their `{expr}`; numbers with units; keywords; marked as an error: a text that never ends, an escape or `{` that means nothing, a bare `..`, a character the language does not have |
| `slg` fences in Markdown | the same colours |
| Typing | brackets and quotes close, also `{` inside a text; Enter indents after an open bracket and after a `=` that ends its line |
| Snippets | type the prefix: `rule` `law` `cases` `test` `record` `sum` `claim` `state` `match` `error` `task` `event` `app`. Left at their defaults, they fit together as one small program |

To mend on saving what has only one answer:

```json
"[slg]": { "editor.formatOnSave": true, "editor.codeActionsOnSave": { "source.fixAll": "explicit" } }
```

## Neovim

Needs a C compiler and Neovim 0.9 or newer. `editors/neovim/` is a plugin; what it lacks is the parser:

```bash
mkdir -p editors/neovim/parser
cc -O2 -shared -fPIC -I editors/tree-sitter-slg/src editors/tree-sitter-slg/src/parser.c -o editors/neovim/parser/slg.so
```

```lua
-- init.lua, with the full path of your checkout, before `filetype plugin on` if you have that
vim.opt.runtimepath:prepend("/path/to/spec-lang/editors/neovim")
```

A `.slg` buffer then has colours, folds (all open), indentation, `gc` where your Neovim has it, and the server when `spec-lang` is on the `PATH`. `vim.lsp.buf.hover()`, `.definition()`, `.references()`, `.rename()`, `.code_action()`, `.format()`, `.signature_help()`, `.incoming_calls()` and `.workspace_symbol()` ask it, `vim.lsp.codelens.run()` runs the check of a line; `:help lsp` has their keys. From 0.10 on, `vim.lsp.inlay_hint.enable()` shows the hints.

## Helix

Add this to `~/.config/helix/languages.toml`, with the full path of your checkout:

```toml
use-grammars = { only = ["slg"] } # what `--grammar build` builds; the grammars Helix came with still load

[[language]]
name = "slg"
scope = "source.slg"
injection-regex = "slg"
file-types = ["slg"]
comment-token = "//"
indent = { tab-width = 2, unit = "  " }
roots = ["spec-lang.lock"]
language-servers = ["spec-lang"]

[language-server.spec-lang]
command = "spec-lang"
args = ["lsp"]

[[grammar]]
name = "slg"
source = { path = "/path/to/spec-lang/editors/tree-sitter-slg" }
```

```bash
mkdir -p ~/.config/helix/runtime/grammars ~/.config/helix/runtime/queries
ln -s "$PWD/editors/helix/queries/slg" ~/.config/helix/runtime/queries/slg
hx --grammar build && hx --health slg
```

`mif`, `maf` select the body and the whole of a declaration, `mia` a parameter, `mit` a type, `miT` a test. Helix does not fold.

## Zed

Zed builds the extension itself; it needs [Rust from rustup](https://zed.dev/docs/extensions/developing-extensions). Run `zed: install dev extension` and choose `editors/zed`. It gives colours, outline, brackets, text objects and the server when `spec-lang` is on the `PATH`; what has checks of its own has a button that runs them.

## Working on it

`editors/bin/check` is the gate; it needs bun, uv and a C compiler.

| Change | Then |
|---|---|
| the server, `src/crates/lsp` | `bin/test lsp`; `bun editors/latency.ts <file.slg> <spec-lang>` times what an editor waits for |
| `vscode/src/` | `bun run build` in `editors/` writes `vscode/dist/`, which is not committed; `vsce package` does it too |
| `vscode/syntaxes/*.json` or `queries/highlights.scm` | `bun test` in `editors/`; when the snapshot differs, read the difference, then `bun test -u` |
| `tree-sitter-slg/grammar.js` | `bun run generate` in `editors/` rewrites `src/`, which is committed because editors build it. Zed builds it from a commit: [`zed/extension.toml`](zed/extension.toml) names it |
| a query | `tree-sitter-slg/queries/` has those that more than one editor reads, each capture under the name of each; what one editor reads alone stands with it. The others are links |
| the [grammar](../docs/idea/25-grammar.md) | both grammars. The tests read the language's tokens and keywords from that page |

What the tests hold both grammars to, over every `.slg` file and every `slg` fence of this repository:

- each token of the language gets a colour of its kind, and white space is all that gets none;
- the tree-sitter parser finds no error where the reference grammar finds none, and one in each program kept to show a parse error, but for the four [under Limits](#limits);
- each word has, in the TextMate grammar, the role the tree-sitter parser gives it: kind, declared name, parameter, field, keyword, plain name;
- in 19 common VS Code themes, no role has the colour of plain text.

## Limits

- **Neither grammar reads what a literal stands for.** An escape or a prefix that the language does not have (`E-PARSE-LEX/bytes-escape`, `E-PARSE-LEX/theirs`), and a text inside the braces of a text (`E-PARSE/text-inside-a-text`, `E-PARSE/text-inside-an-argument`), are coloured as texts, without an error: the server says what is wrong.
- **After a dot it can know too little.** Where the program does not load even with the line completed, because of a mistake in another place, it offers every field of the program and every member of the built-in types.
- **A line above a check speaks of the checks that stand on the declaration below it**, not of all that reach it: hover counts those.
- **A trace that has begun runs to its end**, also when the text changes under it: beside the server, and nobody hears of it. No other is begun, and no other edit is tried that may mend a check. The search for what no check reaches, and for the calls at the edges of a declaration, does not end early.
- **One error in a project stops what needs the whole of it.** While a text does not load, hover, definition and references answer for the parts that are as they were when it last did, and rename waits.
- **Without a `spec-lang.lock` the project is guessed**, from the `use` of the files in one folder. Where those use nothing of the project, the folder is taken for all of it, and a rename or a move does not reach the files above. `spec-lang init` writes the lock file.
- **Files only.** A document that was never saved and a fence in Markdown have no server.
- **The TextMate grammar reads one line and guesses from the neighbours of a word.** It is wrong where only a parser can tell:
  - a form broken between its words (a kind on one line and its name on the next, a `.` at the end of a line) loses the colour of its role;
  - a parameter without a type looks like any other name after a note or at the start of a line.
- **It knows no names.** `Int`, `List` and the other core types are a fixed list, so a type of your own with such a name looks like the core one. The brackets of `(0, 1)[m/s]` look like an index; those of `9.81[m/s²]` are a unit. A `{name}` in a `@why` is coloured, and the checker refuses it.
- **A name that begins with a capital letter beyond `A` to `Z`** (`Şekil`) has no colour in Neovim, Helix and Zed: a query has no word for a capital letter that all of them know.
- **Names in rare characters differ.** VS Code's regular expressions have their own idea of a letter: it takes a combining accent into a name, which the language does not, and misses `½` and letters newer than its tables.
- **Texts with a prefix** (`url"..."`) are shown without interpolation: no document says they have any.
- **tree-sitter accepts a little more than the language**: a quote inside `{...}` of a text, some words that touch, and a word of the grammar in the place of a name, which is no name (`fn f(in: Int)`, `E-PARSE/true-and-false`). `bin/slg-check` is the judge of form.
- **Tried by hand, not by the gate**, on Linux: the packed extension in VSCodium 1.143, the plugin in Neovim 0.9.5, the lines above in Helix 25.07.1. The oldest VS Code that the manifest names, 1.91, was not tried, nor were the newer Neovims. **Nothing of Zed was run**: its extension compiles to WebAssembly and its queries fit the grammar, and that is all that is known.
- The npm package `tree-sitter-cli` downloads its program from GitHub when it is installed: the version is pinned, the file's hash is not.
