//! Comparisons: a chain `a < b <= c`, membership, and equality.

use super::known::{is_literal, is_read};
use super::prim::{is_decided, is_native, sizes};
use super::{Code, prec};
use crate::names::string_literal;
use spec_lang_emit::Text;
use spec_lang_lir::node::{Expr, ExprKind};
use spec_lang_lir::program::TypeDef;
use spec_lang_lir::{LTy, Lir, Prim};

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
            parts.push(self.prim(*op, &texts, &sides.map(|(x, _)| *x)));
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
                let held = c.prim(*op, &texts, &sides.map(|(_, x)| *x)).at(prec::UNARY);
                c.line(format!("if (!{held}) return false;"));
                left = right;
            }
            c.line("return true;");
        })
    }

    /// `not e`: the opposite of a comparison is another one.
    pub fn negation(&mut self, e: &Expr) -> Text {
        if let ExprKind::Bool(b) = e.kind {
            return Text::atom((!b).to_string());
        }
        let comparison = match &e.kind {
            ExprKind::Prim { op, args, .. } => args.as_slice().split_first().map(|(a, rest)| (*op, a, rest.first())),
            ExprKind::Compare { first, links } => match links.as_slice() {
                [(op, x)] => Some((*op, &**first, Some(x))),
                _ => None,
            },
            _ => None,
        };
        if let Some((op, a, Some(b))) = comparison
            && let Some(opposite) = opposite(op)
        {
            let texts = [a, b].map(|x| self.operand(opposite, x));
            return self.prim(opposite, &texts, &[a, b]);
        }
        let text = self.expr(e);
        if let (ExprKind::Is { .. }, Some(other)) = (&e.kind, is_no_more(&text)) {
            return other;
        }
        match text.s.strip_prefix('!') {
            _ if text.s == "false" => Text::atom("true"),
            _ if text.s == "true" => Text::atom("false"),
            Some(said) if text.prec == prec::UNARY => Text::new(said, prec::UNARY),
            _ => Text::new(format!("!{}", text.at(prec::UNARY)), prec::UNARY),
        }
    }

    /// An argument of a primitive; a variant without data that `==` compares is only its kind.
    pub(super) fn operand(&mut self, op: Prim, e: &Expr) -> Text {
        match (op, &e.kind) {
            (Prim::Eq | Prim::Ne, _) => match self.kind_of(e) {
                Some(kind) => Text::atom(format!("{{ kind: {kind} }}")),
                None => self.expr(e),
            },
            // Where nothing else says of what, TypeScript takes it for a list of `never`.
            (_, ExprKind::List(xs)) if xs.is_empty() && !matches!(op, Prim::ListConcat | Prim::ListPush) => {
                Text::new(format!("[] as {}", self.out.type_text(&e.ty)), prec::AS)
            }
            _ => self.expr(e),
        }
    }

    /// `==` or `!=` on two values of the type `ty`; `written` are the expressions they come from.
    pub(super) fn equal(&mut self, op: Prim, sides: [Text; 2], written: [Option<&Expr>; 2], ty: &LTy) -> Text {
        let [a, b] = sides;
        let sign = if op == Prim::Ne { "!==" } else { "===" };
        if let Some([a, b]) = sizes([&a, &b], written)
            && !self.is_excluded(&a.s, &b.s)
            && !self.is_excluded(&b.s, &a.s)
        {
            return Text::new(format!("{} {sign} {}", a.at(prec::EQ), b.at(prec::EQ + 1)), prec::EQ);
        }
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
        // So is each of two, where no variant of the type has any. What a pattern looks at may be of no type yet.
        let is_open = |(side, from): (&Text, Option<&Expr>)| from.is_some() && !self.is_narrowed(&side.s);
        if is_plain(self.out.plan.lir, ty) && a.s != b.s && is_open((&a, written[0])) && is_open((&b, written[1])) {
            return Text::new(format!("{}.kind {sign} {}.kind", a.at(prec::CALL), b.at(prec::CALL)), prec::EQ);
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

/// The comparison that holds where `op` does not. No order of a `Float` has one: next to a NaN both are false.
fn opposite(op: Prim) -> Option<Prim> {
    Some(match op {
        Prim::Eq => Prim::Ne,
        Prim::Ne => Prim::Eq,
        Prim::IntLt => Prim::IntGe,
        Prim::IntLe => Prim::IntGt,
        Prim::IntGt => Prim::IntLe,
        Prim::IntGe => Prim::IntLt,
        _ => return None,
    })
}

/// `x.kind !== "Some"` for `x.kind === "Some"`: the one test of a pattern, against a literal.
fn is_no_more(test: &Text) -> Option<Text> {
    let (subject, literal) = test.s.rsplit_once(" === ").filter(|_| test.prec == prec::EQ)?;
    let is_whole = match literal.strip_prefix('"') {
        Some(rest) => rest.ends_with('"'),
        None => !literal.contains('"'),
    };
    is_whole.then(|| Text::new(format!("{subject} !== {literal}"), prec::EQ))
}

/// A sum no variant of which has data.
fn is_plain(lir: &Lir, ty: &LTy) -> bool {
    let LTy::Named(id) = ty else { return false };
    matches!(&lir.ty(*id).def, TypeDef::Sum { variants } if variants.iter().all(|v| v.fields.is_empty()))
}
