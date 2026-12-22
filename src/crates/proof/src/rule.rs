//! Every rule that adds a fact.
//!
//! A rule is one arm of [`Branch::conclude`]. Beside it stands why an
//! interpretation that makes the branch's facts true makes the added one true
//! as well, where a made-up variable may be given any value that suits:
//! `fresh` has made sure that no fact and no term of the rule speaks of it.

use crate::cert::Rule;
use crate::check::Branch;
use crate::fault::Fault;
use crate::open::open;
use crate::term::{Bank, Op, Sort, SortId, Term, TermId};

impl Branch {
    /// The fact the rule adds, or why it does not apply.
    pub(crate) fn conclude(&mut self, rule: &Rule) -> Result<TermId, Fault> {
        match *rule {
            // All parts of a true `And` are true.
            Rule::Conjunct { and, at } => {
                let fact = self.named(and)?;
                match self.bank.term(fact)? {
                    Term { op: Op::And, args } => args.get(at as usize).copied().ok_or(Fault::Needs("a part it has")),
                    _ => Err(Fault::Needs("an `And` fact")),
                }
            }
            Rule::Negate { not } => {
                let fact = self.fact(not)?;
                match (&fact.op, fact.args.as_slice()) {
                    (Op::Not, &[a]) => negate(&mut self.bank, a),
                    _ => Err(Fault::Needs("a `Not` fact")),
                }
            }
            // `closure.rs`: one class, one value, and `True` is in this one.
            Rule::Congruence { ref uses, gives } => {
                let shown = self.classes(uses, &[gives])?.same(gives, Bank::TRUE);
                if shown { Ok(gives) } else { Err(Fault::DoesNotFollow) }
            }
            // Why is beside `follows`.
            Rule::Linear { ref uses, by, gives } => {
                self.follows(uses, by, gives)?;
                Ok(gives)
            }
            // The body is true at every value of the sort, so at this term's.
            Rule::Instance { forall, at } => {
                let fact = self.fact(forall)?;
                match (&fact.op, fact.args.as_slice()) {
                    (Op::Forall(_), &[body]) => open(&mut self.bank, body, &[at]),
                    _ => Err(Fault::Needs("a `Forall` fact")),
                }
            }
            // The body is true at some value; the variable is given that one.
            Rule::Witness { exists, fresh } => {
                let fact = self.fact(exists)?;
                let (Op::Exists(sort), &[body]) = (fact.op, fact.args.as_slice()) else {
                    return Err(Fault::Needs("an `Exists` fact"));
                };
                let some = self.make_up(fresh, sort, &[])?;
                open(&mut self.bank, body, &[some])
            }
            // A value of a data sort is a tree with one of the constructors at its root.
            Rule::Exhaust { of } => {
                let cons = self.bank.cons_of(self.bank.sort_of(of)?)?.to_vec();
                let any =
                    cons.into_iter().map(|con| self.bank.add(Op::Is(con), &[of])).collect::<Result<Vec<_>, _>>()?;
                self.bank.or(&any)
            }
            // `Is(c, t)`: `t` is `c` on some fields, and `Sel` names each of them.
            Rule::Shape { is } => {
                let fact = self.fact(is)?;
                let (Op::Is(con), &[of]) = (fact.op, fact.args.as_slice()) else {
                    return Err(Fault::Needs("an `Is` fact"));
                };
                let all = 0..self.bank.fields_of(con)?.len() as u32;
                let fields = all.map(|n| self.bank.add(Op::Sel(con, n), &[of])).collect::<Result<Vec<_>, _>>()?;
                let built = self.bank.add(Op::Con(con), &fields)?;
                self.bank.eq(of, built)
            }
            Rule::Modulo { of, fresh } => self.modulo(of, fresh),
            Rule::Read { of } => read(&mut self.bank, of),
            Rule::Differ { left, right, fresh } => self.differ(left, right, fresh),
            Rule::SumLe { left, right, fresh } => self.sum_le(left, right, fresh),
            // Weights from 0 up, one of them this member's: the sum is no less. (An absent member's is 0.)
            // Otherwise some member weighs less than 0; the variable is given that one.
            Rule::SumMember { sum, member, fresh } => {
                let (over, weight) = self.agg(sum)?;
                let least = weight_at(&mut self.bank, over, weight, member)?;
                let some = self.make_up(fresh, self.bank.sort_of(member)?, &[sum, member])?;
                let other = weight_at(&mut self.bank, over, weight, some)?;
                let within = self.bank.le(least, sum)?;
                let zero = self.bank.int(0)?;
                let negative = self.bank.less(other, zero)?;
                self.bank.or(&[within, negative])
            }
        }
    }

