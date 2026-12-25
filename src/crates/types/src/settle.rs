//! What the types say of a program, written into it: a member of a declared type becomes the call it is, its first
//! argument the value or the place in front of the dot, and its name the declaration's, as every other name is. So
//! nobody behind the typer asks what stands after a dot, but for what the language declares.

use crate::infer::signature;
use crate::{Member, Type, Typed};
use spec_lang_ir::{
    Arg, Args, AtomicOp, Callee, Change, CoreHead, DeclRef, Expr, ExprId, ExprKind, Name, NameTarget, NameUse, Order,
    Place, PlaceRoot, PlaceStep, Program, Stmt, StmtKind, Take, TypeId, change, slots_of,
};
use spec_lang_syntax::Span;
use spec_lang_syntax::lexer::lex_from;
use spec_lang_syntax::token::TokenKind;
use std::collections::BTreeMap;

/// Makes the calls. `typed` is of `p`, and still is behind it. What a mistake hides stays as it is written. Gives the
/// declaration that the first word behind each of these places means, for [`name`].
pub(crate) fn settle(p: &mut Program, typed: &mut Typed) -> Vec<(Span, DeclRef)> {
    let is_atomic = |m: &Member| *m == Member::Core(CoreHead::Atomic);
    if p.members.is_empty() && !typed.members.values().any(is_atomic) {
        return Vec::new();
    }
    let names = |d: &DeclRef| signature(p, *d).0.iter().map(|x| x.name).collect();
    let params: BTreeMap<DeclRef, Vec<Name>> = p.members.values().map(|d| (*d, names(d))).collect();
    let mut calls = Calls { typed, params, next: p.expr_count, named: Vec::new() };
    change(p, &mut calls);
    p.expr_count = calls.next;
    calls.named
}

/// Adds what [`settle`] gave to the names of the program.
pub(crate) fn name(p: &mut Program, called: Vec<(Span, DeclRef)>) {
    if called.is_empty() {
        return;
    }
    let words = called.into_iter().filter_map(|(behind, d)| {
        let text = p.sources.get(behind.file)?.text.as_str();
        let word = lex_from(behind.file, text, behind.lo as usize).into_iter().find(|t| t.kind == TokenKind::Word)?;
        Some(NameUse { span: word.span, to: NameTarget::Decl(d) })
    });
    let words: Vec<NameUse> = words.collect();
    p.names.extend(words);
    p.names.sort_by_key(|n| (n.span.file, n.span.lo));
    p.names.dedup_by_key(|n| (n.span.file, n.span.lo));
}

/// In the order of core's `type Ordering`.
const ORDERS: [Order; 4] = [Order::Relaxed, Order::Acquire, Order::Release, Order::Seq];

/// What a checked program owns, by expression: the uses of locals that end or hand on what they own, and the values that
/// become owned by a `return`.
#[derive(Debug, Default)]
pub struct Owned {
    pub takes: BTreeMap<ExprId, Take>,
    pub mints: BTreeMap<ExprId, TypeId>,
}

/// Writes that into the program.
pub fn settle_owned(p: &mut Program, typed: &mut Typed, owned: Owned) {
    let mut owns = Owns { owned, typed, next: p.expr_count };
    change(p, &mut owns);
    p.expr_count = owns.next;
}

struct Owns<'t> {
    owned: Owned,
    typed: &'t mut Typed,
    next: u32,
}

impl Change for Owns<'_> {
    fn expr(&mut self, e: &mut Expr) {
        if let Some(ty) = self.owned.mints.remove(&e.id) {
            let id = ExprId(self.next);
            self.next += 1;
            self.typed.types.push(Type::Named(ty, Vec::new()));
            let span = e.span;
            let value = Box::new(std::mem::replace(e, Expr::new(ExprKind::Unit, span)));
            *e = Expr { id, kind: ExprKind::Mint { ty, value }, span };
        } else if let (Some(how), ExprKind::Local(name)) = (self.owned.takes.remove(&e.id), &mut e.kind) {
            e.kind = ExprKind::Take { name: *name, how };
        }
    }
}

struct Calls<'t> {
    typed: &'t mut Typed,
    /// The names of the parameters of each member.
    params: BTreeMap<DeclRef, Vec<Name>>,
    /// The number of the next expression that no source writes.
    next: u32,
    /// What the first word behind each of these means.
    named: Vec<(Span, DeclRef)>,
}

/// A call of a member: which one, how many parameters it has, and where each argument behind the first one goes.
struct Fit {
    callee: Callee,
    params: usize,
    slots: Vec<usize>,
}

impl Fit {
    fn call(self, first: Expr, args: Vec<Arg>) -> ExprKind {
        let others = self.slots.into_iter().map(|slot| slot + 1).zip(args.into_iter().map(|a| a.value));
        let args = Args::given(self.params, std::iter::once((0, first)).chain(others));
        ExprKind::Call { callee: self.callee, targs: Vec::new(), args }
    }
}

