//! Effects inferred from bodies, against what `@uses` declares.
//!
//! Labels: `s.write` for a state written, `s.read` for a state only read. A
//! write covers a read of the same state. World effects are the labels a
//! loaded library's handler adds (`out.write`, `screen.write`): a call of a
//! handler's operation has the effects its `@uses` declares in the library;
//! a `foreign` declaration has the ones its `@uses` states, taken as written
//! (they cannot be inferred). Both pass to whatever calls them.
//! What `@access` reads is its own and not in `@uses`: who may call is read off the note.
//! A state of the rule's own module is named bare (`tasks`), another's with
//! its module's last segment (`board.tasks`).

use crate::clock::as_an_argument;
use crate::entries::entries_written;
use spec_lang_diag::{Diag, Edit};
use spec_lang_ir::visit::{walk_expr, walk_stmts_in_expr};
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use std::collections::BTreeSet;

/// What a body does, directly and through what it calls.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Effects {
    pub reads: BTreeSet<StateId>,
    pub writes: BTreeSet<StateId>,
    /// World effects (`out.write`, `screen.write`): from library operations
    /// and `foreign` declarations.
    pub world: BTreeSet<String>,
    /// Events announced: `published.emit`.
    pub emits: BTreeSet<EventId>,
    /// Devices accessed, and whether they were written. To a device each access is one it can tell, a read too.
    pub devices: BTreeSet<(DeviceId, bool)>,
    pub rules: BTreeSet<RuleId>,
    pub fns: BTreeSet<FnId>,
}

impl Effects {
    fn join(&mut self, o: &Effects) -> bool {
        let size = |e: &Effects| (e.reads.len(), e.writes.len(), e.world.len(), e.emits.len(), e.devices.len());
        let before = size(self);
        self.reads.extend(&o.reads);
        self.writes.extend(&o.writes);
        self.world.extend(o.world.iter().cloned());
        self.emits.extend(&o.emits);
        self.devices.extend(&o.devices);
        before != size(self)
    }

    /// The labels, as `@uses` would write them from module `m`.
    pub fn labels(&self, p: &Program, m: ModuleId) -> BTreeSet<String> {
        let named = |info: &DeclInfo| {
            if info.module == m {
                info.name.clone()
            } else {
                let module = p.module(info.module).name.rsplit('.').next().unwrap_or("").to_string();
                format!("{module}.{}", info.name)
            }
        };
        let name = |s: &StateId| named(&p.state(*s).info);
        let mut out: BTreeSet<String> = self.writes.iter().map(|s| format!("{}.write", name(s))).collect();
        out.extend(self.reads.iter().filter(|s| !self.writes.contains(s)).map(|s| format!("{}.read", name(s))));
        out.extend(self.emits.iter().map(|e| format!("{}.emit", named(&p.event(*e).info))));
        out.extend(
            self.devices.iter().map(|(d, written)| {
                format!("{}.{}", named(&p.device(*d).info), if *written { "write" } else { "read" })
            }),
        );
        out.extend(self.world.iter().cloned());
        out
    }
}

/// A `foreign` body's effects: its `@uses` world effects, as written.
fn stated(p: &Program, uses: &[String]) -> Effects {
    let labels = p.world_labels();
    let world = uses.iter().filter(|u| labels.contains(*u)).cloned().collect();
    Effects { world, ..Effects::default() }
}

/// What a `machine` body says of the chip and no line of it shows: the labels of a handler without an operation, such as
/// `irq.off`.
fn said(p: &Program, uses: &[String]) -> Effects {
    let silent: BTreeSet<&String> = p.handlers.iter().filter(|h| h.ops.is_empty()).flat_map(|h| &h.labels).collect();
    Effects { world: uses.iter().filter(|u| silent.contains(u)).cloned().collect(), ..Effects::default() }
}

impl Effects {
    /// Add another set and its callees.
    fn join_calls(&mut self, o: Effects) {
        self.join(&o);
        self.rules.extend(o.rules);
        self.fns.extend(o.fns);
    }
}

/// The effects of `exprs` themselves; what they call is named, not looked into.
pub(crate) fn direct(p: &Program, exprs: &[&Expr]) -> Effects {
    let mut e = Effects::default();
    for x in exprs {
        walk_expr(p, x, &mut |x| does(p, x, &mut e));
        walk_stmts_in_expr(p, x, &mut |s| {
            if let StmtKind::Assign { place, .. } | StmtKind::Mutate { place, .. } | StmtKind::MemberCall { place, .. } =
                &s.kind
                && let PlaceRoot::State(st) = place.root
            {
                e.writes.insert(st);
            }
        });
    }
    e
}

