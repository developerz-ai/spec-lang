# Vocabularies

> **Design.** What of it runs: [status](README.md#what-runs). What a vocabulary package is, how it stays total and hygienic, and how two vocabularies share one declaration.

**Rule: a vocabulary adds kinds, notes, handlers and an app shape, nothing else.** No grammar, no parser hook, no build script, no runtime of its own. Every kind is shorthand for ordinary declarations; every note is one typed policy slot. `spec-lang view --as expanded` shows the shorthand written out.

## The parts

A vocabulary is a module of ordinary declarations: the `vocab.slg` of a library `libs/<name>/`, beside its `contract.slg` and `pretend.slg` ([card, Libraries](01-language-card.md#libraries); [008](../decisions/008-libraries-ship-their-spec.md)). Each part uses a form from the [language card](01-language-card.md).

| Part | Written as | The compiler uses it for |
|---|---|---|
| Kinds | `kind` | new declaration words: `entity`, `query`, `system`, `layout` |
| Notes | `note` | new policy slots: `@page`, `@index`, `@replicas`; with `@allows(on)`, a trigger: `@on(cli("add"))` |
| Typing | parameter types on the kind or note, plus `@allows` | rejecting a misplaced or ill-typed use before expansion |
| Expansion | the children of the `kind`: a template of ordinary declarations ([012](../decisions/012-a-kind-is-a-template.md)) | the meaning; what the interpreter runs |
| Laws | `law` | proof facts, rewrite rules and parity tests, from one statement |
| Effects | `handler out { rule line(text: Text); test text -> Text; }`, and in `pretend.slg` a `handler` whose arms implement each operation | the model the interpreter and tests run against; an operation's kind says who may use it (`rule`: rules, `fn`: any body, `task`: tasks, `test`: tests). A pretend fails with what its operation names: a `task` operation one error, that of a call that is lost, any other none, since a rule's call leaves only when it has committed |
| App shape | `app Game(start: rule, @on(tick) tick: rule, ...)` | the parameters an `app` takes in a module that uses the vocabulary, and the trigger a named rule must carry |
| Suite | `test` | what every backend claiming the kind must pass ([11](11-backends-and-parity.md)) |
| Explanation | `@explain` | the human projection of each use ([10](10-compiler-and-ir.md)) |

A vocabulary never ships target code. Implementations belong to backends, so a vocabulary cannot smuggle a runtime in.

## A kind is a template

What a use of a kind stands for is written as declarations, in the grammar of any other module. This is all of [`libs/errors/vocab.slg`](../../libs/errors/vocab.slg) but its `@why`s:

```slg
use vocab;

@allows(error) note status(code: 400..=599);
@allows(error) note fix(text: Expr[Text]);
@allows(error) note retryable();

@allows(module)
kind error(data: List[Field]) -> Text {
  pub type this(data);
  pub const code: Text = path(this);
  pub const status: Int = if given(status) then status.code else status_of(raised(this));
  pub const retryable: Bool = given(retryable);
  pub fn cause(data) -> Text = body;
  @when(given(fix)) pub fn fix(data) -> Text = fix.text;
}
```

The header mirrors a use: `( )` where a use has fields (one without them has none: `error Closed = "the house is closed";`), `-> Text` where it has a body of that type, `kind query[T](data: List[Field]) -> T` where the use writes its own result, which the template calls `T`. A use with a part too few or too many is `E-KIND-FORM`.

| In a template | Is |
|---|---|
| `this` | the name of the use. The child named so is what the use declares; after a dot, `s.this`, its state in a world |
| any other child, `status` | a **part** of the use, `Taken.status`; `pub` where the child and the use both are |
| a type and a state, both named `this` | one name for both, below |
| `data` | the fields of the use, where parameters or arguments stand: `fn cause(data)`, `this(data)` |
| `body` | what stands behind the `=` of the use |
| `status.code` | the argument of the use's note `@status`, a note that `@allows(error)` |
| `unique`, a note that `@repeats` | the list of its uses on the use |
| `u.by`, an argument of type `List[Name]` | the list of the names it wrote |

What a template may ask comes from the library `vocab`, whose words the toolchain knows by symbol and not by name:

| Word | Answers, when a use is opened |
|---|---|
| `given(status)` | whether the use has the note |
| `path(this)` | the module and the name, `"seats.Taken"` |
| `raised(this)` | where the program raises the error: a set of `"access"`, `"guard"`, `"fail"` |
| `@when(p)` on a child | the use has this part only where `p` holds |
| `@each(f in data)` on a child | a copy for each item of a list, below |
| `@each(f in data)` on a parameter `f` | a parameter for each item, called by it |
| `@requires(p, "it has a key")` on a kind, or on a note with children | a use where `p` does not hold is `E-KIND-FORM`, told in this text |
| `@repeats` on a note | it may stand on one declaration more than once |

An `if`, `and`, `or`, `not`, `implies`, `==` and `!=` over what is known is computed, and the branch that does not count is gone: `status.code` stands behind `given(status)`. Of a list, `map`, `filter`, `any`, `all` and `contains` are. That is all there is to compute. Everything else is copied, so a template ends, and is as long as itself and the use.

**One name for a type and its rows.** `entity Seat(row: Int)` is a record and the rows of that shape. A template says so with two children named `this`:

```slg
use vocab;

@allows(table)
@repeats
note unique(by: List[Name]);

@allows(module)
kind table(data: List[Field]) {
  pub type this(data);

  state this: Map[Int, this];

  @uses(this[at].write)
  @guard(unique.all(u => not this.values.any(old => u.by.all(f => old.f == row.f))) else Alike)
  pub rule put(at: Int, row: this) = {
    this[at] = row;
  }

  @each(f in data)
  pub fn column(rows: List[this]) -> List[f.type] = rows.map(row => row.f);
}
```

With `@unique(row, number) table Seat(row: Int, number: Int);` the name `Seat` is the type where a type or a pattern stands and where it is called, `Seat(1, number: 2)`, and the state elsewhere: `Seat[7].row`, `Seat.size`, `@uses(Seat.write)`. Only a use of a kind has this. A `type` and a `state` of one name written by hand are `E-NAME-AMBIG`.

**Lists.** The fields of a use, the uses of a note that `@repeats`, and what a note lists are known. A list has no value: it stands where arguments, parameters or the items of `[..]` do.

| Written | Becomes |
|---|---|
| `@each(f in data)` on a child `column` | a part for each field, `Seat.column_row`; for a note, `Seat.unique_row_number`, by the names it lists |
| `f` | the field's name: `row.f` is `row.number` |
| `this.kept.f`, where the child `kept` has a copy for each item | the copy for this one, `Asked.kept_before` |
| `rule ask(@each(f in data.filter(f => not f.optional)) f: f.type)` | `rule ask(seen: Int)`: those of the fields, each a parameter |
| `@uses(data.map(f => this.kept.f.read))` | an item for each: what a list holds stands where arguments do |
| `f.name` `f.type` `f.optional` `f.default` | its name as a text, its type, whether it has a default, the default |
| `f.lent` | whether it is lent, `pos: mut Pos`, whose `f.type` is `Pos`: `this.one(data.map(f => if f.lent then mut f.type[id] else f.type[id]))` |
| `data.all(f => p)`, `data.any(f => p)` | `p and p ..`, `p or p ..`, one for each item; `true` and `false` of no item |
| `data.map(f => e)`, `data.filter(f => p)` | a list; `p` is known |
| `u.by.contains("row")` | known |

**A name belongs to the file it is written in.** One of the template means what it means in the library, one of the use what it means in the program; neither can take the other's by accident. What a part calls when it runs is in the library's `contract.slg`, an ordinary module: `status_of` above.

**Notes.** One that `@allows` the kind is read by the template. Any other goes to the child named `this`, if it may stand there: `@why` always, `@uses` on a kind whose use is a function. `@pre`, `@post`, `@within` and `@alloc` speak of the code that the use writes, so they go to each child that is this code, `rule one(data) = body;`, where the kind has one. A note that may stand on neither is `E-NOTE-PLACE`.

**Errors.** One inside what a use stands for is told at the use, with the line of the template in a note: whoever wrote the use never saw the template.

A module of a program declares kinds in the same way, for the modules that `use` it; in its own it is `E-KIND-LOCAL`.

**A note with children** stands for declarations beside the one it is on, which stays what it is:

```slg
use vocab;

@allows(state)
note retain(keep: Time, by: Name) {
  @uses(this.write, clock.read)
  pub rule purge(n: 1..=10_000) = {
    for k in this.keys.filter(k => this[k].by + keep <= now()).take(n) { this.remove(k); }
  }
}

@allows(rule)
note capped(by: Name, most: Int) {
  @guard(by <= most else TooMuch)
  rule this;
}

@allows(fn)
note twice[T]() -> T {
  pub fn twice(data) -> List[T] = [this(data), body];
}
```

`@retain(30days, by: at) state lines: Map[Int, Line];` has the rule `lines.purge` too. In such a template `this`, `data` and `body` are of the declaration it stands on, `[T] .. -> T` names its type, and the arguments of the note go by the names of its parameters. A child `rule this;` is no part: its notes go to the declaration. The declaration may be a use of a kind, `@allows(query)`: then these are of the use as it is written, and `this` is called as the use is. Two notes, or a kind and a note, that give one declaration a part of one name are `E-NAME-AMBIG`. A note like this is for those who `use` its module, as a kind is.

**Words made of words.** A template may use the kinds and the notes of the modules that its own module uses, so a part has parts: with `kind room { switch lamp; }` and `room Kitchen;` there is `Kitchen.lamp.flip()`. A vocabulary offers a word of another library to whoever uses it, `use base.lamp;`: a kind, a note or a handler. A template never uses those of its own module (`E-KIND-LOCAL`), and `use` has no cycle, so the depth is that of the `use` items. More than 4096 declarations from one use are refused.

## Not built: a slice of `web`

What describes a vocabulary to others (`@reads` `@writes` `@explain`) is design, and so is the kind `entity` itself. Its law runs in a kind like it ([`vocab-table`](../../src/corpus/vocab-table/shelves.slg)): `Trace[this]` is every rule that writes the rows of this use, whoever wrote it.

```text
use vocab;

@allows(module)
@reads(fields)
@writes(storage, identity, access)
@explain("{this}: a stored record")
kind entity(fields: List[Field]) {
  pub type this(fields);

  state this: Map[Id[this], this];

  @each(u in unique)
  law unique(t: Trace[this]) =
    t.states.all(s => s.this.values.all(a => s.this.values.all(b => a.id == b.id or not u.by.all(f => a.f == b.f))));
}

@allows(rule, query)
note page(size: 1..=500, by: PageBy = keyset);

law pages_cover(q: Query, n: 1..=500) =
  q.stable implies q.pages(n).flat_map(it.rows) == q.rows;

law filters_fuse(q: Query, p: Row -> Bool, r: Row -> Bool) =
  q.filter(p).filter(r) == q.filter(x => p(x) and r(x));

@given(notes.seed(120))
test keyset_survives_insert = {
  let first = list_notes.pages(20).first;
  notes.add(text: "new");
  assert list_notes.pages(20, after: first.cursor).first.rows.all(not (it in first.rows));
}
```

A direct call of a paged query, `list_notes()`, gives the plain list; a surface answers in pages, and `q.pages(n)` is how a law or test sees them.

## One law, three uses

| Use | Mechanism |
|---|---|
| Proof fact | the prover may assume a vocabulary law once the law itself has evidence |
| Rewrite rule | an equation is an optimiser rule over the kind's expansion in the LIR |
| Parity test | the law is sampled against every backend that claims the kind |

The optimiser cannot use a rule nobody checked, because there is no second place to write one. A law's evidence follows [04-evidence](04-evidence.md); a rewrite built on a `sampled` law makes every claim it touches trust that law.

## Kept total, hygienic and typed

| Property | Mechanism |
|---|---|
| Terminating | a template has no loop and calls nothing; `@each`, `all` and `any` copy once per item of a list the use wrote |
| Stratified | an expansion may emit only core kinds and kinds from vocabularies it `use`s; the `use` graph is acyclic, so depth is bounded |
| Hygienic | a name means what it means in the file it is written in, the library's or the program's |
| Ownership | expanded declarations land in the module that wrote the kind, so that module owns any `state` they create and only its rules write it; an expansion cannot add a writer to another module's state |
| Stable names | an entity's state has the entity's own name (`Note`); every other generated name is derived from the declaration's identity and a role (`Note.insert`, `Taken.status`); no counters |
| Typed once | expansion output is checked against the lower vocabulary for every shape the kind's parameters allow, when the package is built |
| No ambient power | opening, viewing and checking a module run no package code outside this machinery ([08](08-approval-and-anti-cheating.md)) |

"Typed once" is undecidable in general, and not built: a template is checked at each use. An error is told at the use and names the line of the vocabulary.

## Notes are closed and typed

| Rule | Mechanism |
|---|---|
| One meaning | a note name resolves to exactly one `note` declaration among the `use`d vocabularies; two candidates is `E-NOTE-AMBIG` |
| Placement | `@allows(kinds)` lists where it may appear; elsewhere is an error |
| Arguments | typed like any parameter; ranges and enums bound them |
| Contradiction | two notes whose policies exclude each other fail with both sites named |
| Default | `@default(x)` names the policy used when the note is absent; `spec-lang view --as policy` lists every default in force |
| Pin | a named argument selects a strategy (`@page(50, by: offset)`); see the planner in [10](10-compiler-and-ir.md) |

Plumbing is a default policy, never source. A changed default in a package upgrade is a guarantee diff, not a silent change.

## Two vocabularies on one declaration

Each kind and note declares a **footprint** over a small fixed set of aspects owned by the `vocab` vocabulary: `fields identity storage index lifecycle changes access placement`.

```text
web.entity       writes {storage, identity, access}  reads {fields}
sync.live        writes {changes}                    reads {fields, storage}
search.indexed   writes {index}                      reads {fields}
audit.logged     writes {changes}                    reads {fields, access}
```

| Case | Result |
|---|---|
| Disjoint writes | compose with no ceremony. The compiler expands in both orders and compares the hashes of the result; a difference is a package bug reported against both packages |
| One writes what another reads | ordered: writer first. A cycle is an error |
| Overlapping writes | need a **bridge**: a vocabulary that `use`s both and says how they share the aspect, with its own laws and tests |

No bridge, no build:

```json
{"code": "E-VOCAB-OVERLAP",
 "aspect": "Note.changes",
 "writers": ["sync.live", "audit.logged"],
 "fix": [{"use": "sync_audit", "why": "bridge: one change stream, audit reads it"},
         {"remove": "@logged", "at": "notes.slg:4"}]}
```

A bridge is ordinary vocabulary source:

```text
use sync;
use audit;

@bridges(sync.live, audit.logged)
@writes(changes)
kind live_logged(fields: List[Field]) {
  state this: List[Change] = [];

  law audit_sees_all(t: Trace[this]) =
    t.steps.all(s => s.after.audit.contains(s.event));
}
```

## Versions

| Rule | Mechanism |
|---|---|
| Identity | a package is its content hash; `spec-lang.lock` pins it |
| Change class is computed | removed or weakened law, narrowed note range, changed default: breaking. New kind or note: additive. Authors do not choose the number |
| Upgrade | `spec-lang build --upgrade web` re-expands, re-runs the suite and prints the guarantee diff; nothing changes until it is landed |
| Coexistence | two versions of one vocabulary cannot annotate the same declaration; across modules they meet only through boundary types |

## Ship order

Order follows the judged ranking in [16-corpus](16-corpus.md): removable share, times code carrying the shape, times recurrence. The ranking orders work; it is not a measurement of spec-lang.

| Order | Vocabulary content | Kinds and notes | Note |
|---|---|---|---|
| 1 | entity, resource and one contract projected to storage, wire, clients, docs | `entity` `query`, `@access` `@tenant` `@page` `@index` | first backend is Ultimate ([12](12-frameworks.md)) |
| 2 | tests beside logic with effect handlers | none: core `test` and `handler` | ships with the interpreter, before any vocabulary |
| 3 | lifecycle | core `flow`, `@edge` | core; nothing to ship beyond the interpreter |
| 4 | effect policies | `@retry` `@idempotent` core; `@outbox` `@single_flight` `@deadline` | must state what is assumed of the outside world |
| 5 | typed failure with code, cause, fix, status | an `error` kind with `@status` `@fix` | cheap; wording stays hand-written |
| 6 | job, retention, schedule | core `task`, `event`, `@on(every(...))`; `@retain` | good first demo; needs a backend with a journal ([11](11-backends-and-parity.md)) |
| 7 | adapters to third parties | `adapter`, `@auth` `@limit` `@maps` | hardest to make honest; needs 4 |
| 8 | one source, many targets | boundary types | pays only with a second backend |
| 9 | workload shape | `service` `network`, `@replicas` `@scale` | independent and small |

Every note named in this table is a `note` declaration in its vocabulary, typed and placed like `page` above ([29](29-first-vocabularies.md)); none is core unless marked so.

Not early: a general UI vocabulary. Presentation code is large and was not shown to be mechanical. `game`, `kernel`, `storage`, `control` and `lang` follow the roadmap in [20](20-roadmap.md).

## Limits

- **Only part of this runs.** The toolchain reads kinds, notes and their arguments, triggers, handlers with their pretends, and an app shape, from `libs/<name>/`, and all but the shape from any module of a program. In a template: a `handler`, type parameters of a part, `@each` on a child that has one already, and every note that describes a vocabulary (`@explain` `@reads` `@writes` `@bridges`) are refused. Footprints, bridges and versions are design.
- **A template is not checked before it is used.** A mistake in a kind that no program uses is found by its library's suite, or not at all.
- **Footprints are coarse.** Eight aspects will produce false overlaps, and two vocabularies can still interfere through shared runtime state that no aspect names. The both-orders check catches only expansion-time interference.
- **Bridges can multiply.** Worst case is one per pair of writers on an aspect. The mitigation is that most vocabularies only read; whether that holds is unknown until several exist.
- **A wrong expansion is a wrong meaning** that every test agrees with. The suite is written by the same authors as the expansion; independent review of vocabularies matters more than of application code.
- **Generic checking of expansions is undecidable.** `checked-per-use` packages will leak vocabulary-internal errors to users.
- **Writing a vocabulary is compiler work.** Laws, a suite, a simulated handler and explanations are the price of every new word. The set of good vocabularies will be small for a long time.
