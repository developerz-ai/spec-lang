//! Laws of the todo app and the corpus, each as the obligation for one rule,
//! with a certificate written by hand: the steps that need an idea are here,
//! the rest is `Proof::finish`.
//!
//! Beside each stands the same obligation with one mistake in it, a guard
//! gone or a constant off by one, and values that refute it. No certificate
//! whatever may be accepted for that one.

use super::Terms;
use super::model::{Model, Val, Var};
use super::proof::Proof;
use spec_lang_proof::{Bank, Cert, ConId, FactId, Op, Problem, Rule, Sort, SortId, TermId};
use std::collections::BTreeMap;

pub struct Law {
    /// Program, law, and the rule it is kept by.
    pub name: &'static str,
    pub problem: Problem,
    pub cert: Cert,
    pub wrong: Problem,
    pub refuted_by: Model,
}

/// An obligation being written.
struct Goal {
    bank: Bank,
    hyps: Vec<TermId>,
}

impl Terms for Goal {
    fn bank(&mut self) -> &mut Bank {
        &mut self.bank
    }
}

/// What is wrong in the twin of an obligation.
enum Slip {
    /// The hypothesis of that number is gone, or is this one instead.
    Hyp(u32, Option<TermId>),
    /// The goal is this one instead.
    Goal(TermId),
}

impl Goal {
    fn new() -> Goal {
        Goal { bank: Bank::new(), hyps: Vec::new() }
    }

    fn assume(&mut self, hyp: TermId) -> FactId {
        self.hyps.push(hyp);
        FactId(self.hyps.len() as u32 - 1)
    }

    fn opaque(&mut self, n: u32) -> SortId {
        self.sort(Sort::Opaque(n))
    }

    fn map(&mut self, key: SortId, value: SortId) -> SortId {
        self.sort(Sort::Map(key, value))
    }

    fn law(
        self,
        name: &'static str,
        goal: TermId,
        slips: &[Slip],
        refuted_by: &[(TermId, Val)],
        prove: impl FnOnce(&mut Proof, FactId),
    ) -> Law {
        let mut wrong = Problem { bank: self.bank.clone(), hyps: self.hyps.clone(), goal };
        for slip in slips {
            match slip {
                // `true` keeps the numbers of the others.
                Slip::Hyp(n, hyp) => wrong.hyps[*n as usize] = hyp.unwrap_or(Bank::TRUE),
                Slip::Goal(goal) => wrong.goal = *goal,
            }
        }
        let vars = refuted_by.iter().map(|(t, value)| (variable(&self.bank, *t), value.clone())).collect();
        let not_goal = FactId(self.hyps.len() as u32);
        let problem = Problem { bank: self.bank, hyps: self.hyps, goal };
        let mut proof = Proof::of(&problem);
        prove(&mut proof, not_goal);
        Law { name, problem, cert: proof.cert(), wrong, refuted_by: Model { vars, seed: 0 } }
    }
}

fn variable(bank: &Bank, t: TermId) -> Var {
    let Op::Var(n, sort) = bank.term(t).unwrap().op else { panic!("no variable") };
    (n, sort)
}

fn int(n: i128) -> Val {
    Val::Int(n)
}

fn data(con: ConId, fields: &[Val]) -> Val {
    Val::Data(con.0, fields.to_vec())
}

fn map(entries: &[(Val, Val)]) -> Val {
    Val::Map(entries.iter().cloned().collect::<BTreeMap<_, _>>())
}

pub fn all() -> Vec<Law> {
    vec![
        numbers_below_next(),
        others_untouched(),
        clear_keeps_every_open_task(),
        refusal_changes_nothing(),
        never_over(),
        always_owned(),
        conserved(),
        history_explains(),
        one_live_task_per_box_claim(),
        one_live_task_per_box_expire(),
        the_lift_stays_between_the_floors(),
        every_pick_leaves_the_shelf(),
        the_history_adds_up_to_the_level(),
        a_day_of_the_week(),
        even_is_not_odd(),
        a_set_keeps_a_member_once(),
        nobody_holds_more_than_the_total(),
        an_entry_is_at_most_the_sum(),
        sums_of_joined_lists_add_up(),
    ]
}

/// The todo app's model. The fields no law reads are opaque.
struct Todo {
    g: Goal,
    /// `Task(no, title, status)`.
    task: ConId,
    open: ConId,
    done: ConId,
    tasks: SortId,
}

fn todo() -> Todo {
    let mut g = Goal::new();
    let title = g.opaque(0);
    let (status, cons) = g.data(&[&[], &[]]);
    let (task, built) = g.data(&[&[Bank::INT, title, status]]);
    let tasks = g.map(Bank::INT, task);
    Todo { g, task: built[0], open: cons[0], done: cons[1], tasks }
}

/// `k` under one binder of keys, `Has(m, k) implies body`.
fn at_every_key(g: &mut Goal, m: TermId, key: SortId, body: TermId) -> TermId {
    let k = g.bound(0, key);
    let has = g.has(m, k);
    let body = g.implies(has, body);
    g.forall(key, body)
}

