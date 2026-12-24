# 019 An item may be `none`

**Status:** accepted, 2026-12-23. The typer decides it, so the engine, the LIR and every printer do the same.

**Decision.** What `x else v` does with a `none` follows from the text of `x` and the two types, never from what a function that `x` calls does inside.

```slg
fn first_of(m: Map[Text, Option[Int]], k: Text) -> Option[Int] = m[k] else Some(0);
fn number(m: Map[Text, Int], keys: List[Text]) -> Int = m.get(keys[0]) else 0;
fn either(a: Map[Text, Int], b: Map[Text, Int], k: Text) -> Option[Int] = a.get(k) else b.get(k);
```

| `x` | `v` stands in for |
|---|---|
| an item: `m[k]`, `xs[i]`, `xs.first`, `xs.last`, `xs.min()`, `xs.max()` | the item that is not there. A `none` that is an item is the answer |
| any other `Option[T]`, with a `v` of `T` | its `none`, and any failure on the way to it |
| any other `Option[T]` that cannot fail, with a `v` of `Option[T]` | its `none`: the first that is there |
| the same, where `x` can fail too | nothing: `E-OPEN`, with the two `match`es that say which is meant |
| any other `Option[T]`, with `none` for `v` | any failure: a `none` before it is that already, so the two readings are one |
| anything that is no `Option` | any failure |

**Why.** An item and the way to it are two things, and only one of them can be missing. For the others there is one value to give and one type to give it in, so nobody has to ask which of the two went wrong. Where that does not hold, the text leaves two readings, and the compiler asks.

**Rejected.** *A failure alone, wherever `x` can fail*, which the card said until today: whether a function can fail is in its body and in all it calls, so a `fail` written far away would change the type of `f(k) else 0`, and `m.get(keys[0]) else 0` would be no number. *A `none` always*: `xs.first else Some(5)` gave `Some(5)` where the first item is `none`, and nobody was told. *An own word for each*: two spellings that differ only where somebody has forgotten that both exist.

**Cost accepted.** `xs.first` and `xs.find(p)` treat a stored `none` differently, since one gives an item and the other an `Option` of one.

**Revisit when** programs get the `E-OPEN` often and one of the two `match`es is nearly always the answer.

**Not claimed.** How often a program stores an `Option` in a collection.
