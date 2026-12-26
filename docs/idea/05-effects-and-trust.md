# Effects and trust

> **Design.** What of it runs: [status](README.md#what-runs). This doc defines effects, capabilities, errors, budgets, information-flow labels, the trust boundary for outside data and model output, and determinism per backend.

**Rule: a declaration can do only what its `@uses` says, see only what its labels allow, and believe only what a guard has checked.** Claims in general: [03-types-and-claims](03-types-and-claims.md). How each is known: [04-evidence](04-evidence.md).

## Effects and capabilities

| Concept | Is | Written |
|---|---|---|
| effect | a named operation on something outside the computation: `seats.write`, `clock.read`, `http.call`, `llm.call` | `@uses(...)`; inferred when private, required on `pub` |
| capability | the authority to perform an effect on a specific thing | never written; held by the `app`, narrowed on the way down |
| handler | an implementation of an effect | `handler`; the simulated ones are the default in `test` |
| failure | a typed refusal | `@guard(p else E)`, `@fails(E)`, `fail E` |
| reply | what the outside answered | only in a `task`; always untrusted |

1. **Effects are a row, checked structurally.** A `fn` may read state and nothing else; with the empty row it is pure. A body that performs an effect missing from a `pub` declaration's `@uses` is an error, at once.
2. **An effect is the static shadow of a capability.** `@uses(Invoice.read)` is legal only where the authority to read invoices is in scope. Authority is minted in one place, the `app`, so the set an app mints **is** its permission manifest, its access policy and its network policy.
3. **Capabilities narrow, never widen.** For a caller, the `@access` of a state narrows which of its rows a rule writes and a `fn` with an `@access` reads. `@tenant` narrows nothing: it refuses the program that would tell somebody of another's row. Who may call is `@access` alone ([27-authorization](27-authorization.md)); where there is a caller and no `@access`, the call is denied: the checker reports it and nothing is exposed.
4. **Handlers make every program simulable.** Clock, network, disk, store and model are effects; a test swaps their handlers.
5. **Errors are part of the interface.** No exceptions and no panics. A partial operation (`m[k]`, `a.div(b, floor)`) carries a claim; if it is not discharged the author picks `@pre`, `@guard` or `else`. The compiler never inserts a hidden check.
6. **Absence is a fact.** `clock.read`, `random`, `alloc` and `float.native` are effects. A row without them is deterministic, allocation-free or bit-exact by a structural check.

## Budgets

A budget is a grade on the computation, drawn from an ordered monoid: sequence adds, branches take the larger, loops multiply by a bound.

| Budget | Form | Enforcement |
|---|---|---|
| `@alloc(none)` | absence of an effect | structural; `proven` |
| `@within(d)` | static cost claim | depends entirely on the target; see below |
| tokens, money | **linear**: the budget is a value that calls split and consume, because a call's maximum cost is known | exact at run time; overspend is a typed failure before the call, never after |

<!-- slg
rule poll_input() = {}
rule cull() = {}
rule submit() = {}
-->
```slg
use game;

@on(tick(60Hz))
@within(16ms)
@alloc(none)
rule frame(dt: Time) = {
  poll_input();
  simulate(dt);
  cull();
  submit();
}

@within(4ms)
@alloc(none)
rule simulate(dt: Time) = { ?simulate; }
```

| Claim | Evidence | Reason |
|---|---|---|
| no allocation in `frame` | `proven` | `alloc` is not in the row of anything it calls |
| stage budgets fit in 16 ms | `proven` given the leaves | arithmetic over declared `@within` |
| a leaf's `@within` on a microcontroller with a timing model | `proven`, trusting the model | static worst-case analysis |
| the same on a console, a garbage-collected runtime, or a GPU | `sampled, monitored` at best | a benchmark over named scenes, plus a runtime monitor |

On overrun the default only reports; `over: stop` or `over: refuse` acts. A gentler action, such as shedding detail, would be a `game` vocabulary policy checked against the same budget. The ledger line reads `sampled, monitored; trusts bench:scenes (sampled)`. It never reads "guaranteed 60 fps".

## Confidentiality labels

`@pii` and `@secret` are lattice grades, and `@tenant(x)` is one with a value in it: whose the row is. Every operation joins the labels of its inputs, including the condition of any branch it sits under. The check is structural, decidable and conservative.

A value leaves the program only where its label is written:

| Exit | Takes |
|---|---|
| a line of `out`, a request of [`http`](../../libs/http/README.md#a-call-to-another-machine) | what the parameter of the handler says. The text of a line, the address, the body and the headers of a request say nothing, so nothing with a label goes there; `bearer`, `keys` and `sign` are `@secret` |
| a prompt | the same, once a library calls a model: none does yet |
| the log of an app's calls | all but what has a label: the name of it stands there instead. The store with a labelled state in it is left out whole, and so is its hash |
| the data of an error | `@pii` where the field says so, `@secret` never |
| the sentence of an error | nothing with a label |
| a reply | everything but a row of another tenant. It goes to whoever called as it is, with every `@secret` and `@pii` in it: a rule that makes a key has to hand it out once, and no form says that it means to ([022](../decisions/022-an-error-says-its-sentence.md)). Whoever does not want that returns a type without those fields |

**What holds a value says its label.** A state, a field, a parameter of an event, of a task or of a library, what a pretend keeps and the answers of its handler, the data of an error: a labelled value goes there when the label is written on the place, else it is `E-LABEL-FLOW` where it goes, with the steps it took and the edit that labels the place. So whoever shows a place knows from its declaration what not to show.

| Case | Rule |
|---|---|
| `let`, a private `fn`, its result | inferred: two calls of one `fn` do not share their labels |
| the default of a parameter, `rule thank(n: Int, to: Text = mail_of(n))` | is what everybody gives who leaves it out, and most of them stand in no line of the program: a command, a request, the clock, an event with fewer arguments, a trace, `run`. So in the body `to` has the labels of its default beside its own, also where each call that is written gives another value, and a report shows it as a hole. A call that gives it does not share them: `thank(1, to: "x")` replies without |
| `"{x}"` | takes a `@pii` value, and the text is `@pii`; never a `@secret` one. It says all that is in `x`, so the labels of every field count |
| a `fn` with a type parameter | sees a letter where a value has labels inside: whoever calls it knows the type, and `shown(person)` of `fn shown[T](x: T) -> Text = "{x}"` is `@pii` as `"{person}"` is |
| what a `try_call` came to, and its `Err(e)` | `"{e}"` and `e == other` may be of any error that the program raises, so they have the labels of the data of all of them. One that is matched by its name, `Err(Full(seats))`, has those of its own fields |
| what runs under a condition | tells of it: a write under `if door.code == code` needs the label of `code` |
| `@guard`, `@access`, `fail` | let one bit of `@pii` and `@secret` through: whoever is refused learns that the condition did not hold. A program that compares a secret writes it there. Of a row of another tenant they let nothing through: it is refused as one that is not there |
| the data of an error | goes to whoever is refused, so a `@secret` in it is refused where the error is declared: on a field, by the field's type, or in what that holds; the default of a field counts as what somebody gives for it. A `@pii` field is the author's word that the caller may see it |
| `==`, `sort`, `distinct` | look at all that is in a value, so what they give has the labels of every field |
| a value shown to somebody, in a report, a counterexample or a log | is the hole `?secret` or `?pii`. A test with a hole is none, so where such a value is in a run no test of it is offered |

<!-- slg
type User(org: Id[Org], admin: Bool = false);
state users: Map[Id[User], User];

fn member(by: Id[User]) -> Bool = by in users;
fn admin(by: Id[User]) -> Bool = member(by) and users[by].admin;

@access(admin(by))
rule bill(by: Id[User], total: Money[USD]) = {
  Invoice.add(users[by].org, total: total, memo: "");
}
-->
```slg
use web;

@tenant(org)
@access(member -> read, admin -> all)
entity Invoice(org: Id[Org], total: Money[USD], @pii memo: Text[0..=500]);

@uses(Invoice.read, users.read)
@access(member(by))
pub rule unpaid(by: Id[User]) -> List[Invoice] =
  Invoice.values.filter(it.org == users[by].org and it.total > 0USD).sort(it.id);

fn is_of(by: Id[User], known: Map[Id[User], User], o: Id[Org]) -> Bool = by in known and known[by].org == o;

law isolated(a: Trace[bill | unpaid], b: Trace[bill | unpaid], o: Id[Org]) =
  a.steps.filter(is_of(it.event.by, known: it.before.users, o: o)).map(it.event)
      == b.steps.filter(is_of(it.event.by, known: it.before.users, o: o)).map(it.event)
    implies a.steps.filter(is_of(it.event.by, known: it.before.users, o: o)).map(it.reply)
      == b.steps.filter(is_of(it.event.by, known: it.before.users, o: o)).map(it.reply);
```

`isolated` is a run-pair claim: two histories that look the same to one organisation give it the same replies, whatever the others did. It is what `@tenant(org)` means, and what the check of the note shows of every program it passes, in the steps below. The law is searched: `b` is `a` with a few calls left out, changed or added, and a leak is shown as the two runs and the reply that differs ([013](../decisions/013-a-law-over-two-traces-is-searched.md)). That refutes and never proves, so its evidence is `sampled`. A program without the note can write it, and beside the note it is a second opinion on the label check. A number made of everybody's rows, such as the next free one, breaks it, and rightly.

| Step | Mechanism |
|---|---|
| a row of `Invoice` is of `row.org` | from the note |
| the whole table is of anybody | lattice |
| what the filter leaves is of `users[by].org` | the author wrote `it.org == users[by].org`, which is false for every other row |
| the rows of `by` are those of `users[by].org`, so the reply takes it | the one field of type `Id[Org]` in the row of the caller; where there are several or none, `of: f` says it, else `E-OPEN` |
| without that line `unpaid` is `E-LABEL-FLOW` | and `it.org == users[by].org and ` is the edit |
| a query that sums across organisations is of anybody | no reply accepts it |

**Nothing is filtered unseen** ([018](../decisions/018-a-tenant-is-checked-never-filtered.md)). A note that added the filter would make this query right and leave the same line in a rule, a job or a page wrong, with nothing to see in either. So the note only asks, everywhere:

| Where a row goes | It is refused unless |
|---|---|
| the reply of what takes `by`, a page too, and whether it is refused: by a guard, by a contract or by a claim of a type | it is known to be of `by` |
| the reply of what the outside may call and that takes no `by` | never: nobody knows who asks |
| a field of another row with a `@tenant` | both are known to be of the same |
| a parameter of an event or a task | the parameter is the row itself |
| any other state, a handler, a `foreign` body, the error of a task, an `@idempotent` key and what is kept under it | never: the place does not say whose it is |

What is known comes from `@access`, `@guard`, `if`, `and`, the predicate of a filter, and the `fn`s they call. The filter that the `@access` of a state puts before a `fn` is no reason: the same line in a rule reads every row.

Row-level policy and log redaction for `@pii` are derived from the same labels. Expected evidence: `proven; trusts backend:ultimate (transfer: sampled), store:sql.row_policy (assumed)`.

## Integrity: outside data and model output

**Everything that enters is untrusted, by rule, with no note.** A request body, a file, an environment variable, a foreign return value and a model's output all start with nothing believed about them except their bytes.

| Step | What it establishes |
|---|---|
| decoding at a trigger | the parameter types of an exposed rule are checked before guards run; a declared external type is not evidence, the decode is |
| `@guard`, `else fail`, `match` | one claim each, `proven` for the code after it |
| reaching a sink | legal exactly when every `@pre` of the sink is `proven` on the value; there is no cast that says "trust this" |

"Trusted" is not a bit. Integrity is lowered per claim, by a check, or not at all.

**Replies exist only in a `task`, and every reply is untrusted.** A `rule` is atomic and never waits on the outside: what it sends leaves after commit and nothing comes back. So outside data reaches logic by exactly two doors, a trigger's parameters and a reply inside a `task`.

| Fact about a reply | Rule |
|---|---|
| its label | the callee's source (`http:host`, `model:m@v`) joined with the labels of everything sent in the call |
| what it proves | nothing but its decoded shape; a declared reply type is checked at the call, and a mismatch is the call's failure |
| across a crash | a finished step is not run again, so its reply is journalled; the label is journalled with it, and resuming never launders it |
| a retried step | the retry may return a different reply; claims established on the first attempt do not carry over |
| passing it to a `rule` | each rule the task calls commits alone and its `@pre` must be `proven` on the argument; guards sit in the task or in the rule |
| confidentiality the other way | the call is an exit: a `@pii` or `@tenant` value in a prompt or a request body needs a handler that accepts that label |

**Model output inherits the integrity of everything in its prompt.** If retrieved web text is in the context, the output is as untrusted as that text. Prompt injection then stops being a special case: a value influenced by outside text cannot choose a tool, a shell argument, a write or a payment unless it passes the guards that sink declares.

```text
use ai;
use sql;

@pre(q.tables.all(it in views(org)), q.estimated_rows <= 100_000)
@uses(db.read)
rule run(org: Id[Org], q: Select) -> List[Row] = db.query(q);

@uses(llm.call, db.read)
@fails(Rejected)
@within(8s)
@spend(tokens: 4000, cost: 0.02USD)
@access(member(by))
pub task answer(by: Id[User], q: Text) -> List[Row] = {
  let org = org_of(by);
  let raw = llm.call("One read-only SELECT answering: {q}", context: schema_of(org)) else fail Rejected;
  let ast = parse[Select](raw) else fail Rejected;
  if not ast.tables.all(it in views(org)) { fail Rejected; }
  if ast.estimated_rows > 100_000 { fail Rejected; }
  return run(org, ast);
}

law mostly_right = evals.sql_cases.pass_rate(answer) >= 90%;
```

| Claim about the model's text | Fate | Evidence |
|---|---|---|
| it is one well-formed `SELECT` | checked by `parse` | `proven` after the line; `Rejected` otherwise |
| it touches only this organisation's views and is bounded in cost | checked by the two `if` lines, which discharge `run`'s `@pre` | `proven` |
| it answers the question | cannot be checked on one value | a distribution claim: `sampled; trusts eval:sql_cases, model:m@v` |

Delete either `if` and the call to `run` does not compile. `@spend` is a note the `ai` vocabulary would supply; it is the linear budget above.

## Determinism and numbers, per backend

Determinism is a run-pair claim: equal inputs and equal handler replies give equal outputs. Each backend declares which claims it preserves. Lowering a declaration to a backend that cannot preserve one of its claims is an error, never a silent downgrade.

| Value | Meaning | Across backends |
|---|---|---|
| `Int` | exact, unbounded | identical; width chosen from value claims |
| `u8 ... i64` | wrapping, by definition | identical |
| `Float`: `+ - × ÷`, square root, fused multiply-add, conversions | correctly rounded, no reordering, no contraction, one NaN | bit-identical on conforming targets |
| `Float`: `sin`, `exp` and the rest | either a software version (bit-exact, slower) or the effect `float.native` | with `float.native` the claim weakens to an error bound and determinism is lost |
| `Float` on a GPU backend | approximate only | exact code is rejected there; `x ± e` types state the bound |

## Concurrency and distribution

- **Above machine altitude there is no shared mutable state.** A rule is atomic; traces explore every interleaving the triggers allow. A `task` is not atomic: other rules run between its steps, so anything it read before a call is stale after it and must be re-checked by the next rule's guards.
- **At machine altitude** data-race freedom follows from `own`, `ref` and `mut`; deadlock freedom only where locks carry an order.
- **Replicated state** (no part of 1.0: [020](../decisions/020-the-language-of-1-0-is-closed.md)) carries a consistency label that joins like any other, so a decision made on an eventual read cannot support a claim that needs a linearizable one.
- **Coordination is derived from the laws.** For each trace law over replicated state the compiler asks whether merging two law-abiding divergent histories keeps the law. If yes, the rule runs without coordination. If no, the counterexample is two concrete concurrent calls, and the rule needs coordination. "Balance never negative" under concurrent `transfer` is the standard failing case.

## Limits

- **Labels ignore side channels.** Timing, response size, cache behaviour and anything inside foreign code are outside the label check. The isolation claim covers explicit and implicit flows in spec-lang source only.
- **No way out of `@tenant` yet.** A number made of everybody's rows, a webhook that finds a row by its id, a report over all tenants, a row that is handed to another owner with what is in it: each is refused, and nothing says "this one may".
- **Guards must be pure and atomic with their use.** That holds inside one rule. A check in one rule and a use in another is a time-of-check gap unless a `law` connects them.
- **A label covers the whole of what it is on.** A `Map` with a `@secret` type in it is `@secret` as one: its size too.
- **A default counts though nobody leaves it out.** A private `fn` that shows a parameter with a `@secret` default is refused also where each call gives the argument: the default is one word too many there. A library that lets such a default of its own out is refused at its own line in every program that uses it, whose author cannot mend that: the library has to take the default away, or say the label.
- **A caught error is any error.** A program with a `@pii` field in one error cannot say `"{e}"` of a caught one where no label is written, though that call never raises it: it matches by name.
- **How many are different is told.** The size of a `Set`, and whether a `Map` has a key, tell whether two values are alike in a labelled field too, and are let through.
- **Who asks is written down.** The line of a server has `by` when `by` has no label, also where the id was found in a labelled state.
- **A secret written as a literal is in the source.** The line of the program that a report quotes shows it.
- **`@within` on managed and GPU targets is a measurement.**
- **The prompt-integrity rule is conservative.** Almost every useful model call mixes trusted instructions with untrusted text, so almost every output is untrusted and must be guarded. That is the intent, and it will feel heavy.
- **Uncheckable semantics stay uncheckable.** No guard decides whether a summary is faithful; that claim stays statistical.
