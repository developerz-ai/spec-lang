# shop-api POC

One spec-lang program in `src/`, printed by `spec-lang build` into `gen/<backend>/`, each a server.

| Rule | Means |
|---|---|
| `src/` is the source | change it first, then `bin/regen`; never edit `gen/` |
| Laws first | for every law, the mistake it is there for goes into `mistakes/table.json`; `bin/check planted` sees it caught |
| The engine is the judge | `scripts/same.ts` asks it the same as the servers. A server that answers otherwise is wrong, or [`libs/http`](../../libs/http/README.md) is; a script never learns a server's answer |
| The document is printed | `bin/shop bun openapi > openapi.json` after a change of a path, a type or an error |
| The console is typed | a line of `README.md` that begins with `$` runs in the gate, and what stands below it is its answer |
| A finding is the result | what the language or the toolchain got wrong goes to `findings.md` |

`bin/check` is the gate (`spec`, `planted`, `apps` or all of it), `bin/check --help` in the root lists the repository's.
