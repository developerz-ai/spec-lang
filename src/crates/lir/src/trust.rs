//! Which parameters need no check at entry, because every call gives a value that conforms ([`Param::trusted`]).
//!
//! A parameter of a `fn` is trusted when the argument of each of its calls comes from a place that is always held to a
//! type that says as much: a parameter, a `let` with its type written, a result, a field, a state, a constant. That a
//! parameter which is evidence may itself be trusted takes nothing away: the first value that does not conform would have
//! to enter through a call that is no evidence. And what conformed once does so for ever: no claim reads a state. A rule
//! keeps its checks, for an app and a test call it from outside, and so does a `fn` that no call names.

use crate::facts::Facts;
use crate::manifest::{Named, NoteValue};
use crate::node::*;
use crate::pending::infos;
use crate::prim::Prim;
use crate::program::*;
use crate::ty::DTy;
use crate::walk;
use spec_lang_ir::FnId;
use std::collections::{BTreeMap, BTreeSet};

/// Sets [`Param::trusted`] where a check could say nothing.
pub(crate) fn trust(lir: &mut Lir) {
    let facts = Facts::of(lir);
    let judge = Judge { lir, facts: &facts, outside: outside(lir) };
    let trusted: Vec<(usize, usize)> = judge.trusted();
    for (func, param) in trusted {
        lir.fns[func].params[param].trusted = true;
    }
}

/// The functions something else calls than an expression of a body: a `@cases` row, an app or a use of a kind that names
/// one, who may take an edge, an argument of a library's note.
fn outside(lir: &Lir) -> BTreeSet<FnId> {
    fn called(v: &NoteValue, out: &mut BTreeSet<FnId>) {
        match v {
            NoteValue::Variant { args, .. } => args.iter().for_each(|a| called(&a.value, out)),
            NoteValue::List(vs) => vs.iter().for_each(|v| called(v, out)),
            NoteValue::Expr(e) => walk::exprs(e, &mut |x| {
                if let ExprKind::CallFn { func, .. } = &x.kind {
                    out.insert(*func);
                }
            }),
            NoteValue::Int(_)
            | NoteValue::Text(_)
            | NoteValue::Quantity { .. }
            | NoteValue::Bool(_)
            | NoteValue::Name(_) => {}
        }
    }
    let mut out = BTreeSet::new();
    let notes = infos(lir).flat_map(|i| &i.notes).chain(lir.rules.iter().flat_map(|r| &r.triggers));
    let notes = notes.chain(lir.apps.iter().flat_map(|a| &a.notes)).chain(lir.kinds.iter().flat_map(|k| &k.notes));
    notes.flat_map(|n| &n.args).for_each(|a| called(&a.value, &mut out));
    for c in &lir.checks {
        if let CheckWhat::Case { target: CaseTarget::Fn(f), .. } = &c.what {
            out.insert(*f);
        }
    }
    for edge in lir.flows.iter().flat_map(|f| &f.edges) {
        out.extend(edge.by.as_ref().map(|who| who.f));
    }
    let of_apps = lir.apps.iter().flat_map(|a| &a.params).flat_map(|p| &p.decls);
    for named in of_apps.chain(lir.kinds.iter().flat_map(|k| k.decls.iter().map(|(_, named)| named))) {
        if let Named::Fn(f) = named {
            out.insert(*f);
        }
    }
    out
}

/// The declared type of each local of one declaration, by name. Nothing shadows, but two blocks beside each other can
/// give one name to two locals: `None` where they are not of one type, and for a local that is held to none.
type Declared<'l> = BTreeMap<&'l str, Option<&'l DTy>>;

struct Judge<'l> {
    lir: &'l Lir,
    facts: &'l Facts,
    outside: BTreeSet<FnId>,
}

