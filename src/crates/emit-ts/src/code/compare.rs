//! Comparisons: a chain `a < b <= c`, membership, and equality.

use super::known::{is_literal, is_read};
use super::prim::{is_decided, is_native};
use super::{Code, prec};
use crate::names::string_literal;
use spec_lang_emit::Text;
use spec_lang_lir::node::{Expr, ExprKind};
use spec_lang_lir::{LTy, Prim};

impl Code<'_, '_, '_> {
    pub(super) fn compare(&mut self, first: &Expr, links: &[(Prim, Expr)]) -> Text {
        // Two links read a side between them.
        let twice = |i: usize, x: &Expr| i + 1 < links.len() && !is_read(x) && !is_literal(x);
        let any = links.iter().enumerate().any(|(i, (_, x))| twice(i, x));
        if !self.in_order(first, links) || any && !self.is_eager(first, links, twice) {
            return self.compare_held(first, links);
        }
        // `((value: bigint) => 1n <= value && value <= 32n)(rt.textSize(t))`
        let (mut params, mut values, mut parts) = (Vec::new(), Vec::new(), Vec::new());
        self.locals.push();
        let mut left: (&Expr, Option<Text>) = (first, None);
        for (i, (op, x)) in links.iter().enumerate() {
            let mut name = None;
            if twice(i, x) {
                values.push(self.expr(x).s);
                let value = self.locals.fresh("value");
                params.push(format!("{value}: {}", self.out.type_text(&x.ty)));
                name = Some(Text::atom(value));
            }
            let right = (x, name);
            let sides = if op.is_containment() { [&right, &left] } else { [&left, &right] };
            let texts = sides.map(|(x, name)| name.clone().unwrap_or_else(|| self.operand(*op, x)));
            parts.push(self.prim(*op, &texts, &sides.map(|(x, _)| *x), &LTy::Bool));
            left = right;
        }
        self.locals.pop();
        let chain = super::all_of(parts);
        if params.is_empty() {
            return chain;
        }
        let holds = chain.at(prec::ARROW);
        Text::new(format!("(({}) => {holds})({})", params.join(", "), values.join(", ")), prec::CALL)
    }

    /// Whether nobody can tell that the sides `held` says are evaluated before all others, and though the chain was
    /// false before their turn.
    fn is_eager(&self, first: &Expr, links: &[(Prim, Expr)], held: impl Fn(usize, &Expr) -> bool) -> bool {
        let effects = |x: &Expr| self.out.plan.facts.expr(x);
        let mut before = vec![effects(first)];
        for (i, (_, x)) in links.iter().enumerate() {
            let does = effects(x);
            if !held(i, x) {
                before.push(does);
            } else if i > 0 && !(does.is_total() && !does.changes()) || !before.iter().all(|b| b.commutes(&does)) {
                return false;
            }
        }
        true
    }

    /// Whether JavaScript evaluates the sides in the program's order: `x in c` prints as `c.has(x)`.
    fn in_order(&self, first: &Expr, links: &[(Prim, Expr)]) -> bool {
        let facts = &self.out.plan.facts;
        let lefts = std::iter::once(first).chain(links.iter().map(|(_, x)| x));
        let swapped = links.iter().zip(lefts).filter(|((op, _), _)| op.is_containment());
        swapped.into_iter().all(|((_, c), x)| facts.expr(x).commutes(&facts.expr(c)))
    }

    /// Each side held in a local, each right one evaluated only while the chain holds.
    fn compare_held(&mut self, first: &Expr, links: &[(Prim, Expr)]) -> Text {
        self.called(&LTy::Bool, |c| {
            let value = c.expr(first).s;
            let mut left = (c.hold("left", &value, Some(&first.ty)), first);
            for (op, right) in links {
                let value = c.expr(right).s;
                let right = (c.hold("right", &value, Some(&right.ty)), right);
                let sides = if op.is_containment() { [&right, &left] } else { [&left, &right] };
                let texts = sides.map(|(name, _)| Text::atom(name.clone()));
                let held = c.prim(*op, &texts, &sides.map(|(_, x)| *x), &LTy::Bool).at(prec::UNARY);
                c.line(format!("if (!{held}) return false;"));
                left = right;
            }
            c.line("return true;");
        })
    }

    /// `not e`: the opposite of an equality is the other one.
    pub fn negation(&mut self, e: &Expr) -> Text {
        let equality = match &e.kind {
            ExprKind::Prim { op, args, .. } => args.as_slice().split_first().map(|(a, rest)| (*op, a, rest.first())),
            ExprKind::Compare { first, links } => match links.as_slice() {
                [(op, x)] => Some((*op, &**first, Some(x))),
                _ => None,
            },
            _ => None,
        };
        if let Some((op @ (Prim::Eq | Prim::Ne), a, Some(b))) = equality {
            let opposite = if op == Prim::Eq { Prim::Ne } else { Prim::Eq };
            let texts = [a, b].map(|x| self.operand(opposite, x));
            return self.prim(opposite, &texts, &[a, b], &LTy::Bool);
        }
        let text = self.expr(e);
        match text.s.strip_prefix('!') {
            Some(said) if text.prec == prec::UNARY => Text::new(said, prec::UNARY),
            _ => Text::new(format!("!{}", text.at(prec::UNARY)), prec::UNARY),
        }
    }

    /// An argument of a primitive; a variant without data that `==` compares is only its kind.
    pub(super) fn operand(&mut self, op: Prim, e: &Expr) -> Text {
        match self.kind_of(e) {
            Some(kind) if matches!(op, Prim::Eq | Prim::Ne) => Text::atom(format!("{{ kind: {kind} }}")),
            _ => self.expr(e),
        }
    }

    /// `==` or `!=` on two values of the type `ty`; `written` are the expressions they come from.
    pub(super) fn equal(&mut self, op: Prim, sides: [Text; 2], written: [Option<&Expr>; 2], ty: &LTy) -> Text {
        let [a, b] = sides;
        let sign = if op == Prim::Ne { "!==" } else { "===" };
        // TypeScript refuses a comparison whose answer it knows; the program may write one.
        // JavaScript's NaN is not itself; next to a literal, which is none, that is no matter.
        let floats = *ty.bare() == LTy::Float && written.iter().flatten().any(|e| is_literal(e));
        if (is_native(ty) || floats) && !is_decided(&a, &b) {
            let [a, b] = match written {
                [_, Some(e)] if is_literal(e) => [self.comparable(a, &b.s, ty), b],
                [Some(e), _] if is_literal(e) => {
                    let b = self.comparable(b, &a.s, ty);
                    [a, b]
                }
                _ => [a, b],
            };
            return Text::new(format!("{} {sign} {}", a.at(prec::EQ), b.at(prec::EQ + 1)), prec::EQ);
        }
        // A variant without data is its kind.
        let of_kind = match written.map(|e| e.and_then(|e| self.kind_of(e))) {
            [None, Some(kind)] => Some((a.clone(), kind)),
            [Some(kind), None] => Some((b.clone(), kind)),
            [None, None] | [Some(_), Some(_)] => None,
        };
        if let Some((subject, kind)) = of_kind {
            let subject = self.of_kind(subject, &kind, ty).at(prec::CALL);
            return Text::new(format!("{subject}.kind {sign} {kind}"), prec::EQ);
        }
        let same = self.runtime("equal", &[a.s, b.s]);
        if op == Prim::Ne { Text::new(format!("!{}", same.s), prec::UNARY) } else { same }
    }

    /// The kind of a variant without data, as a string.
    pub(super) fn kind_of(&self, e: &Expr) -> Option<String> {
        match &e.kind {
            ExprKind::Variant { ty, tag } => {
                Some(string_literal(super::expr::variant_name(self.out.plan.lir, *ty, *tag)))
            }
            ExprKind::None => Some(string_literal("none")),
            _ => None,
        }
    }
}
