//! What TypeScript knows where an expression stands: which variant or literal a value is, or is not, after the
//! conditions control passed to get there. It refuses a comparison that this decides (`x.kind === "Open"` where `x`
//! is known to be `Held`), and a program may write one, or call a rule that changes the state in between. Such a
//! value is compared as its whole type: `(x as Status).kind === "Open"`.
//!
//! What is recorded may be more than TypeScript knows, never less: the price is a cast it did not need.

use super::{Code, prec};
use crate::names::string_literal;
use spec_lang_emit::Text;
use spec_lang_ir::TypeId;
use spec_lang_lir::node::{Expr, ExprKind, Logic, Pat, PatStep, PlaceRoot, Stmt, StmtKind};
use spec_lang_lir::{LTy, Lir, Prim, TypeDef, walk};

/// How a tuple ends whose parts nobody writes.
pub(super) const FROZEN: &str = " as const";

/// `subject` is one of the literals `values`, or none of them.
#[derive(Clone, Debug)]
pub(super) struct Known {
    subject: String,
    values: Vec<String>,
    is: bool,
    /// In how many functions, one in the other, that was asked.
    functions: usize,
}

impl Code<'_, '_, '_> {
    /// What `f` prints runs where `cond` was true, or false.
    pub fn under<T>(&mut self, cond: &Expr, holds: bool, f: impl FnOnce(&mut Self) -> T) -> T {
        self.apart(|c| {
            c.assume(cond, holds);
            f(c)
        })
    }

    /// What decides which way control goes. Behind the literal `true` or `false` TypeScript sees code that never runs, and
    /// knows no type of what is read there; a program may write one, and one that its value does not show it takes.
    pub fn condition(&mut self, cond: &Expr) -> Text {
        veiled(self.expr(cond))
    }

    /// `f` prints the body of a loop. In one TypeScript goes round in circles to find the type of a `const` that reads
    /// what the loop gives a new value, where that is of a union type: there the type is written.
    pub(super) fn in_loop(&mut self, body: &[Stmt], f: impl FnOnce(&mut Self)) {
        let outer = self.turning.len();
        let (lir, from_outside) = (self.out.plan.lir, walk::locals(body).written);
        walk::stmts(body, &mut |s| {
            let (StmtKind::Assign { place, .. }, span) = (&s.kind, s.span) else { return };
            if !place.path.is_empty() || !is_union(lir, &place.ty) {
                return;
            }
            let read = match &place.root {
                PlaceRoot::State(s) => Some(format!("{}.{}", self.world(span), self.out.plan.state(*s))),
                PlaceRoot::Local(n) if from_outside.contains(n) => self.locals.lookup(n).map(|l| l.text.clone()),
                PlaceRoot::Local(_) => None,
            };
            self.turning.extend(read);
        });
        f(self);
        self.turning.truncate(outer);
    }

    /// Whether `value` reads what a loop around it gives a new value.
    pub(super) fn is_circular(&self, value: &str) -> bool {
        self.turning.iter().any(|place| reads(value, place))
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
        let cond = taken(cond);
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
                    // `(x.kind === "Ok") === false` says as much as `x.kind !== "Ok"`.
                    for (cond, value) in [(&**first, second), (second, &**first)] {
                        if let ExprKind::Bool(b) = value.kind {
                            self.assume(cond, b == is);
                        }
                    }
                    self.assume_equal(first, second, is);
                    self.assume_equal(second, first, is);
                }
            }
            ExprKind::Is { value, pat } if self.can_read(taken(value)) && !pat.takes_all() => {
                let subject = self.expr(value).s;
                self.assume_pattern(&subject, pat, holds);
            }
            _ if cond.ty == LTy::Bool && self.can_read(cond) => {
                let subject = self.expr(cond).s;
                self.learn(subject, holds.to_string(), true);
                if let ExprKind::Local(name) = &cond.kind
                    && let Some(said) = self.locals.lookup(name).and_then(|l| l.data.holds.clone())
                {
                    self.assume(&said, holds);
                }
            }
            _ => {}
        }
    }

    /// As [`is_read`], of locals in sight: a condition that a `let` holds may ask a name that only its own pattern gave.
    fn can_read(&self, e: &Expr) -> bool {
        is_read(e) && walk::locals(e).read.iter().all(|name| self.locals.lookup(name).is_some())
    }

    fn assume_equal(&mut self, subject: &Expr, value: &Expr, is: bool) {
        let (subject, value) = (taken(subject), taken(value));
        if let ExprKind::Prim { op: Prim::ListSize | Prim::BytesSize, args, .. } = &subject.kind
            && let ([list], ExprKind::Int(n)) = (args.as_slice(), &value.kind)
            && self.can_read(list)
        {
            let list = self.expr(list).at(prec::CALL);
            return self.learn(format!("{list}.length"), n.to_string(), is);
        }
        if !self.can_read(subject) {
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
        self.known.push(Known { subject, values: vec![value], is, functions: self.functions });
    }

    /// `name` is a `const` that holds `value`: what TypeScript knows of the value it knows of the name.
    pub(super) fn learn_held(&mut self, name: &str, value: &Expr) {
        for held in self.known_of(value) {
            self.known.push(Known { subject: format!("{name}{}", held.subject), functions: self.functions, ..held });
        }
    }

    /// `name` is a `const` that holds `part`, a part of a value as it is read: what is known of it.
    pub(super) fn learn_part(&mut self, name: &str, part: &str) {
        let of_it: Vec<Known> = self.known.iter().filter(|k| is_part(&k.subject, part)).cloned().collect();
        for k in of_it {
            self.known.push(Known { subject: format!("{name}{}", &k.subject[part.len()..]), ..k });
        }
    }

    /// What TypeScript knows of a value by the way it is written, each `subject` a path into it: a literal is itself, a
    /// choice is one of what it chooses from, a name is what is known of it, and a tuple and an option keep what is known of
    /// their parts.
    fn known_of(&mut self, value: &Expr) -> Vec<Known> {
        let value = taken(value);
        let part = |step: String, held: Vec<Known>| {
            held.into_iter().map(move |k| Known { subject: format!("{step}{}", k.subject), ..k })
        };
        match &value.kind {
            _ if is_literal(value) => {
                let values = vec![self.expr(value).s];
                vec![Known { subject: String::new(), values, is: true, functions: self.functions }]
            }
            // A part that a pattern reached is read as one of its value.
            ExprKind::Project { value: whole, .. } if !self.can_read(whole) => Vec::new(),
            _ if self.can_read(value) || matches!(value.kind, ExprKind::Project { .. }) => {
                let read = self.expr(value).s;
                let of_it = self.known.iter().filter(|k| is_part(&k.subject, &read));
                of_it.map(|k| Known { subject: k.subject[read.len()..].to_string(), ..k.clone() }).collect()
            }
            ExprKind::Tuple(xs) => {
                let parts = xs.iter().enumerate();
                parts.flat_map(|(i, x)| part(format!("[{i}]"), self.known_in_tuple(x)).collect::<Vec<_>>()).collect()
            }
            // As it is printed: what stands behind the `else`.
            ExprKind::Else { value, fallback, .. } if matches!(value.kind, ExprKind::None) => self.known_of(fallback),
            // `rt.some(1n)` is of any number.
            ExprKind::Some(x) if !is_literal(x) => part(".value".into(), self.known_of(x)).collect(),
            ExprKind::If { then, els, .. } => {
                let then = self.known_of(then);
                one_of(then, self.known_of(els))
            }
            ExprKind::Match { arms, .. } => {
                let held: Vec<Vec<Known>> = arms.iter().map(|arm| self.known_of(&arm.value)).collect();
                held.into_iter().reduce(one_of).unwrap_or_default()
            }
            _ => Vec::new(),
        }
    }

    /// The same of a part of a tuple: behind `as const` a text made of parts is a type of its own too, and it is no literal
    /// that a program can write.
    fn known_in_tuple(&mut self, x: &Expr) -> Vec<Known> {
        if matches!(taken(x).kind, ExprKind::Interp(_)) {
            return vec![Known { subject: String::new(), values: Vec::new(), is: true, functions: self.functions }];
        }
        self.known_of(x)
    }

    /// `f` prints what a function does that somebody else calls.
    pub(super) fn called_later<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        self.functions += 1;
        let made = f(self);
        self.functions -= 1;
        made
    }

    /// A statement gave `root` a new value.
    pub(super) fn forget(&mut self, root: &str) {
        self.known.retain(|k| !is_part(&k.subject, root));
    }

    /// Whether TypeScript may know that `subject` is not `value`.
    pub(super) fn is_excluded(&self, subject: &str, value: &str) -> bool {
        self.known.iter().any(|k| k.subject == subject && k.is != k.values.iter().any(|v| v == value))
    }

    /// Whether TypeScript knows that `subject` is of that variant, so that a field of it alone can be read. In a function
    /// that is called later it has forgotten what a part of a value is, `held.more`, and still knows it of a name.
    pub(super) fn is_of_kind(&self, subject: &str, ty: TypeId, tag: u32) -> bool {
        let kind = string_literal(super::expr::variant_name(self.out.plan.lir, ty, tag));
        let is_part = subject.contains(['.', '[']);
        self.known.iter().any(|k| {
            let is_kept = !is_part || k.functions == self.functions;
            k.is && is_kept && k.values == [kind.as_str()] && k.subject.strip_suffix(".kind") == Some(subject)
        })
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

    /// The value of `e`, to be matched against patterns: as its whole type where TypeScript knows more, as of a literal.
    pub(super) fn unknown(&mut self, e: &Expr) -> Text {
        let text = self.expr(e);
        if self.known_of(e).is_empty() {
            // Of an empty list and of `none` it knows less.
            let is_open = text.s == "[]" || matches!(e.kind, ExprKind::None);
            return if is_open { self.widened(&text, &e.ty) } else { text };
        }
        // `[0n, 1n] as readonly [bigint, bigint]`: of a tuple `as const` keeps the literals.
        let bare = text.s.strip_suffix(FROZEN).filter(|_| matches!(e.kind, ExprKind::Tuple(_)));
        self.widened(&bare.map_or_else(|| text.clone(), Text::atom), &e.ty)
    }

    /// The start of a fold, whose type says what the fold gives: as its whole type where TypeScript knows more of it.
    pub(super) fn start(&mut self, start: &Expr, text: &Text) -> Text {
        if is_read(start) && self.is_narrowed(&text.s) { self.widened(text, &start.ty) } else { text.clone() }
    }

    /// `subject as T`: nothing is known of it.
    pub(super) fn widened(&mut self, subject: &Text, ty: &LTy) -> Text {
        Text::new(format!("{} as {}", subject.at(prec::AS), self.out.type_text(ty)), prec::AS)
    }
}