impl<'l> Judge<'l> {
    /// The parameters to trust: of which function, and which one.
    fn trusted(&self) -> Vec<(usize, usize)> {
        let mut doubted: BTreeSet<(usize, usize)> = BTreeSet::new();
        let mut called: BTreeSet<usize> = BTreeSet::new();
        // Where the locals are known: the parts of a function or a rule. A call elsewhere is judged without them.
        let mut seen: BTreeSet<*const Expr> = BTreeSet::new();
        for part in self.parts() {
            part.each(&mut |e| {
                seen.insert(std::ptr::from_ref(e));
                self.doubt(e, &part.declared, &mut doubted);
            });
        }
        walk::program_exprs(self.lir, &mut |e| {
            if let ExprKind::CallFn { func, .. } = &e.kind {
                called.insert(func.index());
            }
            if !seen.contains(&std::ptr::from_ref(e)) {
                self.doubt(e, &Declared::new(), &mut doubted);
            }
        });
        let mut out = Vec::new();
        for (f, func) in self.lir.fns.iter().enumerate() {
            let id = FnId(u32::try_from(f).unwrap_or(u32::MAX));
            // Where no call is seen, none shows anything.
            if self.outside.contains(&id) || !called.contains(&f) || matches!(func.body, Body::Template) {
                continue;
            }
            for (i, p) in func.params.iter().enumerate() {
                if self.facts.asks(p) && !doubted.contains(&(f, i)) {
                    out.push((f, i));
                }
            }
        }
        out
    }

    /// Notes each parameter that the call `e` gives something that may not conform.
    fn doubt(&self, e: &Expr, declared: &Declared<'l>, doubted: &mut BTreeSet<(usize, usize)>) {
        let ExprKind::CallFn { func, args } = &e.kind else { return };
        let callee = self.lir.func(*func);
        for (i, p) in callee.params.iter().enumerate() {
            let given = match args.get(i) {
                Some(Some(arg)) => self.conforms(arg, &p.check, declared),
                // Its default is read where the callee's earlier parameters are.
                _ => p.default.as_ref().is_some_and(|d| self.conforms(d, &p.check, &Declared::new())),
            };
            if !given {
                doubted.insert((func.index(), i));
            }
        }
    }

    /// Whether what `e` gives, when it gives something, is a `want`.
    fn conforms(&self, e: &Expr, want: &DTy, declared: &Declared<'l>) -> bool {
        if self.facts.check_is_trivial(want) {
            return true;
        }
        let same = |x: &Expr| self.conforms(x, want, declared);
        match (&e.kind, self.open(want)) {
            (ExprKind::If { then, els, .. }, _) => same(then) && same(els),
            (ExprKind::Match { arms, .. }, _) => arms.iter().all(|a| same(&a.value)),
            (ExprKind::Else { value, fallback, unwrap: false }, _) => same(value) && same(fallback),
            // It gives nothing.
            (ExprKind::Fail { .. } | ExprKind::Hole(_), _) => true,
            (ExprKind::None, DTy::Option(_)) => true,
            (ExprKind::Some(x), DTy::Option(t)) => self.conforms(x, t, declared),
            (ExprKind::Int(n), DTy::Range { lo, hi, inclusive }) => {
                lo <= n && if *inclusive { n <= hi } else { n < hi }
            }
            (ExprKind::List(xs), DTy::List(t)) | (ExprKind::SetOf(xs), DTy::Set(t)) => {
                xs.iter().all(|x| self.conforms(x, t, declared))
            }
            (ExprKind::MapOf(xs), DTy::Map(k, v)) => {
                xs.iter().all(|(a, b)| self.conforms(a, k, declared) && self.conforms(b, v, declared))
            }
            (ExprKind::Tuple(xs), DTy::Tuple(ts)) => xs.iter().zip(ts).all(|(x, t)| self.conforms(x, t, declared)),
            _ => self.held(e, declared).is_some_and(|d| self.implies(d, want)),
        }
    }