/// Adds what `x` does by itself, not what is inside it.
pub(crate) fn does(p: &Program, x: &Expr, e: &mut Effects) {
    match &x.kind {
        ExprKind::State(s) => {
            e.reads.insert(*s);
        }
        ExprKind::Call { callee, .. } => match callee {
            Callee::Rule(r) => {
                e.rules.insert(*r);
            }
            Callee::Fn(f) => {
                e.fns.insert(*f);
            }
            Callee::Effect(op) => e.world.extend(p.effect_op(*op).into_iter().flat_map(|o| o.uses.iter().cloned())),
            Callee::Record(_)
            | Callee::Variant(..)
            | Callee::Id
            | Callee::Token
            | Callee::Word(_)
            | Callee::OnType(..) => {}
        },
        ExprKind::EffectRead(op) => {
            e.world.extend(p.effect_op(*op).into_iter().flat_map(|o| o.uses.iter().cloned()));
        }
        ExprKind::Emit { event, .. } => {
            e.emits.insert(*event);
        }
        ExprKind::Borrow { mutable, place } => {
            if let PlaceRoot::State(s) = place.root {
                if *mutable { &mut e.writes } else { &mut e.reads }.insert(s);
            }
        }
        ExprKind::Device { device, op, .. } => _ = e.devices.insert((*device, *op == DevOp::Write)),
        ExprKind::Atomic { place, op, .. } => {
            if let PlaceRoot::State(s) = place.root {
                if *op == AtomicOp::Load { &mut e.reads } else { &mut e.writes }.insert(s);
            }
        }
        ExprKind::Unit
        | ExprKind::Bool(_)
        | ExprKind::Int(_)
        | ExprKind::Num(_)
        | ExprKind::Text(_)
        | ExprKind::Interp(_)
        | ExprKind::Lit(_)
        | ExprKind::Local(_)
        | ExprKind::Const(_)
        | ExprKind::Variant { .. }
        | ExprKind::Generic(_)
        | ExprKind::Hole { .. }
        | ExprKind::CallValue { .. }
        | ExprKind::Method { .. }
        | ExprKind::Prop { .. }
        | ExprKind::Index { .. }
        | ExprKind::With { .. }
        | ExprKind::TryCall(_)
        | ExprKind::Premise(_)
        | ExprKind::Lambda(_)
        | ExprKind::Unary(..)
        | ExprKind::Binary(..)
        | ExprKind::Compare(..)
        | ExprKind::Is { .. }
        | ExprKind::Range { .. }
        | ExprKind::Around { .. }
        | ExprKind::Tuple(_)
        | ExprKind::List(_)
        | ExprKind::SetOf(_)
        | ExprKind::MapOf(_)
        | ExprKind::ArrayFill(_)
        | ExprKind::If { .. }
        | ExprKind::Else { .. }
        | ExprKind::Fail(_)
        | ExprKind::Match { .. }
        | ExprKind::Block(_)
        | ExprKind::Old(_)
        // What a task does is done in commits of its own, after this one: `@uses` of the task says it.
        | ExprKind::Start { .. }
        // Their branches are looked at as any other part.
        | ExprKind::All { .. }
        | ExprKind::Race { .. }
        | ExprKind::Take { .. }
        | ExprKind::Mint { .. }
        | ExprKind::DeviceWrites(_)
        | ExprKind::Liveness { .. }
        | ExprKind::LiveValues { .. } => {}
    }
}

/// What a body does: a `foreign` one, and one the toolchain performs, what its `@uses` states.
fn body(p: &Program, body: &Body, uses: &[String]) -> Effects {
    match body {
        Body::Foreign(_) | Body::Native(_) => stated(p, uses),
        Body::Define(e) => direct(p, &[e]),
        Body::Machine(e) => {
            let mut e = direct(p, &[e]);
            e.join(&said(p, uses));
            e
        }
        Body::Declared => Effects::default(),
    }
}

/// What a call evaluates beside its body.
pub(crate) fn checked<'a>(
    params: &'a [Param],
    guards: &'a [Guard],
    pre: &'a [Contract],
    post: &'a [Contract],
) -> Vec<&'a Expr> {
    let guards = guards.iter().flat_map(|g| std::iter::once(&g.cond).chain(g.error.args.iter().flatten()));
    let defaults = params.iter().filter_map(|x| x.default.as_ref());
    defaults.chain(guards).chain(pre.iter().chain(post).map(|c| &c.cond)).collect()
}

