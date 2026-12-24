//! Terms as the encoder writes them: what can be worked out at once is, and a sum, an order and an equality have one
//! form each. **Trusted**: a wrong equation here makes the kernel prove something else than the program says. Each
//! function gives a term with the value its name says, in every interpretation the kernel allows; `tests/terms.rs`
//! evaluates them.

use spec_lang_proof::{Bank, ConId, Fault, Op, Sort, SortId, Term, TermId};
use std::collections::{BTreeMap, BTreeSet};

pub type Made<T = TermId> = Result<T, Fault>;

/// What a function symbol of a [`Bank`] stands for when it makes a collection, or
/// takes from one. The kernel knows nothing of it: what is
/// asked of one is worked out here, or is a fact the encoder states.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Coll {
    /// The members of the first argument, a collection of sort `over`, that `keep` accepts, each as `item`, in the order
    /// of the first. In both, `Bound(0)` is the item, or the value and `Bound(1)` the key where it is a map. The ones
    /// behind are the further arguments.
    View { over: SortId, keep: TermId, item: TermId },
    /// The items of the first argument in another order.
    Order,
    /// The first argument, with the item at the second replaced by the third.
    Put,
    /// The third argument put into the first, before the place that is the second.
    Insert,
    /// The first argument without the item at the second.
    Without,
    /// The item of the first argument at the second, a place from 0. Outside: any.
    Item,
    /// The set of the items of a sequence.
    SetOf,
    /// The members of either set.
    Union,
    /// The members of the first set that are not in the second.
    Difference,
    /// The set of the numbers from the first to the second.
    Range,
}

/// The bank, its variables and its symbols.
#[derive(Clone, Debug, Default)]
pub struct Terms {
    pub bank: Bank,
    vars: u32,
    symbols: u32,
    colls: BTreeMap<Coll, u32>,
    by_symbol: BTreeMap<u32, Coll>,
    /// One above the greatest bound variable that is loose in each term, by its number.
    loose: Vec<u32>,
    /// What was worked out of terms that share their parts: each part once, or a deep term takes for ever.
    worked: BTreeMap<Asked, TermId>,
    shows: BTreeMap<TermId, bool>,
    numbers: BTreeMap<TermId, bool>,
    /// How often one was.
    steps: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Asked {
    Eq(TermId, TermId),
    Sel(ConId, u32, TermId),
    Is(ConId, TermId),
    Item(TermId, TermId),
    Has(TermId, TermId),
    Get(TermId, TermId),
    Agg(TermId, TermId),
    Le(TermId, TermId),
    Times(TermId, i128),
}

/// How many times a term may be worked out for one declaration. Far above what a body of [`crate::encode`]'s size takes.
const STEPS: u32 = 2_000_000;

/// `c1*x1 + ... + constant`; no factor is 0.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sum {
    pub atoms: BTreeMap<TermId, i128>,
    pub constant: i128,
}

impl Sum {
    /// `None` past 128 bits, here and below.
    pub fn plus(&self, other: &Sum, by: i128) -> Option<Sum> {
        let mut out = self.clone();
        out.constant = out.constant.checked_add(other.constant.checked_mul(by)?)?;
        for (&atom, &c) in &other.atoms {
            let sum = out.atoms.get(&atom).copied().unwrap_or(0).checked_add(c.checked_mul(by)?)?;
            if sum == 0 {
                out.atoms.remove(&atom)
            } else {
                out.atoms.insert(atom, sum)
            };
        }
        Some(out)
    }

    /// The greatest number that divides every factor; 0 without any.
    fn step(&self) -> i128 {
        self.atoms.values().fold(0, |g, &c| gcd(g, c))
    }
}

pub fn gcd(a: i128, b: i128) -> i128 {
    let (mut a, mut b) = (a.unsigned_abs(), b.unsigned_abs());
    while b != 0 {
        (a, b) = (b, a % b);
    }
    i128::try_from(a).unwrap_or(1)
}

/// What stands in place of a subterm, at a depth of bound variables; `None`: the same term of its new parts.
type Leaf<'a> = dyn FnMut(&mut Terms, TermId, u32) -> Made<Option<TermId>> + 'a;

impl Terms {
    pub const TRUE: TermId = Bank::TRUE;
    pub const FALSE: TermId = Bank::FALSE;

    // ---- names

    /// A variable nothing speaks of.
    pub fn var(&mut self, sort: SortId) -> Made {
        self.vars += 1;
        self.bank.add(Op::Var(self.vars, sort), &[])
    }

    /// What holds when `t` does, each part by itself.
    pub fn conjuncts(&self, t: TermId) -> Vec<TermId> {
        match self.bank.term(t) {
            Ok(term) if term.op == Op::And => term.args.clone(),
            _ => vec![t],
        }
    }

    /// A term as text, its outer parts, for whoever looks for a defect.
    pub fn show(&self, t: TermId) -> String {
        let mut out = String::new();
        self.show_part(t, 6, &mut out);
        out
    }

    fn show_part(&self, t: TermId, depth: u32, out: &mut String) {
        let Ok(term) = self.bank.term(t) else { return };
        let name = match &term.op {
            Op::Int(n) => return out.push_str(&n.to_string()),
            Op::Var(n, _) => return out.push_str(&format!("v{n}")),
            Op::Bound(n, _) => return out.push_str(&format!("b{n}")),
            Op::App(f, _) => match self.by_symbol.get(f) {
                Some(coll) => {
                    format!("{coll:?}").split(|c: char| !c.is_alphanumeric()).next().unwrap_or("").to_string()
                }
                None => format!("f{f}"),
            },
            op => format!("{op:?}"),
        };
        if term.args.is_empty() {
            return out.push_str(&name);
        }
        out.push('(');
        out.push_str(&name);
        for &a in &term.args {
            out.push(' ');
            if depth == 0 { out.push_str("...") } else { self.show_part(a, depth - 1, out) }
        }
        out.push(')');
    }