/// todo `numbers_below_next`, kept by `add`.
fn numbers_below_next() -> Law {
    let Todo { mut g, task, open, tasks, .. } = todo();
    let title = g.opaque(0);
    let (m, next, name) = (g.var(0, tasks), g.var(1, Bank::INT), g.var(2, title));
    let k = g.bound(0, Bank::INT);
    let below = g.less(k, next);
    let law = at_every_key(&mut g, m, Bank::INT, below);
    let before = g.assume(law);
    let open = g.con(open, &[]);
    let added = g.con(task, &[next, name, open]);
    let after = g.store(m, next, added);
    let after_next = g.plus(next, 1);
    let below_after = g.less(k, after_next);
    let goal = at_every_key(&mut g, after, Bank::INT, below_after);
    // The counter does not move.
    let slip = at_every_key(&mut g, after, Bank::INT, below);
    let refuted = [(m, map(&[])), (next, int(1)), (name, Val::Atom(0))];
    g.law("todo numbers_below_next / add", goal, &[Slip::Goal(slip)], &refuted, |p, not_goal| {
        let some = p.apply(Rule::Negate { not: not_goal });
        let (_, k) = p.witness(some);
        p.instance(before, k);
        let has = p.has(after, k);
        p.read(has);
        p.finish();
    })
}

/// todo `others_untouched`, kept by `done`.
fn others_untouched() -> Law {
    let Todo { mut g, task, open, done, tasks } = todo();
    let (m, no, k) = (g.var(0, tasks), g.var(1, Bank::INT), g.var(2, Bank::INT));
    let same = g.eq(no, k);
    let other = g.not(same);
    let other = g.assume(other);
    let there = g.has(m, no);
    g.assume(there);
    let old = g.get(m, no);
    let fields = [g.sel(task, 0, old), g.sel(task, 1, old), g.con(done, &[])];
    let finished = g.con(task, &fields);
    let after = g.store(m, no, finished);
    let Ok(&Sort::Map(_, row)) = g.bank.sort_at(tasks) else { unreachable!() };
    let (_, option) = g.data(&[&[], &[row]]);
    let mut look = |m| {
        let (has, get) = (g.has(m, k), g.get(m, k));
        let (some, none) = (g.con(option[1], &[get]), g.con(option[0], &[]));
        g.ite(has, some, none)
    };
    let (before, now) = (look(m), look(after));
    let goal = g.eq(now, before);
    let one = data(task, &[int(1), Val::Atom(0), data(open, &[])]);
    let refuted = [(m, map(&[(int(1), one)])), (no, int(1)), (k, int(1))];
    g.law("todo others_untouched / done", goal, &[Slip::Hyp(other.0, None)], &refuted, |p, _| {
        let (has, get) = (p.has(after, k), p.get(after, k));
        p.read(has);
        p.read(get);
        p.finish();
    })
}

/// todo `clear_keeps_every_open_task`, by `clear`: a loop that removes, summarised by the keys it leaves.
fn clear_keeps_every_open_task() -> Law {
    let Todo { mut g, task, open, done, tasks } = todo();
    let (m, after) = (g.var(0, tasks), g.var(1, tasks));
    let (open_, done_) = (g.con(open, &[]), g.con(done, &[]));
    // `k` stays: it is there, and no finished task `x` carries it as its number.
    let (k, x) = (g.bound(1, Bank::INT), g.bound(0, Bank::INT));
    let visited = g.get(m, x);
    let (status, no) = (g.sel(task, 2, visited), g.sel(task, 0, visited));
    let parts = [g.has(m, x), g.eq(status, done_), g.eq(k, no)];
    let hit = g.and(&parts);
    let hit = g.exists(Bank::INT, hit);
    let k = g.bound(0, Bank::INT);
    let parts = [g.has(m, k), g.not(hit)];
    let stays = g.and(&parts);
    let there = g.has(after, k);
    let keys = g.eq(there, stays);
    let keys = g.forall(Bank::INT, keys);
    let keys = g.assume(keys);
    let (value, old) = (g.get(after, k), g.get(m, k));
    let kept = g.eq(value, old);
    let values = at_every_key(&mut g, after, Bank::INT, kept);
    let values = g.assume(values);
    let own = g.sel(task, 0, old);
    let own = g.eq(own, k);
    let stored_under_its_number = at_every_key(&mut g, m, Bank::INT, own);
    let numbered = g.assume(stored_under_its_number);
    // All open, and as many as were open.
    let status = g.sel(task, 2, value);
    let is_open = g.eq(status, open_);
    let all_open = at_every_key(&mut g, after, Bank::INT, is_open);
    let Ok(&Sort::Map(_, row)) = g.bank.sort_at(tasks) else { unreachable!() };
    let v = g.bound(0, row);
    let status = g.sel(task, 2, v);
    let is_open = g.eq(status, open_);
    let (one, count) = (g.int(1), g.one_if(is_open));
    let (size, opens) = (g.agg(after, one), g.agg(m, count));
    let same = g.eq(size, opens);
    let goal = g.and(&[all_open, same]);
    // Stored under 1 with the number 2, a finished task survives.
    let odd = data(task, &[int(2), Val::Atom(0), data(done, &[])]);
    let odd = map(&[(int(1), odd)]);
    let refuted = [(m, odd.clone()), (after, odd)];
    g.law("todo clear_keeps_every_open_task / clear", goal, &[Slip::Hyp(numbered.0, None)], &refuted, |p, not_goal| {
        // At any key: either a finished task carries it, and then it is that task's key, or none does.
        let at = |p: &mut Proof, k: TermId| {
            let stays = p.instance(keys, k);
            p.instance(values, k);
            p.instance(numbered, k);
            let stays = p.branch.bank.term(p.term(stays)).unwrap().args[1];
            let not_hit = p.branch.bank.term(stays).unwrap().args[1];
            p.cut(not_hit, |p, case| {
                let opened = p.apply(Rule::Negate { not: case });
                if p.term(case) == not_hit {
                    p.instance(opened, k);
                } else {
                    let (_, x) = p.witness(opened);
                    p.instance(numbered, x);
                }
                let old = p.get(m, k);
                let status = p.sel(task, 2, old);
                p.apply(Rule::Exhaust { of: status });
                p.finish();
            });
        };
        let either = p.apply(Rule::Negate { not: not_goal });
        p.split(either, |p, not| {
            let opened = p.apply(Rule::Negate { not });
            if matches!(p.branch.bank.term(p.term(opened)).unwrap().op, Op::Exists(_)) {
                let (_, k) = p.witness(opened);
                return at(p, k);
            }
            p.split(opened, |p, _| {
                for (left, right) in [(size, opens), (opens, size)] {
                    let fresh = p.fresh();
                    p.apply(Rule::SumLe { left, right, fresh });
                }
                let (first, second) = (p.last(2), p.last(1));
                p.split(first, |p, case| match p.weighed_at(case) {
                    Some(k) => at(p, k),
                    None => p.split(second, |p, case| match p.weighed_at(case) {
                        Some(k) => at(p, k),
                        None => p.finish(),
                    }),
                });
            });
        });
    })
}

