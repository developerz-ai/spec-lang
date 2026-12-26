//! Which divisions cannot meet a 0, by what a reader sees where they stand (`docs/idea/30-type-rules.md`, Fails): the
//! written type of the divisor leaves 0 out, or a condition around the place does, of a name that keeps its value; so do
//! a sum and a product of such parts. What it takes a proof to see is not looked for: such a division owes `DivByZero`.

use crate::{Member, Type, Typed};
use spec_lang_ir::num::Ratio;
use spec_lang_ir::shape::open;
use spec_lang_ir::visit::{exprs_of, walk_block, walk_blocks, walk_blocks_in_expr, walk_expr};
use spec_lang_ir::{
    BinOp, Block, Body, Callee, CmpOp, DeclRef, Expr, ExprId, ExprKind, Mode, Param, Program, StmtKind, Ty, TypeDef,
    UnOp,
};
use spec_lang_syntax::Span;
use std::collections::BTreeSet;

/// The divisions of the program whose divisor is no 0.
pub(crate) fn divisions(p: &Program, typed: &Typed) -> BTreeSet<ExprId> {
    p.own().flat_map(|d| Around::of(p, typed, d).divisions()).collect()
}

/// What is known of a number: on which side of 0 it is not.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Sign {
    NoZero,
    NeverNegative,
}

const SIGNS: [Sign; 2] = [Sign::NoZero, Sign::NeverNegative];

impl Sign {
    fn of(self, n: Ratio) -> bool {
        match self {
            Sign::NoZero => n != Ratio::ZERO,
            Sign::NeverNegative => n >= Ratio::ZERO,
        }
    }

    /// Whether every `x` has it for which `x op n` is `holds`.
    fn follows(self, op: CmpOp, n: Ratio, holds: bool) -> bool {
        let zero = Ratio::ZERO;
        match self {
            Sign::NoZero => compare(op, zero, n).is_some_and(|by| by != holds),
            Sign::NeverNegative => {
                let above = [[CmpOp::Lt, CmpOp::Le, CmpOp::Ne], [CmpOp::Eq, CmpOp::Gt, CmpOp::Ge]];
                n >= zero && above[usize::from(holds)].contains(&op)
            }
        }
    }
}

/// What a condition may speak of.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Of<'p> {
    Local(&'p str),
    /// A value parameter, `n` of `Ring[T, n: Int]`: it keeps its value.
    Generic(u32),
}

impl<'p> Of<'p> {
    fn read(e: &'p Expr) -> Option<Self> {
        match &e.kind {
            ExprKind::Local(name) => Some(Of::Local(name)),
            ExprKind::Generic(i) => Some(Of::Generic(*i)),
            _ => None,
        }
    }
}

/// A name, and where in the text something is known of it.
struct Known<'p> {
    within: Span,
    name: Of<'p>,
}

impl Known<'_> {
    fn covers(&self, name: Of<'_>, at: Span) -> bool {
        let Span { file, lo, hi } = self.within;
        self.name == name && at.file == file && lo <= at.lo && at.hi <= hi
    }
}

/// What the text of one declaration says of its names. Nothing shadows, so within a span a name is one local.
struct Around<'p> {
    p: &'p Program,
    typed: &'p Typed,
    exprs: Vec<&'p Expr>,
    steps: Option<&'p Block>,
    /// Names whose value may change.
    changes: Vec<Known<'p>>,
    signs: Vec<(Sign, Known<'p>)>,
}

impl<'p> Around<'p> {
    fn of(p: &'p Program, typed: &'p Typed, d: DeclRef) -> Self {
        let steps = if let DeclRef::Test(t) = d { Some(&p.test(t).body) } else { None };
        Around { p, typed, exprs: exprs_of(p, d), steps, changes: Vec::new(), signs: Vec::new() }.read(d)
    }

