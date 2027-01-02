# spec-lang-lir

> **Status `As of 2026-12-21`.** The LIR of [decision 009](../../../docs/decisions/009-one-compiler-any-language.md): `lower` turns every program the engine runs into one typed, language-neutral tree; each `app` gets a manifest; an evaluator of the LIR runs every check; four printers (`emit-{rust,ts,ruby,cpp}`) read it and nothing else. On every program of the judge (`src/bin/corpus`), `spec-lang lir <p> --eval --json` reports what `spec-lang test <p> --json` reports, check by check.

## Run it

```bash
target/release/spec-lang lir ../pocs/todo-app/src                 # the LIR as text
target/release/spec-lang lir ../pocs/todo-app/src --json          # one JSON document, for tools and printers
target/release/spec-lang lir ../pocs/platformer/src --eval --json # one {"check", "status", "diagnostic"} per check; "vacuous": true where a passing one asked nothing
SPEC_LANG=$PWD/target/release/spec-lang bin/corpus                 # the judge: engine against LIR, every program
```

`--eval` takes `test`'s options (`--seed --runs --traces --steps --jobs`, and `--digests` with `--json`); its output does not depend on `--jobs`. A program must pass the check stage first; a form the LIR cannot say is an error at its span, and nothing runs.

## The LIR in one screen

```text
Lir      modules · types · claims · consts · states · fns · rules · handlers · tests · laws · checks · apps · events ·
         flows · kernel · patterns (one per different text of a `re".."`, ascending by it: a `Regex` is its number, so that
         two compare as their texts)
         (ids are the IR's: a TypeId, FnId, RuleId ... names the same declaration in both)
TypeDecl Alias{of: DTy} | Record{fields} | Sum{variants: name, fields, height} | RuleSet{rules}, recursive: Bool, view_of: Option[TypeId], and
         sentence: Option[FnId] of an error, what it says to whoever is refused
         field = name, LTy, check DTy, default Expr?
Claim    self: LTy -> Bool body (`T where p`, one per written claim; DTy::Where points at it); of a text the table of its patterns
State    LTy, check DTy, init Expr? (absent: empty Map/Set/List/none), role: of the program, the kernel's, a ledger
Func     params (name, LTy, check DTy, default Expr?, the ledger of an owned one), result LTy + check, body Expr | Extern{lang, library, symbol, effects}
Rule     as Func, plus guards [(cond, Error)] in order, triggers (library notes as data), replay{key}, task{retry}
Handler  the operations of a library or of a module (out.line, out.text), and the pretend that answers when a test names none
Pretend  configuration, state, one arm per operation
Test     params, result LTy + check, given [Place := Expr | end world of Test | Pretend(Expr?)], body Block
Law      params, which is the trace, given as of a Test, traced rules, what fires, start rules, body Expr
Event    params, listeners · Flow: record, field, edges · Kernel: which state, fn and rule is what ("In the LIR")
Check    name, kind (case | test | property | law), what: Case{target, args, expect} | Test | Property | Law
Manifest per app: target, shape, notes, params naming declarations, every reachable rule

Expr     every node has its LTy
  literals · Interp[Lit | Show(e)] · Local · Const · State · Variant{ty, tag} · Some · None
  Construct{ty, tag?, args: [Expr?]} · CallFn · CallRule · Effect{handler, op, name, args} · EffectRead
  Prim{op, args} · Lambda{params, captures, result, body} · CallLambda
  Field{index} · VariantField{by_tag} · WorldState{state} · EventArg{by_rule} · With{changes}
  Is{value, Pat} · If · Logic{and|or|implies} · Compare{first, links} · Else{unwrap} · TryCall · Fail{name, args}
  Match{arms: (Pat, Expr)} · Block · Hole · Tuple · List · SetOf · MapOf · Range · Project{value, path} · Cast
  Emit{event} · Start{task} (gone after `expand`) · Step{site} · Await{site, task} · Look{site} · All · Race ·
        Engine{op}
Stmt     Let{check?} · Assign{Place} · Mutate{Place, Prim, was?} · Expr · Return · Assert · For(over a List) · While · If · Expect
Place    root State | Local, steps Field{index} | MapKey(e) | ListIndex(e), the value's LTy, check DTy?, key DTy?,
         around [(depth, claim)]
Pat      steps run in order: Tag{path, ty, tag} | Event{path, rule} | Error{path, name} | Equals{path, e} | Within{path, lo, hi, inclusive, by} | Never | Bind{name, path, LTy}
         path = [VariantField{ty, tag, index} | Field{ty, index} | TupleItem(i) | EventArg{rule, index} | ErrorData(i)] from the scrutinee
```

Two kinds of type. `LTy` is every expression's: claims erased (an alias is its base, a range type what it is a range of), records and sums nominal, plus `Range`, `Func`, `Event[R]`, `Reply[R]`, `Failure`, `Step[R]`, `World`, `Trace[R]` for traces, and `Never` for `fail` and `?hole`. `DTy` is a declared type kept where a value is checked against it: ranges and `where` claims included.

### Instances

A generic declaration, a type, a `fn` or a rule, is `TypeDef::Template` or `Body::Template` under its id, and holds nothing. Each list of arguments it is used with gives a declaration of its own, behind those of the program, in the order they are first named; `Lir` holds no parameter anywhere else. `Info.name` is what a printer calls it, one name in its module: the generic's and a word for each argument, `PairIntText`, `swap_int_text`, with a number where the module has that name (`names.rs`). `Info.qualified` is unique too, `shop.Pair[Int, Text]`; `Info.args` are the arguments, types and the numbers of value parameters: `Bitmap[70]` is `Bitmap70`, and what reads `n` in it reads the literal 70; `Lir::written` is the name in the source, `Pair`, which `show` writes. A printer has nothing to do for generics but print these, and pass over what is a `Template`. The typer refuses the recursion that would need instances without end.

**An argument with a claim** gives an instance of its own: `first[Score](xs)` with `type Score = 0..=100` is another `fn` than `first[Int](xs)`, whose parameters and result are checked for being scores. A record or a sum has one type of values for both, so `Page[Score]` is a **view**: a `TypeDecl` with `view_of` the id of `Page[Int]`, the same fields under the same numbers, and the claims in their `check`. An `LTy` never names a view, a `DTy` does, wherever `Page[Score]` is written. `conform` against it, and a draw of it, go by the fields of the view and by the constructor and the type of `view_of` (`Lir::values_of`); so a printer declares no type for one, and where it has a function per declared type for the two, prints one more. An alias needs none of this: `Row[Score]` is an alias of `List[Score]`. Another name without a claim, `Page[Title]` with `type Title = Text`, makes a view too, and no `fn` of its own: it asks nothing more, but a draw takes again what it drew where the same type is written (Generation), and a `Title` is not written as a `Text`. A printer that has not refuses a view by the form `views`.

### Atomic places

`Atomic[T]` is a type of its own, of a state or a field; `T` is a `Bool` or a word. The program writes a `T` where one starts, and a law or a test reads a `T` where one stands: the lowering puts `atomic.new` and `atomic.value` there. In a `machine` body a `load` is `atomic.load`, and `store`, `fetch_add` and `replace_if` are each a `Mutate`, whose keys and arguments have run before it. What `fetch_add` gives is its `was`: a name for the statements behind it, and the place read by itself for a printer whose language has one thread.

Everything here runs one step after the other: the evaluator, and every check of every printed program. In TypeScript and Ruby an atomic place is the value it holds, and an order is not printed. Rust and C++ print the processor's own operation with the order that the program names. That this order is enough is shown by nothing here: no check runs two threads, and a rule has its machine for itself while it runs.

### Devices

A device, `@mmio(addr) layout Uart(..)`, is two states behind the ledgers, for no check reaches a chip. `Lir.devices` names them:

- `registers`, `StateRole::Device`: a record, every register 0 where a program begins. `Uart.lsr.read()` reads its field, `Uart.thr.write(x)` writes it, once each and in the order of the program; so does a test that plays the device, `Uart.lsr = 0x20;`. It is a part of a world for `==`.
- `writes`, `StateRole::Kernel`, so part of no world: a `List[(Text, Int)]`, to which each write of a rule adds the register's name and the number. `Uart.writes` reads it.