/// todo, f23, f24, f25, f26, f30: a refused call changes nothing. It is how a step is made.
fn refusal_changes_nothing() -> Law {
    let mut g = Goal::new();
    let world = g.opaque(0);
    let (_, reply) = g.data(&[&[world], &[world]]);
    let [ok_of, err_of] = reply[..] else { unreachable!() };
    let (before, written, after) = (g.var(0, world), g.var(1, world), g.var(2, world));
    let (ok, value, error) = (g.var(3, Bank::BOOL), g.var(4, world), g.var(5, world));
    let state = g.ite(ok, written, before);
    let state = g.eq(after, state);
    g.assume(state);
    let (good, bad) = (g.con(ok_of, &[value]), g.con(err_of, &[error]));
    let reply = g.ite(ok, good, bad);
    let refused = g.t(Op::Is(err_of), &[reply]);
    let refused = g.assume(refused);
    let goal = g.eq(after, before);
    let atom = Val::Atom;
    let refuted = [
        (before, atom(0)),
        (written, atom(1)),
        (after, atom(1)),
        (ok, Val::Bool(true)),
        (value, atom(0)),
        (error, atom(0)),
    ];
    g.law("todo refusal_changes_nothing", goal, &[Slip::Hyp(refused.0, None)], &refuted, |p, _| p.finish())
}

/// p01: organisations with a limit, and seats that are owners or members.
struct Seats {
    g: Goal,
    seat: ConId,
    owner: ConId,
    member: ConId,
    seat_sort: SortId,
    role: SortId,
    seats: SortId,
}

fn seats() -> Seats {
    let mut g = Goal::new();
    let (seat_sort, seat) = g.data(&[&[Bank::INT, Bank::INT]]);
    let (role, roles) = g.data(&[&[], &[]]);
    let seats = g.map(seat_sort, role);
    Seats { g, seat: seat[0], owner: roles[0], member: roles[1], seat_sort, role, seats }
}

/// p01 `never_over`, kept by `add`.
fn never_over() -> Law {
    let Seats { mut g, seat, member, seat_sort, seats, .. } = seats();
    let (org_sort, org_con) = g.data(&[&[Bank::INT]]);
    let limit = org_con[0];
    let orgs = g.map(Bank::INT, org_sort);
    let (held, orgs) = (g.var(0, seats), g.var(1, orgs));
    let (org, user, o) = (g.var(2, Bank::INT), g.var(3, Bank::INT), g.var(4, Bank::INT));
    let taken = |g: &mut Goal, held, org| {
        let k = g.bound(1, seat_sort);
        let of = g.sel(seat, 0, k);
        let mine = g.eq(of, org);
        let count = g.one_if(mine);
        g.agg(held, count)
    };
    let limit_of = |g: &mut Goal, org| {
        let row = g.get(orgs, org);
        g.sel(limit, 0, row)
    };
    let law = |g: &mut Goal, held| {
        let (has, taken, limit) = (g.has(orgs, o), taken(g, held, o), limit_of(g, o));
        let within = g.le(taken, limit);
        g.implies(has, within)
    };
    let before = law(&mut g, held);
    g.assume(before);
    let new = g.con(seat, &[org, user]);
    let there = g.has(held, new);
    let absent = g.not(there);
    g.assume(absent);
    let (count, most) = (taken(&mut g, held, org), limit_of(&mut g, org));
    let room = g.less(count, most);
    let off_by_one = g.le(count, most);
    let room = g.assume(room);
    let role = g.con(member, &[]);
    let after = g.store(held, new, role);
    let goal = law(&mut g, after);
    let (mine, now) = (taken(&mut g, held, o), taken(&mut g, after, o));
    let one = map(&[(int(1), data(limit, &[int(0)]))]);
    let refuted = [(held, map(&[])), (orgs, one), (org, int(1)), (user, int(0)), (o, int(1))];
    g.law("p01 never_over / add", goal, &[Slip::Hyp(room.0, Some(off_by_one))], &refuted, |p, _| {
        p.read(now);
        // The count for `o` and the count for `org` are one count when the two are equal.
        let fresh = p.fresh();
        p.apply(Rule::SumLe { left: mine, right: count, fresh });
        p.finish();
    })
}