    /// A variable of the sort that no fact and none of `terms` mentions.
    fn make_up(&mut self, var: u32, sort: SortId, terms: &[TermId]) -> Result<TermId, Fault> {
        self.fresh(var, terms)?;
        self.bank.add(Op::Var(var, sort), &[])
    }

    /// `r = Mod(m, a)` has the sign of `m` or is 0, is nearer to 0 than `m`,
    /// and `a - r` is a multiple of `m`; the variable is given the quotient.
    fn modulo(&mut self, of: TermId, fresh: u32) -> Result<TermId, Fault> {
        let term = self.bank.term(of)?.clone();
        let (Op::Mod(m), &[a]) = (term.op, term.args.as_slice()) else { return Err(Fault::Needs("a `Mod` term")) };
        let quotient = self.make_up(fresh, Bank::INT, &[of])?;
        let bank = &mut self.bank;
        let multiple = bank.scale(m, quotient)?;
        let whole = bank.sum(&[multiple, of])?;
        // `m` is not 0, so neither of these leaves the range.
        let (least, most) = if m > 0 { (0, m - 1) } else { (m + 1, 0) };
        let (least, most) = (bank.int(least)?, bank.int(most)?);
        let all = [bank.eq(a, whole)?, bank.le(least, of)?, bank.le(of, most)?];
        bank.and(&all)
    }

    /// Maps with the same keys and the same value at each are the same. So
    /// two that are not have a key where one of the two fails, and the
    /// variable is given that one. Equal maps: any value will do.
    fn differ(&mut self, left: TermId, right: TermId, fresh: u32) -> Result<TermId, Fault> {
        let Sort::Map(key, _) = *self.bank.sort_at(self.bank.sort_of(left)?)? else {
            return Err(Fault::Needs("two maps"));
        };
        let at = self.make_up(fresh, key, &[left, right])?;
        let bank = &mut self.bank;
        let equal = bank.eq(left, right)?;
        let (in_left, in_right) = (bank.has(left, at)?, bank.has(right, at)?);
        let (on_left, on_right) = (bank.get(left, at)?, bank.get(right, at)?);
        let same_key = bank.eq(in_left, in_right)?;
        let same_value = bank.eq(on_left, on_right)?;
        let one_side = bank.not(same_key)?;
        let changed = bank.not(same_value)?;
        let other_value = bank.and(&[in_left, in_right, changed])?;
        bank.or(&[equal, one_side, other_value])
    }

    /// Each sum is the sum over all keys of `weight_at`, which is 0 off the
    /// collection. If it is nowhere more on the left than on the right, the
    /// left sum is at most the right one; if it is somewhere, the variable is
    /// given that key. Two sequences would need their places compared, not
    /// their elements, so they must be one sequence: then each place adds at
    /// most as much on the left unless its element weighs more there.
    fn sum_le(&mut self, left: TermId, right: TermId, fresh: u32) -> Result<TermId, Fault> {
        let ((over_left, on_left), (over_right, on_right)) = (self.agg(left)?, self.agg(right)?);
        let sort = |over| self.bank.sort_at(self.bank.sort_of(over)?);
        let member = match (sort(over_left)?, sort(over_right)?) {
            (Sort::Map(k, _), Sort::Map(l, _)) if k == l => *k,
            (Sort::Seq(e), _) if over_left == over_right => *e,
            _ => return Err(Fault::Needs("sums over maps with one key sort, or over one sequence")),
        };
        let at = self.make_up(fresh, member, &[left, right])?;
        let bank = &mut self.bank;
        let on_left = weight_at(bank, over_left, on_left, at)?;
        let on_right = weight_at(bank, over_right, on_right, at)?;
        let within = bank.le(left, right)?;
        let more = bank.less(on_right, on_left)?;
        bank.or(&[within, more])
    }

    /// The collection and the weight of a sum.
    fn agg(&self, sum: TermId) -> Result<(TermId, TermId), Fault> {
        let term = self.bank.term(sum)?;
        match (&term.op, term.args.as_slice()) {
            (Op::Agg, &[over, weight]) => Ok((over, weight)),
            _ => Err(Fault::Needs("an `Agg` term")),
        }
    }
}

