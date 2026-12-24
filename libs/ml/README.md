# `ml`

Data a model learns from and data it is judged on, kept apart. `use ml;` gives one kind, one note, three types, a function and a handler:

```slg
use ml;

@split(by: user, train: 80%, test: 20%)
dataset Reviews(user: Int, text: Text, good: Bool);

@uses(gpu.run)
task train(d: Data[Reviews], seed: Int) -> Model[Text, Bool] = foreign python "train.py#fit";

fn score(m: Model[Text, Bool], rows: List[Reviews]) -> Decimal =
  accuracy(m, on: Reviews.test(rows).map(r => Example(r.text, label: r.good)));

test a_model_that_knows_nothing = {
  let rows = (1..=20).map(n => Reviews(n, text: "review {n}", good: true));
  score(Model(Map()), rows: rows) -> 0%;
}
```

| Word | Is |
|---|---|
| `dataset Reviews(..)` | the type of a row. Without `@split` that is all |
| `@split(by:, train:, test:)` | two sides that share no value of `by`, an expression over the fields: `user`, `(person, day.div(7, floor))`. The shares are of the keys, to a hundredth of a percent, and make 100% or the program is refused |
| `Reviews.train(rows)` | the rows to learn from, a `Data[Reviews]` |
| `Reviews.test(rows)` | the rows to judge on, a `List[Reviews]`. A training that asks for `Data` does not take them |
| `Model[I, L]` | what a model answers, by input. To the program it is a table: what computed it is `foreign` |
| `accuracy(m, on:)` | the share of the `Example`s it answers right, unrounded; an input without an answer counts as wrong; none to judge on fails `NoExamples` |
| `gpu` | the effect of a training; only a `foreign` declaration performs it |

## Which side

The key as text, its 64-bit FNV-1a hash modulo 10,000: below the share of `train` it is for the training. So a row that arrives moves no other, a larger share keeps what it had, and every language gives the same side. The [suite](tests/split.slg) has these as laws; the hash is held to values from the tests of Go's `hash/fnv`, the shares to counts of a program in Python.

## Limits

- The shares are of keys, not of rows: one user with half of all reviews takes them to one side.
- Only the key is kept apart. Two users with the same text are a leak that no split by user sees.
- `Data` is a type and no lock: an author who writes `Data(rows)` says so in the open.
- `accuracy` is a number about these examples. Many promotions against one test overfit it, and nothing here counts them.
- A `Model` holds an answer for each input it was asked, so it fits a gate and not a service that meets new inputs.
- The engine, TypeScript, Ruby and C++ run all of it. Rust takes `dataset`, `Model` and `accuracy` ([`vocab-ml-gate`](../../src/corpus/README.md)), but no type argument with a claim, as `Model[Digit, Bool]` where a `Digit` is `0..=9`: so it refuses this library's own [suite](tests/judge.slg).
