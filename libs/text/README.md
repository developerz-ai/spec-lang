# `text`

Parts of a `Text`, for editors, diffs and whatever reads a file of its own form. `use text;` gives them as `text.slice(...)`; it brings no words, so it is a [`contract.slg`](contract.slg) alone.

| Function | Gives |
|---|---|
| `slice(t, at:, size:)` | the `size` code points from `at` |
| `splice(t, at:, cut:, add:)` | `t` with the `cut` code points at `at` gone and `add` in their place; `cut` is 0 and `add` empty when left out |
| `chars(t)` | its letters, each a text of one code point: what a loop over a text goes over |
| `lines(t)` | its lines, whether `\n` or `\r\n` parts them; the break at the end begins no line |
| `ends_with(t, end:)` | whether it ends so; `starts_with` is a member of `Text` |
| `int(t)` | the whole number that is written there, `Some(-7)`; `none` for anything but digits and a `-` before them, and for a number past the ends of an `Int` |

A position counts code points from 0, as `size`, `take` and `drop` do. What lies past the end is not there: a slice gives what there is, and a splice behind the end appends. A negative position or size is refused by its type (`E-CLAIM`).

The bodies are ordinary spec-lang, so every backend prints them and no runtime is needed. The suite is `spec-lang test libs/text/tests`.

[`mistakes/table.json`](mistakes/table.json) has a mistake for each law and property of [the suite](tests/), and the gate plants them one at a time: each has to turn red.

## Limits

- Code points, not grapheme clusters: a cut can part a letter from its accent, or a flag into its two halves.
- Each call walks the text from its start, and `chars` does so for every letter: a long text is read by its `bytes`, or split first. An editor over a long document wants a rope, which is a library of its own.
- No search, no case, no pattern: `contains`, `replace` and `split` are members of `Text`. `int` reads no `+`, no spaces, no `1_000` and no other digits than `0` to `9`.
