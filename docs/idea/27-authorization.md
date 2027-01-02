# Authorization

> **Design.** What of it runs: [status](README.md#what-runs). This doc defines the one authorization model of spec-lang: who the caller is, how "may this caller do this" is written, what it means at run time and in tests, and what every backend must project.

**Rule: `@access(p else Err)` is the only way to say who may call. `p` is a Bool over `by` and the parameters. Where there is a caller and no `@access`, the call is denied.** Syntax is the [language card](01-language-card.md). Labels and information flow are [05-effects-and-trust](05-effects-and-trust.md); exact evaluation order is [30-type-rules](30-type-rules.md).

## The model in one table

| Piece | Is | Not |
|---|---|---|
| caller | `by: Id[User]`, the first parameter of anything that can be called from outside | a session, a token, a request |
| subject | a `fn` returning `Bool` whose first parameter is `by` | a built-in role, a string, a group in a config file |
| access | `@access(p else Err)` on a `rule`, `query` or `task`: may this caller call at all | "is the call legal now", which is a `@guard` |
| row access | `@access(subject -> ops, ...)` on a `state` of rows, so on an `entity` too | a filter the author writes into each query |
| field access | the same note on one field | a serializer option |
| tenancy | `@tenant(x)`: a label, checked as information flow | an access rule |
| move access | `by:` on a flow `@edge` | a guard inside the rule |

Authentication, meaning how a request is turned into a `by`, is not in the language. The backend does it. Everything after that is.

## Subjects

A subject is an ordinary `fn`. It reads state, writes nothing, calls nothing outside, and takes `by` first. Roles are data plus a subject; a hierarchy is one subject calling another.

```slg
type Kind = Person | Agent(owner: Id[User]) | Key(owner: Id[User]);
type User(id: Id[User], org: Id[Org], kind: Kind, admin: Bool = false);
state users: Map[Id[User], User];

fn member(by: Id[User]) -> Bool = by in users;
fn admin(by: Id[User]) -> Bool = member(by) and users[by].admin;
fn person(by: Id[User]) -> Bool = member(by) and users[by].kind == Person;
fn acts_for(by: Id[User], u: Id[User]) -> Bool =
  by == u or users[by].kind.is(Agent(u)) or users[by].kind.is(Key(u));
```

| Rule | Reason |
|---|---|
| a subject is total: inside `@access`, a `Missing` makes the predicate false | an absent row and a denied row must look the same |
| a subject may be `foreign` | existing permission code can be reused; its evidence starts at `assumed` and the access matrix says so |
| subjects compose with `and`, `or`, `not` | no second policy language |
| a subject reads every row, unless it has an `@access` of its own: then it sees what its caller may read, and it cannot say so of the same rows (`E-DECL-CYCLE`) | its answer would hang on itself |
| there is no superuser | every "may" is a subject somebody wrote and a test can call |

## Access on rules, queries and tasks

Order of evaluation for a call that arrives from outside:

```text
1. authenticate            backend; yields by, or refuses before the language is involved
2. decode parameters       against their types; failure is a decoding error, never a body run
3. @access                 false, or Missing while evaluating it  ->  Err (default NotFound)
4. @idempotent             a known key replays its first reply, or fails KeyReused; nothing below runs
5. flow edge `by:`         false                                  ->  Forbidden
6. @guard clauses, in order
7. body, atomically
```

- Step 4 sits after access, so a caller who lost access gets no stored reply, and before the guards, which may be false because the first call succeeded.
- Steps 3 to 7 read one consistent state: the check and the write are in the same commit, so there is no gap between them.
- A denied call changes nothing and emits nothing.
- **A guard that mentions `by` is not access.** It is legal (`@guard(votes[by] == none else AlreadyVoted)`), but a declaration someone can call in to (a calling trigger, or a place on an `app` surface) and no `@access` is denied whatever its guards say: the checker reports `E-ACCESS-MISSING`, and it gets no route, tool or client. A declaration nobody can call in to, like the card's `hold`, needs none, and a direct call then has no access to check. The split is what lets a reviewer read one note to learn who may call.
- A private rule called by another rule joins its caller. If it has a `by` parameter and its own `@access`, that is checked with the `by` it is given. Access is part of what the rule means, not part of the transport.

## Access on rows and fields

On a `state` that is a `Map` to a record, and on an `entity`, which is one:

```text
@access(owner -> all, shared -> read, admin -> read)

left   a field of type Id[User]  (means row.field == by)
       or a subject taking (by) or (by, row)
right  read | create | update | remove | write (the last three) | all, or several: (read, remove)
```

The caller is the `by` of the call under way, or, where that names none, of the call it was made in. All clauses of a state ask about one type of caller.

| Effect | Mechanism |
|---|---|
| derived operations of the entity | each gets the matching `@access`; nothing is exposed that no clause allows |
| a `fn` with an `@access`, which a `query` is | it runs as if the rows its caller may not read were not there, in what it calls too: they are **absent** from the result, and counts, pages and sort positions are computed after the filter |
| the type of the whole state, for such a `fn` | a `where` about all the rows is true of the state and need not be of what a caller sees: with `Map[Id, Note] where self.size >= 1`, `notes.size` may be 0 there. What holds of each row, or of fewer rows too (`self.size <= 9`), still holds. So a promise of a `fn` that such a one calls is `proven` only when it is for every row and for some of them |
| any `rule` with a caller that writes a row | a row the caller may not write behaves as `Missing`. Asked before the write, of the row as it is, and of a new one as it will be; a write that changes nothing is one too, or it would tell what the row holds |
| any `rule` that reads rows | it reads every one, whoever calls: a guard and a sum are about all of them. A rule that somebody outside or another module may call, and that gives them on, is told so: `W-LINT-EVERY-ROW`, at the place where they are read. It asks a `fn` with an `@access`, leaves the others out (`.filter(it.owner == by)`), or lets in only who may read them all (`@access(admin(by))`). So is one that gives a single row by a key that was said to it, and nothing on the way asks whose it is: whoever changes the number in an address has the row of somebody else. `@access(orders[no].owner == by)` asks first, and a row that is not theirs is `NotFound` like one that is not there |
| a rule or a `fn` without a caller | nobody is asked: a timer writes every row. With an `@access` and no `by` it is `E-ACCESS-ORPHAN` |
| a hand-written `pub` declaration | still needs its own `@access`; the entity's clauses are and-ed with it. Access narrows, never widens |

**Field access is a label, not a filter, and nobody has built it:** today `@access` on a field is `E-NOTE-PLACE`. As designed, `@access(owner -> read)` on a field gives its values a visibility label. Like `@pii` and `@secret`, it joins through expressions and is checked at every exit. A derived read returns the record without fields the caller may not see. A hand-written query that would return such a field to a caller who may not see it does not type-check; it returns a narrower type instead. A reply's shape never silently depends on who asked.

## Tenancy is not access

| | `@tenant(x)` | `@access` |
|---|---|---|
| question | where may this data flow | who may make this call |
| kind of claim | run-pair (no interference between tenants) | value claim checked at run time |
| checked | by label typing, before running; nothing at run time | at step 3, every call |
| best evidence | `proven`, with transfer to the backend | `proven` that the check runs; whether the predicate is the right one is tests and laws |
| can `admin -> all` cross it | no: a reply with a row of another tenant is refused before anything runs | not applicable |
| way out | a listed declassification | another clause |

They compose: access decides at run time who may do what with a row, and tenancy refuses the program in which a row of one tenant could reach another, whatever the access says. Neither stands in for the other: the filter that the `@access` of a state puts before a `fn` is no reason for the tenancy check, since a rule with the same line reads every row ([018](../decisions/018-a-tenant-is-checked-never-filtered.md)).

## Moves: flow `by:`

`@edge(Published -> Archived, via: archive, by: admin)` adds `admin(by)` to what `archive` requires **for that move**. The source state picks the edge. If one rule can make several moves from the same state with different `by`, the edge is not determined at entry and the compiler reports `E-OPEN`. Where the parameters do not say which place moves, or the body may not come to the write, `by` is asked at the write, of the record as it was. Failing an edge's `by` is `Forbidden`, not `NotFound`: the caller already passed the rule's `@access`, so existence is known to them.

## Who the caller is

The language does not say how somebody proves who they are; a server asks the program. In [`libs/http`](../../libs/http/README.md#who-asks) that is a `fn` with `@on(http.bearer())`, `http.cookie(..)` or `http.header(..)`: it is given a key and gives an `Option[Id[User]]`, and `none` is told as nobody. No request can say `by` itself, and an app that takes one and names no such `fn` is refused when it is built.

## Callers that are not people

| Caller | Model |
|---|---|
| agent, API key, service account | a row in `users` with its own `Id[User]`; what it may do for someone is a subject such as `acts_for`. Scopes are data that a subject reads |
| delegation | never implicit. `acts_for(by, row.owner)` in the `@access` of each rule that allows it; a rule that must be done in person says `person(by)` |
| anonymous | an exposed declaration with no `by` needs `@access(true)`, written out. Mixed surfaces take `by: Option[Id[User]]` |
| timer, event, interrupt, flow deadline | **no caller.** The rule has no `by`, needs no `@access`, and cannot be exposed |
| a caller-less rule calling a rule that takes `by` | it passes an `Id[User]` taken from data, and access is checked for that user **at that moment**. Rights revoked since the event was emitted are gone |
| a `task` | `by` is fixed at start and journalled; every rule the task calls checks access again in its own commit, so revocation takes effect between steps |

The audit trail records `by` as it was: the agent's id, not its owner's. An agent's tool list is derived: the exposed declarations whose `@access` can be true for a caller of its kind.

## NotFound, Forbidden and existence

| Situation | Reply |
|---|---|
| `@access` false | `NotFound`, unless the note says `else Forbidden` |
| `Missing` raised anywhere in an exposed rule | the same `NotFound`, same shape |
| edge `by:` false | `Forbidden` |
| row not readable, in a query | absent |

Use `else Forbidden` only where existence is already public to that caller. The compiler adds one report, the **existence oracles**: every guard error and every uniqueness failure whose outcome depends on a row the caller may not read ("email already taken" is the usual one). For `@tenant` data such a dependence is a label error and blocks. For access-only data it is listed for a human to accept, because sometimes it is intended.

## Tests

**A direct call in a test checks `@access`.** `by` is an ordinary argument and access is part of the rule's meaning, so there is nothing to bypass and no "as admin" switch.

| In a test | Behaviour |
|---|---|
| direct call, access false | fails with the note's error |
| direct call, key missing | fails with `Missing`: the collapse into `NotFound` is a projection of exposure, not of the rule |
| call through the trigger (`http.post(...)` in the scenario) | the exposed behaviour, collapse included |
| a caller-less rule | called with no `by` |
| every exposed declaration | a generated property: for any `by` where the predicate is false, the reply is the access error and the state is unchanged |
| `spec-lang view --as access` | a subject-by-declaration matrix, rendered for human approval; a change to it is a diff a person signs |

## What a backend must project

1. Turn its own authentication into `by`; refuse before step 2 if it cannot.
2. Expose nothing without an `@access`. A route, a tool or a client stub exists only for declarations that have one.
3. Evaluate access in the same transaction as the body.
4. Give identical replies, status and shape for `NotFound` from access and from `Missing`.
5. Push row access into the store's query, never filter after paging.
6. Project fields by the caller's visibility on every reply, live update and export.
7. Key every cache and live subscription by what the caller may see, and re-evaluate when a subject's inputs change.
8. Treat the client as untrusted: hiding a button is a courtesy; the server decides.
9. Record `by`, the declaration and the outcome for each exposed call.

Each item is covered by parity tests ([11-backends-and-parity](11-backends-and-parity.md)), so its evidence is reported as transfer: usually `sampled`.

## A worked module

<!-- slg
type Kind = Person | Agent(owner: Id[User]) | Key(owner: Id[User]);
type User(id: Id[User], org: Id[Org], kind: Kind, admin: Bool = false);
state users: Map[Id[User], User];

fn member(by: Id[User]) -> Bool = by in users;
fn admin(by: Id[User]) -> Bool = member(by) and users[by].admin;
fn person(by: Id[User]) -> Bool = member(by) and users[by].kind == Person;
fn acts_for(by: Id[User], u: Id[User]) -> Bool =
  by == u or users[by].kind.is(Agent(u)) or users[by].kind.is(Key(u));
-->
```slg
use web;

type Status = Draft | Published | Archived;

fn shared(by: Id[User], d: Doc) -> Bool = by in d.readers;
fn agent(by: Id[User], d: Doc) -> Bool = acts_for(by, d.owner);

@tenant(org)
@access(owner -> all, agent -> update, shared -> read, admin -> (read, update))
entity Doc(
  org: Id[Org],
  owner: Id[User],
  readers: Set[Id[User]],
  title: Text[1..=200],
  @pii body: Text,
  status: Status = Draft,
);

@edge(Draft -> Published, via: publish)
@edge(Draft -> Archived, via: archive)
@edge(Published -> Archived, via: archive, by: admin)
@edge(Draft -> Archived, after: 365d)
flow DocLife(at: Doc.status);

@uses(Doc[id].write)
@access(Doc[id].org == users[by].org and acts_for(by, Doc[id].owner))
pub rule publish(by: Id[User], id: Id[Doc]) = { Doc[id].status = Published; }

@uses(Doc[id].write)
@access(Doc[id].org == users[by].org and (acts_for(by, Doc[id].owner) or admin(by)))
pub rule archive(by: Id[User], id: Id[Doc]) = { Doc[id].status = Archived; }

@why("handing out access is done in person, never by a key or an agent")
@uses(Doc[id].write, users.read)
@access(Doc[id].org == users[by].org and Doc[id].owner == by and person(by))
@guard(member(to) else NoSuchUser)
pub rule share(by: Id[User], id: Id[Doc], to: Id[User]) = { Doc[id].readers.insert(to); }

@uses(Doc.read, users.read)
@access(member(by))
pub query visible(by: Id[User]) -> List[Doc] =
  Doc.values.filter(it.org == users[by].org and it.status != Archived).sort(it.title);

const ana: Id[User] = Id(1);
const bot: Id[User] = Id(2);
const eve: Id[User] = Id(3);
const d1: Id[Doc] = Id(1);

@given(
  users[ana] -> User(ana, org: Id(1), kind: Person),
  users[bot] -> User(bot, org: Id(1), kind: Agent(ana)),
  users[eve] -> User(eve, org: Id(1), kind: Person),
  Doc[d1] -> Doc(d1, org: Id(1), owner: ana, readers: Set(), title: "Plan", body: "draft"),
)
test who_may = {
  visible(eve) -> [];
  publish(eve, d1) -> fail NotFound;
  share(bot, d1, to: eve) -> fail NotFound;
  publish(bot, d1);
  archive(ana, d1) -> fail Forbidden;
  share(ana, d1, to: eve);
  visible(eve).map(it.title) -> ["Plan"];
}

@why("whoever asks: a page is seen by its owner, its readers and an admin")
@given(who_may)
test only_readers_see(by: Id[User]) = {
  if member(by) {
    assert visible(by).all(it.owner == by or by in it.readers or users[by].admin);
  }
}
```

| Line of the test | Why |
|---|---|
| `visible(eve) -> []` | Eve is a member, so the call is allowed; the row is not readable by her, so it is absent |
| `publish(eve, d1)` fails `NotFound` | Eve does not act for Ana; she learns nothing about `d1` |
| `share(bot, ...)` fails `NotFound` | the agent acts for Ana, but `share` demands a person |
| `publish(bot, d1)` succeeds | delegation, stated in that rule's `@access`; the entity's `agent -> update` lets the write through, and gives the agent no read |
| `archive(ana, d1)` fails `Forbidden` | Ana passes the rule's access; the `Published -> Archived` edge needs `admin` |
| the 365-day edge | no caller, no access; it is a deadline of the flow |

What the author did not write: a route guard, the filter by readers, a policy file, a tool manifest, or a test helper that logs in.

## Evidence

| Claim | Expected |
|---|---|
| no exposed declaration lacks `@access` | `proven` (structural) |
| a denied call changes nothing | `proven`: access runs before the atomic body |
| tenant isolation | `proven` by labels; transfer `sampled` |
| a field never reaches a caller who may not see it | `proven` by labels; transfer `sampled` |
| the predicate is the policy the business wants | tests, laws and the approved access matrix; never more than that |
| a `foreign` subject | `assumed`, or `sampled` with a differential test |

## Limits: threats this does not cover

- **A rule's reads are not filtered.** What it answers from rows, its own `@access` and its body decide; only a `fn` with an `@access` sees the caller's rows alone. `W-LINT-EVERY-ROW` follows the rows from where they are read to the reply, the data of an error and what a rule does outside, and is a warning, no proof: it would rather miss one than tell a false one. It says nothing of a count, a sum or a condition over the rows, of an answer that a row only chooses (`match orders[no].status { Open => "open"; Paid => "paid"; }` tells anybody how the order of somebody else stands), of keys alone, of what goes into another state, an event or a request of a task, nor of a timer or a listener. It takes any condition about the caller and the row for the right one (`it.owner != by`), and anything asked of the caller, but that they are there or own one of the rows, for a role that may read them all, also one that the state does not name. What was asked of one row says nothing of another: a row is known by how its key is made, so `let one = no;` is the same key and `first`, `second` are two. A question that sends nobody away has settled nothing: `match users[by].role { .. }` whose arms all go on, and nothing of what went out before it. Where something in an arm may fail it is taken to send somebody away. Of a single row it is quiet where the same call writes that row on every way that gives it, where the `@access` asks anything of the row (`posts[no].open`), where the key is made of the caller, is stored somewhere or is a `Token`, and in a rule without a `by` that only other modules call: whoever calls that one from outside is told instead.
- **Entity clauses and a rule's own `@access` are and-ed.** Safe by default, but an entity clause has to be wide enough for every hand-written rule, so `admin -> update` also opens derived updates. The other choice, a rule's clause deciding its own writes, is open.
- **Authentication.** Credential theft, weak sessions, token replay, cross-site request forgery and key storage belong to the backend and its framework.
- **The wrong predicate.** A correctly enforced bad policy is still bad. The access matrix makes it reviewable; it does not make it right.
- **Sets of a type with a claim.** Of `fn owners(by: Login) -> Set[Login]`, where `Login` is a `Text where ..`, nobody knows that it gives an answer each time, so `filter(it.owner in owners(by))` is refused although it tells nothing, until the set is asked for before the rows: `let found = owners(by);`.
- **Timing and size channels.** `NotFound` from access and from a missing row may take different time. Counts after filtering can still leak through pagination behaviour under load.
- **Operators.** Anyone with direct access to the store, the logs or the host bypasses everything here.
- **Inference.** A caller allowed to read aggregates may reconstruct rows. Listed existence oracles are accepted by a human, not eliminated.
- **Abuse within rights.** Rate limits, quotas and brute force are policies of a vocabulary, not of `@access`.
- **Stale rights.** Revocation takes effect at the next commit. A reply already sent, a client cache or a live subscription not yet re-evaluated holds old data for a time the backend determines.
- **Delegation chains.** `acts_for` is one hop here. Longer chains are ordinary data, and nothing proves they terminate where intended.
- **Subjects that read state** make the access matrix depend on data; where a subject is not decidable statically, the matrix shows "depends on" rather than yes or no.
