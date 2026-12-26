//! Lists, sets, maps and ranges, and what goes through their members.
//!
//! `tasks.values.filter(p).map(f)` makes no list here: it is a [`View`], the members of `tasks` that `p` accepts, each
//! as `f` makes it. Its size is a count over `tasks`, `all` a statement about every key. Only where the list itself is
//! wanted (it is stored, compared, passed on) it gets a term, [`Coll::View`], of which the same is known.

use super::expr::known;
use super::{Encoder, Entry, FITS, Flow, R, Since, Sv, To, lost};
use crate::claim::{End, Kind};
use crate::term::{Coll, Terms};
use spec_lang_lir::{LTy, Prim};
use spec_lang_proof::{Bank, Fault, Op, Sort, SortId, TermId};
use spec_lang_syntax::Span;
use std::collections::BTreeMap;
use std::rc::Rc;

/// Some members of a collection, each made into something.
#[derive(Clone, Debug)]
pub(crate) struct View {
    base: TermId,
    /// The variables that stand for a member in the two terms below: the value and the key of a map, the item of a list.
    held: Vec<TermId>,
    keep: TermId,
    pub(super) item: TermId,
}

impl View {
    /// The key, or the item.
    pub(super) fn member(&self) -> TermId {
        self.held[self.held.len() - 1]
    }
}

/// What a function gives at any one member.
struct At<'l> {
    view: View,
    value: Sv<'l>,
    /// It does not fail there.
    fine: TermId,
}

impl<'l> Encoder<'l> {
    // ---- views

    /// The members of a base collection as they are.
    fn members(&mut self, base: TermId) -> R<View> {
        let held = match *self.terms.bank.sort_at(self.terms.bank.sort_of(base)?)? {
            Sort::Map(k, v) => vec![self.terms.var(v)?, self.terms.var(k)?],
            Sort::Seq(e) => vec![self.terms.var(e)?],
            _ => return Err(Fault::IllSorted.into()),
        };
        let item = held[held.len() - 1];
        Ok(View { base, held, keep: Terms::TRUE, item })
    }

    pub(super) fn view(&mut self, list: &Sv<'l>, span: Span) -> R<View> {
        match list {
            Sv::View(v) => Ok((**v).clone()),
            Sv::T(t) => {
                if let Some((Coll::View { keep, item, .. }, args)) = self.terms.coll_of(*t) {
                    let view = self.members(args[0])?;
                    let with: Vec<TermId> = view.held.iter().chain(&args[1..]).copied().collect();
                    let (keep, item) = (self.terms.open(keep, &with)?, self.terms.open(item, &with)?);
                    return Ok(View { keep, item, ..view });
                }
                self.members(*t)
            }
            Sv::Fun(_) | Sv::SomeFun | Sv::World(_) | Sv::Step(_) | Sv::Event(_) | Sv::Reply(..) | Sv::Dead => {
                lost(span, "the members of no collection")
            }
        }
    }

    /// The view at one member, a new one, and when that is a member.
    pub(super) fn member(&mut self, of: &View) -> R<(View, TermId)> {
        let view = self.members(of.base)?;
        let with: BTreeMap<TermId, TermId> = of.held.iter().copied().zip(view.held.iter().copied()).collect();
        let (keep, item) = (self.terms.replace(of.keep, &with)?, self.terms.replace(of.item, &with)?);
        let there = self.terms.has(view.base, view.member())?;
        if let [value, key] = view.held[..]
            && self.terms.bank.sort_of(value)? != self.terms.bank.sort_of(self.sorts.unit)?
        {
            // The first variable stands for the value at the second.
            let held = self.terms.get(view.base, key)?;
            let same = self.terms.eq(value, held)?;
            let same = self.terms.implies(there, same)?;
            self.fact(same, Since::Always);
        }
        let when = self.terms.and(&[there, keep])?;
        Ok((View { keep, item, ..view }, when))
    }

    /// `t` with the members of `view` bound, as a weight or a [`Coll::View`] has it.
    fn bind(&mut self, view: &View, t: TermId) -> R {
        let t = self.by_name(view, t)?;
        Ok(self.terms.close(t, &view.held)?)
    }