/// What a call of `f` does by itself; what it calls is named, not looked into.
pub(crate) fn of_fn(p: &Program, f: &FnDecl) -> Effects {
    let mut e = body(p, &f.body, &f.uses);
    e.join_calls(direct(p, &checked(&f.params, &[], &f.pre, &f.post)));
    e
}

/// Effects of every fn and rule, closed over calls (a least fixed point).
pub fn infer(p: &Program) -> (Vec<Effects>, Vec<Effects>) {
    let mut fns: Vec<Effects> = p.fns.iter().map(|f| of_fn(p, f)).collect();
    let mut rules: Vec<Effects> = p
        .rules
        .iter()
        .map(|r| {
            let mut e = body(p, &r.body, &r.uses);
            e.join_calls(direct(p, &checked(&r.params, &r.guards, &r.pre, &r.post)));
            e.join_calls(direct(p, &r.idempotent.iter().collect::<Vec<_>>()));
            // What a task leaves behind when it fails for good is its doing.
            e.rules.extend(r.retry.iter().filter_map(|x| x.exhausted.as_ref()).map(|x| x.rule));
            e
        })
        .collect();
    let mut changed = true;
    while changed {
        changed = false;
        for i in 0..fns.len() {
            let callees: Vec<FnId> = fns[i].fns.iter().copied().collect();
            for c in callees {
                let o = fns[c.index()].clone();
                changed |= fns[i].join(&o);
            }
        }
        for i in 0..rules.len() {
            let fcs: Vec<FnId> = rules[i].fns.iter().copied().collect();
            let rcs: Vec<RuleId> = rules[i].rules.iter().copied().collect();
            for c in fcs {
                let o = fns[c.index()].clone();
                changed |= rules[i].join(&o);
            }
            for c in rcs {
                let o = rules[c.index()].clone();
                changed |= rules[i].join(&o);
            }
        }
    }
    (fns, rules)
}

/// `E-EFFECT-UNDECLARED` for everything whose body does more than its written
/// `@uses` says, also when that lists nothing; for every `pub` rule without
/// one, and every `pub fn` with a world effect and without one.
/// `E-EFFECT-KIND` for a `fn` that writes, or says it does, for one that reads the clock or draws, and for
/// a guard or a key that does more than ask, and for a `foreign` declaration whose `@uses` names more than world effects.
pub(crate) fn check_uses(p: &Program, all_fns: &[Effects], all_rules: &[Effects]) -> Vec<Diag> {
    let mut out = Vec::new();
    let fns = || p.fns.iter().zip(all_fns).filter(|(f, _)| !p.is_core(&f.info));
    let rules = || p.rules.iter().zip(all_rules).filter(|(r, _)| !p.is_core(&r.info));
    out.extend(fns().filter_map(|(f, _)| foreign_uses(p, &f.info, f.body.foreign().is_some(), &f.uses)));
    out.extend(rules().filter_map(|(r, _)| foreign_uses(p, &r.info, r.body.foreign().is_some(), &r.uses)));
    for (f, eff) in fns() {
        if let Some(w) = eff.world.iter().find(|w| w.ends_with(".write")) {
            out.push(
                Diag::error(
                    "E-EFFECT-KIND",
                    f.info.name_span,
                    format!("a fn cannot have the effect `{w}`; a rule can"),
                )
                .with_decl(p.qualified(&f.info))
                .with_expected("a fn: state and world reads only", w.clone()),
            );
            continue;
        }
        // The same state and arguments give the same: the time and chance come in as arguments.
        if let Some(w) = eff.world.iter().find(|w| of_core(p, w)) {
            out.push(comes_in(p, f, w).with_decl(p.qualified(&f.info)));
            continue;
        }
        let writes = f.uses.iter().find(|u| u.ends_with(".write")).filter(|_| f.body.foreign().is_none());
        if let (Some(at), Some(w)) = (f.info.uses_span, writes) {
            let what = format!("a fn writes nothing, so it cannot have the effect `{w}`");
            out.push(Diag::error("E-EFFECT-KIND", at, what).with_decl(p.qualified(&f.info)));
            continue;
        }
        let inferred = eff.labels(p, f.info.module);
        let required: BTreeSet<String> = if f.info.uses_span.is_some() {
            inferred
        } else if f.info.is_pub {
            eff.world.clone()
        } else {
            BTreeSet::new()
        };
        out.extend(undeclared(p, &f.info, "fn", &f.uses, &required, Vec::new));
    }
    let closed = |e: &Expr| {
        let mut out = direct(p, &[e]);
        for f in out.fns.clone() {
            out.join(&all_fns[f.index()]);
        }
        for r in out.rules.clone() {
            out.join(&all_rules[r.index()]);
        }
        out
    };
    for f in p.fns.iter().filter(|f| !f.access.is_empty()) {
        let access = f.access.iter().map(|g| (ACCESS, &g.cond));
        out.extend(access.filter_map(|(what, e)| only_asks(p, &f.info, what, e, &closed)));
    }
    for (r, eff) in rules() {
        out.extend(asked(p, r, &closed));
        // The effects of a part of a use of a kind are those of its template, where nobody writes them for this use.
        let part = r.info.origin.as_ref().is_some_and(|o| !o.role.is_empty());
        if r.info.is_pub && !part || r.info.uses_span.is_some() {
            let entries = || entries_written(p, r);
            out.extend(undeclared(p, &r.info, "rule", &r.uses, &unnamed(p, r, eff), entries));
        }
    }
    out
}

