# Type rules

> **Design.** What of it runs: [status](README.md#what-runs). This doc states the checker and the evaluator as judgments and rules, precisely enough that two teams would build the same one; where it is not yet precise enough, Limits says so.

The [language card](01-language-card.md) wins. Motivation: [03](03-types-and-claims.md), [04](04-evidence.md), [05](05-effects-and-trust.md), [27](27-authorization.md).

**Rule: phase 1 is structural, always terminates, and emits obligations. Phase 2 discharges them and may answer "open". Phase 1 never waits for phase 2.**

## 1. Notation

```text
Σ   module environment: visible declarations, kinds and notes
Γ   locals:  x : T @ m      m ∈ { val, var, own, ref, mut }
Φ   facts known here (a conjunction of Bool expressions)
K   enclosing kind ∈ { fn, rule, task, test, law }      A   altitude ∈ { define, machine }
ε   effect row: a finite set of labels  place.op | wait | alloc | float.native | ...
F   failure set: a finite set of error names
O   obligations: a set of  (Φ ⊨ φ, origin, code)

Σ ⊢ T type                         T is well formed
Σ ⊢ S <: T ⊣ O                     S may be used as T, given O
Σ;Γ;Φ ⊢ e ⇒ T ! ε;F ⊣ O            e synthesises T
Σ;Γ;Φ ⊢ e ⇐ T ! ε;F ⊣ O            e checks against T
Σ;Γ   ⊢ p ⇐ T ⊣ Γ';φ               pattern p matches T, binds Γ', and proves φ on success
Σ;Γ;Φ ⊢ s ⊣ Γ';Φ' ! ε;F;O          statement s
Σ ⊢ d ok ⊣ O                       declaration d
```

## 2. Names and `use`

```text
use a.b;              binds b to module a.b          (members as  b.name)
use a.b.c;            binds c to declaration c of a.b
use v;  (vocabulary)  adds v's kinds and notes
type T(..) { d.. }    each `fn` `rule` `law` `test` d is T.d; between these braces also d, unless the module has a d
                      a field of T is called d, or two of them are                       E-NAME-AMBIG

lookup of a bare NAME, first hit wins:
  1 locals and pattern bindings   2 parameters   3 this module   4 names bound by use   5 core library
a NAME found at two of levels 1 to 4, or twice at one level       E-NAME-SHADOW / E-NAME-AMBIG
                      (levels 1 to 4 win over 5: a core name is not reserved)
`it` in an argument, `self` in a claim, `result` in a @post: a local that no word binds; a NAME of
level 3 or 4 there, too; so for `old(..)` in a @post, and `by` in an @access without a parameter `by`
                                                                  E-NAME-SHADOW
a declaration's kind is neither core nor imported                 E-KIND-UNKNOWN
a declaration has a part its kind has no use for                  E-KIND-FORM
the module graph of `use` has a cycle                             E-USE-CYCLE
an alias, a rule set or a constant needs itself,
or a type has no finite value
                                                                  E-DECL-CYCLE
a name of another module that is not pub                          E-NAME-PRIVATE
a write to state of another module (only its rules may)           E-STATE-FOREIGN
```

A vocabulary kind is checked on its expansion into core declarations; diagnostics map back to the source.

## 3. Types and subtyping

```text
T ::= Bool | Int | uN | iN | Float | Decimal[s] | Money[c] | Text | Bytes | Token | Url | Regex | Time | Date | lo..=hi | lo..<hi
    | Text[lo..=hi] | Text[n] | Bytes[lo..=hi] | Bytes[n]     by size, lo and n whole numbers known at build
    | N | Id[N] | Option[T] | List[T] | Set[T] | Map[T, T] | (T, ..., T)
    | B[u]                       B numeric, u a unit                    (§5)
    | T where φ                  φ : Bool with `self` bound
    | (x: T, ...) -> T ! ε;F     an argument or the result of a fn, and nowhere else
    | own T | ref T              machine altitude, and foreign signatures (§7)
    | mut T                      parameters, and machine altitude       (§7)
    | Trace[r | ... | r]         parameters of a law or a fn only; `r` a rule, a set of rules or a state

base(T where φ) = base(T)        claims(T where φ) = claims(T) ∧ φ
a range lo..=hi  is  Int where lo <= self <= hi ;  over Time, Money[c] or B[u] it has that base,
                     over percents the base Float
Id[N]            N is a brand, a name with a capital letter: it need not name a declared type.
                 `Id(1)` takes its brand from its place; one that no place says is E-TYPE-AMBIG
```

```text
S-Refl      T <: T
S-Forget    (T where φ) <: T
S-Claim     S <: base(T)   ⊣ O
            ─────────────────────────────────────────────  x fresh
            S <: T  ⊣  O ∪ { Φ ∧ claims(S)[x] ⊨ claims(T)[x] }
S-Nominal   N <: N' only if N = N'.          Id[N] <: Id[N'] only if N = N'
S-Co        Option, List, Set, tuple: covariant.   Map: invariant in the key, covariant in the value
S-Fn        parameters contravariant, result covariant, ε and F by ⊆
S-Unit      B[u] <: B[v]  iff  u = v in the unit group
none        Int, uN, iN and Float never convert implicitly; conversions are library calls
```

Subtyping is structural; everything about claims leaves as an obligation.

## 4. Expressions and statements

Literals, lambdas, `[]`, `Map()`, `none` and holes are **checked**; everything else **synthesises**.

```text
T-Var     Γ(x) = T @ m ,  m ≠ moved                    ⊢ x ⇒ T (and T where self == x)
T-Lit     n : n..=n      10ms : Time      date"2026-12-23" : Date      url"https://a.example/" : Url      re"a+" : Regex      19.99USD : Money[USD]      9.81[u] : Float[u]
T-Call    Σ(f) = (x_i: T_i) -> R ! ε_f;F_f  with @pre P, @post Q
          e_i ⇐ T_i[e/x]      O += { Φ ⊨ P[e/x] }      Φ += Q[e/x, call/result]
          F_f joins the caller's F, unless `else`, try_call or a test arrow handles it here
          ⊢ f(e...) ⇒ R[e/x] ! ε_f ∪ ε_args ; F as handled
T-Member  x ⇒ T , T.f takes a T first                  ⊢ x.f(e...) ⇒ T.f(x, e...)
          that parameter is mut: x is a place, and the call a statement                E-PLACE-ASSIGN
T-Index   m ⇒ Map[K, V] ,  k ⇐ K
          Φ ⊨ k in m is an obligation of code INFO only: if open, F += Missing     ⊢ m[k] ⇒ V
T-Else    d ⇐ T (or d = fail E) in each row ; e an item is m[k], or a member that fails with Missing: first, min(f)
          e ⇒ T ! F , T no Option, or e an item       ⊢ e else d ⇒ T ! F_d (plus E): d handles every failure of e
          e ⇒ Option[T] ! F , e no item               ⊢ e else d ⇒ T ! F_d (plus E): d stands in for none as well
          e ⇒ Option[T] ! ∅ , e no item , d ⇐ Option[T]
                                                      ⊢ e else d ⇒ Option[T] ! F_d: the first that is there
          the last row with F ≠ ∅ : two readings remain                                      E-OPEN
          the last row with `none` for d : both readings are one              ⊢ e else none ⇒ Option[T]: `none` for every failure
          an e with F = ∅ that is no Option, or has `none` for d, needs no `else`       W-LINT-DEAD-ELSE
          d is an operator's expression without brackets: two readings remain                 E-OPEN
T-Eq      a ⇒ S , b ⇒ T , base(S) = base(T)           ⊢ a == b ⇒ Bool          else E-TYPE-MISMATCH
          S holds no function, for one equals nothing, not even itself: nor does it as an item of `in`, as what a
          row of @cases or a step `e -> v` compares ; and no failure carries one           E-TYPE-MISMATCH
T-Chain   a op b op' c  is  a op b and b op' c , b once ; all of == < <= , or all of == > >=       else E-OPEN
T-Fail    E names an error; a new name declares itself ⊢ fail E ⇐ any T ! {E}
T-If      c ⇐ Bool ;  a under Φ ∧ c ;  b under Φ ∧ ¬c ;  result is the join of both branches ;  a and b are not
          one text, nor are the place and the value of `n = n;`: either says nothing            E-VACUOUS
T-Is      e ⇒ T ,  p ⇐ T ⊣ Γ';φ                       ⊢ e.is(p) ⇒ Bool ; where it holds, Γ' and φ are in scope
T-Match   every arm p_i ⇐ T ; arms exhaustive and none dead (§6) ; result is the join
          p | q => e  is  p => e ; q => e , at any depth of the pattern ; dom of both the same, else E-NAME-UNKNOWN ;
          a.is(p | q)  is  a.is(p) or a.is(q) with a worked out once, and binds nothing
T-Lam     checked against (x: S) -> R ;  `it` is the one parameter of an unnested lambda ;
          a parameter may be a pattern p ⇐ S that every value of S fits: `_`, a new name, a tuple or a record of
          such. One that leaves a value out: E-MATCH-MISSING. `(a, b) => e` has two parameters, `((a, b)) => e` one
T-Apply   e ⇒ (x: S) -> R ,  a ⇐ S                     ⊢ e(a) ⇒ R : e runs before a. Any other e is no function: E-TYPE-MISMATCH
```

A join needs equal bases and keeps only claims both sides carry. Generic parameters are instantiated by first-order unification of argument types, left to right; those of a record or a variant first by what its place says of them, so `[1, 2]` in a `Box[Array[Int, 2]]` is an array. A parameter that appears only in the result must be written (`parse[Select](raw)`), else `E-TYPE-AMBIG`. With no overloading and no implicit conversion, synthesis is unique.

```text
St-Let      e ⇒ T                         Γ' = Γ, x : T @ val          x already in Γ: E-NAME-SHADOW
St-Var      as St-Let with @ var ;  a lambda writes no var around it, and reads one only as an argument of
            a member of a core type, which runs it at once and keeps nothing. A member that a program or a
            library declares counts as a fn: a lambda given to it reads no var          (E-PLACE-CAPTURE)
            var x : T = e  keeps T: every later write to x checks against it
St-Assign   place ⇒ T ,  e ⇐ T ,  place is a var, or state inside a rule, or reached through mut
St-IfFail   if c { ... fail E }  with no else                          Φ' = Φ ∧ ¬c
St-Assert   assert e :  a check in a test; elsewhere O += { Φ ⊨ e } and Φ' = Φ ∧ e
St-Return   e ⇐ declared result ;  O += { Φ ⊨ @post[e/result] }
            in a statement if, for, while or match it leaves the declaration;
            in the block of a value (match arm, lambda, let) it gives that block's value
            a body or block that can end without one gives ()
St-Dead     nothing stands behind a statement that always leaves: `return`, `fail`, `while true`, an if or
            match whose every branch leaves                                                 E-MATCH-DEAD
St-Acts     a statement e; writes, has an effect, can fail or gives () (§8). In a test or a law a member that
            gives a Bool is none either: nothing asks whether it holds. Write `assert`   E-TYPE-MISMATCH
```

A write to `state` kills the facts in Φ that mention that path.

## 5. Claims and units

Obligations arise at exactly these points:

```text
O-Sub     a value enters T where φ: argument, return, construction, assignment to state      E-CLAIM
          or to a var with a written type. Assigning a part (s.a.b = e, m[k] = e) also owes
          every claim met on the path from the root, of the value at its level.
          A literal text that is itself the argument, the field, the value written, or a body of one
          expression, where a size is written that it does not have, is said before anything runs
O-Pre     a call:  callee's @pre with arguments substituted                                   E-CLAIM-PRE
O-Post    a return:  @post with result and old(...)                                           E-CLAIM-POST
O-Law     per rule r and law L whose Trace names r:  L(before) ∧ step_r ⊨ L(after)            E-LAW
O-Value   per law L without a Trace, x its parameters:  claims(x) ⊨ L(x)                       E-LAW
O-Flow    per write to a flow place by rule r:  some edge with via: r reaches the new variant E-FLOW-MOVE
O-Budget  per @within / @alloc:  cost(body) ≤ limit                                           E-BUDGET
```

Facts enter Φ from: parameter claims, `@pre`, a passed `@guard` or `@access`, the true side of a condition, `St-IfFail`, `else fail`, a `match` arm, a callee's `@post`. Phase 2 answers `proven`, `refuted` (always an error, with a counterexample) or `open` (an error only under `release`, [04](04-evidence.md)).

`O-Law` is owed by the rules the law's `Trace` names. Another declaration's proof may assume a state law only when **every** rule that writes the states it reads, itself or through what it calls, is one its `Trace` names, or one that nothing but other rules or tasks call; only about traces over a module whose rules it traces; and only where a step begins, not inside one, where a rule that others call begins. Where the law is written does not matter. A state law is `t.states.all(p)`, or some joined by `and`, with `p` over one state and no `t` in it. `O-Flow` asks that the move can ever be legal; a move that is illegal from the variant it meets is a refusal, `IllegalMove`, at run time (`R-Fail`).

Units form the free abelian group over base symbols; a unit is a map from symbol to integer exponent.

```text
U-Mul    B[u] * B[v] : B[u+v]         U-Div   B[u] / B[v] : B[u-v]        U-Pow   x² : B[2u]
U-Add    B[u] + B[u] : B[u]           unequal units: E-UNIT-MISMATCH
U-Zero   B[0] is plain B ;  Time / Time : Float ;  Int * Time : Time ;  Date ± Int : Date ;  Date - Date : Int ;  70% : scale 1/100, unit 0 ;
         4KiB : Int, scale 2^12, unit 0
U-Var    unit variables in generics are solved by abelian-group unification (decidable, principal)
U-Money  Money[c] is a Decimal of unit c at the currency's scale. * and / by a number give an
         unrounded Decimal of unit c, Money[c] / Money[c] one without a unit, and Money[a] *
         Float[b/a] one of unit b, or the failure NotFinite. Storing it as Money needs
         .round(mode)      E-UNIT-ROUND .     Decimal[s] names digits, never a currency
```

## 6. Patterns

```text
p ::= _ | x | literal | lo..=hi | lo..<hi | C(p, ...) | C(f: p, ...) | (p, ...) | p "|" p

P-Bind    x ∉ dom(Γ)                 ⊢ x ⇐ T ⊣ x : T ; true
P-Same    x ∈ dom(Γ) , Γ(x) ~ T      ⊢ x ⇐ T ⊣ · ; self == x          never both: nothing shadows
P-Ctor    C a variant of T, or the record T, with fields T_i ,  p_i ⇐ T_i
                                                                       ⊢ C(p...) ⇐ T ⊣ ∪Γ_i ; self is C ∧ φ_i
P-Range   lo, hi whole numbers known at build                           ⊢ lo..=hi ⇐ Int ⊣ · ; lo <= self <= hi
```

Exhaustiveness is decided over variants, `Bool`, `Option`, tuples and integer intervals, a literal being an interval of one: `1`, `2`, `3` complete a `1..=3`. A `P-Same` arm completes nothing. `P-Ctor` reads its fields as `T-Call` reads arguments: fields may be left out, and one that is unknown, repeated or too many is `E-TYPE-ARITY`. Missing case: `E-MATCH-MISSING` with a witness; the edit adds an arm for each, `Held(by, until) => ?on_held;`, so that only the checks that reach one are blocked. Dead arm: `E-MATCH-DEAD`. A name found twice in scope is `E-NAME-AMBIG`, never a new binding.

**First letters.** A variant begins with a capital letter and the `x` of `P-Bind` with a small one, so a misspelt variant is `E-NAME-UNKNOWN` and never a name that takes the rest. A sum that breaks this is `E-NAME-KIND`. Two exceptions: `none`, and the sums that a note or a call takes as a word (`floor`, `wrap`), which a `vocab.slg` or a module that declares notes may write in small letters, all of them. Over such a sum `P-Bind` is refused; `_` takes the rest.

## 7. Places and `mut`

```text
above machine   every local is val or var. A parameter marked mut names a place the callee may write.
  M-Arg         the argument is a place expression, written `mut p`: a var, or a state path inside a rule.
                The place in front of a member's dot is lent without the word.
                The callee works on a value of its own; when the call succeeds, p takes what it left, claims kept.
                When it fails, p is as it was.                                      E-TYPE-MISMATCH without `mut`
  M-Lend        nobody but a rule or a test has a place to lend: not a trace, not an app, not an event
                                                                                    E-PLACE-ESCAPE
  M-Disjoint    two mut arguments of one call have different roots or provably different indices
                (syntactic prefix test; unequal indices become an obligation)          E-PLACE-ALIAS
machine         own T is used exactly once; ref T shared; mut T unique
  M-Move        using x : own T as a value sets x to moved; a later use: E-PLACE-MOVED
  M-Leak        x : own T still owned at the end of a machine body, or moved on one branch
                only: nothing runs at the end of a scope to release it             E-PLACE-LEAK
  M-Borrow      ref e / mut e are legal only as call arguments and last for that call;
                above machine, ref e only as an argument of a foreign function.
                No reference is stored, returned or captured, so no lifetime is inferred or written.
  M-Cross       mut stands on a parameter only. own and ref types may not appear in state above
                machine, events, or a pub signature, except: own as parameter or result; ref on
                parameters of a type's own functions and of foreign declarations   E-PLACE-ESCAPE
```

## 8. Effects and failures

```text
E-Sub     an expression's row is the union of its parts' rows
E-Kind    fn    ε ⊆ { s.read }                     "pure" for @memo and the build means ε = ∅
          rule  wait ∉ ε ; an outside effect in a rule is a send after commit and has type Unit
          task  any ε
          law:  ε = ∅: a state is read through the trace, `t.states`, `t.steps`, or not at all  E-EFFECT-KIND
          @access, @guard, @pre, @post:  ε ⊆ { s.read, h.read, clock.read }, h a handler     E-EFFECT-KIND
          const values, initial state values, `where` claims, defaults that name no parameter
          (one a default binds itself is none) and are no function, the arguments of a timer
          and the fn behind it, the sentence of an error:  ε = ∅, through every fn they call  E-EFFECT-KIND
          a fn takes the time as a parameter: now() is not in { s.read }
E-Call    a rule calls fn and rule; a task calls fn, rule, task; t.start(args) is legal in both
E-Entry   @uses(s[k].write): a write to s[k'] has k' = k once lets are put in, or is a claim
          where k' is not made of parameters, constants and states not yet written            E-EFFECT-UNDECLARED
          k itself is made of those and of nothing else                                       E-NOTE-ARG
```

An entry is named in [011](../decisions/011-writes-name-their-entries.md): which keys are seen to be the same, what a called rule writes, and when a wide note is a warning.

**Inference.** For private declarations ε and F are the least fixed point over the module's call graph (finite sets, monotone union, so it terminates). For `pub` declarations both are written and `inferred ⊆ written` is checked (`E-EFFECT-UNDECLARED`, `E-FAIL-UNDECLARED`). What `@access` reads is no part of the row that is written: who may call is said by the note, which the interface has too. The failure set of a declaration is: its access error, its guard errors, what the edges of a flow refuse of its own moves (`IllegalMove`, `Forbidden`), `@fails`, and `Missing` if an index obligation is open. A start of a task adds what it is refused with, and nothing of how the run ends: the access error of the task, `KeyReused` where the key of its `@idempotent` leaves a parameter out, and what the key and the defaults fail with. `Missing` owes nothing in `@fails`, since the index in the body says it, and neither does a division whose divisor a reader sees to be no 0: it is a constant, its written type leaves 0 out (`1..=n`, `where self > 0`), or the place is reached only where a condition says so of a parameter or a `let` (the `else` of `if b == 0`, the `then` of `if b > 0`, behind `@pre(b != 0)` or `@guard(b != 0 else E)`, right of `b != 0 and`). Of an `Int`, a sum is no 0 where no part is ever negative (by the same signs, and `.size` never is) and one is no 0, and a product where no part is 0. What takes a proof to see is owed, and so is a state, which may have changed since. A constant is worked out by the check, so reading one cannot fail. An error in `@fails` that the body never gives is `W-LINT-FAIL-UNUSED`. Labels (`@pii`, `@secret`, `@tenant`, field visibility) are inferred per expression as the join of its operands and enclosing conditions, and checked at each exit (`E-LABEL-FLOW`).

**Conditions.** A check whose condition is so whatever the values are is green for a program that is wrong, too: `E-VACUOUS`. That is an `assert`, a law, a `@post` or a `where` that always holds; a `@pre`, a `@guard`, an `@access` or the left of an `implies` that always holds or never does; and an `and` or `or` in one of them whose two sides are one. Only what is certain counts: two expressions of one text that call nothing, where `b or b` counts as `b`, literals, the ranges of the written types, and sides of an `and` or an `or` that shut each other out. The spaces inside of a text in quotes are what it says, so `"a b"` and `"a  b"` are two. A sum, a difference and a product always hold only where the written types say how far they go, for a run stops at a number that grows too large: `n + 1 == n + 1` is told of `n: 0..=9` and not of `n: Int`. What a named constant holds is left open, for whoever edits it changes the answer, and `@access(true)` says that anybody may. A call is never one of two equal texts: `f(n) == f(n)` asks whether `f` answers alike twice, which a test may ask.

In a body the same is a slip and no danger, so it is the warning `W-LINT-IDLE`: a condition that is always so, an `else if` that asks what an `if` above it asked, `a - a` and `a * 0` of exact numbers, a loop that its first turn always leaves, and a value of a `var` that is gone before anything reads it. `@guard(true else Never)` is one as well: whoever writes that has not mistaken anything. `if DEBUG` of a constant and `while true` are none.

**Statements.** A statement `e;` of a type other than `()` needs something that can be told from outside: a write, an effect other than a read, a failure, or a call of what has one. Else it is `E-TYPE-MISMATCH`. A write that a later statement of its block replaces, with nothing between that reads the place or calls what could, is `E-VACUOUS`. `Missing` of `xs[k]` is a failure, so `seats[n];` asks that the seat is there. A failure that `else` or `try_call` handles is none, and neither is a broken claim or a number that grows too large. The reply of a rule that writes may be dropped. Two statements are refused whatever their parts can do: a `Bool` that is no call (`n == x;`), and a changed copy of a place that the body may write (`jobs[k].with(done: true);`, `order.sort();`).

## 9. Notes, holes and `pub`

```text
note declaration    @allows(k_1, ..., k_n)  note n(x_i: T_i) = meaning
N-Reserved          @place, Replicated[T, how], a declaration without a body, @pre and @post on a task, @retry on a
                    rule, @assume on what is no task: not part of 1.0, and no name of a program       E-RESERVED
N-Use               n ∈ Σ  (E-NOTE-UNKNOWN) ;  kind(d) ∈ allows(n)  (E-NOTE-PLACE)
                    arguments ⇐ T_i in the scope of d: its parameters, plus
                    `self` on a type, `result` and old(...) in @post, `by` in @access
N-Once              a note appears once per declaration unless declared repeatable
                    (@guard, @edge, @access clauses, @retry)                           E-NOTE-DUP
N-Clash             pairs declared contradictory: @memo with @alloc(none)             E-NOTE-CLASH
N-Memo              @memo(size: n) stands on a fn with ε = ∅ whose parameters hold no function; n > 0. @pre is
                    asked of each call, the body runs where no result is kept, and a failure is not kept
N-Access            a declaration someone can call in to (a calling trigger, an app surface) has @access;
                    where the trigger has no caller, as a command line, one that takes `by`  E-ACCESS-MISSING
                    a clause that names `by` stands on a declaration with that parameter      E-ACCESS-ORPHAN
                    what a pattern in a clause binds is in scope of that clause alone
N-Rows              `who -> what` stands on a state that is a Map to a record: who is a field of it, or a fn
                    over (by) or (by, row); what is read, create, update, remove, write, all     E-NOTE-ARG
                    all clauses ask about one type, and whoever reaches the rows has a `by` of it;
                    a declaration with @access that reaches them has a `by`                   E-ACCESS-ORPHAN
```

```text
H-Hole     ?h ⇐ T  for any T, with ε = F = ∅ and no obligations; in synthesis position
           without an expected type: E-HOLE-TYPE (annotate the let or the result);
           a statement `?h;` stands for statements and gives ()
           claims that depend on ?h are `stated`.     sketch: allowed.     release: E-HOLE

Pub        a pub declaration writes every parameter type, its result, @uses and @fails.
           Its interface: kind, name, generics, parameters with claims, result, the notes
           @pre @post @uses @fails @access, and labels. The laws naming it travel with a slice (07)
           and are not in its hash: adding a law does not change what a caller may do.
           Callers are checked against the interface only; a body change keeps its hash.
```

## 10. Evaluation

```text
World  W = (σ, now, Q, J, out, tr)
  σ    state of every module          Q    pending deliveries, task runs and due deadlines
  J    task journals                  out  sends awaiting dispatch          tr   the trace so far
```

**Arguments.** They run in the order they are written, named or not. Then each that is absent takes its default, in the order of the parameters, and every value is held against the claim of its parameter. Where one of them fails, given or a default, there is no call: the failure is the caller's, and the trace has no step of it. What stands before a dot runs before what stands in the parentheses behind it.

**Rules.** A call `r(v...)` is one step of the world.

```text
R-Order    decode parameters ; @access (a Missing inside it is denial) ; @idempotent (a known key
           replays or fails KeyReused, and nothing below runs) ; flow edge `by` ; @pre ;
           @guard clauses left to right ; body ; @post.     The first failure wins.
R-Claim    a @pre or a @post that is false, or fails, stops the run: E-CLAIM-PRE, E-CLAIM-POST. It is no
           failure: nothing handles it. old(e) is e behind the guards and before the body, evaluated
           once, also where the condition does not come to it
R-Commit   the body ends with value v, local store σ', emitted events E, starts S, sends O:
           W → (σ', now, Q ++ deliveries(E) ++ S, J, out ++ O, tr ++ [step])   reply v
R-Fail     any failure e behind the arguments, including IllegalMove:
           W → W with tr ++ [step], before = after, reply fail e
R-Join     a rule called inside a rule runs in the caller's local store; its failure is the caller's
R-Move     assigning a flow's field is a move, also to the variant it holds: a self-move needs an edge
           and restarts `after`. Writing a whole record is a move only where the variant changes.
           A place that appears or goes is no move; `after` counts from when it appeared
R-Row      s: Map[K, R] with @access(who -> what, ..). In a call for a caller, its own `by` or that of whoever
           called it, a write creates, updates or removes the rows that it names, or, of all of s, those that
           will differ. Each needs a clause with that word whose who holds of the caller and the row as it is,
           a new one as it will be; else fail Missing, before the write is made and its moves are looked at.
           A fn with @access runs in σ where s has only the rows whose `read` holds of its `by`; its @access,
           and one that it calls, are asked in σ. Without a caller nobody is asked. A `read` whose who comes to
           a fn that sees only the rows this `read` lets through has no answer: E-DECL-CYCLE
step       (event = r(v...), reply, at = now, before = σ, after = σ')
```

Laws never change behaviour: a law false after a commit is a refutation reported against that step, and a monitor in generated software.

**Events and time.**

```text
Ev-Emit      e.emit(v) inside a rule appends to E; nothing is visible before R-Commit
Ev-Deliver   an item (listener, v) of Q runs the listener as its own R-step, then leaves Q,
             also when the listener refuses: only @retry, on a task, tries again
Ev-Again     a delivered item may be delivered once more (at least once), until the next item of its
             commit has reached the same listener
Ev-Order     items of one commit reach one listener in emission order; nothing else is promised
Tm-Advance   clock.advance(d): target = now + d. While an `every`, `tick`, flow deadline or retry
             backoff is due at or before target: the earliest, then source order; now = its due
             time; it runs, and Q to quiescence. Then now = target
Tm-At        clock.at(t): now = t, back too. What was due in between does not happen; each timer is
             due next at its first time after t
Tm-Next      a note `= next` of a trigger: `next(a, args)` is the first time later than a, and next(t) = next(a) for
             each t from a up to it. One that counts from a instead, or that leaves out a time on the way, is
             E-CLAIM-NEXT: the engine and the LIR evaluator ask again a moment before it is due and in each
             eighth of the way there. Nine questions are no proof: what is wrong for less than a quarter of the
             way may be found only at a later ring, or never. A printed program asks once and keeps the answer
Tm-Trace     in a trace, of all that is due at the least time any one comes first, and a call may come
             between two of them: source order is a promise of a test only
Tm-Prompt    in a trace of a law that says `within`, Tm-Advance and Tm-Trace are enabled only while Q is empty
             and no run is awake: what waits runs before time passes
Tm-Step      in a trace the call of a timer's rule is a step when it changed a state, was refused, or made a
             delivery or a run. One that did nothing is none: five minutes of `every(1s)` are not 300 steps
```

The second half of `Tm-Step` matters. `ring` changes nothing itself, and `never_rings` is false:

<!-- slg F-LAW -->
```slg
event rang(at: Time);
state heard: Int = 0;

@on(every(1min))
rule ring() = {
  rang.emit(now());
}

@on(rang)
rule hear() = {
  heard = heard + 1;
}

law never_rings(t: Trace[ring]) = t.steps.all(s => not s.event.is(ring()));
law on_the_minute(t: Trace[ring]) = t.steps.all(s => s.event.is(ring()) implies s.at.div(1min, floor) * 1min == s.at);
```

Were `ring` no step, both laws would hold, and two implementations of that rule would agree on it. What shows it is `E-VACUOUS` on `on_the_minute`: its premise is met by no step of any trace.

**Tasks.** A run is `(key, task, args, attempt, journal)`. A *step* is a rule call, an outside call, a clock or random read, or an `all`/`race` block; each has index `i` in program order.

```text
T-Start     enqueued at the starter's commit; key = @idempotent key, else fresh
T-Step      evaluate to the next step i; perform it with step key (key, i); append (i, result) to the
            journal: in the same commit for a rule call, after the reply for an outside call
T-Look      a read of state by the task body itself is no step and takes no index; its value is
            journalled, so a resumed attempt takes the same branches. A @secret value never enters
            J: it is read again
T-Crash     the continuation is lost; J is kept
T-Resume    re-evaluate the body from the start; a step with a journal entry returns that entry
            and performs nothing. A step without one is performed again with the same step key
T-Fail      failure e ends the attempt. If @retry matches e and attempt < n: after backoff, a new
            attempt with an empty journal and the same key. Otherwise the run ends with e and
            `exhausted`, if named, is enqueued in that commit and runs as its own
T-Done      a success is stored under key: a later start with the same key and payload replays it,
            a different payload fails KeyReused
T-All       branches interleave; when one fails the rest are cancelled at their next step boundary;
            the result is the lowest-source-index failure
T-Race      the first success wins, the rest are cancelled; if all fail, the lowest-index failure, at
            once. timeout(d) is not one of them: it ends a race still undecided at start + d with
            the failure Timeout
```

Between steps a task body must be deterministic, which is why clock and random reads are steps and state reads are journalled. Under `T-Fail`, a rule step that is neither `@idempotent` nor the same when repeated is `E-OPEN`. An outside call carries its step key instead, and rests on an assumption every report lists: its receiver treats one key as one request. The index `i` in that key has to be the same in each attempt: where a step before the call, or a pass of its loop, hangs on anything but arguments, constants and states that no rule writes, it is `E-OPEN`, and so is a key of the program's own that does, a call without one that is asked with something chosen out of such a thing, and a rule step that is given what hangs on a place that it, or a step after the reading, writes, or that writes what the way to it hangs on while something on that way may still fail ([023](../decisions/023-a-call-is-known-by-its-number.md)).

**Tests.**

```text
Ts-Given    build W0: @given items left to right; a test name contributes, of its final world, every module
            it changed; a state may follow a test and replace a part of it; any other two items that give
            one module differently are E-WORLD. With it go the handlers: which pretend answers, what it was
            told and holds, the faults still to come; two that differ are E-WORLD; one named here begins anew.
            State of a pretend that only a test reads and none changes is a record and begins as it is declared
Ts-Row      a @cases row on a test is one run: W0, the row's arguments, the body. `args -> v` holds when
            every step holds and the body's return equals v; `args -> fail E`, when E ends the body
Ts-When     call;              perform the step, then run Q to quiescence in seeded order (time does not move)
Ts-Then     call -> v;         as Ts-When, then reply == v.        e -> v;  on a non-call compares values
Ts-Refuse   call -> fail E;    the reply is failure E (and its data, if written)
Ts-Blocked  reaching ?h ends the test as Blocked
Ts-Prop     parameters are generated from types and claims; failures are shrunk and stored
```

**Traces.** `Trace[r_1 | ... | r_n]` is the set of finite `tr`, the one without steps included, produced from a start world by choosing any enabled step each time, so it holds every prefix of each `tr` in it: a call of some `r_i` with generated arguments, `Ev-Deliver`, `Ev-Again`, time that passes (`Tm-Advance`, `Tm-Trace`) where the trace depends on it, under `within` by `Tm-Prompt`, or a handler event such as `crash`. A generated call that its own `@pre` rules out is not made: whoever generates it is its caller. The start world is the test's `@given`, or for a `law` any world satisfying the types, the flows and the state laws that may be assumed there (section 5). A state law is assumed of its own start (so `O-Law` is an induction step): a start on which it is false was never allowed, and is dropped. A law of any other form that is false of an allowed start is refuted there. A law without an answer on a start (a failure, an error) is red with that start as its counterexample, and allows it for every other law. A law with two parameters `Trace[R]` ranges over the pairs of such traces that begin in one world, where a call which is the `n`-th of its kind in both, arguments included, draws the same chance in both; two different sets of rules are `E-TYPE-MISMATCH`, and so are three traces. An `r_i` that is a state stands for every rule and task that can be called from outside and writes it: itself, or through what it calls, starts or emits. From outside means `pub`, with a trigger, named by an app, or called by no other rule or task; where rules call one another and no other comes to them, each of them is. One that nothing writes is `E-VACUOUS` ([014](../decisions/014-a-trace-of-a-state.md)). In a `law`, a failure on the left of `implies` makes that implication true.

`t.eventually(p)` and `t.within(d, p)` are judged on `tr` followed by its fair end: `Ev-Deliver`, the steps of runs and `Tm-Advance` to what is due next, of several things the first, with no call, no fault and no `Ev-Again`, until `rest`. `rest` holds when nothing waits, no run sleeps, and each timer of the trace has rung once and changed nothing since the last change, by a rule that asks no handler. With `w_h` the world here, `eventually` is `∃ w ≥ w_h. p(w)` over `tr` and its end, and `within` the same over the worlds that begin no later than `at(w_h) + d`. Where neither a world shows it nor `rest`, or the time `at(w_h) + d` passed, rules it out, the law has no answer on `tr` and is `F-BLOCKED`. Such a law is judged on `tr` whole: a prefix of it is another trace, with an end of its own.

## 11. What is decidable

| Question | Status |
|---|---|
| names, kinds, notes, subtyping, synthesis, patterns | decidable |
| units | decidable; unique most general solution |
| effect and failure rows, labels | decidable; least fixed point over finite sets |
| places: moves, borrows, aliasing by path | decidable; unequal-index aliasing becomes an obligation |
| obligations in linear arithmetic, equality, bit-vectors, finite sums and records, bounded quantifiers | decidable; may exhaust the step budget, which reports `open` |
| obligations with nonlinear arithmetic, text, unbounded quantifiers, recursion | undecidable; `open` is expected |
| `O-Law` | the induction step is an obligation as above; reachability-exact checking is bounded only |
| liveness, `eventually` and `within` | decided for one trace whose fair end rests, or whose stated time passes; else no answer |
| cost on real hardware, side channels | not decided here |
| termination of `fn` | syntactic: structural recursion or bounded loops; otherwise the `fn` may not appear in a claim |

## 12. Error codes

| Family | Codes |
|---|---|
| names | `E-NAME-UNKNOWN` `E-NAME-SHADOW` `E-NAME-AMBIG` `E-NAME-PRIVATE` `E-USE-CYCLE` `E-DECL-CYCLE` `E-KIND-UNKNOWN` `E-KIND-FORM` `E-STATE-FOREIGN` |
| notes | `E-RESERVED` `E-NOTE-UNKNOWN` `E-NOTE-PLACE` `E-NOTE-DUP` `E-NOTE-CLASH` `E-NOTE-ARG` `E-NOTE-AMBIG` |
| types | `E-TYPE-MISMATCH` `E-TYPE-AMBIG` `E-TYPE-ARITY` `E-MATCH-MISSING` `E-MATCH-DEAD` |
| units | `E-UNIT-MISMATCH` `E-UNIT-ROUND` |
| places | `E-PLACE-MOVED` `E-PLACE-LEAK` `E-PLACE-ALIAS` `E-PLACE-ESCAPE` `E-PLACE-CAPTURE` `E-PLACE-ASSIGN` |
| effects | `E-EFFECT-KIND` `E-EFFECT-UNDECLARED` `E-FAIL-UNDECLARED` `E-LABEL-FLOW` |
| access, flows | `E-ACCESS-MISSING` `E-ACCESS-ORPHAN` `E-FLOW-MOVE` `E-FLOW-EDGE` |
| claims | `E-CLAIM` `E-CLAIM-PRE` `E-CLAIM-POST` `E-CLAIM-NEXT` `E-LAW` `E-BUDGET` (each: `refuted`, or `open` under `release`) |
| holes, choices | `E-HOLE` `E-HOLE-TYPE` `E-OPEN` |

These refine the list in [07](07-agent-loop.md), which names families: a diagnostic carries the fine code, and the family as a field (`E-NAME-*` and `E-KIND-UNKNOWN` in `E-NAME`, `E-NOTE-*` in `E-NOTE`, `E-ACCESS-*` in `E-ACCESS`, `E-STATE-FOREIGN` in `E-OWNER`, `E-USE-CYCLE` and `E-DECL-CYCLE` in `E-CYCLE`, the types, units, places, effects, flows and claims families and `E-KIND-FORM` in `E-TYPE`; `E-NOTE-AMBIG` and `E-LAW` are families themselves). The codes a toolchain raises, with what each enforces, are in [`codes.md`](../../src/crates/diag/codes.md); a check that fails when run has a code there of its own (`F-LAW` in `E-LAW`, `F-CASE` and `F-TEST` in `E-CASE`). Every diagnostic carries the code, the span, the failed judgment, a counterexample where one exists, and the fixes [07](07-agent-loop.md) allows.

## Limits

- **Not yet two-team precise:** label joins across `match` arms, cost composition for `O-Budget`, and the expansion contract of vocabulary kinds are only outlined.
- **Failures pass up without a mark.** A call site does not show that it can fail; only the signature does. That is shorter to write and easier to miss.
- **Second-class borrows** (`M-Borrow`) remove lifetime inference at the price of expressiveness: an iterator holding a reference cannot be written without `own` or an index.
- **Fact killing on state writes** is by syntactic path: sound and coarse. Joins drop claims.
- **`Ts-When` runs to quiescence**, hiding interleavings between a call and its deliveries; only traces explore those.
- **`T-Resume` assumes determinism between steps.** A `foreign` call in a task that is not a step breaks replay undetected.