/// p01 `always_owned`, kept by `remove`: more than one owner, so another one.
fn always_owned() -> Law {
    let Seats { mut g, seat, owner, member, seat_sort, role, seats } = seats();
    let held = g.var(0, seats);
    let (org, user, o) = (g.var(1, Bank::INT), g.var(2, Bank::INT), g.var(3, Bank::INT));
    let (owner_, member_) = (g.con(owner, &[]), g.con(member, &[]));
    let owned = |g: &mut Goal, held| {
        let k = g.bound(0, seat_sort);
        let (of, is) = (g.sel(seat, 0, k), g.get(held, k));
        let parts = [g.has(held, k), g.eq(of, o), g.eq(is, owner_)];
        let all = g.and(&parts);
        g.exists(seat_sort, all)
    };
    let before = owned(&mut g, held);
    let before = g.assume(before);
    let gone = g.con(seat, &[org, user]);
    let there = g.has(held, gone);
    g.assume(there);
    let (k, v) = (g.bound(1, seat_sort), g.bound(0, role));
    let of = g.sel(seat, 0, k);
    let parts = [g.eq(of, org), g.eq(v, owner_)];
    let mine = g.and(&parts);
    let count = g.one_if(mine);
    let owners = g.agg(held, count);
    let was = g.get(held, gone);
    let (two, one) = (g.int(2), g.int(1));
    let only_member = g.eq(was, member_);
    let (several, off_by_one) = (g.le(two, owners), g.le(one, owners));
    let guard = g.or(&[only_member, several]);
    let slip = g.or(&[only_member, off_by_one]);
    let guard = g.assume(guard);
    let after = g.remove(held, gone);
    let goal = owned(&mut g, after);
    let alone = map(&[(data(seat, &[int(0), int(0)]), data(owner, &[]))]);
    let refuted = [(held, alone), (org, int(0)), (user, int(0)), (o, int(0))];
    g.law("p01 always_owned / remove", goal, &[Slip::Hyp(guard.0, Some(slip))], &refuted, |p, not_goal| {
        let none = p.apply(Rule::Negate { not: not_goal });
        let (_, k) = p.witness(before);
        p.instance(none, k);
        let (has, get) = (p.has(after, k), p.get(after, k));
        p.read(has);
        p.read(get);
        let left = p.agg(after, count);
        p.read(left);
        let empty = p.empty(seats);
        let right = p.agg(empty, count);
        p.read(right);
        let fresh = p.fresh();
        p.apply(Rule::SumLe { left, right, fresh });
        let other = p.var(fresh, seat_sort);
        let nothing = p.has(empty, other);
        p.read(nothing);
        p.instance(none, other);
        p.finish();
    })
}

/// p02: accounts with a balance, moved by `transfer`.
struct Bankbook {
    g: Goal,
    account: ConId,
    accounts: TermId,
    from: TermId,
    to: TermId,
    amount: TermId,
    /// The hypothesis `from != to`.
    differ: FactId,
    /// The accounts after the first write, and after the second.
    halfway: TermId,
    after: TermId,
    /// After the second write, with the balance of `to` read before the first.
    stale: TermId,
}

fn bankbook() -> Bankbook {
    let mut g = Goal::new();
    let (row, account) = g.data(&[&[Bank::INT]]);
    let account = account[0];
    let sort = g.map(Bank::INT, row);
    let accounts = g.var(0, sort);
    let (from, to, amount) = (g.var(1, Bank::INT), g.var(2, Bank::INT), g.var(3, Bank::INT));
    for who in [from, to] {
        let there = g.has(accounts, who);
        g.assume(there);
    }
    let same = g.eq(from, to);
    let differ = g.not(same);
    let differ = g.assume(differ);
    let paid = |g: &mut Goal, m, who, by| {
        let row = g.get(m, who);
        let balance = g.sel(account, 0, row);
        let balance = g.add(balance, by);
        g.con(account, &[balance])
    };
    let less = g.t(Op::Scale(-1), &[amount]);
    let row = paid(&mut g, accounts, from, less);
    let halfway = g.store(accounts, from, row);
    let row = paid(&mut g, halfway, to, amount);
    let after = g.store(halfway, to, row);
    let row = paid(&mut g, accounts, to, amount);
    let stale = g.store(halfway, to, row);
    Bankbook { g, account, accounts, from, to, amount, differ, halfway, after, stale }
}

/// p02 `conserved` (and f25 `transfers_conserve_money`), kept by `transfer`.
fn conserved() -> Law {
    let Bankbook { mut g, account, accounts, from, to, amount, differ, halfway, after, stale } = bankbook();
    let Ok(&Sort::Map(_, row)) = g.bank.sort_at(g.bank.sort_of(accounts).unwrap()) else { unreachable!() };
    let v = g.bound(0, row);
    let balance = g.sel(account, 0, v);
    let (first, middle, last) = (g.agg(accounts, balance), g.agg(halfway, balance), g.agg(after, balance));
    let goal = g.eq(first, last);
    let last_stale = g.agg(stale, balance);
    let slip = g.eq(first, last_stale);
    let one = map(&[(int(1), data(account, &[int(5)]))]);
    let refuted = [(accounts, one), (from, int(1)), (to, int(1)), (amount, int(1))];
    let slips = [Slip::Goal(slip), Slip::Hyp(differ.0, None)];
    g.law("p02 conserved / transfer", goal, &slips, &refuted, |p, _| {
        p.read(last);
        p.read(middle);
        let (has, get) = (p.has(halfway, to), p.get(halfway, to));
        p.read(has);
        p.read(get);
        p.finish();
    })
}