/// `E-EFFECT-KIND` for a `fn` that reads `effect` of core, and how it gets the value: as an argument, but for one that
/// somebody outside may call. Whoever asks says its arguments, and would say what time it is.
fn comes_in(p: &Program, f: &FnDecl, effect: &str) -> Diag {
    let is_clock = effect == "clock.read";
    let of = p.find_decl(&p.qualified(&f.info)).ok();
    let said = |what: String| {
        Diag::error("E-EFFECT-KIND", f.info.name_span, what)
            .with_expected("a fn: state and what a library's handler reads", effect)
    };
    if let Some(door) = of.and_then(|d| p.door(d)) {
        let what = format!(
            "a fn cannot have the effect `{effect}`, and whoever asks would say it as a parameter: {door} lets the \
             outside call this"
        );
        return said(what).with_note(if is_clock {
            "a rule on a timer, `@on(every(1min))`, keeps in a state what the time has changed; let the `fn` read that"
        } else {
            "a rule draws it and keeps it in a state; let the `fn` read that"
        });
    }
    let edits = match of {
        Some(DeclRef::Fn(f)) if is_clock => as_an_argument(p, f),
        _ => None,
    };
    let d = said(format!("a fn cannot have the effect `{effect}`: take the value as a parameter"));
    edits.into_iter().flatten().fold(d, |d, edit| d.with_edit(edit.span, edit.text))
}

const KEY: &str = "the key of `@idempotent`";
const ACCESS: &str = "`@access`";

/// `E-EFFECT-KIND` for a question that does something. What a guard, `@pre` or `@post` asks may read a state, the clock and
/// what a handler answers; `@access` a state and the clock, for who may call is decided here and not outside; the key of
/// `@idempotent` only a state, or no two calls would have the same one.
fn asked(p: &Program, r: &RuleDecl, closed: &dyn Fn(&Expr) -> Effects) -> Vec<Diag> {
    let access = r.access.iter().map(|g| (ACCESS, &g.cond));
    let guards = r.guards.iter().map(|g| ("a guard", &g.cond));
    let contracts = r.pre.iter().chain(&r.post).map(|c| ("a contract", &c.cond));
    let key = r.idempotent.iter().map(|key| (KEY, key));
    let all = access.chain(guards).chain(contracts).chain(key);
    all.filter_map(|(what, e)| only_asks(p, &r.info, what, e, closed)).collect()
}

fn only_asks(p: &Program, of: &DeclInfo, what: &str, e: &Expr, closed: &dyn Fn(&Expr) -> Effects) -> Option<Diag> {
    let mut starts = None;
    walk_expr(p, e, &mut |x| {
        if let ExprKind::Start { task, .. } = x.kind {
            starts.get_or_insert(format!("{}.start", p.rule(task).info.name));
        }
    });
    let labels = closed(e).labels(p, of.module);
    let may = |l: &String| match what {
        KEY => is_read_of_a_state(p, l),
        ACCESS => may_tell_who(p, l),
        // A draw takes a number away from what comes after it.
        _ => l == "clock.read" || l.ends_with(".read") && !of_core(p, l),
    };
    let found = starts.or_else(|| labels.into_iter().find(|l| !may(l)))?;
    let what = format!("{what} only asks, so it cannot have the effect `{found}`");
    Some(Diag::error("E-EFFECT-KIND", e.span, what).with_decl(p.qualified(of)))
}

/// Whether what has the effect `label` may say who may call: it reads a state or the clock.
pub(crate) fn may_tell_who(p: &Program, label: &str) -> bool {
    label == "clock.read" || is_read_of_a_state(p, label)
}

fn is_read_of_a_state(p: &Program, label: &str) -> bool {
    label.ends_with(".read") && !p.world_labels().contains(label) && !of_core(p, label)
}

