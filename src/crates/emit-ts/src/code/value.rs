//! Values that take statements to make, where statements can stand: what a block does first stands before what it gives,
//! and a choice assigns it.

use super::{Code, Sink};
use crate::names::camel;
use spec_lang_lir::facts::Owner;
use spec_lang_lir::node::{Block, Expr, ExprKind, Stmt, StmtKind};
use spec_lang_lir::{DTy, LTy, walk};

/// The value of a `let`, after the statements that make it.
enum Made<'e> {
    /// A text, and what it was made from; none for `()`.
    Text(String, Option<&'e Expr>),
    /// A local that is declared and has it.
    Local(String),
    /// Nobody reads it.
    Unread,
}

/// What becomes of a local after its declaration.
#[derive(Clone, Copy, Debug)]
pub(super) struct Later {
    pub(super) read: bool,
    pub(super) assigned: bool,
    /// It holds a list that nobody else has.
    pub(super) owner: Option<Owner>,
}

impl Later {
    /// Of a local; `rest` are the statements after it in its block.
    pub(super) fn of(name: &str, mutable: bool, rest: &[Stmt], owner: Option<Owner>) -> Later {
        let after = walk::locals(rest);
        let [read, written] = [&after.read, &after.written].map(|names| names.contains(name));
        Later { read, assigned: mutable && written, owner }
    }
}

impl Code<'_, '_, '_> {
    /// `let name = value;`.
    pub(super) fn let_value(&mut self, name: &str, ty: &LTy, check: Option<&DTy>, value: &Expr, later: Later) {
        let Later { read, assigned, owner } = later;
        let made = self.opened(value, |c, last| match last {
            None => Made::Text("null".into(), None),
            Some(e) if check.is_some() || !c.needs_statements(e) => {
                let made = c.expr(e).s;
                Made::Text(check.into_iter().fold(made, |made, check| c.checked(check, Some(&e.kind), made)), last)
            }
            Some(e) if !read && !assigned => {
                c.tail(e, Sink::Discard);
                Made::Unread
            }
            Some(e) => {
                let bound = c.locals.fresh(&if read { camel(name) } else { format!("_{}", camel(name)) });
                let ty = c.out.type_text(ty);
                c.line(format!("let {bound}: {ty};"));
                c.tail(e, Sink::Into(&bound));
                Made::Local(bound)
            }
        });
        let (made, value) = match made {
            Made::Text(made, value) => (made, value),
            Made::Local(bound) => return self.bind_as(name, &bound, assigned),
            Made::Unread => return,
        };
        let bound = if read { self.bind_var(name, assigned) } else { self.bind_unread(name, assigned) };
        if let (LTy::Bool, false, Some(e)) = (ty, assigned, value)
            && let Some(local) = self.locals.lookup_mut(name)
        {
            local.data.holds = Some(e.clone());
        }
        if let Some(owner) = owner {
            if let Some(local) = self.locals.lookup_mut(name) {
                local.data.owns = true;
            }
            let ty = self.out.type_text(ty);
            let ty = ty.strip_prefix("readonly ").unwrap_or(&ty);
            let word = if owner.replaced { "let" } else { "const" };
            self.line(format!("{word} {bound}: {ty} = {};", its_own(made)));
            return;
        }
        // `[] + []` is written `[]` too.
        let is_open = made == "[]" || value.is_some_and(needs_annotation);
        let ty = if assigned || is_open || self.is_circular(&made) {
            format!(": {}", self.out.type_text(ty))
        } else {
            String::new()
        };
        self.line(format!("{} {bound}{ty} = {made};", if assigned { "let" } else { "const" }));
        // The type of `const x = 1n` is `1n`; a `let` narrows only where its type is a union.
        match value {
            Some(e) if !assigned => self.learn_held(&bound, e),
            Some(e) if matches!(e.kind, ExprKind::Bool(_)) => self.learn(bound, made, true),
            _ => {}
        }
    }

    /// `f` of what `e` gives in the end, none for `()`: the statements that a block runs before stand here, and so do the
    /// names that a `match` of one arm gives the parts of its value.
    pub fn opened<'e, T>(&mut self, e: &'e Expr, f: impl FnOnce(&mut Self, Option<&'e Expr>) -> T) -> T {
        let mut last = Some(e);
        let mut open = 0;
        while let Some(e) = last {
            match &e.kind {
                ExprKind::Block(b) if let Some((before, value)) = value_at_end(b) => {
                    self.locals.push();
                    self.first_stmts(before, &b.stmts);
                    last = value;
                }
                ExprKind::Match { scrutinee, arms }
                    if let [arm] = arms.as_slice()
                        && arm.pat.takes_all()
                        && self.needs_statements(e) =>
                {
                    self.locals.push();
                    self.take_apart(scrutinee, arm);
                    last = Some(&arm.value);
                }
                _ => break,
            }
            open += 1;
        }
        let made = f(self, last);
        (0..open).for_each(|_| self.locals.merge());
        made
    }

    /// `() => value`, or a function with the statements that make it.
    pub(super) fn thunk(&mut self, e: &Expr) -> String {
        self.called_later(|c| {
            if c.needs_statements(e) {
                return c.function_of(&e.ty, |c| c.tail(e, Sink::Return));
            }
            super::thunk(&c.expr(e))
        })
    }

    /// Whether the value is a choice that as one expression would need a function called where it stands.
    fn needs_statements(&mut self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Match { scrutinee, arms } => {
                !self.stays(scrutinee, arms)
                    || self.settled(scrutinee).is_none()
                    || arms.iter().any(|arm| self.needs_statements(&arm.value))
            }
            ExprKind::If { then, els, .. } => self.needs_statements(then) || self.needs_statements(els),
            ExprKind::Block(b) => !matches!(b.stmts.as_slice(), [] | [Stmt { kind: StmtKind::Return(Some(_)), .. }]),
            _ => false,
        }
    }
}

/// A list as one that nobody else has: what is written out is, of any other a copy.
pub(super) fn its_own(list: String) -> String {
    if list.starts_with('[') { list } else { format!("[...{list}]") }
}

/// How many statements a block runs before it gives its value, and that value, none for `()`: when only its end gives
/// one.
pub(super) fn value_at_end(b: &Block) -> Option<(usize, Option<&Expr>)> {
    let (before, value) = match b.stmts.split_last() {
        Some((Stmt { kind: StmtKind::Return(Some(last)), .. }, before)) => (before, Some(last)),
        _ if b.ty == LTy::Unit => (b.stmts.as_slice(), None),
        _ => return None,
    };
    (!walk::returns(before) && !walk::diverges(before)).then_some((before.len(), value))
}

/// A value whose TypeScript type a `const` would not infer as the program's.
fn needs_annotation(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::List(xs) => xs.is_empty(),
        ExprKind::None | ExprKind::Lambda(_) => true,
        ExprKind::If { then, els, .. } => needs_annotation(then) || needs_annotation(els),
        ExprKind::Match { arms, .. } => arms.iter().any(|a| needs_annotation(&a.value)),
        _ => false,
    }
}
