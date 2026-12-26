//! The judgments of `docs/idea/30-type-rules.md`, section 4: one function for each rule.
//!
//! | Module | Types |
//! |---|---|
//! | here | what is shared: [`Infer`], a whole program, and [`Body`], one declaration of it |
//! | `order` | nothing: which declarations come first, so that a result nobody wrote is known where it is used |
//! | `decl` | a declaration: its parameters, claims, notes, body |
//! | `expr` | expressions |
//! | `call` `member` `num` | what is called, what stands after a dot, what is computed |
//! | `atomic` | what a machine changes in one step, and who may read it as it is |
//! | `declared` | what stands after a dot, declared in the braces of a type |
//! | `instance` | what the type parameters of a generic declaration stand for where it is used |
//! | `stmt` `pattern` `arms` | statements and places, patterns, whether those of a `match` are enough |
//! | `say` | nothing: what a mistake is called, and the edit that repairs it |
//!
//! An expression is typed in one of two ways. [`Body::synth`] finds its type. [`Body::check`] is told the type its
//! place wants and hands it on to the parts that give the value, so that a mistake is found at the smallest one. A
//! mistake is reported once: what holds it is a [`Type::Error`], which fits everywhere.

mod arms;
mod atomic;
mod call;
mod decl;
mod declared;
mod expr;
mod instance;

mod member;
mod num;
mod order;
mod pattern;
mod say;
mod sized;
mod stmt;
mod world;

pub(crate) use declared::signature;
pub use member::{arguments, head};

use crate::solve::Solver;
use crate::ty::{Type, TypeArg, erase};
use crate::{ElseKind, Member, Typed};
use arms::Arms;
use instance::Instance;
use num::Written;
use say::Why;
use spec_lang_diag::Diag;
use spec_lang_ir::visit::{exprs_of, walk_expr};
use spec_lang_ir::{Callee, DeclInfo, DeclRef, Expr, ExprId, ExprKind, Generic, Program, StateId, Ty, TypeId};
use spec_lang_syntax::Span;
use std::collections::{BTreeMap, BTreeSet};

/// Types every declaration of the program and of its libraries.
pub(crate) fn program(p: &Program) -> (Typed, Vec<Diag>) {
    let mut states: BTreeMap<&str, Vec<StateId>> = BTreeMap::new();
    for (i, s) in p.states.iter().enumerate() {
        states.entry(&s.info.name).or_default().push(StateId(u32::try_from(i).unwrap_or(u32::MAX)));
    }
    let types = vec![Type::Error; p.expr_count as usize];
    let mut it = Infer {
        p,
        solver: Solver::default(),
        typed: Typed { types, ..Typed::default() },
        errors: Vec::new(),
        states,
        blamed: BTreeSet::new(),
        written: Vec::new(),
        errors_named: None,
        instances: Vec::new(),
        ids: Vec::new(),
        matches: Vec::new(),
        atomic: atomic::holders(p),
    };
    it.declarations();
    it.finish()
}

/// A program being typed.
struct Infer<'p> {
    p: &'p Program,
    solver: Solver,
    typed: Typed,
    errors: Vec<Diag>,
    /// The states by name: a world is asked for one by it.
    states: BTreeMap<&'p str, Vec<StateId>>,
    /// Declarations whose result nobody wrote and somebody found wrong: that is said once.
    blamed: BTreeSet<DeclRef>,
    /// Every number a literal is, and what its place made of it.
    written: Vec<Written<'p>>,
    /// The names of errors, once somebody asked.
    errors_named: Option<BTreeSet<String>>,
    /// Every use of a generic declaration. What its parameters stand for is known at the end.
    instances: Vec<Instance<'p>>,
    /// Each `Id(1)` and `Id.fresh()`, what it is of, and the declaration it stands in.
    ids: Vec<(Span, Type, String)>,
    /// Every `match`. Whether its arms are enough is known when its value's type is.
    matches: Vec<Arms<'p>>,
    /// The declared types that hold an `Atomic`, at any depth.
    atomic: BTreeSet<TypeId>,
}

