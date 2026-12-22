# together POC

One spec-lang program in `src/`, printed by `spec-lang build` into `gen/<backend>/`: a text that several people edit at once, with nobody deciding. The page in `web/` and the scripts are thin shells round what is printed.

| Rule | Means |
|---|---|
| `src/` is the source | change it first, then `bin/regen`; never edit `gen/` |
| The shell decides nothing | what a keystroke means, where a caret stands and what comes over the wire is in `src/together/page.slg`; `web/main.ts` passes on and draws |
| Laws first | a mistake goes into `planted/mistakes.json` and `bun scripts/planted.ts` must see it caught; the table is in `README.md` |
| `together.room` is a model | only the laws use it: few people, short texts, seven changes. Every law adds its share to the time of every backend's gate |
| A wire line is a contract | `together.wire` fixes the bytes that four languages exchange; `company/*.story` and `vectors/` judge them |
| Vectors come from outside | `vectors/diamond-types.txt` is written by `scripts/vectors.ts`; a backend never edits one to pass |

`bin/check` is the gate (`spec`, `apps` or both). `bun scripts/rivals.ts` and `bun scripts/planted.ts` search for minutes and are not part of it.
