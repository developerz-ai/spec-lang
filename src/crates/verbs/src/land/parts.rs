//! Whether one condition asks for less than another by its text alone: a part of an `and` is gone, or an `or` has one more.
//! What goes with it may be two words that have to come together, and those are drawn on some seeds only: no run has to
//! show it.

use super::more::with_values;
use super::weaker::{Finder, on_a_line};
use crate::diff::Which;
use crate::whole::{is_whole, literal, turned, with_itself};
use spec_lang_ir::visit::{exprs_of, walk_stmts_in_expr};
use spec_lang_ir::{
    BinOp, ClaimId, CmpOp, DeclRef, Expr, ExprKind, Field, Param, Program, StmtKind, Ty, TyText, TypeDef, UnOp,
};
use spec_lang_syntax::Span;
use std::collections::BTreeSet;

/// The most parts that two conditions are tried with, each true and false beside every other.
const PARTS: usize = 16;

/// A condition as its `and`, `or`, `implies` and `not` make it of parts that say something else.
enum Says {
    Part(usize),
    Not(Box<Says>),
    All(Vec<Says>),
    Any(Vec<Says>),
}

impl Says {
    fn holds(&self, parts: u32) -> bool {
        match self {
            Says::Part(i) => parts >> i & 1 == 1,
            Says::Not(x) => !x.holds(parts),
            Says::All(all) => all.iter().all(|x| x.holds(parts)),
            Says::Any(all) => all.iter().any(|x| x.holds(parts)),
        }
    }
}

/// What the text says of two conditions.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Turn {
    /// Each holds where the other does.
    Same,
    /// The new one holds wherever the old one did, and elsewhere.
    Less,
    /// Or nobody can tell by the text.
    Another,
}

/// What a part says of a number: `n > 5`.
struct Bound {
    which: Which,
    at: Span,
    /// The text of what is no number.
    of: String,
    op: CmpOp,
    by: i128,
    /// That is always a whole one, and `by` a literal.
    is_whole: bool,
}

/// A number at one end, and whether it may be that one itself.
type End = Option<(i128, bool)>;

/// Whether some number is as these say, each `true` or `false`. It may be no whole one, where one of them does not know
/// better: `n > 0` and `n < 1` go together.
fn go_together(all: &[(&Bound, bool)]) -> bool {
    // The highest that it has to be above, and the lowest below: the number itself too, or not.
    let (mut lo, mut hi): (End, End) = (None, None);
    let mut above = |by: i128, itself: bool| {
        lo = Some(lo.map_or(
            (by, itself),
            |(n, is_in)| if n == by { (n, is_in && itself) } else { (n, is_in).max((by, itself)) },
        ));
    };
    let mut below = |by: i128, itself: bool| {
        hi = Some(hi.map_or(
            (by, itself),
            |(n, is_in)| if n == by { (n, is_in && itself) } else { (n, is_in).min((by, itself)) },
        ));
    };
    let are_whole = all.iter().all(|(b, _)| b.is_whole);
    for (Bound { op, by, .. }, is_so) in all {
        let (op, by) = with_itself(*op, *by).filter(|_| are_whole).unwrap_or((*op, *by));
        match (op, is_so) {
            (CmpOp::Lt, true) | (CmpOp::Ge, false) => below(by, false),
            (CmpOp::Le, true) | (CmpOp::Gt, false) => below(by, true),
            (CmpOp::Gt, true) | (CmpOp::Le, false) => above(by, false),
            (CmpOp::Ge, true) | (CmpOp::Lt, false) => above(by, true),
            (CmpOp::Eq, true) => {
                above(by, true);
                below(by, true);
            }
            _ => {}
        }
    }
    let (Some((lo, with_lo)), Some((hi, with_hi))) = (lo, hi) else { return true };
    let is_out = |(b, is_so): &(&Bound, bool)| b.op == CmpOp::Eq && !is_so && b.by == lo;
    lo < hi || lo == hi && with_lo && with_hi && !all.iter().any(is_out)
}