/// p02 `history_explains`, kept by `transfer`.
fn history_explains() -> Law {
    let Bankbook { mut g, account, accounts, from, to, amount, differ, halfway, after, stale } = bankbook();
    let (entry_sort, entry) = g.data(&[&[Bank::INT, Bank::INT, Bank::INT]]);
    let entry = entry[0];
    let entries = g.sort(Sort::Seq(entry_sort));
    let balances = g.map(Bank::INT, Bank::INT);
    let (history, opening) = (g.var(4, entries), g.var(5, balances));
    let sum = |g: &mut Goal, history, x: TermId, side| {
        let e = g.bound(0, entry_sort);
        let (end, amount) = (g.sel(entry, side, e), g.sel(entry, 2, e));
        let (mine, zero) = (g.eq(end, x), g.int(0));
        let weight = g.ite(mine, amount, zero);
        g.agg(history, weight)
    };
    let law = |g: &mut Goal, accounts, history| {
        let x = g.bound(0, Bank::INT);
        let inside = g.bound(1, Bank::INT); // `x`, seen from under the sum's element
        let row = g.get(accounts, x);
        let balance = g.sel(account, 0, row);
        let (came, went) = (sum(g, history, inside, 1), sum(g, history, inside, 0));
        let moved = g.minus(came, went);
        let start = g.get(opening, x);
        let expected = g.add(start, moved);
        let same = g.eq(balance, expected);
        let opened = g.has(opening, x);
        let body = g.implies(opened, same);
        at_every_key(g, accounts, Bank::INT, body)
    };
    let before = law(&mut g, accounts, history);
    let before = g.assume(before);
    let moved = g.con(entry, &[from, to, amount]);
    let longer = g.t(Op::Push, &[history, moved]);
    let goal = law(&mut g, after, longer);
    let slip = law(&mut g, stale, longer);
    let one = map(&[(int(1), data(account, &[int(1)]))]);
    let refuted = [
        (accounts, one),
        (from, int(1)),
        (to, int(1)),
        (amount, int(1)),
        (history, Val::Seq(Vec::new())),
        (opening, map(&[(int(1), int(1))])),
    ];
    let slips = [Slip::Goal(slip), Slip::Hyp(differ.0, None)];
    g.law("p02 history_explains / transfer", goal, &slips, &refuted, |p, not_goal| {
        let some = p.apply(Rule::Negate { not: not_goal });
        let (_, x) = p.witness(some);
        p.instance(before, x);
        let sums: Vec<TermId> = subsums(p, longer);
        assert_eq!(sums.len(), 2);
        for sum in sums {
            p.read(sum);
        }
        for m in [after, halfway] {
            let (has, get) = (p.has(m, x), p.get(m, x));
            p.read(has);
            p.read(get);
        }
        let get = p.get(halfway, to);
        p.read(get);
        p.finish();
    })
}

/// The sums over a collection in the facts.
fn subsums(p: &Proof, over: TermId) -> Vec<TermId> {
    let bank = &p.branch.bank;
    let all = super::proof::subterms(bank, p.branch.facts());
    let is_sum = |t: &TermId| bank.term(*t).is_ok_and(|t| t.op == Op::Agg && t.args[0] == over);
    all.into_iter().filter(is_sum).collect()
}

/// p04: tasks that run in a box under a lease.
struct Boxes {
    g: Goal,
    /// `Queued`, `Running(box, until)`, `Done`, `Failed`.
    life: Vec<ConId>,
    /// `Task(life, tries)`.
    task: ConId,
    row: SortId,
    sort: SortId,
    tasks: TermId,
    time: TermId,
    before: FactId,
}

/// The law: for each box, at most one task runs in it.
fn one_per_box(g: &mut Goal, tasks: TermId, row: SortId, task: ConId, running: ConId) -> TermId {
    let (b, v) = (g.bound(0, Bank::INT), g.bound(0, row));
    let (one, three) = (g.int(1), g.int(3));
    let inside = [g.le(one, b), g.le(b, three)];
    let inside = g.and(&inside);
    let from_under = g.bound(2, Bank::INT); // `b`, seen from under a key and a value
    let runs = runs_in(g, v, from_under, task, running);
    let count = g.one_if(runs);
    let count = g.agg(tasks, count);
    let most = g.le(count, one);
    let body = g.implies(inside, most);
    g.forall(Bank::INT, body)
}

fn runs_in(g: &mut Goal, row: TermId, at: TermId, task: ConId, running: ConId) -> TermId {
    let life = g.sel(task, 0, row);
    let own = g.sel(running, 0, life);
    let parts = [g.t(Op::Is(running), &[life]), g.eq(own, at)];
    g.and(&parts)
}

fn boxes() -> Boxes {
    let mut g = Goal::new();
    let (life_sort, life) = g.data(&[&[], &[Bank::INT, Bank::INT], &[], &[]]);
    let (row, task) = g.data(&[&[life_sort, Bank::INT]]);
    let sort = g.map(Bank::INT, row);
    let (tasks, time) = (g.var(0, sort), g.var(1, Bank::INT));
    let law = one_per_box(&mut g, tasks, row, task[0], life[1]);
    let before = g.assume(law);
    Boxes { g, life, task: task[0], row, sort, tasks, time, before }
}

