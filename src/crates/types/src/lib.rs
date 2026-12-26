//! The type of every expression, and what follows from it.
//!
//! [`infer`] is the first step of the check stage; `spec_lang_check::check` makes the [`Checked`] that the interpreter,
//! the tests and the LIR take. An expression is known by its number ([`spec_lang_ir::ExprId`]), so what is learned of it
//! is in tables here and never in the IR.
//!
//! **Limits.** Machine words and byte sizes are not typed. Core's own bodies are not: the toolchain performs most of them, and
//! the others are of numbers with units.

mod by_expr;
mod dim;
mod divisor;
mod exhaust;
mod holds;
mod infer;
mod labels;
mod oblige;
mod offer;
mod over;
mod settle;
mod solve;
mod steps;
mod tenants;
mod text;
mod ty;

pub use holds::{Cut, Settles};
pub use infer::{arguments, head};
pub use labels::Labels;
pub use oblige::{Fact, Goal, ObKind, Obligation};
pub use offer::{Offer, members_of};
pub use over::{Over, Worlds, behind_the_bracket, written_args};
pub use settle::{Owned, settle_owned};
pub use ty::{Type, TypeArg, arg, erase};

use by_expr::ByExpr;
use spec_lang_diag::Diag;
use spec_lang_ir::{CoreHead, DeclRef, Expr, ExprId, FnId, MutOp, Place, Program, RuleId, StateId, TypeId};
use spec_lang_syntax::FileId;
use std::any::Any;
use std::borrow::Borrow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

/// Types every declaration. It does not stop at an error: what has one has no type, everything else has its own. The
/// errors are in the order of the text, one for each mistake.
pub fn infer(prog: &Program) -> (Typed, Vec<Diag>) {
    let (mut typed, errors) = infer::program(prog);
    typed.divides = divisor::divisions(prog, &typed);
    (typed, errors)
}

/// [`infer`], and the calls of members that it found are made (`settle.rs`), also beside a mistake somewhere else: whoever
/// asks further must not take one of them for something it is not. Their names are added where nothing is wrong.
pub fn infer_and_settle(prog: &mut Program) -> (Typed, Vec<Diag>) {
    let (mut typed, errors) = infer(prog);
    let called = settle::settle(prog, &mut typed);
    if errors.is_empty() {
        settle::name(prog, called);
    }
    (typed, errors)
}

/// The labels of every value of a program that types, and where one goes to a place that does not say its label.
pub fn labels(prog: &Program, typed: &Typed) -> (Labels, Vec<Diag>) {
    labels::labels(prog, typed)
}

/// Where what is made of a row with `@tenant` goes to somebody it is not of, in a program that types.
pub fn tenants(prog: &Program, typed: &Typed) -> Vec<Diag> {
    tenants::tenants(prog, typed)
}

/// What typing learned, by expression.
#[derive(Debug, Default)]
pub struct Typed {
    types: Vec<Type>,
    members: ByExpr<Member>,
    elses: ByExpr<ElseKind>,
    insts: ByExpr<Vec<TypeArg>>,
    /// The same of each `@cases` row of a generic `fn`, by its place in the table.
    rows: BTreeMap<(FnId, usize), Vec<TypeArg>>,
    only_state: ByExpr<StateId>,
    /// The members that statements call on a place, by where the statement starts.
    calls: BTreeMap<(FileId, u32), Called>,
    /// The statements that change a collection by a word of the language, which a declared member has too: by where they
    /// start.
    changes: BTreeMap<(FileId, u32), MutOp>,
    /// By where the place starts.
    places: BTreeMap<(FileId, u32), Vec<(TypeId, u32)>>,
    /// The result of each declaration that writes none.
    pub results: BTreeMap<DeclRef, Type>,
    /// What each `fn`, rule and task can fail with.
    pub fails: BTreeMap<DeclRef, BTreeSet<ErrorName>>,
    pub obligations: Vec<Obligation>,
    divides: BTreeSet<ExprId>,
}

impl Typed {
    /// `None` inside a mistake, and in core.
    pub fn ty(&self, e: &Expr) -> Option<&Type> {
        self.types.get(e.id.index()).filter(|t| **t != Type::Error)
    }

    pub fn member(&self, e: &Expr) -> Option<&Member> {
        self.members.get(e.id)
    }

    pub fn else_kind(&self, e: &Expr) -> Option<ElseKind> {
        self.elses.get(e.id).copied()
    }

    /// Whether the divisor of this `mod`, `/`, `div` or `split` is seen to be no 0, so that it cannot fail for one.
    pub fn divides(&self, e: &Expr) -> bool {
        self.divides.contains(&e.id)
    }