/// The parts of two conditions, each once: where it stands and its text.
struct Parts<'f, 'a> {
    finder: &'f Finder<'a>,
    all: Vec<(Which, Span, String)>,
    /// Of those that hold something against a whole number, by their places.
    bounds: Vec<(usize, Bound)>,
}

impl Parts<'_, '_> {
    fn read(&mut self, which: Which, e: &Expr) -> Says {
        match &e.kind {
            ExprKind::Bool(true) => Says::All(Vec::new()),
            ExprKind::Bool(false) => Says::Any(Vec::new()),
            ExprKind::Unary(UnOp::Not, x) => Says::Not(Box::new(self.read(which, x))),
            ExprKind::Binary(BinOp::And, a, b) => Says::All(vec![self.read(which, a), self.read(which, b)]),
            ExprKind::Binary(BinOp::Or, a, b) => Says::Any(vec![self.read(which, a), self.read(which, b)]),
            ExprKind::Binary(BinOp::Implies, a, b) => {
                Says::Any(vec![Says::Not(Box::new(self.read(which, a))), self.read(which, b)])
            }
            // `0 < n < 9` is `0 < n and n < 9`.
            ExprKind::Compare(first, rest) => {
                let befores = std::iter::once(first.as_ref()).chain(rest.iter().map(|(_, x)| x));
                Says::All(befores.zip(rest).map(|(a, (op, b))| self.pair(which, a, *op, b)).collect())
            }
            _ => {
                let text = self.text(which, e.span);
                self.part(which, e.span, text)
            }
        }
    }

    /// `a != b` is `not (a == b)`.
    fn pair(&mut self, which: Which, a: &Expr, op: CmpOp, b: &Expr) -> Says {
        let (is_not, op) = if op == CmpOp::Ne { (true, CmpOp::Eq) } else { (false, op) };
        let text = format!("{} {op:?} {}", self.text(which, a.span), self.text(which, b.span));
        let part = self.part(which, Span { hi: b.span.hi, ..a.span }, text);
        if let Says::Part(i) = part
            && !self.bounds.iter().any(|(at, _)| *at == i)
        {
            let number = |e: &Expr| self.number(which, e);
            let is_whole = is_whole(self.finder.typed[usize::from(which == Which::New)], [a, b]);
            let bound = match (number(a), number(b)) {
                (None, Some(by)) => Some(Bound { which, at: a.span, of: self.text(which, a.span), op, by, is_whole }),
                (Some(by), None) => {
                    Some(Bound { which, at: b.span, of: self.text(which, b.span), op: turned(op), by, is_whole })
                }
                _ => None,
            };
            self.bounds.extend(bound.filter(|_| op != CmpOp::In).map(|bound| (i, bound)));
        }
        if is_not { Says::Not(Box::new(part)) } else { part }
    }

    /// A whole number, or a constant that is one.
    fn number(&self, which: Which, e: &Expr) -> Option<i128> {
        match &e.kind {
            ExprKind::Const(c) => self.number(which, &self.finder.pairs.program(which).constant(*c).value),
            _ => literal(e),
        }
    }

    /// The bounds of each number that has several, by their places.
    fn of_one_number(&self) -> Vec<Vec<&(usize, Bound)>> {
        let mut all: Vec<Vec<&(usize, Bound)>> = Vec::new();
        for one in &self.bounds {
            let Bound { which, at, of, .. } = &one.1;
            let is_it = |(_, b): &(usize, Bound)| {
                b.of == *of && (b.which == *which || self.finder.elsewhere(b.at, *at).is_none())
            };
            match all.iter_mut().find(|bounds| is_it(bounds[0])) {
                Some(bounds) => bounds.push(one),
                None => all.push(vec![one]),
            }
        }
        all.retain(|bounds| bounds.len() > 1);
        all
    }

    fn text(&self, which: Which, span: Span) -> String {
        on_a_line(&with_values(self.finder.pairs.program(which), span))
    }

