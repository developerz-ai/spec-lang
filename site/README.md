# The site

<https://developerz-ai.github.io/spec-lang/>: a program whose law the visitor breaks, the playground, the lessons, the docs, and a page for every message. Everything on it is made from this repository when it is built: the programs, what the interpreter says of them, the code of the backends, the version.

```bash
site/bin/build     # writes site/dist/, the folder that is deployed
site/bin/serve     # shows it at http://127.0.0.1:4321/spec-lang/, as GitHub Pages does
site/bin/check     # the gate: build, types, lint, links, budgets, tests, the pages in Chrome
site/bin/print     # prints the ledger of the front page again, after a change of a printer
```

It needs Bun, and Rust for the interpreter ([`play/bin/build`](../play/README.md)). `SITE_RELEASE=<version> site/bin/build` says that a release is published: the front page then shows how to install it, and without it how to build from the source.

## The pages

| Address | Is | Made from |
|---|---|---|
| `/` | a ledger, one line to take out, and one second on which the answer lands | `src/corpus/ledger/`, and what every backend is printed as from it: `printed/` |
| `/play/` | the [playground](../play/README.md); its links with a program in the fragment work here too | `play/` |
| `/learn/`, `/learn/two_cards` | a lesson with its program on a board | `docs/learn/*.slg`: the comment on top is the text |
| `/docs/idea/01-language-card` | a document: the path in the repository without its ending, a `README.md` is its folder | every Markdown file [`scripts/book.ts`](scripts/book.ts) names |
| `/errors/E-OPEN` | a code: what it means, programs that get it with what is said there, the lesson | `src/crates/diag/{codes,lessons}.md`, `src/golden/` |
| the same with `.md`, of a lesson `.slg` | the text a page is made from, for whoever reads text | |
| `/LICENSES.txt` | what the pages hold of others, with its notices: Rust's standard library in the interpreter, the fonts. Every page links it | the compiler that builds the interpreter, `play/fonts/OFL.txt` |
| `/llms.txt`, `/sitemap.xml`, `/404.html` | | |

Under a program of the docs stands what the interpreter said of it when the site was built: it runs, a check of it does not hold, it is there to show a mistake, the toolchain refuses a form of it. It is asked, and opened in the playground, with [the lines that the comment above its fence holds](../scripts/docs/fences.ts). A program that needs more than those has no such line.

## Rules

| Rule | Because |
|---|---|
| The time on the front page is measured in that page | it is from the reader's edit until the answer was drawn, on their machine; no number of ours stands there |
| A sentence that a program could make false is tried by the build | it fails when the ledger is not green, when its law does not break without the line, when a lesson is not as red or green as it says |
| No other server, no cookies | a policy in every page tells the browser to refuse both scripts and pictures from elsewhere. The one thing kept is the choice of colours, in the browser's own storage |
| Reading needs no script | boards are drawn into the page by the build, with the code that draws them in the browser |
| The name of a script or a style sheet holds its hash | a page never meets a file of another build |

## Where things are

| Path | Holds |
|---|---|
| `printed/` | one module of what `spec-lang build --tests` gives for the ledger, in each language; the leg `site-printed` prints it again and compares |
| [`scripts/build.ts`](scripts/build.ts) | puts it together; beside it a module for each kind of page |
| `scripts/judge.ts` | the interpreter at build time. Its answers are kept in `tmp/judged/`, by its hash and the program's |
| `scripts/check.ts` | links, anchors, ids, what loads from where, weights |
| `src/` | the scripts and styles of the pages. The board, its colours and fonts are those of `play/src/page/` |
| `test/browser.test.ts` | the first minute of a visitor in Chrome, with a pointer and with keys alone |

## Limits

- Tried in Chrome alone. The pages use nothing newer than what [the playground](../play/README.md#limits) needs.
- "Refused" and "runs" under a program are of the interpreter; what the printers take is in [the status](../docs/idea/README.md#what-runs).
- A page with a board weighs about 1.7 MB, gzipped, and 1.6 of them are the interpreter. The page is there to read before it arrives; a press on a button waits for it. `scripts/check.ts` holds the budgets.
- The search looks for words as they are written, in the text and not in the programs, and fetches the text of all pages when somebody first turns to it.
- Diagrams in Mermaid are not drawn; links to them lead to GitHub, which does.
- Addresses follow file names: a document that is renamed has a new one, and the old one is not kept.
