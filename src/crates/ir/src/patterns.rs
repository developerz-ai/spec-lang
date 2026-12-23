//! What a claim says of a text with patterns: `Text[3..=254] where self.matches(re"[^@ ]+@[^@ ]+")`. A draw walks the
//! table of that instead of trying texts that are none.

use crate::visit::walk_expr;
use crate::{BinOp, Expr, ExprKind, Lit, Program, Size, Ty, TypeDef, UnOp};
use spec_lang_world::{Automaton, Fitting};
use std::sync::Arc;

/// `re"a+"`, compiled. Two of them are equal when they are written alike, though others may stand for the same texts.
#[derive(Debug, PartialEq, Eq)]
pub struct Regex {
    /// Between the quotes.
    pub text: String,
    pub automaton: Automaton,
}

/// What of a claim only patterns say, by their numbers.
enum Said {
    Matches(usize),
    Not(Box<Said>),
    Both(Box<Said>, Box<Said>),
    Either(Box<Said>, Box<Said>),
}

impl Said {
    fn holds(&self, each: &[bool]) -> bool {
        match self {
            Said::Matches(i) => each[*i],
            Said::Not(a) => !a.holds(each),
            Said::Both(a, b) => a.holds(each) && b.holds(each),
            Said::Either(a, b) => a.holds(each) || b.holds(each),
        }
    }
}

/// The claims and sizes around a `Text`.
#[derive(Default)]
struct Claims<'p> {
    patterns: Vec<&'p Regex>,
    /// Each holds of every value.
    all: Vec<Said>,
    lo: u64,
    hi: Option<u64>,
}

impl Program {
    /// The texts that are a `ty`, as far as its patterns and its sizes say. `None`: `ty` is no text with a pattern, or its
    /// patterns together need more states than a table has.
    pub fn fitting(&self, ty: &Ty) -> Option<Patterned> {
        let mut claims = Claims::default();
        if !claims.of(self, ty) || claims.patterns.is_empty() {
            return None;
        }
        let tables: Vec<&Automaton> = claims.patterns.iter().map(|p| &p.automaton).collect();
        let table = match (tables.as_slice(), claims.all.as_slice()) {
            ([one], [Said::Matches(_)]) => (*one).clone(),
            _ => Automaton::joined(&tables, |each| claims.all.iter().all(|said| said.holds(each)))?,
        };
        Some(match Fitting::new(table, claims.lo, claims.hi) {
            Some(fitting) => Patterned::Texts(fitting),
            None => Patterned::Nothing,
        })
    }

    /// Every pattern that a claim of the program asks, each text once, ascending.
    pub fn claimed_patterns(&self) -> Vec<Arc<Regex>> {
        let mut out: Vec<Arc<Regex>> = Vec::new();
        for claim in &self.claims {
            walk_expr(self, &claim.expr, &mut |e| out.extend(self.pattern(e).cloned()));
        }
        out.sort_by(|a, b| a.text.cmp(&b.text));
        out.dedup();
        out
    }

    /// The pattern that `e` is: a literal, or a constant that is one.
    fn pattern<'p>(&'p self, e: &'p Expr) -> Option<&'p Arc<Regex>> {
        match &e.kind {
            ExprKind::Lit(Lit::Regex(pattern)) => Some(pattern),
            ExprKind::Const(c) => match &self.constant(*c).value.kind {
                ExprKind::Lit(Lit::Regex(pattern)) => Some(pattern),
                _ => None,
            },
            _ => None,
        }
    }
}

/// [`Program::fitting`].
#[derive(Clone, Debug)]
pub enum Patterned {
    Texts(Fitting),
    /// What the type says is true of no text.
    Nothing,
}

impl<'p> Claims<'p> {
    /// Whether `ty` is a text; adds what its claims and sizes say.
    fn of(&mut self, p: &'p Program, ty: &'p Ty) -> bool {
        match ty {
            Ty::Text => true,
            Ty::Where(base, claim) => {
                let is_text = self.of(p, base);
                if is_text {
                    self.claim(p, &p.claim(claim.id).expr);
                }
                is_text
            }
            Ty::Len(of, Size::Is(lo), Size::Is(hi)) => {
                let (Ok(lo), Ok(hi)) = (u64::try_from(*lo), u64::try_from(*hi)) else { return false };
                self.lo = self.lo.max(lo);
                self.hi = Some(self.hi.map_or(hi, |most| most.min(hi)));
                self.of(p, of)
            }
            Ty::Named(t, own) if own.is_empty() => match &p.ty(*t).def {
                TypeDef::Alias(of) => self.of(p, of),
                TypeDef::Record(_) | TypeDef::Sum(_) | TypeDef::Rules(_) => false,
            },
            _ => false,
        }
    }

    /// Adds what `claim` says with patterns alone; the rest of it is asked of each text that is drawn.
    fn claim(&mut self, p: &'p Program, claim: &'p Expr) {
        if let ExprKind::Binary(BinOp::And, a, b) = &claim.kind {
            self.claim(p, a);
            self.claim(p, b);
        } else {
            let known = self.patterns.len();
            match self.said(p, claim) {
                Some(said) => self.all.push(said),
                None => self.patterns.truncate(known),
            }
        }
    }

    fn said(&mut self, p: &'p Program, e: &'p Expr) -> Option<Said> {
        let mut two = |a, b| Some((Box::new(self.said(p, a)?), Box::new(self.said(p, b)?)));
        Some(match &e.kind {
            ExprKind::Binary(BinOp::And, a, b) => two(a, b).map(|(a, b)| Said::Both(a, b))?,
            ExprKind::Binary(BinOp::Or, a, b) => two(a, b).map(|(a, b)| Said::Either(a, b))?,
            ExprKind::Binary(BinOp::Implies, a, b) => {
                two(a, b).map(|(a, b)| Said::Either(Box::new(Said::Not(a)), b))?
            }
            ExprKind::Unary(UnOp::Not, a) => Said::Not(Box::new(self.said(p, a)?)),
            ExprKind::Method { recv, name, args } if *name == "matches" => {
                let (ExprKind::Local(it), [arg]) = (&recv.kind, args.as_slice()) else { return None };
                let pattern = p.pattern(&arg.value).filter(|_| *it == "self")?;
                let i = self.patterns.iter().position(|x| x.text == pattern.text).unwrap_or_else(|| {
                    self.patterns.push(pattern);
                    self.patterns.len() - 1
                });
                Said::Matches(i)
            }
            _ => return None,
        })
    }
}
