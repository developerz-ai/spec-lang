//! What TypeScript knows where an expression stands: which variant or literal a value is, or is not, after the
//! conditions control passed to get there. It refuses a comparison that this decides (`x.kind === "Open"` where `x`
//! is known to be `Held`), and a program may write one, or call a rule that changes the state in between. Such a
//! value is compared as its whole type: `(x as Status).kind === "Open"`.
//!
//! What is recorded may be more than TypeScript knows, never less: the price is a cast it did not need.

use super::pattern::is_tested;
use super::{Code, prec};
use crate::names::string_literal;
use spec_lang_emit::Text;
use spec_lang_ir::TypeId;
use spec_lang_lir::node::{Expr, ExprKind, Logic, Pat, PatStep};
use spec_lang_lir::{LTy, Prim};

/// `subject` is the literal `value`, or is not.
#[derive(Clone, Debug)]
pub(super) struct Known {
    subject: String,
    value: String,
    is: bool,
}

impl Code<'_, '_, '_> {
    /// What `f` prints runs where `cond` was true, or false.
    pub fn under<T>(&mut self, cond: &Expr, holds: bool, f: impl FnOnce(&mut Self) -> T) -> T {
        self.apart(|c| {
            c.assume(cond, holds);
            f(c)
        })
    }

    /// What `f` prints learns nothing that holds after it.
    pub(super) fn apart<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let known = self.known.clone();
        let out = f(self);
        self.known = known;
        out
    }

    /// From here on, `cond` was true, or false.
    pub fn assume(&mut self, cond: &Expr, holds: bool) {
        match &cond.kind {
            ExprKind::Prim { op: Prim::Not, args, .. } => args.iter().for_each(|x| self.assume(x, !holds)),
            ExprKind::Logic { op, left, right } => {
                // Both sides are known where the operator needed both.
                let (needs_both, left_holds) = match op {
                    Logic::And => (holds, true),
                    Logic::Or => (!holds, false),
                    Logic::Implies => (!holds, true),
                };
                if needs_both {
                    self.assume(left, left_holds);
                    self.assume(right, holds);
                }
            }
            ExprKind::Compare { first, links } => {
                if let [(op @ (Prim::Eq | Prim::Ne), second)] = links.as_slice() {
                    let is = (*op == Prim::Eq) == holds;
                    self.assume_equal(first, second, is);
                    self.assume_equal(second, first, is);
                }
            }
            ExprKind::Is { value, pat } if is_read(value) && is_tested(pat) => {
                let subject = self.expr(value).s;
                self.assume_pattern(&subject, pat, holds);
            }
            _ if cond.ty == LTy::Bool && is_read(cond) => {
                let subject = self.expr(cond).s;
                self.learn(subject, holds.to_string(), true);
            }
            _ => {}
        }
    }

    fn assume_equal(&mut self, subject: &Expr, value: &Expr, is: bool) {
        if let ExprKind::Prim { op: Prim::ListSize | Prim::BytesSize, args, .. } = &subject.kind
            && let ([list], ExprKind::Int(n)) = (args.as_slice(), &value.kind)
            && is_read(list)
        {
            let list = self.expr(list).at(prec::CALL);
            return self.learn(format!("{list}.length"), n.to_string(), is);
        }
        if !is_read(subject) {
            return;
        }
        if let Some(kind) = self.kind_of(value) {
            let subject = self.expr(subject).at(prec::CALL);
            self.learn(format!("{subject}.kind"), kind, is);
        } else if is_literal(value) {
            let (subject, value) = (self.expr(subject).s, self.expr(value).s);
            self.learn(subject, value, is);
        }
    }

    /// The pattern matched `subject`, or did not: that says something when it makes one test.
    pub(super) fn assume_pattern(&mut self, subject: &str, pat: &Pat, held: bool) {
        let tests: Vec<&PatStep> = pat.steps.iter().filter(|s| !matches!(s, PatStep::Bind { .. })).collect();
        if !held && tests.len() != 1 {
            return;
        }
        for step in tests {
            match step {
                PatStep::Tag { path, ty, tag } => {
                    let name = super::expr::variant_name(self.out.plan.lir, *ty, *tag);
                    self.learn(format!("{}.kind", self.path(subject, path)), string_literal(name), held);
                }
                PatStep::Equals { path, value } if is_literal(value) => {
                    let value = self.expr(value).s;
                    self.learn(self.path(subject, path), value, held);
                }
                PatStep::Equals { .. }
                | PatStep::Within { .. }
                | PatStep::Event { .. }
                | PatStep::Error { .. }
                | PatStep::Never
                | PatStep::Bind { .. } => {}
            }
        }
    }

    pub(super) fn learn(&mut self, subject: String, value: String, is: bool) {
        self.known.push(Known { subject, value, is });
    }

    /// A statement gave `root` a new value.
    pub(super) fn forget(&mut self, root: &str) {
        self.known.retain(|k| !is_part(&k.subject, root));
    }

    /// Whether TypeScript may know that `subject` is not `value`.
    pub(super) fn is_excluded(&self, subject: &str, value: &str) -> bool {
        self.known.iter().any(|k| k.subject == subject && k.is != (k.value == value))
    }

    /// Whether TypeScript knows that `subject` is of that variant, so that a field of it alone can be read.
    pub(super) fn is_of_kind(&self, subject: &str, ty: TypeId, tag: u32) -> bool {
        let kind = string_literal(super::expr::variant_name(self.out.plan.lir, ty, tag));
        self.known.iter().any(|k| k.is && k.value == kind && k.subject.strip_suffix(".kind") == Some(subject))
    }

    /// Whether anything is known of `subject` or a part of it.
    pub(super) fn is_narrowed(&self, subject: &str) -> bool {
        self.known.iter().any(|k| is_part(&k.subject, subject))
    }

    /// `subject`, to be compared with the literal `value`.
    pub(super) fn comparable(&mut self, subject: Text, value: &str, ty: &LTy) -> Text {
        if self.is_excluded(&subject.s, value) { self.widened(&subject, ty) } else { subject }
    }

    /// `subject`, whose `kind` is to be compared with `kind`.
    pub(super) fn of_kind(&mut self, subject: Text, kind: &str, ty: &LTy) -> Text {
        let is_excluded = self.is_excluded(&format!("{}.kind", subject.at(prec::CALL)), kind);
        if is_excluded { self.widened(&subject, ty) } else { subject }
    }

    /// The value of `e`, to be matched against patterns: as its whole type where TypeScript knows more.
    pub(super) fn unknown(&mut self, e: &Expr) -> Text {
        let text = self.expr(e);
        if self.is_narrowed(&text.s) { self.widened(&text, &e.ty) } else { text }
    }

    /// `subject as T`: nothing is known of it.
    fn widened(&mut self, subject: &Text, ty: &LTy) -> Text {
        Text::new(format!("{} as {}", subject.at(prec::AS), self.out.type_text(ty)), prec::AS)
    }
}

/// Whether `text` reads `root` or a part of it.
fn is_part(text: &str, root: &str) -> bool {
    text.strip_prefix(root).is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', '[']))
}

/// A literal that is a type of its own.
pub(super) fn is_literal(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Int(_) | ExprKind::Text(_) | ExprKind::Bool(_) => true,
        ExprKind::Float(x) => x.get().is_finite(),
        _ => false,
    }
}

/// A read that gives the same value however often it is evaluated.
pub(super) fn is_read(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Local(_) | ExprKind::State(_) | ExprKind::Const(_) => true,
        ExprKind::Field { recv, .. } | ExprKind::WorldState { recv, .. } => is_read(recv),
        _ => false,
    }
}