    fn part(&mut self, which: Which, span: Span, text: String) -> Says {
        let is_one = |(of, at, there): &(Which, Span, String)| {
            *there == text && (*of == which || self.finder.elsewhere(*at, span).is_none())
        };
        let i = self.all.iter().position(is_one).unwrap_or_else(|| {
            self.all.push((which, span, text));
            self.all.len() - 1
        });
        Says::Part(i)
    }
}

impl Finder<'_> {
    /// The fields of a type, or `""` for itself or for a state, that take what they did not by the text of their claims.
    pub(super) fn claims_less(&self, [a, b]: [DeclRef; 2]) -> BTreeSet<String> {
        let [p, q] = [self.pairs.program(Which::Old), self.pairs.program(Which::New)];
        let now = typed(q, b);
        let is_less = |(name, was): &(String, &Ty)| {
            now.iter().any(|(x, now)| x == name && together(&self.types([was, now])) == Turn::Less)
        };
        typed(p, a).into_iter().filter(is_less).map(|(name, _)| name).collect()
    }

    /// Whether a `fn` or a rule asks for less of a call by the text of its notes and the claims of what it takes, and
    /// nothing came in the place of what is gone: a clause, a claim, a `fail` or an `assert` in the body.
    pub(super) fn refuses_less(&self, [a, b]: [DeclRef; 2]) -> bool {
        if !matches!((a, b), (DeclRef::Fn(_), DeclRef::Fn(_)) | (DeclRef::Rule(_), DeclRef::Rule(_)))
            || self.stops(Which::New, b) > self.stops(Which::Old, a)
        {
            return false;
        }
        let now = typed(self.pairs.program(Which::New), b);
        let mut turns = vec![self.clauses_of([a, b], &["access", "guard"]), self.clauses_of([a, b], &["pre"])];
        for (name, was) in typed(self.pairs.program(Which::Old), a) {
            if let Some((_, now)) = now.iter().find(|(x, _)| *x == name) {
                turns.extend(self.types([was, now]));
            }
        }
        let [old, new] = [(Which::Old, a), (Which::New, b)].map(|(which, d)| asserts(self.pairs.program(which), d));
        turns.push(match self.turn([&old, &new]) {
            Turn::Less if self.is_asked_elsewhere([a, b]) => Turn::Another,
            turn => turn,
        });
        together(&turns) == Turn::Less
    }

    /// Whether something that the new one comes to stops who calls it in more places than it did, or is new there.
    fn is_asked_elsewhere(&self, [a, b]: [DeclRef; 2]) -> bool {
        let was = self.helpers[0].comes_from(a);
        let stopped = |d: DeclRef| {
            let there = self.pairs.there(Which::New, d).filter(|x| was.contains(x));
            there.map_or(0, |x| self.stops(Which::Old, x))
        };
        self.helpers[1].comes_from(b).into_iter().any(|d| d != b && self.stops(Which::New, d) > stopped(d))
    }

    /// The conditions of these notes, all of one declaration together.
    fn clauses_of(&self, [a, b]: [DeclRef; 2], notes: &[&str]) -> Turn {
        let of = |which: Which, d: DeclRef| -> Option<Vec<&Expr>> {
            let p = self.pairs.program(which);
            let all = exprs_of(p, d);
            let clauses = self.pairs.index(which).clauses(p, d).into_iter();
            // The first in the text of `cond else Error(data)`.
            let cond = |at: Span| {
                let inside = all.iter().filter(|e| e.span.file == at.file && at.lo <= e.span.lo && e.span.hi <= at.hi);
                inside.min_by_key(|e| e.span.lo).copied()
            };
            clauses.filter(|c| notes.contains(&c.note.as_str())).map(|c| cond(c.span)).collect()
        };
        match (of(Which::Old, a), of(Which::New, b)) {
            (Some(old), Some(new)) => self.turn([&old, &new]),
            _ => Turn::Another,
        }
    }

    /// The claims at each place of two types that are alike without them.
    fn types(&self, [old, new]: [&Ty; 2]) -> Vec<Turn> {
        let [p, q] = [self.pairs.program(Which::Old), self.pairs.program(Which::New)];
        // What a function takes is claimed the other way round.
        if bare(p, old) != bare(q, new) || old.holds_function() {
            return vec![Turn::Another];
        }
        let of = |p, all: Vec<ClaimId>| -> Vec<&Expr> { all.into_iter().map(|id| claim(p, id)).collect() };
        let places = claims_at(old).into_iter().zip(claims_at(new));
        places.map(|(was, now)| self.turn([&of(p, was), &of(q, now)])).collect()
    }

    /// Two lists of conditions that hold together, the old one first.
    fn turn(&self, [old, new]: [&[&Expr]; 2]) -> Turn {
        let mut parts = Parts { finder: self, all: Vec::new(), bounds: Vec::new() };
        let was = Says::All(old.iter().map(|e| parts.read(Which::Old, e)).collect());
        let now = Says::All(new.iter().map(|e| parts.read(Which::New, e)).collect());
        if parts.all.len() > PARTS {
            return Turn::Another;
        }
        let numbers = parts.of_one_number();
        let can_be = |way: u32| {
            numbers.iter().all(|all| go_together(&all.iter().map(|(i, b)| (b, way >> i & 1 == 1)).collect::<Vec<_>>()))
        };
        let ways = || {
            let all = (0..1_u32 << parts.all.len()).filter(|way| can_be(*way));
            all.map(|way| (was.holds(way), now.holds(way)))
        };
        if ways().any(|(was, now)| was && !now) {
            Turn::Another
        } else if ways().any(|(was, now)| now && !was) {
            Turn::Less
        } else {
            Turn::Same
        }
    }
}