    /// The number of a variable.
    pub fn var_of(&self, t: TermId) -> Option<u32> {
        match self.bank.term(t).ok()?.op {
            Op::Var(n, _) => Some(n),
            _ => None,
        }
    }

    /// A function symbol of its own.
    pub fn symbol(&mut self) -> u32 {
        self.symbols += 1;
        self.symbols
    }

    pub fn app(&mut self, symbol: u32, args: &[TermId], sort: SortId) -> Made {
        self.bank.add(Op::App(symbol, sort), args)
    }

    /// What `coll` makes of its arguments.
    pub fn coll(&mut self, coll: Coll, args: &[TermId], sort: SortId) -> Made {
        let n = match self.colls.get(&coll) {
            Some(&n) => n,
            None => {
                let n = self.symbol();
                self.colls.insert(coll.clone(), n);
                self.by_symbol.insert(n, coll);
                n
            }
        };
        self.app(n, args, sort)
    }

    /// What a term is, when an operation on collections made it.
    pub fn coll_of(&self, t: TermId) -> Option<(Coll, Vec<TermId>)> {
        let term = self.bank.term(t).ok()?;
        match term.op {
            Op::App(n, _) => Some((self.by_symbol.get(&n)?.clone(), term.args.clone())),
            _ => None,
        }
    }

    pub fn coll_by(&self, symbol: u32) -> Option<&Coll> {
        self.by_symbol.get(&symbol)
    }

    pub fn op(&self, t: TermId) -> Made<&Term> {
        self.bank.term(t)
    }

    /// Adds the variables of a term to `out`. Terms in `seen` were looked at before.
    pub fn vars_in(&self, t: TermId, seen: &mut BTreeSet<TermId>, out: &mut BTreeSet<TermId>) -> Made<()> {
        let mut work = vec![t];
        while let Some(t) = work.pop() {
            if !seen.insert(t) {
                continue;
            }
            let term = self.bank.term(t)?;
            if matches!(term.op, Op::Var(..)) {
                out.insert(t);
            }
            work.extend(&term.args);
        }
        Ok(())
    }

    // ---- truths

    pub fn truth(&self, b: bool) -> TermId {
        if b { Self::TRUE } else { Self::FALSE }
    }

    pub fn not(&mut self, a: TermId) -> Made {
        match self.bank.term(a)?.op {
            Op::True => Ok(Self::FALSE),
            Op::False => Ok(Self::TRUE),
            Op::Not => Ok(self.bank.term(a)?.args[0]),
            _ => self.bank.not(a),
        }
    }

    pub fn and(&mut self, all: &[TermId]) -> Made {
        self.connective(all, true)
    }

    pub fn or(&mut self, any: &[TermId]) -> Made {
        self.connective(any, false)
    }

    pub fn implies(&mut self, a: TermId, b: TermId) -> Made {
        let not = self.not(a)?;
        self.or(&[not, b])
    }

    /// `And` when `and`, else `Or`; what is said below of the one holds of the other with the truths exchanged.
    fn connective(&mut self, all: &[TermId], and: bool) -> Made {
        let (unit, zero) = if and { (Self::TRUE, Self::FALSE) } else { (Self::FALSE, Self::TRUE) };
        let (own, dual) = if and { (Op::And, Op::Or) } else { (Op::Or, Op::And) };
        let mut parts: Vec<TermId> = Vec::new();
        let mut work: Vec<TermId> = all.iter().rev().copied().collect();
        while let Some(t) = work.pop() {
            let term = self.bank.term(t)?;
            if t == zero {
                return Ok(zero);
            } else if term.op == own {
                work.extend(term.args.iter().rev());
            } else if t != unit && !parts.contains(&t) {
                parts.push(t);
            }
        }
        // Beside `a`, `not a or b` is `b`, and `a or b` is true.
        loop {
            let mut nots = Vec::new();
            for &p in &parts {
                nots.push(self.not(p)?);
            }
            if parts.iter().any(|p| nots.contains(p)) {
                return Ok(zero);
            }
            let mut changed = None;
            for (i, &p) in parts.iter().enumerate() {
                let term = self.bank.term(p)?;
                if term.op != dual {
                    continue;
                }
                if term.args.iter().any(|a| parts.contains(a)) {
                    changed = Some((i, None));
                    break;
                }
                if term.args.iter().any(|a| nots.contains(a)) {
                    let rest: Vec<TermId> = term.args.iter().filter(|a| !nots.contains(a)).copied().collect();
                    changed = Some((i, Some(rest)));
                    break;
                }
            }
            match changed {
                None => break,
                Some((i, None)) => _ = parts.remove(i),
                Some((i, Some(rest))) => {
                    let left = self.connective(&rest, !and)?;
                    parts.remove(i);
                    parts.insert(i, left);
                    return self.connective(&parts, and);
                }
            }
        }
        match parts[..] {
            [] => Ok(unit),
            [one] => Ok(one),
            _ => self.bank.add(own, &parts),
        }
    }

    pub fn ite(&mut self, c: TermId, a: TermId, b: TermId) -> Made {
        if c == Self::TRUE || a == b {
            return Ok(a);
        }
        if c == Self::FALSE {
            return Ok(b);
        }
        if self.bank.sort_of(a)? == Bank::BOOL {
            let not = self.not(c)?;
            return match (a, b) {
                (Self::TRUE, _) => self.or(&[c, b]),
                (Self::FALSE, _) => self.and(&[not, b]),
                (_, Self::TRUE) => self.or(&[not, a]),
                (_, Self::FALSE) => self.and(&[c, a]),
                _ => self.bank.ite(c, a, b),
            };
        }
        let term = self.bank.term(c)?;
        if term.op == Op::Not {
            let c = term.args[0];
            return self.ite(c, b, a);
        }
        // Under one condition twice, only its first answer counts.
        let inner = |t: &Terms, x: TermId, then: bool| -> Made {
            let term = t.bank.term(x)?;
            Ok(if term.op == Op::Ite && term.args[0] == c { term.args[if then { 1 } else { 2 }] } else { x })
        };
        let (a, b) = (inner(self, a, true)?, inner(self, b, false)?);
        if a == b { Ok(a) } else { self.bank.ite(c, a, b) }
    }