    fn each(&self, f: &mut dyn FnMut(&'p Expr)) {
        self.exprs.iter().for_each(|e| walk_expr(self.p, e, f));
        self.steps.iter().for_each(|b| walk_block(self.p, b, f));
    }

    /// The divisor of `e`, where `e` can fail for one.
    fn divisor(&self, e: &'p Expr) -> Option<&'p Expr> {
        match &e.kind {
            ExprKind::Binary(BinOp::Mod | BinOp::Div, _, by) => Some(by),
            ExprKind::Method { name, args, .. } => {
                let Some(Member::Core(head)) = self.typed.member(e) else { return None };
                let sig = self.p.core.members.get(*head, name)?;
                sig.fails.iter().any(|f| f == "DivByZero").then(|| args.first().map(|a| &a.value))?
            }
            _ => None,
        }
    }

    fn divisions(self) -> Vec<ExprId> {
        let mut out = Vec::new();
        self.each(&mut |e| out.extend(self.divisor(e).filter(|by| self.is(Sign::NoZero, by)).map(|_| e.id)));
        out
    }

    /// Conditions first, since a `let` may take its value from a name they speak of.
    fn read(mut self, d: DeclRef) -> Self {
        let mut divides = false;
        self.each(&mut |e| divides |= self.divisor(e).is_some());
        if !divides {
            return self;
        }
        let whole: Vec<Span> = self.exprs.iter().map(|e| e.span).chain(self.steps.map(|b| b.span)).collect();
        let (p, params) = (self.p, params_of(self.p, d));
        for x in params {
            for within in whole.iter().copied() {
                if x.mode == Mode::Val {
                    self.typed_as(&x.ty, within, &x.name);
                } else {
                    self.changes.push(Known { within, name: Of::Local(&x.name) });
                }
            }
        }
        let mut blocks: Vec<&'p Block> = Vec::new();
        self.exprs.iter().for_each(|e| walk_blocks_in_expr(p, e, &mut |b| blocks.push(b)));
        self.steps.iter().for_each(|b| walk_blocks(p, b, &mut |b| blocks.push(b)));
        for (within, name, mutable, ..) in blocks.iter().flat_map(|b| lets(b)) {
            if mutable {
                self.changes.push(Known { within, name: Of::Local(name) });
            }
        }
        let (pre, guards, body, post) = match d {
            DeclRef::Fn(f) => (&p.func(f).pre[..], &[][..], &p.func(f).body, &p.func(f).post[..]),
            DeclRef::Rule(r) => (&p.rule(r).pre[..], &p.rule(r).guards[..], &p.rule(r).body, &p.rule(r).post[..]),
            _ => (&[][..], &[][..], &Body::Declared, &[][..]),
        };
        // What a call goes through, in its order: each condition holds in all that stands behind it. The span of a guard
        // is that of its error too, whose data may divide.
        let asked = pre.iter().map(|c| (&c.cond, c.span)).chain(guards.iter().map(|g| (&g.cond, g.span)));
        let asked: Vec<(&'p Expr, Span)> = asked.collect();
        let last = body.expr().map(|b| b.span).into_iter().chain(post.iter().map(|c| c.span));
        let last: Vec<Span> = last.collect();
        for (i, (cond, _)) in asked.iter().enumerate() {
            let behind = asked[i + 1..].iter().map(|(_, span)| *span).chain(last.iter().copied());
            behind.for_each(|within| self.learn(cond, true, within));
        }
        let mut ways: Vec<(&'p Expr, bool, Span)> = Vec::new();
        self.each(&mut |e| match &e.kind {
            ExprKind::If { cond, then, els } => ways.extend([(&**cond, true, then.span), (&**cond, false, els.span)]),
            // The right side runs only where the left one has not decided.
            ExprKind::Binary(op @ (BinOp::And | BinOp::Or | BinOp::Implies), a, b) => {
                ways.push((a, *op != BinOp::Or, b.span));
            }
            _ => {}
        });
        for s in blocks.iter().flat_map(|b| &b.stmts) {
            if let StmtKind::If { cond, then, els } = &s.kind {
                ways.push((cond, true, then.span));
                ways.extend(els.iter().map(|b| (cond, false, b.span)));
            }
        }
        ways.into_iter().for_each(|(cond, holds, within)| self.learn(cond, holds, within));
        for (within, name, mutable, ty, value) in blocks.iter().flat_map(|b| lets(b)) {
            if let Some(ty) = ty {
                self.typed_as(ty, within, name);
            }
            for sign in SIGNS {
                if !mutable && self.is(sign, value) {
                    self.signs.push((sign, Known { within, name: Of::Local(name) }));
                }
            }
        }
        self
    }

    /// What the type says that is written for a name.
    fn typed_as(&mut self, ty: &Ty, within: Span, name: &'p str) {
        let said = SIGNS.into_iter().filter(|sign| says(self.p, ty, *sign));
        self.signs.extend(said.map(|sign| (sign, Known { within, name: Of::Local(name) })));
    }

    /// `cond` is `holds` within `within`: what is known of names there.
    fn learn(&mut self, cond: &'p Expr, holds: bool, within: Span) {
        let mut found = Vec::new();
        said_by(self.p, cond, holds, &mut found);
        for (sign, name, at) in found {
            if at.file == within.file && !self.changes.iter().any(|k| k.covers(name, at)) {
                self.signs.push((sign, Known { within, name }));
            }
        }
    }

    fn is(&self, sign: Sign, e: &Expr) -> bool {
        if let Some(name) = Of::read(e) {
            return self.signs.iter().any(|(f, k)| *f == sign && k.covers(name, e.span));
        }
        match &e.kind {
            // Only an `Int` is exact: a machine word wraps to 0, and a `Float` near 0 becomes one.
            ExprKind::Binary(op @ (BinOp::Add | BinOp::Mul), a, b)
                if matches!(self.typed.ty(e), Some(Type::Int(_))) =>
            {
                let both = |sign| self.is(sign, a) && self.is(sign, b);
                match (op, sign) {
                    (BinOp::Add, Sign::NoZero) => both(Sign::NeverNegative) && (self.is(sign, a) || self.is(sign, b)),
                    _ => both(sign),
                }
            }
            ExprKind::Prop { name, .. } if matches!(self.typed.member(e), Some(Member::Core(_))) => {
                sign == Sign::NeverNegative && name == "size"
            }
            _ => match self.written(e) {
                Some(ty) => says(self.p, ty, sign),
                None => number(self.p, e).is_some_and(|n| sign.of(n)),
            },
        }
    }

    /// The type that is written for `e` where it is declared.
    fn written(&self, e: &Expr) -> Option<&'p Ty> {
        let p = self.p;
        match &e.kind {
            ExprKind::State(s) => Some(&p.state(*s).ty),
            ExprKind::Prop { .. } => match self.typed.member(e)? {
                Member::Field { ty, index } => match &p.ty(*ty).def {
                    TypeDef::Record(fields) => Some(&fields.get(*index as usize)?.ty),
                    _ => None,
                },
                _ => None,
            },
            ExprKind::Call { callee: Callee::Fn(f), .. } => p.func(*f).result.as_ref(),
            ExprKind::Call { callee: Callee::Rule(r), .. } => p.rule(*r).result.as_ref(),
            _ => None,
        }
    }
}

pub(crate) fn params_of(p: &Program, d: DeclRef) -> &[Param] {
    match d {
        DeclRef::Fn(f) => &p.func(f).params,
        DeclRef::Rule(r) => &p.rule(r).params,
        DeclRef::Test(t) => &p.test(t).params,
        DeclRef::Law(l) => &p.law(l).params,
        _ => &[],
    }
}

type Let<'p> = (Span, &'p str, bool, Option<&'p Ty>, &'p Expr);

/// Each `let` and `var` of a block, with the text behind it in which its name stands.
fn lets<'p>(b: &'p Block) -> impl Iterator<Item = Let<'p>> {
    b.stmts.iter().filter_map(|s| match &s.kind {
        StmtKind::Let { name, mutable, ty, value } => {
            Some((Span { lo: s.span.hi, ..b.span }, &**name, *mutable, ty.as_ref(), value))
        }
        _ => None,
    })
}