/// p04 `one_live_task_per_box`, kept by `claim`.
fn one_live_task_per_box_claim() -> Law {
    let Boxes { mut g, life, task, row, sort, tasks, time, before } = boxes();
    let (id, at) = (g.var(2, Bank::INT), g.var(3, Bank::INT));
    let there = g.has(tasks, id);
    g.assume(there);
    let old = g.get(tasks, id);
    let (state, queued) = (g.sel(task, 0, old), g.con(life[0], &[]));
    let waiting = g.eq(state, queued);
    g.assume(waiting);
    let k = g.bound(0, Bank::INT);
    let value = g.get(tasks, k);
    let parts = [g.has(tasks, k), runs_in(&mut g, value, at, task, life[1])];
    let busy = g.and(&parts);
    let busy = g.exists(Bank::INT, busy);
    let free = g.not(busy);
    let free = g.assume(free);
    let until = g.plus(time, 300);
    let tries = g.sel(task, 1, old);
    let running = [g.con(life[1], &[at, until]), g.plus(tries, 1)];
    let running = g.con(task, &running);
    let after = g.store(tasks, id, running);
    let goal = one_per_box(&mut g, after, row, task, life[1]);
    let held = data(task, &[data(life[1], &[int(1), int(0)]), int(0)]);
    let idle = data(task, &[data(life[0], &[]), int(0)]);
    let two = map(&[(int(0), held), (int(1), idle)]);
    let refuted = [(tasks, two), (time, int(0)), (id, int(1)), (at, int(1))];
    g.law("p04 one_live_task_per_box / claim", goal, &[Slip::Hyp(free.0, None)], &refuted, |p, not_goal| {
        let some = p.apply(Rule::Negate { not: not_goal });
        let (_, b) = p.witness(some);
        p.instance(before, b);
        let now = subsums(p, after)[0];
        p.read(now);
        // If it is this box, the count was 0: it is no more than that of no tasks, or some task runs there.
        let was = subsums(p, tasks)[0];
        let weight = p.branch.bank.term(was).unwrap().args[1];
        let empty = p.empty(sort);
        let nothing = p.agg(empty, weight);
        p.read(nothing);
        let fresh = p.fresh();
        p.apply(Rule::SumLe { left: was, right: nothing, fresh });
        let k = p.var(fresh, Bank::INT);
        let has = p.has(empty, k);
        p.read(has);
        let none = p.apply(Rule::Negate { not: free });
        p.instance(none, k);
        p.finish();
    })
}

/// p04 `one_live_task_per_box`, kept by `expire`: a loop that writes each key once.
fn one_live_task_per_box_expire() -> Law {
    let Boxes { mut g, life, task, row, sort, tasks, time, before } = boxes();
    let after = g.var(2, sort);
    let k = g.bound(0, Bank::INT);
    let (has, had) = (g.has(after, k), g.has(tasks, k));
    let same = g.eq(has, had);
    let keys = g.forall(Bank::INT, same);
    let keys = g.assume(keys);
    let (value, old) = (g.get(after, k), g.get(tasks, k));
    let (state, tries) = (g.sel(task, 0, old), g.sel(task, 1, old));
    let until = g.sel(life[1], 1, state);
    let parts = [g.t(Op::Is(life[1]), &[state]), g.le(until, time)];
    let overdue = g.and(&parts);
    let three = g.int(3);
    let again = g.less(tries, three);
    let (queued, failed) = (g.con(life[0], &[]), g.con(life[3], &[]));
    let next = g.ite(again, queued, failed);
    let written = |g: &mut Goal, next| {
        let row = g.con(task, &[next, tries]);
        let new = g.ite(overdue, row, old);
        let new = g.eq(value, new);
        at_every_key(g, tasks, Bank::INT, new)
    };
    let values = written(&mut g, next);
    let one = g.int(1);
    let restarted = g.con(life[1], &[one, time]);
    let slip = written(&mut g, restarted);
    let values = g.assume(values);
    let goal = one_per_box(&mut g, after, row, task, life[1]);
    let runs = |at: i128| data(task, &[data(life[1], &[int(at), int(0)]), int(0)]);
    let refuted = [
        (tasks, map(&[(int(0), runs(1)), (int(1), runs(2))])),
        (time, int(0)),
        (after, map(&[(int(0), runs(1)), (int(1), runs(1))])),
    ];
    let slips = [Slip::Hyp(values.0, Some(slip))];
    g.law("p04 one_live_task_per_box / expire", goal, &slips, &refuted, |p, not_goal| {
        let some = p.apply(Rule::Negate { not: not_goal });
        let (_, b) = p.witness(some);
        p.instance(before, b);
        let (left, right) = (subsums(p, after)[0], subsums(p, tasks)[0]);
        let fresh = p.fresh();
        p.apply(Rule::SumLe { left, right, fresh });
        let k = p.var(fresh, Bank::INT);
        p.instance(keys, k);
        p.instance(values, k);
        p.finish();
    })
}

/// p05: the claim `Floor` on what `step` writes. Calls are not empty, so one is ahead or behind.
fn the_lift_stays_between_the_floors() -> Law {
    let mut g = Goal::new();
    let (unit, member) = g.data(&[&[]]);
    let (way_sort, ways) = g.data(&[&[], &[]]);
    let floors = g.map(Bank::INT, unit);
    let (calls, at, way) = (g.var(0, floors), g.var(1, Bank::INT), g.var(2, way_sort));
    let (one, five) = (g.int(1), g.int(5));
    let floor = |g: &mut Goal, f| {
        let parts = [g.le(one, f), g.le(f, five)];
        g.and(&parts)
    };
    let here = floor(&mut g, at);
    g.assume(here);
    let f = g.bound(0, Bank::INT);
    let claim = floor(&mut g, f);
    let claims = at_every_key(&mut g, calls, Bank::INT, claim);
    let claims = g.assume(claims);
    let answered = g.has(calls, at);
    let elsewhere = g.not(answered);
    let elsewhere = g.assume(elsewhere);
    let size = g.agg(calls, one);
    let zero = g.int(0);
    let none = g.eq(size, zero);
    let some = g.not(none);
    g.assume(some);
    let called = g.has(calls, f);
    let (higher, lower) = (g.less(at, f), g.less(f, at));
    let mut any = |beyond| {
        let both = g.and(&[called, beyond]);
        g.exists(Bank::INT, both)
    };
    let (above, below) = (any(higher), any(lower));
    let (up, down) = (g.con(ways[0], &[]), g.con(ways[1], &[]));
    let is_up = g.eq(way, up);
    let ahead = g.ite(is_up, above, below);
    let turned = g.ite(is_up, down, up);
    let next = g.ite(ahead, way, turned);
    let goes_up = g.eq(next, up);
    let back = g.int(-1);
    let by = g.ite(goes_up, one, back);
    let to = g.add(at, by);
    let goal = floor(&mut g, to);
    let refuted = [(calls, map(&[(int(1), data(member[0], &[]))])), (at, int(1)), (way, data(ways[0], &[]))];
    g.law("p05 Floor / step", goal, &[Slip::Hyp(elsewhere.0, None)], &refuted, |p, _| {
        // More than nothing: the count weighs more than an empty one somewhere, so there is a member.
        let empty = p.empty(floors);
        let nothing = p.agg(empty, one);
        p.read(nothing);
        let k = p.fresh();
        let either = p.apply(Rule::SumLe { left: size, right: nothing, fresh: k });
        let k = p.var(k, Bank::INT);
        p.split(either, |p, case| {
            if p.weighed_at(case).is_none() {
                // At most nothing, and no less than nothing either.
                let fresh = p.fresh();
                p.apply(Rule::SumLe { left: nothing, right: size, fresh });
                let k = p.var(fresh, Bank::INT);
                let has = p.has(empty, k);
                p.read(has);
                return p.finish();
            }
            let has = p.has(empty, k);
            p.read(has);
            p.instance(claims, k);
            // It is above, below or here, and nobody called from here.
            let here = p.eq(k, at);
            p.cut(here, |p, _| {
                p.cut(above, |p, case| {
                    p.member_or_none(case, above, claims, k);
                    p.cut(below, |p, case| {
                        p.member_or_none(case, below, claims, k);
                        p.apply(Rule::Exhaust { of: way });
                        p.finish();
                    });
                });
            });
        });
    })
}