    fn once(&mut self, asked: Asked, work: impl FnOnce(&mut Self) -> Made) -> Made {
        if let Some(&known) = self.worked.get(&asked) {
            return Ok(known);
        }
        self.steps += 1;
        if self.steps > STEPS {
            return Err(Fault::TooMany);
        }
        let made = work(self)?;
        self.worked.insert(asked, made);
        Ok(made)
    }

    pub fn eq(&mut self, a: TermId, b: TermId) -> Made {
        if a == b { Ok(Self::TRUE) } else { self.once(Asked::Eq(a, b), |s| s.eq_of(a, b)) }
    }

    fn eq_of(&mut self, a: TermId, b: TermId) -> Made {
        let sort = self.bank.sort_of(a)?;
        if sort == Bank::INT {
            return self.eq_int(a, b);
        }
        if sort == Bank::BOOL {
            for (x, y) in [(a, b), (b, a)] {
                if x == Self::TRUE {
                    return Ok(y);
                }
                if x == Self::FALSE {
                    return self.not(y);
                }
            }
            if self.not(a)? == b {
                return Ok(Self::FALSE);
            }
        }
        let (x, y) = (self.bank.term(a)?.clone(), self.bank.term(b)?.clone());
        match (&x.op, &y.op) {
            // Different constants, or trees built one way: equal when built by one constructor on equal fields.
            (Op::Lit(..), Op::Lit(..)) => return Ok(Self::FALSE),
            (Op::Con(c), Op::Con(d)) if c != d => return Ok(Self::FALSE),
            (Op::Con(_), Op::Con(_)) => {
                let mut all = Vec::new();
                for (&p, &q) in x.args.iter().zip(&y.args) {
                    all.push(self.eq(p, q)?);
                }
                return self.and(&all);
            }
            _ => {}
        }
        for (term, other) in [(&x, b), (&y, a)] {
            if term.op == Op::Ite {
                let (then, els) = (self.eq(term.args[1], other)?, self.eq(term.args[2], other)?);
                if [then, els].iter().any(|t| [Self::TRUE, Self::FALSE].contains(t)) {
                    return self.ite(term.args[0], then, els);
                }
            }
        }
        self.bank.eq(a.min(b), a.max(b))
    }

    // ---- integers

    pub fn int(&mut self, n: i128) -> Made {
        self.bank.int(n)
    }

    /// The number a term is.
    pub fn number(&self, t: TermId) -> Option<i128> {
        match self.bank.term(t).ok()?.op {
            Op::Int(n) => Some(n),
            _ => None,
        }
    }

    /// `None` past 128 bits.
    pub fn sum_of(&self, t: TermId) -> Made<Option<Sum>> {
        let term = self.bank.term(t)?;
        Ok(match term.op {
            Op::Int(constant) => Some(Sum { constant, atoms: BTreeMap::new() }),
            Op::Add => {
                let mut sum = Some(Sum::default());
                for &a in &term.args {
                    let part = self.sum_of(a)?;
                    sum = sum.zip(part).and_then(|(s, p)| s.plus(&p, 1));
                }
                sum
            }
            Op::Scale(by) => self.sum_of(term.args[0])?.and_then(|s| Sum::default().plus(&s, by)),
            _ => Some(Sum { atoms: BTreeMap::from([(t, 1)]), constant: 0 }),
        })
    }

    pub fn sum(&mut self, sum: &Sum) -> Made {
        let mut parts = Vec::new();
        for (&atom, &c) in &sum.atoms {
            parts.push(if c == 1 { atom } else { self.bank.scale(c, atom)? });
        }
        if sum.constant != 0 || parts.is_empty() {
            parts.push(self.bank.int(sum.constant)?);
        }
        if let [one] = parts[..] { Ok(one) } else { self.bank.sum(&parts) }
    }

    /// `a + by * b`.
    pub fn plus(&mut self, a: TermId, b: TermId, by: i128) -> Made {
        if let (Some(x), Some(y)) = (self.sum_of(a)?, self.sum_of(b)?)
            && let Some(sum) = x.plus(&y, by)
        {
            return self.sum(&sum);
        }
        let b = if by == 1 { b } else { self.bank.scale(by, b)? };
        self.bank.sum(&[a, b])
    }

    pub fn add(&mut self, a: TermId, b: TermId) -> Made {
        self.plus(a, b, 1)
    }

    pub fn sub(&mut self, a: TermId, b: TermId) -> Made {
        self.plus(a, b, -1)
    }

    pub fn add_int(&mut self, a: TermId, n: i128) -> Made {
        let n = self.int(n)?;
        self.add(a, n)
    }

    pub fn scale(&mut self, by: i128, a: TermId) -> Made {
        let zero = self.int(0)?;
        self.plus(zero, a, by)
    }

    /// The difference of two integers, when it stays in 128 bits.
    fn difference(&self, a: TermId, b: TermId) -> Made<Option<Sum>> {
        let (x, y) = (self.sum_of(a)?, self.sum_of(b)?);
        Ok(x.zip(y).and_then(|(x, y)| x.plus(&y, -1)))
    }

    /// `a <= b`, as `c1*x1 + ... <= n` with factors that have no common divisor and the first above 0, or its `Not`.
    pub fn le(&mut self, a: TermId, b: TermId) -> Made {
        self.once(Asked::Le(a, b), |s| s.le_of(a, b))
    }

