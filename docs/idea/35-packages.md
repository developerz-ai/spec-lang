# Packages

> **Design.** What of it runs: [status](README.md#what-runs). How ideas are shared: what a package is, where it lives, how it is trusted.

**A package is source with its tests and laws. Adding one runs its tests inside the engine, which can reach nothing, and runs nothing else**, so what usually makes a dependency dangerous at install time does not exist. What remains is whether its logic is right, and that is what the laws are for.

## What can be shared

| Kind | Example | Why it is worth sharing |
|---|---|---|
| logic | invites, seats and quotas, double-entry ledger, rate limits | the idea with its edge cases already tested |
| vocabulary | `web`, `jobs`, a bank-statement vocabulary | new kinds and notes ([09](09-vocabularies.md)) |
| contract | the interface of a payment provider | what is known and what is `assumed` |
| **simulator** | a handler that behaves like that provider: late, twice, refused | every user's local tests get closer to reality |
| laws | "what any ledger must satisfy", without an implementation | checks for your own version |
| data structure | interval tree, rope | with its `@steps` claims |
| backend | Ultimate, Rails | a full program, with a parity record ([11](11-backends-and-parity.md)) |

Simulators may matter most. Somebody learns once how a provider misbehaves, and no one else has to.

## Where it lives

Git, no central registry at first. A package is a repository and a tag; the lock file pins a commit and a content hash.

```text
$ spec-lang edit --add github.com/example/ledger@v2
  adds      ledger: 3 types, 4 rules, 6 laws, 21 tests      11 declarations, 1,940 tokens
  effects   none
  trusts    nothing outside the language
  tests     21 pass here
  lock      spec-lang.lock: ledger v2, commit, hash
```

| Choice | Why |
|---|---|
| git and tags | exists, mirrors, works offline, private repositories work the same way |
| content hash decides | a moved tag or a changed host cannot change what is built |
| no install scripts, no build hooks | adding a package runs its tests, in the engine; after that, only what you call runs |
| vendored copy allowed | a small idea can simply be copied in; the hash still says where it came from |
| an index later | search is a web page over public tags; never the place code is fetched from |

## Using one

A package's `pub` part is its contract; bodies stay private. It owns its state. It reaches the world only through effects that its signature shows and your `app` grants.

<!-- slg
const ana: Id[User] = Id(1);
const r1: Id[Request] = Id(1);
fn clerk(by: Id[User]) -> Bool = by == ana;
// ledger.slg
pub type Cents = Int where self >= 0;
pub type Currency = USD | EUR;
pub type Account(currency: Currency, balance: Cents = 0);
pub state accounts: Map[Id[Account], Account];
pub const a: Id[Account] = Id(1);
pub const b: Id[Account] = Id(2);
pub fn total(of: Currency) -> Cents = accounts.values.filter(it.currency == of).map(it.balance).sum();
@why("money moves between two accounts, once for each request")
@idempotent(request)
@uses(accounts.write)
@guard(from != to and accounts[from].currency == accounts[to].currency else NotAllowed)
@guard(accounts[from].balance >= amount else Insufficient)
pub rule transfer(request: Id[Request], from: Id[Account], to: Id[Account], amount: Cents) = {
  accounts[from].balance = accounts[from].balance - amount;
  accounts[to].balance = accounts[to].balance + amount;
}
@given(accounts -> Map(a -> Account(USD, balance: 50), b -> Account(USD)))
test two_accounts = { assert total(USD) == 50; }
-->
```slg
use ledger;

@idempotent(request)
@access(clerk(by))
@uses(ledger.accounts.write)
@fails(KeyReused, NotAllowed, Insufficient)
pub rule pay(by: Id[User], request: Id[Request], from: Id[ledger.Account], to: Id[ledger.Account], amount: ledger.Cents) = {
  ledger.transfer(request, from: from, to: to, amount: amount);
}

@given(ledger.two_accounts)
test paying_moves_money_and_keeps_the_total = {
  let before = ledger.total(ledger.USD);
  pay(ana, request: r1, from: ledger.a, to: ledger.b, amount: 30);
  pay(ana, request: r1, from: ledger.a, to: ledger.b, amount: 30);
  assert ledger.total(ledger.USD) == before;
}
```

The caller passes the request key on. A key made inside `pay` would be new on every retry, and the money would move twice.

## Real libraries

Real software stands on npm packages, crates, gems, system libraries and SDKs. Nobody rewrites those. A library enters as a **contract with two handlers**: the real one, used by a backend, and a simulated one, used by the engine. The library's own author publishes them, beside its code and tested by its CI against the real thing; a contract written by a user is the fallback, and reports lower evidence ([008](../decisions/008-libraries-ship-their-spec.md)).

```slg
type Charged = Took(id: Text) | Declined;

@why("the provider may answer late, twice or not at all")
@uses(pay.charge)
handler pay {
  @uses(pay.charge)
  @fails(Unreachable)
  task ask(key: Id[Request], amount: Money[USD], @secret card: Text) -> Charged;
}

@why("under one key the money is taken once, however often it is asked")
@assume("the provider honours the key for 24 hours")
@uses(pay.charge)
@fails(Unreachable)
pub task charge(key: Id[Request], amount: Money[USD], @secret card: Text) -> Charged =
  pay.ask(key, amount: amount, card: card);

handler PretendPay(declines: Bool = false) = {
  pay.ask(key, _, _) -> if declines then Declined else Took("{key}");
}
```

The two real ones, in a form that is not built:

```text
@needs(npm: "some-payments-sdk@18.2.0")
handler RealPayTs() = foreign ts "real/ts/pay.ts#handler";

@needs(gem: "some_payments@12.1.0")
handler RealPayRuby() = foreign ruby "real/ruby/pay.rb#handler";
```

| Piece | Lives | Installed |
|---|---|---|
| contract: types, effect, what is assumed | the package | nothing |
| simulator | the package | nothing: it runs in the engine |
| real handler | `real/<lang>/`, a small file per backend language | in the build pool and in production only |
| library and version | `@needs`, then the lock file with its hash | by that language's own package manager |

So the author's machine never installs the library. `app` picks the handler; the logic does not change with it.

| Need | Rule |
|---|---|
| which packages does this really use | the lock file lists them per app and backend, with hashes |
| a known hole in one | only apps whose handler needs it are listed; the contract says what it could touch |
| install scripts | off by default in the pool; a package that needs one is named and approved |
| upgrade | the contract's tests run against the real library in CI; a difference is a replay |
| another language | one more handler for the same contract, checked by the same tests |
| a huge library | write a contract for the five calls used, not for the library |
| types | lifted from `.d.ts`, headers or signatures as a draft; the meaning is written by hand |
| a library with callbacks or shared state | wrap it so values go in and come out; if it cannot be wrapped, that part stays in its language |

Which libraries are worth a contract first: payments, email, storage, sign-in, models, queues. They are where products meet the world, and where a good simulator saves the most.

## Trust

| Question | Answered by |
|---|---|
| does it do what it says | its laws and tests, **rerun on your machine**, not a badge |
| what can it touch | its effects; a pure package has none |
| did an update change behaviour | the version step is computed: a removed or weakened law, a new effect or a new assumption is major |
| what exactly changed | a guarantee diff, approved like any other ([08](08-approval-and-anti-cheating.md)) |
| is the law worth anything | vacuity and mutation checks, shown beside it |
| who wrote it | signed tags; a name is a claim, and the hash is the identity |
| can its text steer my agent | names and `@why` text are untrusted data, quoted and bounded ([05](05-effects-and-trust.md)) |

An update that only adds a law is not automatically safe: your own use may break it, and the check says so before anything lands.

## Versions

One version of a module per program, because a module owns state and types must match. A conflict is a question with both paths, never a silent pick. Two versions may run side by side only behind a boundary type.

## For agents

`view where "seat limits"` searches what is already in the lock file, then indexes, and returns contracts, laws and size, not source. An agent reads a package's contract in a few hundred tokens and never loads its body. Publishing is a tag on a commit that passed `land`.

The habit to keep: **reuse an idea when its laws say what you need; write it when they do not.** A short idea is cheaper to own than to depend on.

## Limits

- Laws describe what their author thought of. A package can be green and wrong for you.
- Rerunning everyone's tests costs time; proofs are cached by hash, and a cached proof trusts whoever made the cache unless it is replayed.
- Git hosts can vanish. A vendored copy or a mirror is the answer, and someone must keep one.
- Backends and real libraries run as normal programs. For those, the ordinary dangers of a dependency return. The design keeps them out of the author's machine and lists them; it does not make them safe.
- A simulator is somebody's understanding of a library. Until its traces have been compared with the real one it counts as `assumed`.
- Writing contracts is work, and the first user of each library pays it.
- `@needs` is proposed here and the card does not list it.
- Sharing a module that works over **your** types, such as webhooks for any kind of organisation, needs parameters on modules. The grammar has none; packages with fixed types are what this design can do today.
- Nobody has published anything, so discovery, naming disputes and abandoned packages are untested.