    /// `t` where the value at the key is always called by its own name.
    fn by_name(&mut self, view: &View, t: TermId) -> R {
        let [value, key] = view.held[..] else { return Ok(t) };
        let held = self.terms.get(view.base, key)?;
        if self.terms.op(held)?.op != Op::Get {
            return Ok(t);
        }
        Ok(self.terms.replace(t, &BTreeMap::from([(held, value)]))?)
    }

    /// `body` for every member.
    fn every_member(&mut self, view: &View, body: TermId) -> R {
        let there = self.terms.has(view.base, view.member())?;
        let when = self.terms.and(&[there, view.keep])?;
        let body = self.terms.implies(when, body)?;
        self.over_keys(view, body)
    }

    /// `body` for whatever the key or the item is.
    fn over_keys(&mut self, view: &View, body: TermId) -> R {
        let body = match view.held[..] {
            [value, key] => {
                let held = self.terms.get(view.base, key)?;
                self.terms.replace(body, &BTreeMap::from([(value, held)]))?
            }
            _ => body,
        };
        Ok(self.terms.forall(view.member(), body)?)
    }

    /// The sum of `weight` over the members.
    fn total(&mut self, view: &View, weight: TermId) -> R {
        let zero = self.terms.int(0)?;
        let weight = self.terms.ite(view.keep, weight, zero)?;
        let weight = self.bind(view, weight)?;
        Ok(self.terms.agg(view.base, weight)?)
    }

    /// The sum an operation adds up, one member after the other: what it has on the way fits too.
    fn sum_of(&mut self, fl: &Flow<'l>, view: &View, weight: TermId, span: Span) -> R {
        let sum = self.total(view, weight)?;
        let end = End::Stop { code: "E-RUNTIME", span, says: "an Int beyond".into() };
        // Where nothing is claimed no more has to be known of it.
        let is_claimed = self.own && self.asked.is_none();
        let fits = if is_claimed { self.adds_up(view, weight, sum)? } else { Terms::TRUE };
        self.claim(fl, fits, Kind::Fits, span, end, "sum")?;
        Ok(sum)
    }

    /// Whether each sum on the way to `sum` fits, as far as anybody knows.
    fn adds_up(&mut self, view: &View, weight: TermId, sum: TermId) -> R {
        // In whatever order, it never has more than all that is gained, nor less than all that is lost.
        let zero = self.terms.int(0)?;
        let is_gain = self.terms.le(zero, weight)?;
        let (gain, loss) = (self.terms.ite(is_gain, weight, zero)?, self.terms.ite(is_gain, zero, weight)?);
        let (gained, lost) = (self.total(view, gain)?, self.total(view, loss)?);
        let bounds = [self.terms.between(-FITS, gained, FITS)?, self.terms.between(-FITS, lost, FITS)?];
        let enough = self.terms.and(&bounds)?;
        // That is more than is needed: a run may get past without it.
        let fits = self.some(Bank::BOOL)?;
        let all = self.terms.between(-FITS, sum, FITS)?;
        for (when, then) in [(enough, fits), (fits, all)] {
            let known = self.terms.implies(when, then)?;
            self.fact(known, Since::Always);
        }
        Ok(fits)
    }

    /// How many it has: at most one for each member of what it is a view of.
    fn count(&mut self, view: &View) -> R {
        let one = self.terms.int(1)?;
        let size = self.total(view, one)?;
        self.counts(size, view.base)?;
        Ok(size)
    }

    /// The list as a term of its own.
    pub(super) fn list_of(&mut self, view: &View) -> R {
        let itself = view.item == view.member() && view.keep == Terms::TRUE;
        let over = self.terms.bank.sort_of(view.base)?;
        if itself && matches!(self.terms.bank.sort_at(over)?, Sort::Seq(_)) {
            return Ok(view.base);
        }
        let (keep, item) = (self.by_name(view, view.keep)?, self.by_name(view, view.item)?);
        // What the two terms speak of beside the member are arguments: it may be bound further out.
        let mut free = Vec::new();
        self.variables(keep, &mut free)?;
        self.variables(item, &mut free)?;
        free.retain(|v| !view.held.contains(v));
        let bound: Vec<TermId> = view.held.iter().chain(&free).copied().collect();
        let sort = self.terms.bank.sort_of(item)?;
        let sort = self.terms.bank.sort(Sort::Seq(sort))?;
        let (keep, item) = (self.terms.close(keep, &bound)?, self.terms.close(item, &bound)?);
        let args: Vec<TermId> = std::iter::once(view.base).chain(free).collect();
        Ok(self.terms.coll(Coll::View { over, keep, item }, &args, sort)?)
    }

