# 017 A pattern is a table

**Status:** accepted, 2026-12-23.

**Decision.** `re".."` is a set of texts, and one question is asked of it: `t.matches(r)`, whether the whole text is in it. The compiler turns the pattern into a table of states, the smallest there is, and every side reads that: the interpreter, the evaluator of the LIR, and the printed Rust, TypeScript, Ruby and C++. No host language's patterns are ever asked.

```slg
type Slug = Text where self.matches(re"[a-z0-9]+(-[a-z0-9]+)*");

fn is_urgent(line: Text) -> Bool = line.matches(re".*URGENT.*");
```

| Rule | Because |
|---|---|
| The dialect is small, and its table is in the [standard library](../idea/28-standard-library.md#text-bytes) | what is not a set of texts (a group that is kept, a look around, lazy or greedy) means nothing where only the whole text is asked |
| `^` and `$` are refused, with the edit that takes them out | both ends are asked anyway. Taken as they are they would teach that a pattern without them looks inside |
| "Somewhere in it" is written, `.*x.*`; for a plain text there is `contains` | one question, whose answer the pattern alone decides |
| What another dialect has is refused by the name it has there | a model has read patterns of ten dialects, and "syntax error" would not say which one this is not |
| At most 10,000 states, before equal ones are joined, on every side and in every version; the message names the repetition that takes them | `(a\|b)*a(a\|b){20}` remembers its last twenty characters. A limit that hung on the memory of a machine would refuse a program on one side only |
| Characters are code points; `\d \w \s` are ASCII | as `size` counts. A class of Unicode, `\p{L}`, is a table with a version, and is not here (`E-UNSUPPORTED`) |
| Two patterns are equal when they are written alike | whether two are the same set could be told from the tables, but a report could not show why `[0-9]` and `\d` are one |
| A type that claims a pattern is drawn by a walk along the table that takes only what can still end | trying texts until one fits finds no address in 400 tries |

**Why.** A program means the same in every language it is printed in. The engines of the four differ in what `\d`, `$`, `\s` and `.` take, in Unicode, and in what they do with `(a*)*b`: one that tries way after way can take longer than anybody waits. A table reads each character once.

**Rejected.** To hand the pattern to the host's engine, with the dialect cut down to what all of them share: they still differ on the time a text takes, and none of them can draw. To search instead of asking the whole text, as most libraries do by default: a claim `matches(re"[a-z]+")` that lets `"; DROP"` through because it holds a letter is the mistake this language is made to prevent. To give what a group took: a second result with rules of its own (which of several ways?), where `split` and `position` do.

**Cost accepted.** A pattern that nearly every dialect takes, `^a+$`, is refused here once. A table of many states is long in the printed code. What a type says through a function (`where is_slug(self)`) or with a size compared by hand is no table: its values are drawn and thrown away as before.

**Revisit when** programs come to need the parts of a text and take it apart by hand, or a class of Unicode.

**Not claimed.** That the dialect is enough for real programs: no trial has asked. That 10,000 is the right number: it is one that no pattern of the corpus comes near.
