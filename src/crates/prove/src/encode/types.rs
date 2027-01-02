//! That a value is of a declared type, as a term: what the evaluator's `conform` answers.

use super::{Encoder, Entry, Flow, Gone, Local, Meaning, R, Since, Sv, lost};
use crate::claim::{End, Kind, Owed};
use crate::term::Terms;
use spec_lang_ir::{Date, TypeId};
use spec_lang_lir::{ClaimId, DTy, LTy, Prim, TypeDef};
use spec_lang_proof::{Bank, Op, Sort, TermId};
use spec_lang_syntax::Span;
use std::collections::BTreeSet;
use std::rc::Rc;

impl<'l> Encoder<'l> {
    /// A value has to be of a declared type here.
    pub(super) fn owed(&mut self, fl: &Flow<'l>, v: TermId, t: &DTy, span: Span, end: End, name: &str) -> R<()> {
        if self.says_nothing(t) {
            return Ok(());
        }
        let goal = self.conform(v, t)?;
        self.claim(fl, goal, Kind::Type, span, end, name)
    }

    /// A value that nobody worked out is of a declared type, on a run that comes here: whoever gave it was held to that.
    /// Not on any other, for a type may have no value at all, and then everything would follow.
    pub(super) fn is_known(&mut self, fl: &Flow<'l>, v: TermId, t: &DTy) -> R<()> {
        let (path, term) = self.of_its_type(fl, v, t)?;
        if term != Terms::TRUE {
            let each = self.under.clone();
            self.log.push(Entry::Fact { term, path: vec![path], since: Since::Always, each, owed: None, at: self.now });
        }
        Ok(())
    }

    /// The same of what the declaration at `span` gave, which answers for it.
    pub(super) fn gave(&mut self, fl: &Flow<'l>, v: TermId, t: &DTy, span: Span) -> R<()> {
        let (path, term) = self.of_its_type(fl, v, t)?;
        if term != Terms::TRUE {
            let (each, owed) = (self.under.clone(), Some(Owed { at: Some(span), end: End::of_result(span) }));
            self.log.push(Entry::Fact { term, path: vec![path], since: Since::Here, each, owed, at: self.now });
        }
        Ok(())
    }

    /// When a run is here, and that the value is of its type then.
    fn of_its_type(&mut self, fl: &Flow<'l>, v: TermId, t: &DTy) -> R<(TermId, TermId)> {
        let is = self.conform(v, t)?;
        let here = self.here(fl)?;
        Ok((here, self.terms.implies(here, is)?))
    }

    /// Whether every value conforms: no range, no date, no length and no claim anywhere inside.
    pub(super) fn says_nothing(&self, t: &DTy) -> bool {
        self.trivial(t, &mut Vec::new())
    }

    fn trivial(&self, t: &DTy, seen: &mut Vec<TypeId>) -> bool {
        match t {
            DTy::Range { .. }
            | DTy::Between { .. }
            | DTy::FloatRange { .. }
            | DTy::Len { .. }
            | DTy::Array(..)
            | DTy::Date
            | DTy::Where(..) => false,
            DTy::Named(id) => {
                let d = self.lir.ty(*id);
                if d.builtin || seen.contains(id) {
                    return true;
                }
                seen.push(*id);
                match &d.def {
                    TypeDef::Alias { of } => self.trivial(of, seen),
                    TypeDef::Record { fields } => fields.iter().all(|f| self.trivial(&f.check, seen)),
                    TypeDef::Sum { variants } => {
                        variants.iter().flat_map(|v| &v.fields).all(|f| self.trivial(&f.check, seen))
                    }
                    TypeDef::RuleSet { .. } | TypeDef::Template => true,
                }
            }
            DTy::Unit
            | DTy::Bool
            | DTy::Int
            | DTy::Text
            | DTy::Time
            | DTy::Decimal { .. }
            | DTy::Exact
            // Whatever has the type is one that fits: a number that does not has stopped the run where it was made.
            | DTy::Word(_)
            | DTy::Id(_)
            | DTy::Url
            | DTy::Token
            | DTy::Regex
            | DTy::Float
            | DTy::Bytes
            | DTy::Data
            // Of a `Bool` or a word.
            | DTy::Atomic(_)
            | DTy::Func(..)
            | DTy::Trace(_)
            | DTy::Unchecked(_) => true,
            DTy::Qty(..) | DTy::Option(_) | DTy::List(_) | DTy::Set(_) | DTy::Map(..) | DTy::Tuple(_) => {
                t.inside().into_iter().all(|t| self.trivial(t, seen))
            }
        }
    }

