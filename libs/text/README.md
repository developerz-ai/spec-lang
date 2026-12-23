# `text`

Parts of a `Text` by position, for editors and diffs. `use text;` gives them as `text.slice(...)`; it brings no words, so it is a [`contract.slg`](contract.slg) alone.

| Function | Gives |
|---|---|
| `slice(t, at:, size:)` | the `size` code points from `at` |
| `splice(t, at:, cut:, add:)` | `t` with the `cut` code points at `at` gone and `add` in their place; `cut` is 0 and `add` empty when left out |

A position counts code points from 0, as `size`, `take` and `drop` do. What lies past the end is not there: a slice gives what there is, and a splice behind the end appends. A negative position or size is refused by its type (`E-CLAIM`).

The bodies are ordinary spec-lang, so every backend prints them and no runtime is needed. The suite is `spec-lang test libs/text/tests`.

## Limits

- Code points, not grapheme clusters: a cut can part a letter from its accent, or a flag into its two halves.
- Each call walks the text from its start. An editor over a long document wants a rope, which is a library of its own.
- No search, no case, no pattern: `contains`, `replace` and `split` are members of `Text`.