/// Whether every value of this type has it: its range or its claim says so.
fn says(p: &Program, ty: &Ty, sign: Sign) -> bool {
    let (of, claims) = open(p, ty);
    let by_range = match (&*of, sign) {
        (Ty::Range(r), Sign::NoZero) => r.lo > Ratio::ZERO || r.hi < Ratio::ZERO || r.hi == Ratio::ZERO && !r.inclusive,
        (Ty::Range(r), Sign::NeverNegative) => r.lo >= Ratio::ZERO,
        _ => false,
    };
    by_range
        || claims.iter().any(|c| {
            let mut found = Vec::new();
            said_by(p, &p.claim(c.id).expr, true, &mut found);
            found.iter().any(|(f, name, _)| *f == sign && *name == Of::Local("self"))
        })
}

/// What follows for the names in `cond` where it is `holds`.
fn said_by<'p>(p: &'p Program, cond: &'p Expr, holds: bool, out: &mut Vec<(Sign, Of<'p>, Span)>) {
    match &cond.kind {
        ExprKind::Unary(UnOp::Not, x) => said_by(p, x, !holds, out),
        ExprKind::Binary(op, a, b) => {
            let (of_a, of_b) = match op {
                BinOp::And if holds => (true, true),
                BinOp::Or if !holds => (false, false),
                BinOp::Implies if !holds => (true, false),
                _ => return,
            };
            said_by(p, a, of_a, out);
            said_by(p, b, of_b, out);
        }
        // Of a chain that does not hold, nobody knows which part does not.
        ExprKind::Compare(first, rest) if holds || rest.len() == 1 => {
            let mut left = &**first;
            for (op, right) in rest {
                for (x, op, by) in [(left, *op, right), (right, turned(*op), left)] {
                    if let (Some(name), Some(n)) = (Of::read(x), number(p, by)) {
                        let signs = SIGNS.into_iter().filter(|sign| sign.follows(op, n, holds));
                        out.extend(signs.map(|sign| (sign, name, x.span)));
                    }
                }
                left = right;
            }
        }
        _ => {}
    }
}