    /// The type that the place `e` reads is always held to.
    fn held(&self, e: &Expr, declared: &Declared<'l>) -> Option<Held<'l>> {
        let lir = self.lir;
        let of = |d: &'l DTy| Some(Held::Declared(d));
        match &e.kind {
            ExprKind::Local(name) => of((*declared.get(name.as_str())?)?),
            ExprKind::Const(c) => of(lir.constant(*c).declared.as_ref()?),
            ExprKind::State(s) | ExprKind::WorldState { state: s, .. } => of(&lir.state(*s).check),
            ExprKind::CallFn { func, .. } => of(lir.func(*func).result_check.as_ref()?),
            ExprKind::CallRule { rule, .. } => of(lir.rule(*rule).result_check.as_ref()?),
            ExprKind::Field { ty, index, .. } => match &lir.ty(*ty).def {
                TypeDef::Record { fields } => of(&fields.get(*index as usize)?.check),
                _ => None,
            },
            ExprKind::Construct { ty, .. } | ExprKind::Variant { ty, .. } | ExprKind::With { ty, .. } => {
                Some(Held::Made(DTy::Named(*ty)))
            }
            ExprKind::Prim { op: Prim::ListIndex | Prim::ListFirst | Prim::ListLast, args, .. } => {
                match self.open(self.held(args.first()?, declared)?.declared()?) {
                    DTy::List(t) => of(t),
                    _ => None,
                }
            }
            ExprKind::Prim { op: Prim::MapIndex, args, .. } => {
                match self.open(self.held(args.first()?, declared)?.declared()?) {
                    DTy::Map(_, v) => of(v),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// Whether every value that is a `have` is a `want`: they are one type, under whatever names and claims.
    fn implies(&self, have: Held<'l>, want: &DTy) -> bool {
        let mut have = match &have {
            Held::Declared(d) => *d,
            Held::Made(d) => d,
        };
        loop {
            if have == want || have == self.open(want) {
                return true;
            }
            have = match have {
                DTy::Where(base, _) => base,
                DTy::Named(t) => match &self.lir.ty(*t).def {
                    TypeDef::Alias { of } => of,
                    _ => return false,
                },
                _ => return false,
            };
        }
    }

    /// A type without its names. What is under a claim stays under it.
    fn open<'d>(&self, d: &'d DTy) -> &'d DTy
    where
        'l: 'd,
    {
        let mut d = d;
        while let DTy::Named(t) = d
            && let TypeDef::Alias { of } = &self.lir.ty(*t).def
        {
            d = of;
        }
        d
    }

    fn parts(&self) -> Vec<Part<'l>> {
        let fns = self
            .lir
            .fns
            .iter()
            .map(|f| Part::of(&f.params, &f.body, &f.pre, &f.post, &f.guards, f.result_check.as_ref()));
        let rules = self
            .lir
            .rules
            .iter()
            .map(|r| Part::of(&r.params, &r.body, &r.pre, &r.post, &r.guards, r.result_check.as_ref()));
        fns.chain(rules).collect()
    }
}

/// What is known of a value: the type its place declares, or the one it was made of just now.
enum Held<'l> {
    Declared(&'l DTy),
    Made(DTy),
}

impl<'l> Held<'l> {
    fn declared(self) -> Option<&'l DTy> {
        match self {
            Held::Declared(d) => Some(d),
            Held::Made(_) => None,
        }
    }
}

/// The expressions of a function or a rule, and its locals.
struct Part<'l> {
    exprs: Vec<&'l Expr>,
    declared: Declared<'l>,
}

impl<'l> Part<'l> {
    fn of(
        params: &'l [Param],
        body: &'l Body,
        pre: &'l [Contract],
        post: &'l [Contract],
        guards: &'l [Guard],
        result: Option<&'l DTy>,
    ) -> Part<'l> {
        let mut declared: Declared<'l> = params.iter().map(|p| (p.name.as_str(), Some(&p.check))).collect();
        declared.insert("result", result);
        let conditions = pre.iter().chain(post).map(|c| &c.cond).chain(guards.iter().map(|g| &g.cond));
        let exprs: Vec<&Expr> = conditions.chain(body.expr()).collect();
        for e in &exprs {
            locals(e, &mut |name, d| {
                declared.entry(name).and_modify(|old| *old = old.filter(|old| Some(*old) == d)).or_insert(d);
            });
        }
        Part { exprs, declared }
    }

    fn each(&self, f: &mut dyn FnMut(&'l Expr)) {
        self.exprs.iter().for_each(|e| walk::exprs(e, f));
    }
}

/// Every local that something inside `e` binds, with the type it is always held to.
fn locals<'l>(e: &'l Expr, bind: &mut dyn FnMut(&'l str, Option<&'l DTy>)) {
    fn pat<'l>(p: &'l Pat, bind: &mut dyn FnMut(&'l str, Option<&'l DTy>)) {
        for step in &p.steps {
            if let PatStep::Bind { name, .. } = step {
                bind(name, None);
            }
        }
    }
    walk::exprs(e, &mut |x| match &x.kind {
        ExprKind::Lambda(l) => l.params.iter().for_each(|(name, _)| bind(name, None)),
        ExprKind::Is { pat: p, .. } => pat(p, bind),
        ExprKind::Match { arms, .. } => arms.iter().for_each(|a| pat(&a.pat, bind)),
        _ => {}
    });
    walk::stmts(e, &mut |s| match &s.kind {
        StmtKind::Let { name, check, .. } => bind(name, check.as_ref()),
        StmtKind::For { var, .. } => bind(var, None),
        StmtKind::Match { arms, .. } => arms.iter().for_each(|a| pat(&a.pat, bind)),
        _ => {}
    });
}