/// A type of which TypeScript may know more where a value of it is read: `boolean` is a union too.
fn is_union(lir: &Lir, ty: &LTy) -> bool {
    match ty {
        LTy::Bool | LTy::Option(_) => true,
        LTy::Named(id) => matches!(lir.ty(*id).def, TypeDef::Sum { .. }),
        _ => false,
    }
}

/// Whether `text` has `place` somewhere in it, by itself: `w.on` is not in `w.once`.
fn reads(text: &str, place: &str) -> bool {
    let is_name = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    let (before, after) = (|c: char| is_name(c) || c == '.', is_name);
    text.match_indices(place)
        .any(|(at, _)| !text[..at].ends_with(before) && !text[at + place.len()..].starts_with(after))
}

/// Whether `text` reads `root` or a part of it.
fn is_part(text: &str, root: &str) -> bool {
    text.strip_prefix(root).is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', '[']))
}

/// What is printed of `e`: of a choice that a literal makes, the side it takes.
fn taken(e: &Expr) -> &Expr {
    match &e.kind {
        ExprKind::If { cond, then, els } => match cond.kind {
            ExprKind::Bool(holds) => taken(if holds { then } else { els }),
            _ => e,
        },
        _ => e,
    }
}

/// A condition as [`Code::condition`] prints it.
pub(super) fn veiled(cond: Text) -> Text {
    if matches!(cond.s.as_str(), "true" | "false") {
        return Text::new(format!("{} as boolean", cond.s), prec::AS);
    }
    cond
}

/// What is known of a value that is one of two. `boolean` has no others than its two.
fn one_of(a: Vec<Known>, b: Vec<Known>) -> Vec<Known> {
    let both = a.into_iter().filter(|a| a.is).filter_map(|a| {
        let other = b.iter().find(|b| b.is && b.subject == a.subject)?;
        let values = a.values.iter().chain(&other.values).cloned().collect::<Vec<_>>();
        Some(Known { values, ..a })
    });
    both.filter(|k| !["true", "false"].iter().all(|b| k.values.iter().any(|v| v == b))).collect()
}

/// A literal that is a type of its own, as the negative of a number is. `-0.0` is `0.0` here and another number there.
pub(super) fn is_literal(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Int(_) | ExprKind::Text(_) | ExprKind::Bool(_) => true,
        ExprKind::Float(x) => x.get().is_finite(),
        ExprKind::Prim { op: Prim::IntNeg | Prim::FloatNeg, args, .. } => args.iter().all(|x| match &x.kind {
            ExprKind::Int(_) => true,
            ExprKind::Float(x) => x.get().is_finite() && x.get() != 0.0,
            _ => false,
        }),
        // `2u8.int`: the same text.
        ExprKind::Cast(x) => is_literal(x),
        _ => false,
    }
}

/// A read that gives the same value however often it is evaluated.
pub(super) fn is_read(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Local(_) | ExprKind::State(_) | ExprKind::Const(_) => true,
        ExprKind::Field { recv, .. } | ExprKind::WorldState { recv, .. } => is_read(recv),
        ExprKind::Prim { op: Prim::StepBefore | Prim::StepAfter | Prim::StepReply, args, .. } => {
            args.iter().all(is_read)
        }
        _ => false,
    }
}