/// Something that is new at one place may stand for what is gone at another.
fn together(all: &[Turn]) -> Turn {
    match all {
        _ if all.contains(&Turn::Another) => Turn::Another,
        _ if all.contains(&Turn::Less) => Turn::Less,
        _ => Turn::Same,
    }
}

fn claim(p: &Program, id: ClaimId) -> &Expr {
    &p.claim(id).expr
}

/// A type as it is written without its claims.
fn bare(p: &Program, ty: &Ty) -> String {
    TyText { p, name: &|d| p.qualified(p.info(d)), claim: &|_| String::new() }.ty(ty).replace(" where ", "")
}

/// The claims at each place of a type, its own first.
fn claims_at(ty: &Ty) -> Vec<Vec<ClaimId>> {
    let (mut own, mut ty) = (Vec::new(), ty);
    while let Ty::Where(of, claim) = ty {
        own.push(claim.id);
        ty = of;
    }
    std::iter::once(own).chain(ty.inside().into_iter().flat_map(claims_at)).collect()
}

/// What the body of a `fn` or a rule asserts.
pub(super) fn asserts(p: &Program, d: DeclRef) -> Vec<&Expr> {
    let mut out = Vec::new();
    if let Some(body) = body_of(p, d) {
        walk_stmts_in_expr(p, body, &mut |s| {
            out.extend(if let StmtKind::Assert(e) = &s.kind { Some(e) } else { None })
        });
    }
    out
}

pub(super) fn body_of(p: &Program, d: DeclRef) -> Option<&Expr> {
    match d {
        DeclRef::Fn(f) => p.func(f).body.expr(),
        DeclRef::Rule(r) => p.rule(r).body.expr(),
        _ => None,
    }
}

/// What a declaration holds or takes, by name; itself without one.
pub(super) fn typed(p: &Program, d: DeclRef) -> Vec<(String, &Ty)> {
    match d {
        DeclRef::Type(t) => match &p.ty(t).def {
            TypeDef::Alias(ty) => vec![(String::new(), ty)],
            TypeDef::Record(fields) => fields.iter().map(|f| (f.name.to_string(), &f.ty)).collect(),
            TypeDef::Sum(variants) => variants
                .iter()
                .flat_map(|v| v.fields.iter().map(|f| (format!("{}.{}", v.name, f.name), &f.ty)))
                .collect(),
            TypeDef::Rules(_) => Vec::new(),
        },
        DeclRef::State(s) => vec![(String::new(), &p.state(s).ty)],
        DeclRef::Fn(f) => p.func(f).params.iter().map(|x| (x.name.to_string(), &x.ty)).collect(),
        DeclRef::Rule(r) => p.rule(r).params.iter().map(|x| (x.name.to_string(), &x.ty)).collect(),
        DeclRef::Event(e) => p.event(e).params.iter().map(|x| (x.name.to_string(), &x.ty)).collect(),
        _ => Vec::new(),
    }
}

