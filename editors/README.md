# Editor support

Colours, folding and snippets for `.slg` files and for `slg` fences in Markdown. Nothing here is published: each part installs from a checkout of this repository, and the commands below run from its root.

| Path | Holds | For |
|---|---|---|
| `vscode/` | an extension: a TextMate grammar, one more for fences in Markdown, brackets, indentation, comments, snippets | VS Code and editors that take its extensions |
| `tree-sitter-slg/` | a tree-sitter grammar with its generated parser, and highlight, fold and injection queries | Neovim, Helix |
| `fixtures/`, `test/`, `bin/check` | a file with every form of the [language card](../docs/idea/01-language-card.md), and the tests | working on the two above |

## VS Code

```bash
(cd editors/vscode && bunx @vscode/vsce@4.1.1 package --out spec-lang.vsix)
code --install-extension editors/vscode/spec-lang.vsix && rm editors/vscode/spec-lang.vsix
```

Reload the window. After a pull, do it again.

| Works | How |
|---|---|
| Colours | a kind and the name it declares, also a kind a library adds; notes; texts with their `{expr}`; numbers with units; keywords only where they are keywords |
| Marked as an error | a text that never ends, an escape or `{` that means nothing, a bare `..`, a character the language does not have |
| `slg` fences in Markdown | the same colours |
| Typing | brackets and quotes close, also `{` inside a text; Enter indents after an open bracket and after a `=` that ends its line |
| Snippets | type the prefix: `rule` `law` `cases` `test` `record` `sum` `claim` `state` `match` `app`. Left at their defaults, they fit together as one small program |

## Neovim

Needs a C compiler and Neovim 0.9 or newer.

```bash
site=~/.local/share/nvim/site
mkdir -p $site/parser $site/queries
cc -O2 -shared -fPIC -I editors/tree-sitter-slg/src editors/tree-sitter-slg/src/parser.c -o $site/parser/slg.so
ln -s "$PWD/editors/tree-sitter-slg/queries" $site/queries/slg
```

```lua
-- init.lua
vim.filetype.add({ extension = { slg = "slg" } })
vim.api.nvim_create_autocmd("FileType", {
  pattern = "slg",
  callback = function()
    vim.treesitter.start()
    vim.bo.commentstring = "// %s"
    vim.wo.foldmethod = "expr"
    vim.wo.foldexpr = "v:lua.vim.treesitter.foldexpr()"
  end,
})
```

## Helix

Add this to `~/.config/helix/languages.toml`, with the full path of your checkout:

```toml
use-grammars = { only = ["slg"] } # what `--grammar build` builds; the grammars Helix came with still load

[[language]]
name = "slg"
scope = "source.slg"
file-types = ["slg"]
comment-token = "//"
indent = { tab-width = 2, unit = "  " }

[[grammar]]
name = "slg"
source = { path = "/path/to/spec-lang/editors/tree-sitter-slg" }
```

```bash
mkdir -p ~/.config/helix/runtime/grammars ~/.config/helix/runtime/queries
ln -s "$PWD/editors/tree-sitter-slg/queries" ~/.config/helix/runtime/queries/slg
hx --grammar build && hx --health slg
```

Fences in Markdown are coloured too. Helix does not fold.

## Working on it

`editors/bin/check` is the gate; it needs bun, uv and a C compiler.

| Change | Then |
|---|---|
| `vscode/syntaxes/*.json` or `queries/highlights.scm` | `bun test` in `editors/`; when the snapshot differs, read the difference, then `bun test -u` |
| `tree-sitter-slg/grammar.js` | `bun run generate` in `editors/` rewrites `src/`, which is committed because editors build it |
| the [grammar](../docs/idea/25-grammar.md) | both grammars. The tests read the language's tokens and keywords from that page |

What the tests hold both grammars to, over every `.slg` file and every `slg` fence of this repository:

- each token of the language gets a colour of its kind, and white space is all that gets none;
- the tree-sitter parser finds no error where the reference grammar finds none, and one in each program kept to show a parse error;
- each word has, in the TextMate grammar, the role the tree-sitter parser gives it: kind, declared name, parameter, field, keyword, plain name;
- in 19 common VS Code themes, no role has the colour of plain text.

## Limits

- **Form only.** There is no language server: no diagnostics, no completion of names, no jump to a declaration. `spec-lang test` finds the errors.
- **The TextMate grammar reads one line and guesses from the neighbours of a word.** It is wrong where only a parser can tell:
  - a keyword used as a name where an operand starts (`x == match then 1`, `in (a)`) or as a kind (`let storage;`) keeps the colour of a keyword;
  - a keyword that touches the next word (`a elseb`, which the language reads as `a else b`) looks like a name;
  - a form broken between its words (a kind on one line and its name on the next, a `.` at the end of a line) loses the colour of its role;
  - a parameter without a type looks like any other name.
- **It knows no names.** `Int`, `List` and the other core types are a fixed list, so a type of your own with such a name looks like the core one. The brackets of `(0, 1)[m/s]` look like an index; those of `9.81[m/s²]` are a unit. A `{name}` in a `@why` is coloured, and the checker refuses it.
- **Names in rare characters differ.** VS Code's regular expressions have their own idea of a letter: it takes a combining accent into a name, which the language does not, and misses `½` and letters newer than its tables.
- **Texts with a prefix** (`url"..."`) are shown without interpolation: no document says they have any.
- **tree-sitter accepts a little more than the language**: a quote inside `{...}` of a text, and some words that touch. `bin/slg-check` is the judge of form.
- **Tried by hand, not by the gate**: VS Code 1.151, Neovim 0.9.5, Helix 25.07, on Linux. Zed needs an extension of its own; there is none here.
- The npm package `tree-sitter-cli` downloads its program from GitHub when it is installed: the version is pinned, the file's hash is not.
