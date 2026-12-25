# Learn spec-lang

Ten programs, from a function to a law that finds what nobody asked. Each is one file, complete, and says in its comments what is new. With the command alone, no checkout:

```bash
spec-lang explain 1            # read the first lesson
spec-lang explain 1 --write    # have it as a file, cup_price.slg
spec-lang test cup_price.slg   # run it, change it, run it again
```

| | Program | What is new |
|---|---|---|
| 1 | [`cup_price.slg`](cup_price.slg) | a function, and examples that run |
| 2 | [`sleeve.slg`](sleeve.slg) | a body with steps, and examples on both sides of an edge |
| 3 | [`sizes.slg`](sizes.slg) | types of your own, `match`, a test |
| 4 | [`ten_cups.slg`](ten_cups.slg) | a test for every value. **Red on purpose** |
| 5 | [`stamps.slg`](stamps.slg) | `state`, and the rules that change it |
| 6 | [`full_card.slg`](full_card.slg) | `@guard`, a rule that says no, and `@given`, where a test begins |
| 7 | [`cards.slg`](cards.slg) | maps, and questions about all they hold |
| 8 | [`free_cup.slg`](free_cup.slg) | a `law`, tried on every order of calls |
| 9 | [`two_cards.slg`](two_cards.slg) | a law that finds the case nobody wrote. **Red on purpose** |
| 10 | [`counter.slg`](counter.slg) | the mend, and the software: `app`, `spec-lang build` |

All ten in one go, for a model that has never seen the language: `spec-lang explain language`, or the tool `view` of `spec-lang mcp` with `explain: "language"`.

## After the ten

Each has a program that runs, and says what the lessons left out:

| You want | Ask |
|---|---|
| steps that wait, are tried again and go on after a crash | `spec-lang explain task`, `@retry`, `race`, `crash` |
| a fact that others listen to | `spec-lang explain event` |
| to say what a call can fail with, and to answer it | `spec-lang explain @fails`, `try_call` |
| a refusal with a cause and a status | `spec-lang explain error`, of the library `errors` |
| ids that are not mixed up, times, amounts of money | `spec-lang explain Id`, `Time`, `Money` |
| what a caller owes a rule, and what it promises | `spec-lang explain @post` |
| a place that is lent and changed where it stands, a value with one owner, bytes | `spec-lang explain machine`, `own`, `Bytes` |
| words of your own | `spec-lang explain kind`, `note`, `handler` |
| the first mistake at once, while you mend a large program | `spec-lang test --fail-fast`; before you hand it in `spec-lang test`, for what was not run is not green |
| to know what you never wrote down | `spec-lang explain laws`, then `spec-lang laws` |
| to know more than a hundred draws can tell | `spec-lang explain proven`, then `spec-lang prove` |

Then: [the language card](../idea/01-language-card.md), the whole language on one page; `spec-lang explain <word>` for one word with a program; `spec-lang explain <CODE>` for a message; after a change `spec-lang diff HEAD`, the smallest input on which the program answers otherwise than the last commit.

## Working on it

`src/crates/cli/tests/learn.rs` runs every program: a line that ends in `//~ CODE` gets that code and no other line gets any, the layout is that of `spec-lang fmt`, and the binary carries the same text. Lesson 10 is also built, in the languages it names.

## Limits

- The lessons use what [runs today](../idea/README.md#what-runs), not all the card promises.
- A law that holds in them is `sampled`: two hundred sequences of calls did not break it. None is proven.