    fn le_of(&mut self, a: TermId, b: TermId) -> Made {
        if let Some(r) = self.on_branches(a, b, Terms::le)? {
            return Ok(r);
        }
        let Some(d) = self.difference(a, b)? else { return self.bank.le(a, b) };
        let step = d.step();
        if step == 0 {
            return Ok(self.truth(d.constant <= 0));
        }
        // `step * s + constant <= 0` is `s <= floor(-constant / step)`, since `s` is an integer.
        let Some(most) = d.constant.checked_neg().map(|n| n.div_euclid(step)) else { return self.bank.le(a, b) };
        let first = d.atoms.values().next().copied().unwrap_or(1);
        let sign = if first > 0 { 1 } else { -1 };
        let atoms = d.atoms.iter().map(|(&t, &c)| Some((t, (c / step).checked_mul(sign)?)));
        let Some(atoms) = atoms.collect() else { return self.bank.le(a, b) };
        let left = self.sum(&Sum { atoms, constant: 0 })?;
        if sign == 1 {
            let most = self.int(most)?;
            return self.bank.le(left, most);
        }
        // `-left <= most` is `left >= -most`, so not `left <= -most - 1`.
        let Some(below) = most.checked_neg().and_then(|n| n.checked_sub(1)) else { return self.bank.le(a, b) };
        let below = self.int(below)?;
        let le = self.bank.le(left, below)?;
        self.not(le)
    }

    /// `a < b`.
    pub fn less(&mut self, a: TermId, b: TermId) -> Made {
        let le = self.le(b, a)?;
        self.not(le)
    }

    /// `lo <= t <= hi`.
    pub fn between(&mut self, lo: i128, t: TermId, hi: i128) -> Made {
        let (lo, hi) = (self.int(lo)?, self.int(hi)?);
        let (above, below) = (self.le(lo, t)?, self.le(t, hi)?);
        self.and(&[above, below])
    }

    fn eq_int(&mut self, a: TermId, b: TermId) -> Made {
        if let Some(r) = self.on_branches(a, b, Terms::eq)? {
            return Ok(r);
        }
        let raw = (a.min(b), a.max(b));
        let Some(d) = self.difference(raw.0, raw.1)? else { return self.bank.eq(raw.0, raw.1) };
        let step = d.step();
        if step == 0 {
            return Ok(self.truth(d.constant == 0));
        }
        if d.constant % step != 0 {
            return Ok(Self::FALSE);
        }
        let d = Sum { atoms: d.atoms.iter().map(|(&t, &c)| (t, c / step)).collect(), constant: d.constant / step };
        // One atom alone, equal to the rest: or the atoms, equal to a number.
        let (left, right) = match d.atoms.iter().find(|(_, c)| matches!(c, 1 | -1)) {
            Some((&atom, &c)) => {
                let left = Sum { atoms: BTreeMap::from([(atom, 1)]), constant: 0 };
                // `c * atom + rest = 0`, so `atom = -c * rest`.
                let rest = d.plus(&left, -c).and_then(|rest| Sum::default().plus(&rest, -c));
                (Some(left), rest)
            }
            None => {
                let sign = if d.atoms.values().next().is_some_and(|c| *c < 0) { -1 } else { 1 };
                let constant = Sum { atoms: BTreeMap::new(), constant: d.constant };
                let left = d.plus(&constant, -1).and_then(|l| Sum::default().plus(&l, sign));
                (left, Sum::default().plus(&constant, -sign))
            }
        };
        let (Some(left), Some(right)) = (left, right) else { return self.bank.eq(raw.0, raw.1) };
        let (left, right) = (self.sum(&left)?, self.sum(&right)?);
        self.bank.eq(left, right)
    }

    /// An `Ite` of two numbers on one side and a number on the other: the relation on each branch.
    fn on_branches(
        &mut self,
        a: TermId,
        b: TermId,
        rel: fn(&mut Terms, TermId, TermId) -> Made,
    ) -> Made<Option<TermId>> {
        for (x, left) in [(a, true), (b, false)] {
            let term = self.bank.term(x)?.clone();
            let other = if left { b } else { a };
            if term.op != Op::Ite || self.number(other).is_none() || !self.is_choice_of_numbers(x) {
                continue;
            }
            let mut on = |t: TermId| if left { rel(self, t, other) } else { rel(self, other, t) };
            let (then, els) = (on(term.args[1])?, on(term.args[2])?);
            return self.ite(term.args[0], then, els).map(Some);
        }
        Ok(None)
    }

    fn is_choice_of_numbers(&mut self, t: TermId) -> bool {
        if let Some(&known) = self.numbers.get(&t) {
            return known;
        }
        let ways = match self.bank.term(t) {
            Ok(Term { op: Op::Int(_), .. }) => return true,
            Ok(Term { op: Op::Ite, args }) => args[1..].to_vec(),
            _ => return false,
        };
        let is = ways.into_iter().all(|a| self.is_choice_of_numbers(a));
        self.numbers.insert(t, is);
        is
    }

    /// The remainder by `m`, which is not 0, with the sign of `m`.
    pub fn modulo(&mut self, a: TermId, m: i128) -> Made {
        if let Some(n) = self.number(a)
            && let Some(r) = floor_mod(n, m)
        {
            return self.int(r);
        }
        if matches!(m, 1 | -1) {
            return self.int(0);
        }
        // Whole multiples of `m` change nothing.
        if let Some(sum) = self.sum_of(a)? {
            let less = |c: i128| floor_mod(c, m);
            let atoms: Option<BTreeMap<TermId, i128>> = sum.atoms.iter().map(|(&t, &c)| Some((t, less(c)?))).collect();
            if let (Some(mut atoms), Some(constant)) = (atoms, less(sum.constant)) {
                atoms.retain(|_, c| *c != 0);
                let a = self.sum(&Sum { atoms, constant })?;
                return match self.number(a) {
                    Some(_) => self.modulo(a, m),
                    None => self.bank.add(Op::Mod(m), &[a]),
                };
            }
        }
        self.bank.add(Op::Mod(m), &[a])
    }