    /// States of `seen` that it is some of the rows of a state: each stands in `all` under the same key, as it is there, and
    /// they are no more. What the type of the state asks of the whole of them is known of `seen` as far as that shows it:
    /// `self.size <= 9` of some of the rows, and not `self.size >= 1`.
    pub(super) fn some_rows_of(&mut self, seen: TermId, all: TermId, t: &DTy) -> R<()> {
        let (few, many) = (self.size(seen)?, self.size(all)?);
        let no_more = self.terms.le(few, many)?;
        self.fact(no_more, Since::Always);
        self.each_of(seen, |s, key| {
            let there = s.terms.has(all, key)?;
            let (row, in_all) = (s.terms.get(seen, key)?, s.terms.get(all, key)?);
            let same = s.terms.eq(row, in_all)?;
            Ok(s.terms.and(&[there, same])?)
        })?;
        let each = self.of_each(t).clone();
        self.typed(seen, &each)
    }

    /// What a type asks of each entry of a map, without what it asks of all of them together.
    fn of_each<'a>(&self, t: &'a DTy) -> &'a DTy
    where
        'l: 'a,
    {
        match t {
            DTy::Where(of, _) | DTy::Len { of, .. } => self.of_each(of),
            DTy::Named(id) => match &self.lir.ty(*id).def {
                TypeDef::Alias { of } => self.of_each(of),
                _ => t,
            },
            _ => t,
        }
    }

    /// `v` is of the type `t`: ranges, lengths and claims, in it and in all it holds.
    pub(super) fn conform(&mut self, v: TermId, t: &DTy) -> R {
        if self.says_nothing(t) {
            return Ok(Terms::TRUE);
        }
        let key = (v, t.clone());
        if let Some(&known) = self.stated.conforming.get(&key) {
            return Ok(known);
        }
        let term = self.conform_kind(v, t)?;
        self.stated.conforming.insert(key, term);
        Ok(term)
    }

    fn inside(&mut self, lo: i128, v: TermId, hi: i128, inclusive: bool) -> R {
        let (lo, hi) = (self.terms.int(lo)?, self.terms.int(hi)?);
        let above = self.terms.le(lo, v)?;
        let below = if inclusive { self.terms.le(v, hi)? } else { self.terms.less(v, hi)? };
        Ok(self.terms.and(&[above, below])?)
    }

    fn conform_kind(&mut self, v: TermId, t: &DTy) -> R {
        match t {
            DTy::Range { lo, hi, inclusive } => self.inside(*lo, v, *hi, *inclusive),
            // The days of the calendar.
            DTy::Date => self.inside(Date::FIRST.days(), v, Date::LAST.days(), true),
            DTy::Between { of, lo, hi, inclusive } => {
                let all = [self.conform(v, of)?, self.inside(*lo, v, *hi, *inclusive)?];
                Ok(self.terms.and(&all)?)
            }
            DTy::Len { of, lo, hi } => {
                let inside = self.conform(v, of)?;
                let size = match self.terms.bank.sort_at(self.terms.bank.sort_of(v)?)? {
                    Sort::Seq(_) | Sort::Map(..) => self.size(v)?,
                    _ if self.terms.bank.sort_of(v)? == self.sorts.text => self.size_of_text(v)?,
                    _ => return self.is_of(v, t),
                };
                let within = self.terms.between(i128::from(*lo), size, i128::from(*hi))?;
                Ok(self.terms.and(&[inside, within])?)
            }
            DTy::Array(t, n) => {
                let n = i128::from(*n);
                let size = self.size(v)?;
                let size = self.terms.between(n, size, n)?;
                let items = self.conform(v, &DTy::List(t.clone()))?;
                Ok(self.terms.and(&[size, items])?)
            }
            DTy::Where(base, claim) => {
                let base = self.conform(v, base)?;
                let holds = self.meets(v, *claim)?;
                Ok(self.terms.and(&[base, holds])?)
            }
            DTy::Qty(t, _) => self.conform(v, t),
            DTy::Option(x) => {
                let whole = self.terms.bank.sort_of(v)?;
                let some = self.terms.bank.cons_of(whole)?[spec_lang_ir::SOME_TAG as usize];
                let (is, inner) = (self.terms.is(some, v)?, self.terms.sel(some, 0, v)?);
                let inner = self.conform(inner, x)?;
                Ok(self.terms.implies(is, inner)?)
            }
            DTy::Tuple(ts) => {
                let con = self.terms.bank.cons_of(self.terms.bank.sort_of(v)?)?[0];
                let mut all = Vec::new();
                for (i, t) in (0..).zip(ts) {
                    let part = self.terms.sel(con, i, v)?;
                    all.push(self.conform(part, t)?);
                }
                Ok(self.terms.and(&all)?)
            }
            DTy::List(t) | DTy::Set(t) => {
                let Some(items) = self.items_of(v)? else {
                    return self.every(v, |s, x, _| s.conform(x, t));
                };
                let mut all = Vec::new();
                for x in items {
                    all.push(self.conform(x, t)?);
                }
                Ok(self.terms.and(&all)?)
            }
            DTy::Map(k, e) => self.every(v, |s, x, held| {
                let key = s.conform(x, k)?;
                let value = match held {
                    Some(held) => s.conform(held, e)?,
                    None => Terms::TRUE,
                };
                Ok(s.terms.and(&[key, value])?)
            }),
            DTy::Named(id) => {
                let d = self.lir.ty(*id);
                match &d.def {
                    TypeDef::Alias { of } => self.conform(v, of),
                    TypeDef::Record { .. } | TypeDef::Sum { .. } if d.recursive => {
                        // Of a value whose own constructor shows, one level; of another, a name for it until somebody looks
                        // into the value ([`Self::opens`]).
                        if matches!(self.terms.op(v)?.op, Op::Con(_)) {
                            return self.fields_conform(v, *id);
                        }
                        self.is_of(v, t)
                    }
                    TypeDef::Record { .. } | TypeDef::Sum { .. } => self.fields_conform(v, *id),
                    TypeDef::RuleSet { .. } | TypeDef::Template => Ok(Terms::TRUE),
                }
            }
            DTy::FloatRange { .. } => self.is_of(v, t),
            DTy::Unit
            | DTy::Bool
            | DTy::Int
            | DTy::Text
            | DTy::Time
            | DTy::Decimal { .. }
            | DTy::Exact
            | DTy::Word(_)
            | DTy::Id(_)
            | DTy::Url
            | DTy::Token
            | DTy::Regex
            | DTy::Float
            | DTy::Bytes
            | DTy::Data
            // Of a `Bool` or a word.
            | DTy::Atomic(_)
            | DTy::Func(..)
            | DTy::Trace(_)
            | DTy::Unchecked(_) => Ok(Terms::TRUE),
        }
    }

    /// "It is of the type `t`", of which nothing more is said.
    fn is_of(&mut self, v: TermId, t: &DTy) -> R {
        self.means(Meaning::Is(t.clone()), &[v], Bank::BOOL)
    }

    /// The fields of a record or a sum are of their types.
    fn fields_conform(&mut self, v: TermId, id: TypeId) -> R {
        let whole = LTy::Named(self.lir.values_of(id));
        let mut all = Vec::new();
        match &self.lir.ty(id).def {
            TypeDef::Record { fields } => {
                let con = self.sorts.con(&mut self.terms, &whole, 0)?;
                for (i, f) in (0..).zip(fields) {
                    let part = self.terms.sel(con, i, v)?;
                    all.push(self.conform(part, &f.check)?);
                }
            }
            TypeDef::Sum { variants } => {
                for (tag, variant) in (0..).zip(variants) {
                    let con = self.sorts.con(&mut self.terms, &whole, tag)?;
                    let is = self.terms.is(con, v)?;
                    if is == Terms::FALSE {
                        continue;
                    }
                    let mut fields = Vec::new();
                    for (i, f) in (0..).zip(&variant.fields) {
                        let part = self.terms.sel(con, i, v)?;
                        fields.push(self.conform(part, &f.check)?);
                    }
                    let fields = self.terms.and(&fields)?;
                    all.push(self.terms.implies(is, fields)?);
                }
            }
            TypeDef::Alias { .. } | TypeDef::RuleSet { .. } | TypeDef::Template => {}
        }
        Ok(self.terms.and(&all)?)
    }

    /// What it means that a value of a type that can hold itself is of it, one level down.
    fn unfold(&mut self, v: TermId, id: TypeId) -> R<()> {
        if self.says_nothing(&DTy::Named(id))
            || !self.stated.unfolded_types.insert((v, id))
            || self.stated.unfolded_types.len() > 200
        {
            return Ok(());
        }
        let is = self.is_of(v, &DTy::Named(id))?;
        let fields = self.fields_conform(v, id)?;
        let same = self.terms.eq(is, fields)?;
        self.fact(same, Since::Always);
        Ok(())
    }

    /// Somebody looks into `v`: what its type says of its parts is wanted.
    pub(super) fn opens(&mut self, v: TermId, t: &LTy) -> R<()> {
        match t {
            LTy::Named(id) if self.lir.ty(*id).recursive => self.unfold(v, *id),
            _ => Ok(()),
        }
    }

    /// `f` of every member of a collection, and of the value at it where it is a map.
    fn every(&mut self, of: TermId, f: impl FnOnce(&mut Self, TermId, Option<TermId>) -> R) -> R {
        let (member, map) = match *self.terms.bank.sort_at(self.terms.bank.sort_of(of)?)? {
            Sort::Map(k, _) => (k, true),
            Sort::Seq(e) => (e, false),
            _ => return Err(Gone::Fault(spec_lang_proof::Fault::IllSorted)),
        };
        let x = self.terms.var(member)?;
        self.under.push(x);
        let held = if map { Some(self.terms.get(of, x)?) } else { None };
        let r = f(self, x, held);
        self.under.pop();
        let r = r?;
        let there = self.terms.has(of, x)?;
        let r = self.terms.implies(there, r)?;
        Ok(self.terms.forall(x, r)?)
    }

    /// The items of a list or a set written out in the program.
    pub(super) fn items_of(&self, of: TermId) -> R<Option<Vec<TermId>>> {
        let mut items = Vec::new();
        let mut at = of;
        loop {
            let term = self.terms.op(at)?;
            match (&term.op, &term.args[..]) {
                (Op::Empty(_), _) => {
                    items.reverse();
                    return Ok(Some(items));
                }
                (Op::Push, &[before, x]) | (Op::Store, &[before, x, _]) => {
                    items.push(x);
                    at = before;
                }
                _ => return Ok(None),
            }
        }
    }

    /// Whether a value meets a `where` claim: it is true, and nothing in it fails or stops.
    pub(super) fn meets(&mut self, v: TermId, claim: ClaimId) -> R {
        let c = self.lir.claim(claim);
        let (path, own, handled) = (std::mem::take(&mut self.path), self.own, self.handled);
        let asked = self.asked.replace(Vec::new());
        let (calls, log) = (self.calls.len(), self.log.len());
        let own_self = Local { name: Rc::from("self"), value: Sv::T(v), check: None };
        let mut fl = Flow {
            live: Terms::TRUE,
            locals: vec![own_self],
            world: Vec::new(),
            fails: Vec::new(),
            returns: Vec::new(),
        };
        let holds = self.value(&mut fl, &c.body);
        self.path = path;
        (self.own, self.handled) = (own, handled);
        self.calls.truncate(calls);
        let asked = std::mem::replace(&mut self.asked, asked).unwrap_or_default();
        match holds {
            Ok(None) => Ok(Terms::FALSE),
            Ok(Some(holds)) => {
                let mut all = asked;
                all.extend([fl.live, holds]);
                Ok(self.terms.and(&all)?)
            }
            // A name for it: two values that are equal meet it both or neither.
            Err(Gone::Lost { .. }) => {
                self.log.truncate(log);
                self.means(Meaning::Claim(claim), &[v], Bank::BOOL)
            }
            Err(fault) => Err(fault),
        }
    }

    /// The number of members of a collection, or characters of a text.
    pub(super) fn size(&mut self, of: TermId) -> R {
        let size = self.terms.size(of)?;
        self.counts(size, of)?;
        Ok(size)
    }

    /// `size`: how many there are in `of`, a collection or a text, or how many of its members are kept, each once. That is
    /// never below 0. That no machine holds more than an address can say is known of what every run begins with, and of
    /// nothing else: the terms have a size for a list that no run makes as well, `(0..<k).list` in a branch that is not
    /// taken, or in the claim of a type whose value is not there.
    pub(super) fn counts(&mut self, size: TermId, of: TermId) -> R<()> {
        let zero = self.terms.int(0)?;
        let least = self.terms.le(zero, size)?;
        self.fact(least, Since::Always);
        let most = self.terms.int(1 << 64)?;
        if self.is_begun_with(of)? {
            let most = self.terms.le(size, most)?;
            self.fact(most, Since::Machine);
            return Ok(());
        }
        // The size of what is put together is a sum. Asked is the collection: a part of the sum may be any number.
        let (mut parts, mut seen) = (vec![of], BTreeSet::new());
        while let Some(part) = parts.pop() {
            if !seen.insert(part) {
                continue;
            }
            let term = self.terms.op(part)?.clone();
            match (term.op, &term.args[..]) {
                (Op::Concat, all) | (Op::Ite, [_, all @ ..]) => parts.extend(all),
                (Op::Push | Op::Store | Op::Remove, &[before, ..]) => parts.push(before),
                _ if part != of && self.is_begun_with(part)? => {
                    let size = self.terms.size(part)?;
                    let most = self.terms.le(size, most)?;
                    self.fact(most, Since::Machine);
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// An argument of the declaration that is looked at, a state as its run finds it, or a field of such a record. Nothing
    /// that lies in one and need not be there: no item, no value of an `Option`, no field of a variant.
    fn is_begun_with(&self, mut v: TermId) -> R<bool> {
        while !self.inputs.args.contains(&v) && !self.inputs.world.contains(&v) {
            let term = self.terms.op(v)?;
            let (Op::Sel(..), &[whole]) = (&term.op, &term.args[..]) else { return Ok(false) };
            if self.terms.bank.cons_of(self.terms.bank.sort_of(whole)?)?.len() != 1 {
                return Ok(false);
            }
            v = whole;
        }
        Ok(true)
    }

    pub(super) fn size_of_text(&mut self, text: TermId) -> R {
        let of = crate::value::ground(&self.sorts, &self.terms, text);
        if let Some(crate::value::Val::Text(t)) = of {
            return Ok(self.terms.int(t.chars().count() as i128)?);
        }
        let term = self.terms.op(text)?.clone();
        if term.op == Op::Ite {
            let (a, b) = (self.size_of_text(term.args[1])?, self.size_of_text(term.args[2])?);
            return Ok(self.terms.ite(term.args[0], a, b)?);
        }
        let size = self.means(Meaning::Prim(Prim::TextSize, vec![LTy::Text], LTy::Int), &[text], Bank::INT)?;
        self.counts(size, text)?;
        Ok(size)
    }

    /// The size of a text that was made just now is of interest: say what is known of it.
    pub(super) fn sized(&mut self, text: TermId) -> R<()> {
        self.size_of_text(text).map(|_| ())
    }

    pub(super) fn joined(&mut self, parts: &[TermId]) -> R {
        let mut texts: Vec<TermId> = Vec::new();
        for &p in parts {
            use crate::value::{Val, ground};
            let known = ground(&self.sorts, &self.terms, p);
            let last = texts.last().and_then(|&l| ground(&self.sorts, &self.terms, l));
            match (last, known) {
                (_, Some(Val::Text(t))) if t.is_empty() => {}
                (Some(Val::Text(a)), Some(Val::Text(b))) => {
                    texts.pop();
                    texts.push(self.sorts.literal(&mut self.terms, &format!("{a}{b}"))?);
                }
                _ => texts.push(p),
            }
        }
        match texts[..] {
            [] => Ok(self.sorts.literal(&mut self.terms, "")?),
            [one] => Ok(one),
            _ => {
                let whole = self.means(Meaning::Joined, &texts, self.sorts.text)?;
                let mut sum = self.terms.int(0)?;
                for t in texts {
                    let size = self.size_of_text(t)?;
                    sum = self.terms.add(sum, size)?;
                }
                let size = self.size_of_text(whole)?;
                let same = self.terms.eq(size, sum)?;
                self.fact(same, Since::Always);
                Ok(whole)
            }
        }
    }

    pub(super) fn sort_of_items(&self, of: TermId, span: Span) -> R<spec_lang_proof::SortId> {
        match *self.terms.bank.sort_at(self.terms.bank.sort_of(of)?)? {
            Sort::Seq(e) | Sort::Map(e, _) => Ok(e),
            _ => lost(span, "the items of no collection"),
        }
    }
}
