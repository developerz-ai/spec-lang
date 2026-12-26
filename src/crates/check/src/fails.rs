//! What each `fn` and `rule` can fail with, and `E-FAIL-UNDECLARED` for a `pub` one that does not say it.

use crate::budget::at;
use crate::flows::refusals;
use spec_lang_diag::Diag;
use spec_lang_ir::visit::{block_of, exprs_of, stmts_shallow, walk_expr};
use spec_lang_ir::{
    AtomicOp, BinOp, Body, Callee, CoreHead, DeclInfo, DeclRef, ErrorRef, Expr, ExprKind, Guard, HandlerId, HandlerOp,
    MutOp, OpKind, Over, Param, Place, PlaceRoot, PlaceStep, Program, RuleDecl, RuleKind, Stmt, StmtKind,
};
use spec_lang_syntax::Span;
use spec_lang_types::{Member, Type, Typed, erase};
use std::collections::BTreeSet;

/// How expressions can end beside their value, and the calls in them whose failures nothing there handles.
#[derive(Default)]
pub(crate) struct Ends<'p> {
    names: BTreeSet<&'p str>,
    /// In a hole, or as a function does that nobody knows here.
    open: bool,
    /// Places in [`Fails::of`].
    calls: Vec<usize>,
}

pub(crate) struct Fails<'p> {
    p: &'p Program,
    typed: &'p Typed,
    /// What a call can end with, all that it calls included: the fns, then the rules, then a start of each of the rules.
    of: Vec<Ends<'p>>,
    /// What the edges of a flow can refuse of what each rule writes itself. It says so on the flow, as guards do.
    moves: Vec<BTreeSet<&'static str>>,
}

impl<'p> Fails<'p> {
    pub(crate) fn of(p: &'p Program, typed: &'p Typed) -> Self {
        let mut fails = Fails { p, typed, of: Vec::new(), moves: refusals(p) };
        let mut of: Vec<Ends<'p>> =
            p.fns.iter().map(|f| fails.own(&f.body, fails.of_fn(f), &[&f.access], &f.fails)).collect();
        of.extend(p.rules.iter().zip(&fails.moves).map(|(r, moves)| {
            let mut ends = fails.own(&r.body, fails.of_rule(r), &[&r.access, &r.guards], &r.fails);
            ends.names.extend(reused(r));
            ends.names.extend(r.budget.within.iter().filter(|w| w.over == Over::Refuse).map(|_| "Overrun"));
            ends.names.extend(moves);
            ends
        }));
        of.extend(p.rules.iter().map(|r| fails.of_start(r)));
        let mut callers = vec![Vec::new(); of.len()];
        for (i, e) in of.iter().enumerate() {
            e.calls.iter().for_each(|c| callers[*c].push(i));
        }
        let mut todo: Vec<usize> = (0..of.len()).filter(|i| of[*i].open || !of[*i].names.is_empty()).collect();
        while let Some(i) = todo.pop() {
            let (names, open) = (of[i].names.clone(), of[i].open);
            for c in &callers[i] {
                let caller = &mut of[*c];
                let before = (caller.names.len(), caller.open);
                caller.names.extend(&names);
                caller.open |= open;
                if before != (caller.names.len(), caller.open) {
                    todo.push(*c);
                }
            }
        }
        fails.of = of;
        fails
    }

    /// What a declaration with this body ends with by itself: `ends`, and what its notes say.
    fn own(&self, body: &Body, mut ends: Ends<'p>, guards: &[&'p Vec<Guard>], says: &'p [ErrorRef]) -> Ends<'p> {
        ends.open |= matches!(body, Body::Declared);
        ends.names.extend(guards.iter().flat_map(|g| g.iter()).map(|g| g.error.error.name.as_str()));
        ends.names.extend(says.iter().map(|e| e.name.as_str()));
        ends
    }