    // ---- records and sums

    pub fn con(&mut self, con: ConId, fields: &[TermId]) -> Made {
        // A value of a sort with one constructor is that constructor on its own fields.
        if let Some(&first) = fields.first()
            && let Term { op: Op::Sel(c, 0), args } = self.bank.term(first)?.clone()
            && c == con
            && self.bank.cons_of(self.bank.sort_of(args[0])?)?.len() == 1
        {
            let own = |(n, &f): (usize, &TermId)| matches!(self.bank.term(f), Ok(Term { op: Op::Sel(d, i), args: of }) if *d == con && *i as usize == n && *of == args);
            if fields.iter().enumerate().all(own) {
                return Ok(args[0]);
            }
        }
        self.bank.add(Op::Con(con), fields)
    }

    /// Field `n` of a value built by `con`.
    pub fn sel(&mut self, con: ConId, n: u32, of: TermId) -> Made {
        self.once(Asked::Sel(con, n, of), |s| s.sel_of(con, n, of))
    }

    fn sel_of(&mut self, con: ConId, n: u32, of: TermId) -> Made {
        let term = self.bank.term(of)?.clone();
        match term.op {
            Op::Con(c) if c == con => term.args.get(n as usize).copied().ok_or(Fault::IllSorted),
            Op::Ite if self.shows_con(of) => {
                let (a, b) = (self.sel(con, n, term.args[1])?, self.sel(con, n, term.args[2])?);
                self.ite(term.args[0], a, b)
            }
            _ => self.bank.add(Op::Sel(con, n), &[of]),
        }
    }

    pub fn is(&mut self, con: ConId, of: TermId) -> Made {
        self.once(Asked::Is(con, of), |s| s.is_of(con, of))
    }

    fn is_of(&mut self, con: ConId, of: TermId) -> Made {
        if self.bank.cons_of(self.bank.sort_of(of)?)?.len() == 1 {
            return Ok(Self::TRUE);
        }
        let term = self.bank.term(of)?.clone();
        match term.op {
            Op::Con(c) => Ok(self.truth(c == con)),
            Op::Ite if self.shows_con(of) => {
                let (a, b) = (self.is(con, term.args[1])?, self.is(con, term.args[2])?);
                self.ite(term.args[0], a, b)
            }
            _ => self.bank.add(Op::Is(con), &[of]),
        }
    }

    /// Whether some branch of nested `Ite`s is built by a constructor.
    fn shows_con(&mut self, t: TermId) -> bool {
        if let Some(&known) = self.shows.get(&t) {
            return known;
        }
        let ways = match self.bank.term(t) {
            Ok(Term { op: Op::Con(_), .. }) => return true,
            Ok(Term { op: Op::Ite, args }) => args[1..].to_vec(),
            _ => return false,
        };
        let shows = ways.into_iter().any(|a| self.shows_con(a));
        self.shows.insert(t, shows);
        shows
    }

    // ---- collections

    pub fn empty(&mut self, sort: SortId) -> Made {
        self.bank.add(Op::Empty(sort), &[])
    }

    pub fn store(&mut self, map: TermId, key: TermId, value: TermId) -> Made {
        self.bank.add(Op::Store, &[map, key, value])
    }

    pub fn remove(&mut self, map: TermId, key: TermId) -> Made {
        if matches!(self.bank.term(map)?.op, Op::Empty(_)) {
            return Ok(map);
        }
        self.bank.add(Op::Remove, &[map, key])
    }

    pub fn push(&mut self, seq: TermId, item: TermId) -> Made {
        self.bank.add(Op::Push, &[seq, item])
    }

    pub fn concat(&mut self, a: TermId, b: TermId) -> Made {
        for (x, y) in [(a, b), (b, a)] {
            if matches!(self.bank.term(x)?.op, Op::Empty(_)) {
                return Ok(y);
            }
        }
        self.bank.add(Op::Concat, &[a, b])
    }

    /// Whether `x` is a key of the map, or an item of the sequence.
    pub fn has(&mut self, of: TermId, x: TermId) -> Made {
        self.once(Asked::Has(of, x), |s| s.has_of(of, x))
    }

    fn has_of(&mut self, of: TermId, x: TermId) -> Made {
        let term = self.bank.term(of)?.clone();
        match (&term.op, &term.args[..]) {
            (Op::Empty(_), _) => Ok(Self::FALSE),
            (Op::Ite, &[c, a, b]) => {
                let (a, b) = (self.has(a, x)?, self.has(b, x)?);
                self.ite(c, a, b)
            }
            (Op::Store, &[m, k, _]) | (Op::Push, &[m, k]) => {
                let (same, before) = (self.eq(x, k)?, self.has(m, x)?);
                self.or(&[same, before])
            }
            (Op::Remove, &[m, k]) => {
                let (gone, before) = (self.eq(x, k)?, self.has(m, x)?);
                let stays = self.not(gone)?;
                self.and(&[stays, before])
            }
            (Op::Concat, &[a, b]) => {
                let either = [self.has(a, x)?, self.has(b, x)?];
                self.or(&either)
            }
            (Op::App(..), _) => match self.coll_of(of) {
                Some((coll, args)) => self.has_made(of, &coll, &args, x),
                None => self.bank.has(of, x),
            },
            _ => self.bank.has(of, x),
        }
    }

    /// The value at a key. At an absent one: any.
    pub fn get(&mut self, map: TermId, key: TermId) -> Made {
        self.once(Asked::Get(map, key), |s| s.get_of(map, key))
    }