/// What is true when `a` is not. The laws of De Morgan, for quantifiers too;
/// and two integers are in one of the orders `<`, `=`, `>`.
fn negate(bank: &mut Bank, a: TermId) -> Result<TermId, Fault> {
    let term = bank.term(a)?.clone();
    match (term.op, term.args.as_slice()) {
        (Op::Not, &[a]) => Ok(a),
        (op @ (Op::And | Op::Or), all) => {
            let nots = all.iter().map(|&a| bank.not(a)).collect::<Result<Vec<_>, _>>()?;
            if op == Op::And { bank.or(&nots) } else { bank.and(&nots) }
        }
        (Op::Forall(sort), &[body]) => {
            let not = bank.not(body)?;
            bank.add(Op::Exists(sort), &[not])
        }
        (Op::Exists(sort), &[body]) => {
            let not = bank.not(body)?;
            bank.add(Op::Forall(sort), &[not])
        }
        (Op::Le, &[a, b]) => bank.less(b, a),
        (Op::Eq, &[a, b]) if bank.sort_of(a)? == Bank::INT => {
            let either = [bank.less(a, b)?, bank.less(b, a)?];
            bank.or(&either)
        }
        _ => Err(Fault::Needs("a `Not` of `Not And Or Forall Exists Le` or an integer `Eq`")),
    }
}

/// `Has`, `Get` and `Agg` of a collection, each by the operation that made the
/// collection: the meaning of that operation, and nothing about how the
/// collection before it was made. Each arm gives the value `of` has.
fn read(bank: &mut Bank, of: TermId) -> Result<TermId, Fault> {
    const NO_RULE: Fault = Fault::Needs("`Has`, `Get` or `Agg` of a collection made by an operation");
    let term = bank.term(of)?.clone();
    let Some((&over, rest)) = term.args.split_first() else { return Err(NO_RULE) };
    let made = bank.term(over)?.clone();
    let value = match (term.op, rest, made.op, made.args.as_slice()) {
        // Nothing is in the empty one, and it adds up to nothing.
        (Op::Has, _, Op::Empty(_), _) => Bank::FALSE,
        (Op::Agg, _, Op::Empty(_), _) => bank.int(0)?,
        // The added key or element, and those there before.
        (Op::Has, &[x], Op::Store, &[before, new, _]) | (Op::Has, &[x], Op::Push, &[before, new]) => {
            let either = [bank.eq(x, new)?, bank.has(before, x)?];
            bank.or(&either)?
        }
        // Those there before, but for the removed one.
        (Op::Has, &[k], Op::Remove, &[m, a]) => {
            let gone = bank.eq(k, a)?;
            let both = [bank.not(gone)?, bank.has(m, k)?];
            bank.and(&both)?
        }
        (Op::Has, &[x], Op::Concat, &[a, b]) => {
            let either = [bank.has(a, x)?, bank.has(b, x)?];
            bank.or(&either)?
        }
        // The other keys, the absent ones too, read as before.
        (Op::Get, &[k], Op::Store, &[m, a, v]) => {
            let (stored, before) = (bank.eq(k, a)?, bank.get(m, k)?);
            bank.ite(stored, v, before)?
        }
        // Likewise. The removed key is absent, and what is read there is never said: `of` is `of`.
        (Op::Get, &[k], Op::Remove, &[m, a]) => {
            let (removed, before) = (bank.eq(k, a)?, bank.get(m, k)?);
            bank.ite(removed, of, before)?
        }
        // The key's weight before leaves the sum (0 if it was absent), the stored value's enters.
        (Op::Agg, &[w], Op::Store, &[m, a, v]) => {
            let old = weight_at(bank, m, w, a)?;
            let parts = [bank.add(Op::Agg, &[m, w])?, bank.scale(-1, old)?, open(bank, w, &[v, a])?];
            bank.sum(&parts)?
        }
        (Op::Agg, &[w], Op::Remove, &[m, a]) => {
            let old = weight_at(bank, m, w, a)?;
            let parts = [bank.add(Op::Agg, &[m, w])?, bank.scale(-1, old)?];
            bank.sum(&parts)?
        }
        // One more place; the places of one, then of the other.
        (Op::Agg, &[w], Op::Push, &[s, x]) => {
            let parts = [bank.add(Op::Agg, &[s, w])?, open(bank, w, &[x])?];
            bank.sum(&parts)?
        }
        (Op::Agg, &[w], Op::Concat, &[a, b]) => {
            let parts = [bank.add(Op::Agg, &[a, w])?, bank.add(Op::Agg, &[b, w])?];
            bank.sum(&parts)?
        }
        _ => return Err(NO_RULE),
    };
    bank.eq(of, value)
}

/// What `member` adds to `Agg(over, weight)`, once: its weight, or 0 if it is not there.
fn weight_at(bank: &mut Bank, over: TermId, weight: TermId, member: TermId) -> Result<TermId, Fault> {
    let there = bank.has(over, member)?;
    let weight = if matches!(bank.sort_at(bank.sort_of(over)?)?, Sort::Map(..)) {
        let value = bank.get(over, member)?;
        open(bank, weight, &[value, member])?
    } else {
        open(bank, weight, &[member])?
    };
    let zero = bank.int(0)?;
    bank.ite(there, weight, zero)
}
