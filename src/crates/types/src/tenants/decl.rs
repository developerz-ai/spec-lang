//! All that a declaration has, part by part, in the order in which a call comes to it.
//!
//! Every struct is taken apart without `..`: a part that is new does not compile until it stands here, walked or named with
//! the reason why nobody learns anything by it.

use super::Pass;
use super::body::Walk;
use super::branch::{Log, Stand};
use super::call::Known;
use super::caller::all_theirs;
use super::flow::{Flow, Val};
use super::place::Sink;
use super::term::{Facts, Naming};
use crate::ty::{Type, erase};
use spec_lang_ir::entries::Named;
use spec_lang_ir::visit::walk_expr;
use spec_lang_ir::{
    Body, Contract, DeclInfo, DeclRef, EntryMove, Exhausted, Expr, ExprKind, FnDecl, Guard, Mode, NoteUse, Param,
    Retry, RuleDecl, RuleKind, Trigger, Ty,
};
use spec_lang_syntax::Span;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

impl<'a, 'p> Walk<'a, 'p> {
    /// What is known of a call of `d` after one more reading. The last one says what is wrong, too.
    pub(super) fn read(pass: &'a mut Pass<'p>, d: DeclRef) -> Known {
        let Some((params, is_task)) = Self::parts(pass, d) else { return Known::default() };
        let env = params.iter().enumerate().map(|(i, x)| (x.name.as_str(), Val::param(i))).collect();
        let naming = Naming { by_name: pass.by_name.clone(), theirs: all_theirs(pass, params) };
        let stand = Stand {
            env,
            facts: Facts::called(Rc::new(naming)),
            log: Log::default(),
            hang: Flow::default(),
            left: Flow::default(),
            is_gone: false,
        };
        let mut walk = Walk {
            pass,
            decl: d,
            is_task,
            stand,
            next: 1,
            under: Flow::under(),
            caught: Vec::new(),
            halts: 0,
            gives: Vec::new(),
            ends: Vec::new(),
            olds: BTreeMap::new(),
            kinds: BTreeMap::new(),
            maps: BTreeSet::new(),
            is_unasked: true,
            asks: &[],
            unused: BTreeSet::new(),
            known: Known::default(),
            offered: Vec::new(),
            said: Vec::new(),
        };
        match d {
            DeclRef::Fn(f) => walk.func(walk.pass.p.func(f)),
            DeclRef::Rule(r) => walk.rule(d, walk.pass.p.rule(r)),
            _ => {}
        }
        walk.known
    }

    /// `None` for what is no code of the program, and for what is asked of a trace: only laws and tests do that. Those, with
    /// their `@given` and `@cases`, run for the author, who sees every row.
    fn parts(pass: &Pass<'p>, d: DeclRef) -> Option<(&'p [Param], bool)> {
        let p = pass.p;
        let (params, is_task) = match d {
            DeclRef::Fn(f) => (&p.func(f).params, false),
            DeclRef::Rule(r) => (&p.rule(r).params, p.rule(r).kind == RuleKind::Task),
            _ => return None,
        };
        let of_a_run = |t: &Type| {
            matches!(
                t,
                Type::Event(_) | Type::Reply(_) | Type::Step(_) | Type::Trace(_) | Type::World(_) | Type::Result(_)
            )
        };
        let is_asked = params.iter().any(|x| erase(p, &x.ty, &[]).any(&of_a_run));
        (!is_asked).then_some((params.as_slice(), is_task))
    }

    fn func(&mut self, d: &'p FnDecl) {
        let FnDecl {
            info,
            generics: _,
            params,
            result,
            result_own: _,
            access,
            pre,
            body,
            post,
            // They run for the author, as tests do.
            cases: _,
            // The check stage has held the body to these.
            uses: _,
            fails: _,
            triggers,
            // How long it takes is not looked at.
            budget: _,
            // It is of a `fn` that reads no state: whether a result was kept says nothing of a row.
            memo: _,
        } = d;
        self.defaults(params);
        self.notes(info);
        self.triggers(triggers);
        self.is_unasked = false;
        self.guards(access);
        self.contracts(pre, "whether the call is refused");
        self.olds(post);
        self.answer(info, params, result.as_ref(), body, post);
    }

