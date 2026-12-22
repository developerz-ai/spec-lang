//! What is not known yet about the types of a declaration, and how two types become one.

use crate::ty::{Type, TypeArg};
use spec_lang_ir::Scale;
use spec_lang_ir::num::Dim;

/// A number written without a suffix, whose place has not said yet what it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Literal {
    /// `5`: an `Int`, a machine word, a `Decimal` or a `Float`; the first when nobody says.
    Whole,
    /// `0.5`, `70%`: a `Decimal` or a `Float`; an exact `Decimal` when nobody says.
    Fraction,
    /// `0.5 * 3`: as one, but no `Decimal` that keeps its digits.
    Exact,
}

impl Literal {
    fn may_be(self, t: &Type) -> bool {
        match t {
            Type::Error => true,
            Type::Decimal(scale, unit) => unit.is_none() && (self != Literal::Exact || *scale == Scale::Exact),
            Type::Float(unit) => unit.is_none(),
            Type::Int(unit) => self == Literal::Whole && unit.is_none(),
            Type::Word(_) => self == Literal::Whole,
            _ => false,
        }
    }

    fn unsaid(self) -> Type {
        match self {
            Literal::Whole => Type::int(),
            Literal::Fraction | Literal::Exact => Type::Decimal(Scale::Exact, Dim::NONE),
        }
    }
}

/// What is known of a [`Type::Var`].
#[derive(Clone, Debug)]
enum Var {
    Open,
    Number(Literal),
    Found(Type),
}

/// The unknowns ([`Type::Var`]) of every declaration typed so far. None is shared between two declarations.
#[derive(Debug, Default)]
pub(crate) struct Solver {
    /// By number.
    vars: Vec<Var>,
    /// What each that was learned of was before, in order, so that an attempt that fails leaves nothing behind.
    before: Vec<(u32, Var)>,
}

impl Solver {
    pub(crate) fn fresh(&mut self) -> Type {
        self.var(Var::Open)
    }

    /// The type of a number without a suffix, as far as it says it itself.
    pub(crate) fn number(&mut self, literal: Literal) -> Type {
        self.var(Var::Number(literal))
    }

    fn var(&mut self, is: Var) -> Type {
        self.vars.push(is);
        Type::Var(u32::try_from(self.vars.len() - 1).unwrap_or(u32::MAX))
    }

    fn of(&self, v: u32) -> Option<&Type> {
        if let Some(Var::Found(t)) = self.vars.get(v as usize) { Some(t) } else { None }
    }

    fn literal(&self, v: u32) -> Option<Literal> {
        if let Some(Var::Number(literal)) = self.vars.get(v as usize) { Some(*literal) } else { None }
    }

    /// Whether `t` is a number whose place has not said yet what it is.
    pub(crate) fn is_open_number(&self, t: &Type) -> bool {
        matches!(self.shallow(t), Type::Var(v) if self.literal(*v).is_some())
    }

    /// `t`, or what was found of it, for whoever goes on from what it is: a number that could still be several things is
    /// from here on what it is when nobody says.
    pub(crate) fn settled(&mut self, t: &Type) -> Type {
        let t = self.shallow(t).clone();
        let Type::Var(v) = t else { return t };
        match self.literal(v) {
            Some(literal) => {
                self.learn(v, Var::Found(literal.unsaid()));
                literal.unsaid()
            }
            None => t,
        }
    }

    /// `t`, each number in it that could still be several things being what it is when nobody says: whoever uses a
    /// declaration has no say in what it gives.
    pub(crate) fn settle(&mut self, t: Type) -> Type {
        self.settled(&t);
        for part in self.shallow(&t).clone().inside() {
            self.settle(part.clone());
        }
        t
    }

    /// `t` when its declaration is read: an open number is what it is when nobody says, and what nobody asked about is
    /// `()`, as the items of an empty list that is only counted.
    pub(crate) fn closed(&self, t: &Type) -> Type {
        self.deep(t, &|v| self.literal(v).map_or(Type::Unit, Literal::unsaid))
    }

    /// `t`, or what the unknown `t` was found to be. What is inside it is as it was.
    pub(crate) fn shallow<'a>(&'a self, mut t: &'a Type) -> &'a Type {
        while let Type::Var(v) = t
            && let Some(found) = self.of(*v)
        {
            t = found;
        }
        t
    }