    /// The fields a place goes through, in its order.
    pub fn fields(&self, p: &Place) -> &[(TypeId, u32)] {
        self.places.get(&(p.span.file, p.span.lo)).map_or(&[], Vec::as_slice)
    }

    /// The type arguments of a call of a generic declaration.
    pub fn inst(&self, e: &Expr) -> &[TypeArg] {
        self.insts.get(e.id).map_or(&[], Vec::as_slice)
    }

    /// The type arguments with which row `i` of the `@cases` of `f` calls it.
    pub fn row(&self, f: FnId, i: usize) -> &[TypeArg] {
        self.rows.get(&(f, i)).map_or(&[], Vec::as_slice)
    }

    /// The state `it.before[n]` reads: the one its module has.
    pub fn only_state(&self, e: &Expr) -> Option<StateId> {
        self.only_state.get(e.id).copied()
    }
}

/// `b.clear(3);`: a member of a declared type, as a statement.
#[derive(Clone, Debug)]
pub struct Called {
    pub decl: DeclRef,
    /// The type of the place.
    pub on: Type,
    /// What the type parameters of the member stand for.
    pub own: Vec<TypeArg>,
    pub gives: Type,
}

/// An error a body can fail with: a declared one, or a name.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ErrorName {
    Type(TypeId),
    Name(String),
}

/// What the name after a dot is, by the type before it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Member {
    Field {
        ty: TypeId,
        index: u32,
    },
    /// A field of a sum: its place in each variant, `None` where a variant has none.
    VariantField {
        ty: TypeId,
        by_tag: Vec<Option<u32>>,
    },
    /// A member of a declared type: `b.clear(i)`.
    Decl(DeclRef),
    /// A row of [`spec_lang_ir::CoreTable`].
    Core(CoreHead),
    GroupItem(u32),
    WorldState(StateId),
    /// A parameter of the rule an event is of: its place in each rule.
    EventArg {
        by_rule: Vec<(RuleId, Option<u32>)>,
    },
    /// `steps states event reply at before after eventually within`.
    Trace,
}

/// What `x else y` does with `x`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElseKind {
    /// Any failure of it gives `y`.
    Handle,
    /// `none` gives `y`, and the result is what is inside.
    Unwrap,
    /// `none` gives `y`, an `Option` too. Of an `x` that can fail nobody could say which of the two is meant.
    FirstSome,
}

/// A program and its types: what the interpreter, the tests and the LIR take. `spec_lang_check::check` makes one, of a
/// program that passes the whole stage. Nobody changes one: what was found out about it stays true.
#[derive(Debug)]
pub struct Checked {
    pub prog: Program,
    pub typed: Typed,
    pub labels: Labels,
    found: OnceLock<Box<dyn Any + Send + Sync>>,
}

impl Borrow<Program> for Checked {
    fn borrow(&self) -> &Program {
        &self.prog
    }
}

impl Checked {
    pub fn new(mut prog: Program, typed: Typed, labels: Labels) -> Checked {
        // Whoever shows a call has the parameter, and not what its default is made of.
        let of_code = prog.fns.iter_mut().map(|f| &mut f.params).chain(prog.rules.iter_mut().map(|r| &mut r.params));
        let of_checks = prog.tests.iter_mut().map(|t| &mut t.params).chain(prog.laws.iter_mut().map(|l| &mut l.params));
        let of_pretends = prog.pretends.iter_mut().map(|x| &mut x.config);
        for x in of_code.chain(of_checks).chain(of_pretends).flatten() {
            x.by_default = x.default.as_ref().map_or(x.by_default, |default| labels.at(default.span));
        }
        Checked { prog, typed, labels, found: OnceLock::new() }
    }

    /// What whoever runs the program finds out and keeps with it, so that nobody has to do it again. It is of the type
    /// that the first call asks for, empty then; there is none of another.
    pub fn found<T: Any + Default + Send + Sync>(&self) -> Option<&T> {
        self.found.get_or_init(|| Box::new(T::default())).downcast_ref()
    }

    /// `prog` with its types, none of the other rules of the check stage applied: for the test of a later one.
    pub fn typed(mut prog: Program) -> Result<Checked, Vec<Diag>> {
        let (typed, errors) = infer_and_settle(&mut prog);
        if !errors.is_empty() {
            return Err(errors);
        }
        let (labels, errors) = labels::labels(&prog, &typed);
        if errors.is_empty() { Ok(Checked::new(prog, typed, labels)) } else { Err(errors) }
    }
}