    fn get_of(&mut self, map: TermId, key: TermId) -> Made {
        let term = self.bank.term(map)?.clone();
        match (&term.op, &term.args[..]) {
            (Op::Ite, &[c, a, b]) => {
                let (a, b) = (self.get(a, key)?, self.get(b, key)?);
                self.ite(c, a, b)
            }
            (Op::Store, &[m, k, v]) => {
                let (same, before) = (self.eq(key, k)?, self.get(m, key)?);
                self.ite(same, v, before)
            }
            _ => self.bank.get(map, key),
        }
    }

    /// The sum of `weight` over a map or a sequence: over a map `Bound(1)` is the key and `Bound(0)` the value, over a
    /// sequence `Bound(0)` is the item.
    pub fn agg(&mut self, of: TermId, weight: TermId) -> Made {
        self.once(Asked::Agg(of, weight), |s| s.agg_of(of, weight))
    }

    fn agg_of(&mut self, of: TermId, weight: TermId) -> Made {
        if self.number(weight) == Some(0) {
            return Ok(weight);
        }
        // What stands inside a binder is worked out once the binder is gone.
        let binds = if self.is_map(of)? { 2 } else { 1 };
        if self.loose(of)? > 0 || self.loose(weight)? > binds {
            return self.bank.add(Op::Agg, &[of, weight]);
        }
        let term = self.bank.term(of)?.clone();
        match (&term.op, &term.args[..]) {
            (Op::Empty(_), _) => self.int(0),
            (Op::Ite, &[c, a, b]) => {
                let (a, b) = (self.agg(a, weight)?, self.agg(b, weight)?);
                self.ite(c, a, b)
            }
            (Op::Push, &[s, x]) => {
                let (before, new) = (self.agg(s, weight)?, self.open(weight, &[x])?);
                self.add(before, new)
            }
            (Op::Concat, &[a, b]) => {
                let (a, b) = (self.agg(a, weight)?, self.agg(b, weight)?);
                self.add(a, b)
            }
            (Op::Store, &[m, k, v]) => {
                let (before, old) = (self.agg(m, weight)?, self.weight_at(m, weight, k)?);
                let (left, new) = (self.sub(before, old)?, self.open(weight, &[v, k])?);
                self.add(left, new)
            }
            (Op::Remove, &[m, k]) => {
                let (before, old) = (self.agg(m, weight)?, self.weight_at(m, weight, k)?);
                self.sub(before, old)
            }
            (Op::App(..), _) => match self.coll_of(of) {
                Some((coll, args)) => self.agg_made(of, &coll, &args, weight),
                None => self.bank.add(Op::Agg, &[of, weight]),
            },
            _ => self.bank.add(Op::Agg, &[of, weight]),
        }
    }

    fn is_map(&self, t: TermId) -> Made<bool> {
        Ok(matches!(self.bank.sort_at(self.bank.sort_of(t)?)?, Sort::Map(..)))
    }

    /// `has` of what an operation made.
    fn has_made(&mut self, of: TermId, coll: &Coll, args: &[TermId], x: TermId) -> Made {
        match (coll, args) {
            (Coll::View { over, keep, item }, [base, more @ ..]) => {
                self.has_view(of, (*over, *keep, *item), *base, more, x)
            }
            (Coll::Order | Coll::SetOf, &[s, ..]) => self.has(s, x),
            (Coll::Insert, &[s, _, new]) => {
                let (same, before) = (self.eq(x, new)?, self.has(s, x)?);
                self.or(&[same, before])
            }
            (Coll::Union, &[a, b]) => {
                let either = [self.has(a, x)?, self.has(b, x)?];
                self.or(&either)
            }
            (Coll::Difference, &[a, b]) => {
                let (first, second) = (self.has(a, x)?, self.has(b, x)?);
                let not = self.not(second)?;
                self.and(&[first, not])
            }
            (Coll::Range, &[lo, hi]) => {
                let both = [self.le(lo, x)?, self.le(x, hi)?];
                self.and(&both)
            }
            _ => self.bank.has(of, x),
        }
    }

    fn has_view(
        &mut self,
        of: TermId,
        (over, keep, item): (SortId, TermId, TermId),
        base: TermId,
        more: &[TermId],
        x: TermId,
    ) -> Made {
        if [base, x].iter().chain(more).try_fold(false, |any, &t| Ok(any || self.loose(t)? > 0))? {
            return self.bank.has(of, x);
        }
        let (map, member) = match *self.bank.sort_at(over)? {
            Sort::Map(k, _) => (true, k),
            Sort::Seq(e) => (false, e),
            _ => return Err(Fault::IllSorted),
        };
        // An item that is the member itself is there when the member is.
        let itself = self.bank.term(item)?.op == Op::Bound(u32::from(map), member);
        let at = if itself { x } else { self.var(member)? };
        let mut with = if map { vec![self.get(base, at)?, at] } else { vec![at] };
        with.extend(more);
        let mut all = vec![self.has(base, at)?, self.open(keep, &with)?];
        if itself {
            return self.and(&all);
        }
        let item = self.open(item, &with)?;
        all.push(self.eq(item, x)?);
        let there = self.and(&all)?;
        self.exists(at, there)
    }

