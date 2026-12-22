//! What is not known yet about the types of a declaration, and how two types become one.

use crate::ty::{Type, TypeArg};

/// The unknowns ([`Type::Var`]) of every declaration typed so far. None is shared between two declarations.
#[derive(Debug, Default)]
pub(crate) struct Solver {
    /// By number, what each was found to be.
    vars: Vec<Option<Type>>,
    /// Those that were solved, in order, so that an attempt that fails leaves nothing behind.
    solved: Vec<u32>,
}

impl Solver {
    pub(crate) fn fresh(&mut self) -> Type {
        self.vars.push(None);
        Type::Var(u32::try_from(self.vars.len() - 1).unwrap_or(u32::MAX))
    }

    fn of(&self, v: u32) -> Option<&Type> {
        self.vars.get(v as usize)?.as_ref()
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
        self.deep(t, &Type::Var)
    }

    /// Whether `a` and `b` could be one type. Nothing is learned.
    pub(crate) fn could(&mut self, a: &Type, b: &Type) -> bool {
        let mark = self.solved.len();
        let could = self.make_one(a, b);
        self.forget(mark);
        could
    }

    /// Makes `a` and `b` one type. When they cannot be, says so and has learned nothing.
    pub(crate) fn unify(&mut self, a: &Type, b: &Type) -> bool {
        let mark = self.solved.len();
        let one = self.make_one(a, b);
        if !one {
            self.forget(mark);
        }
        one
    }

    fn forget(&mut self, mark: usize) {
        for v in self.solved.drain(mark..) {
            self.vars[v as usize] = None;
        }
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
        match self.shallow(t) {
            Type::Var(w) if *w == v => return true,
            t if self.holds(t, v) => return false,
            _ => {}
        }
        self.vars[v as usize] = Some(t.clone());
        self.solved.push(v);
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
    fn a_mistake_fits_everywhere() {
        let mut s = Solver::default();
        assert!(s.unify(&Type::list(Type::Error), &Type::list(Type::Text)));
        assert!(!s.unify(&Type::list(Type::Error), &Type::Text));
    }
}