/// `a op b` with its sides changed over.
fn turned(op: CmpOp) -> CmpOp {
    match op {
        CmpOp::Lt => CmpOp::Gt,
        CmpOp::Le => CmpOp::Ge,
        CmpOp::Gt => CmpOp::Lt,
        CmpOp::Ge => CmpOp::Le,
        CmpOp::Eq | CmpOp::Ne | CmpOp::In => op,
    }
}

fn compare(op: CmpOp, a: Ratio, b: Ratio) -> Option<bool> {
    match op {
        CmpOp::Eq => Some(a == b),
        CmpOp::Ne => Some(a != b),
        CmpOp::Lt => Some(a < b),
        CmpOp::Le => Some(a <= b),
        CmpOp::Gt => Some(a > b),
        CmpOp::Ge => Some(a >= b),
        CmpOp::In => None,
    }
}

/// A number that is written, or a constant that is one.
fn number(p: &Program, e: &Expr) -> Option<Ratio> {
    match &e.kind {
        ExprKind::Int(n) => Some(Ratio::from(*n)),
        ExprKind::Num(n) => n.ratio().ok(),
        ExprKind::Const(c) => number(p, &p.constant(*c).value),
        ExprKind::Unary(UnOp::Neg, x) => Ratio::ZERO.sub(number(p, x)?).ok(),
        _ => None,
    }
}
