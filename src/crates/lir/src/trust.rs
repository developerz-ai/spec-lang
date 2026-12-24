//! Which checks need not be made, because what they look at conforms wherever it comes from: of a parameter
//! ([`Param::trusted`]), of a result ([`Func::result_trusted`]), of a write ([`Place::trusted`]).
//!
//! The argument of a call, what a body gives and what a statement writes are followed to where they come from. A
//! parameter, a `let` with its type written, a result, a field, a state and a constant are held to a declared type; what
//! is built of parts that conform, and a number whose interval lies inside a range, need no more. A parameter of a `fn` is
//! trusted when that holds of its argument in each of its calls.
//!
//! That a place which is evidence may itself be trusted takes nothing away: the first value of a run that does not
//! conform would have to come from somewhere that is no evidence. And what conformed once does so for ever: no claim
//! reads a state. The parameters of a rule keep their checks, for an app and a test call it from outside, and so do those
//! of a `fn` that no call names.

use crate::facts::Facts;
use crate::facts::bounds::Intervals;
use crate::manifest::{Named, NoteValue};
use crate::node::*;
use crate::pending::infos;
use crate::prim::Prim;
use crate::program::*;
use crate::rewrite::{Rewrite, statements};
use crate::ty::{DTy, LTy};
use crate::walk;
use spec_lang_ir::{FnId, TypeId, Who};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

/// So many places are looked at for one question. Beyond that the check stays.
const FAR: u32 = 400;

/// Sets what is trusted where a check could say nothing. `intervals` are those of the program as it is.
pub(crate) fn trust(lir: &mut Lir, intervals: &Intervals) {
    let facts = Facts::of(lir);
    let judge = Judge { lir, facts: &facts, intervals, outside: outside(lir), left: Cell::new(0) };
    let Trusted { params, fns, rules, writes } = judge.trusted();
    // The writes first, by where they stand: nothing has moved yet.
    let mut marks = Marks { writes: &writes };
    lir.fns.iter_mut().filter_map(|f| f.body.expr_mut()).for_each(|e| marks.expr(e));
    lir.rules.iter_mut().filter_map(|r| r.body.expr_mut()).for_each(|e| marks.expr(e));
    params.into_iter().for_each(|(func, param)| lir.fns[func].params[param].trusted = true);
    fns.into_iter().for_each(|f| lir.fns[f].result_trusted = true);
    rules.into_iter().for_each(|r| lir.rules[r].result_trusted = true);
}

/// The checks that can say nothing.
#[derive(Default)]
struct Trusted {
    /// Of which function, and which one.
    params: Vec<(usize, usize)>,
    fns: Vec<usize>,
    rules: Vec<usize>,
    /// The places of these assignments.
    writes: BTreeSet<*const Place>,
}

struct Marks<'w> {
    writes: &'w BTreeSet<*const Place>,
}

impl Rewrite for Marks<'_> {
    fn block(&mut self, b: &mut Block) {
        for s in &mut b.stmts {
            if let StmtKind::Assign { place, .. } = &mut s.kind {
                place.trusted |= self.writes.contains(&std::ptr::from_ref(place));
            }
        }
        statements(b, self);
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
    let triggers = lir.rules.iter().flat_map(|r| &r.triggers).chain(lir.fns.iter().flat_map(|f| &f.triggers));
    let notes = infos(lir).flat_map(|i| &i.notes).chain(triggers);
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
    out.extend(lir.rows.iter().flat_map(|r| &r.grants).filter_map(|g| match g.who {
        Who::Subject(who) => Some(who.f),
        Who::Field(_) => None,
    }));
    let of_apps = lir.apps.iter().flat_map(|a| &a.params).flat_map(|p| &p.decls);
    for named in of_apps.chain(lir.kinds.iter().flat_map(|k| k.decls.iter().map(|(_, named)| named))) {
        if let Named::Fn(f) = named {
            out.insert(*f);
        }
    }
    out
}