impl Calls<'_> {
    /// How `d` is called with `args` behind its first one. `None` where they do not fit it.
    fn fit(&self, d: DeclRef, args: &[Arg]) -> Option<Fit> {
        let callee = match d {
            DeclRef::Fn(f) => Callee::Fn(f),
            DeclRef::Rule(r) => Callee::Rule(r),
            _ => return None,
        };
        let names: Vec<&str> = self.params.get(&d)?.iter().map(|n| n.as_str()).collect();
        let slots = slots_of(names.get(1..)?, args.iter().map(|a| (a.name.as_deref(), a.span))).ok()?;
        Some(Fit { callee, params: names.len(), slots })
    }

    /// `head.store(n, release)`. What is called on no place stays as it is, for `check` to refuse.
    fn atomic(&mut self, e: &mut Expr) {
        let ExprKind::Method { recv, name, args } = &e.kind else { return };
        let op = match name.as_str() {
            "load" => AtomicOp::Load,
            "store" => AtomicOp::Store,
            "replace_if" => AtomicOp::ReplaceIf,
            _ => AtomicOp::FetchAdd,
        };
        let names: &[&str] = match op {
            AtomicOp::Load => &["o"],
            AtomicOp::Store => &["x", "o"],
            AtomicOp::ReplaceIf => &["old", "new", "o"],
            AtomicOp::FetchAdd => &["n", "o"],
        };
        let Ok(slots) = slots_of(names, args.iter().map(|a| (a.name.as_deref(), a.span))) else { return };
        let mut given: Vec<(usize, &Expr)> = slots.into_iter().zip(args.iter().map(|a| &a.value)).collect();
        given.sort_by_key(|(slot, _)| *slot);
        let mut given: Vec<Expr> = given.into_iter().map(|(_, x)| x.clone()).collect();
        let order = match given.pop().map(|x| x.kind) {
            Some(ExprKind::Variant { tag, .. }) => ORDERS.get(tag as usize).copied(),
            _ => None,
        };
        let mut fields = Vec::new();
        if let (Some(order), Some(place)) = (order, self.place(recv, &mut fields)) {
            self.typed.places.insert((place.span.file, place.span.lo), fields);
            e.kind = ExprKind::Atomic { place, op, args: given, order };
        }
    }

    /// The place that `e` reads, and the fields it goes through.
    fn place(&self, e: &Expr, fields: &mut Vec<(TypeId, u32)>) -> Option<Place> {
        let whole = |root| Some(Place { root, path: Vec::new(), span: e.span });
        let (recv, step) = match &e.kind {
            ExprKind::State(s) => return whole(PlaceRoot::State(*s)),
            ExprKind::Local(name) => return whole(PlaceRoot::Local { name: *name, ty: None }),
            ExprKind::Prop { recv, name } => (recv, PlaceStep::Field(*name)),
            ExprKind::Index { recv, key } => (recv, PlaceStep::Index((**key).clone())),
            _ => return None,
        };
        let mut place = self.place(recv, fields)?;
        if let Some(Member::Field { ty, index }) = self.typed.members.get(e.id) {
            fields.push((*ty, *index));
        }
        place.path.push(step);
        place.span = e.span;
        Some(place)
    }

    fn made(&mut self, kind: ExprKind, span: Span, t: Type) -> Expr {
        let id = ExprId(self.next);
        self.next += 1;
        self.typed.types.push(t);
        Expr { id, kind, span }
    }
}

impl Change for Calls<'_> {
    fn expr(&mut self, e: &mut Expr) {
        let d = match self.typed.members.get(e.id) {
            Some(Member::Decl(d)) => *d,
            Some(Member::Core(CoreHead::Atomic)) => return self.atomic(e),
            _ => return,
        };
        let ExprKind::Method { recv, args, .. } = &mut e.kind else { return };
        let Some(fit) = self.fit(d, args) else { return };
        self.named.push((Span { lo: recv.span.hi, ..e.span }, d));
        let first = std::mem::replace(&mut **recv, Expr::new(ExprKind::Unit, e.span));
        e.kind = fit.call(first, std::mem::take(args));
        self.typed.members.remove(e.id);
    }

    fn stmt(&mut self, s: &mut Stmt) {
        let StmtKind::MemberCall { place, args, .. } = &mut s.kind else { return };
        let starts = (s.span.file, s.span.lo);
        if let Some(op) = self.typed.changes.remove(&starts) {
            let args = std::mem::take(args).into_iter().map(|a| a.value).collect();
            s.kind = StmtKind::Mutate { place: place.clone(), op, args };
            return;
        }
        let Some(fit) = self.typed.calls.get(&starts).and_then(|called| self.fit(called.decl, args)) else { return };
        let Some(called) = self.typed.calls.remove(&starts) else { return };
        let (place, args) = (place.clone(), std::mem::take(args));
        let at = place.span;
        self.named.push((Span { lo: at.hi, ..s.span }, called.decl));
        let first = self.made(ExprKind::Borrow { mutable: true, place }, at, called.on);
        let call = self.made(fit.call(first, args), s.span, called.gives);
        if !called.own.is_empty() {
            self.typed.insts.insert(call.id, called.own);
        }
        s.kind = StmtKind::Expr(call);
    }
}