    fn triggers(&mut self, all: &'p [Trigger]) {
        for x in all.iter().flat_map(Trigger::exprs) {
            self.kept(x, "what calls it");
        }
    }

    fn rule(&mut self, r: DeclRef, d: &'p RuleDecl) {
        let RuleDecl {
            info,
            // `is_task`.
            kind: _,
            generics: _,
            params,
            result,
            result_own: _,
            access,
            idempotent,
            pre,
            guards,
            body,
            post,
            // `entries` are those that name one; the check stage has held the body to the others, and to `fails`.
            uses: _,
            entries,
            asks,
            fails: _,
            triggers,
            retry,
            // How long it takes is not looked at.
            budget: _,
            entry_moves,
        } = d;
        self.defaults(params);
        self.notes(info);
        self.triggers(triggers);
        self.is_unasked = false;
        self.guards(access);
        if let Some(key) = idempotent {
            self.kept(key, "the key of its runs");
            self.replies(params, key.span);
        }
        self.moves(r, entry_moves);
        self.contracts(pre, "whether the call is refused");
        self.guards(guards);
        self.olds(post);
        self.asks = asks;
        for Named { text: _, label: _, place, span } in entries {
            let named = self.keys(place);
            if asks.is_empty() && named.clone().rows_only().is_empty() {
                continue;
            }
            self.stop(named, *span, "which entry it may write");
        }
        self.answer(info, params, result.as_ref(), body, post);
        for (i, x) in params.iter().enumerate() {
            let left = if x.mode == Mode::Mut { self.stand.env[i].1.all() } else { Flow::default() };
            let left = self.exported(left);
            self.known.left.push(left);
        }
        for Retry { tries: _, on: _, backoff: _, exhausted, span: _ } in retry {
            let Some(Exhausted { rule, args, span }) = exhausted else { continue };
            let args = args.iter().map(|i| i.map(|i| Val::param(i as usize))).collect();
            self.elsewhere(|w| _ = w.run_of(DeclRef::Rule(*rule), args, *span));
        }
    }

    /// A parameter that is not given is what its default is, of those before it. Whether an argument is one of its type is
    /// asked where it is given.
    fn defaults(&mut self, params: &'p [Param]) {
        for (i, x) in params.iter().enumerate() {
            let Param { name: _, mode: _, ty: _, default, labels: _, span: _ } = x;
            let flow = default.as_ref().map_or_else(Flow::default, |d| self.expr(d).all());
            self.stand.env[i].1.flow.add(flow.clone());
            self.known.defaults.push(self.exported(flow));
        }
    }

    /// What the notes of a library are given: its runtime has it, and it is nobody's there.
    fn notes(&mut self, info: &'p DeclInfo) {
        let DeclInfo {
            module: _,
            name: _,
            span: _,
            name_span: _,
            is_pub: _,
            why: _,
            why_span: _,
            uses_span: _,
            assume: _,
            // `@secret` and `@pii`, which are another pass.
            labels: _,
            place: _,
            owner: _,
            origin: _,
            words,
        } = info;
        for word in words {
            let what = format!("the note `@{}`", word.name);
            NoteUse::exprs(word).for_each(|x| self.kept(x, &what));
        }
    }

    /// `x` is evaluated before the body and kept where it is nobody's, under the name `what`.
    fn kept(&mut self, x: &'p Expr, what: &str) {
        let flow = self.expr(x).all();
        self.put(flow, &Sink::nobodys(), x.span, what);
    }

    /// What it is given is kept under its key: a second call with that gets the first one's reply, and fails `KeyReused` where
    /// it is given anything else.
    fn replies(&mut self, params: &'p [Param], at: Span) {
        for (i, x) in params.iter().enumerate() {
            let flow = self.stand.env[i].1.all();
            // One that is a row says whose it is.
            if self.pass.groups_in(&erase(self.pass.p, &x.ty, &[])).is_empty() {
                self.put(flow.clone(), &Sink::nobodys(), x.span, "what is kept under the key of its runs");
            }
            self.halt(flow, at, "whether its key was used");
        }
    }

