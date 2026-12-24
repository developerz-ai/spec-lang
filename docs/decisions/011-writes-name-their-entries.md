# 011 Writes name their entries

**Status:** accepted, 2026-12-22. The checker, the engine, the LIR evaluator and every printer that takes the LIR have it; passing `s[k]` to a `mut` parameter and a key made of `Id.fresh()` wait for the forms themselves, which no backend runs yet.

**Decision.** The write effect of a state may name the entries it means, by the key they have:

<!-- slg
type UserId = 1..=9;
type OrgId = 1..=9;
type Seat(org: OrgId, user: UserId);
type Role = Owner | Member;
state seats: Map[Seat, Role];
fn owns(by: UserId, org: OrgId) -> Bool = (seats[Seat(org, user: by)] else Member) == Owner;
-->
```slg
@why("an owner shares the keys before leaving")
@uses(seats[Seat(org, user: user)].write)
@guard(owns(by, org: org) else NotFound)
@guard(Seat(org, user: user) in seats else NotIn)
pub rule promote(by: UserId, org: OrgId, user: UserId) = {
  seats[Seat(org, user: user)] = Owner;
}
```

This rule writes one seat. A line in it that writes another seat is an error, whatever the tests say. `seats.write` keeps its meaning: any entry.

| Question | Answer |
|---|---|
| what a key may be | an expression over the parameters, constants and states, with no effect but reading. It is read in the world before the rule, as a guard is, so `tasks[next_no].write` is the entry the counter names. A task reads it before its first step, and once for a try, however often its body runs again |
| several | several effects: `@uses(accounts[from].write, accounts[to].write)` |
| a part | `tasks[no].title.write` is one field. A name covers what is under it, so `tasks[no].write` covers every field |
| an entry that is new | an id the rule makes: `@uses(bookings[Id.fresh()].write)`, the entry under a name bound to `Id.fresh()` in the body |
| which verbs write an entry | `s[k] = v`, `s[k].f = v`, `s.remove(k)`, `s.insert(k)` of a set, and passing `s[k]` to a `mut` parameter: the entry `k` |
| which write them all | `s = v`, so `s = Map()` too; there is no `clear`. In a list, `xs[i] = v` writes one place, and `push` and `remove` write the list |
| a rule that calls a rule | writes what the called one writes, with the arguments put in for its parameters. Where an argument does not tell the entry, the claim is asked at the call. A rule that calls itself writes the whole state |
| private rules, listeners | inferred, nothing is written. A listener has its own commit and its own note |

What a write is, is decided on the source alone:

| The key of the write | Is | Answer |
|---|---|---|
| is the named one, once every `let` is put in for its name | seen to be allowed | nothing, and nothing is left to check when it runs |
| is made of parameters, constants and states not yet written, and is not a named one; or runs over the state itself (`for k in seats.keys`); or there is no key | seen to be another | `E-EFFECT-UNDECLARED` at the write, with two edits: the named key, or the wider note |
| came from a list, a `var`, a loop over the state's keys behind an `if` that looks at the key, or a state that the rule, or one it called, has written already: in `m[n] = next()` the value comes first | not seen | a claim, asked at the write like the range of a field: `E-CLAIM` with the rule, the entry and the note |
| comes from a list the rule was given, one entry after another: `for k in keys { seats[k] = Owner; }` | without a name in the signature | the rule keeps `seats.write`, and a law says which entries it leaves alone |

**A call asks before it runs**, of every entry that the called rule's note names, so no half of a rule happens before the claim is broken. The caller looks at the note and not at the body: an entry that the called rule may write counts, whether or not it then does.

<!-- slg
type TaskNo = 1..=9;
type Status = Open | Done;
type Task(no: TaskNo, status: Status);
state tasks: Map[TaskNo, Task];
-->
```slg
@why("one task is done")
@uses(tasks[no].write)
pub rule done(no: TaskNo) = { tasks[no].status = Done; }

@why("a box is empty when its last task is done")
@uses(tasks[last].write)
pub rule finish(last: TaskNo) = {
  for t in tasks.values.filter(it.no >= last) { done(t.no); }   // asked here: is `t.no` the task `last`?
}
```