/// Where a local gets its value.
#[derive(Clone, Copy)]
enum Source<'l> {
    /// From somewhere that is held to this type.
    Held(&'l DTy),
    /// It is this, and nothing assigns it again.
    Is(&'l Expr),
    /// It is one item after another of this list.
    Each(&'l Expr),
    Anywhere,
}

/// Where the locals of one declaration get theirs, by name. Nothing shadows, but two blocks beside each other can give
/// one name to two locals: a value of that name is of one of them.
type Locals<'l> = BTreeMap<&'l str, Vec<Source<'l>>>;

struct Judge<'l> {
    lir: &'l Lir,
    facts: &'l Facts,
    intervals: &'l Intervals,
    outside: BTreeSet<FnId>,
    left: Cell<u32>,
}

impl<'l> Judge<'l> {
    fn trusted(&self) -> Trusted {
        let mut out = Trusted::default();
        let mut doubted: BTreeSet<(usize, usize)> = BTreeSet::new();
        let mut called: BTreeSet<usize> = BTreeSet::new();
        // Where the locals are known: the parts of a function or a rule. A call elsewhere is judged without them.
        let mut seen: BTreeSet<*const Expr> = BTreeSet::new();
        for (i, f) in self.lir.fns.iter().enumerate() {
            let part = Part::of(self.lir, &f.params, &f.body, &f.pre, &f.post, &f.guards, f.result_check.as_ref());
            self.look(&part, &mut seen, &mut doubted, &mut out.writes);
            if self.gives(&f.body, f.asks(), &part.locals) {
                out.fns.push(i);
            }
        }
        for (i, r) in self.lir.rules.iter().enumerate() {
            let part = Part::of(self.lir, &r.params, &r.body, &r.pre, &r.post, &r.guards, r.result_check.as_ref());
            self.look(&part, &mut seen, &mut doubted, &mut out.writes);
            if self.gives(&r.body, r.asks(), &part.locals) {
                out.rules.push(i);
            }
        }
        walk::program_exprs(self.lir, &mut |e| {
            if let ExprKind::CallFn { func, .. } = &e.kind {
                called.insert(func.index());
            }
            if !seen.contains(&std::ptr::from_ref(e)) {
                self.doubt(e, &Locals::new(), &mut doubted);
            }
        });
        for (f, func) in self.lir.fns.iter().enumerate() {
            let id = FnId(u32::try_from(f).unwrap_or(u32::MAX));
            // Where no call is seen, none shows anything.
            if self.outside.contains(&id) || !called.contains(&f) || matches!(func.body, Body::Template) {
                continue;
            }
            for (i, p) in func.params.iter().enumerate() {
                if self.facts.asks(p) && !doubted.contains(&(f, i)) {
                    out.params.push((f, i));
                }
            }
        }
        out
    }

    /// Goes through one declaration: its calls, and what it writes.
    fn look(
        &self,
        part: &Part<'l>,
        seen: &mut BTreeSet<*const Expr>,
        doubted: &mut BTreeSet<(usize, usize)>,
        writes: &mut BTreeSet<*const Place>,
    ) {
        part.each(&mut |e| {
            seen.insert(std::ptr::from_ref(e));
            self.doubt(e, &part.locals, doubted);
        });
        for e in &part.exprs {
            walk::stmts(*e, &mut |s| {
                if let StmtKind::Assign { place, value } = &s.kind
                    && let Some(want) = place.asks().filter(|d| !self.facts.check_is_trivial(d))
                    && self.is_a(value, want, &part.locals)
                {
                    writes.insert(std::ptr::from_ref(place));
                }
            });
        }
    }

    /// Notes each parameter that the call `e` gives something that may not conform.
    fn doubt(&self, e: &Expr, locals: &Locals<'l>, doubted: &mut BTreeSet<(usize, usize)>) {
        let ExprKind::CallFn { func, args } = &e.kind else { return };
        let callee = self.lir.func(*func);
        for (i, p) in callee.params.iter().enumerate() {
            let given = match args.get(i) {
                Some(Some(arg)) => self.is_a(arg, &p.check, locals),
                // Its default is read where the callee's earlier parameters are.
                _ => p.default.as_ref().is_some_and(|d| self.is_a(d, &p.check, &Locals::new())),
            };
            if !given {
                doubted.insert((func.index(), i));
            }
        }
    }

    /// Whether a check of what `body` gives could find something, and never does.
    fn gives(&self, body: &Body, want: Option<&DTy>, locals: &Locals<'l>) -> bool {
        let Body::Expr(e) = body else { return false };
        want.is_some_and(|want| !self.facts.check_is_trivial(want) && self.is_a(e, want, locals))
    }

    fn is_a(&self, e: &Expr, want: &DTy, locals: &Locals<'l>) -> bool {
        self.left.set(FAR);
        self.conforms(e, want, locals)
    }

    /// Whether what `e` gives, when it gives something, is a `want`.
    fn conforms(&self, e: &Expr, want: &DTy, locals: &Locals<'l>) -> bool {
        if self.facts.check_is_trivial(want) {
            return true;
        }
        let Some(left) = self.left.get().checked_sub(1) else { return false };
        self.left.set(left);
        let same = |x: &Expr| self.conforms(x, want, locals);
        match (&e.kind, self.open(want)) {
            (ExprKind::If { then, els, .. }, _) => same(then) && same(els),
            (ExprKind::Match { arms, .. }, _) => arms.iter().all(|a| same(&a.value)),
            (ExprKind::Else { value, fallback, unwrap: false }, _) => same(value) && same(fallback),
            (ExprKind::Else { value, fallback, unwrap: true }, _) => {
                self.conforms(value, &DTy::Option(Box::new(want.clone())), locals) && same(fallback)
            }
            (ExprKind::Block(b), _) => self.returned(b, want, locals),
            // It gives nothing.
            (ExprKind::Fail { .. } | ExprKind::Hole(_), _) => true,
            (ExprKind::None, DTy::Option(_)) => true,
            (ExprKind::Some(x), DTy::Option(t)) => self.conforms(x, t, locals),
            (ExprKind::List(xs), DTy::List(t) | DTy::Array(t, _)) | (ExprKind::SetOf(xs), DTy::Set(t)) => {
                xs.iter().all(|x| self.conforms(x, t, locals))
            }
            (ExprKind::MapOf(xs), DTy::Map(k, v)) => {
                xs.iter().all(|(a, b)| self.conforms(a, k, locals) && self.conforms(b, v, locals))
            }
            (ExprKind::Tuple(xs), DTy::Tuple(ts)) => xs.iter().zip(ts).all(|(x, t)| self.conforms(x, t, locals)),
            (ExprKind::Construct { ty, .. } | ExprKind::Variant { ty, .. } | ExprKind::With { ty, .. }, _) => {
                self.implies(&DTy::Named(*ty), want)
            }
            (ExprKind::Local(name), _) => {
                locals.get(name.as_str()).is_some_and(|from| {
                    from.iter().all(|from| match from {
                        Source::Held(d) => self.implies(d, want),
                        Source::Is(x) => same(x),
                        Source::Each(xs) => self.conforms(xs, &list(want), locals),
                        Source::Anywhere => false,
                    })
                }) || self.is_inside(e, want)
            }
            (ExprKind::Prim { op, args, .. }, open) => {
                self.made(*op, args, want, open, locals) || self.is_inside(e, want)
            }
            _ => self.held(e).is_some_and(|d| self.implies(d, want)) || self.is_inside(e, want),
        }
    }

    /// Whether `e` is an `Int` that never leaves the range `want`.
    fn is_inside(&self, e: &Expr, want: &DTy) -> bool {
        let DTy::Range { lo, hi, inclusive } = self.open(want) else { return false };
        let last = if *inclusive { Some(*hi) } else { hi.checked_sub(1) };
        self.intervals.of(e).is_some_and(|i| *lo <= i.lo && last.is_some_and(|last| i.hi <= last))
    }

    /// Whether every value that a `return` in the block gives is a `want`. One of a block inside it is asked too.
    fn returned(&self, b: &Block, want: &DTy, locals: &Locals<'l>) -> bool {
        let mut all = true;
        walk::stmts(b.stmts.as_slice(), &mut |s| {
            if let StmtKind::Return(value) = &s.kind {
                all = all && value.as_ref().is_some_and(|x| self.conforms(x, want, locals));
            }
        });
        all
    }

    /// The same of what `op` makes of `args`, for the operations that hand on what they are given. `open` is `want`
    /// without its names.
    fn made(&self, op: Prim, args: &[Expr], want: &DTy, open: &DTy, locals: &Locals<'l>) -> bool {
        let is = |i: usize, want: &DTy| args.get(i).is_some_and(|x| self.conforms(x, want, locals));
        // A map whose values are to be of the type `v`.
        let in_map = |v: &DTy| match args.first().map(|m| &m.ty) {
            Some(LTy::Map(k, _)) => is(0, &DTy::Map(Box::new(DTy::Unchecked(k.clone())), Box::new(v.clone()))),
            _ => false,
        };
        // An array whose items are to be of the type `t`.
        let in_array = |t: &DTy| match args.first().map(|x| &x.ty) {
            Some(LTy::Array(_, n)) => is(0, &DTy::Array(Box::new(t.clone()), *n)),
            _ => false,
        };
        match (op, open) {
            (
                Prim::ListIndex
                | Prim::ListFirst
                | Prim::ListLast
                | Prim::ListMin
                | Prim::ListMax
                | Prim::ListMinBy
                | Prim::ListMaxBy,
                _,
            ) => is(0, &list(want)),
            (Prim::MapIndex, _) => in_map(want),
            (Prim::ArrayIndex, _) => in_array(want),
            (Prim::ArrayList, DTy::List(t)) => in_array(t),
            (Prim::ArrayFill, DTy::Array(t, _)) => is(0, t),
            (Prim::ListGet | Prim::ListFind, DTy::Option(t)) => is(0, &list(t)),
            (Prim::MapGet, DTy::Option(t)) => in_map(t),
            (Prim::MapValues, DTy::List(t)) => in_map(t),
            (
                Prim::ListFilter
                | Prim::ListDistinct
                | Prim::ListSort
                | Prim::ListSortBy
                | Prim::ListReversed
                | Prim::ListTake
                | Prim::ListDrop
                | Prim::ListRemove,
                DTy::List(_),
            ) => is(0, open),
            (Prim::ListConcat, DTy::List(_)) => is(0, open) && is(1, open),
            (Prim::ListPush, DTy::List(t)) => is(0, open) && is(1, t),
            (Prim::ListInsert, DTy::List(t)) => is(0, open) && is(2, t),
            (Prim::ListFold, _) => is(1, want) && self.applied(args.get(2), want, locals),
            (Prim::ListMap, DTy::List(t)) => self.applied(args.get(1), t, locals),
            (Prim::ListFlatMap, DTy::List(_)) => self.applied(args.get(1), open, locals),
            _ => false,
        }
    }

    /// Whether everything that the function `f` gives is a `want`.
    fn applied(&self, f: Option<&Expr>, want: &DTy, locals: &Locals<'l>) -> bool {
        match f.map(|f| &f.kind) {
            Some(ExprKind::Lambda(l)) => match &l.body {
                LambdaBody::Expr(e) => self.conforms(e, want, locals),
                LambdaBody::Block(b) => self.returned(b, want, locals),
            },
            _ => false,
        }
    }

    /// The type that the place `e` reads is always held to.
    fn held(&self, e: &Expr) -> Option<&'l DTy> {
        let lir = self.lir;
        match &e.kind {
            ExprKind::Const(c) => lir.constant(*c).declared.as_ref(),
            ExprKind::State(s) | ExprKind::WorldState { state: s, .. } => Some(&lir.state(*s).check),
            ExprKind::CallFn { func, .. } => lir.func(*func).result_check.as_ref(),
            ExprKind::CallRule { rule, .. } => lir.rule(*rule).result_check.as_ref(),
            ExprKind::Field { ty, index, .. } => match &lir.ty(*ty).def {
                TypeDef::Record { fields } => Some(&fields.get(*index as usize)?.check),
                _ => None,
            },
            _ => None,
        }
    }

    /// Whether every value that is a `have` is a `want`. Both are of one type, but for names, ranges and claims.
    fn implies(&self, have: &DTy, want: &DTy) -> bool {
        let open = self.open(want);
        if self.facts.check_is_trivial(want) || have == want || have == open {
            return true;
        }
        match (have, open) {
            (DTy::Range { lo, hi, inclusive }, DTy::Range { lo: from, hi: to, inclusive: whole }) => {
                from <= lo && (hi < to || hi == to && (*whole || !inclusive))
            }
            (DTy::List(a), DTy::List(b))
            | (DTy::Array(a, _), DTy::Array(b, _))
            | (DTy::Set(a), DTy::Set(b))
            | (DTy::Option(a), DTy::Option(b)) => self.implies(a, b),
            (DTy::Map(k, v), DTy::Map(l, w)) => self.implies(k, l) && self.implies(v, w),
            (DTy::Tuple(a), DTy::Tuple(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| self.implies(a, b)),
            (DTy::Where(base, _), _) => self.implies(base, want),
            (DTy::Named(t), _) => match &self.lir.ty(*t).def {
                TypeDef::Alias { of } => self.implies(of, want),
                _ => false,
            },
            _ => false,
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
}

fn list(of: &DTy) -> DTy {
    DTy::List(Box::new(of.clone()))
}

/// The expressions of a function or a rule, and its locals.
struct Part<'l> {
    exprs: Vec<&'l Expr>,
    locals: Locals<'l>,
}

impl<'l> Part<'l> {
    fn of(
        lir: &'l Lir,
        params: &'l [Param],
        body: &'l Body,
        pre: &'l [Contract],
        post: &'l [Contract],
        guards: &'l [Guard],
        result: Option<&'l DTy>,
    ) -> Part<'l> {
        let mut locals: Locals<'l> = params.iter().map(|p| (p.name.as_str(), vec![Source::Held(&p.check)])).collect();
        locals.insert("result", vec![result.map_or(Source::Anywhere, Source::Held)]);
        let conditions = pre.iter().chain(post).map(|c| &c.cond).chain(guards.iter().map(|g| &g.cond));
        let exprs: Vec<&Expr> = conditions.chain(body.expr()).collect();
        for e in &exprs {
            bound(lir, e, &mut |name, from| locals.entry(name).or_default().push(from));
        }
        Part { exprs, locals }
    }

    fn each(&self, f: &mut dyn FnMut(&'l Expr)) {
        self.exprs.iter().for_each(|e| walk::exprs(e, f));
    }
}

/// Every local that something inside `e` binds.
fn bound<'l>(lir: &'l Lir, e: &'l Expr, bind: &mut dyn FnMut(&'l str, Source<'l>)) {
    let pat = |p: &'l Pat, bind: &mut dyn FnMut(&'l str, Source<'l>)| {
        for step in &p.steps {
            if let PatStep::Bind { name, path, .. } = step {
                bind(name, field_at(lir, path).map_or(Source::Anywhere, Source::Held));
            }
        }
    };
    // The functions whose parameters are bound where they are given to an operation.
    let mut given: BTreeSet<*const Lambda> = BTreeSet::new();
    walk::exprs(e, &mut |x| match &x.kind {
        ExprKind::Prim { op, args, .. } => {
            if let (Some(xs), Some((l, item))) = (args.first(), takes_items(*op, args)) {
                given.insert(std::ptr::from_ref(l));
                for (i, (name, _)) in l.params.iter().enumerate() {
                    bind(name, if i == item { Source::Each(xs) } else { Source::Anywhere });
                }
            }
        }
        ExprKind::Lambda(l) if !given.contains(&std::ptr::from_ref::<Lambda>(l)) => {
            l.params.iter().for_each(|(name, _)| bind(name, Source::Anywhere));
        }
        ExprKind::Is { pat: p, .. } => pat(p, bind),
        ExprKind::Match { arms, .. } => arms.iter().for_each(|a| pat(&a.pat, bind)),
        _ => {}
    });
    walk::stmts(e, &mut |s| match &s.kind {
        StmtKind::Let { name, check: Some(d), .. } => bind(name, Source::Held(d)),
        StmtKind::Let { name, mutable: false, value, .. } => bind(name, Source::Is(value)),
        StmtKind::Let { name, .. } => bind(name, Source::Anywhere),
        StmtKind::For { var, iter, .. } => bind(var, Source::Each(iter)),
        StmtKind::Match { arms, .. } => arms.iter().for_each(|a| pat(&a.pat, bind)),
        _ => {}
    });
}