fn of_params(all: &[Param]) -> Vec<(String, &Expr)> {
    all.iter().filter_map(|x| Some((x.name.to_string(), x.default.as_ref()?))).collect()
}

/// What each field of a type is, those of its variants too, or each parameter, where nobody gives it.
pub(super) fn defaults(p: &Program, d: DeclRef) -> Vec<(String, &Expr)> {
    let t = match d {
        DeclRef::Type(t) => t,
        DeclRef::Fn(f) => return of_params(&p.func(f).params),
        DeclRef::Rule(r) => return of_params(&p.rule(r).params),
        _ => return Vec::new(),
    };
    let of = |variant: &str, fields: &[Field]| -> Vec<String> {
        fields.iter().map(|f| format!("{variant}.{}", f.name)).collect()
    };
    let fields: Vec<(String, &Field)> = match &p.ty(t).def {
        TypeDef::Record(all) => of("", all).into_iter().zip(all).collect(),
        TypeDef::Sum(all) => all.iter().flat_map(|v| of(&v.name, &v.fields).into_iter().zip(&v.fields)).collect(),
        TypeDef::Alias(_) | TypeDef::Rules(_) => Vec::new(),
    };
    fields.into_iter().filter_map(|(name, f)| Some((name, f.default.as_ref()?))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use spec_lang_syntax::FileId;

    fn go_so(all: &[(CmpOp, i128, bool)], is_whole: bool) -> bool {
        let at = Span::new(FileId(0), 0, 1);
        let bound = |op, by| Bound { which: Which::Old, at, of: "n".into(), op, by, is_whole };
        let all: Vec<(Bound, bool)> = all.iter().map(|(op, by, is_so)| (bound(*op, *by), *is_so)).collect();
        go_together(&all.iter().map(|(b, is_so)| (b, *is_so)).collect::<Vec<_>>())
    }

    #[test]
    fn what_a_number_can_be() {
        let can_be = |all: &[(CmpOp, i128, bool)]| go_so(all, false);
        use CmpOp::{Eq, Ge, Gt, Le, Lt};
        for never in [
            vec![(Gt, 5, true), (Gt, 0, false)],
            vec![(Gt, 5, true), (Lt, 5, true)],
            vec![(Ge, 5, true), (Gt, 5, false), (Eq, 5, false)],
            vec![(Eq, 5, true), (Le, 4, true)],
            vec![(Eq, 5, true), (Eq, 6, true)],
            vec![(Lt, 9, true), (Le, 9, false)],
            vec![(Gt, 5, true), (Le, 5, true)],
        ] {
            assert!(!can_be(&never), "{never:?}");
        }
        for some in [
            vec![(Gt, 0, true), (Gt, 5, false)],
            // No whole number, and one of a `Decimal`.
            vec![(Gt, 0, true), (Lt, 1, true)],
            vec![(Ge, 5, true), (Le, 5, true)],
            vec![(Ge, 5, true), (Gt, 5, false)],
            vec![(Eq, 5, false), (Eq, 6, false)],
            vec![(Eq, 5, true), (Ge, 5, true)],
        ] {
            assert!(can_be(&some), "{some:?}");
        }
        // A size of more than 0 is one of at least 1.
        let can_size = |all: &[(CmpOp, i128, bool)]| go_so(all, true);
        for never in [
            vec![(Gt, 0, true), (Ge, 1, false)],
            vec![(Gt, 0, false), (Ge, 1, true)],
            vec![(Lt, 5, true), (Le, 4, false)],
            vec![(Gt, 0, true), (Lt, 1, true)],
        ] {
            assert!(!can_size(&never), "{never:?}");
        }
        assert!(can_size(&[(Gt, 0, true), (Ge, 2, false)]));
    }
}