    /// Who may make the moves of the body is asked before any guard, of the row as it is then. That it is not there is for the
    /// guards and the body to say.
    fn moves(&mut self, r: DeclRef, all: &'p [EntryMove]) {
        for EntryMove { flow, place, to: _ } in all {
            let mut edges = self.pass.p.flow(*flow).edges.iter();
            if !edges.any(|e| e.by.is_some() && e.via.is_some_and(|via| DeclRef::Rule(via) == r)) {
                continue;
            }
            let facts = self.stand.facts.clone();
            let (row, failed) = self.handled(|w| w.read_place(place).all());
            self.stand.facts = facts;
            self.halt(row.join(failed), place.span, "whether it may move");
        }
    }

    /// Who is refused learns that the condition did not hold, or could not be asked: that is one answer.
    fn guards(&mut self, guards: &'p [Guard]) {
        for Guard { cond, error, span } in guards {
            let before = self.stand.facts.clone();
            let (v, failed) = self.handled(|w| w.expr(cond));
            let is_asked = failed.is_empty();
            let flow = self.stand.facts.narrowed(v.all().join(failed), &v.truths.yes);
            let facts = std::mem::replace(&mut self.stand.facts, before);
            if is_asked {
                v.truths.no.iter().for_each(|f| self.stand.facts.learn(f));
            }
            let under = self.under.clone();
            self.under.add(flow.clone());
            let data = self.data(error);
            self.under = under;
            self.stand.facts = facts;
            self.halt(data, *span, "the refusal");
            self.halt(flow, cond.span, "whether the call is refused");
            v.truths.yes.iter().for_each(|f| self.stand.facts.learn(f));
        }
    }

    /// `what` hangs on whether each of `all` holds: it goes on only where they do.
    fn contracts(&mut self, all: &'p [Contract], what: &str) {
        for Contract { cond, span: _ } in all {
            let v = self.expr(cond);
            let flow = self.stand.facts.narrowed(v.all(), &v.truths.yes);
            self.stop(flow, cond.span, what);
            v.truths.yes.iter().for_each(|f| self.stand.facts.learn(f));
        }
    }

    /// Each `old(..)` of a `@post` is read before the body, whether the condition comes to it or not.
    fn olds(&mut self, post: &'p [Contract]) {
        let mut olds = Vec::new();
        for c in post {
            walk_expr(self.pass.p, &c.cond, &mut |x| {
                if let ExprKind::Old(before) = &x.kind {
                    olds.push(&**before);
                }
            });
        }
        for x in olds {
            let v = self.expr(x);
            self.olds.insert(x.id, v);
        }
    }

    /// The body, and what is asked of the value it gives.
    fn answer(
        &mut self,
        info: &'p DeclInfo,
        params: &'p [Param],
        result: Option<&'p Ty>,
        body: &'p Body,
        post: &'p [Contract],
    ) {
        let at = info.name_span;
        let v = match body {
            Body::Define(e) | Body::Machine(e) => {
                let v = self.body(e);
                self.known.gives(&self.stand, v.clone());
                v
            }
            Body::Declared | Body::Foreign(_) | Body::Native(_) => {
                let v = Val::of(self.not_here(params, body, at));
                self.known.value = Val::of(self.exported(v.all()));
                v
            }
        };
        if self.stand.is_gone {
            return;
        }
        if let Some(ty) = result {
            self.enters(&v, ty, at);
        }
        let mark = self.stand.env.len();
        self.stand.env.push(("result", v));
        self.contracts(post, "whether its `@post` holds");
        self.stand.env.truncate(mark);
    }

    /// A body that is not here may do anything with what it gets: give it back, keep it, stop. One that is still to be written
    /// does nothing yet.
    fn not_here(&mut self, params: &[Param], body: &Body, at: Span) -> Flow {
        let all = self.stand.env.iter().take(params.len()).fold(Flow::default(), |out, (_, v)| out.join(v.all()));
        self.known.varies = true;
        if let Body::Foreign(_) = body {
            let what = format!("`{}`, whose body is foreign", self.pass.p.info(self.decl).name);
            self.put(all.clone().join(self.total()), &Sink::nobodys(), at, &what);
            self.stop(all.clone(), at, "whether it comes back");
        }
        all
    }
}