/// The declared type of the field that a path in a pattern ends in.
fn field_at<'l>(lir: &'l Lir, path: &[PathStep]) -> Option<&'l DTy> {
    let field = match (path.last()?, |ty: &TypeId| lir.types.get(ty.index()).map(|t| &t.def)) {
        (PathStep::Field { ty, index }, def) => match def(ty)? {
            TypeDef::Record { fields } => fields.get(*index as usize)?,
            _ => return None,
        },
        (PathStep::VariantField { ty, tag, index }, def) if ![lir.option_type, lir.result_type].contains(ty) => {
            match def(ty)? {
                TypeDef::Sum { variants } => variants.get(*tag as usize)?.fields.get(*index as usize)?,
                _ => return None,
            }
        }
        _ => return None,
    };
    Some(&field.check)
}

/// The function that `op` gives the items of its first argument, a list, and as which parameter.
fn takes_items(op: Prim, args: &[Expr]) -> Option<(&Lambda, usize)> {
    let (at, item) = match op {
        Prim::ListFilter
        | Prim::ListMap
        | Prim::ListFlatMap
        | Prim::ListAll
        | Prim::ListAny
        | Prim::ListFind
        | Prim::ListPosition
        | Prim::ListSumBy
        | Prim::ListMinBy
        | Prim::ListMaxBy
        | Prim::ListSortBy
        | Prim::ListGroupBy => (1, 0),
        Prim::ListFold => (2, 1),
        _ => return None,
    };
    match &args.get(at)?.kind {
        ExprKind::Lambda(l) => Some((l, item)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::panic)]

    use super::*;
    use crate::eval::{Machine, TRUSTED};
    use crate::facts::bounds::mark;
    use crate::facts::drawn::Draw;

    fn range(lo: i128, hi: i128) -> DTy {
        DTy::Range { lo, hi, inclusive: true }
    }

    /// A drawn program keeps its numbers where its checks ask for them. Here they need not be: `f` gives a number up to
    /// 100, `near` takes one, `wide` holds one up to 1,000, and nothing makes them small.
    fn loose(seed: u64) -> Lir {
        struct Loose;
        impl Rewrite for Loose {
            fn block(&mut self, b: &mut Block) {
                for s in &mut b.stmts {
                    if let StmtKind::Assign { place: Place { root: PlaceRoot::State(state), check, .. }, value } =
                        &mut s.kind
                    {
                        if state.index() == 1 {
                            *check = Some(range(-1_000, 1_000));
                        } else if let ExprKind::Prim { op: Prim::IntMod, args, .. } = &mut value.kind {
                            *value = args.remove(0);
                        }
                    }
                }
                statements(b, self);
            }
        }
        let mut lir = Draw::program(seed);
        lir.fns.iter_mut().filter_map(|f| f.body.expr_mut()).for_each(|e| Loose.expr(e));
        lir.rules.iter_mut().filter_map(|r| r.body.expr_mut()).for_each(|e| Loose.expr(e));
        lir.states[1].check = range(-1_000, 1_000);
        lir.rules[0].result_check = Some(range(-1_000, 1_000));
        lir.fns[0].params[0].check = range(-100, 100);
        lir.fns[1].result_check = Some(range(-100, 100));
        lir
    }

    /// The evaluator makes the checks that are trusted too, and says so of one that finds something.
    #[test]
    fn no_run_of_a_drawn_program_finds_what_is_trusted_wrong() {
        let (mut ended, mut stopped, mut params, mut results, mut writes, mut checked) = (0, 0, 0, 0, 0, 0);
        for seed in 0..2_000 {
            let mut lir = loose(seed);
            let intervals = mark(&mut lir);
            trust(&mut lir, &intervals);
            params += usize::from(lir.fns[0].params[0].trusted);
            results += usize::from(lir.fns[1].result_trusted) + usize::from(lir.rules[0].result_trusted);
            for body in lir.fns.iter().filter_map(|f| f.body.expr()) {
                walk::stmts(body, &mut |s| {
                    if let StmtKind::Assign { place, .. } = &s.kind
                        && place.whole_state().is_some()
                    {
                        *(if place.trusted { &mut writes } else { &mut checked }) += 1;
                    }
                });
            }
            let Ok(mut m) = Machine::new(&lir) else { panic!("{seed}: no machine") };
            for end in Draw::run(&mut m, seed) {
                assert_ne!(end, Err(TRUSTED), "{seed}");
                *(if end.is_ok() { &mut ended } else { &mut stopped }) += 1;
            }
        }
        println!(
            "{ended} ended, {stopped} stopped; trusted: {params} of `near`, {results} results, {writes} writes; {checked} writes not"
        );
        assert!(ended > 1_000 && params > 100 && results > 2_000 && writes > 500 && checked > 500);
    }
}
