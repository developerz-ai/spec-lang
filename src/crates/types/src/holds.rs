//! What a condition is whatever the values are: two sides that are one text, literals, what the declared types say of a
//! number, and conditions that shut each other out. It is no solver: what it does not see here is not settled.
//!
//! What a named constant holds is not looked at, for whoever edits it changes the answer: `const DEBUG = false;` is a
//! switch, and `law fits() = MIN <= MAX;` a question.

use crate::{Type, Typed};
use spec_lang_diag::Diag;
use spec_lang_ir::shape::open;
use spec_lang_ir::visit::{inside, walk_expr};
use spec_lang_ir::{Arg, BinOp, CmpOp, Expr, ExprKind, LambdaBody, Param, Program, Ty, TypeDef, UnOp};
use spec_lang_syntax::Span;

/// The conditions of one declaration.
#[derive(Clone, Copy, Debug)]
pub struct Settles<'p> {
    pub p: &'p Program,
    pub typed: &'p Typed,
    pub params: &'p [Param],
    /// What `self` is, in the claim of a type.
    pub this: Option<&'p Ty>,
}

/// A part of a condition of which one side asks nothing, and the side that says all of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cut {
    pub whole: Span,
    pub kept: Span,
    /// Whether that side needs parentheses where the whole stood.
    pub grouped: bool,
}

/// The least and the greatest number something can be.
type Bounds = (i128, i128);