    /// What the body of a `fn` ends with, its access refusals aside. A contract that fails stops the run, which is no
    /// failure.
    fn of_fn(&self, f: &'p spec_lang_ir::FnDecl) -> Ends<'p> {
        self.look(&run(&f.params, &f.body, Vec::new()))
    }

    /// What the body of a rule ends with, its guards aside: a condition that fails gives the error of its guard. The data
    /// of that error may fail by itself, and so may the key.
    fn of_rule(&self, r: &'p RuleDecl) -> Ends<'p> {
        let data = r.guards.iter().flat_map(|g| g.error.args.iter().flatten()).chain(&r.idempotent).collect();
        self.look(&run(&r.params, &r.body, data))
    }

    /// What `r.start(..)` ends with: whoever starts a task is asked for `@access` and the key there and then, and hears
    /// nothing of how the run goes.
    fn of_start(&self, r: &'p RuleDecl) -> Ends<'p> {
        let mut ends = self.look(&defaults(&r.params).chain(&r.idempotent).collect::<Vec<_>>());
        ends.names.extend(r.access.iter().map(|g| g.error.error.name.as_str()).chain(reused(r)));
        ends
    }

    /// The place in [`Fails::of`] of what `x` calls or starts.
    fn called(&self, x: &Expr) -> Option<usize> {
        let rules = self.p.fns.len();
        match &x.kind {
            ExprKind::Call { callee: Callee::Fn(f), .. } => Some(f.index()),
            ExprKind::Call { callee: Callee::Rule(r), .. } => Some(rules + r.index()),
            ExprKind::Start { task, .. } => Some(rules + self.p.rules.len() + task.index()),
            _ => None,
        }
    }

    pub(crate) fn look(&self, exprs: &[&'p Expr]) -> Ends<'p> {
        let mut out = Ends::default();
        for x in exprs {
            // The walk comes by the parts of an expression right behind it, so one span is enough to know them by.
            let mut handled: Option<Span> = None;
            walk_expr(self.p, x, &mut |x| {
                out.open |= matches!(x.kind, ExprKind::Hole { .. });
                if handled.is_some_and(|h| h.file == x.span.file && h.lo <= x.span.lo && x.span.hi <= h.hi) {
                    return;
                }
                match &x.kind {
                    ExprKind::Else { value, .. } | ExprKind::TryCall(value) | ExprKind::Premise(value) => {
                        handled = Some(value.span);
                    }
                    ExprKind::CallValue { .. } => out.open = true,
                    _ => match self.called(x) {
                        Some(at) => out.calls.push(at),
                        None => self.failures(x, &mut out.names),
                    },
                }
                if let Some(b) = block_of(self.p, x) {
                    stmts_shallow(b, &mut |s| out.names.extend(self.misses(s).then_some("Missing")));
                }
            });
        }
        out
    }

    /// Whether a write may find nothing where it goes: each key on the way is one of a map or a list, and the last one too,
    /// but for `m[k] = v`, which adds it. Of a `var` without a written type nobody here knows what it is.
    fn misses(&self, s: &Stmt) -> bool {
        let is_key = |step: &PlaceStep| matches!(step, PlaceStep::Index(_));
        let held = |place: &Place, path: &[PlaceStep]| {
            let root = match &place.root {
                PlaceRoot::State(s) => &self.p.state(*s).ty,
                PlaceRoot::Local { ty, .. } => ty.as_ref()?,
                PlaceRoot::Device(_) => return None,
            };
            at(self.p, erase(self.p, root, &[]), path)
        };
        match &s.kind {
            StmtKind::Assign { place, .. } => match place.path.split_last() {
                Some((last, before)) if is_key(last) => {
                    before.iter().any(is_key) || !matches!(held(place, before), Some(Type::Map(..)))
                }
                _ => place.path.iter().any(is_key),
            },
            StmtKind::Mutate { place, op, .. } => {
                let is_at = matches!(op, MutOp::Insert | MutOp::Remove);
                let of_list = || !matches!(held(place, &place.path), Some(Type::Set(_) | Type::Map(..)));
                place.path.iter().any(is_key) || is_at && of_list()
            }
            _ => false,
        }
    }

    /// What `x` can fail with by itself.
    fn failures(&self, x: &'p Expr, out: &mut BTreeSet<&'p str>) {
        match &x.kind {
            ExprKind::Fail(f) => _ = out.insert(&f.error.name),
            ExprKind::Index { .. } => _ = out.insert("Missing"),
            ExprKind::Atomic { op: AtomicOp::ReplaceIf, .. } => _ = out.insert("Changed"),
            ExprKind::Race { timeout: Some(_), .. } => _ = out.insert("Timeout"),
            ExprKind::Call { callee: Callee::Effect(e), .. } | ExprKind::EffectRead(e) => {
                out.extend(self.p.effect_op(*e).and_then(|op| op.fails.as_deref()));
            }
            ExprKind::Call { callee: Callee::OnType(_, on), .. } => {
                let sig = self.p.core.members.get(CoreHead::Word, on.name());
                out.extend(sig.into_iter().flat_map(|sig| &sig.fails).map(String::as_str));
            }
            ExprKind::Binary(op, a, b) => out.extend(self.of_numbers(x, *op, a, b)),
            ExprKind::Method { name, .. } | ExprKind::Prop { name, .. } => {
                let Some(Member::Core(head)) = self.typed.member(x) else { return };
                let sig = self.p.core.members.get(*head, name);
                let names = sig.into_iter().flat_map(|sig| &sig.fails).map(String::as_str);
                out.extend(names.filter(|name| !(*name == "DivByZero" && self.typed.divides(x))));
            }
            _ => {}
        }
    }

    /// How `x`, which is `a op b`, fails. A `Float` has an answer for everything, so only exact numbers can be without one.
    fn of_numbers(&self, x: &Expr, op: BinOp, a: &Expr, b: &Expr) -> Option<&'static str> {
        let is = |e: &Expr, kind: fn(&Type) -> bool| self.typed.ty(e).is_some_and(kind);
        let (exact, float) = (|t: &Type| matches!(t, Type::Decimal(..)), |t: &Type| matches!(t, Type::Float(_)));
        match op {
            BinOp::Mod if !self.typed.divides(x) => Some("DivByZero"),
            BinOp::Div if is(a, exact) && !self.typed.divides(x) => Some("DivByZero"),
            BinOp::Mul if is(a, exact) && is(b, float) || is(a, float) && is(b, exact) => Some("NotFinite"),
            _ => None,
        }
    }

    /// Whether something in `ends`, or a call it makes, can fail or be a hole.
    pub(crate) fn can(&self, ends: &Ends<'p>) -> bool {
        let fails = |e: &Ends<'p>| e.open || !e.names.is_empty();
        fails(ends) || ends.calls.iter().any(|c| fails(&self.of[*c]))
    }

    /// Whether `x`, its parts apart, can end in a failure: by itself, or by what it calls.
    pub(crate) fn may(&self, x: &'p Expr) -> bool {
        if let Some(at) = self.called(x) {
            return self.of[at].open || !self.of[at].names.is_empty();
        }
        let mut names = BTreeSet::new();
        self.failures(x, &mut names);
        matches!(x.kind, ExprKind::CallValue { .. }) || !names.is_empty()
    }

    /// `E-FAIL-UNDECLARED`. `Missing` owes nothing: an index in the body says it, as the edges of a flow say what they
    /// refuse (`docs/idea/01-language-card.md`).
    pub(crate) fn undeclared(&self) -> Vec<Diag> {
        let p = self.p;
        let fns = p.fns.iter().filter(|f| f.info.is_pub && !p.is_core(&f.info));
        let fns = fns.map(|f| (&f.info, self.of_fn(f), vec![&f.access], &f.fails));
        let rules = p.rules.iter().filter(|r| r.info.is_pub && !p.is_core(&r.info));
        let rules = rules.map(|r| (&r.info, self.of_rule(r), vec![&r.access, &r.guards], &r.fails));
        fns.chain(rules).filter_map(|(info, ends, guards, says)| self.unsaid(info, &ends, &guards, says)).collect()
    }

    /// `W-LINT-FAIL-UNUSED`: an error that `@fails` names and the body cannot give.
    pub(crate) fn unused(&self) -> Vec<Diag> {
        let p = self.p;
        let fns = p.fns.iter().enumerate().filter(|(_, f)| !p.is_core(&f.info) && f.body.expr().is_some());
        let fns = fns.map(|(i, f)| (i, &f.info, self.of_fn(f), &f.fails));
        let rules = p.rules.iter().zip(&self.moves).enumerate();
        let rules = rules.filter(|(_, (r, _))| !p.is_core(&r.info) && r.body.expr().is_some());
        let rules = rules.map(|(i, (r, moves))| {
            let mut ends = self.of_rule(r);
            ends.names.extend(moves);
            (p.fns.len() + i, &r.info, ends, &r.fails)
        });
        let mut out = Vec::new();
        for (at, info, mut ends, says) in fns.chain(rules).filter(|(.., says)| !says.is_empty()) {
            // What it says itself is no reason to say it: a call of itself gives what the rest of the body does.
            ends.calls.retain(|c| *c != at);
            let called = || ends.calls.iter().map(|c| &self.of[*c]);
            if ends.open || called().any(|e| e.open) {
                continue;
            }
            let gives = |name: &str| ends.names.contains(name) || called().any(|e| e.names.contains(name));
            out.extend(says.iter().filter(|e| !gives(&e.name)).map(|e| {
                let what = format!("`@fails` names `{}`, which the body never gives", e.name);
                Diag::warning("W-LINT-FAIL-UNUSED", e.span, what).with_decl(p.qualified(info))
            }));
        }
        out
    }

    /// `E-FAIL-UNDECLARED` of a pretend: a caller owes what the operation names, so what a pretend adds to that is a
    /// failure no caller was told of. What tests alone read has no caller.
    pub(crate) fn pretended(&self) -> Vec<Diag> {
        let p = self.p;
        let mut out = Vec::new();
        for of in p.pretends.iter().filter(|of| !p.is_core(&of.info)) {
            let handler = p.handler(of.handler);
            for (op, arm) in handler.ops.iter().zip(&of.arms) {
                let Some(arm) = arm.as_ref().filter(|_| op.kind != OpKind::Test) else { continue };
                let ends = self.look(&[&arm.body]);
                let called = ends.calls.iter().flat_map(|c| &self.of[*c].names);
                let gives: BTreeSet<&str> = ends.names.iter().chain(called).copied().collect();
                let told = |name: &str| name == "Missing" || op.fails.as_deref() == Some(name);
                let Some(error) = gives.into_iter().find(|name| !told(name)) else { continue };
                let name = format!("`{}.{}` fails here with {error}", handler.info.name, op.name);
                let lost =
                    format!("make it a `task` operation if its answer matters: `@fails({error}) task {}(..)`", op.name);
                let (what, note) = match (&op.fails, op.kind) {
                    (Some(says), _) => (
                        format!("{name}, and says that it can fail with {says}"),
                        "an operation names one error, that of a call that is lost".to_string(),
                    ),
                    (None, OpKind::Task) => {
                        (format!("{name} and does not say that it can"), format!("`@fails({error})` tells its callers"))
                    }
                    (None, OpKind::Rule) => (
                        format!(
                            "{name}, and it is sent when the rule has committed: nobody is there for it to fail to"
                        ),
                        lost,
                    ),
                    (None, _) => (format!("{name}, and what is read has an answer: only a call can be lost"), lost),
                };
                let found = Diag::error("E-FAIL-UNDECLARED", arm.span, what).with_note(note);
                let found = match self.as_task(of.handler, op, error) {
                    Some((word, text)) => found.with_edit(word, text),
                    None => found,
                };
                out.push(found.with_decl(p.qualified(&of.info)));
            }
        }
        out
    }

    /// The edit after which `op` can fail with `error`, where that is all it takes: only a task calls a `task` operation.
    fn as_task(&self, handler: HandlerId, op: &HandlerOp, error: &str) -> Option<(Span, String)> {
        let p = self.p;
        let is_of_a_library = p.module(p.handler(handler).info.module).library.is_some();
        if is_of_a_library || op.fails.is_some() {
            return None;
        }
        let calls = |x: &Expr| match &x.kind {
            ExprKind::Call { callee: Callee::Effect(e), .. } => p.effect_op(*e).is_some_and(|of| std::ptr::eq(of, op)),
            _ => false,
        };
        let by_others = p.own().any(|d| {
            let is_task = matches!(d, DeclRef::Rule(r) if p.rule(r).kind == RuleKind::Task);
            let mut asks = false;
            exprs_of(p, d).into_iter().for_each(|e| walk_expr(p, e, &mut |x| asks |= calls(x)));
            asks && !is_task
        });
        let kind = ["task ", "rule ", "fn "].into_iter().find_map(|word| {
            let lo = op.span.lo.checked_sub(word.len() as u32)?;
            let at = Span { lo, hi: op.span.lo, ..op.span };
            (p.snippet(at) == word).then_some(at)
        })?;
        (!by_others).then(|| (kind, format!("@fails({error}) task ")))
    }

    fn unsaid(&self, info: &DeclInfo, ends: &Ends<'p>, guards: &[&Vec<Guard>], says: &[ErrorRef]) -> Option<Diag> {
        let said: BTreeSet<&str> = guards
            .iter()
            .flat_map(|g| g.iter())
            .map(|g| g.error.error.name.as_str())
            .chain(says.iter().map(|e| e.name.as_str()))
            .chain(["Missing"])
            .collect();
        let calls = || ends.calls.iter().filter(|c| !self.is_part_of(info, self.info(**c)));
        let through = |name: &str| calls().find(|c| self.of[**c].names.contains(name));
        let called = calls().flat_map(|c| &self.of[*c].names);
        let names: BTreeSet<&str> = ends.names.iter().chain(called).copied().filter(|n| !said.contains(n)).collect();
        let first = *names.first()?;
        let list = names.iter().copied().collect::<Vec<_>>().join(", ");
        let all = says.iter().map(|e| e.name.as_str()).chain(names.iter().copied()).collect::<Vec<_>>().join(", ");
        let found =
            Diag::error("E-FAIL-UNDECLARED", info.name_span, format!("it can fail with {list} and does not say so"))
                .with_decl(self.p.qualified(info))
                .with_expected(
                    format!("@fails({all})"),
                    if says.is_empty() { "no `@fails`" } else { "a shorter list" },
                );
        let found = match says.last() {
            Some(last) => found.with_edit(Span { lo: last.span.hi, ..last.span }, format!(", {list}")),
            None => found.with_edit(Span { hi: info.span.lo, ..info.span }, format!("@fails({all})\n")),
        };
        Some(match through(first) {
            Some(c) => found.with_note(format!("`{first}` comes from `{}`", self.p.qualified(self.info(*c)))),
            None => found,
        })
    }

    /// Whether `part` is what a kind adds to its use `whole`, as `mine.pages` to `query mine`. What the use can fail with
    /// stands there, and nobody could write it on the part.
    fn is_part_of(&self, part: &DeclInfo, whole: &DeclInfo) -> bool {
        let (Some(part), Some(whole)) = (&part.origin, &whole.origin) else { return false };
        part.expansion == whole.expansion && !part.role.is_empty() && whole.role.is_empty()
    }

    fn info(&self, at: usize) -> &'p DeclInfo {
        match self.p.fns.get(at) {
            Some(f) => &f.info,
            None => &self.p.rules[(at - self.p.fns.len()) % self.p.rules.len()].info,
        }
    }
}

/// `KeyReused`, where another call can come with the same key.
fn reused(r: &RuleDecl) -> Option<&'static str> {
    r.idempotent.as_ref().filter(|key| !is_whole_call(key, &r.params)).map(|_| "KeyReused")
}

/// Whether the key of `@idempotent` has every parameter in it, so that no other call can come with the same one.
fn is_whole_call(key: &Expr, params: &[Param]) -> bool {
    let parts = if let ExprKind::Tuple(parts) = &key.kind { parts.as_slice() } else { std::slice::from_ref(key) };
    params.iter().all(|x| parts.iter().any(|k| matches!(&k.kind, ExprKind::Local(name) if *name == x.name)))
}

/// What a call of a declaration runs.
fn run<'a>(params: &'a [Param], body: &'a Body, checked: Vec<&'a Expr>) -> Vec<&'a Expr> {
    defaults(params).chain(body.expr()).chain(checked).collect()
}

fn defaults(params: &[Param]) -> impl Iterator<Item = &Expr> {
    params.iter().filter_map(|x| x.default.as_ref())
}