/// f24 `every_pick_leaves_the_shelf`: one round of the loop in `ship` keeps the difference.
fn every_pick_leaves_the_shelf() -> Law {
    let mut g = Goal::new();
    let text = g.opaque(0);
    let shelf = g.map(text, Bank::INT);
    let parcels = g.sort(Sort::Seq(text));
    let (stock, first_stock) = (g.var(0, shelf), g.var(1, shelf));
    let (shipped, first_shipped) = (g.var(2, parcels), g.var(3, parcels));
    let item = g.var(4, text);
    let (value, one) = (g.bound(0, Bank::INT), g.int(1));
    let law = |g: &mut Goal, stock, shipped| {
        let sizes = [g.agg(shipped, one), g.agg(first_shipped, one)];
        let sums = [g.agg(first_stock, value), g.agg(stock, value)];
        let (sent, left) = (g.minus(sizes[0], sizes[1]), g.minus(sums[0], sums[1]));
        g.eq(sent, left)
    };
    let before = law(&mut g, stock, shipped);
    g.assume(before);
    let there = g.has(stock, item);
    let there = g.assume(there);
    let have = g.get(stock, item);
    let fewer = g.plus(have, -1);
    let picked = g.store(stock, item, fewer);
    let longer = g.t(Op::Push, &[shipped, item]);
    let goal = law(&mut g, picked, longer);
    let none = Val::Seq(Vec::new());
    let refuted = [
        (stock, map(&[])),
        (first_stock, map(&[])),
        (shipped, none.clone()),
        (first_shipped, none),
        (item, Val::Atom(0)),
    ];
    g.law("f24 every_pick_leaves_the_shelf / ship", goal, &[Slip::Hyp(there.0, None)], &refuted, |p, _| {
        for sum in subsums(p, picked).into_iter().chain(subsums(p, longer)) {
            p.read(sum);
        }
        p.finish();
    })
}

/// f30 `the_history_adds_up_to_the_level`, kept by `drain`.
fn the_history_adds_up_to_the_level() -> Law {
    let mut g = Goal::new();
    let moves = g.sort(Sort::Seq(Bank::INT));
    let (history, level) = (g.var(0, moves), g.var(1, Bank::INT));
    let (count, n) = (g.var(2, Bank::INT), g.var(3, Bank::INT));
    let (value, one) = (g.bound(0, Bank::INT), g.int(1));
    let law = |g: &mut Goal, history, level, count| {
        let (sum, size) = (g.agg(history, value), g.agg(history, one));
        let parts = [g.eq(sum, level), g.eq(size, count)];
        g.and(&parts)
    };
    let before = law(&mut g, history, level, count);
    g.assume(before);
    let enough = g.le(n, level);
    g.assume(enough);
    let out = g.t(Op::Scale(-1), &[n]);
    let (after_level, after_count) = (g.add(level, out), g.plus(count, 1));
    let longer = g.t(Op::Push, &[history, out]);
    let goal = law(&mut g, longer, after_level, after_count);
    let wrong = g.t(Op::Push, &[history, n]);
    let slip = law(&mut g, wrong, after_level, after_count);
    let refuted = [(history, Val::Seq(vec![int(1)])), (level, int(1)), (count, int(1)), (n, int(1))];
    g.law("f30 the_history_adds_up_to_the_level / drain", goal, &[Slip::Goal(slip)], &refuted, |p, _| {
        for sum in subsums(p, longer) {
            p.read(sum);
        }
        p.finish();
    })
}

/// f05 `weekday`: the result type `0..=6` of `(day + shift) mod 7`.
fn a_day_of_the_week() -> Law {
    let mut g = Goal::new();
    let (day, shift) = (g.var(0, Bank::INT), g.var(1, Bank::INT));
    let sum = g.add(day, shift);
    let rest = g.t(Op::Mod(7), &[sum]);
    let (zero, five, six) = (g.int(0), g.int(5), g.int(6));
    let (least, most, less) = (g.le(zero, rest), g.le(rest, six), g.le(rest, five));
    let (goal, slip) = (g.and(&[least, most]), g.and(&[least, less]));
    g.law("f05 weekday", goal, &[Slip::Goal(slip)], &[(day, int(6)), (shift, int(0))], |p, _| {
        let fresh = p.fresh();
        p.apply(Rule::Modulo { of: rest, fresh });
        p.finish();
    })
}