A private rule is seen through: what it writes under its parameters, its caller writes under the arguments. Where its own text does not tell the entry and it has no note, a caller that names entries is refused with `E-EFFECT-UNDECLARED` at that write, and the edit is the note: `@uses(tasks[n].write)` on the private rule, which then asks for itself. No note can say it when no parameter leads to the entry; then the caller has to keep `tasks.write`.

**A note wider than its rule is a warning.** When every write of a rule is seen to go to entries that can be named, `seats.write` lists an effect the rule never has. That is `W-LINT-EFFECT-UNUSED`, and its edit is the narrower note. It is what makes the wide note worth reading: in a program without warnings, `seats.write` says that the parameters do not tell which seats. The narrower note is asked for only where each key is a parameter, a constant, a state, a field of one, or a record made of these; `orders[order + 1].write` is allowed and not asked for, and so is a field.

**Who gains what.**

| Who | Gains |
|---|---|
| the owner of a program | one line to read instead of a body: "`promote` writes the seat of `user` in `org`". A note that gets wider is a new effect in the guarantee diff ([08](../idea/08-approval-and-anti-cheating.md)) and a major version ([35](../idea/35-packages.md)), so nobody widens it in silence to make an error go away |
| the prover ([010](010-built-in-prover.md)) | the frame: every entry that is not named is as it was. A law about every entry is owed for the named ones only, a sum over a state changes by those terms, and a call says what it leaves alone without its body |
| the laws | `others_untouched` of the todo app says by hand that a command touches no other task. The four notes say it, for every trace and not a sample |
| the optimizer ([37](../idea/37-optimizer.md)) | what may be locked, sent or kept in step is one entry and not the state |

**Why.** A write to the wrong entries is silent. The body looks right, the rule has every permission, and a law notices only if somebody thought of it. The parameters nearly always say which entry is meant, so the signature can say it too, and then it is a matter of reading and not of testing. Dafny's [`modifies`](https://dafny.org/latest/DafnyRef/DafnyRef) and SPARK's [`Global` and `Modifies`](https://docs.adacore.com/spark2014-docs/html/ug/en/source/subprogram_contracts.html) are the same idea for objects and variables.

**Evidence.** Counted over the five ports of the corpus and the POCs that write a map: todo-app, platformer, together and sheet, on 2026-12-22.

| Counted | Found |
|---|---|
| rules that write a map themselves | 30 |
| of these, all its writes of a map go to entries that its parameters, or a state it has not written yet, name | 24 |
| the other six | five look for their entries, one replaces the whole map |
| mistakes planted: behind the right write, a loop that writes the same to every entry | 24, in 22 rules |
| noticed by the program's checks | 21 |
| of these, only by a law written for this very mistake | 4, all of the todo app |
| noticed by nobody | 3: `promote` of the seats, `accept` for the members and `resend` of the invites |
| the checker refuses with the narrow note | 24, at the planted line, by the second row above: its key comes from `s.keys`. The same 22 rules without the planted line pass |

**Rejected.** *A law per module, as in the todo app*: that is what notices all four mistakes there, and none of the five ports has one. It is written by hand, far from the rule, and sampled. *Infer the entries and only show them*: a mistake would then be its own description. *A note of its own, `@modifies`*: a second way to say what a rule may write. *Sets of entries* (`tasks[it.box == box].write`): the rules that look for their entries keep the wide note and a law. *Reads as well*: a read changes nothing, and what a narrower read would find was not tried. *Compare the world after the rule with the one before*: it would name no line, and a write of the same value would pass although two rules may meet there.

**Cost accepted.** Every such rule changes its note once, by the edit: 53 in the corpus and the POCs. A note gets longer by 5 characters at the median and 26 at most. A key written in two ways, `Seat(org, user: user)` here and `seat_of(org, user)` there, is not seen to be one, and the answer is to write it one way. Where the key is not seen, every backend owes the claim at the write.

**Revisit when** a real program has more rules with the wide note than with a named entry, or when lists that only grow (`push` and nothing else) turn out to hide a mistake of the same kind.

**Not claimed.** That the named entry is the right one: `accounts[to]` and `accounts[from]` swapped are both named. That a model writes the narrow note when its idea of the rule is wrong; then the wide note stands there and says so. The planted mistakes were made by a script and are of one kind, so their share says nothing about how often a model makes them.