impl<'p> Infer<'p> {
    /// Every unknown is what it was found to be.
    fn finish(self) -> (Typed, Vec<Diag>) {
        let Infer { p, solver, mut typed, mut errors, written, instances, ids, matches, .. } = self;
        errors.extend(instances.iter().filter_map(|used| used.mistake(p, &solver)));
        // Once for ids that are of one thing, and not where a mistake left it open.
        let mut told: Vec<Type> = Vec::new();
        for (span, of, decl) in ids {
            let of = solver.known(&of);
            let is_new = matches!(of, Type::Var(_)) && !told.contains(&of);
            if is_new && !errors.iter().any(|d: &Diag| d.decl.as_ref() == Some(&decl)) {
                errors.push(
                    Diag::error("E-TYPE-AMBIG", span, "nothing here says what this is an id of")
                        .with_note(format!("write its type: `let ana: Id[User] = {};`", p.snippet(span)))
                        .with_decl(decl),
                );
            }
            told.push(of);
        }
        // Nor of arms, where a mistake left open what they are of.
        let is_told = |m: &Arms<'_>| errors.iter().any(|d| d.decl.as_deref() == Some(p.qualified(m.decl).as_str()));
        let arms: Vec<Diag> = matches.iter().flat_map(|m| m.mistakes(p, &typed, &solver, is_told(m))).collect();
        errors.extend(arms);
        let args = typed.insts.values_mut().chain(typed.rows.values_mut()).flatten().filter_map(TypeArg::ty_mut);
        for t in typed.types.iter_mut().chain(typed.results.values_mut()).chain(args) {
            *t = solver.closed(t);
        }
        for c in typed.calls.values_mut() {
            (c.on, c.gives) = (solver.closed(&c.on), solver.closed(&c.gives));
            c.own.iter_mut().filter_map(TypeArg::ty_mut).for_each(|t| *t = solver.closed(t));
        }
        errors.extend(written.into_iter().filter_map(|n| Written { ty: solver.closed(&n.ty), ..n }.mistake(p)));
        errors.sort_by_key(|d| d.span.map(|s| (s.file, s.lo)));
        (typed, errors)
    }

    /// The names that something in the program, its libraries or core fails with. Read once, and only for a program
    /// that asks for an error by its name.
    fn errors_named(&mut self) -> &BTreeSet<String> {
        let p = self.p;
        self.errors_named.get_or_insert_with(|| {
            let mut out: BTreeSet<String> = p.core.members.failures().cloned().collect();
            out.extend(p.handlers.iter().flat_map(|h| &h.ops).filter_map(|op| op.fails.clone()));
            for d in p.modules.iter().skip(1).flat_map(|m| m.decls.iter().chain(&m.words.decls)) {
                if let DeclRef::Rule(r) = d {
                    out.extend(p.rule(*r).clauses().map(|(_, g)| g.error.error.name.clone()));
                }
                let said = match d {
                    DeclRef::Fn(f) => p.func(*f).fails.as_slice(),
                    DeclRef::Rule(r) => p.rule(*r).fails.as_slice(),
                    _ => &[],
                };
                out.extend(said.iter().map(|e| e.name.clone()));
                for e in exprs_of(p, *d) {
                    walk_expr(p, e, &mut |x| {
                        if let ExprKind::Fail(f) = &x.kind {
                            out.insert(f.error.name.clone());
                        }
                    });
                }
            }
            out
        })
    }