/// Whether `label` is an effect of core: `clock.read`, `random.read`.
pub(crate) fn of_core(p: &Program, label: &str) -> bool {
    let has = |h: &&Handler| h.labels.iter().any(|l| l == label);
    p.handlers.iter().filter(|h| p.is_core(&h.info)).any(|h| has(&h)) && !p.world_labels().contains(label)
}

/// A `foreign` declaration states its effects; only world effects can be stated.
fn foreign_uses(p: &Program, info: &DeclInfo, foreign: bool, uses: &[String]) -> Option<Diag> {
    let labels = p.world_labels();
    let other = uses.iter().find(|u| !labels.contains(*u))?;
    if !foreign {
        return None;
    }
    Some(
        Diag::error(
            "E-EFFECT-KIND",
            info.name_span,
            format!("what is `foreign` cannot have the effect `{other}`: it sees no state"),
        )
        .with_decl(p.qualified(info))
        .with_expected(
            if labels.is_empty() { "no `@uses`".into() } else { labels.into_iter().collect::<Vec<_>>().join(", ") },
            other.clone(),
        ),
    )
}

/// The labels of what `r` does, but those of a state of which its note names entries: which ones it writes is
/// [`crate::entries`]'s to say, and it may read them all.
fn unnamed(p: &Program, r: &RuleDecl, effects: &Effects) -> BTreeSet<String> {
    let mut labels = effects.labels(p, r.info.module);
    for n in &r.entries {
        labels.remove(&n.label);
        labels.remove(&n.label.replace(".write", ".read"));
    }
    labels
}

/// The labels of `inferred` that `uses` does not cover, as one diagnostic. What it offers names the `entries` that are
/// written, where the body says which, in the place of their whole state.
fn undeclared(
    p: &Program,
    info: &DeclInfo,
    kind: &str,
    uses: &[String],
    inferred: &BTreeSet<String>,
    entries: impl FnOnce() -> Vec<(String, Vec<String>)>,
) -> Option<Diag> {
    let declared: BTreeSet<String> = uses.iter().cloned().collect();
    let covered = |l: &String| {
        declared.contains(l) || l.strip_suffix(".read").is_some_and(|s| declared.contains(&format!("{s}.write")))
    };
    let missing: Vec<&String> = inferred.iter().filter(|l| !covered(l)).collect();
    if missing.is_empty() {
        return None;
    }
    let entries = entries();
    let named = |label: &&String| match entries.iter().find(|(all, _)| all == *label) {
        Some((_, names)) => names.clone(),
        None => vec![(*label).clone()],
    };
    let all: BTreeSet<String> = declared.iter().cloned().chain(missing.iter().flat_map(named)).collect();
    let all: Vec<String> = all.into_iter().collect();
    let msg = if info.uses_span.is_none() {
        format!("a pub {kind} writes its effects in `@uses`")
    } else {
        format!(
            "the body has effects `@uses` does not list: {}",
            missing.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")
        )
    };
    let d = Diag::error("E-EFFECT-UNDECLARED", info.name_span, msg).with_decl(p.qualified(info)).with_expected(
        format!("@uses({})", all.join(", ")),
        if info.uses_span.is_none() { "no `@uses`".to_string() } else { format!("@uses({})", uses.join(", ")) },
    );
    Some(match says_uses(p, info, &all.join(", ")) {
        Some(edit) => d.with_edit(edit.span, edit.text),
        None => d.with_note(format!("add `@uses({})`", all.join(", "))),
    })
}

/// The edit that has the declaration say `@uses(all)`: in place of the note it has, else on a line before its `pub`.
/// What the template of a kind says of every use is not its user's to change.
fn says_uses(p: &Program, info: &DeclInfo, all: &str) -> Option<Edit> {
    if let Some(at) = info.uses_span {
        return info.wrote(at).then(|| Edit { span: at, text: format!("@uses({all})") });
    }
    if info.origin.is_some() {
        return None;
    }
    let text = p.sources.get(info.span.file)?.text.get(..info.name_span.lo as usize)?;
    // Behind the notes stand the kind and the name, and `pub` before them.
    let kind = text.trim_end().rfind(char::is_whitespace).map_or(0, |i| i + 1);
    let head = text.get(..kind)?.trim_end().strip_suffix("pub").map_or(kind, str::len);
    let margin = text[..head].rsplit('\n').next()?;
    let line = if margin.trim().is_empty() { format!("@uses({all})\n{margin}") } else { format!("@uses({all}) ") };
    let at = u32::try_from(head).ok()?;
    Some(Edit { span: Span::new(info.span.file, at, at), text: line })
}
