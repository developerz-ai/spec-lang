//! `E-PLACE-UNDO`: a rule that fails leaves the world as it was, and nobody takes back what a device was told or has
//! given away. So behind the first access of a register nothing in a rule can fail.
//!
//! One walk over the body of each rule that accesses a device, itself or through a rule it calls, in the order it runs.

use crate::dropped::Acts;
use crate::effects::Effects;
use crate::fails::Fails;
use spec_lang_diag::Diag;
use spec_lang_ir::visit::{in_expect, inside};
use spec_lang_ir::*;
use spec_lang_syntax::Span;

pub(crate) fn check_devices(acts: &Acts<'_>) -> Vec<Diag> {
    let (p, rules) = (acts.p, acts.rules);
    let mut out = Vec::new();
    if p.devices.is_empty() {
        return out;
    }
    for d in p.own() {
        let DeclRef::Rule(r) = d else { continue };
        let (Body::Define(body) | Body::Machine(body)) = &p.rule(r).body else { continue };
        let accesses = rules.get(r.index()).is_some_and(|fx| !fx.devices.is_empty());
        if accesses {
            let mut walk = Walk { p, fails: acts.fails, rules, told: None, over: false, handled: 0, out: Vec::new() };
            walk.expr(body);
            // Said once: what stands behind it has the same reason.
            out.extend(walk.out.into_iter().take(1).map(|e| e.with_decl(p.qualified(p.info(d)))));
        }
    }
    out
}

struct Walk<'p, 'a> {
    p: &'p Program,
    fails: &'a Fails<'p>,
    rules: &'a [Effects],
    /// The first access of a device on some way to here.
    told: Option<Span>,
    /// Nothing behind this point runs.
    over: bool,
    /// How many `else` and `try_call` around this point take a failure.
    handled: u32,
    out: Vec<Diag>,
}

impl<'p> Walk<'p, '_> {
    fn expr(&mut self, e: &'p Expr) {
        match &e.kind {
            ExprKind::Block(b) => self.block(b),
            ExprKind::If { cond, then, els } => {
                self.expr(cond);
                self.either(vec![&|it: &mut Self| it.expr(then), &|it: &mut Self| it.expr(els)]);
            }
            ExprKind::Match { scrutinee, arms } => {
                self.expr(scrutinee);
                let ways: Vec<_> = arms.iter().map(|a| move |it: &mut Self| it.expr(&a.value)).collect();
                self.either(ways.iter().map(|way| way as &dyn Fn(&mut Self)).collect());
            }
            ExprKind::Else { value, fallback, .. } => {
                self.handled += 1;
                self.expr(value);
                self.handled -= 1;
                self.either(vec![&|it: &mut Self| it.expr(fallback), &|_: &mut Self| {}]);
            }
            ExprKind::TryCall(call) => {
                self.handled += 1;
                self.expr(call);
                self.handled -= 1;
            }
            // A `return` in it leaves it alone.
            ExprKind::Lambda(id) => {
                let over = self.over;
                self.round(|it| match &it.p.lambda(*id).body {
                    LambdaBody::Expr(x) => it.expr(x),
                    LambdaBody::Block(b) => it.block(b),
                });
                self.over = over;
            }
            _ => {
                inside(self.p, e, &mut |x| self.expr(x));
                self.does(e);
            }
        }
    }

    /// What `e` does when its parts have their values.
    fn does(&mut self, e: &'p Expr) {
        if self.over {
            return;
        }
        if self.handled == 0
            && let Some(told) = self.told
            && self.fails.may(e)
        {
            let what = "this can fail behind an access of a device, which nobody takes back";
            let note = format!("the access is at {}: ask what can fail before it", self.p.location(told));
            self.out.push(Diag::error("E-PLACE-UNDO", e.span, what).with_note(note));
        }
        let accesses = match &e.kind {
            ExprKind::Device { .. } => true,
            ExprKind::Call { callee: Callee::Rule(r), .. } => {
                self.rules.get(r.index()).is_some_and(|fx| !fx.devices.is_empty())
            }
            _ => false,
        };
        if accesses {
            self.told.get_or_insert(e.span);
        }
        self.over |= matches!(e.kind, ExprKind::Fail(_));
    }

    fn block(&mut self, b: &'p Block) {
        b.stmts.iter().for_each(|s| self.stmt(s));
    }

    fn stmt(&mut self, s: &'p Stmt) {
        match &s.kind {
            StmtKind::Let { value: e, .. } | StmtKind::Expr(e) | StmtKind::Assert(e) => self.expr(e),
            StmtKind::Return(value) => {
                value.iter().for_each(|e| self.expr(e));
                self.over = true;
            }
            StmtKind::Match { scrutinee, arms } => {
                self.expr(scrutinee);
                let ways: Vec<_> = arms.iter().map(|a| move |it: &mut Self| it.block(&a.body)).collect();
                self.either(ways.iter().map(|way| way as &dyn Fn(&mut Self)).collect());
            }
            StmtKind::If { cond, then, els } => {
                self.expr(cond);
                self.either(vec![&|it: &mut Self| it.block(then), &|it: &mut Self| {
                    els.iter().for_each(|b| it.block(b));
                }]);
            }
            StmtKind::For { iter, body, .. } => {
                self.expr(iter);
                self.round(|it| it.block(body));
            }
            StmtKind::While { cond, body } => self.round(|it| {
                it.expr(cond);
                it.block(body);
            }),
            StmtKind::Expect { subject, expect } => {
                self.expr(subject);
                in_expect(expect, &mut |x| self.expr(x));
            }
            StmtKind::Assign { place, value } => {
                self.keys(place);
                self.expr(value);
            }
            StmtKind::Mutate { place, args, .. } => {
                self.keys(place);
                args.iter().for_each(|x| self.expr(x));
            }
            StmtKind::MemberCall { place, args, .. } => {
                self.keys(place);
                args.iter().for_each(|a| self.expr(&a.value));
            }
        }
    }

    fn keys(&mut self, place: &'p Place) {
        for step in &place.path {
            if let PlaceStep::Index(key) = step {
                self.expr(key);
            }
        }
    }

    /// One of `ways` runs. Behind them a device was accessed when it was on one that goes on.
    fn either(&mut self, ways: Vec<&dyn Fn(&mut Self)>) {
        let (told, over) = (self.told, self.over);
        let mut ends = Vec::new();
        for way in ways {
            (self.told, self.over) = (told, over);
            way(self);
            ends.push((self.told, self.over));
        }
        let goes_on = |(_, over): &&(Option<Span>, bool)| !over;
        self.told = ends.iter().filter(goes_on).find_map(|(told, _)| *told).or(told);
        self.over = !ends.is_empty() && ends.iter().all(|(_, over)| *over);
    }

    /// What may run again: its beginning stands behind its end.
    fn round(&mut self, body: impl Fn(&mut Self)) {
        let (told, over) = (self.told, self.over);
        let said = self.out.len();
        body(self);
        if self.told.is_some() && told.is_none() {
            self.out.truncate(said);
            self.over = over;
            body(self);
        }
        self.over = over;
    }
}