    /// The variables of a term, in the order of their numbers.
    fn variables(&self, t: TermId, out: &mut Vec<TermId>) -> R<()> {
        let mut seen = std::collections::BTreeSet::new();
        let mut work = vec![t];
        while let Some(t) = work.pop() {
            if self.terms.bank.vars(t)? == 0 || !seen.insert(t) {
                continue;
            }
            if self.terms.var_of(t).is_some() && !out.contains(&t) {
                out.push(t);
            }
            work.extend(&self.terms.op(t)?.args);
        }
        out.sort();
        Ok(())
    }

    /// Calls `f` at any one member, which stands for each: where `f` fails there, the operation fails. `short`: the
    /// operation may end before it has seen every member.
    fn at_each(&mut self, fl: &mut Flow<'l>, of: &View, f: &Sv<'l>, short: bool, span: Span) -> R<At<'l>> {
        let log = self.log.len();
        let lambda = known(f, span)?.lambda;
        let text = (&lambda.body).into();
        let (view, when) = self.member(of)?;
        self.under.push(view.member());
        let mut inner = self.enter(fl, when)?;
        // The calls for the members before this one have written too.
        let written = self.written(&[text]);
        self.forget(&mut inner, &written)?;
        let value = self.apply(&mut inner, f, vec![Sv::T(view.item)], span)?;
        self.path.pop();
        self.under.pop();
        if !written.states.is_empty() {
            return lost(span, "a function that writes, called for each member");
        }
        // A list may have a member twice, and what is worked out here is one value for both.
        if self.asks_outside(text) {
            return lost(span, "a function that asks something outside, called for each member");
        }
        self.for_all(log, &view)?;
        let any: Vec<TermId> = inner.fails.iter().map(|l| l.when).collect();
        let fails = self.terms.or(&any)?;
        let fine_there = self.terms.not(fails)?;
        // It is a member: `m[k]` of a key of `m` never fails.
        let known = self.terms.conjuncts(when).into_iter().map(|t| (t, Terms::TRUE)).collect();
        let fine_there = self.terms.replace(fine_there, &known)?;
        if fine_there != Terms::TRUE {
            let fine = self.every_member(&view, fine_there)?;
            let fine = if short {
                // It fails only where a member makes `f` fail, and need not: it may have ended before.
                let fine_or_ended = self.chosen(Bank::BOOL)?;
                let reason = self.terms.implies(fine, fine_or_ended)?;
                self.fact(reason, Since::Always);
                fine_or_ended
            } else {
                fine
            };
            let failure = self.chosen(self.sorts.failure)?;
            self.leave_unless(fl, fine, failure, self.facts.lambda(lambda).can_fail())?;
        }
        Ok(At { view, value, fine: fine_there })
    }

    /// Whether `f` gives true at the member, without a failure. Of code that never runs there is no such member.
    fn true_at(&mut self, at: &At<'l>) -> R {
        let holds = if matches!(at.value, Sv::Dead) { Terms::FALSE } else { self.term(&at.value)? };
        Ok(self.terms.and(&[at.fine, holds])?)
    }

    /// What `f` gives at the member; any value where it never gives one.
    fn value_at(&mut self, at: &At<'l>, sort: SortId) -> R {
        if matches!(at.value, Sv::Dead) { self.some(sort) } else { self.term(&at.value) }
    }

    /// Whether two lists of the keys of maps, or of the members of sets, are one. Such a list has each once and in their
    /// order, so it is enough that the same are in both. `None` for any other two.
    pub(super) fn same_keys(&mut self, a: &Sv<'l>, b: &Sv<'l>) -> R<Option<TermId>> {
        let (Sv::View(a), Sv::View(b)) = (a, b) else { return Ok(None) };
        let of_keys = |v: &View| v.held.len() == 2 && v.item == v.member();
        let sort = self.terms.bank.sort_of(a.member())?;
        if !of_keys(a) || !of_keys(b) || sort != self.terms.bank.sort_of(b.member())? {
            return Ok(None);
        }
        let x = self.terms.var(sort)?;
        let (in_a, in_b) = (self.has_key(a, x)?, self.has_key(b, x)?);
        let both = [self.terms.implies(in_a, in_b)?, self.terms.implies(in_b, in_a)?];
        let same = self.terms.and(&both)?;
        Ok(Some(self.terms.forall(x, same)?))
    }

    /// Whether `x` is one of the keys that are kept.
    fn has_key(&mut self, of: &View, x: TermId) -> R {
        let held = self.terms.get(of.base, x)?;
        let keep = self.terms.replace(of.keep, &BTreeMap::from([(of.held[0], held), (of.held[1], x)]))?;
        let there = self.terms.has(of.base, x)?;
        Ok(self.terms.and(&[there, keep])?)
    }

    /// What was learned about one member since `log`, and holds of any, for every member. Not what speaks of a variable
    /// made on the way: that is one value, chosen for this member, and not one for all of them.
    fn for_all(&mut self, log: usize, view: &View) -> R<()> {
        let mut all = Vec::new();
        let newest = self.terms.bank.vars(view.member())?;
        for entry in &self.log[log..] {
            if let Entry::Fact { term, since: Since::Always, each, .. } = entry
                && each.last() == Some(&view.member())
            {
                all.push(*term);
            }
        }
        for t in all {
            if self.terms.bank.vars(t)? > newest {
                continue;
            }
            let every = self.over_keys(view, t)?;
            if every != t {
                self.fact(every, Since::Always);
            }
        }
        Ok(())
    }

    /// States `f` of every member of a collection.
    pub(super) fn each_of(&mut self, of: TermId, f: impl FnOnce(&mut Self, TermId) -> R) -> R<()> {
        let sort = match *self.terms.bank.sort_at(self.terms.bank.sort_of(of)?)? {
            Sort::Map(e, _) | Sort::Seq(e) => e,
            _ => return Err(Fault::IllSorted.into()),
        };
        let x = self.terms.var(sort)?;
        let body = f(self, x)?;
        let there = self.terms.has(of, x)?;
        let body = self.terms.implies(there, body)?;
        let every = self.terms.forall(x, body)?;
        self.fact(every, Since::Always);
        Ok(())
    }

    // ---- places

    /// `0 <= i < size`.
    pub(super) fn in_bounds(&mut self, list: TermId, i: TermId) -> R {
        let (size, zero) = (self.size(list)?, self.terms.int(0)?);
        let both = [self.terms.le(zero, i)?, self.terms.less(i, size)?];
        Ok(self.terms.and(&both)?)
    }

    /// The item at a place, which is one of the items when the place is there.
    pub(super) fn item_at(&mut self, list: TermId, i: TermId) -> R {
        let item = self.terms.item(list, i)?;
        if self.items_of(list)?.is_none() {
            let there = self.in_bounds(list, i)?;
            let has = self.terms.has(list, item)?;
            let has = self.terms.implies(there, has)?;
            self.fact(has, Since::Always);
        }
        Ok(item)
    }

    // ---- operations

    pub(super) fn list_prim(
        &mut self,
        fl: &mut Flow<'l>,
        op: Prim,
        args: Vec<Sv<'l>>,
        types: &[LTy],
        ty: &LTy,
        span: Span,
    ) -> R<Sv<'l>> {
        let t = |t: TermId| Ok(Sv::T(t));
        let (list, rest) = (&args[0], &args[1..]);
        match op {
            Prim::ListSize => {
                let view = self.view(list, span)?;
                t(self.count(&view)?)
            }
            Prim::ListFirst | Prim::ListLast => {
                let list = self.term(list)?;
                let (size, one) = (self.size(list)?, self.terms.int(1)?);
                let some = self.terms.le(one, size)?;
                let name = if op == Prim::ListFirst { "first" } else { "last" };
                self.or_fail(fl, some, Kind::Key, span, name)?;
                let at = if op == Prim::ListFirst { self.terms.int(0)? } else { self.terms.add_int(size, -1)? };
                t(self.item_at(list, at)?)
            }
            Prim::ListGet | Prim::ListIndex => {
                let (list, i) = (self.term(list)?, self.term(&rest[0])?);
                let there = self.in_bounds(list, i)?;
                if op == Prim::ListIndex {
                    self.or_fail(fl, there, Kind::Key, span, "[]")?;
                    return t(self.item_at(list, i)?);
                }
                let item = self.item_at(list, i)?;
                self.option(ty, there, item)
            }
            Prim::ListFilter => {
                let view = self.view(list, span)?;
                let at = self.at_each(fl, &view, &rest[0], false, span)?;
                let keeps = self.true_at(&at)?;
                // A member that is left out goes no further.
                let not = self.terms.not(keeps)?;
                let left = self.terms.and(&[fl.live, at.view.keep, at.fine, not])?;
                if left != Terms::FALSE {
                    self.path.push(left);
                    self.way(To::Branch);
                    self.path.pop();
                }
                let keep = self.terms.and(&[at.view.keep, keeps])?;
                Ok(Sv::View(Rc::new(View { keep, ..at.view })))
            }
            Prim::ListMap => {
                let view = self.view(list, span)?;
                let at = self.at_each(fl, &view, &rest[0], false, span)?;
                let sort = self.sorts.sort(&mut self.terms, ty)?;
                let Sort::Seq(sort) = *self.terms.bank.sort_at(sort)? else { return Err(Fault::IllSorted.into()) };
                let item = self.value_at(&at, sort)?;
                Ok(Sv::View(Rc::new(View { item, ..at.view })))
            }
            Prim::ListAll | Prim::ListAny => {
                let view = self.view(list, span)?;
                let at = self.at_each(fl, &view, &rest[0], true, span)?;
                let holds = self.true_at(&at)?;
                if op == Prim::ListAll {
                    return t(self.every_member(&at.view, holds)?);
                }
                let not = self.terms.not(holds)?;
                let none = self.every_member(&at.view, not)?;
                t(self.terms.not(none)?)
            }
            Prim::ListFind | Prim::ListPosition => {
                let view = self.view(list, span)?;
                let at = self.at_each(fl, &view, &rest[0], true, span)?;
                let holds = self.true_at(&at)?;
                let not = self.terms.not(holds)?;
                let none = self.every_member(&at.view, not)?;
                let some = self.terms.not(none)?;
                if op == Prim::ListPosition {
                    let (list, i) = (self.term(list)?, self.some(Bank::INT)?);
                    let inside = self.in_bounds(list, i)?;
                    let inside = self.terms.implies(some, inside)?;
                    self.fact(inside, Since::Always);
                    self.unknowns += 1;
                    return self.option(ty, some, i);
                }
                let keep = self.terms.and(&[at.view.keep, holds])?;
                let found = self.list_of(&View { keep, ..at.view })?;
                let zero = self.terms.int(0)?;
                let item = self.terms.item(found, zero)?;
                let has = self.terms.has(found, item)?;
                let has = self.terms.implies(some, has)?;
                self.fact(has, Since::Always);
                self.option(ty, some, item)
            }
            Prim::ListSum => {
                let view = self.view(list, span)?;
                t(self.sum_of(fl, &view, view.item, span)?)
            }
            Prim::ListSumBy => {
                let view = self.view(list, span)?;
                let at = self.at_each(fl, &view, &rest[0], false, span)?;
                let weight = self.value_at(&at, Bank::INT)?;
                t(self.sum_of(fl, &at.view, weight, span)?)
            }
            Prim::ListMin | Prim::ListMax | Prim::ListMinBy | Prim::ListMaxBy => {
                if let Some(f) = rest.first() {
                    let view = self.view(list, span)?;
                    self.at_each(fl, &view, f, false, span)?;
                }
                let list = self.term(list)?;
                let (size, one) = (self.size(list)?, self.terms.int(1)?);
                let some = self.terms.le(one, size)?;
                let name = if matches!(op, Prim::ListMin | Prim::ListMinBy) { "min" } else { "max" };
                self.or_fail(fl, some, Kind::Key, span, name)?;
                let sort = self.sorts.sort(&mut self.terms, ty)?;
                let found = if rest.is_empty() { self.primitive(op, &[list], types, ty)? } else { self.unknown(sort)? };
                let has = self.terms.has(list, found)?;
                let has = self.terms.implies(some, has)?;
                self.fact(has, Since::Always);
                if rest.is_empty() && sort == Bank::INT {
                    self.each_of(list, |s, x| {
                        Ok(if op == Prim::ListMin { s.terms.le(found, x)? } else { s.terms.le(x, found)? })
                    })?;
                }
                t(found)
            }
            Prim::ListContains => {
                let (list, x) = (self.term(list)?, self.term(&rest[0])?);
                t(self.terms.has(list, x)?)
            }
            Prim::ListDistinct => {
                let list = self.term(list)?;
                let new = self.primitive(op, &[list], types, ty)?;
                self.each_of(new, |s, x| Ok(s.terms.has(list, x)?))?;
                self.each_of(list, |s, x| Ok(s.terms.has(new, x)?))?;
                self.no_longer(new, list)?;
                t(new)
            }
            Prim::ListSort | Prim::ListSortBy | Prim::ListReversed => {
                // Which order: by the operation and, of a key function, by nothing that two calls share.
                let mut order = vec![self.terms.int(op as i128)?];
                if op == Prim::ListSortBy {
                    let view = self.view(list, span)?;
                    self.at_each(fl, &view, &rest[0], false, span)?;
                    order.push(self.unknown(Bank::INT)?);
                }
                if let Some(desc) = rest.last().filter(|_| op != Prim::ListReversed) {
                    order.push(self.term(desc)?);
                }
                let list = self.term(list)?;
                let args: Vec<TermId> = std::iter::once(list).chain(order).collect();
                t(self.terms.coll(Coll::Order, &args, self.terms.bank.sort_of(list)?)?)
            }
            Prim::ListTake | Prim::ListDrop => {
                let (list, n) = (self.term(list)?, self.term(&rest[0])?);
                let zero = self.terms.int(0)?;
                let enough = self.terms.le(zero, n)?;
                let end = End::Stop { code: "E-CLAIM", span, says: format!("`{}` takes", op.name()) };
                self.claim(fl, enough, Kind::Need, span, end, op.name())?;
                let new = self.primitive(op, &[list, n], types, ty)?;
                self.each_of(new, |s, x| Ok(s.terms.has(list, x)?))?;
                let (size, all) = (self.size(new)?, self.size(list)?);
                let short = self.terms.le(all, n)?;
                let expected = if op == Prim::ListTake {
                    self.terms.ite(short, all, n)?
                } else {
                    let left = self.terms.sub(all, n)?;
                    self.terms.ite(short, zero, left)?
                };
                let same = self.terms.eq(size, expected)?;
                let same = self.terms.implies(enough, same)?;
                self.fact(same, Since::Always);
                t(new)
            }
            Prim::ListZip => {
                let (a, b) = (self.term(list)?, self.term(&rest[0])?);
                let (n, m) = (self.size(a)?, self.size(b)?);
                let even = self.terms.eq(n, m)?;
                let failure = self.sorts.failure(&mut self.terms, "Uneven", &[], &[])?;
                self.leave_unless(fl, even, failure, true)?;
                let new = self.primitive(op, &[a, b], types, ty)?;
                let size = self.size(new)?;
                let same = self.terms.eq(size, n)?;
                let same = self.terms.implies(even, same)?;
                self.fact(same, Since::Always);
                let pair = self.terms.bank.cons_of(self.sort_of_items(new, span)?)?[0];
                self.each_of(new, |s, x| {
                    let (left, right) = (s.terms.sel(pair, 0, x)?, s.terms.sel(pair, 1, x)?);
                    let both = [s.terms.has(a, left)?, s.terms.has(b, right)?];
                    Ok(s.terms.and(&both)?)
                })?;
                t(new)
            }
            Prim::ListJoin => {
                let args = [self.term(list)?, self.term(&rest[0])?];
                let text = self.primitive(op, &args, types, ty)?;
                self.sized(text)?;
                t(text)
            }
            Prim::ListConcat => {
                let (a, b) = (self.term(list)?, self.term(&rest[0])?);
                t(self.terms.concat(a, b)?)
            }
            Prim::ListPush => {
                let (list, x) = (self.term(list)?, self.term(&rest[0])?);
                t(self.terms.push(list, x)?)
            }
            Prim::ListInsert => {
                let (list, at, x) = (self.term(list)?, self.term(&rest[0])?, self.term(&rest[1])?);
                let (size, zero) = (self.size(list)?, self.terms.int(0)?);
                let there = [self.terms.le(zero, at)?, self.terms.le(at, size)?];
                let there = self.terms.and(&there)?;
                self.or_fail(fl, there, Kind::Key, span, "insert")?;
                let new = self.terms.coll(Coll::Insert, &[list, at, x], self.terms.bank.sort_of(list)?)?;
                t(self.where_there(there, new, list)?)
            }
            Prim::ListRemove => {
                let (list, at) = (self.term(list)?, self.term(&rest[0])?);
                let there = self.in_bounds(list, at)?;
                self.or_fail(fl, there, Kind::Key, span, "remove")?;
                self.item_at(list, at)?;
                let new = self.terms.coll(Coll::Without, &[list, at], self.terms.bank.sort_of(list)?)?;
                self.each_of(new, |s, x| Ok(s.terms.has(list, x)?))?;
                t(self.where_there(there, new, list)?)
            }
            Prim::ListFlatMap | Prim::ListFold | Prim::ListGroupBy => {
                if op != Prim::ListFold {
                    let view = self.view(list, span)?;
                    self.at_each(fl, &view, &rest[0], false, span)?;
                }
                lost(span, format!("`{}`", op.name()))
            }
            _ => lost(span, format!("`{}`", op.name())),
        }
    }

    /// The list an operation made at a place, where there is one. What `term.rs` says of such a list (one item fewer, say)
    /// is said of these places only, and a run that failed for want of one goes on elsewhere: there it is the old list.
    pub(super) fn where_there(&mut self, there: TermId, new: TermId, old: TermId) -> R {
        Ok(self.terms.ite(there, new, old)?)
    }

    /// `Some(x)` where `there`, else `none`.
    pub(super) fn option(&mut self, ty: &LTy, there: TermId, x: TermId) -> R<Sv<'l>> {
        let some = self.sorts.con(&mut self.terms, ty, spec_lang_ir::SOME_TAG)?;
        let none = self.sorts.con(&mut self.terms, ty, spec_lang_ir::NONE_TAG)?;
        let (some, none) = (self.terms.con(some, &[x])?, self.terms.con(none, &[])?);
        Ok(Sv::T(self.terms.ite(there, some, none)?))
    }

    /// `a` has no more members than `b`.
    pub(super) fn no_longer(&mut self, a: TermId, b: TermId) -> R<()> {
        let (a, b) = (self.size(a)?, self.size(b)?);
        let less = self.terms.le(a, b)?;
        self.fact(less, Since::Always);
        Ok(())
    }

    pub(super) fn set_or_map(
        &mut self,
        fl: &mut Flow<'l>,
        op: Prim,
        args: &[TermId],
        ty: &LTy,
        span: Span,
    ) -> R<Sv<'l>> {
        let t = |t: TermId| Ok(Sv::T(t));
        match (op, args) {
            (Prim::SetSize | Prim::MapSize, &[m]) => t(self.size(m)?),
            (Prim::SetContains | Prim::MapHas, &[m, x]) => t(self.terms.has(m, x)?),
            (Prim::SetList | Prim::MapKeys, &[m]) => Ok(Sv::View(Rc::new(self.members(m)?))),
            (Prim::MapValues, &[m]) => {
                let view = self.members(m)?;
                Ok(Sv::View(Rc::new(View { item: view.held[0], ..view })))
            }
            (Prim::MapGet, &[m, k]) => {
                let (there, x) = (self.terms.has(m, k)?, self.terms.get(m, k)?);
                self.option(ty, there, x)
            }
            (Prim::MapIndex, &[m, k]) => {
                let there = self.terms.has(m, k)?;
                self.or_fail(fl, there, Kind::Key, span, "[]")?;
                t(self.terms.get(m, k)?)
            }
            (Prim::SetRemove | Prim::MapRemove, &[m, k]) => t(self.terms.remove(m, k)?),
            (Prim::SetInsert, &[m, x]) => t(self.terms.store(m, x, self.sorts.unit)?),
            (Prim::SetOfList, &[list]) => {
                let sort = self.sorts.sort(&mut self.terms, ty)?;
                if let Some(items) = self.items_of(list)? {
                    let mut set = self.terms.empty(sort)?;
                    for x in items {
                        set = self.terms.store(set, x, self.sorts.unit)?;
                    }
                    return t(set);
                }
                let set = self.terms.coll(Coll::SetOf, &[list], sort)?;
                self.no_longer(set, list)?;
                t(set)
            }
            (Prim::SetUnion | Prim::SetDifference, &[a, b]) => {
                let union = op == Prim::SetUnion;
                if let Some(items) = self.items_of(b)? {
                    let mut set = a;
                    for x in items {
                        set = if union {
                            self.terms.store(set, x, self.sorts.unit)?
                        } else {
                            self.terms.remove(set, x)?
                        };
                    }
                    return t(set);
                }
                let coll = if union { Coll::Union } else { Coll::Difference };
                let set = self.terms.coll(coll, &[a, b], self.terms.bank.sort_of(a)?)?;
                let (n, x, y) = (self.size(set)?, self.size(a)?, self.size(b)?);
                let sum = if union { self.terms.add(x, y)? } else { x };
                let most = self.terms.le(n, sum)?;
                let least = if union {
                    let both = [self.terms.le(x, n)?, self.terms.le(y, n)?];
                    self.terms.and(&both)?
                } else {
                    let left = self.terms.sub(x, y)?;
                    self.terms.le(left, n)?
                };
                self.fact(most, Since::Always);
                self.fact(least, Since::Always);
                t(set)
            }
            _ => lost(span, format!("`{}`", op.name())),
        }
    }

    // ---- ranges

    /// The ends of a range, the last one inside.
    fn ends(&mut self, range: TermId) -> R<(TermId, TermId)> {
        let con = self.terms.bank.cons_of(self.terms.bank.sort_of(range)?)?[0];
        let (lo, hi) = (self.terms.sel(con, 0, range)?, self.terms.sel(con, 1, range)?);
        let inclusive = self.terms.sel(con, 2, range)?;
        let before = self.terms.add_int(hi, -1)?;
        Ok((lo, self.terms.ite(inclusive, hi, before)?))
    }

    pub(super) fn range_prim(&mut self, fl: &mut Flow<'l>, op: Prim, args: &[TermId], span: Span) -> R<Sv<'l>> {
        let con = self.terms.bank.cons_of(self.terms.bank.sort_of(args[0])?)?[0];
        if self.terms.bank.fields_of(con)?[0] != Bank::INT {
            return lost(span, "a range of what is no whole number");
        }
        match (op, args) {
            (Prim::RangeHas, &[range, x]) => {
                let (lo, hi) = self.ends(range)?;
                let both = [self.terms.le(lo, x)?, self.terms.le(x, hi)?];
                Ok(Sv::T(self.terms.and(&both)?))
            }
            (Prim::RangeSize, &[range]) => {
                let (lo, hi) = self.ends(range)?;
                let far = self.terms.sub(hi, lo)?;
                let size = self.terms.add_int(far, 1)?;
                let bound = self.terms.int(FITS)?;
                let fits = self.terms.le(size, bound)?;
                let end = End::Stop { code: "E-RUNTIME", span, says: "beyond".into() };
                self.claim(fl, fits, Kind::Fits, span, end, "size")?;
                let (zero, some) = (self.terms.int(0)?, self.terms.le(lo, hi)?);
                Ok(Sv::T(self.terms.ite(some, size, zero)?))
            }
            (Prim::RangeList, &[range]) => {
                let (lo, hi) = self.ends(range)?;
                let most = self.terms.add_int(lo, RANGE_LIMIT)?;
                let short = self.terms.le(hi, most)?;
                let end = End::Stop { code: "E-RUNTIME", span, says: "a range of more than".into() };
                self.claim(fl, short, Kind::Room, span, end, "range")?;
                let unit = self.terms.bank.sort_of(self.sorts.unit)?;
                let set = self.terms.bank.sort(Sort::Map(Bank::INT, unit))?;
                let set = self.terms.coll(Coll::Range, &[lo, hi], set)?;
                Ok(Sv::View(Rc::new(self.members(set)?)))
            }
            _ => lost(span, format!("`{}`", op.name())),
        }
    }
}

/// The most numbers a range is made a list of, less one.
const RANGE_LIMIT: i128 = 10_000_000;