/// No integer doubled is an integer doubled and one: a contradiction only whole numbers have.
fn even_is_not_odd() -> Law {
    let mut g = Goal::new();
    let (x, y) = (g.var(0, Bank::INT), g.var(1, Bank::INT));
    let (even, odd) = (g.t(Op::Scale(2), &[x]), g.t(Op::Scale(2), &[y]));
    let slip = g.eq(even, odd);
    let odd = g.plus(odd, 1);
    let same = g.eq(even, odd);
    let same = g.assume(same);
    let (most, less) = (g.le(x, y), g.less(y, x));
    let slips = [Slip::Hyp(same.0, Some(slip))];
    g.law("2x is not 2y + 1", Bank::FALSE, &slips, &[(x, int(0)), (y, int(0))], |p, _| {
        p.apply(Rule::Linear { uses: vec![(same, 1)], by: 2, gives: most });
        p.apply(Rule::Linear { uses: vec![(same, -1)], by: 2, gives: less });
        p.finish();
    })
}

/// `calls.insert(f)` of a member is no change: a set is a map to the one value of a sort.
fn a_set_keeps_a_member_once() -> Law {
    let mut g = Goal::new();
    let floor = g.opaque(0);
    let (unit, member) = g.data(&[&[]]);
    let floors = g.map(floor, unit);
    let (calls, f) = (g.var(0, floors), g.var(1, floor));
    let there = g.has(calls, f);
    let there = g.assume(there);
    let member = g.con(member[0], &[]);
    let after = g.store(calls, f, member);
    let goal = g.eq(after, calls);
    let refuted = [(calls, map(&[])), (f, Val::Atom(0))];
    g.law("a set keeps a member once", goal, &[Slip::Hyp(there.0, None)], &refuted, |p, _| {
        let fresh = p.fresh();
        p.apply(Rule::Differ { left: after, right: calls, fresh });
        let k = p.var(fresh, floor);
        let (has, get) = (p.has(after, k), p.get(after, k));
        p.read(has);
        p.read(get);
        let old = p.get(calls, k);
        p.apply(Rule::Exhaust { of: old });
        p.finish();
    })
}

/// With no balance below 0, one balance is at most the total.
fn nobody_holds_more_than_the_total() -> Law {
    let mut g = Goal::new();
    let who = g.opaque(0);
    let balances = g.map(who, Bank::INT);
    let (held, x) = (g.var(0, balances), g.var(1, who));
    let (k, zero) = (g.bound(0, who), g.int(0));
    let value = g.get(held, k);
    let positive = g.le(zero, value);
    let law = at_every_key(&mut g, held, who, positive);
    let law = g.assume(law);
    let there = g.has(held, x);
    g.assume(there);
    let v = g.bound(0, Bank::INT);
    let (mine, total) = (g.get(held, x), g.agg(held, v));
    let goal = g.le(mine, total);
    let two = map(&[(Val::Atom(0), int(2)), (Val::Atom(1), int(-1))]);
    let refuted = [(held, two), (x, Val::Atom(0))];
    g.law("f25 a balance is at most the total", goal, &[Slip::Hyp(law.0, None)], &refuted, |p, _| {
        let fresh = p.fresh();
        p.apply(Rule::SumMember { sum: total, member: x, fresh });
        let k = p.var(fresh, who);
        p.instance(law, k);
        p.finish();
    })
}

/// The same over a list, whose elements may repeat.
fn an_entry_is_at_most_the_sum() -> Law {
    let mut g = Goal::new();
    let ints = g.sort(Sort::Seq(Bank::INT));
    let (list, x) = (g.var(0, ints), g.var(1, Bank::INT));
    let (e, zero) = (g.bound(0, Bank::INT), g.int(0));
    let (inside, positive) = (g.has(list, e), g.le(zero, e));
    let law = g.implies(inside, positive);
    let law = g.forall(Bank::INT, law);
    let law = g.assume(law);
    let there = g.has(list, x);
    g.assume(there);
    let sum = g.agg(list, e);
    let goal = g.le(x, sum);
    let refuted = [(list, Val::Seq(vec![int(2), int(-1)])), (x, int(2))];
    g.law("an entry is at most the sum", goal, &[Slip::Hyp(law.0, None)], &refuted, |p, _| {
        let fresh = p.fresh();
        p.apply(Rule::SumMember { sum, member: x, fresh });
        let k = p.var(fresh, Bank::INT);
        p.instance(law, k);
        p.finish();
    })
}

/// `(xs + ys).sum()` is the two sums, and what is in either is in it.
fn sums_of_joined_lists_add_up() -> Law {
    let mut g = Goal::new();
    let ints = g.sort(Sort::Seq(Bank::INT));
    let (xs, ys, z) = (g.var(0, ints), g.var(1, ints), g.var(2, Bank::INT));
    let e = g.bound(0, Bank::INT);
    let joined = g.t(Op::Concat, &[xs, ys]);
    let inside = g.has(xs, z);
    let inside = g.assume(inside);
    let (sum, first, second) = (g.agg(joined, e), g.agg(xs, e), g.agg(ys, e));
    let sums = g.add(first, second);
    let (same, there) = (g.eq(sum, sums), g.has(joined, z));
    let goal = g.and(&[same, there]);
    let refuted = [(xs, Val::Seq(Vec::new())), (ys, Val::Seq(Vec::new())), (z, int(0))];
    g.law("sums of joined lists add up", goal, &[Slip::Hyp(inside.0, None)], &refuted, |p, _| {
        p.read(sum);
        p.read(there);
        p.finish();
    })
}