    fn agg_made(&mut self, of: TermId, coll: &Coll, args: &[TermId], weight: TermId) -> Made {
        match (coll, args) {
            (Coll::View { over, keep, item }, [base, more @ ..]) => {
                let (keep, item) = (*keep, *item);
                let mut held: Vec<TermId> = match *self.bank.sort_at(*over)? {
                    Sort::Map(k, v) => vec![self.var(v)?, self.var(k)?],
                    Sort::Seq(e) => vec![self.var(e)?],
                    _ => return Err(Fault::IllSorted),
                };
                let own = held.len();
                held.extend(more);
                let (keep, item) = (self.open(keep, &held)?, self.open(item, &held)?);
                let (weight, zero) = (self.open(weight, &[item])?, self.int(0)?);
                let weight = self.ite(keep, weight, zero)?;
                let weight = self.close(weight, &held[..own])?;
                self.agg(*base, weight)
            }
            (Coll::Order, &[s, ..]) => self.agg(s, weight),
            (Coll::Insert, &[s, _, x]) => {
                let (before, new) = (self.agg(s, weight)?, self.open(weight, &[x])?);
                self.add(before, new)
            }
            (Coll::Without, &[s, at]) => {
                let (before, gone) = (self.agg(s, weight)?, self.item(s, at)?);
                let gone = self.open(weight, &[gone])?;
                self.sub(before, gone)
            }
            (Coll::Put, &[s, at, x]) => {
                let (before, gone) = (self.agg(s, weight)?, self.item(s, at)?);
                let (gone, new) = (self.open(weight, &[gone])?, self.open(weight, &[x])?);
                let left = self.sub(before, gone)?;
                self.add(left, new)
            }
            (Coll::Range, &[lo, hi]) if self.number(weight).is_some() => {
                // `hi - lo + 1` numbers, none when that is negative.
                let (size, zero) = (self.sub(hi, lo)?, self.int(0)?);
                let size = self.add_int(size, 1)?;
                let none = self.le(size, zero)?;
                let size = self.ite(none, zero, size)?;
                self.times(size, self.number(weight).unwrap_or(0))
            }
            _ => self.bank.add(Op::Agg, &[of, weight]),
        }
    }

    /// The item at a place from 0 of a sequence. Outside: any.
    pub fn item(&mut self, of: TermId, at: TermId) -> Made {
        self.once(Asked::Item(of, at), |s| s.item_of(of, at))
    }

    fn item_of(&mut self, of: TermId, at: TermId) -> Made {
        let sort = match *self.bank.sort_at(self.bank.sort_of(of)?)? {
            Sort::Seq(e) => e,
            _ => return Err(Fault::IllSorted),
        };
        if self.loose(of)? > 0 || self.loose(at)? > 0 {
            return self.coll(Coll::Item, &[of, at], sort);
        }
        let term = self.bank.term(of)?.clone();
        let made = self.coll_of(of);
        match (&term.op, &term.args[..], made.as_ref().map(|(c, args)| (c, &args[..]))) {
            (Op::Ite, &[c, a, b], _) => {
                let (a, b) = (self.item(a, at)?, self.item(b, at)?);
                self.ite(c, a, b)
            }
            (Op::Push, &[s, x], _) => {
                let size = self.size(s)?;
                let (last, before) = (self.eq(at, size)?, self.item(s, at)?);
                self.ite(last, x, before)
            }
            (Op::Concat, &[a, b], _) => {
                let size = self.size(a)?;
                let (first, behind) = (self.less(at, size)?, self.sub(at, size)?);
                let (x, y) = (self.item(a, at)?, self.item(b, behind)?);
                self.ite(first, x, y)
            }
            (_, _, Some((Coll::Put, &[s, place, x]))) => {
                let (here, before) = (self.eq(at, place)?, self.item(s, at)?);
                self.ite(here, x, before)
            }
            (_, _, Some((Coll::Insert, &[s, place, x]))) => {
                let (here, first) = (self.eq(at, place)?, self.less(at, place)?);
                let behind = self.add_int(at, -1)?;
                let (before, after) = (self.item(s, at)?, self.item(s, behind)?);
                let rest = self.ite(first, before, after)?;
                self.ite(here, x, rest)
            }
            (_, _, Some((Coll::Without, &[s, place]))) => {
                let (first, next) = (self.less(at, place)?, self.add_int(at, 1)?);
                let (before, after) = (self.item(s, at)?, self.item(s, next)?);
                self.ite(first, before, after)
            }
            // Every member, in the order of the first collection: the item at a place is made of the one there.
            (_, _, Some((&Coll::View { over, keep, item }, [base, more @ ..]))) if keep == Self::TRUE => {
                let held = match (self.bank.sort_at(over)?.clone(), self.coll_of(*base)) {
                    (Sort::Seq(_), _) => vec![self.item(*base, at)?],
                    // A set of numbers ascends one by one.
                    (Sort::Map(_, unit), Some((Coll::Range, ends))) => vec![self.var(unit)?, self.add(ends[0], at)?],
                    _ => return self.coll(Coll::Item, &[of, at], sort),
                };
                let with: Vec<TermId> = held.into_iter().chain(more.iter().copied()).collect();
                self.open(item, &with)
            }
            _ => self.coll(Coll::Item, &[of, at], sort),
        }
    }

    /// `by * t`, on each branch of an `Ite`.
    fn times(&mut self, t: TermId, by: i128) -> Made {
        self.once(Asked::Times(t, by), |s| s.times_of(t, by))
    }

    fn times_of(&mut self, t: TermId, by: i128) -> Made {
        let term = self.bank.term(t)?.clone();
        if by == 1 || term.op != Op::Ite {
            return self.scale(by, t);
        }
        let (a, b) = (self.times(term.args[1], by)?, self.times(term.args[2], by)?);
        self.ite(term.args[0], a, b)
    }

    /// One above the greatest bound variable that is loose in the term; 0 when none is.
    pub fn loose(&mut self, t: TermId) -> Made<u32> {
        for n in self.loose.len()..=t.0 as usize {
            let id = TermId(u32::try_from(n).map_err(|_| Fault::TooMany)?);
            let term = self.bank.term(id)?;
            let of = |a: &TermId| self.loose.get(a.0 as usize).copied().unwrap_or(0);
            let most = match (&term.op, term.args.split_last()) {
                (Op::Bound(n, _), _) => n + 1,
                (Op::Forall(_) | Op::Exists(_), Some((body, _))) => of(body).saturating_sub(1),
                (Op::Agg, Some((body, over))) => {
                    let binds = if self.is_map(over[0])? { 2 } else { 1 };
                    of(body).saturating_sub(binds).max(of(&over[0]))
                }
                _ => term.args.iter().map(of).max().unwrap_or(0),
            };
            self.loose.push(most);
        }
        Ok(self.loose[t.0 as usize])
    }

