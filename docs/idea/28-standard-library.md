# Standard library

> **Design.** What of it runs: [status](README.md#what-runs). Every name in the core library: its signature, how it fails, what it means, and the choices a backend may not make differently.

A name neither here nor on the [card](01-language-card.md) comes from a vocabulary ([29](29-first-vocabularies.md)). **new**: not on the card yet.

## How to read the tables

1. A cell `find(p: T -> Bool) -> Option[T]` is `pub fn find(...) -> Option[T];` inside its type. Call it on a value: `xs.find(it > 3)`.
2. **No parentheses in the signature, none in the call**: `xs.size`, but `xs.reversed()`.
3. Names belong to types, so `Text.size` and `List.size` are two functions, not an overload. `min(a, b)` is an error whose edit is `a.min(b)`. The only free names are `now`, `try_call`, `all`, `race`, `timeout` and, in `@post`, `old`. A `use`d name wins over a core one, and so does one of the module and a local: a core name is nobody's to reserve, and a later one breaks no program that has the name already.
4. Everything is pure unless a row gives an effect. Pure names never change their receiver.
5. **Three verbs change a place**: `push`, `insert`, `remove`. Each is a statement on a `var`, `state` or `mut` place, returns nothing, and has the effect `place.write`. A library's own word may answer: `Wal.push(..)` of [`storage`](../../libs/storage/README.md) says how many entries there are then. Machine altitude adds `store`, `replace_if` and `write`, under the same rule.
6. **Fails** is the complete list. A dash means total.

## One rule for absence

| Question asked | Absent answer | Examples |
|---|---|---|
| "give me the thing that should be there" | fails `Missing` | `m[k]` `xs[i]` `first` `last` `min()` `max()` |
| "is there one?" | `none` | `get` `find` `position` |

`x else v` handles both: any failure of `x`, not only `Missing`, and the `none` of an `x` that is an `Option`, of which it gives what is inside: `m.get(xs[0]) else 0` is one number, whatever is missing. An item is a value as it stands in its collection, so behind the names of the first row `else` is for the failure alone: on `m: Map[K, Option[V]]`, `m[k] else v` handles a missing key and leaves a stored `none` alone, and so does `xs.first else v`. Where `v` is an `Option` too, `a.get(k) else b.get(k)` gives the first that is there; an `x` that can fail besides is `E-OPEN`, since the text does not say whether its `none` is an answer; `x else none` is `none` for every failure, for there both readings are one. A failure neither excluded by a claim nor handled fails the rule with that error ([03](03-types-and-claims.md)).

**In `@access`, `Missing` counts as denied.** `@access(Task[id].owner == by)` on an id that does not exist gives the denial error, `NotFound` by default, in a direct test call too; so a missing row and somebody else's row answer alike.

## Decisions

| Question | Answer | Reason |
|---|---|---|
| Map and Set iteration | ascending key order, always | equal values must iterate equally, on every backend |
| order of any data | `false < true`; numbers by value; `Text` by code point; records field by field; sums by declared variant, then fields; lists and tuples item by item | any value except a function or `Float` can be a key |
| `<` in source | numbers, `Time`, `Date`, `Text`, `Bytes` | sort keys use the order above |
| sort | stable, both directions | `xs.sort(k).reversed()` also reverses ties; `desc: true` does not |
| ties in `min(f)`, `max(f)` | the earliest | one answer |
| index | from 0; no negative index; outside fails `Missing` | |
| `take(n)` `drop(n)` past the end | everything, nothing | the size is a limit, not a claim |
| `zip` of unequal sizes | fails `Uneven` | truncation hides bugs |
| `for x in e` | `e` is evaluated once, before the loop | removing while iterating is safe |
| what `Text.size` counts | Unicode scalar values (code points) | does not change with the Unicode version, unlike grapheme clusters |
| `Text` equality | same code points; nothing is normalised | |
| `Regex` equality | written alike: `re"\d" != re"[0-9]"`, though both take the same texts | a text can say why two are not equal, a set of texts cannot |
| `and` `or` `implies` | left to right, stop when decided; so do chained comparisons | `k in m and m[k] > 0` is safe |
| `Int` overflow | cannot happen; a backend proves a width from claims or uses a big integer | |
| value outside a range type | an obligation, never a wrap or a clamp | `floor = floor + 1` must be shown to stay a `Floor` |
| argument that a member or an operator does not take: `xs.take(-1)`, `5.clamp(7, 3)`, `t.split("")`, `2 ^ -1`, `-1 band 3` | an obligation too; a run that breaks it stops with `E-CLAIM`, which no `else` handles | the caller is wrong, not the world |
| `u8 ... i64` overflow | wraps | layouts only |
| division | `a.div(b, mode)`; `b == 0` fails `DivByZero`; `Int / Int` is `E-OPEN`; `/` on `Decimal` and `Money` gives an unrounded `Decimal` | |
| `==` between two types | an error, never `false`; literals take the other side's type | no implicit conversion |
| number literals | take the type the context wants: `10` can be `Decimal`; a value never converts by itself | |
| `+` **new** | `List + List` appends; `Set + Set`, `Set - Set` are union and difference; nothing on `Text` (write `"{a}{b}"`) or `Map` | |
| `in` and `contains` | same meaning; a lint offers `x in xs`, since a formatter has no types | one spelling in storage |

## Bool, Option, Result

| Signature | Fails | Means |
|---|---|---|
| `is(p: Pattern) -> Bool` | - | on any value: does it match? May bind names ([patterns](#patterns)) |
| `with(f: Fields) -> Self` | - | on any record: a copy with some fields changed |
| `try_call(x: Call) -> Result[T]` | - | `Ok(v)` or `Err(e)`; the failed call's writes are undone |

`Option[T]` is `Some(v) | none`; `Result[T]` is `Ok(v) | Err(e)`. Both are ordinary sums used with `match`, `is` and `else`.

## Int

| Signature | Fails | Means |
|---|---|---|
| `abs() -> Int` | - | |
| `min(b: Int) -> Int` | - | the smaller; `max` likewise |
| `clamp(lo: Int, hi: Int) -> Int` | - | needs `lo <= hi`, an obligation |
| `div(b: Int, mode: Rounding) -> Int` | `DivByZero` | exact quotient, rounded |
| `decimal: Decimal` | - | **new** |
| `float: Float` | - | **new**; nearest, ties to even |

`a mod b` fails `DivByZero`, and equals `a - b * a.div(b, floor)`: with `b > 0` it is in `0..<b`, also for negative `a`. `a ^ n` needs `n >= 0`. `band bor bxor shl shr` need non-negative `Int`.

**Rounding**: `floor ceil trunc away half_even half_away`. There is no `half_up`: libraries disagree on negative ties, so the error offers `half_away` and `ceil`.

## u8 ... u64, i8 ... i64

| Signature | Fails | Means |
|---|---|---|
| `wrap(n: Int) -> Self` | - | **new**, on the type: `u8.wrap(300) == 44` |
| `int: Int` | - | **new**; exact |
| `invert() -> Self` | - | **new**; every bit flipped |
| `trailing_zeros() -> Int` | - | **new**; `leading_zeros` likewise; of 0, the width |
| `count_ones() -> Int` | - | **new** |
| `to_bytes(e: Endian) -> Bytes` | - | **new**; as many bytes as the type has, two's complement; `e` is `little` or `big` |
| `of_bytes(b: Bytes, e: Endian) -> Self` | `BadLayout` | **new**, on the type: `u32.of_bytes(b, big)`; `b` has exactly the bytes of the type |

`u8(n)` is an obligation that `n` fits. `+ - *` wrap; `div` and `mod` as for `Int`. `shl` and `shr` need a count below the width; `shr` keeps the sign of `i` types. Mixing widths is an error; an index and a shift count may be an `Int` or any width.

Byte sizes `B KiB MiB GiB` scale a whole number by a power of two and carry no unit, as `%` does: `4KiB == 4096`.

## Decimal, Money

`Decimal[s]` has `s` digits after the point. `Money[C]` is a decimal at its currency's scale, from a currency table pinned in the lock file.

| Signature | Fails | Means |
|---|---|---|
| `round(mode: Rounding) -> Self` | - | back to the declared scale |
| `div(b: Self, mode: Rounding) -> Int` | `DivByZero` | whole times `b` fits |
| `abs() -> Self` | - | `min max clamp` as for `Int` |
| `split(n: Int) -> List[Self]` | `DivByZero` | **new**; parts sum exactly, earlier parts take the spare units |

`+ -` are exact. `*` by a `Decimal` or a percent, and `/`, give an **unrounded** `Decimal`: such a value can be compared or rounded, not stored or returned as `Money`. `b == 0` in `/` fails `DivByZero`. A rate converts: `Money[EUR] * Float[USD/EUR]` is an unrounded `Decimal` in USD, and fails `NotFinite` when the rate is not finite. `Money * Money`, `Money` times a `Float` without a unit, and two currencies do not type-check.

## Float

`+ - * /` and square root are correctly rounded ([05](05-effects-and-trust.md)).

| Signature | Fails | Means |
|---|---|---|
| `round(mode: Rounding) -> Int` | `NotFinite` | dimensionless only: `(x / 1m).round(floor)` |
| `sqrt() -> Self` | - | **new**; NaN below zero; of a `Float[m²]` a `Float[m]` |
| `abs() -> Self` | - | `min max clamp` as for `Int` |

Its text is the fewest digits that read back as the same number, with a point, and with an exponent below 1e-6 and from 1e21 on: `0.1`, `2.0`, `1e-7`, `1.5e21`, `inf`, `-inf`, `nan`.

A quantity, `Float[m/s]`, counts in base units, whatever the unit of its literal: `36[km/h]` is `10.0[m/s]`. The base units are `m kg s A K mol cd rad` and the currencies, and a type names no others.

NaN equals itself and orders after every number, and `-0.0 == 0.0`. Not IEEE: it keeps `==` structural and `sort` total, and a backend pays where a NaN is possible. `Float` is not a `Map` key or `Set` element. `sin`, `exp` and the rest are in a vocabulary.

## Time

An exact count of nanoseconds, positive or negative. `ns us ms s min h d`; a `d` is 24 h; months are calendar, in a vocabulary.

| Signature | Fails | Means |
|---|---|---|
| `div(b: Time, mode: Rounding) -> Int` | `DivByZero` | whole `b`s in this time |
| `abs() -> Time` | - | `min max clamp` as for `Int` |

`Time + Time`, `Int * Time` are `Time`. `Time / Time` is `Float`; use `div` where the answer must be exact.

## Date

A day of the Gregorian calendar, which counts back to days before it was in use too: `date"2026-12-23"`. It has no time and no zone, so nothing about it depends on where a program runs. There are the days a literal can write, `date"0001-01-01"` to `date"9999-12-31"`; one that the calendar does not have, `date"2026-02-29"`, is `E-CLAIM`.

`due + n` and `due - n` are the `Date` that many days later and earlier, `n` an `Int`; `later - earlier` is the `Int` of days between them, negative where the first one is the earlier. A result outside the calendar is no `Date` and stops the run with `E-CLAIM`, as `u8(300)` does. `<` is the order of the days, `"{due}"` is `2026-12-23`, and a `Date` can be a key.

| Signature | Fails | Means |
|---|---|---|
| `year -> Int`, `month -> Int`, `day -> Int` | - | 2026, 12 and 23 of `date"2026-12-23"` |
| `weekday -> Int` | - | 1 is Monday, 7 is Sunday (ISO 8601) |

`due + 3d` is refused: `3d` is 72 hours, a length of time, and a date has no hours. Nothing makes a `Date` from `now()`: a `Time` counts from the beginning of the world, and which day that is depends on a zone. A rule takes `today` as an argument, or reads it from whoever knows it.

There is no "a month later". One month after 31 January is 28 February, 3 March or nothing, and each is right in some contract, so the program says which it means.

## Url

An address that says where something is: `url"https://a.example/x?y=1"`. It has a scheme and a host, and it is in the normal form of the [URL standard](https://url.spec.whatwg.org/), so two addresses are equal when they are the same text. A literal in another form is `E-CLAIM`, with the normal form as the edit: `url"HTTPS://A.example:443/x/../y"` is `url"https://a.example/y"`. What has no host, `mailto:a@b.example` or `file:///tmp`, is `E-CLAIM` too.

| Signature | Fails | Means |
|---|---|---|
| `scheme -> Text` | - | `https`, without its `:` |
| `host -> Text` | - | `a.example`, what stands behind a user and its `@`; `[::1]` with its brackets |
| `port -> Option[Int]` | - | `none` where the address has none: `:443` of `https` is not part of the normal form |
| `path -> Text` | - | `/x`; empty for `postgres://db.example`, whose scheme does not ask for one |
| `query -> Option[Text]` | - | `y=1`; `Some("")` where the address ends in `?` |
| `fragment -> Option[Text]` | - | what stands behind `#` |

`"{u}"` is its text, and a `Url` can be a key. It has no `<` and no `+`: a program that joins texts to an address is one that somebody else's text can lead elsewhere. The parts are what is written, `%20` is not read as a space.

No value (`E-CLAIM`): a host outside of ASCII and one with `xn--`, because which of them there are changes with the tables of Unicode, and one with a `\` in its query, which is written `%5C`. Nor is there a user or a password as a part, or a `Url` from a `Text`. From outside of the program one comes as an argument of an app or in its file, where it has to be written as in a literal; so has a `Date` ([`cli`](../../libs/cli/README.md#what-a-user-writes)).

## Text, Bytes

| Signature | Fails | Means |
|---|---|---|
| `size: Int` | - | code points; on `Bytes`, bytes. `Text[1..=200]` and `Bytes[16]` are types by it |
| `bytes: Bytes` | - | UTF-8 |
| `text() -> Text` | `NotText` | **new**, on `Bytes`; strict UTF-8 |
| `list: List[u8]` | - | **new**, on `Bytes` |
| `split(sep: Text) -> List[Text]` | - | keeps empty pieces; `"".split(",") == [""]`; `sep` not empty |
| `join(sep: Text) -> Text` | - | on `List[Text]` |
| `trim() -> Text` | - | both ends, Unicode white space |
| `lower() -> Text` | - | full mapping, no locale |
| `starts_with(x: Text) -> Bool` | - | |
| `contains(x: Text) -> Bool` | - | substring; `x in t` |
| `replace(old: Text, new: Text) -> Text` | - | every match, left to right; `old` not empty |
| `take(n: Int) -> Text` | - | first code points, of `Bytes` the first bytes; `drop` likewise; a negative `n` is 0 |
| `matches(r: Regex) -> Bool` | - | the pattern takes the whole text; `contains(x)` asks for a plain part |

Unicode tables are pinned in the lock file. Escapes: `\n \t \\ \" \{ \u{1F600}`. `"{x}"` prints any data except `@secret`. `t[i]` is an error (`take`, `drop`); `b[i]` is a `u8`, and fails `Missing` outside of `b`. `a + b` joins two `Bytes`; they are ordered byte by byte, a prefix first. `b"ab\x00"` holds printable ASCII and the escapes `\n \t \\ \" \xNN`, and interpolates nothing.

**A pattern** `re"[a-z]+"` is a set of texts, and `matches` its one use. "Somewhere in it" is written: `t.matches(re".*x.*")`. The dialect is the same on every side, for each pattern is compiled to one table, which reads a text once ([017](../decisions/017-a-pattern-is-a-table.md)):

| Written | Takes |
|---|---|
| `a`, `\.` | that character; plain only behind a `\`: `\ . [ ] ( ) { } * + ? \| ^ $` |
| `.` | any code point but a line feed |
| `[a-z_]`, `[^"]` | one of them; any other |
| `\d` `\w` `\s` | `[0-9]`, `[0-9A-Za-z_]`, space, tab and U+000A to U+000D; in a class too |
| `\n` `\t` `\r` `\u{1F600}` | one character |
| `(ab)`, `a\|b` | a group; either |
| `*` `+` `?` `{m}` `{m,}` `{m,n}` | what stands before it so often, at most 1,000 times |

`^` and `$` (the whole text is asked), `(?:`, `*?`, `\b`, `(?i)`, a look around and a back-reference are refused by their names, with the edit that says the same where there is one. So is a pattern of more than 10,000 states, and the message names the repetition that takes them: `(a|b)*a(a|b){20}` remembers the last twenty characters.

A type may claim one: `type Slug = Text where self.matches(re"[a-z0-9-]+")`. A check draws its values from the table, none of them in vain. A `Regex` that a check takes is one of those the program writes.

## List

| Signature | Fails | Means |
|---|---|---|
| `size: Int` | - | |
| `first: T` | `Missing` | `last` likewise |
| `get(i: Int) -> Option[T]` | - | `xs[i]` fails `Missing` |
| `filter(p: T -> Bool) -> List[T]` | - | keeps order |
| `map[U](f: T -> U) -> List[U]` | as `f` | earliest failure wins |
| `flat_map[U](f: T -> List[U]) -> List[U]` | as `f` | |
| `fold[A](start: A, f: (A, T) -> A) -> A` | as `f` | left to right |
| `sum[N](f: T -> N = it) -> N` | - | empty is zero; `Float` uses the fixed tree |
| `min[K](f: T -> K = it) -> T` | `Missing` | the element, not the key; `max` likewise |
| `all(p: T -> Bool) -> Bool` | - | empty is true; `any` of empty is false |
| `find(p: T -> Bool) -> Option[T]` | - | earliest |
| `position(p: T -> Bool) -> Option[Int]` | - | earliest |
| `contains(x: T) -> Bool` | - | `x in xs` |
| `distinct() -> List[T]` | - | keeps the earliest of equals |
| `sort[K](key: T -> K = it, desc: Bool = false) -> List[T]` | - | stable; `desc` **new** |
| `reversed() -> List[T]` | - | |
| `take(n: Int) -> List[T]` | - | `drop` likewise; `n >= 0` |
| `zip[U](ys: List[U]) -> List[(T, U)]` | `Uneven` | |
| `group_by[K](f: T -> K) -> Map[K, List[T]]` | - | keeps order inside a group |
| `push(x: T)` | - | adds at the end |
| `insert(at: Int, x: T)` | `Missing` | `at` in `0..=size` |
| `remove(at: Int)` | `Missing` | `xs[i] = x` replaces |

`sum` has `N` in `Int`, `Decimal`, `Money[C]`, `Float`, `Time`.

## Set, Map

| Signature | Fails | Means |
|---|---|---|
| `size: Int` | - | both |
| `list: List[T]` | - | **new**, on `Set`, ascending |
| `keys: List[K]` | - | ascending; `values` in key order |
| `entries: List[Entry[K, V]]` | - | `it.key`, `it.value` |
| `get(k: K) -> Option[V]` | - | `m[k]` fails `Missing` |
| `insert(x: T)` | - | on `Set`; already there: no change |
| `remove(k: K)` | - | both; absent: no change |

`Set` also has `filter map all any find sum min max sort` as `List`; `map` gives a `Set`, `sort` a `List`. `Map` has `filter` and `sort` over its `values`, giving a `List`. `m[k] = v` adds or replaces, so `Map` has no `insert`. `m[k].f = v` on a missing key fails `Missing`. `k in m` tests keys.

## Ranges

| Signature | Fails | Means |
|---|---|---|
| `size: Int` | - | `Int` ranges; zero when reversed |
| `list: List[Int]` | - | **new**; `Int` ranges |

`Int` ranges also have `map filter all any sum fold` and `for`. Any ordered type has `x in a..=b`. `x ± e` is `x - e ..= x + e`; a percent `e` beside a value that is not a percent is a share of its size: `-4 ± 10%` is `-4.4..=-3.6`.

## Patterns

| Pattern | Matches |
|---|---|
| `3` `"a"` `none` `1..=5` | that value, that range |
| `_` | anything |
| `n` | in scope: equal to it; otherwise binds it |
| `Held(by, _)` `Held(until: u)` | variant or record, positional or by field |
| `(a, b)` | a tuple |

The first matching arm wins. Arms must cover every value; an arm that can never match is an error. A name bound by `is` on the left of `and` is in scope on the right, and after a `@guard`.

## Trace

| Signature | Fails | Means |
|---|---|---|
| `steps: List[Step]` | - | `event reply at before after`; refused calls too, with `before == after` |
| `states: List[World]` | - | the start, then after each step |
| `eventually(p: World -> Bool) -> Bool` | - | some state from here on, the one here included, up to the [fair end](06-logic-and-tests.md#where-a-trace-starts) of the trace |
| `within(d: Time, p: World -> Bool) -> Bool` | - | the same, no later than `d`; time passes in the trace only while nothing waits |

`reply` is a `Result`. "Here" is the step or state being visited when the call is inside `t.steps` or `t.states`, otherwise the start. In a `fn`, and for something made of the steps (`t.steps.map(..)`, an index), nothing says which it is, and the two are refused. `world.name` is a `state`; an `Atomic` field reads as its plain value.

## Id

| Signature | Fails | Means |
|---|---|---|
| `fresh() -> Id[T]` | - | on `Id`; effect `random.read`; never repeats |
| `text: Text` | - | the bare number, `"7"`, for whoever outside is told it; `"{id}"` is the id as a program writes it, `"Id(7)"` |

`Id(1)` builds one in tests. The order of fresh ids is not part of the meaning: the interpreter permutes it by seed, so a test that leans on it fails under another seed.

## World handlers

Usable as calls in a test, or in `@given`. Rows marked **new** are proposals ([06](06-logic-and-tests.md)). The `http` rows come with `use http;`, a library; `net` breaks the call of any library's handler, and the rest are core.

| Signature | Effect | Means |
|---|---|---|
| `now() -> Time` | `clock.read` | since the world began; the same for a whole rule |
| `clock.at(t: Time)` | test | sets the time; fires nothing |
| `clock.advance(d: Time)` | test | fires all due timers and deadlines, those due at the end included, in time order, then source order; while one fires, `now()` is its due time |
| `http.call(url: Url, method: Method, body: Text, headers: Map[Text, Text], bearer: Option[Token], keys: Map[Text, Token], sign: Option[Secret], inside: Bool) -> Reply` | `http.call` | task only; fails `Unreachable`; a 503 is a `Reply`. All but the `url` may be left out: [the library](../../libs/http/README.md#how-a-call-leaves) says what leaves |
| `http.secret() -> Secret` | `random.read` | a new one to sign with |
| `http.reply(status: Int, body: Text = "")` | test | the answer from now on |
| `http.calls: List[Call]` | test | `url method body headers`, and `verifies(secret)`, in order, whether or not the reply arrived |
| `net.drop(n: Int, leg: Leg = reply)` | test | loses the next `n`; `request` **new** |
| `net.duplicate(n: Int)` | test | **new**; delivers the next `n` twice |
| `random.int(r: Range) -> Int` | `random.read` | |
| `random.token() -> Token` | `random.read` | unguessable in software, seeded in tests. A `Token` has `==` and no order, and prints as text; `Token("t1")` builds one in tests and constants |
| `random.seed(n: Int)` | test | **new**; the numbers from here on; in the `@given` of a law over one trace, those of every trace |
| `store.conflict(n: Int)` | test | **new**; the next `n` commits lose a race and rerun |
| `crash()` | test | **new**; stop and restart here; in a `Trace`, anywhere |
| `tasks.drain()` | test | **new**; runs started tasks and deliveries until none is left, moving the clock across backoff waits; it fires no `every` or `tick`. [100,000 turns](06-logic-and-tests.md#testing-a-task) at most |
| `tasks.dead: List[Dead]` | test | the runs that ended in failure, in the order they ended, each `Dead(task, key, attempt, error, at)`; a run is in it once, and leaves it when it ends well under its key |

`@given(place -> value)` replaces that place. Handlers apply left to right.

## Machine altitude

| Signature | Fails | Means |
|---|---|---|
| `load(o: Ordering) -> T` | - | on `Atomic[T]`; `relaxed acquire release seq` ([23](23-memory-concurrency-distribution.md)) |
| `store(x: T, o: Ordering)` | - | |
| `replace_if(old: T, new: T, o: Ordering)` | `Changed` | **new**; one atomic step |
| `fetch_add(n: T, o: Ordering) -> T` | - | one atomic step; gives what was there, and goes on at the smallest value past the largest |
| `read() -> T` | - | on an `@mmio` field; effect `Uart.read`, named by the layout |
| `write(x: T)` | - | on an `@mmio` field; effect `Uart.write` |
| `encode() -> Bytes` | - | on a value of a `layout`: its parts, one behind the other |
| `decode(b: Bytes) -> Self` | `BadLayout` | on the name of a `layout`: `Page.decode(b)`; `b` is as long as the layout, and each part a value of its type |
| `size: Int` | - | on `Array[T, n]`, known at build |
| `list first last get filter map fold sum min max all any find position contains` | as on `List` | on `Array[T, n]`: read as a list; `list` is that list |

`T` in `Atomic[T]` is a sized integer or `Bool`. Atomic read-modify-write is the one exception to the rule that a name never both changes and returns: the old value is the operation, so `fetch_add` returns it. Loop around `replace_if`; a backend may emit the single instruction. `Array(fill: 0)` takes `n` from the type; an index is an obligation, never a hidden check, so outside the array is a broken claim and not a `Missing` to handle.

## The trial's questions

Three authors with only a card left 160, 183 and 35 lines containing `GUESS` (the third had a later, fuller card). The library ones, answered:

| Guess | Answer |
|---|---|
| `len`, `add`, `sort_by`, `skip`, `desc` | `size`, `insert`, `sort`, `drop`, `desc: true` |
| a string type, a duration type | `Text`, `Time` |
| a missing key reads as false or the first variant | `Missing`; give a default with `else` |
| `push` returns the new list | it returns nothing; `row.push(0);` |
| `last` is an element or an `Option` | the element, or `Missing` |
| `fold` arguments | start, then `(acc, x)` |
| `Int ÷ Int`, `Time ÷ Time` | `div` with a mode; `Float` |
| how to make an id, a token | `Id.fresh()`, `random.token()` |
| two loops may reuse `i` | yes: the first `i` is out of scope |
| does `advance` fire `every`? | yes |
| atomics in a trace state | plain values |
| catching a failure | `try_call` or `else` |

Roles, visibility, mail and signing: [27](27-authorization.md), [29](29-first-vocabularies.md).

## Limits

- **Pinned tables age.** A store or client with other Unicode or currency tables disagrees until regenerated.
- **Sorted iteration costs.** A hash map must sort to be observed. A backend may skip it only where it shows order cannot be seen.
- **Code points are not what users count.** A family emoji is several; a UI needs a grapheme vocabulary.
- **`Time` is nanoseconds.** Real clocks are coarser; a backend states its grain.
- **Nothing lists the values of a sum.** A program that needs them all writes `[Pen, Mug, Lamp]` once, as a `const`. A `match` that lacks a new variant is an error, that list is not.
- **`eventually` depends on where it is written.** If authors misread "here", it becomes an explicit `s.eventually(p)`.
- Only the signatures were checked, and only that they parse. Whether the names suffice is unknown; the next trial counts what authors reach for and do not find.