    /// `t` with `open` for each unknown that is still one.
    pub(crate) fn deep(&self, t: &Type, open: &dyn Fn(u32) -> Type) -> Type {
        let one = |t: &Type| Box::new(self.deep(t, open));
        let all = |ts: &[Type]| ts.iter().map(|t| self.deep(t, open)).collect();
        match self.shallow(t) {
            Type::Var(v) => open(*v),
            Type::Named(id, args) => {
                let arg = |a: &TypeArg| match a {
                    TypeArg::Ty(t) => TypeArg::Ty(self.deep(t, open)),
                    TypeArg::Dim(_) | TypeArg::Size(_) => a.clone(),
                };
                Type::Named(*id, args.iter().map(arg).collect())
            }
            Type::Option(t) => Type::Option(one(t)),
            Type::List(t) => Type::List(one(t)),
            Type::Set(t) => Type::Set(one(t)),
            Type::Map(k, v) => Type::Map(one(k), one(v)),
            Type::Tuple(ts) => Type::Tuple(all(ts)),
            Type::Group(ts) => Type::Group(ts.iter().map(|(n, t)| (n.clone(), self.deep(t, open))).collect()),
            Type::RangeOf(t) => Type::RangeOf(one(t)),
            Type::Func(params, result) => Type::Func(all(params), one(result)),
            Type::Atomic(t) => Type::Atomic(one(t)),
            Type::Array(t, n) => Type::Array(one(t), n.clone()),
            Type::Result(t) => Type::Result(one(t)),
            known => known.clone(),
        }
    }

    /// `t` with what is known of it, for a message.
    pub(crate) fn known(&self, t: &Type) -> Type {
        self.deep(t, &|v| self.literal(v).map_or(Type::Var(v), Literal::unsaid))
    }

    /// Whether `a` and `b` could be one type. Nothing is learned.
    pub(crate) fn could(&mut self, a: &Type, b: &Type) -> bool {
        let mark = self.before.len();
        let could = self.make_one(a, b);
        self.forget(mark);
        could
    }

    /// Makes `a` and `b` one type. When they cannot be, says so and has learned nothing.
    pub(crate) fn unify(&mut self, a: &Type, b: &Type) -> bool {
        let mark = self.before.len();
        let one = self.make_one(a, b);
        if !one {
            self.forget(mark);
        }
        one
    }

    fn forget(&mut self, mark: usize) {
        for (v, before) in self.before.drain(mark..).rev() {
            self.vars[v as usize] = before;
        }
    }

    fn learn(&mut self, v: u32, is: Var) {
        self.before.push((v, std::mem::replace(&mut self.vars[v as usize], is)));
    }

    fn make_one(&mut self, a: &Type, b: &Type) -> bool {
        match (a, b) {
            (Type::Error, _) | (_, Type::Error) => true,
            (Type::Var(v), Type::Var(w)) if v == w => true,
            (Type::Var(v), other) | (other, Type::Var(v)) => match self.of(*v).cloned() {
                Some(found) => self.make_one(&found, other),
                None => self.solve(*v, other),
            },
            (Type::Option(x), Type::Option(y))
            | (Type::List(x), Type::List(y))
            | (Type::Set(x), Type::Set(y))
            | (Type::RangeOf(x), Type::RangeOf(y))
            | (Type::Atomic(x), Type::Atomic(y))
            | (Type::Result(x), Type::Result(y)) => self.make_one(x, y),
            (Type::Array(x, n), Type::Array(y, m)) => n == m && self.make_one(x, y),
            (Type::Map(k, v), Type::Map(l, w)) => self.make_one(k, l) && self.make_one(v, w),
            (Type::Tuple(xs), Type::Tuple(ys)) => self.each(xs, ys),
            (Type::Group(xs), Type::Group(ys)) => {
                xs.len() == ys.len() && xs.iter().zip(ys).all(|((n, x), (m, y))| n == m && self.make_one(x, y))
            }
            (Type::Func(ps, r), Type::Func(qs, s)) => self.each(ps, qs) && self.make_one(r, s),
            (Type::Named(t, xs), Type::Named(u, ys)) => {
                t == u && xs.len() == ys.len() && xs.iter().zip(ys).all(|(x, y)| self.arg(x, y))
            }
            (a, b) => a == b,
        }
    }

    fn each(&mut self, xs: &[Type], ys: &[Type]) -> bool {
        xs.len() == ys.len() && xs.iter().zip(ys).all(|(x, y)| self.make_one(x, y))
    }

    fn arg(&mut self, a: &TypeArg, b: &TypeArg) -> bool {
        match (a, b) {
            (TypeArg::Ty(a), TypeArg::Ty(b)) => self.make_one(a, b),
            (a, b) => a == b,
        }
    }