/// What has to be so of a value for a condition to hold.
enum Limit<'p> {
    Within(Bounds),
    /// It is this text, or this variant without fields.
    Is(&'p Expr),
    /// It is any but this number, text or variant.
    IsNot(&'p Expr),
    Holds(bool),
}

impl<'p> Settles<'p> {
    /// What `e` is, `None` where that depends.
    pub fn holds(&self, e: &'p Expr) -> Option<bool> {
        match &e.kind {
            ExprKind::Bool(b) => Some(*b),
            ExprKind::Premise(x) => self.holds(x),
            ExprKind::Unary(UnOp::Not, x) => self.holds(x).map(|b| !b),
            ExprKind::Binary(op @ (BinOp::And | BinOp::Or), a, b) => {
                let ends = *op == BinOp::Or;
                match (self.holds(a), self.holds(b)) {
                    (Some(x), _) if x == ends => Some(ends),
                    // The left is asked first, and may fail.
                    (_, Some(x)) if x == ends && self.is_still(a) => Some(ends),
                    (Some(_), Some(x)) => Some(x),
                    _ => self.shuts_out(e, !ends).then_some(ends),
                }
            }
            ExprKind::Binary(BinOp::Implies, a, b) if self.are_one(a, b) => Some(true),
            ExprKind::Binary(BinOp::Implies, a, b) => match (self.holds(a), self.holds(b)) {
                (Some(false), _) => Some(true),
                // One that fails is one that does not hold.
                (_, Some(true)) if matches!(a.kind, ExprKind::Premise(_)) || self.is_still(a) => Some(true),
                (Some(true), Some(is)) => Some(is),
                _ => self.shuts_out(e, false).then_some(true),
            },
            ExprKind::Compare(first, rest) if self.is_still(e) => {
                let mut left: &'p Expr = first;
                let mut all = Some(true);
                for (op, right) in rest {
                    match self.compare(*op, left, right) {
                        Some(false) => return Some(false),
                        Some(true) => {}
                        None => all = None,
                    }
                    left = right;
                }
                all
            }
            ExprKind::Method { recv, name, .. } if self.is_still(recv) => {
                self.holds(self.asked_of_each(e)?).filter(|is| *is == (name == "all"))
            }
            _ => None,
        }
    }

    /// The part of `e`, which is `is`, that makes it so, and what that part is.
    pub fn cause(&self, e: &'p Expr, is: bool) -> (&'p Expr, bool) {
        let of = |sides: [(&'p Expr, bool); 2]| {
            let one = sides.into_iter().find(|(x, is)| self.holds(x) == Some(*is));
            one.map_or((e, is), |(x, is)| self.cause(x, is))
        };
        match &e.kind {
            ExprKind::Premise(x) => self.cause(x, is),
            ExprKind::Unary(UnOp::Not, x) => self.cause(x, !is),
            // Both of them make it so: all of it is the cause.
            ExprKind::Binary(BinOp::And, a, b) if !is => of([(a, false), (b, false)]),
            ExprKind::Binary(BinOp::Or, a, b) if is => of([(a, true), (b, true)]),
            ExprKind::Binary(BinOp::Implies, a, b) if is => of([(a, false), (b, true)]),
            ExprKind::Method { .. } => self.asked_of_each(e).map_or((e, is), |body| self.cause(body, is)),
            _ => (e, is),
        }
    }

    /// `body` of `xs.all(x => body)` and of `xs.any(x => body)`.
    fn asked_of_each(&self, e: &'p Expr) -> Option<&'p Expr> {
        let ExprKind::Method { name, args, .. } = &e.kind else { return None };
        let [Arg { value, .. }] = args.as_slice() else { return None };
        let ExprKind::Lambda(l) = &value.kind else { return None };
        match &self.p.lambda(*l).body {
            LambdaBody::Expr(body) if name == "all" || name == "any" => Some(body),
            _ => None,
        }
    }

    /// `d`, with what makes `e` be `is`.
    pub fn because(&self, d: Diag, e: &'p Expr, is: bool) -> Diag {
        let (at, is) = self.cause(e, is);
        match &at.kind {
            ExprKind::Compare(a, rest) => match rest.as_slice() {
                [(op, b)] if *op != CmpOp::In && self.are_one(a, b) => d.with_note("both sides are one"),
                _ => self.known_in(at).into_iter().fold(d, Diag::with_note),
            },
            ExprKind::Binary(..) if is => d.with_note("one side or the other holds of every value"),
            ExprKind::Binary(..) => d.with_note("the sides shut each other out"),
            _ => d,
        }
    }

    /// What is known of the numbers that `e` compares: "`n` is `0..=9` by its type".
    fn known_in(&self, e: &'p Expr) -> Vec<String> {
        let ExprKind::Compare(first, rest) = &e.kind else { return Vec::new() };
        let sides = [&**first].into_iter().chain(rest.iter().map(|(_, x)| x));
        let said = sides.filter(|x| number(x).is_none()).filter_map(|x| {
            let ((lo, hi), of) = (self.bounds(x)?, self.p.snippet(x.span));
            Some(if hi == i128::MAX {
                format!("`{of}` is never less than {lo}")
            } else {
                format!("`{of}` is `{lo}..={hi}` by its type")
            })
        });
        said.collect()
    }

    /// What can be left out of the claim `e` where it is false: `true implies b` says `b`, and `b and b` says `b`. The
    /// first is the outermost, and none stands in a side that is left out. Where they are gone the claim is no
    /// `E-VACUOUS`.
    pub fn cuts(&self, e: &'p Expr) -> Vec<Cut> {
        let (mut out, mut at) = (Vec::new(), e);
        loop {
            let kept = match &at.kind {
                ExprKind::Binary(BinOp::Implies, a, b) if self.holds(a) == Some(true) => b,
                _ => match self.kept_of(at) {
                    Some(a) => a,
                    None => break,
                },
            };
            out.push(Cut { whole: at.span, kept: kept.span, grouped: false });
            at = kept;
        }
        inside(self.p, at, &mut |x| self.cuts_in(x, &mut out));
        out
    }

    /// The same of what stands in another expression: only `b and b`, and an `if` that gives `b` either way.
    fn cuts_in(&self, e: &'p Expr, out: &mut Vec<Cut>) {
        let kept = self.kept_of(e);
        out.extend(kept.map(|a| Cut { whole: e.span, kept: a.span, grouped: self.needs_a_group(e.span, a) }));
        inside(self.p, kept.unwrap_or(e), &mut |x| self.cuts_in(x, out));
    }

    /// `b` of `b and b` and of `b or b`.
    pub fn one_of(&self, e: &'p Expr) -> Option<&'p Expr> {
        let ExprKind::Binary(BinOp::And | BinOp::Or, a, b) = &e.kind else { return None };
        self.are_one(a, b).then_some(&**a)
    }

    /// What says all of `e`: `b` of `b and b`, and of `if c then b else (b or b)`, which without the second `b` would be an
    /// `if` whose sides are one.
    fn kept_of(&self, e: &'p Expr) -> Option<&'p Expr> {
        match &e.kind {
            ExprKind::If { cond, then, els } if self.is_still(cond) && self.are_one(then, els) => Some(&**then),
            _ => self.one_of(e),
        }
    }

    /// The text of `kept`, a side of what stands at `whole`, as it can stand there.
    pub fn in_place_of(&self, whole: Span, kept: &Expr) -> String {
        let text = self.p.snippet(kept.span);
        if self.needs_a_group(whole, kept) { format!("({text})") } else { text.to_string() }
    }

    fn needs_a_group(&self, whole: Span, kept: &Expr) -> bool {
        let text = self.p.sources.get(whole.file).map_or("", |f| f.text.as_str());
        // Nothing binds tighter where it stands alone: between parentheses, as an argument, after `=>`.
        let before = text.get(..whole.lo as usize).map(str::trim_end).unwrap_or_default();
        let after = text.get(whole.hi as usize..).map(str::trim_start).unwrap_or_default();
        let is_alone = ["(", "[", ",", "=>", " =", "return", "assert"].iter().any(|x| before.ends_with(x))
            && [')', ']', ',', ';'].iter().any(|x| after.starts_with(*x));
        let is_open = matches!(
            kept.kind,
            ExprKind::Binary(..)
                | ExprKind::Compare(..)
                | ExprKind::Unary(..)
                | ExprKind::If { .. }
                | ExprKind::Else { .. }
        );
        is_open && !is_alone
    }

    /// Whether both are one text that says the same each time, and never fails: names, literals, fields and arithmetic. A
    /// call runs something, so it is none, a constructor's neither: it may refuse what it is given.
    pub fn are_one(&self, a: &Expr, b: &Expr) -> bool {
        a.span != b.span && self.say_one(a, b) && self.is_still(a)
    }

    /// Whether they are one text, or are where `b` stands for each `b or b` in them.
    fn say_one(&self, a: &Expr, b: &Expr) -> bool {
        self.are_one_text(a, b) || self.with_each_once(a, b) == Some(true)
    }

    fn are_one_text(&self, a: &Expr, b: &Expr) -> bool {
        let words = |e: &Expr| self.p.snippet(e.span).split_whitespace();
        words(a).eq(words(b))
    }

    /// Of two that are one where `b` stands for each `b or b`, whether there was any. Who writes `a or b and c` and
    /// `a or (b and c)` asks how it is read.
    fn with_each_once(&self, a: &Expr, b: &Expr) -> Option<bool> {
        let (x, y) = (self.once(a), self.once(b));
        let any = x.span != a.span || y.span != b.span;
        if self.are_one_text(x, y) {
            return Some(any);
        }
        match (&x.kind, &y.kind) {
            (ExprKind::Binary(op, a, b), ExprKind::Binary(other, c, d)) if op == other => {
                Some(self.with_each_once(a, c)? | self.with_each_once(b, d)? | any)
            }
            (ExprKind::Unary(op, a), ExprKind::Unary(other, b)) if op == other => {
                Some(self.with_each_once(a, b)? | any)
            }
            _ => None,
        }
    }

    /// `b` of `b or b`, however often, and of an `if` that gives `b` either way.
    fn once<'e>(&self, e: &'e Expr) -> &'e Expr {
        match &e.kind {
            ExprKind::Binary(BinOp::And | BinOp::Or, a, b) if self.say_one(a, b) => self.once(a),
            ExprKind::If { cond, then, els } if self.is_still(cond) && self.say_one(then, els) => self.once(then),
            _ => e,
        }
    }

    pub fn is_still(&self, e: &Expr) -> bool {
        let mut still = true;
        walk_expr(self.p, e, &mut |x| {
            still &= match &x.kind {
                ExprKind::Unit | ExprKind::Bool(_) | ExprKind::Int(_) | ExprKind::Num(_) | ExprKind::Text(_) => true,
                ExprKind::Lit(_) | ExprKind::Local(_) | ExprKind::Const(_) | ExprKind::State(_) => true,
                ExprKind::Variant { .. } | ExprKind::Generic(_) | ExprKind::Unary(..) | ExprKind::Compare(..) => true,
                ExprKind::Prop { .. } | ExprKind::List(_) | ExprKind::Tuple(_) | ExprKind::Premise(_) => true,
                ExprKind::Binary(op, ..) => {
                    use BinOp::{Add, And, Implies, Mul, Or, Sub};
                    matches!(op, Add | Sub | Mul | And | Or | Implies)
                }
                _ => false,
            };
        });
        still
    }

    /// Whether it is a number with an end: `0 * x` of a `Float` that is none is none.
    pub fn is_exact(&self, e: &Expr) -> bool {
        matches!(self.typed.ty(e), Some(Type::Int(_) | Type::Word(_) | Type::Decimal(..)))
    }

    fn compare(&self, op: CmpOp, a: &'p Expr, b: &'p Expr) -> Option<bool> {
        if self.are_one(a, b) {
            return match op {
                CmpOp::Eq | CmpOp::Le | CmpOp::Ge => Some(true),
                CmpOp::Ne | CmpOp::Lt | CmpOp::Gt => Some(false),
                CmpOp::In => None,
            };
        }
        let (a, b) = (self.bounds(a)?, self.bounds(b)?);
        let less = |a: Bounds, b: Bounds, or_equal: bool| {
            let always = if or_equal { a.1 <= b.0 } else { a.1 < b.0 };
            let never = if or_equal { a.0 > b.1 } else { a.0 >= b.1 };
            if always { Some(true) } else { never.then_some(false) }
        };
        let equal = if a.1 < b.0 || b.1 < a.0 { Some(false) } else { (a.0 == a.1 && a == b).then_some(true) };
        match op {
            CmpOp::Lt => less(a, b, false),
            CmpOp::Le => less(a, b, true),
            CmpOp::Gt => less(b, a, false),
            CmpOp::Ge => less(b, a, true),
            CmpOp::Eq => equal,
            CmpOp::Ne => equal.map(|e| !e),
            CmpOp::In => None,
        }
    }

    /// What a number, a parameter, a state or a field of one can be by its written type.
    fn bounds(&self, e: &'p Expr) -> Option<Bounds> {
        if let Some(n) = number(e) {
            return Some((n, n));
        }
        if let ExprKind::Prop { recv, name } = &e.kind
            && name == "size"
            && matches!(self.typed.ty(recv)?, Type::List(_) | Type::Set(_) | Type::Map(..) | Type::Text | Type::Bytes)
        {
            return Some((0, i128::MAX));
        }
        match &*open(self.p, self.written(e)?).0 {
            Ty::Range(r) if r.base == Ty::Int => {
                r.whole().ok().map(|(lo, hi)| (lo, if r.inclusive { hi } else { hi - 1 }))
            }
            _ => None,
        }
    }

    fn written(&self, e: &'p Expr) -> Option<&'p Ty> {
        let p = self.p;
        match &e.kind {
            ExprKind::Local(name) if name == "self" => self.this,
            ExprKind::Local(name) => self.params.iter().find(|x| x.name == *name).map(|x| &x.ty),
            ExprKind::State(s) => Some(&p.state(*s).ty),
            ExprKind::Prop { recv, name, .. } => match self.typed.ty(recv)? {
                Type::Named(t, _) => {
                    let TypeDef::Record(fields) = &p.ty(*t).def else { return None };
                    fields.iter().find(|f| f.name == *name).map(|f| &f.ty)
                }
                Type::World(m) => p.states.iter().find(|s| s.info.module == *m && s.info.name == *name).map(|s| &s.ty),
                _ => None,
            },
            _ => None,
        }
    }

    /// Whether `e` can never be `is`: two of its parts that would have to hold together say what cannot both be.
    fn shuts_out(&self, e: &'p Expr, is: bool) -> bool {
        let mut all = Vec::new();
        self.limits(e, is, &mut all);
        all.iter().enumerate().any(|(i, (x, limit))| {
            let of_x = || all[..i].iter().filter(|(y, _)| self.are_one(x, y)).map(|(_, l)| l).chain([limit]);
            let (mut lo, mut hi) = self.bounds(x).unwrap_or((i128::MIN, i128::MAX));
            for l in of_x() {
                if let Limit::Within((from, to)) = l {
                    (lo, hi) = (lo.max(*from), hi.min(*to));
                }
            }
            let is_against = |l: &Limit<'_>| match (l, limit) {
                (Limit::Is(a), Limit::Is(b)) => are_same(a, b) == Some(false),
                (Limit::Is(a), Limit::IsNot(b)) | (Limit::IsNot(a), Limit::Is(b)) => are_same(a, b) == Some(true),
                (Limit::Holds(a), Limit::Holds(b)) => a != b,
                _ => false,
            };
            let is_taken_out = |l: &Limit<'_>| matches!(l, Limit::IsNot(n) if lo == hi && number(n) == Some(lo));
            lo > hi || of_x().any(|l| is_against(l) || is_taken_out(l))
        })
    }

    /// What has to be so of single values for `e` to be `is`. What it does not know it leaves out.
    fn limits(&self, e: &'p Expr, is: bool, out: &mut Vec<(&'p Expr, Limit<'p>)>) {
        match &e.kind {
            ExprKind::Premise(x) => self.limits(x, is, out),
            ExprKind::Unary(UnOp::Not, x) => self.limits(x, !is, out),
            ExprKind::Binary(BinOp::And, a, b) if is => [a, b].into_iter().for_each(|x| self.limits(x, true, out)),
            ExprKind::Binary(BinOp::Or, a, b) if !is => [a, b].into_iter().for_each(|x| self.limits(x, false, out)),
            ExprKind::Binary(BinOp::Implies, a, b) if !is => {
                self.limits(a, true, out);
                self.limits(b, false, out);
            }
            ExprKind::Compare(first, rest) if is || rest.len() == 1 => {
                let mut left: &'p Expr = first;
                for (op, right) in rest {
                    match self.limit(left, *op, right, is) {
                        Some(of) => out.push(of),
                        None if rest.len() == 1 && self.is_still(e) => out.push((e, Limit::Holds(is))),
                        None => {}
                    }
                    left = right;
                }
            }
            _ if self.is_still(e) => out.push((e, Limit::Holds(is))),
            _ => {}
        }
    }

    fn limit(&self, a: &'p Expr, op: CmpOp, b: &'p Expr, is: bool) -> Option<(&'p Expr, Limit<'p>)> {
        let is_literal =
            |e: &Expr| number(e).is_some() || matches!(e.kind, ExprKind::Text(_) | ExprKind::Variant { .. });
        let (x, op, literal) = if is_literal(b) { (a, op, b) } else { (b, turned(op), a) };
        if !is_literal(literal) || is_literal(x) || !self.is_still(x) {
            return None;
        }
        let op = if is { op } else { opposite(op)? };
        if op == CmpOp::Ne {
            return Some((x, Limit::IsNot(literal)));
        }
        let Some(n) = number(literal) else { return (op == CmpOp::Eq).then_some((x, Limit::Is(literal))) };
        if !matches!(self.typed.ty(x)?, Type::Int(_)) {
            return None;
        }
        let within = match op {
            CmpOp::Eq => (n, n),
            CmpOp::Lt => (i128::MIN, n.checked_sub(1)?),
            CmpOp::Le => (i128::MIN, n),
            CmpOp::Gt => (n.checked_add(1)?, i128::MAX),
            CmpOp::Ge => (n, i128::MAX),
            CmpOp::Ne | CmpOp::In => return None,
        };
        Some((x, Limit::Within(within)))
    }
}

/// `7` and `-7`.
fn number(e: &Expr) -> Option<i128> {
    match &e.kind {
        ExprKind::Int(n) => Some(*n),
        ExprKind::Unary(UnOp::Neg, x) => number(x)?.checked_neg(),
        _ => None,
    }
}

/// Whether two literals are one value, where that is known.
fn are_same(a: &Expr, b: &Expr) -> Option<bool> {
    match (&a.kind, &b.kind) {
        (ExprKind::Text(a), ExprKind::Text(b)) => Some(a == b),
        (ExprKind::Variant { ty: s, tag: a }, ExprKind::Variant { ty: t, tag: b }) => (s == t).then_some(a == b),
        _ => None,
    }
}

/// `b op a` of `a op b`.
fn turned(op: CmpOp) -> CmpOp {
    match op {
        CmpOp::Lt => CmpOp::Gt,
        CmpOp::Le => CmpOp::Ge,
        CmpOp::Gt => CmpOp::Lt,
        CmpOp::Ge => CmpOp::Le,
        CmpOp::Eq | CmpOp::Ne | CmpOp::In => op,
    }
}

fn opposite(op: CmpOp) -> Option<CmpOp> {
    Some(match op {
        CmpOp::Lt => CmpOp::Ge,
        CmpOp::Le => CmpOp::Gt,
        CmpOp::Gt => CmpOp::Le,
        CmpOp::Ge => CmpOp::Lt,
        CmpOp::Eq => CmpOp::Ne,
        CmpOp::Ne => CmpOp::Eq,
        CmpOp::In => return None,
    })
}