    /// What the entry at `k` adds to a sum over the map: 0 when it is absent.
    fn weight_at(&mut self, map: TermId, weight: TermId, k: TermId) -> Made {
        let (there, value) = (self.has(map, k)?, self.get(map, k)?);
        let (weight, zero) = (self.open(weight, &[value, k])?, self.int(0)?);
        self.ite(there, weight, zero)
    }

    /// How many entries or items there are.
    pub fn size(&mut self, of: TermId) -> Made {
        let one = self.int(1)?;
        self.agg(of, one)
    }

    // ---- binders

    /// `body` for every value of `of`, a variable. A sort has a value, so a body without the variable is itself.
    pub fn forall(&mut self, of: TermId, body: TermId) -> Made {
        let sort = self.bank.sort_of(of)?;
        let closed = self.close(body, &[of])?;
        if closed == body { Ok(body) } else { self.bank.add(Op::Forall(sort), &[closed]) }
    }

    /// `body` for some value of `of`.
    pub fn exists(&mut self, of: TermId, body: TermId) -> Made {
        let not = self.not(body)?;
        let all = self.forall(of, not)?;
        self.not(all)
    }

    /// `body` with `Bound(n)` for each `these[n]`, whole terms without a loose bound variable.
    pub fn close(&mut self, body: TermId, these: &[TermId]) -> Made {
        let mut sorts = Vec::new();
        for &t in these {
            sorts.push(self.bank.sort_of(t)?);
        }
        let mut done = BTreeMap::new();
        self.rewrite(body, 0, &mut done, &mut |terms, t, depth| {
            let Some(n) = these.iter().position(|&x| x == t) else { return Ok(None) };
            let n = u32::try_from(n).map_err(|_| Fault::TooMany)?;
            terms.bank.add(Op::Bound(depth + n, sorts[n as usize]), &[]).map(Some)
        })
    }

    /// `body` with `with[n]` for `Bound(n)`.
    pub fn open(&mut self, body: TermId, with: &[TermId]) -> Made {
        let mut done = BTreeMap::new();
        self.rewrite(body, 0, &mut done, &mut |terms, t, depth| match terms.bank.term(t)?.op {
            Op::Bound(n, _) if n >= depth => with.get((n - depth) as usize).copied().ok_or(Fault::Loose(t)).map(Some),
            _ => Ok(None),
        })
    }

    /// `body` with another term for some, wherever they stand.
    pub fn replace(&mut self, body: TermId, with: &BTreeMap<TermId, TermId>) -> Made {
        self.rewrite(body, 0, &mut BTreeMap::new(), &mut |_, t, _| Ok(with.get(&t).copied()))
    }

    /// The term again, from its leaves up, with what `leaf` gives in place of a subterm; `depth` counts the variables
    /// bound around it.
    fn rewrite(
        &mut self,
        t: TermId,
        depth: u32,
        done: &mut BTreeMap<(TermId, u32), TermId>,
        leaf: &mut Leaf<'_>,
    ) -> Made {
        if let Some(&r) = done.get(&(t, depth)) {
            return Ok(r);
        }
        let r = match leaf(self, t, depth)? {
            Some(r) => r,
            None => {
                let term = self.bank.term(t)?.clone();
                let binds =
                    match (&term.op, term.args.first()) {
                        (Op::Forall(_) | Op::Exists(_), _) => 1,
                        (Op::Agg, Some(&over)) => {
                            if matches!(self.bank.sort_at(self.bank.sort_of(over)?)?, Sort::Map(..)) { 2 } else { 1 }
                        }
                        _ => 0,
                    };
                let last = term.args.len().wrapping_sub(1);
                let mut args = Vec::with_capacity(term.args.len());
                for (i, &a) in term.args.iter().enumerate() {
                    let inside = if i == last { depth + binds } else { depth };
                    args.push(self.rewrite(a, inside, done, leaf)?);
                }
                if args == term.args { t } else { self.build(&term.op, &args)? }
            }
        };
        done.insert((t, depth), r);
        Ok(r)
    }

    /// The operator on these arguments, worked out where it can be.
    fn build(&mut self, op: &Op, args: &[TermId]) -> Made {
        match (op, args) {
            (Op::Not, &[a]) => self.not(a),
            (Op::And, all) => self.and(all),
            (Op::Or, any) => self.or(any),
            (Op::Eq, &[a, b]) => self.eq(a, b),
            (Op::Ite, &[c, a, b]) => self.ite(c, a, b),
            (Op::Add, all) => {
                let mut sum = self.int(0)?;
                for &a in all {
                    sum = self.add(sum, a)?;
                }
                Ok(sum)
            }
            (Op::Scale(by), &[a]) => self.scale(*by, a),
            (Op::Mod(m), &[a]) => self.modulo(a, *m),
            (Op::Le, &[a, b]) => self.le(a, b),
            (Op::Con(c), fields) => self.con(*c, fields),
            (Op::Sel(c, n), &[a]) => self.sel(*c, *n, a),
            (Op::Is(c), &[a]) => self.is(*c, a),
            (Op::Has, &[m, x]) => self.has(m, x),
            (Op::Get, &[m, x]) => self.get(m, x),
            (Op::Agg, &[m, w]) => self.agg(m, w),
            (Op::Forall(_) | Op::Exists(_), &[body]) if [Self::TRUE, Self::FALSE].contains(&body) => Ok(body),
            _ => self.bank.add(op.clone(), args),
        }
    }
}

/// `n mod m` with the sign of `m`; `None` for 0, and where the quotient leaves 128 bits.
pub fn floor_mod(n: i128, m: i128) -> Option<i128> {
    let r = n.checked_rem_euclid(m)?;
    if m < 0 && r != 0 { r.checked_add(m) } else { Some(r) }
}