    /// `v`, not known so far, is `t`. No type holds itself.
    fn solve(&mut self, v: u32, t: &Type) -> bool {
        match (self.shallow(t), self.literal(v)) {
            (Type::Var(w), _) if *w == v => return true,
            // Of two numbers the one with a part of a whole says more.
            (Type::Var(w), Some(literal)) => {
                let w = *w;
                let both = self.literal(w).map_or(literal, |other| other.max(literal));
                self.learn(w, Var::Number(both));
            }
            (t, Some(literal)) if !literal.may_be(t) => return false,
            (t, None) if self.holds(t, v) => return false,
            _ => {}
        }
        self.learn(v, Var::Found(t.clone()));
        true
    }

    fn holds(&self, t: &Type, v: u32) -> bool {
        match self.shallow(t) {
            Type::Var(w) => *w == v,
            t => t.inside().into_iter().any(|x| self.holds(x, v)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use spec_lang_ir::num::Word;

    #[test]
    fn two_types_become_one_or_nothing_is_learned() {
        let mut s = Solver::default();
        let (a, b) = (s.fresh(), s.fresh());
        let map = |k: &Type, v: &Type| Type::Map(Box::new(k.clone()), Box::new(v.clone()));
        assert!(s.unify(&map(&a, &Type::Text), &map(&Type::int(), &b)));
        assert_eq!(s.known(&map(&a, &b)), map(&Type::int(), &Type::Text));

        let (c, d) = (s.fresh(), s.fresh());
        assert!(!s.unify(&map(&c, &Type::Bool), &map(&Type::int(), &Type::Text)));
        assert_eq!(s.known(&c), c, "the key was read before the values differed");
        assert!(s.unify(&c, &d) && s.unify(&d, &c) && s.unify(&d, &Type::Unit));
        assert_eq!(s.known(&c), Type::Unit);
    }

    #[test]
    fn no_type_holds_itself() {
        let mut s = Solver::default();
        let a = s.fresh();
        assert!(!s.unify(&a, &Type::list(Type::option(a.clone()))));
        assert!(!s.unify(&Type::func(vec![a.clone()], Type::Unit), &a));
        assert!(s.unify(&a, &a));
    }

    #[test]
    fn a_number_is_what_its_place_says() {
        let mut s = Solver::default();
        let exact = Type::Decimal(Scale::Exact, Dim::NONE);
        let float = Type::Float(Dim::NONE);
        for (literal, unsaid, not) in [
            (Literal::Whole, Type::int(), vec![Type::Text, Type::Time]),
            (Literal::Fraction, exact, vec![Type::Text, Type::int(), Type::Word(Word::U8)]),
        ] {
            let (open, said, asked) = (s.number(literal), s.number(literal), s.number(literal));
            assert!(not.iter().all(|t| !s.unify(&said, t) && !s.unify(t, &said)), "{literal:?}");
            assert!(s.unify(&said, &float) && !s.unify(&said, &Type::int()), "{literal:?}");
            assert_eq!((s.closed(&said), s.closed(&open)), (float.clone(), unsaid.clone()));
            assert!(s.is_open_number(&open), "to close is to look");
            assert_eq!(s.settled(&asked), unsaid);
            assert!(!s.unify(&asked, &float), "{literal:?}: somebody went on from what it is");
        }
        let list = s.number(Literal::Whole);
        let settled = s.settle(Type::list(Type::option(list.clone())));
        assert_eq!((s.known(&settled), s.is_open_number(&list)), (Type::list(Type::option(Type::int())), false));
        let nobody = s.fresh();
        assert_eq!(s.closed(&nobody), Type::Unit);
    }

    #[test]
    fn of_two_numbers_the_one_with_a_part_says_more_and_an_attempt_that_fails_leaves_both() {
        for whole_first in [true, false] {
            let mut s = Solver::default();
            let (whole, part, any) = (s.number(Literal::Whole), s.number(Literal::Fraction), s.fresh());
            let pair = |a: &Type, b: &Type| Type::Tuple(vec![a.clone(), b.clone()]);
            assert!(!s.unify(&pair(&whole, &Type::Unit), &pair(&part, &Type::Text)));
            assert!(s.could(&whole, &Type::int()), "nothing was learned");
            assert!(if whole_first { s.unify(&whole, &part) } else { s.unify(&part, &whole) });
            assert!(!s.could(&whole, &Type::int()) && !s.could(&part, &Type::int()));
            assert!(s.unify(&any, &whole) && s.is_open_number(&any) && !s.could(&any, &Type::Text));
            assert!(s.unify(&any, &Type::Float(Dim::NONE)));
            assert_eq!(s.known(&part), Type::Float(Dim::NONE));
        }
    }

    #[test]
    fn a_mistake_fits_everywhere() {
        let mut s = Solver::default();
        assert!(s.unify(&Type::list(Type::Error), &Type::list(Type::Text)));
        assert!(!s.unify(&Type::list(Type::Error), &Type::Text));
    }
}