    /// The data of the first `fail` in the program that gives `name` some.
    fn given_with(&self, name: &str) -> Option<Vec<&'p Expr>> {
        let p = self.p;
        let mut found = None;
        for d in p.modules.iter().skip(1).flat_map(|m| &m.decls) {
            for e in exprs_of(p, *d) {
                walk_expr(p, e, &mut |x| {
                    if let ExprKind::Fail(f) = &x.kind
                        && f.error.name == name
                        && found.is_none()
                    {
                        found =
                            f.args.iter().map(Option::as_ref).collect::<Option<Vec<_>>>().filter(|all| !all.is_empty());
                    }
                });
            }
        }
        found
    }

    fn set(&mut self, e: &Expr, t: &Type) {
        if let Some(known) = self.typed.types.get_mut(e.id.index()) {
            known.clone_from(t);
        }
    }

    /// What `d` gives: its written result, or what its body was found to give.
    fn result(&mut self, d: DeclRef, written: Option<&Ty>, args: &[TypeArg]) -> Type {
        if let Some(t) = written {
            return erase(self.p, t, args);
        }
        if self.blamed.contains(&d) {
            return Type::Error;
        }
        // Not typed yet: `d` calls itself. What its body gives solves the unknown.
        self.typed.results.entry(d).or_insert_with(|| self.solver.fresh()).clone()
    }
}

/// A part of a declaration, called as in [`Diag::at`].
#[derive(Clone, Copy, Debug)]
enum Part<'p> {
    Param(&'p str),
    /// Of `@idempotent`.
    Key,
    Access(usize),
    /// Of a flow.
    Edge(usize),
    Guard(usize),
    Pre(usize),
    Post(usize),
    Case(usize),
    Given(usize),
    Body,
    Stmt(usize),
    Then,
    Else,
    Arm(usize),
}

/// What a `return` gives, and whether the block has one.
#[derive(Debug)]
struct Returns<'p> {
    want: Type,
    why: Why<'p>,
    seen: bool,
}

struct Local<'p> {
    name: &'p str,
    ty: Type,
    /// As its source writes it, where it does.
    written: Option<&'p Ty>,
    /// Of a `let` that writes no type: when a use finds it wrong, the `let` may be.
    guessed: bool,
}

/// One declaration being typed.
struct Body<'i, 'p> {
    it: &'i mut Infer<'p>,
    p: &'p Program,
    decl: &'p DeclInfo,
    /// The type parameters of the declaration.
    generics: &'p [Generic],
    at: Vec<Part<'p>>,
    /// Nothing shadows, so a name is here once. A body has few: they are looked up one by one, the last first.
    locals: Vec<Local<'p>>,
    /// Of each block that is a value, the innermost last.
    returns: Vec<Returns<'p>>,
    /// Of `a + b + c` what is added to the sum that is read, and where that whole sum stands: the innermost last.
    sums: Vec<(&'p Expr, Span)>,
    /// Nobody else runs while a law or a test looks: an `Atomic[T]` is a `T` there.
    undisturbed: bool,
}

impl<'i, 'p> Body<'i, 'p> {
    fn new(it: &'i mut Infer<'p>, decl: &'p DeclInfo) -> Self {
        let p = it.p;
        let (at, locals, returns, sums) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        Body { it, p, decl, generics: &[], at, locals, returns, sums, undisturbed: false }
    }

    fn undisturbed(self) -> Self {
        Body { undisturbed: true, ..self }
    }

    fn with_generics(self, generics: &'p [Generic]) -> Self {
        Body { generics, ..self }
    }

    // ---- types ----

    fn fresh(&mut self) -> Type {
        self.it.solver.fresh()
    }

    fn unify(&mut self, a: &Type, b: &Type) -> bool {
        self.it.solver.unify(a, b)
    }

    /// What is known of `t` at its top. A number that could still be several things is one of them from here on.
    fn known(&mut self, t: &Type) -> Type {
        self.it.solver.settled(t)
    }

    fn text(&self, t: &Type) -> String {
        let names: Vec<&str> = self.generics.iter().map(|g| g.name.as_str()).collect();
        self.it.solver.known(t).in_words(self.p, &names)
    }

    /// The type of a part that another value holds: nobody can hold what never gives a value, so it may be any.
    fn held(&mut self, t: Type) -> Type {
        if matches!(self.it.solver.shallow(&t), Type::Never) { self.fresh() } else { t }
    }

    // ---- what is learned ----

    fn set_member(&mut self, e: &Expr, m: Member) {
        self.it.typed.members.insert(e.id, m);
    }