Neither is in the digest, no draw leans on what they hold, and a drawn world has both as they begin. Nothing here says where a register stands; the source does. In a trace the device plays too: [a choice](#traces). So a printed test project has both states and nothing that reaches an address: that is what a check can compare. A printer that does not have them refuses a program with a device by the form `devices`, and an app that comes to a `machine` body or to a device is refused by what it asks of its target (`plan.rs`).

### Layouts

A `layout` in memory is a record, and two functions of it, `encode` and `decode`, that the front end writes in the language itself: `bytes.of_int`, `bytes.take`, loops over the items. So a printer has nothing to do for one whose parts have a size of their own.

A **measured** one has parts that say how large others are: `slots: Array[u16, nslots]`, `body: Bytes[size]`, `heap: Rest`. An array of a field is a `List` here. That the record holds as many as it says, and comes to its `@size`, is a claim that whatever makes or changes one asks: a `Construct` and a `With` stand in a `Let` with that check, and a write to a part has it in `Place.around`. So every record there is comes to what it says, and nothing asks again. `TypeDecl.layout` is for whoever [draws one](#a-law-over-a-trace): `room`, the bytes that such parts share, and `open`, their fields, `Counted { count, each }`, as many as the field `count` says of `each` bytes, or `Rest`.

### Places that are lent, values that are owned

`mut`, `ref` and `own` are gone when a program is lowered: the checker has asked what they are for (`check/src/{places,own}.rs`), and nobody but the caller and the called sees a lent place while the call runs. What they mean is ordinary code, so a printer has nothing to do for them (`lower/{lent,owned}.rs`).

| Written | Is here |
|---|---|
| `rule next(n: mut Int) -> Int` | a rule that takes the value of `n` and gives the tuple `(Int, Int)`: its reply, then what it leaves in each `mut` parameter, in their order. A reply `()` is left out, and one part alone is itself: `rule add(n: mut Int, by: Int)` gives an `Int`. The body begins with `var $n1 = n`, or has that at the first write of all of `n` when nothing reads it before, writes that, and every `return` of it has the reply first, then the places. `result_check` holds each part to what is declared; without a declared reply there is none |
| `add(mut counts[i], by: 2)` | `counts[i] = add(counts[i], by: 2)`: an `Assign`, with the checks, the claims, the named entries, the rows and the flows of any other. With a reply, `let $gave2 = next(..)`, then one `Assign` for each place in the order of the parameters, and the reply is `$gave2.0`. They stand before the statement the call is in, where nothing of it runs earlier; else in a `Block` in the place of the call. A call that fails writes nothing |
| its arguments | run as they are written: the value of a lent place is read at its turn, and the keys on the way to it are worked out once, before the call, each in a local where the call could change what it gives. What stands beside such a call is put aside where the order can be told |
| `@post(n == old(n) + 1)` | `n` is what the rule left there, `old(n)` what it was given, `result` the reply alone |
| `ref place` | its value |
| `own T`, of a parameter or a result | a `T`. `Param.owned` names the **ledger** of `T`: a state behind those of the program, `StateRole::Ledger`, one for each type of which a rule takes or gives an owned value or a law asks `s.live(T)`. It is a `List[T]`, ascending, equal ones each for itself, empty where a program begins. It commits and rolls back like any state, so a refused call gives back what it was handed |
| `return x` in a rule that gives `own T` | `x` enters the ledger. Handing on an owned value, as an argument or a reply, changes nothing |
| what reads an owned local in a `machine` body | takes one equal value out of the ledger, then gives it. Were none there, the claim of an ordinary `let` stops the run, `E-CLAIM`; the engine says `E-RUNTIME`. The checker lets no program come to it |
| `s.live(T)` | the `WorldState` of the ledger |

A ledger is a part of a world for `==`, and nowhere else: it is not in the digest, no draw leans on what it holds, and a drawn world has it empty. How a trace uses it: [a choice](#traces). `@given` of two tests: [given worlds](#given-worlds).

Refused, `E-UNSUPPORTED`: a `foreign` body with a `mut` parameter, for nothing says what the library leaves there. A printer that does not run ledgers refuses a program that has one, by the form `ledgers`.

### In the tree, not made by the lowering

The types name forms the lowering refuses (`lower/refuse.rs`). Their doc comments in `src/{ty,prim,node,program,manifest}.rs` say what each means; walking, printing and `facts` take them all; the evaluator runs those of "The world", `Project`, `Bytes` and the types but `Data`, and answers any other with `E-UNSUPPORTED`. A printer lists the ones it does not print in its own `src/pending.rs`: `pending::refuse` answers a program that holds one, at its place, before anything is printed. A form leaves the list in the change that prints it.

| Where | What |
|---|---|
| `LTy`, `DTy` | `Id Date Url Data`. A `Len` is of `Text` or `Bytes`: `Text[1..=200]`, its size in code points, `Bytes[16]`, in bytes; the evaluator and the printers take it. `Id` and `Date` are whole numbers at run time, as `Time`, `Decimal` and `Word` are: the type is what `show`, `conform` and a draw go by |
| `ExprKind` | `Project` · `Start`, which `expand` takes away as it does `Emit` · of a task `Step Await Look All Race` · `Engine` of a task, an outage, an `Id` or a token · `Liveness` · `ToData FromData` · `Iter`, one pass that a chain of `list.*` becomes |
| `Func`, `Rule` | `guards` with their kind and data, `pre`, `post` and the `olds` it reads, `budget`; `memo` of a `fn`; `task` of a rule; `Body::Machine`, `Body::Template` |
| `Info`, `Field`, `Param`, `State` | `place`, `assume`, `notes`; the `role` and `level` of a state |
| `Lir` | `flows` · `rows`, `queries` · `kinds` · `vias`, the strategies that a `Via` names |
| `Test`, `Law` | `Given::{Place, Do, Join}`: a place inside a state, a call, a test behind another item · a law with deadlines, a crash, one that looks `ahead` |

`plan.rs` is the other question: what a program asks of a *target* beyond plain meaning (a machine body, a kernel in real time, no allocation). A printer says what it `takes`; `build` refuses the rest, one refusal per need. `needs` finds them in what an app reaches, listeners and started tasks included; the checks of a program need nothing. A source lowers to the first two so far, an owned value among the first, and a refusal is `E-UNSUPPORTED`; `E-PLAN-REFUSED` stays reserved in `codes.md` for a claim, a place or a budget that a target cannot keep.

## What each node means

The engine is the authority; these are its semantics, written so a printer can follow them.

| Rule | Meaning |
|---|---|
| Order | left to right: a call's arguments in the order its parameters are declared, then the callee. A source runs them as they are written: where that is another order and somebody can tell, the lowering puts them aside, `{ let $arg1 = ..; let $arg2 = ..; return f($arg2, $arg1); }`; a primitive's arguments in its signature's order; `Construct` evaluates the given arguments, then per field in order its default (evaluated in no scope) when absent, then `conform` |
| `conform(v, DTy)` | the base first, then the claim (`true` holds; `false`, a failure or a non-`Bool` does not); collections item by item (a map's keys, then its values); records and variants field by field; `Option`'s payload; `Result` and builtin sums are not looked into. Broken: stops `E-CLAIM` |
| Where `conform` runs | every argument after defaults are filled (a `fn`'s and a rule's prologue), every result, every constructed field, every `.with` change, a typed `let`, every write ("Writes", below), every `@given` state value, every state's initial value, a handler operation's arguments. A `const` is not checked at run time (the check stage does). What is `trusted` gets no value that fails, so a printer leaves the check out: a parameter (`Facts::asks`), a result (`Func::asks`, `Rule::asks`), an assignment (`Place::asks`). `src/trust.rs` follows the argument of every call, what a body gives and what is assigned to where they come from: a place that is always held to a type that says as much, a value built of parts that conform, a number whose interval lies inside the range. The evaluator keeps every check, and `tests/agree.rs` finds by it what is trusted wrongly |
| `fn` | prologue: absent arguments take their default with the earlier parameters in scope; then `conform` each; an `Extern` body blocks (`B-FOREIGN`); else `pre`, `olds`, the body; then `conform` the result, and `post` |
| rule | prologue as `fn`; guards in order: `false`, or a failure while evaluating the condition, fails with that guard's error, whose data is evaluated only then; then the body. Its contracts stand between them as the table of a call says. **Atomic**: on any halt, the world and every handler's pretend state go back to what they were before the call, for a rule called inside a rule as well (its failure, when the caller handles it with `else`, undoes only its own writes); otherwise an inner rule joins the caller's step |
| a named entry | `@uses(s[k].write)` is no form here. Where the text does not tell whether a write goes to `k`, the body begins with `let $entry = k` (`Some(k) else none` where `k` may fail), and before the write stands `let $named: 1..=1 = if $key == $entry then 1 else 0`: an ordinary claim, broken `E-CLAIM`. A call of a rule asks the same of the entries its note names, before it |
| `Effect` | the arm of the pretend that answers for the handler runs: what the pretend was told, its state and the arguments are locals, the body runs, the state's locals as they end are the new state; the body's value is the reply. A runtime does the real thing (a line on standard output) |
| Failure | `fail E(data)`, `Missing` (absent key or index, empty `first`/`min`), `DivByZero`, `Uneven`: handled by `else`, a rule's refusal, a test's `-> fail E`. Anything else halts the check |
| Writes | `Assign` and `Mutate` end alike, and in this order: `conform` the value to `Place.check`; when the path ends in a map key, `conform` that key to `Place.key`; put the value at the path (a missing key or index on the way fails Missing); then for each `(depth, claim)` of `Place.around`, in order, the claim holds of the root's new value after the first `depth` steps of the path (0: the root itself), as a `conform` to `T where claim` asks after its base. A broken one stops `E-CLAIM`; siblings are not looked at again. `None` and an empty list ask nothing: the types leave nothing to check. `Place.check` of a state is always there; of a local it is there when the `var`'s written type, or the declared type of the record field the path ends in, has a range or a claim. Nothing is stored after a stop. A printer may write in place and check `around` after: no program sees the difference, because `E-CLAIM` is never handled and the rule's world is restored |
| `Else{unwrap}` | a failure of the value gives the fallback; with `unwrap`, `none` too, and `Some(v)` gives `v`. `unwrap` is false on `m[k] else v`, so a stored `none` stays |
| `TryCall(call)` | an `Outcome`: `Ok(v)` of what the call gives, tag 0 of the built-in `Result`, or `Err(e)` of its failure, tag 1. A halt that is no failure goes on. A failed rule has put back its own writes, as for every caller; what was written before the call stays |
| Blocks | a `Block` expression's value is its `return`, or `()` when it ends; a `return` inside `if`/`for`/`while` leaves the innermost `Block` expression (a body, a lambda, a match arm's block) |
| `For` | its list is evaluated once, before the loop (a `Set` iterates through `set.list`, a range through `range.list`) |
| Lambdas | captured locals are copied when the lambda is made |
| `Compare` | a link is `op(left, right)`, except `x in c`, which is `op(c, x)`; each right side runs only while every earlier link held |
| Patterns | steps in order; the first failing test is no match; `Within` holds of a value that `by`, the primitive, finds in the range; `Error` compares the name of a failure, and `ErrorData(i)` is its data in the order of the fields of the type of that name; bindings do not escape an `Is` |
| Show | `"{x}"` prints Text raw and anything else as source: `src/eval/show.rs` is the format, character for character. A tuple of one item prints its comma, `(2,)`, because `(2)` reads back as `2` |
| Value order | `false < true`; numbers by value; Text by code point (a prefix first); records field by field; sums by declared variant, then fields; lists and tuples item by item; sets and maps as their ascending sequences. `Set` and `Map` iterate ascending; every `sort`, `min`, `max`, `distinct`, `group_by` uses this order |
| Int | exact, from `-2^127` to `2^127 - 1`. An operation whose exact result leaves that range stops with `E-RUNTIME` **where it is computed**: before anything to its right is evaluated, and also when nothing reads the result. A host with unbounded integers checks each result just the same (`overflow-everywhere`, `order-of-ends`); it may leave a check out only where `lir::facts` shows that nobody can see it |
| Text | sizes, `take` and `drop` count code points; `trim` removes the 25 `White_Space` code points; nothing is normalised |
| Budget | 20,000,000 evaluation steps per machine, then `E-RUNTIME` (the engine's; the counts are not identical, so a program that runs out may disagree) |
| Depth | 30,000 nested evaluations on a stack of 512 MB, then `E-RUNTIME` (`crates/world/src/stack.rs`): a recursion that does not end is a failing check, never a crash of the runner. A printer has its language's own stack and no such count; the judge has no program that recurses past it |

### The text of a value

`show` writes a value as source that reads back, wherever the language has such source. `"{x}"` is the same, but for `Text`, `Url` and `Token`, which it writes raw, and a `Date`, which it writes without `date` and its quotes: `2026-12-23`.

| Type | Text |
|---|---|
| `Time` | the largest of `d h min s ms us ns` that divides it: `10min`, `90s`, `-90s`, `0s` |
| `Decimal[s]` | all `s` digits, no point when `s` is 0: `19.90`, `-0.05` |
| `Exact` | without trailing zeros where the digits end (`1.075`, `2`), else the reduced fraction `1/3` |
| `Float` | `nan`, `inf`, `-inf`, else the shortest digits that read back: `ir/src/num/float.rs` |
| `Word`, `Id`, `Date` | `200u8`, `Id(7)`, `date"2026-11-24"` |
| `Url`, `Regex`, `Token` | `url"https://a.b"`, `re"a+"` as written, `Token("t1")`, escaped as `Text` is |
| `Bytes` | `b"ab\x00"`: printable ASCII as it is, `\"`, `\\`, `\n`, `\t`, any other byte `\xNN` in lower case |
| with a unit | one currency stands behind the number, `19.90USD`; any other unit in brackets, `9.81[m/s^2]`, `4[m]`, `1.08[USD/EUR]`. A fraction has brackets always: `1/3[USD]` |

In a literal with a prefix `{` stands for itself: there is nothing to interpolate, so `\{` is no escape in `b`, `url`, `re` and `date`.

A unit is its powers above 0 joined by `*`, or `1`, then `/` before each one below: `m*kg/s^2`, `1/s`, in the order of `Dim::powers` (`ir/src/ty/text.rs`, `dim_text`).

## Primitives

178, each with one meaning. "fails E" is a language failure; "stops CODE" halts the check.

Where one that gives an `Int` stands at a `Word`, a result outside of the word stops `E-CLAIM`, as a `Cast` into it does; after an `int.wrap..` there is none. Where one that gives a `List[Int]` stands at a List of something else, each item is what the node says: `int.split` of an amount, `bytes.list` as `List[u8]`.

| Primitive | Signature | Meaning |
|---|---|---|
| `eq` | `(T, T) -> Bool` | structural equality on every type but functions |
| `ne` | `(T, T) -> Bool` | not `eq` |
| `not` | `(Bool) -> Bool` | negation |
| `int.add` | `(Int, Int) -> Int` | exact sum; stops E-RUNTIME outside 128 bits |
| `int.sub` | `(Int, Int) -> Int` | exact difference; stops E-RUNTIME on overflow |
| `int.mul` | `(Int, Int) -> Int` | exact product; stops E-RUNTIME on overflow |
| `int.neg` | `(Int) -> Int` | negation; stops E-RUNTIME on overflow |
| `int.mod` | `(Int, Int) -> Int` | floored modulo: the result has the sign of the divisor (`-1 mod 4 == 3`, `1 mod -4 == -3`); divisor 0 fails DivByZero |
| `int.pow` | `(Int, Int) -> Int` | exact power; a negative exponent stops E-CLAIM; overflow stops E-RUNTIME |
| `int.div` | `(Int, Int) -> Int` | always stops E-OPEN: `/` on Int is an open choice (write `a.div(b, floor)`) |
| `int.band` | `(Int, Int) -> Int` | bitwise and; a negative operand stops E-CLAIM |
| `int.bor` | `(Int, Int) -> Int` | bitwise or; a negative operand stops E-CLAIM |
| `int.bxor` | `(Int, Int) -> Int` | bitwise xor; a negative operand stops E-CLAIM |
| `int.shl` | `(Int, Int) -> Int` | a * 2^b; a negative operand stops E-CLAIM; overflow stops E-RUNTIME |
| `int.shr` | `(Int, Int) -> Int` | floor(a / 2^b), 0 when b >= 128; a negative operand stops E-CLAIM |
| `int.lt` | `(Int, Int) -> Bool` | a < b |
| `int.le` | `(Int, Int) -> Bool` | a <= b |
| `int.gt` | `(Int, Int) -> Bool` | a > b |
| `int.ge` | `(Int, Int) -> Bool` | a >= b |
| `int.abs` | `(Int) -> Int` | absolute value; stops E-RUNTIME when it does not fit |
| `int.min` | `(Int, Int) -> Int` | the smaller |
| `int.max` | `(Int, Int) -> Int` | the larger |
| `int.clamp` | `(Int, lo: Int, hi: Int) -> Int` | the value pulled into lo..=hi; lo > hi stops E-CLAIM |
| `text.lt` | `(Text, Text) -> Bool` | code point order; a prefix comes first |
| `text.le` | `(Text, Text) -> Bool` | code point order |
| `text.gt` | `(Text, Text) -> Bool` | code point order |
| `text.ge` | `(Text, Text) -> Bool` | code point order |
| `text.size` | `(Text) -> Int` | number of code points |
| `text.bytes` | `(Text) -> Bytes` | its UTF-8 |
| `text.trim` | `(Text) -> Text` | removes Unicode White_Space (25 code points; not U+200B, U+FEFF, U+180E) from both ends |
| `text.lower` | `(Text) -> Text` | full Unicode lowercase mapping, no locale |
| `text.starts_with` | `(Text, Text) -> Bool` | prefix test |
| `text.contains` | `(Text, Text) -> Bool` | substring test (also `x in t`) |
| `text.split` | `(Text, sep: Text) -> List[Text]` | pieces between separators, empty ones kept; an empty separator stops E-CLAIM |
| `text.replace` | `(Text, old: Text, new: Text) -> Text` | every non-overlapping match, left to right; an empty `old` stops E-CLAIM |
| `text.take` | `(Text, Int) -> Text` | the first n code points (a negative n is 0) |
| `text.drop` | `(Text, Int) -> Text` | all but the first n code points (a negative n is 0) |
| `list.size` | `(List[T]) -> Int` | number of items |
| `list.first` | `(List[T]) -> T` | the first item; empty fails Missing |
| `list.last` | `(List[T]) -> T` | the last item; empty fails Missing |
| `list.get` | `(List[T], Int) -> Option[T]` | the item at an index from 0, or none |
| `list.index` | `(List[T], Int) -> T` | `xs[i]`: the item at i; outside fails Missing |
| `list.filter` | `(List[T], T -> Bool) -> List[T]` | the items the predicate keeps, in order |
| `list.map` | `(List[T], T -> U) -> List[U]` | f of every item, in order; the first failure wins |
| `list.flat_map` | `(List[T], T -> List[U]) -> List[U]` | the lists f gives, joined in order |
| `list.fold` | `(List[T], A, (A, T) -> A) -> A` | left to right from the start value |
| `list.all` | `(List[T], T -> Bool) -> Bool` | every item holds; stops at the first false; empty is true |
| `list.any` | `(List[T], T -> Bool) -> Bool` | some item holds; stops at the first true; empty is false |
| `list.find` | `(List[T], T -> Bool) -> Option[T]` | the earliest item that holds |
| `list.position` | `(List[T], T -> Bool) -> Option[Int]` | the index of the earliest item that holds |
| `list.sum` | `(List[Int]) -> Int` | the sum, 0 when empty; overflow stops E-RUNTIME |
| `list.sum_by` | `(List[T], T -> Int) -> Int` | the sum of f of every item |
| `list.min` | `(List[T]) -> T` | the least item in the value order, the earliest of ties; empty fails Missing |
| `list.max` | `(List[T]) -> T` | the greatest item, the earliest of ties; empty fails Missing |
| `list.min_by` | `(List[T], T -> K) -> T` | the item with the least key, the earliest of ties; empty fails Missing |
| `list.max_by` | `(List[T], T -> K) -> T` | the item with the greatest key, the earliest of ties; empty fails Missing |
| `list.contains` | `(List[T], T) -> Bool` | some item equals x |
| `list.distinct` | `(List[T]) -> List[T]` | the earliest of each group of equal items, in order |
| `list.sort` | `(List[T], desc: Bool) -> List[T]` | stable sort by the value order; desc reverses the order, not the ties |
| `list.sort_by` | `(List[T], T -> K, desc: Bool) -> List[T]` | stable sort by the key's value order; desc reverses the order, not the ties |
| `list.reversed` | `(List[T]) -> List[T]` | the items in reverse order |
| `list.take` | `(List[T], Int) -> List[T]` | the first n items (all when fewer); a negative n stops E-CLAIM |
| `list.drop` | `(List[T], Int) -> List[T]` | all but the first n items; a negative n stops E-CLAIM |
| `list.zip` | `(List[T], List[U]) -> List[(T, U)]` | pairs by position; unequal sizes fail Uneven |
| `list.group_by` | `(List[T], T -> K) -> Map[K, List[T]]` | items by key, order kept inside a group |
| `list.join` | `(List[Text], Text) -> Text` | the texts with the separator between |
| `list.concat` | `(List[T], List[T]) -> List[T]` | `a + b`: a then b |
| `list.push` | `(List[T], T) -> List[T]` | the list with x at the end |
| `list.insert` | `(List[T], Int, T) -> List[T]` | x put before index at (0..=size); outside fails Missing |
| `list.remove` | `(List[T], Int) -> List[T]` | the item at index removed; outside fails Missing |
| `set.list` | `(Set[T]) -> List[T]` | the elements in ascending value order |
| `set.of_list` | `(List[T]) -> Set[T]` | the set of the items |
| `set.size` | `(Set[T]) -> Int` | number of elements |
| `set.contains` | `(Set[T], T) -> Bool` | membership (also `x in s`) |
| `set.union` | `(Set[T], Set[T]) -> Set[T]` | `a + b` |
| `set.difference` | `(Set[T], Set[T]) -> Set[T]` | `a - b` |
| `set.insert` | `(Set[T], T) -> Set[T]` | the set with x; already there: unchanged |
| `set.remove` | `(Set[T], T) -> Set[T]` | the set without x; absent: unchanged |
| `map.size` | `(Map[K, V]) -> Int` | number of entries |
| `map.keys` | `(Map[K, V]) -> List[K]` | keys ascending |
| `map.values` | `(Map[K, V]) -> List[V]` | values in ascending key order |
| `map.entries` | `(Map[K, V]) -> List[Entry[K, V]]` | each key with its value, in ascending key order |
| `map.get` | `(Map[K, V], K) -> Option[V]` | the value at k, or none |
| `map.index` | `(Map[K, V], K) -> V` | `m[k]`: the value at k; absent fails Missing |
| `map.has` | `(Map[K, V], K) -> Bool` | `k in m`: k is a key |
| `map.remove` | `(Map[K, V], K) -> Map[K, V]` | the map without k; absent: unchanged |
| `range.size` | `(Range) -> Int` | how many numbers there are from lo to hi (before hi, for lo..<hi); 0 when hi comes first; overflow stops E-RUNTIME |
| `range.list` | `(Range) -> List[Int]` | the numbers lo..=hi (or lo..<hi) ascending; a last number more than ten million above the first stops E-RUNTIME |
| `range.has` | `(Range, Int) -> Bool` | `x in lo..=hi` |
| `trace.steps` | `(Trace[R]) -> List[Step[R]]` | the steps in order |
| `trace.states` | `(Trace[R]) -> List[World]` | the start world, then the world after each step |
| `step.event` | `(Step[R]) -> Event[R]` | the call: its rule and arguments |
| `step.reply` | `(Step[R]) -> Reply[R]` | Ok(value) or Err(failure); a refused step has before == after |
| `step.before` | `(Step[R]) -> World` | the world before the call |
| `step.after` | `(Step[R]) -> World` | the world after the call |

The next ones are for the numbers beyond `Int`.

| Primitive | Signature | Meaning |
|---|---|---|
| `int.div_round` | `(Int, Int, Rounding) -> Int` | the exact quotient, rounded; divisor 0 fails DivByZero; overflow stops E-RUNTIME |
| `int.wrap` | `(Int, bits: Int, signed: Bool) -> Int` | the low `bits` bits, read as two's complement when signed; `bits` and `signed` are literals |
| `int.wrap_mul` | `(Int, Int, bits: Int, signed: Bool) -> Int` | `int.wrap` of the exact product, which may pass 128 bits; `bits` and `signed` are literals |
| `int.wrap_pow` | `(Int, Int, bits: Int, signed: Bool) -> Int` | `int.wrap` of the exact power; a negative exponent stops E-CLAIM; `bits` and `signed` are literals |
| `int.trailing_zeros` | `(Int, bits: Int) -> Int` | zero bits below the lowest 1 of the low `bits` bits; of 0, `bits` |
| `int.leading_zeros` | `(Int, bits: Int) -> Int` | zero bits above the highest 1 of the low `bits` bits; of 0, `bits` |
| `int.count_ones` | `(Int, bits: Int) -> Int` | the 1s among the low `bits` bits |
| `int.wrap_shl` | `(Int, Int, bits: Int, signed: Bool) -> Int` | `int.wrap` of a * 2^b, `a` being such a word; a `b` outside of 0..<bits stops E-CLAIM; `bits` and `signed` are literals |
| `int.wrap_shr` | `(Int, Int, bits: Int) -> Int` | floor(a / 2^b), `a` being such a word; a `b` outside of 0..<bits stops E-CLAIM; `bits` is a literal |
| `int.split` | `(Int, Int) -> List[Int]` | b numbers that sum to a: each is trunc(a / b), and the first ones, as many as are left over, are one further from 0; b = 0 fails DivByZero, a negative one stops E-CLAIM, one above ten million stops E-RUNTIME |
| `exact.of` | `(Int, scale: Int) -> Exact` | n / 10^scale; `scale` is a literal |
| `exact.add` | `(Exact, Exact) -> Exact` | exact and reduced; a part past 128 bits stops E-RUNTIME, here and below |
| `exact.sub` | `(Exact, Exact) -> Exact` | exact difference |
| `exact.mul` | `(Exact, Exact) -> Exact` | exact product |
| `exact.div` | `(Exact, Exact) -> Exact` | exact quotient; divisor 0 fails DivByZero |
| `exact.pow` | `(Exact, Int) -> Exact` | exact power; a negative exponent stops E-CLAIM |
| `exact.neg` | `(Exact) -> Exact` | negation |
| `exact.abs` | `(Exact) -> Exact` | absolute value |
| `exact.min` | `(Exact, Exact) -> Exact` | the smaller |
| `exact.max` | `(Exact, Exact) -> Exact` | the larger |
| `exact.lt` | `(Exact, Exact) -> Bool` | a < b, by value |
| `exact.le` | `(Exact, Exact) -> Bool` | a <= b |
| `exact.gt` | `(Exact, Exact) -> Bool` | a > b |
| `exact.ge` | `(Exact, Exact) -> Bool` | a >= b |
| `exact.round` | `(Exact, scale: Int, Rounding) -> Int` | x * 10^scale, rounded: a decimal of that scale; `scale` is a literal |
| `exact.clamp` | `(Exact, lo: Exact, hi: Exact) -> Exact` | the value pulled into lo..=hi; lo > hi stops E-CLAIM |
| `exact.sum` | `(List[Exact]) -> Exact` | the sum, 0 when empty |
| `float.ratio` | `(Int, Int) -> Float` | the Float nearest to the exact a / b, ties to even; b = 0 gives inf, -inf or NaN by the sign of a |
| `float.add` | `(Float, Float) -> Float` | binary64, nearest, ties to even; never fused, never reordered |
| `float.sub` | `(Float, Float) -> Float` | as float.add |
| `float.mul` | `(Float, Float) -> Float` | as float.add |
| `float.div` | `(Float, Float) -> Float` | as float.add; by zero gives inf, -inf or NaN |
| `float.pow` | `(Float, Int) -> Float` | r = 1.0, then n times r = r * x; a negative exponent stops E-CLAIM |
| `float.neg` | `(Float) -> Float` | negation; of 0.0, 0.0 |
| `float.abs` | `(Float) -> Float` | absolute value |
| `float.sqrt` | `(Float) -> Float` | the correctly rounded square root; of a negative number, NaN |
| `float.min` | `(Float, Float) -> Float` | the smaller; NaN is the greatest number |
| `float.max` | `(Float, Float) -> Float` | the larger |
| `float.lt` | `(Float, Float) -> Bool` | a < b in the order with one NaN, last, and one zero |
| `float.le` | `(Float, Float) -> Bool` | a <= b |
| `float.gt` | `(Float, Float) -> Bool` | a > b |
| `float.ge` | `(Float, Float) -> Bool` | a >= b |
| `float.round` | `(Float, Rounding) -> Int` | exact; NaN and the infinities fail NotFinite; past 128 bits stops E-RUNTIME |
| `float.clamp` | `(Float, lo: Float, hi: Float) -> Float` | the value pulled into lo..=hi, NaN being the greatest number; lo > hi stops E-CLAIM |
| `float.exact` | `(Float) -> Exact` | its exact value; NaN and the infinities fail NotFinite; a part past 128 bits stops E-RUNTIME |
| `float.sum` | `(List[Float]) -> Float` | 0.0 when empty; else sum(first m) + sum(rest), m the largest power of two below the length |
| `range.has_of` | `(Range[T], T) -> Bool` | `x in lo..=hi` over any ordered type but Int, by the value order |

The last ones are for `Bytes`, dates, addresses, patterns over text, arrays, data and the times of a trace. Of these the lowering makes only `text.matches`, `bytes.*`, `date.*`, `url.*`, `array.*`, `step.at` and `world.at`; the evaluator runs these and refuses the others with `E-UNSUPPORTED`. `pending.rs` refuses a program with a primitive for every printer that does not have it.

| Primitive | Signature | Meaning |
|---|---|---|
| `text.matches` | `(Text, Regex) -> Bool` | the automaton accepts the whole text |
| `bytes.size` | `(Bytes) -> Int` | number of bytes |
| `bytes.index` | `(Bytes, Int) -> Int` | the byte at i from 0, 0..=255; outside fails Missing |
| `bytes.take` | `(Bytes, Int) -> Bytes` | the first n bytes, all when fewer; a negative n is 0 |
| `bytes.drop` | `(Bytes, Int) -> Bytes` | all but the first n bytes; a negative n is 0 |
| `bytes.concat` | `(Bytes, Bytes) -> Bytes` | `a + b` |
| `bytes.text` | `(Bytes) -> Text` | strict UTF-8; anything else fails NotText |
| `bytes.list` | `(Bytes) -> List[Int]` | every byte, 0..=255 |
| `bytes.of_list` | `(List[Int]) -> Bytes` | an item outside 0..=255 stops E-CLAIM |
| `bytes.of_int` | `(Int, count: Int, little: Bool) -> Bytes` | the low 8 * count bits, two's complement; `count` and `little` are literals |
| `bytes.int` | `(Bytes, little: Bool, signed: Bool) -> Int` | the number those bytes are; at most 8 of them |
| `bytes.lt` | `(Bytes, Bytes) -> Bool` | byte order; a prefix comes first |
| `bytes.le` | `(Bytes, Bytes) -> Bool` | byte order |
| `bytes.gt` | `(Bytes, Bytes) -> Bool` | byte order |
| `bytes.ge` | `(Bytes, Bytes) -> Bool` | byte order |
| `date.year` | `(Date) -> Int` | the year, 1 to 9999 |
| `date.month` | `(Date) -> Int` | the month, 1 to 12 |
| `date.day` | `(Date) -> Int` | the day of the month, 1 to 31 |
| `date.weekday` | `(Date) -> Int` | 1 for Monday to 7 for Sunday |
| `url.scheme` | `(Url) -> Text` | `https`, without its `:` |
| `url.host` | `(Url) -> Text` | between the `//` or the `@` and the port or the path; `[::1]` with its brackets |
| `url.port` | `(Url) -> Option[Int]` | none where it is not written |
| `url.path` | `(Url) -> Text` | `/a/b`, up to the first `?` or `#`; empty where nothing follows the host |
| `url.query` | `(Url) -> Option[Text]` | from behind the first `?` to the first `#`; none without a `?` before it |
| `url.fragment` | `(Url) -> Option[Text]` | behind the first `#` |
| `array.index` | `(Array[T, n], Int) -> T` | the item at i from 0; outside stops E-CLAIM |
| `array.fill` | `(T, n: Int) -> Array[T, n]` | n times the value; `n` is a literal |
| `array.list` | `(Array[T, n]) -> List[T]` | its items in order; what a `list.*` reads of an array |
| `atomic.new` | `(T) -> Atomic[T]` | a place that starts with the value |
| `atomic.value` | `(Atomic[T]) -> T` | what it holds, in a law or a test, beside which nobody runs |
| `atomic.load` | `(Atomic[T], order: Text) -> T` | what it holds; `order`, here and below, is the literal `relaxed`, `acquire`, `release` or `seq` |
| `atomic.store` | `(Atomic[T], T, order: Text) -> Atomic[T]` | only in a `Mutate`, as the two below: one step on the place |
| `atomic.add` | `(Atomic[T], T, bits: Int, signed: Bool, order: Text) -> Atomic[T]` | goes on at the smallest value past the largest; `bits` and `signed` are literals |
| `atomic.replace_if` | `(Atomic[T], old: T, new: T, order: Text) -> Atomic[T]` | fails Changed, and changes nothing, where it does not hold `old` |
| `data.field` | `(Data, Text) -> Data` | the field or named argument; absent fails Missing |
| `step.at` | `(Step[R]) -> Time` | the time of the step |
| `world.at` | `(World) -> Time` | when a world of a trace came to be |

### Numbers

A primitive computes with the number that is stored, whatever the type of its argument says: `int.add` takes two `Time`s, and the type of the node says that it gives one. So the lowering has made every choice that the types ask for, and a printer makes none.

| Written | Lowered |
|---|---|
| `Date`: days from 1970-01-01 | `<` and `late - due` as an `Int`; `due + 3` and `due - 3` are the sum as an `Int` and a `Cast` of it: a day the calendar does not have, before 0001-01-01 or after 9999-12-31, -719162 to 2932896, stops `E-CLAIM` there |
| `Url` | a text in the normal form of the URL standard, which the front end has seen to: `==` is that of the texts, and `url.*` only cut it |
| `Time` | `+ - * <` and `min max clamp abs` as an `Int`; `a / b` is `float.ratio`; beside a `Float` it is `float.ratio(t, 1000000000)`, its seconds |
| `Decimal[s]`, `Money`: whole numbers of the last digit | as an `Int` where both have one scale, and times an `Int`. A sum of two scales first brings the one with fewer digits to the other by `int.mul` with a power of ten; a comparison of two scales, any other product, `/` and `^` take both as fractions by `exact.of` |
| `Decimal`: a fraction | `exact.*`. `.round(mode)` is `exact.round` to the digits its place keeps; `a.div(b, mode)` is `int.div_round` of two amounts of one scale, else `exact.round` of the quotient to no digit; `split` is `int.split` |
| `Money * Float`, a rate | `exact.mul` with `float.exact` |
| `u8 .. i64` | `+ - -x` and `invert` are `int.wrap` of the exact answer, `* ^ shl shr` have a primitive of their own, `mod div abs` give an `Int` that has to fit. `band bor bxor` take the low bits of a word below 0, by `int.wrap` without a sign, and wrap the answer. `u8(n)` and `w.int` are a `Cast`, and so is a word used as an index or a count of bits |
| `Float` | `float.*`. `^` multiplies one after another and `sum` adds in one fixed tree, for each rounding shows |
| `Bytes` | `bytes.*`. `x.to_bytes(little)` is `bytes.of_int` of the bytes that the word has; `u16.of_bytes(b, big)` asks `bytes.size` first, fails `BadLayout` when it is not 2, and is `bytes.int` |
| `x ± by` | the range from `x - by` to `x + by`, both computed once; a share is `by` times the size of `x` |
| `xs.sum(f)` | whole numbers as `list.sum_by`; fractions and floats as `exact.sum` or `float.sum` of `list.map` |

Statements come in one form where the language has two, and without what no answer needs, so that no printer has to look for it:

| Written | Lowered |
|---|---|
| `xs = xs + [x]` of a local or a state, where making `x` does not write to `xs`: of a state, where it calls no rule, no function value and nothing outside | `xs.push(x)`, a `Mutate` |
| `match x { y => .. }`, `if x.is(y) { .. }`: the pattern takes every value of a local, and nothing reads `y` | what stands behind it, in its place |
| what follows a statement that always leaves | left out. The checker refuses it where the text shows it, `E-MATCH-DEAD` |

## The world

What a program is beside its states: a clock, what waits, what falls due, runs of tasks, chance. This section is the meaning, in no language's types; [30](../../../docs/idea/30-type-rules.md) section 10 is the rule it spells out. `vectors/` holds what a second, small model says of each paragraph ("Vectors", below). A side that differs from a vector is wrong, or this text is: never a matter of taste.

**Words.** A call comes from **outside** when no rule is around it: from the body of a test, from the queue, from the clock, from a step of a task, from a trace. A **commit** is such a call that ends well, with all it called. To **settle** is to run what waits until nothing does; time stands still. `pick(n)` is `0` without a draw when `n` is 1, else `below(n)` of the stream that the paragraph names.

### Its parts

| Part | Is | At the beginning |
|---|---|---|
| `now` | nanoseconds since the world began | 0 |
| commits | how many there were | 0 |
| queue | what waits for a turn, in the order it was asked for: a delivery of an event to one listener, or a call that a run left behind (`exhausted`), each with the number of the commit that asked | empty |
| timers | for each `@on(every(d))` and `@on(tick(r))`, by its name, `Timer.name`, when it is due next | its first time after 0 |
| since | for each place of a flow that has an edge with `after`: when it took its variant | 0 for a place of the initial world |
| replies | for each `@idempotent` rule, by key: the arguments and the reply of the first call that ended well | empty |
| runs | for each task, by key: number, arguments, attempt, tries, when the attempt began, until when it sleeps, journal, and how it ended | empty |
| dead | runs that ended in failure, in the order they ended | empty |
| chance | `seed`; `words`, a state of SplitMix64; how many ids, how many starts there were | `seed` = `words` = the world's seed; 0; 0 |

- All of it commits and rolls back with the states, for a call from outside and for a rule inside a rule alike. A call that is refused leaves **nothing**: no event, no start, no reply, no id drawn, no commit counted.
- None of it is a part of the world that a program sees: not of `==`, `show`, the digest, `t.states`, nor of a drawn world.
- **The world's seed** is `seed_for(seed, "<check>#world", i)`: for a test `<check>` is its name and its arguments, `m.pays(1, "a")`: each as `show` prints it, `_` for one that takes its default, and `m.pays()` without any; `i` is 0; for a law, its name and the number of the trace. A test that starts from another goes on with that one's.
- What is no part of the world, and still goes on where a test starts from another: the pretends that answer, what they were told and hold, and the faults that are still to come. [Given worlds](#given-worlds) says how.

How these stand in a LIR, and what is left to a runtime: "In the LIR", below.

### A call of a rule

"What each node means" has the prologue. In full, the first that says no ends it:

| # | What | When it says no |
|---|---|---|
| 1 | arguments, defaults, `conform` | stops `E-CLAIM` |
| 2 | guards of kind `Access`, in order | the clause's error; `NotFound` where none is written |
| 3 | `replay`: the key is evaluated over the parameters. Known with equal arguments: **the kept reply is the reply, nothing else runs, nothing changes**. Known with others | fails `KeyReused` |
| 4 | guards of kind `Edge` | fails `Forbidden` |
| 5 | `pre` | stops `E-CLAIM-PRE` |
| 6 | guards of kind `Guard`, in order | the clause's error |
| 7 | `olds`, the body, `conform` of the result, `post` | as they say |
| 8 | `replay`: key, arguments and reply are kept | |

- A failure while a condition is evaluated is a no, so a `Missing` row and a denied one look alike. The data of an error is evaluated only when its clause says no.
- Every call is asked, also one inside a rule and one a test makes; a rule inside a rule is asked with the `by` it is given.
- "Equal arguments" are all of them, defaults filled in, `by` included.
- A refusal is never kept: the next call with that key runs.
- On an exposed call (a trigger with a caller, a surface of an app) a refusal `Missing` leaves as `NotFound`. A call in a test sees `Missing`.

### `@pre`, `@post` and `old`

A `fn` and a rule have `pre` and `post`, conditions in the order written, and `olds`, the values that `post` reads from before the body, each with the name of a local. A rule asks them where the table above says; a call of a `fn` is: arguments, defaults and `conform`; `pre`; `olds`; the body; `conform` of the result; `post`.

| Part | Scope | When it says no |
|---|---|---|
| `pre`, each in turn | the parameters | false, or a failure while it is evaluated: stops `E-CLAIM-PRE` at `Contract::span` |
| `olds`, each in turn | the parameters | a failure: stops `E-CLAIM-POST` at the span of the value |
| `post`, each in turn | the parameters, the locals of `olds`, and `result`, which is what the call gives | false, or a failure: stops `E-CLAIM-POST` at `Contract::span` |

- **A broken one is no failure.** It halts the check as a broken claim does. No `else` and no `try_call` handles it, `@fails` says nothing of it, and a rule that it stops leaves the world as it was.
- **`olds` are read once, all of them, before the body**, also those that `post` then does not come to. A state in `post` outside of them is as the body left it. `old(balance)[from]` reads the state before, and `from` as it is.
- What a condition binds (`x.is(Some(v)) and v > 0`) is gone behind it.
- Every call is asked, also one inside a rule, one inside a condition, a row of `@cases` and one that a test makes. A reply that `replay` kept asks neither. Of a `fn` with `memo`, `pre` is asked of every call, the rest only where the body runs.
- A contract of a `fn` that sees only the rows its caller may read (Rows) sees those too, each read anew where the contract is asked: it stands outside of the body.
- **A drawn call is its drawer's.** One that a `pre` of the rule itself rules out is not made: it is no step of the trace, nothing has changed, and the trace goes on with its next choice, out of the same stream. Any other broken `pre` is a fault of the program and ends the law: of a rule that a body calls, and of a `fn` that a condition calls on its way.

### Commits and conflicts

One call from outside is one commit, however many rules it calls. `store.conflict(n)` makes `n` more commits lose a race, the next ones: a call **that would end well** is undone, conflicts still to come are one fewer, and it runs again from its arguments; the fifth loss of one call is not run again, the call fails `Contended`. Since a run again draws the same ids and numbers, only the fifth can be seen. A refused call has no commit and uses no conflict. Deliveries, starts and the rules that steps of a task call are calls from outside; a deadline and the end of a run are commits that lose no race. A read of core in a task and a call to the outside are steps, but no commits: they use no conflict and count none.

### Events and the queue

1. `e.emit(args)`: the arguments are evaluated, defaults filled, each `conform`s; then one delivery per listener goes to the end of the queue, listeners in the order of `Event.listeners`. It carries the number of the commit it is a part of. Nothing runs before that commit.
2. A **lane** is a commit and a listener. Within a lane, deliveries keep their order; lanes overtake each other. What may run now, `ready`, is: the first of each lane, in queue order; then the runs that live and neither sleep nor wait for another, by number.
3. A delivery leaves the queue and calls its listener from outside: `Listener.args` says which argument of the event each parameter takes, one without has its default. When the listener refuses, the delivery was made all the same; it is not tried again, and it fails nobody else. A stop (`E-CLAIM`, a hole, a foreign body) ends the check.
4. A listener that is a task: the delivery starts a run ("Tasks", 1). `KeyReused` is then its refusal.
5. To settle: while something is `ready`, `perform` number `pick(ready)`. In a test the stream is `Rng(seed_for(seed, "<check>#order", 0))`, one for the whole test, `<check>` as in the world's seed. The 100,001st turn that follows one call stops `E-RUNTIME` ("What follows one call", below).
6. A test settles after each call, each `t.start(..)` and each thing that falls due, before its next step looks at anything. A listener's refusal does not fail the test. So nothing but a run that sleeps is under way between two steps, and `crash()` there changes nothing.

**What follows one call** is counted in turns, 100,000 at most. Each `perform` is one. A call of a test, a `t.start(..)` and each thing that falls due in `clock.advance` begin a new count. One `tasks.drain()` is one count, however often it settles, and so is one direct call of a task that waits for its run ("Tasks", 12); there each sleep and each deadline that is over is a turn too. A timer that rings while a direct call waits is none, and what it causes has a count of its own. An app counts nothing: it does one thing after another, and no turn of it follows a call.

The message is the same on every side: `` `main.back` and `main.there` start each other again and again: 100000 turns followed one call``. The names are those of whoever keeps it going: `who(turn)` of each of the last 1,000 turns after which `unfinished()` was no less than before it, each once, in the order of text. Of several all but the last stand with `, ` between them. Of one it is `` `main.there` starts again and again``, of none `what waits does not come to an end`.

### Time

| | |
|---|---|
| `now()` | the same during a whole rule, for time moves only between commits. A rule that falls due sees its due time |
| `clock.at(t)` | `now = t`, also backwards. Nothing happens and nothing settles. Each timer is due next at its first time after `t`: what it jumped over is gone. A deadline and a backoff that it jumped over are overdue. `t < 0` stops `E-CLAIM` |
| `clock.advance(d)` | `target = now + d`; while something is due at or before `target`: take the first, `now = max(now, its time)`, do it, settle. Then `now = target`. `d < 0` stops `E-CLAIM`. In a trace it may end sooner ("Time", below) |
| `tasks.drain()` | settle; while a run sleeps: take the first of deadlines and sleeping runs, as above. Then each timer is due next after `now`: what passed is gone |

- **Only `clock.advance` and `tasks.drain` make due things happen.** Something overdue waits for the next of them, `clock.advance(0s)` included.
- What falls due: a timer (it calls its rule, or starts its task, and is due next at `next(due)`), a deadline of a flow, a run whose backoff is over (it stops sleeping, so the settle takes it up). A run that waits for another inside a `timeout` sleeps so until that is over ("Tasks", 6).
- **The first** is the one with the least time; at one time, the one that stands first in the source: modules in the order of `Lir.modules`, then the position of the rule, the `@edge` or the task. Of one rule or task: its timers, as its `@on` stand, before its runs that sleep; the runs by number. Two deadlines of one edge go by place, in the value order.
- `every(d)`: at every multiple of `d`: `(t div d + 1) * d` after `t`. `tick(r)`: the k-th time is `floor(k * 10^9 / r)`, so it never drifts; after `t`, `k = ceil((t + 1) * r / 10^9)`.
- A timer whose rule refuses is not tried again before its next time.

**A tie** goes by source order in a test, which has one story: the card's rule, and the one place where the order of declarations means something. A trace has both stories: of `n` things due at the same least time it takes number `pick(n)`, in source order, each time it looks. `vectors/world/ties.slg` holds every tie.

### Chance

| | |
|---|---|
| `Id.fresh()` | with `n` ids so far: `2^32 + (((n xor (seed mod 2^32)) * 0x9E3779B1) mod 2^32)`. No two are equal before `2^32` of them, none is one a test writes by hand, and their order says nothing |
| `random.int(lo..=hi)` | two words, the high one first: `lo + (high * 2^64 + low) mod (hi - lo + 1)`. **Two words whatever the range is**, `lo = hi` too: not the runtime's own `between`, which draws none there. An empty range stops `E-CLAIM` |
| `random.token()` | two words as 32 lower-case hexadecimal digits, the high one first |
| `random.seed(n)` | `words = n mod 2^64`. Ids go on as they were |

A word is one step of SplitMix64 on `words`. All of it is for tests; a runtime takes the real clock and the system's entropy.

### Flows

A **place** of a flow is a record of its type inside a state, under fields, map values, `Some`, variants and tuples; it is named by the keys on the way. A record inside a `List` or a `Set` has no name of its own (after `remove(0)`, place 0 is another record): the lowering refuses a flow that has one with `E-UNSUPPORTED`.

| A write by rule `r` | Is |
|---|---|
| to the flow's field itself | a move, also to the variant it holds |
| to anything around it (the record, the map) | for each place there before and after: a move where the variant differs |
| that makes a place appear | no move, any variant; `since = now` |
| that makes a place go | no move; its `since` goes too |

- A move from `A` to `B` needs an edge `A -> B` with `via: r`, where `r` is the innermost rule whose body has the write. Without one it fails `IllegalMove`. An edge's `by` that was not asked at entry (step 4 of a call) is asked at the write, of the row as it was: no is `Forbidden`. Asked at entry, a place that is not there and a move that has no edge ask nobody: the body says `Missing` or `IllegalMove`.
- Each statement is looked at by itself: a rule that writes twice makes two moves. The write comes first: a value that breaks the claims of its place stops, a place that is not there is `Missing`, and only then does the move need its edge. A move sets `since = now`, so a self-move starts `after` anew.
- **A deadline.** An edge `A -> B` with `after: d` is due at `since + d` while the place holds `A`. It is a commit of its own without a caller: it writes `B`, `since = now`, and the claims around the place are checked as at any write. A place that moved, went or began anew has no deadline of its earlier stay.
- **Its name** in a trace. Where records of the type can stand in one way only, its deadlines are calls of `Life`, the flow; where in several (two states, two fields), of `Life_orders_item`: the flow, the state, and the names of the fields and variants on the way, a place in a tuple by its number.

### Rows

`Lir.rows` has the states with an `@access` of their own, each a `Map` to a record: who (a field of the row that holds the caller, or a function over the caller, or over both) may do what (read, create, update, remove).

- **The caller** is the parameter `by` of the rule under way; of a rule without one, that of whoever called it. A call from outside of a rule without `by`, a delivery, a timer and a deadline have none, and then nobody is asked.
- **Before a write** to such a state, after its value, its arguments and its keys are there. A place in the row of a key updates that row, whatever it holds and whatever is written; the whole row of a key that is not there creates it; `remove(k)` of one that is there removes it. A write of the whole state does so with each row that will differ. Each is asked about the row as it is, a new one as it will be: some clause with that word has to say yes, and one that fails says no. Else the write fails `Missing`, and is not made.
- **An answer.** A function in `Lir.queries`, one with an `@access`, sees of such a state the rows that its `by` may read, and so does every function that it calls. One of `Lir.queries` that it calls is asked in the whole state, for the `by` that it is given.
- **A step of a task** is done for whoever called the task. A rule without `by` that writes rows is called through one that `expand` makes, `Rule.on_behalf`, whose first parameter is the caller; in a trace that call is one of the rule it stands for, by the other arguments. A task without `by`, whose steps are the caller's, is copied the same way. One with a run of its own does its steps for its own `by`, or for nobody.

### Tasks

A **run** is one start of a task, with one key. An **attempt** is one pass over its steps, from the first. Its **journal** holds what each step gave.

1. **To start** (`t.start(args)`, a delivery to a task, a timer on a task) is a part of the commit it stands in: arguments and defaults `conform`; then `@access`, asked now: a no fails the start as `KeyReused` does, takes no key and says nothing of one; the key is `@idempotent`'s, evaluated now, else `#` and the number of the start. When the key is known:

   | The run under that key | The start |
   |---|---|
   | has other arguments | fails `KeyReused`: in a rule, that fails the rule |
   | lives | joins it: nothing happens |
   | ended well | is answered by its reply: nothing happens |
   | ended in failure | is a new run under the same key |

   A new run gets the next number, and its first attempt waits among the `ready`.
2. **An attempt** evaluates the guards (`Access`, `Edge`, `pre`, `Guard`) and the body from the beginning. A yes of the guards is journalled: it is asked once per attempt.
3. **A step** is a call of a rule, `t.start(..)`, an operation of a handler, whether it waits for somebody outside (kind `Task`) or only asks, a read of core (`now()`, `Id.fresh()`, `random.*`), an `all` or a `race`. Steps of one body are numbered from 0 as they are reached; the number is their place in the journal. Its arguments are no part of a step: they are evaluated when it is reached, which in a branch may be long before it is made. What a rule gives, its value or its failure, is journalled in the rule's own commit; what the outside gives, after the reply. A step in the journal is not done again: it gives what it gave.
4. **A look** is a read of state by the body itself. It is no step and takes no number; it is journalled under a count of its own, so a body that is evaluated again takes the same branches.
5. **A task called by a task.** One that promises something of its runs, by `@idempotent`, `@retry`, or `@within` with `over: stop` or `over: refuse`, has a run of its own, whoever calls it ([016](../../../docs/decisions/016-a-called-task-has-its-own-run.md)):

   | | |
   |---|---|
   | the call | is one step: it starts the run as in 1, a commit of its own. Where that is refused, the step fails so; where a kept reply answers, the step gives it. A run that it began or joined is written into the journal in that commit, and the caller **waits** for it |
   | while it waits | the caller is not `ready`. A crash loses nothing: the journal says what it waits for, and the call is not made again |
   | when that run ends | its value or its failure takes the place of the waiting in every journal that has it, in the same commit, and each run that waits for it is `ready`: its body is looked at, and may have to wait on |
   | what the caller sees | how the run ended, and nothing of its tries. Backoffs, budget, `exhausted` and the line in `tasks.dead` are the called task's |
   | the caller's next attempt | calls again: it joins the run that lives, or gets the reply that was kept |

   Any other task that a task calls is no run: its body is a part of this one, a block with one branch (6).

   A run that waits only for runs which come to wait for it never ends. Where the text shows it, the check refuses the call, `E-DECL-CYCLE`; else a check that comes there ends `F-BLOCKED`, when the last of them begins to wait.
6. **`all` and `race`** are one step, number `i`, of which branch `b` has steps `[i, b, 0]`, `[i, b, 1]`, ... Look at every branch in source order, each as far as it gets without a new step. Then:

   | | `all` | `race` |
   |---|---|---|
   | first | a branch failed: the block fails as the lowest of them | a branch ended well: the value of the lowest of them |
   | then | all ended: the tuple of their values | all failed: fails as the lowest |
   | then | | `now >= start + d` of its `timeout(d)`: fails `Timeout` |
   | then | no branch that is left needs a new step, each waits for a run: the block waits for all of these | the same, until `start + d` at most, which falls due as the end of a backoff does |
   | else | branch `pick(n)` of the `n` that need a new step makes it, and the block is looked at again | the same |

   `start` is journalled when the block is reached, its outcome when it has one. The branches left over make no more steps, what they committed stays, and a run that one of them called goes on by itself. A `timeout` is no branch.
7. **The key of a call to the outside** is the run's key and the step's number, equal in every attempt: `<task>/<key>/<number>`, the numbers of a branch joined by dots. That the number is that of the same call in every attempt is the check's to see (`crates/check/src/repeat/`): a program in which it may be another is refused before it is lowered.
8. **The end of an attempt.** Its value, after `conform` and `post`, ends the run well. On a failure `e`, the clause of `@retry` that counts is the first with `on: e` or without `on`:

   | | |
   |---|---|
   | there is one, and this run made fewer attempts than its number | a new attempt: the same key, an empty journal, the attempt's number one higher. It sleeps until `now + backoff`; without a backoff it does not sleep |
   | else | the run ends in failure. In that commit the `exhausted` rule of that clause, or else of the first clause that names one, goes to the queue; its parameters take the task's arguments of the same names, and a parameter without one takes its default when the rule runs |

   `backoff: d` is `d` each time; `exponential` is 1 s after the first attempt, then twice the one before, never above 1 h.
9. **Attempts are numbered by key**, from 1, over all runs and direct calls of it (`run.attempt`); `@retry` counts those of the run. `run.due` is `now` at the start or the direct call that made the run, for a timer the time at which it fell due, and the same in all its attempts; `run.key` is the key as `show` prints it, `#` and a number without `@idempotent`. In the steps of a task that a task calls they are those of the run they belong to. Asking is no step and no look: they cannot change within an attempt. In the key itself `run.due` is `now`.
10. **What stays of a run:** with `@idempotent`, its arguments, its number of attempts and how it ended; without, nothing. `tasks.dead` lists the started runs that ended in failure: `task` by its whole name, `key` as `show` prints it, the last `attempt`, `error` as it stands after `fail`, `at`. A key is in it once, and leaves it when it ends well.
11. A failed attempt undoes nothing: what its steps committed stays.
12. **A direct call in a test** is one attempt: access first, then the key as in 1 (a run that ended well gives its reply), then the body. It calls no `exhausted` and is not in `tasks.dead`. Nothing else runs before it has ended, unless it waits for a run that it called. From then on, until it has ended: the test settles, with this run among those that are `ready`; then the first thing that is due happens, as in `clock.advance`, timers and deadlines too, and the test settles again. `now` stays where that ends. A call of a key whose run **lives** joins that run: it does the same until the run has ended, with all tries that run has left, and how it ended is the reply.
13. **In a test** a run that is picked goes to the end of its attempt; **in a trace** it makes one new step and all that needs none after it.
14. **A crash** loses where evaluation stood, never the journal: the run goes on from it. A crash inside a call to the outside, after the call was made and before its reply was journalled, makes that call again, with the same key.
15. `@within(d)` of a task counts from the beginning of the attempt. Before each new step, when `now - began > d`: `over: stop` ends the attempt well with `()`, which only a task without a result may say; `over: refuse` fails it with `Overrun`; `over: report` lets it go on. An attempt has no items to count, so `per` on a task is `E-UNSUPPORTED`. On a `fn` or a rule it is data in a check, where no time passes inside one; an app asks its target for it (`plan.rs`).

### Faults of the outside

`net.drop(n)`, `net.duplicate(n)` and `store.conflict(n)` add `n` to those of their kind that are still to come. The first two hit operations of kind `Task` that say what a lost call fails with (`fails`); no other call uses one. In a trace they come before what is drawn or planned: such a call takes no draw, and a planned one still counts it. They are there where a law starts at a test that asked for them, and what is left at the end of the trace comes in its tail. One call uses one fault, the first there is of:

| Fault | The call |
|---|---|
| `net.drop(n, leg: request)` | is not made, and fails |
| `net.drop(n)` | is made; its reply is lost, and it fails |
| `net.duplicate(n)` | is made twice; the first reply counts |

### Given worlds

The items of a `@given` are put together from left to right, each into the world that the ones before it left. The pretends that it names (`Install`) are installed before all of them, each told its configuration and at its starting state; their handlers are its **own**.

| Item | Does |
|---|---|
| `Place` | writes the value to the place after `conform` of the value and of its key; then `since` as for any write from outside every rule ("Flows"). The rest of the state stays |
| `Do` | performs an operation of a test: `clock.at(9h)`, `random.seed(7)`, `http.reply(503)` |
| `Test`, the first of them | the world that the test ended in, all of it: what waits, the clock, the numbers to come |
| `Join`, a test behind another item | runs the test as `Test` does, binds each name of `takes` to what its state holds at that end, and evaluates `call` as a rule would: it is no commit |

`Join` is made by `expand` (`expand/given.rs`), and the rule it calls has the whole meaning, so a runtime has nothing to compare:

- A module that the test left other than it began is written, all its states and their `since`. When an item before it gave that module too and it stands otherwise, the rule fails.
- The replies that rules have kept are added; two replies for one key have to be the same.
- A ledger takes from the other what it has not as often: equal values are the same ones, as the two agree on the states that say so.
- A device that the test left other than it began, or wrote to, has its registers set, and what was written follows what was written before. When an item before it set that device too and the two differ, the rule fails.
- The clock is set when the test moved it. When an item before it set the clock to another time, the rule fails.
- What waits at the end of that test stays behind; the number of the next commit is the larger of the two.

**The handlers of that test**, for `Test` and for `Join` before its call. For each handler that is not own three things are compared, each being the pretend that answers, its configuration and its state, a record (`Pretend.records`) as it began: what stands, what the test ended with, and what every run begins with. Where the end is as the beginning or as what stands, nothing changes. Else, where what stands is as the beginning, the end takes its place; and where it is not, the two items differ. The faults still to come, all four counts as one thing, go the same way. A runtime does this itself (`take_over`), for a pretend's state is no state of the LIR.

A `Join` whose call fails, and handlers that differ, end the test `E-WORLD`, at the test: neither item is overruled without a word.

### Traces

A trace is a list of choices from a start. Everything is drawn from the trace's own stream (`Rng(seed_for(seed, "<law>", i))`, "Tests as data").

**The start.** A drawn world begins at time 0, with an empty queue and no run: each place of a flow took its variant then, each timer is due at its first time after 0. One that calls have led to is made by `below(prefix + 1)` calls of `Law.start_rules` with drawn arguments, each followed by at most 100 of what is `ready`, `pick(ready)` each time. (`start_rules` holds no task, no rule of a timer and none that listens to an event the program emits: those run when their time or their event comes. [Which it holds](#a-law-over-a-trace)) There, whatever is still under way is forgotten: the queue, the runs that live, the deliveries that could come again. No fault hits those calls.

**A choice**, at most `steps` of them and none once the trace has 2,000 steps (`LONG` in `crates/world/src/choice.rs`), is one kind of those that are possible, by weight, in this order:

| Kind | Weight | Possible when | Does |
|---|---|---|---|
| call | 4 | `Law.traced` has a rule or task that no timer calls and that listens to no event which a rule of `Law.caused` emits, and for whose owned parameters there are values, below | picks one of these, draws its arguments, calls it from outside; a task is started |
| ready | 4 | something is `ready` | number `pick(ready)` |
| advance | 2 | `Law.timed`, below, and nothing is `ready` where `Law.prompt` | one thing that is due, or `clock.advance(d)`; only traced timers fire |
| again | 1 | a delivery may come once more | number `pick(..)` of them: the listener is called as the first time |
| crash | 1 | `Law.crash` | loses every pass that stopped half way |

One `below(sum of the weights)` chooses; where only a call is possible nothing is drawn, and where nothing is, the trace ends.

- **Owned arguments.** A rule whose parameters take more values of a ledger than it holds is not among those that can be called; so on the way to a start, too, which ends there when none is left. Of the one that is picked the owned parameters come first, in their order: `below(n)` of the `n` values that are left in the ledger, and none is taken twice. Then the others are drawn. A call that another run made, and that hands on what nobody owns in this one, is not made and is no step.
- **Devices.** Before each call, on the way to a start and in a scene too, a device may have changed what can be read. When the rule and its arguments are drawn, each register of `Device.readable`, in order: by `chance(1, 2)` a drawn word of its type, else it stays.
- **Once more.** A delivery that was made may come once more until the next one of its lane is made; then it is forgotten. Calls that a run left behind do not come again.
- **Whether time passes.** `Law.timed`: the law traces a rule or task that a timer calls; or a rule or task of `Law.caused`, or a `fn` it reaches, reads `now()`, in a note or a default too; or a rule of `Law.caused` writes a state that holds a record of a flow with an `after`; or a task is in `Law.caused`. In any other law time would change nothing.
- **A fair clock.** `Law.prompt`: the law says `t.within(d, ..)`. In its traces time passes only while nothing is `ready`, neither a delivery nor a run, also one that a crash left. Else a trace could let any time pass before a started task has its turn, and what it does would be late for every `d`. A trace begins with nothing `ready`: a test, whose world a `@given` takes, ends when all of it has run. The lowering says it once, by `spec_lang_ir::laws::is_prompt`, and the engine asks the same function. Every other law draws as without it.
- **Lengths.** `Lir.durations`, ascending, each once: 0; every `Time` literal as it is written in the program's own declarations, their notes included, but not in a `test` and not in a library; every constant of the program of type `Time`, by value. A test's lengths say nothing about the program, and what is due needs no length to be reached: the next line.
- **Time.** With something due, `below(2) = 0` does one thing: of the `n` due at the least time, number `pick(n)` in source order, with `now = max(now, its time)`. Nothing settles after it, so a call can come between two things that were due together. Else, and with nothing due, it is `clock.advance(d)`, `d` at least 1 ns of a drawn length: `below(4)` says a length of `Lir.durations` (`pick`ed with `below`), that and 1 ns, that less 1 ns, or `between(0, 2 * the longest)`. In a trace, and only there, one advance ends after 100 things that fell due in it, a timer, a deadline and a run that wakes each being one: the last has settled, and `now` stays at its time. A program with a second and a week in it would have laws without an end.
- **What its steps may hold.** Those that one choice sets off hold at most `kept::MOST` bytes (`crates/world/src/kept.rs`), or the check ends with `E-RUNTIME`, in the evaluator after the same step and with the same words as in the engine. Behind the last step, where a law asks for what comes there, each thing that falls due is a choice of its own, and what runs before the first of them is one. It is no measured size but a sum over the steps: `STEP` bytes for each, `KNOWN` for each run of a task and each call with a key that the trace had before it, 96 of them at most, those of its arguments and its reply, and those that are new in each state of the program, and in what is owned of each type, beside the step before it. A value is compared with the one that stood in its place: equal, it is nothing, however it came there, and both worlds hold it once from there on; a text or `Bytes` is new as a whole; a record, a tuple and a variant are their fields and what is new in each; a list copies the parts of 128 items that a write went to, and all that something put in or taken out has moved; a map and a set copy every entry. Of what is more than the steps may hold nobody counts the rest: a record of two that are one in memory, and that one of two more, has no end that anybody comes to. So the sum follows from the worlds alone. The prices are what the released engine took on Linux for x86-64 on 2026-12-25, one run each, in chains of 300 to 20,000 steps of one trace: 6 KB for a step that does next to nothing, 18 KB for a call with a key and 26 KB for a run with one after thousands of others, 183 bytes for an entry of a map, 96 for an item of a set. The evaluator holds less, but for a list: it copies all of one at each write. The way to the start is a trace of its own, and so is each of two runs that are compared. A timer that rang for nothing is no step and holds nothing. A printed program counts none of it.
- **Lost replies** need no name in the law. Each call to the outside draws `below(8)`: 0 to 4 it is answered, 5 its reply is lost, 6 its request, 7 it is cut off by a crash when `Law.crash`. An operation without `fails` is answered at 5 and 6.

**Planned faults.** Beside its drawn traces a law is asked of some in which it is written down what goes wrong, where a task of `Law.caused` reaches an operation of kind `Task` that somebody outside answers. `Law.calls_out` names what of the law leads there. They follow the drawn ones and are counted apart. The engine (`crates/testing/src/faults.rs`) and the evaluator (`src/eval/faults.rs`) have them; a printer that has not refuses such a law by the form `planned_faults`.

1. There are four **scenes**, `s` from 0. A scene draws from `Rng(seed_for(seed, "<law>#fault", s))`, which is its world's seed too. Scene 0 starts at the initial world; the others at one that calls have led to, as above; all four at the `given` of a law that has one. Then `pick` one of the rules and tasks of the choice `call` that cause such a task, and draw its arguments; without any, the first thing that is due happens. After it the first thing that is `ready` runs, and with none the first that is due, until no run is left: 200 of them at most.
2. The scene is followed once with every call answered. For each of its first eight calls to the outside, in this order: its reply is lost; its request is; the replies to it and to every later one are; with `Law.crash` it is cut off. The first three only where the operation has `fails`. Last, if there was any call: all is answered, and what started the run comes twice, the call of a task again, else the last delivery that may come once more, followed to its end as before.
3. The law's other parameters are drawn as for a drawn trace, from `Rng(seed_for(seed, "<law>#asked", i))`, `i` being the number of the trace: the drawn ones are counted first. Then the first set takes the arguments of the scene's call, each for the first parameter that is left and that it is a value of.

**The fair end.** A law that says `t.eventually(p)` or `t.within(d, p)`, `Law.ahead`, asks what comes after the last step of its trace, when nobody calls any more and nothing goes wrong. The engine (`crates/testing/src/tail.rs`) and the evaluator (`src/eval/live.rs`) have it; a printer that has not refuses such a law by the form `liveness`.

1. A drawn trace of such a law has `below(steps + 1)` choices at most in place of `steps`, a number drawn once the start is there. The law is asked of the whole trace and of no prefix: what comes after a prefix was not watched. Of a planned trace it is asked too.
2. Behind the last choice comes the **tail**, for which nothing is drawn: of several things the first happens, every call to the outside is answered but for the faults that a test asked for and that are left, nothing comes twice and nothing crashes; only traced timers ring. In turn, 1000 times at most, or 10,000 where `Law.horizon` says how far the law looks:
   - What is `ready` runs, the first first, until nothing is. After 1000 of them, with something still `ready`, the tail ends.
   - Of what falls due the first counts. The tail is at **rest**, and ends, when nothing falls due but **idle** timers. A timer is idle that rang since the last change and changed nothing itself, with nothing `ready` after it, and that is `Timer.timeless`: at another time it would change nothing either.
   - `end` is the time of that first thing. When it is later than `Law.horizon` after the time at which the tail began, the tail ends; else the thing happens. Before that it ends, too, when the steps of the tail so far hold more than twice `kept::MOST` together: it is **full**, which stops nothing, for the law is asked of what there is.

   A change is a step, by the table below, whose world is another than the one before it. What stops in the tail stops the trace.
3. `Liveness{trace, here, within, pred}` goes over the worlds from `here` on: of a step the one after it, of a state itself, by their place in the trace and not by what they are equal to; without `here` from the start. Then come those of the tail, one after each step in it. The first of which `pred` is true makes it true. With `within`, a world later than `d` after the first one makes it false; a `d` below nothing stops `E-CLAIM`.
4. Where no world is left it is false when the tail is at rest, or when `end` is later than `within` reaches. Else it is **open**, and with it all of the law: no `else` and no `or` sees that. An open law is not broken. When no set of its other parameters breaks it and the trace did not stop, the check is `F-BLOCKED`; behind a full tail its first note says that it was full.

`world.at` is the time of the step that a state of a trace came of; of the first state, the time the trace began.

**The steps of `t`**, each with `at = now`, which is `0s` in a program without a kernel: nothing in it asks for the time, and nothing moves it.

| What happened | Is a step |
|---|---|
| a rule was called from outside, whoever called it | its call and reply. A refusal too, with `before == after` |
| an argument of a call failed, given or a default | none: what was called has not begun, and an event has every argument. The failure is the caller's |
| a timer's rule changed no state, refused nothing and made nothing run: no more is `ready` after it than before | none: five minutes of `every(1s)` would be 300 steps of nothing |
| a run ended | the task's call with its reply, `before == after`: what it changed are the steps of its rules |
| a call or delivery of a task was answered by a kept reply, or was refused | that call and reply |
| a start began a run or joined one; a `t.start(..)` in a rule; the call of a task by a task | none |
| an attempt failed and another follows | none |
| a deadline | a call of the flow, `Ok(())`: `m.Life(1, to: Expired)`. Its first argument is the key of the place, several keys on the way are one tuple; without a key it is the variant, `m.Life(Expired)` |
| a crash | `core.crash()`, `Ok(())`, `before == after` |

### In the LIR

`expand` (`src/expand/`) runs once over a lowered program, before anybody prints or evaluates it. It makes ordinary states, functions and rules of nearly all of this section, in a module `kernel` behind the program's own (`kernel_` when it has one of that name); a program that needs none of it is left as it is. So a printer that has states, functions, rules, records, sums, lists and maps has most of the world, and four printers cannot differ in it.

| A program has | A printer sees |
|---|---|
| `e.emit(..)` | a call of a rule that puts one item per listener into the queue |
| `t.start(..)` | a call of a rule that finds the run of its key, or makes one |
| `now()`, `tasks.dead` | reads of states |
| `@idempotent` on a rule | its access, then the key: a rule `.._first`, with everything else, is called when the key is new |
| a flow | after each write that can move it, a call of a rule `.._moved` or `.._changed` with what the tags were before; a rule for its deadlines. In a rule that is asked at its writes, before the write `let no = .._forbids(by, ..)` and after it `if no { fail Forbidden }`: the answer is of the world before the write, and `Missing` comes first. That is a rule without a guard of kind `Edge`, and one that can make a move which its guard did not ask about: it writes the flow twice, or a rule that it calls writes it. Such a one keeps from the start of its body which places it was asked about and out of which variant (`Rule.asked`), and asks no more about a move from there |
| `@access` on a state | before each write of a row a question, `<state>_may_update(by, row)`, and `fail Missing`; for a function in `Lir.queries` its rows in a local at its start, which a function of their own gives (`Func.view_of` names the state), and `<fn>_seen` for each function that it calls, which takes them as its first arguments (`Func.copy_of` says of which function it is one, and of which states); for a rule without `by` that is called by one with it, or by a task with it, `<rule>_for`, which sets the state `called_by` while it runs |
| `@retry`, `exhausted`, the runs, the journal | tables and rules per task |
| the body of a task | the same body, its steps in `Step`, its reads of state in `Look`, an `all` or a `race` as it is, a call of a task with a run of its own in `Await`; a guard that reads anything is one `Look`. An argument of a step stands before it in a `let`, so no step is inside another |
| a timer | a rule of the kernel that says when it is due next. The function its note names, `next_every` of core, is the kernel's then: no backend prints core. The rule it calls takes the default of each parameter |
| `Law.traced`, `Law.start_rules` | only what a trace calls itself; `Law.fires` are its timers; `Law.caused` has the rules of deadlines and `core.crash` too |

Not as code, for a runtime: `Step`, `Await`, `Look`, `All`, `Race`; `Engine` for chance (`Id.fresh`, `random.*`) and for what only a test says (`clock.at`, `clock.advance`, `tasks.drain`, `random.seed`, `store.conflict`, `net.*`, `crash`); and what comes next.

**The kernel's states** have the role `Kernel`: they commit and roll back like any other, and no program sees them ("Its parts"). What they hold is checked nowhere, `DTy::Unchecked`, and never drawn. The passes give their declarations a `Via`, and their locals names that no local of the program begins with.

**`Lir.kernel`** says which is which. A name in capitals is a field of it; "call" is a call from outside, one commit; "join" is a call that is a part of whatever goes on and counts no commit, and so is what it calls.

| To | Do |
|---|---|
| begin a test | the states as they are; `counters.seed` and `counters.words` = the world's seed |
| commit | `counters.commits` one higher, after each call from outside that ends well |
| settle | while `READY()` is not empty: perform number `pick` of it |
| perform `Asked(number)` | join `TAKE(number)`: a `Queued(commit, item)`. Variant `i` of the item is for `WAITS[i]`: its fields are the arguments that `given` names, the others take their defaults. Begin its `rule` when that is a task, else call it. A refusal is the end of it |
| perform `Run<Task>(number, key)` | go on with that run |
| begin a task | call `RUNS[t].start(args)`. `Began` and `Joined`: nothing more. `Known(reply)`: the reply |
| `run.attempt`, `run.due`, `run.key`, an `Engine` in the body of a task | the fields of `RUNS[t].facts(key)`, `Facts(attempt, due, key)`, for the run whose pass this is; no journal |
| go on with a run | when `began` is `none`, join `RUNS[t].began(key)`. Evaluate the task's guards and body with the `args` of the run: a **pass**, next table. It ended well: join `well(key, reply)`. It failed: join `failed(key, name, shown, false)`, `shown` being the failure as `show` writes it without `fail `; false says that another attempt follows. When the run ended, all in this one commit and in this order: `well` or `failed`, which queues what `exhausted` names; `called.ended(key, Ok(reply) or Err(failure))` where the task has a `called`, which makes those that waited `ready`; then count the commit, and only then is the end a step of a trace. Nobody goes on in it: `READY()` has the runs by their numbers, whoever was made ready first, and one is picked as ever. The pass was held: join `hold(key, on, until)`; when that is true the check ends `F-BLOCKED` |
| a direct call of a task | join `start(args)`, which asks its access. `Began(key)`: one pass, and at its end `well`, or `failed(.., true)`, and `called.ended`; no commit and no step. A pass that was held, or `Joined(key)`: settle, and while that run has not ended do what is due first, then settle again; how it ended is the reply. A run that the call began goes on in this as the one attempt that it is: with `failed(.., true)`, without a commit or a step |
| do what is due | the first of `DUE()`, a `Due(at, what)`: `now = max(now, at)`. Variant `i` of `what` is `FALLS[i]`. `Timer(j)`: join `TIMERS[j].fired()`, then call or begin its `rule`. `Deadline(rule)`: join `rule(fields)`, count a commit. `Wake(j)`: join `RUNS[j].wake(key)` |
| `clock.at(t)` | join `SET(t)`; also at the end of an advance and of a drain |
| write a state from outside every rule (`@given`, a drawn world) | then, for each of `SINCE` with that `state`: `since = stays(the value, now)` |
| forget what is under way, where a trace begins | join `FORGET()` |
| chance | `counters.ids`, `counters.words`, by "Chance" |

**The runs at hand.** Nobody goes through the queue or a table of runs to find who may go next. States that follow from them, `INDEX.states`, say it:

- Of the queue: a number for each item, one more than that of the item before it when it came. One state has them in the order of the queue, one has those of each lane, a commit and a listener. `READY()` begins with the first of each lane; `TAKE(number)` finds its place by halving.
- Of all tasks together: each run that may go on, by its number, as the turn that it is. `READY()` ends with these.
- Of each task that needs it: by number the runs that live (`RUNS[t].live`; a table with keys of the program keeps those that have ended too) and those that sleep, and by the run that is waited for those whose journal waits for it.

The rules of the kernel keep them. What puts something into the queue calls `INDEX.came(commit, listener)`; every write to a run ends with `RUNS[t].indexed(key)`, which reads the run and puts it where it belongs; `RUNS[t].dropped(key)` goes before a journal is emptied. A runtime does one thing for it: **no store has these states, and who has read one joins `INDEX.again()`**, which makes them from the queue and the tables, before anything else. So a store is the same with and without them. The hash of a pass does not say the three calls either.

What is taken from the front of a list moves those behind it, and the queue is a list, as its form in a store says. So N deliveries that one commit leaves cost N² moves in a printed program. On 2026-12-26 a test whose rule emits 10,000 events to one listener took 0.15 s of processor time in C++, 0.4 s in Rust, 1.3 s in Ruby and 1.4 s in TypeScript, and with 40,000 events 2.2, 7.7, 8.3 and 15.3 s: one run each, on a busy machine. The interpreter has a queue of its own, and took 0.05 and 0.16 s.

**A store is read by the next program too.** So the kernel keeps nothing there by its place in the source: the variant of a place that has `after` by its name, what a run and a kept reply were given as a record by the names of the parameters, and when each timer is due by `Timer.name`: the qualified rule and the trigger with the values of its arguments, `remind.ring every(1s)`, the second of two that are alike with ` 2` behind it. `INDEX.again()` puts the timers right as well: one that the store does not know is due at its first time after `now`, one that the program does not have is gone. A program with timers has the rule for that alone, with no `INDEX.states`.

`SITES[i]` says where site `i` is: the task that has it, and its number among those of that task. A site keeps that name when another task is edited, which its number in the program does not: an app that writes a journal down writes this.

A runtime may go by these names in the types above: `Asked(number)` and `(number, key)` of a turn, `Queued(commit, item)`, `Due(at, what)`, `(number, key)` of a `Wake`, `Began(key) | Joined(key) | Known(reply)`, `Counters(commits, starts, ids, seed, words)`, `args` and `began` of a run, `gave` of an entry, its last variant `Since(at)`, and before that `Waits(site, on)` where a task can wait for a run. The variants with a number in their name go by position. A declaration or a node with an empty span is asked for by no line of a source.

A pass holds a path, `[]` at first, and in it a count of steps and one of looks, 0 at first. `noted(key, path)` reads the journal, `note(key, path, entry)` writes it, both joined.

| Node | In a pass |
|---|---|
| `Step{site, call}` | `n` is the count of steps, then one higher. `noted` at `path + [n]`: what it holds. Else make the step, unless this pass may make none: evaluate `call`, from outside; note variant `site` of `ENTRY` with `Ok(value)` or `Err(failure)`. A failure goes on as one |
| `Await{site, task, start}` | a step too, of the task with this rule: `noted` at `path + [n]`. Else make it as a step: evaluate `start`, from outside, which gives a `Started`. `Known(reply)`: note variant `site` with `Ok(reply)`; a failure: with `Err(failure)`; `Began(key)` and `Joined(key)`: note `called.waits(site, key)` of that task, which is `Waits(site, on)`. Where the journal has that, now or before, the pass is **held** by `on` |
| held | ends the pass, and no `else` sees it: the run waits for the end of the runs in `on`. A branch of a block can be held as one can end or need a step; a block of which every branch that is left is held is held by all of these, a `race` with a `timeout` until `start + d` at most |
| `Look{site, value}` | the same with `-1`, `-2`, .. by the count of looks; it is no step, and always made. Where no run is, as when a direct call asks the access, it is its value |
| `All`, `Race` | a step of its own number `n`. `path + [n, -1]` holds when it began (the last variant of `ENTRY`), noted when it is reached. Branch `b` is evaluated at `path + [n, b]`: all of them with no new step allowed, to see which ended; then "Tasks", 6 |
| a call of a task | takes the number `n`; its body is evaluated at `path + [n, 0]` |
| a new step not allowed | ends the pass: the run lives, and its next pass comes from the journal. No `else` sees that |

**In an app** the reply to a call of the outside comes while others work, so a `Step` that calls an operation of kind `Task` ends the pass: the runtime writes the call down, and the pass after its reply takes that for what the step gave ([a call to the outside](../../../libs/cli/real/README.md#what-waits)). `RUNS[t].asks` has what it needs for that, of a task that makes such a step, in a program with an app: `said(key)`, the key as `tasks.dead` has it, and where one is in a `race` with a time limit `sleep(key, until)`, joined. It lets the run sleep until the limit while the calls are out, and wakes it at a reply.

`src/eval/{kernel,task,trace}.rs` is all of this; `src/vectors.rs` makes the programs of `vectors/world` for a printer's tests (`vectors::world`), `tests/world.rs` judges the evaluator on them.

**Refused by `expand`,** `E-UNSUPPORTED`, though the text above says what it means: `after` on a flow of a record inside `Some`, a variant or a tuple.

### Not settled

Refused with `E-UNSUPPORTED` until somebody decides: a flow over records in a `List` or a `Set`; `@within(.., over: stop)` on a task with a result.

### Vectors

`vectors/model.py` is this section again in Python, written from the text alone. It keeps a run as a suspended body where the toolchain evaluates from the journal, so the two do not share a mistake of that kind. `python3 vectors/write.py` writes every file below; a second run changes none.

| File | Holds | Read by |
|---|---|---|
| `draws.tsv` | functions: a name, its arguments, its result. `word(seed, k)` the k-th of SplitMix64 · `seed_for(base, name, index)` · `between(seed, lo, hi)` · `one_of(seed, n)`, which is `pick` · `id(seed, n)` · `every(after, d)` · `tick(after, rate)` · `choice(seed, calls, ready, advance, again, crash)` · `duration(seed, lengths)` | the unit tests of every runtime |
| `values.tsv` | every primitive on numbers and bytes that is not in `src/corpus`: its name, its arguments, what it gives, `fail NAME` or `stop CODE`; `show` and `print` (which is `"{x}"`), a type, a stored value, its text. `Int` in decimal, a fraction `n/d`, a `Float` the 16 hex digits of its bits, `Bytes` `0x..`, a `Text` as JSON, a list `[a,b]`, an `Option` `none` or what it holds. `eq` and `list.sort` take `Float`s. `python3 vectors/values.py` writes it, by definition on whole numbers of any size | the unit tests of every runtime; `values::program` makes a program of its lines, for a printer's tests |
| `world/<paragraph>.slg` | a program and its tests, each step with the reply and the lines of `log` it must give; laws that hold, most of them there for their digest | the engine; every side once the lowering has the form |
| `world/<paragraph>.json` | the same program as data, for a side that makes its LIR by hand | `lir` and the printers' tests |
| `digests.tsv` | per check its digest at `--traces 1`, other options as they come; `fail <code>` where the check must stop. That is trace 0, which starts where calls have led. Every law of `world/` holds, so a side runs them once more with `--traces 50`, whose others start in a drawn world | whoever runs either |
| `planned.tsv` | the laws that are asked of planned faults: a law, what of its trace leads there, and the digest at `--traces 1`, which is of trace 0 and then of every planned one | the engine and `lir`, from the source; a printer once it has them |
| `wild.py <dir> <from> <to>` | makes programs that nobody thought of, in the form of `world/`, with their digests. `LIR_WORLD=<dir> cargo test -p spec-lang-lir --test world` judges the evaluator on them | whoever builds this section |
| `libs/wire` | the library of `world/outside.slg`: `send`, kept by the pretend, and `ask`, answered `n + 1000`; a call of either may be lost; `sure`, answered `n + 2000`, which names no failure; `jot`, which a rule calls and which goes when the rule does | the same |
| `ahead/<paragraph>.slg`, `.json`, `digests.tsv` | the same of what not every printer prints: one refuses it by the form of its node | the engine and `lir`; the printers' tests read `world/`, so the last printer that learns it moves it there |

## Tests as data

| Check | LIR | Run as |
|---|---|---|
| `@cases` row | `Case{target: Fn | Test, args (None: default), expect}` | on a `fn`: a fresh machine, the row's arguments, left to right, in no scope, then one call. On a test: one run of it: its `@given` world, then the row's arguments, left to right, in no scope **and in that world**, bound as a call binds them (an absent one takes its default, the earlier parameters in scope; then `conform` each); its value is the body's `return`, `()` without one, after `conform` to `Test.result_check`; a refusal no `else` and no `->` step handled is the run's refusal, not a failed step. Then `expect`, evaluated in no scope on the machine the target ran on: `Value(v)` passes when the target gave a value equal to `v`; `Fail{name, args}` passes when it was refused with that name and, when `args` is not empty, with data equal to them, item by item. Anything else fails `F-CASE`; a step or an `assert` that does not hold fails the row as it fails the test |
| test | `Test` id | `@given` items in order (a state set after `conform`; a parent test's end world, run once and remembered; a parent that failed or reached a hole blocks it `F-BLOCKED`, one that reached a foreign body blocks it `B-FOREIGN`); then the steps. Before any of them its own pretends are installed, each told its configuration (arguments, then defaults in order) and then at its starting state; those of a parent test come with its end. A handler that no test names a pretend for has its own, the one that needs to be told nothing; with none, a call stops, `E-UNSUPPORTED` where no pretend exists and `E-NAME-AMBIG` where a test has to name one |
| property | `Property` id; parameters carry their `DTy` | `runs` runs of the test; a refusal that ends the body fails the run, and what the body returns is not looked at but by `conform` to `Test.result_check`; run `i` draws every parameter from `seed_for(seed, "<test path>", i)`, on a fresh machine; the lowest-numbered run that does not pass decides |
| law without a trace | `Law` id, `trace` is `None`; parameters carry their `DTy` | a property whose steps are one claim: `runs` runs, one when it has no parameter; run `i` draws every parameter from `seed_for(seed, "<law path>", i)`, on a fresh machine, and evaluates the body there. `false`, or a failure in place of a truth, fails the run `F-LAW`. The lowest-numbered run that does not hold decides. The body reads no state and has no effect (`E-EFFECT-KIND`), so its world is the initial one |
| law over a trace | `Law` id; `given`, traced rules, start rules, `whole_decides`, `starts_under`, `things` | [below](#a-law-over-a-trace) |

**Which run speaks for a check** (`crates/world/src/outcome.rs`): of the runs of a property or the traces of a law that did not pass, one that failed (refuted, an error, a spent budget) before one that met a hole (`F-BLOCKED`), that before one that met a foreign body (`B-FOREIGN`); among equals the lowest number. The first that failed ends the search. The code alone decides the status: the last two are `blocked`, anything else is `fail`.

### A law over a trace

Trace `i` comes from `Rng(seed_for(seed, "<law path>", i))`, in this order:

1. **The start.** A law with a `given` starts every trace there, whatever `i` is, and draws nothing for it: the next number of the stream is the first of the steps. The items are applied as those of a test, once for the check, with the pretends they name; the clock stands where they set it, and what is under way in that world goes on in the trace. The world of each trace has its own seed, but after `random.seed(n)` among the items `words` goes on from there in all of them. A law of `starts_under` that is false of it, asked as below by a stream from `Rng(0)`, ends the check `E-WORLD`; then a run under way there, of a task that is not in `caused`, ends it `E-OPEN`. Such a law has no start rules and is in no `starts_under`. Without a `given`, odd `i` draws a world, up to 200 times, each time from a stream of its own, `Rng(next)`: every state from its `DTy`, then what the laws below are asked with. So a side may refuse a world before all of it is drawn. From the second time on, `chance(1, 2)` before a state leaves it as it is in the initial world: states that must agree with each other then often do. Each is put to the laws of `starts_under`, in their order: a law is asked about the world alone (no steps, one state) with eight sets of its own other parameters, each drawn before it is asked; the first clean `false` rejects the world, and the next is drawn. A law that stops rejects nothing; when it is the judged law itself, the world is taken and the trace is judged with the first set it stopped at, alone. Even `i`, or 200 worlds rejected, starts at the initial world after `below(prefix + 1)` random calls of the start rules (none when there are no start rules, but the number is drawn).
2. **The steps.** `steps` random calls of the traced rules: `pick` a rule, then draw its arguments; every other two traces draw them another way, [close](#close-traces). A call that stops ends the trace; the steps before it are judged.
3. **The law's other parameters**: eight sets, or the one empty set of a law without any.

With each set the law must hold of **every prefix** of the trace, the one without steps included. `whole_decides` says that the law's form makes one look at the whole trace enough: `t.steps.all(..)` and `t.states.all(..)` joined by `and`, none of them mentioning the trace. Where the whole does not hold, and for any other law, each prefix is asked, shortest first; of those that break the law the heaviest counts, then the shortest. Of the sets the heaviest counts, then the first.

A trace that started from a drawn world, of a law that is itself in `starts_under` and false there without a step with any of the sets, is dropped whole: whatever else came of it, it is neither a failure nor one of the traces counted. A trace that stopped, and that the law holds of so far, ends as what stopped it.

**Going on.** Where all these passed and some rule of `traced` was called in vain, `traces` more are drawn, up to four times. *In vain*: of the traces that count, the planned ones among them, some have a call of the rule that was refused, and none has one that was accepted; asked again before each round, of all of them so far. A timer and a listener run by themselves, so how often one was refused asks for nothing. The traces go on counting behind the planned ones and are drawn as any other. What one of them comes to is what the law comes to, and none of them is in the digest.

**The start rules** are the rules of the modules that own the traced rules and those they cause, in the order of the program, but one that can reach a `foreign` body, one that an event of the program or a timer calls, and one that the law does not trace and only rules call: it is not `pub`, has no trigger, no app names it, and another rule or task calls it or names it in `exhausted:`. What such a rule is called with is its callers' to say, so a start that a call of its own built would be a world the program never reaches. A private rule that nobody calls does build starts, and so does each of some that call only one another, where no other rule comes to them.

`start_rules`, `starts_under`, `whole_decides` and `binds_stored` (a stored world must meet the law) are decided once, in `spec_lang_ir::laws`: a printer hands them to its runtime and works nothing out.

**Generation** (`crates/world/src/{rng,draw}.rs`, `src/eval/{generate,reach}.rs`). A draw leans on what is there: a program breaks near the values it is written with, near those its world holds, and where two values are equal. Every number below is part of the contract, and so is the order of the draws; `src/corpus/draws-of-a-seed/vectors.py`, with `draws-of-time/times.py`, `draws-of-numbers/amounts.py`, `draws-of-tokens/tokens.py`, `draws-of-bytes/bytes.py`, `draws-of-patterns/patterns.py`, `draws-of-labels/labels.py`, `draws-of-ids/ids.py`, `draws-from-a-given/given.py` and, with the choices of [Traces](#traces), `draws-of-close-traces/close.py`, is written from this section and [the next](#close-traces) alone and gives the digests every side has to reach.

The numbers of a seed are SplitMix64. `seed_for` is FNV-1a of the check's path, xor the base seed rotated left by 17, xor the run number times `0x9E3779B97F4A7C15`, then one step. `below(n)` is the next number modulo `n`, and draws nothing for 0; `between(lo, hi)` takes two numbers, the high half first, modulo the count, and draws nothing when `hi <= lo`; `chance(a, b)` is `below(b) < a`; `pick` is the item at `below(length)`, and nothing, drawing nothing, of an empty list.

What a draw knows:

| | Holds |
|---|---|
| `mentions` | of the check (`Test.mentions`, `Law.mentions`): written in it, its `@given` too, and in all it reaches, for a law what its trace causes and its start rules, which one with a `@given` has none of, the rows of `@cases` apart; in a condition or a key of a note as in a body, but not in how often a task tries: the whole numbers, the lengths of time in nanoseconds, the dates in days from 1970-01-01, the addresses as they are written, every other number as an exact fraction in base units (the ends of ranges as they are written, one after `-` with its sign and without; none past 128 bits) and the texts of 1 to 24 code points, those between the holes of a text included, each once and ascending, where the size in a type, the 4 of `Bytes[4]` or of `Text[1..=4]`, is none of them; and the constants with a written type, in the order of the program (`spec_lang_ir::mentions`) |
| the values in reach | those of the world the draw is for, a state after the other in the order of the program, each value before what it holds, an entry's key before its value; where a call led to that world, its arguments before them; a deadline and a crash add none |
| the values drawn | since the arguments of this call, this start world, this run or this set of parameters began: of a type that repeats, those that met it, in the order they were done |

| Drawn for | In reach |
|---|---|
| the parameters of a property | nothing |
| the arguments of a call | the world before it |
| the states of a start world | the initial world |
| one set of a law's other parameters | one world of the trace, by `below` their number, and the call that led there |

**Labels.** A place has the labels that are on it: those of a state's and a constant's `info`, of a `Param` and of a `Field`; and what is in it stands under them too. Of the values in reach, of those drawn and of those in the constants a draw knows only the ones under no label that its own place is not under: a text for a place without one never repeats a text of `@secret`, nor is it drawn near one. What it does not know is in none of its lists, and the rest keep their order. The mentioned numbers and texts are in the source, and every draw knows them.

**A value of a `DTy`** is, where the type repeats, one that is there already or else a fresh one; elsewhere a fresh one. One that does not conform is drawn again, 400 times at most, then `E-GEN`. A number, a `Time`, a `Date`, `Text`, `Bytes`, one of the two by its size, a `Token`, a `Url`, an `Id`, a range, a `where`, a record, a sum with a variant that has fields, and an alias of one of these repeat. A value counts as there only where it stands at exactly the same `DTy`.

| `below(8)` | Takes |
|---|---|
| 0, 1 | one in reach, by `pick`; without any a fresh one |
| 2 | one in reach, by `pick`; without any as 3 |
| 3 | one drawn: `chance(1, 2)` the last, else by `pick`; without any a fresh one |
| 4 | one standing in the constants of `mentions`, by `pick`; without any a fresh one. A constant that has no value is not in `mentions`: it fails where it is read |
| 5 to 7 | a fresh one |

A record taken this way stays as it is by `chance(1, 2)`, or if it has no field, or if it is of a [measured layout](#layouts), for which nothing is drawn; else the field at `below` their number is drawn anew.

**Fresh values.** `Bool`: `chance(1, 2)`. An `Id`: `between(1, 9)`, few, so that two are often one; what `Id.fresh()` made is never among them, and comes only as one that is there. `Option`: `none` by `chance(1, 3)`. Tuples and records: part by part. A sum: `below(variants)`, then the fields. An alias or a `where`: a value of what it is of, but for a text with a pattern, below. `Text[lo..=hi]`: a `Text`, which may be one that is there, brought to a size: by `below(8)` 0 is `lo`, 1 is `hi`, else its own or the end closest to that, where a `hi` above 1000 is 1000, or `lo` if this is more. A longer one is cut; a shorter one goes on with one word, over and over. `Bytes`: a size as a `List` has it, then by `below(8)` 0 makes all of them 0 and 1 all 255, else each is `below(256)`. `Bytes[lo..=hi]` is brought to its size as a text is; a shorter one goes on with 1 + `below(8)` bytes, each `below(256)`, over and over. `List`, `Set`, `Map`: a size, then that many items, or keys each followed by its value; of equal keys the last wins. The most items are 40; inside one collection or one value of a recursive type 8, inside two 3, further in 2.

| `below(16)` | A size |
|---|---|
| 0, 1 / 2 to 4 / 5 to 7 / 8, 9 | 0 / 1 / 2 / 3 |
| 10 to 12 | 4 + `below(5)` |
| 13 | 9 + `below(32)` |
| 14, 15 | a mentioned number from 2 to the most, by `pick`, plus `below(3)`, minus 1; without any 4 + `below(5)` |

A size above the most is the most.

| `below(16)` | An `Int` |
|---|---|
| 0 to 4 / 5, 6 / 7 | `between` 0 and 10 / -10 and -1 / 11 and 100 |
| 8, 9 | a magnitude: `between(2^k, 2^(k+1) - 1)` with `k = below(63)`, negative by `chance(1, 4)` |
| 10 | one of 2^7, 2^8, 2^15, 2^16, 2^31, 2^32, 2^53, 2^63, 2^64 by `pick`, plus `between(-1, 1)`, negative by `chance(1, 3)` |
| 11 to 15 | near a known number; without one a magnitude |

| `below(16)` | A `Time`, in nanoseconds |
|---|---|
| 0, 1 | 0 |
| 2 to 8 | near a known length of time; without one a few |
| 9 to 13 | a few: one of the units `ns us ms s min h d` by `pick`, times `between(1, 60)` |
| 14 | a few, negative |
| 15 | a magnitude, as of an `Int` |

| `below(16)` | A `Date`, in days from 1970-01-01 |
|---|---|
| 0 to 6 | near a known date; without one a day of these years |
| 7 to 10 | a day of these years: `between` 2020-01-01 and 2031-12-31 |
| 11, 12 | the end of a February: 1 March of the year `between(1890, 2110)`, minus `below(3)` |
| 13 | the end of a year: 1 January of the year `between(1890, 2110)`, minus `below(2)` |
| 14 | the end of a month: the first of a month, first the year `between(2020, 2031)`, then the month `between(1, 12)`, minus `below(2)` |
| 15 | any: `between` 0001-01-01 and 9999-12-31 |

| `below(16)` | A `Decimal[s]` or a `Money`, in units of its last digit |
|---|---|
| 0, 1 | 0 |
| 2 to 8 | near a known amount; without one a few |
| 9 to 12 | a few: `between(1, 100)`, times `10^min(s, 30)` by `chance(1, 2)` |
| 13 | a few, negative |
| 14, 15 | a magnitude, as of an `Int` |

| `below(16)` | A `Decimal` without a scale |
|---|---|
| 0, 1 | 0 |
| 2 to 8 | near a known amount; without one a few |
| 9 to 11 | a few: `between(1, 100) / 10^below(4)` |
| 12 | a few, negative |
| 13, 14 | `between(-20, 20) / between(1, 12)` |
| 15 | a magnitude, as of an `Int`, `/ 10^below(4)` |

| `below(16)` | A `Float`, with a unit or without; `/` and what is a whole number are of `Float`s |
|---|---|
| 0 | 0.0 |
| 1 | one of NaN, `inf`, `-inf`, `5e-324`, `1.7976931348623157e308`, `9007199254740992.0` by `pick` |
| 2, 3 | `between(-10, 10)` |
| 4 to 8 | near a known `Float`; without one a part |
| 9 to 12 | a part: `between(-1000, 1000) / 10^below(4)` |
| 13 | `between(-1000, 1000) / 2^below(11)` |
| 14, 15 | `between(2^52, 2^53 - 1) * 2^between(-80, 20)`, negative by `chance(1, 2)` |

| `below(16)` | A range from `lo` to its last number `hi`, of a `Time` in nanoseconds, of a `Money` in units of its last digit |
|---|---|
| 0 to 2 | `pick` of `lo`, `hi`, `lo + 1`, `hi - 1` |
| 3 to 6 | near a known number |
| 7 to 9 | `between(2^k, 2^(k+1) - 1)` with `k` `below` the length of `hi - lo` in bits, from 1 to 126: that far below `hi` when `hi <= 0`, else that far above the greater of `lo` and 0 |
| 10 to 15 | `between(lo, hi)` |

What falls outside the range, or is no number, is `between(lo, hi)` instead. A `Word` is drawn as the range from its least number to its greatest. A `Token` is one of a `Text` that is drawn; it stands at `Token`, so it is no text in reach.

| `below(16)` | A range of `Float`s from `lo` to its last one `hi` |
|---|---|
| 0 to 2 | `pick` of `lo`, `hi`, the `Float` after `lo`, the one before `hi` |
| 3 to 6 | near a known `Float` |
| 7 to 15 | inside: `lo + (hi - lo) * (between(0, 1000) / 1000)`, each step a `Float`, and no more than `hi` |

What falls outside it is one drawn inside. Of `lo..<hi` the last one is the `Float` before `hi`.

**Near a known number.** Known are the mentioned numbers, those in reach and those drawn, of the types `Int`, `Word` and range. For a `Time` and a range of them the lengths of time are known instead, in nanoseconds: the two never lean on each other. `below(4)` says where to look first: 0 and 1 the mentioned, 2 in reach, 3 the drawn; the first of the three, from there round, that has any gives one by `pick`. Then `below(8)`: 0 is that number minus another known one, found the same way; 1 times `between(2, 50)`; 2 to 4 itself; 5 one less; 6 and 7 one more. Outside 128 bits it is no number.

**A `Url`.** By `below(16)` 0 to 4 a mentioned one, by `pick`; without any, and by 5 to 15, one made of these parts from left to right, each by `pick`. Before a part that is not always there stands `chance` with its odds.

| Part | Odds | One of |
|---|---|---|
| scheme | always | `https://` `https://` `https://` `http://` `wss://` `postgres://` |
| user | 1 of 8 | `ada@` `ada:pw@` |
| host | always | `a.example` `b.example` `www.a.example` `localhost` `127.0.0.1` `10.0.0.1` `[::1]` `[2001:db8::1]` |
| port | 1 of 4 | `:1` `:8080` `:8443` `:65535` |
| path | always | `/` `/` `/a` `/a/b` `/a/` `/a%20b` `//a` `/a@b:1` |
| query | 1 of 4 | `?a=1` `?a=1&b=%26` `?` `?a=/?@:` |
| fragment | 1 of 8 | `#a` `#` `#a?b/c` `#a#b` |

**Near a known date.** Known are the mentioned dates, those in reach and those drawn, at `Date`; `below(4)` chooses among them as above. Then `below(8)`: 0 is `between(2, 400)` days earlier and 1 that many later; 2 to 4 itself; 5 the day before; 6 and 7 the day after. A day outside the calendar is none.

**Near a known amount.** For decimals and money the mentioned fractions are known and after them the mentioned whole numbers; in reach and drawn are those of the types `Decimal`, `Decimal[s]`, `Money` and range of `Money`, whatever their scale and currency. The same two draws choose, and the third is the same but for its step: one less and one more is a unit of the last digit, of a `Decimal` without a scale a hundredth. The answer is cut to its digits, downwards.

**Near a known `Float`.** The mentioned are the same, each as the nearest `Float`; in reach and drawn are the finite ones of the types `Float` and range of `Float`, whatever their unit. The same two draws choose, then `below(8)`: 0 that one minus another, 1 times `between(2, 50)`, 2 to 4 itself, 5 the `Float` before it, 6 the one after it, 7 plus 1.0.

| `below(16)` | A `Text` |
|---|---|
| 0 to 2 | a word: 1 + `below(8)` of `a` to `z`, `0` to `9`, `-`, `A`, `B`, `Z`, by `pick` |
| 3, 4 | `below(13)` of the 95 printable ASCII characters |
| 5 to 7 | `below(9)` of `MIX` in `draw.rs`, by `pick`: spaces, controls, marks, letters that change size with their case, what a shell or a literal reads as its own |
| 8 | the empty one |
| 9, 10 | a size, at most 1000, then a word, repeated and cut to that many characters |
| 11 to 13 | what stands between: by `chance(1, 4)`, or when no text is mentioned, a `pick` of `SEPARATORS`, else a `pick` of the mentioned texts. Then 1 + `below(4)` pieces, each empty by `chance(1, 3)`, else a word. One piece gives what stands between alone, more give the pieces with it between them |
| 14, 15 | a `pick` of the texts in reach that stand at `Text`, or without any of those drawn, changed by `below(4)`: 0 and 1 every ASCII letter in the other case, 2 a `pick` of space, `a`, `0` at its end, 3 without its last character. With neither, a word |

**A `Regex`.** One of `Lir.patterns`, by `pick`; in a program that writes none, `E-GEN`. It does not repeat.

**A text with a pattern.** A `where` around a `Text` or a `Text[lo..=hi]` whose claims, those of the aliases inside it too, ask a pattern has `Claim.texts`: a table, `least` and `most`. The table is of the texts for which all that these claims say with `self.matches(..)`, `and`, `or`, `not` and `implies` alone is true, and with a call `f(self)` of a function that takes a `Text`, has no contract and says no more than that; `least` is the size of the shortest of them that has `lo` characters or more, `most` that of the longest or `hi`, whichever is less, and none where neither ends. What else the claims say is asked of the text that was drawn. A claim whose table would need more than 10,000 states has no `texts`, and its values are drawn as those of any other. A table is as `Pattern.automaton`: the fewest states, 0 the first, and the fewest classes of characters, which no state tells apart, numbered as their first characters ascend. A character of no class ends every text.

| `below(16)` | Such a text |
|---|---|
| 0 to 2 / 3 / 4 | a mentioned text / one in reach that stands at `Text` / one of those drawn at `Text`: by `pick` among those that the table takes and whose size is from `least` to `most`; without any a walk |
| 5 to 15 | a walk |

A walk takes its size first. The greatest there is, `top`, is `most`, or 1000 where there is none or it is more, or `least` if this is more.

| `below(8)` | The size of a walk |
|---|---|
| 0 | `least` |
| 1 | `top` where there is a `most`; else as 2 |
| 2 to 7 | a size, as of a list, of at most `top`; where it is below `least`, that much above `least`, but no more than `top` |

If no text has just that size, the next smaller one that a text has. Then `chance(1, 2)` says whether every character is a plain one. Then, from state 0, character by character: the class is a `pick` among those that lead to a state from which a text can end after exactly as many characters as are left then, by their number; and the character is one of that class, a plain one as by 3:

| `below(4)` | A character of a class |
|---|---|
| 0 | an end of a range: a `pick` of its ranges, then by `chance(1, 2)` the first of it, else the last |
| 1 | a `pick` of its ranges, then the character at `below` how many it has |
| 2 | a `pick` of those of `MIX` in it; without any as 1 |
| 3 | a `pick` of those of the 95 printable ASCII characters in it; without any as 1 |

**Recursive types** (`TypeDecl.recursive`) end by a count, `left`, 5 at the start of every draw (one parameter, one state): inside a value of a recursive type it is one less than around it, never less than 0. Where it is 0, a recursive sum is drawn among its variants of least `height`, `below` their number in declared order; and an `Option`, `List`, `Set` or `Map` that can hold a recursive type (`Lir::holds_recursive`) is empty and draws nothing. Inside a value of a recursive type a type that can hold one does not repeat: its values are fresh, for each taken again would nest what the last one nests.

**A measured layout** is drawn field by field. One that says how many there are is a size as a `List` has it, at most what is left of `room`, divided by the bytes that one more takes (`each`; summed where it counts several fields), and at most the greatest of its word. One that is counted has so many items, or bytes; `Rest` has what is left, and without a `room` it is a `Bytes`. So many bytes are a `Bytes`, which may be one that is there, brought to that size as `Bytes[n]` is. The others are drawn as any field. Where one of the first three is not of its type, all is drawn again, 400 times at most.

**What is reproducible.** Everything above is a pure function of the seed, so a printer that implements the generator draws the engine's inputs exactly: the same property arguments, the same traces and lawful worlds; the evaluator does, which is why a law it finds false is false on the engine's same trace number. What is not: shrinking (the engine shrinks a failure; the evaluator reports the failing run unshrunk, so messages differ, statuses do not), and the evaluation budget's count.

### Close traces

Many mistakes show only in several calls about the same thing, near a moment that the program keeps, and calls drawn from all there is seldom meet. So the traces whose `i mod 4` is 2 or 3 are close, those of "Going on" too; of a law over two traces the first run is, and the second is drawn as any. No other trace is drawn differently for it, and neither is a start, a scene or the law's other parameters. Behind the start, and behind the number of its steps where that is drawn, such a trace draws what it is about:

1. *Its rules*: each of `Law.traced`, in order, stays by `chance(1, 2)`; where none does, all do. In this trace the choice "call" has no others. Some mistakes show only where nobody does one thing for a long time.
2. *Its things*: for each of `Law.things`, in order, how many of them it is about at most, `1 + below(3)`. It knows none yet.

`Law.things` (`spec_lang_ir::laws::things`) has one entry for each type at which a parameter of a rule of `Law.traced` stands and by which some state is a `Map`, or of which it is a `Set`, in the order of the parameters: those states, in the order of the program, and those parameters. A state or a parameter with a label is none of them.

- **A call.** When the rule is picked and its owned arguments are drawn, each entry in order learns, whether the rule has such a parameter or not: while it knows fewer things than it may, the `pick` of the keys of its states that it does not know, a state after the other, each key once; until there are none. Then the arguments are drawn in their order. One of an entry that knows something is the `pick` of what it knows: always when it knows as many as it may, else by `chance(1, 2)`. Any other is drawn as in any trace.
- **Time.** In place of the draw of "Time" in [Traces](#traces), by `chance(3, 4)` it goes near the next moment. There are two: the time at which something is due next, or now where that is over; and the least `t + d` still to come, `t` a length of time in the world as a place without a label knows it, `d` one of `Lir.durations`. Where there are both, `chance(1, 2)` takes the first. `below(4)` says where: 0 to it, and where it is the time at which something is due, that is one of what is due, by `pick`, as there; 1 to 1 ns before it, but on by 1 ns at least; 2 and 3 to 1 ns after it. Where there is neither, and by the fourth chance, it is drawn as in any trace.

### A law over two traces

`Law.beside` is a second trace of the same rules. Trace `i` of such a law is a pair, from the one `Rng` of its number:

1. **The first run** is a trace as above, start and steps.
2. **The second run** begins in the world where the first began, what the kernel and the pretends hold included. It is the first with a few of its calls left out, changed, or others added between them (`crates/world/src/beside.rs`). Of `n` choices of the first, a call or whatever else a trace has to choose from (Traces), those that were possible, `below(4) + 1` times: the place `below(n + 1)`, then `below(4)`: 0 or 1 leave out the choice there, 2 changes it, 3 adds one before it. At place `n`, behind the last, it is always one more. One that is left out is not changed as well, and to change it twice is to change it once.
3. Then place after place, while the second run does not stop: for each choice that is added, draw one in the world of the second run, as a trace does, a call with its arguments; then take one number, its **order**, from which is drawn which of several comes first while it happens; make it. Then the choice of the first run: the same, by its number among the things that are `ready`, due next or come again, and with its own order, which is the state of the `Rng` before it; or none; or, changed, another call of its rule drawn in the world of the second run (one number for the `pick` of the one rule, then the arguments), `below(arguments)` saying which one of them the call takes from it. A call without arguments that is changed is left out, and nothing is drawn; so is whatever is no call, a call for which nobody owns what it takes, and a choice that would be added where nothing can happen. What the second run has no such number of does not happen there, and it goes on.
4. **The law's other parameters**, as above, from the worlds and the calls of the first run.

A **turn** is a choice of the first run with what the second does there, or one that only the second makes; each may be several steps, or none. The law is asked at the start and after each turn, of the two as far as they had come: never `whole_decides`. What is asked before the turn at which the two part first counts for no premise, for a run is always like itself. A second run that stopped ends the check as a first one does.

**Chance.** From its start on, a call of either run draws from a row of its own: before it, what `random` draws from is set to `seed_for(<the seed of the world>, <the call, as `show` prints it>, k)`, where `k` counts the calls like it that the run has made; before any other choice it is set to its order, and `k` counts those with that order. And `ids`, what `Id.fresh()` counts, is set to `(f + j) * 2^20`: `j` is the number of this pair of choice and `k` among those that the first run made, in its order from 0, then those that the second run added to them; `f` is 1 more than `ids` at the start, over `2^20`, rounded down. A call that takes more than `2^20` stops `E-RUNTIME`. So the numbers and the identities of one caller do not hang on what the others did. It is so from a `given` world too, whatever row that one gives.

The digest has the steps of the first run and its last world, those of the second, then the sets.

A law over two traces has no planned faults. `src/eval/pair.rs` is all of this; a printer that has not refuses one in which more happens than calls (`Law::only_calls`), by the form `compared_worlds`. One in a program with a device is refused with `E-UNSUPPORTED`; the engine runs it.

## The manifest

`Manifest` per app: `name`, `qualified`, `module`, `target` (`@target`), `shape` (the library whose app shape it has, `game`), `notes` (each library note as `{library, name, args: [{param, value}]}`, values `Int | Text | Quantity{value, unit} | Variant{name, args}`; a `Text` is the text its literal stands for, its escapes read), `params` (`rules: [...]`, then the shape's parameters, each naming rules or `fn`s), and `rules`: every rule a named declaration reaches through calls. The JSON spells each rule out: parameters with `LTy`, `DTy` and default, result, triggers (library notes, `cli("add")`, `tick(60Hz)`), `why` (its escapes read as well), `uses`, and its `extern` when foreign. Nothing in this crate knows a library by name.

## Facts

`facts::Facts::of(&lir)` works out once what a printer or an optimiser may rely on, so none derives it again. It is computed beside the LIR and changes nothing in it.

| Ask | Answer |
|---|---|
| `fns` `rules` `consts` `claims`, by id; `expr` `block` `stmts` `lambda` | the `Effects` of evaluating it: whether it can fail, stop, touch the machine or change the world, what it calls (`can_fail`, `halts`, `needs_machine`, `changes`, `is_total`, `is_constant`), and whether two of them may swap (`commutes`, `any_order`) |
| `check(DTy)`, `check_is_trivial(DTy)` | what `conform` against the type can do; trivial when it can never say no |
| `is_boxed(type, tag, field)` | the field holds its own type, so a language with inline values needs an indirection |
| `callee`, `is_recursive`, `reached_rules(roots)` | the call graph |
| `commit(rule)` | what the rule needs to undo its writes |

More stand beside it, for a printer that wants plain code:

| Fact | Says |
|---|---|
| `fits` of `ExprKind::Prim`, set by the lowering | the result of this `int.*` stays inside 128 bits: write `+`, not a checked one. What a negative operand or a zero does is another question. False says nothing |
| `divides` of `ExprKind::Prim`, set by the lowering | the check stage saw that the divisor is no 0 (docs/idea/30, Fails), so `DivByZero` is no failure of it in the facts. It may still stop: the least `Int` by -1. A printer may leave its check |
| `LastReads::of(&lir).is_last(e)` | nothing that runs after this read of a local, in the order "What each node means" gives, reads the same value of it again: move it, copy the others. A printer that evaluates in another order, or holds a reference across, must look again |
| `Grown::of(&lir).owner(s)` | the `let` of a `var` that has its list, set or map for itself whenever a statement changes it, so `xs.push(x)`, `xs[i] = v` and `m[k] = v` may change it in place: a language without moves copies the whole for each of them otherwise. `copies`: it begins with a copy of what somebody else may have. `replaced`: a statement gives it another collection, always a new one. `None` where a lambda or another place may still hold the old value, and where a claim is asked of the whole |

None is proved, all are tried by running: `src/facts/{bounds/tests,last,grown}.rs` take every program of the corpus that lowers, those of `pocs/todo-app` and `pocs/platformer`, and one or two thousand drawn ones. Each number looks at its own interval, each last read takes the value away, and each change of what a local is said to own counts who holds it.

## A new printer, checklist

1. Types: a record per `Record`, a tagged union per `Sum` (`Option` and trace replies included), aliases as their base with a checked constructor; `conform` per `DTy`, claims as functions of `self`.
2. A runtime: exact `Int` that stops on overflow, Text by code point with the 25-point `trim`, ordered `Set` and `Map` with the value order, structural equality, `show`.
3. The 178 primitives above, each once.
4. Every `ExprKind`, `StmtKind`, `Place` and `PatStep`, in the order "What each node means" gives. What it does not print yet stands in its `PENDING` list; `build.rs` makes a program with one node, for its tests.
5. Rules: the prologue, guards in order, the snapshot of world and handler state, restore on failure.
6. Each library's handler: the runtime's real operation for the app, the pretend for tests; `Extern` calls bound to `library#symbol` in `libs/<library>/real/<lang>`.
7. Tests: every `Check` as a native test named `check.name`, printing `{"check", "status"}` lines; the generator and seeds above for properties and laws; `blocked` for a check that reaches an `Extern`.
8. The app: read the manifest; the library runtime does the rest.
9. Judge it: add the target to `src/bin/corpus` and make every row agree.

## Not lowered

Each is an error at its span, never a silent answer: everything the engine refuses (`src/README.md`); building `Ok(..)` or `Err(..)` as a value, and `Some` or `none` used without their form (`E-UNSUPPORTED`; the engine refuses `Ok(1)` with `E-CLAIM`, see `src/corpus/README.md`); data of an expected error that calls a rule and that the LIR would compute in another order; the text of a list or an Option that holds an `all(a: .., b: ..)`, whose parts have names and which is a tuple here (its own text is made of its parts); a library of nothing but words whose types or functions the program names, when a module of the program has the library's name; an `Atomic` that is an item of a collection, a pattern that reads one. An ill-typed program never gets here: `lower` takes a `Checked`.

## Where the LIR differs from the engine

1. **`a else b` of two Options** gives the first that is there. `else` here takes one `Some` off, so `a` arrives wrapped once more; `a else b else c` is `a else (b else c)`, which wraps nothing and gives the same value on every input.
2. **Pretend arms** are lowered as ordinary code; a printer's test runtime runs them as the engine does.

## Measured

Method: `spec-lang test` and `spec-lang lir --eval` on the same program, release build, default counts, 16 hardware threads, one run each (`time`). Caveat: one machine, no load controlled, one run.

| Program | Engine wall | LIR evaluator wall | Agreement |
|---|---|---|---|
| `pocs/todo-app/src` (35 checks) | 0.18 s | 0.21 s | 35 of 35 |
| `pocs/platformer/src` (90 checks) | 3.1 s | 4.0 s | 90 of 90 (89 pass, 1 blocked) |
| `src/corpus`, 38 programs | not timed | not timed | every check of every program |

Two mutants of the todo program (`next_no = no`, a misspelt `!high`) fail the same checks on both sides, law included.

## Limits

- The judge is agreement with the engine, not correctness: where the engine is wrong, the LIR is wrong the same way, except where this README says otherwise.
- Every type is the one `crates/types` gave the expression. A claim is checked where `conform` runs, never at lowering.
- Statuses agree; diagnostics do not (messages, spans, shrunk counterexamples differ).
- `Int` is `i128` in the evaluator, like the engine; the language's is unbounded.
- The evaluation budget counts differently from the engine's. Ten steps of what stands in a declaration of the kernel are one, each declaration by itself, but not in the short runs that `prove` makes; a `fn` of the program that it calls costs all its steps. The expression of an `@idempotent` key stands in the kernel.
- A turn makes the list of all that may go next: the first of each lane, and each run that is awake.
- What falls due is looked for among all runs that sleep, each time one of them wakes, so many that wake at one time cost their square. 1,000 and 3,000 retries due at once: 6.6 s and 34 s in printed TypeScript, 16 s and no answer after 60 s in the evaluator, 0.15 s and 0.5 s in the engine (measured once, on a busy machine).
- `--eval` can take all the memory of a machine: each world of a trace has lists of its own, and what was delivered and may come once more too, so what a trace takes grows with the square of its steps. The engine shares them. Run a program whose events follow each other by the thousand under a limit (`ulimit -v`, `--jobs 1`); the judges give a run 8 GB (`scripts/corpus/README.md`).
- `clock.advance` over a long time with something due every nanosecond has no limit in a printed program: each thing that falls due begins a new count.
- A pretend arm is one expression, so an operation that a pretend must keep and answer cannot be written: `vectors/libs/wire` has one that keeps and one that answers. A library that needs both in one call waits for the grammar.
- "The world" is judged against `vectors/model.py`, the programs built from data and from their source: on the checks of `vectors/world` and `ahead`, of which 65 are laws over two traces, and as of 2026-12-22 on 6,723 checks of 249 programs that `wild.py` drew (`7000 7300 3` and `7300 7500 3`: three seeds, one trace for each law). Programs drawn before had found two mistakes in this crate and one in the model. The model is by the author of the text, so what both misread is not found.
- Only the programs of `src/corpus` and the two POCs were judged; another program may find a lowering the corpus does not.
- The checklist above was written before the four printers and is kept true by them; no fifth language has tried it.
