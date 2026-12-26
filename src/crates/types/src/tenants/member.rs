//! Collections: which rows a filter leaves, and what an item of one is.

use super::Holds;
use super::body::Walk;
use super::expr::is_a_float;
use super::flow::{Apart, Each, Flow, Items, Val, Whose, Why};
use super::say::Mend;
use super::term::{Fact, Term};
use crate::Member;
use crate::ty::Type;
use spec_lang_ir::{CoreHead, DeclRef, Expr, ExprKind, Name, StateId, TypeId};
use spec_lang_syntax::Span;
use std::rc::Rc;

/// `recv.name(args)`: each argument with the name it is given by.
type Given<'p> = Vec<(Option<&'p str>, &'p Expr)>;

impl<'p> Walk<'_, 'p> {
    /// All the rows of the state `s`.
    pub(super) fn rows(&mut self, s: StateId, ty: TypeId, at: Span) -> Val {
        let p = self.pass.p;
        let (now, name) = (self.now(), &p.ty(ty).info.name);
        let Some((group, _)) = self.pass.of.get(&ty).copied() else { return Val::default() };
        let how = || format!("`{}` has the rows of every `{name}`", p.snippet(at));
        let path = Some(self.pass.steps.add(None, at, how));
        let mend = Some(Rc::new(Mend::behind(self.decl, s, ty, Items::Rows, at)));
        let from = Some((s, self.stand.log.entries_at(s, now), now));
        let all = Val {
            apart: Some(Apart { group, whose: Whose::Any, why: Why { ty, path, mend } }),
            each: Some(Rc::new(Each { items: Items::Rows, ty, from, known: Vec::new() })),
            at: now,
            ..Val::default()
        };
        let (facts, since) = (self.stand.facts.clone(), self.next);
        let (one, _) = self.item(&all);
        let asked = self.asked_of(s, &one);
        let asked = self.stand.facts.closed(asked, since);
        self.stand.facts = facts;
        all.with(asked)
    }

    /// `recv.name` and `recv.name(args)`.
    pub(super) fn member(&mut self, e: &'p Expr, recv: &'p Expr, name: &Name, args: Given<'p>) -> Val {
        match self.pass.typed.member(e).cloned() {
            Some(Member::Field { ty, index }) => {
                let v = self.expr(recv);
                Val { term: self.field(&v, ty, index), at: v.at, ..Val::of(v.all()) }
            }
            Some(Member::Decl(d @ (DeclRef::Fn(_) | DeclRef::Rule(_)))) => {
                let mut given = vec![Some(self.expr(recv))];
                given.extend(args.into_iter().map(|(_, x)| Some(self.expr(x))));
                self.run_of(d, given, e.span)
            }
            Some(Member::Core(head)) => self.core(e, recv, head, name.as_str(), args),
            _ => {
                let of = self.expr(recv).all();
                Val::of(of.join(self.all(args.into_iter().map(|(_, x)| x))))
            }
        }
    }

    fn core(&mut self, e: &'p Expr, recv: &'p Expr, head: CoreHead, name: &str, args: Given<'p>) -> Val {
        // One row, there or not.
        if let (ExprKind::State(s), "get", [(_, key)]) = (&recv.kind, name, args.as_slice())
            && matches!(self.pass.states[s.index()], Holds::Rows(_))
        {
            let key = self.expr(key);
            let row = self.entry(*s, &key, e.span);
            let there = key.term.map(|k| Fact::Within(k, self.those_in(*s)));
            let there = Rc::new(there.into_iter().collect());
            return Val { inside: Some(Rc::new(row.clone())), there, ..Val::of(row.all()) };
        }
        let v = self.expr(recv);
        let is_of_rows = v.each.as_ref().is_some_and(|x| x.items == Items::Rows);
        let of_items = |items| self.items_of(&v, items, e.span);
        let halts = self.halts;
        match (name, args.as_slice()) {
            ("values", []) if is_of_rows => of_items(Items::Rows),
            ("keys", []) if is_of_rows => of_items(Items::Keys),
            ("entries", []) if is_of_rows => of_items(Items::Entries),
            ("reversed" | "list", []) => v,
            ("filter", [(_, p)]) => self.filter(v, p, true),
            ("any" | "all", [(_, p)]) => {
                let found = self.filter(v, p, name == "any");
                self.stops_at(&found, halts, e.span);
                Val::of(found.all())
            }
            ("find", [(_, p)]) => {
                let kept = self.filter(v, p, true);
                self.stops_at(&kept, halts, e.span);
                let before = self.stand.facts.clone();
                let one = self.one_of_them(&kept);
                let there = Rc::new(self.stand.facts.beyond(&before));
                self.stand.facts = before;
                Val { inside: Some(Rc::new(one)), there, ..Val::of(kept.all()) }
            }
            ("sort", _) => self.sorted(v, args),
            ("take" | "drop" | "distinct", _) => {
                let more = self.all(args.into_iter().map(|(_, x)| x));
                Val { apart: None, ..v.clone() }.with(v.all()).with(more)
            }
            _ => {
                let flow = self.looked_through(&v, args);
                if name == "position" {
                    self.stops_at(&Val::of(flow.clone()), halts, e.span);
                }
                let fails = self.pass.p.core.members.get(head, name).is_some_and(|sig| !sig.fails.is_empty());
                // Each may be a number, and all of them together none.
                let fails = fails || is_a_float(self.pass.typed.ty(e)) && name == "sum";
                if fails {
                    self.halt(flow.clone(), e.span, "whether it is there");
                }
                match name {
                    // It goes on only where there is one.
                    "first" | "last" | "min" | "max" if fails && v.each.is_some() => self.one_of_them(&v).with(flow),
                    _ => Val::of(flow),
                }
            }
        }
    }

    /// It looks no further than the first of `found`: whether it comes to one behind it where the condition fails, which can
    /// happen if there was a place for that since `halts`, hangs on all of them.
    fn stops_at(&mut self, found: &Val, halts: usize, at: Span) {
        if self.halts != halts {
            self.stop(found.all(), at, "whether it comes to one where it fails");
            self.halt(found.all(), at, "whether it comes to one where it fails");
        }
    }

    fn items_of(&self, v: &Val, items: Items, at: Span) -> Val {
        let each = v.each.as_ref().map(|x| Rc::new(Each { items, ..(**x).clone() }));
        let apart = v
            .apart
            .clone()
            .map(|a| Apart { why: Why { mend: a.why.mend.as_ref().map(|m| Rc::new(m.of(items, at))), ..a.why }, ..a });
        Val { each, apart, ..v.clone() }
    }

    /// One of the items of `v` by a new name, and what it hangs on that it is there. What is known of each is known of it
    /// from here on, so it has to be there.
    pub(super) fn item(&mut self, v: &Val) -> (Val, Flow) {
        let name = self.fresh();
        let n = Term::Local(name);
        let mut item = Val { term: Some(n.clone()), at: self.now(), ..Val::default() };
        let mut here = v.flow.clone();
        if let Some(ty) = self.kind_of_items(v) {
            self.kinds.insert(name, ty);
        }
        if let Some(each) = &v.each {
            let named = |t: &Term| (*t == Term::Item).then(|| Some(n.clone()));
            each.known.iter().filter_map(|f| f.replaced(&named)).for_each(|f| self.stand.facts.learn(&f));
            let whose = self.whose_is(each, &n);
            if let (Some(rows), Some(t)) = (&v.apart, whose) {
                let whose = match &rows.whose {
                    Whose::In(_) => rows.whose.clone(),
                    Whose::Any | Whose::One(_) => self.stand.facts.whose(&t),
                };
                here.add(Flow::of(rows.group, whose, rows.why.clone()));
            }
        } else {
            here = v.all();
        }
        item.flow = here.clone();
        (item, here)
    }

    /// The field that says whose the row of the item `n` is; it is known that the row is the one in the state.
    fn whose_is(&mut self, each: &Each, n: &Term) -> Option<Term> {
        let (_, x) = *self.pass.of.get(&each.ty)?;
        let field = |of: Term, ty, i, at| Term::Field(Rc::new(of), ty, i, at);
        let p = self.pass.p;
        let entry = p.types.iter().position(|t| p.is_core(&t.info) && t.info.name == "Entry")?;
        let entry = TypeId(spec_lang_ir::next_id(entry));
        let stored = |w: &mut Self, key: Term| {
            let (s, last, read) = each.from?;
            let at = w.stand.log.field_at(each.ty, x, read);
            let keys = Term::Whole(s, w.stand.log.taken_at(s, read));
            w.stand.facts.learn(&Fact::Within(key.clone(), keys));
            Some(field(Term::Row(s, last, Rc::new(key)), each.ty, x, at))
        };
        let (whose, stored) = match each.items {
            Items::Keys => return stored(self, n.clone()),
            Items::Entries => {
                let row = field(n.clone(), entry, 1, 0);
                (field(row, each.ty, x, 0), stored(self, field(n.clone(), entry, 0, 0)))
            }
            Items::Rows => {
                let id = each.from.and_then(|(s, ..)| self.pass.keyed.get(&s).copied());
                let id = id.map(|id| field(n.clone(), each.ty, id, 0));
                (field(n.clone(), each.ty, x, 0), id.and_then(|id| stored(self, id)))
            }
        };
        if let Some(stored) = stored {
            self.stand.facts.learn(&Fact::Same(whose.clone(), stored));
        }
        Some(whose)
    }

    /// Some item of `v`, and nobody says which: made of all of them.
    pub(super) fn one_of_them(&mut self, v: &Val) -> Val {
        let (item, _) = self.item(v);
        Val { flow: v.all(), ..item }
    }

    /// The items of `v` for which `p` is `kept`.
    fn filter(&mut self, v: Val, p: &'p Expr, kept: bool) -> Val {
        let (facts, since) = (self.stand.facts.clone(), self.next);
        let (item, here) = self.item(&v);
        let n = item.term.clone();
        let whose = v.each.clone().and_then(|each| self.whose_is(&each, n.as_ref()?));
        let asked = self.beneath(here, |w| w.calls(p, vec![item]));
        let known = if kept { asked.truths.yes.clone() } else { asked.truths.no.clone() };
        let inside = self.stand.facts.with(&known);
        let mut out = v.clone();
        let mut flow = asked.all();
        if let (Some(rows), Some(t)) = (&mut out.apart, &whose) {
            // It is kept for what is in it alone.
            let own = self.stand.facts.whose(t);
            flow = flow.each(|g, w| (g != rows.group || w != own).then_some(w));
            if rows.whose == Whose::Any {
                rows.whose = match inside.set_of_theirs(rows.group, t) {
                    Some(set) => Whose::In(set.clone()),
                    None => inside.outside(Whose::One(t.clone()), since),
                };
            }
            rows.why.mend = rows.why.mend.as_ref().map(|m| Rc::new(m.asked(p, self.pass.p)));
        }
        out.flow.add(inside.closed(self.stand.facts.narrowed(flow, &known), since));
        if let (Some(each), Some(Term::Local(n))) = (&mut out.each, n) {
            let named = |t: &Term| (*t == Term::Local(n)).then_some(Some(Term::Item));
            let known = known.iter().filter_map(|f| f.replaced(&named)).filter(|f| !f.is_since(since));
            let mut each_known = each.known.clone();
            each_known.extend(known);
            *each = Rc::new(Each { known: each_known, ..(**each).clone() });
        }
        self.stand.facts = facts;
        out
    }

    fn sorted(&mut self, v: Val, args: Given<'p>) -> Val {
        let (facts, since) = (self.stand.facts.clone(), self.next);
        let mut out = v.clone();
        for (_, x) in args {
            if !self.is_function(x) {
                out.flow.add(self.expr(x).all());
                continue;
            }
            let (item, here) = self.item(&v);
            let key = self.beneath(here.clone(), |w| w.calls(x, vec![item])).all();
            // Where a row stands among others hangs on them, and that among those that are left on those alone.
            let key = key.each(|g, w| here.rows().all(|(h, whose, _)| (h, whose) != (g, &w)).then_some(w));
            out.flow.add(self.stand.facts.closed(key, since));
        }
        self.stand.facts = facts;
        out
    }

    /// What comes of all items of `v` and of what the functions among `args` make of each.
    fn looked_through(&mut self, v: &Val, args: Given<'p>) -> Flow {
        let mut out = v.all();
        let (functions, plain): (Vec<_>, Vec<_>) = args.into_iter().partition(|(_, x)| self.is_function(x));
        plain.into_iter().for_each(|(_, x)| out.add(self.expr(x).all()));
        for (_, f) in functions {
            let (facts, since) = (self.stand.facts.clone(), self.next);
            let takes = match &f.kind {
                ExprKind::Lambda(l) => self.pass.p.lambda(*l).params.len(),
                _ => 1,
            };
            // What it gives may come back to it: `fold`.
            for _ in 0..2 {
                let (item, here) = self.item(v);
                let mut given = vec![Val::of(out.clone()); takes.saturating_sub(1)];
                given.push(item);
                let flow = self.beneath(here, |w| w.calls(f, given)).all();
                let flow = self.settled(flow);
                out.add(self.stand.facts.closed(flow, since));
            }
            self.stand.facts = facts;
        }
        out
    }

    fn is_function(&self, x: &Expr) -> bool {
        matches!(self.pass.typed.ty(x), Some(Type::Func(..))) || matches!(x.kind, ExprKind::Lambda(_))
    }

    /// The function value `f`, called with `args`.
    fn calls(&mut self, f: &'p Expr, args: Vec<Val>) -> Val {
        if let ExprKind::Lambda(l) = &f.kind {
            return self.lambda(*l, args);
        }
        let given = args.iter().fold(Flow::default(), |out, v| out.join(v.all()));
        self.apply(&given);
        Val::of(self.expr(f).all().join(given))
    }

    /// Somebody calls a function value and gives it this. Which one is not known, so every one may get it.
    pub(super) fn apply(&mut self, given: &Flow) {
        let groups = self.groups_of(given);
        let before = self.pass.applied.len();
        self.pass.applied.extend(groups);
        self.pass.changed |= self.pass.applied.len() != before;
    }

    /// What a function value may be given.
    pub(super) fn applied(&mut self, at: Span) -> Flow {
        let mut out = Flow::default();
        for g in self.pass.applied.clone() {
            let path = self.pass.steps.add(None, at, || "a function may be given rows of anybody".into());
            out.add(Flow::of(g, Whose::Any, Why { ty: self.pass.groups[g].ty, path: Some(path), mend: None }));
        }
        out
    }
}