    fn set_else(&mut self, e: ExprId, k: ElseKind) {
        self.it.typed.elses.insert(e, k);
    }

    // ---- locals ----

    fn bind(&mut self, name: &'p str, ty: Type) {
        self.locals.push(Local { name, ty, written: None, guessed: false });
    }

    /// A local whose type is written.
    fn bind_written(&mut self, name: &'p str, ty: Type, written: &'p Ty) {
        self.locals.push(Local { name, ty, written: Some(written), guessed: false });
    }

    fn local(&self, name: &str) -> Option<&Type> {
        self.locals.iter().rev().find(|l| l.name == name).map(|l| &l.ty)
    }

    /// What `f` binds is gone after it.
    fn scope<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let mark = self.locals.len();
        let out = f(self);
        self.locals.truncate(mark);
        out
    }

    /// `f`, in the part `part` of the declaration.
    fn part<T>(&mut self, part: Part<'p>, f: impl FnOnce(&mut Self) -> T) -> T {
        self.at.push(part);
        let out = f(self);
        self.at.pop();
        out
    }

    // ---- mistakes ----

    /// Reports `d`. Whatever has the mistake fits everywhere.
    #[inline(never)]
    fn wrong(&mut self, d: Diag) -> Type {
        let mut d = d.with_decl(self.p.qualified(self.decl));
        if d.at.is_none() && !self.at.is_empty() {
            d.at = Some(at(&self.at));
        }
        self.it.errors.push(d);
        Type::Error
    }

    /// A use of `e` was found wrong. If nobody wrote its type, that is where the mistake may be, and one report of it
    /// is enough: each further use would say the same.
    #[inline(never)]
    fn blame(&mut self, e: &Expr) {
        let p = self.p;
        let d = match &e.kind {
            ExprKind::Local(name) => return self.blame_local(name),
            ExprKind::Const(c) if p.constant(*c).ty.is_none() => DeclRef::Const(*c),
            ExprKind::Call { callee: Callee::Fn(f), .. } if p.func(*f).result.is_none() => DeclRef::Fn(*f),
            ExprKind::Call { callee: Callee::Rule(r), .. } if p.rule(*r).result.is_none() => DeclRef::Rule(*r),
            _ => return,
        };
        self.it.blamed.insert(d);
    }

    fn blame_local(&mut self, name: &str) {
        if let Some(l) = self.locals.iter_mut().rev().find(|l| l.name == name && l.guessed) {
            l.ty = Type::Error;
        }
    }

    #[inline(never)]
    fn unsupported(&mut self, span: Span, what: impl std::fmt::Display) -> Type {
        self.wrong(Diag::unsupported(span, what))
    }

    /// The type of what stands at `span` must be known here, and is not.
    #[inline(never)]
    fn ambiguous(&mut self, span: Span, what: impl std::fmt::Display) -> Type {
        self.wrong(
            Diag::error("E-TYPE-AMBIG", span, format!("the type of this is not known here, and {what} needs it"))
                .with_note("write it where the value comes from: on the `let`, or as the result of its `fn`"),
        )
    }
}

/// `body.stmt[2].then.stmt[0]`.
fn at(parts: &[Part<'_>]) -> String {
    let one = |part: &Part<'_>| match part {
        Part::Param(name) => format!("param[{name}]"),
        Part::Key => "idempotent".into(),
        Part::Access(i) => format!("access[{i}]"),
        Part::Edge(i) => format!("edge[{i}]"),
        Part::Guard(i) => format!("guard[{i}]"),
        Part::Pre(i) => format!("pre[{i}]"),
        Part::Post(i) => format!("post[{i}]"),
        Part::Case(i) => format!("case[{i}]"),
        Part::Given(i) => format!("given[{i}]"),
        Part::Body => "body".into(),
        Part::Stmt(i) => format!("stmt[{i}]"),
        Part::Then => "then".into(),
        Part::Else => "else".into(),
        Part::Arm(i) => format!("arm[{i}]"),
    };
    parts.iter().map(one).collect::<Vec<_>>().join(".")
}
