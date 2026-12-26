//! The context of one body being lowered: whose it is, what it may do, and its locals.

use crate::error::IrError;
use crate::expr::PlaceRoot;
use crate::ids::ModuleId;
use crate::name::Name;
use crate::program::Param;
use crate::ty::Ty;
use spec_lang_syntax::Span;

pub(crate) type R<T> = Result<T, IrError>;

/// What kind of body is being lowered: decides what it may write and call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BodyKind {
    Fn,
    Rule,
    Task,
    /// What a pretend does for an operation that gives nothing: it changes what the pretend remembers, and no `state`.
    Arm,
    Test,
    Law,
    /// A `where` claim on `self`.
    Claim,
    /// A constant, default, state initial value, `@given` or `@cases` value.
    Value,
}

#[derive(Debug)]
pub(super) struct Local {
    pub(super) name: String,
    /// What it is called behind this stage: its name, or one that nobody writes where the other file has a local of that
    /// name in scope.
    pub(super) is: Name,
    pub(super) mutable: bool,
    /// The type written on it (`var x: T`).
    pub(super) ty: Option<Ty>,
    /// The word that binds it; for `it`, `self` and `result`, which no word binds, the argument, claim or `@post` they
    /// stand in.
    pub(super) bound: Span,
    /// Whether it is one of these: a name that the program never wrote down as one.
    pub(super) is_implicit: bool,
}

/// A computed value in a pattern: where it stands, and the name that takes what is there.
#[derive(Debug)]
pub(super) struct Computed {
    pub(super) at: Span,
    pub(super) called: String,
}

/// The lowering context of one body.
#[derive(Debug)]
pub(crate) struct Cx {
    pub(crate) module: ModuleId,
    pub(crate) body: BodyKind,
    pub(super) locals: Vec<Local>,
    /// Where the locals of the innermost lambda begin; those before it are around the lambda.
    inner: usize,
    /// The same of the innermost lambda that is kept: in a `let`, in data, or given to a `fn`.
    kept: usize,
    at_once: bool,
    /// Every read of a `var` around the innermost lambda that is kept.
    old: Vec<(String, Span)>,
    /// The statement being lowered, where something may be put before it.
    pub(super) stmt: Option<Span>,
    /// What is computed in the pattern of the `x.is(..)` that is being lowered, each with what is wrong with it.
    pub(super) asks: Option<Vec<(IrError, Computed)>>,
    /// What may be asked here of the run of a task.
    pub(super) of_run: OfRun,
    /// The functions and loops around this place, the outermost first, that take something of the law's trace: each by
    /// the name of what it takes.
    pub(super) visits: Vec<Visit>,
    /// In a `@post`: how many of the locals have a value before the body, those that `old(..)` may name.
    pub(super) before: Option<usize>,
}

/// What there is to ask of the run of a task: nothing where there is none, or where it may not hang on it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum OfRun {
    #[default]
    Nothing,
    /// In its key, which says whether there is a run: when it is due.
    Due,
    /// In its body.
    All,
}

/// What a function or a loop takes one after the other.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Visit {
    /// The steps or the states of the trace, by this name.
    Here(Name),
    /// Something that is made of them, and is none.
    Made,
}

impl Cx {
    pub(crate) fn new(module: ModuleId, body: BodyKind) -> Self {
        Cx {
            module,
            body,
            locals: Vec::new(),
            inner: 0,
            kept: 0,
            at_once: false,
            old: Vec::new(),
            stmt: None,
            asks: None,
            of_run: OfRun::Nothing,
            visits: Vec::new(),
            before: None,
        }
    }

    pub(crate) fn mark(&self) -> usize {
        self.locals.len()
    }

    pub(crate) fn pop_to(&mut self, mark: usize) {
        self.locals.truncate(mark);
    }

    /// Runs `f` for the body of a lambda, and forgets the locals it adds. Gives with it each read of a `var` around a
    /// lambda that is kept: it holds the value the `var` has where it is made.
    pub(super) fn in_lambda<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> (T, Vec<(String, Span)>) {
        let mark = self.mark();
        let at_once = std::mem::take(&mut self.at_once);
        let kept = if at_once { self.kept } else { mark };
        let around = (std::mem::replace(&mut self.inner, mark), std::mem::replace(&mut self.kept, kept));
        // What the lambda reads that is run at once, the one around it reads.
        let old = if at_once { Vec::new() } else { std::mem::take(&mut self.old) };
        let out = f(self);
        let found = if at_once { Vec::new() } else { std::mem::replace(&mut self.old, old) };
        (self.inner, self.kept) = around;
        self.pop_to(mark);
        (out, found)
    }

    /// The next lambda is an argument of a member of core, which has run it before anything else happens.
    pub(super) fn runs_the_next_lambda(&mut self) {
        self.at_once = true;
    }

    /// `name` is read at `at`.
    pub(super) fn reads(&mut self, name: &str, at: Span) {
        if self.is_var_before(name, at, self.kept) {
            self.old.push((name.to_string(), at));
        }
    }

    /// Refuses a lambda that writes a `var` around it: what it writes would be lost.
    pub(super) fn writes(&self, name: &str, at: Span) -> R<()> {
        if self.is_var_before(name, at, self.inner) {
            let what = format!("a lambda writes `{name}`, a `var` around it");
            return Err(IrError::error("E-PLACE-CAPTURE", at, what).with_note("a `for` loop may read and write it"));
        }
        Ok(())
    }

    fn is_var_before(&self, name: &str, word: Span, end: usize) -> bool {
        self.nth(name, word).is_some_and(|i| i < end && self.locals.get(i).is_some_and(|l| l.mutable))
    }

    /// `it` of an argument, `self` of a claim, or `result` of a `@post`. Gives what it is called behind this stage.
    pub(super) fn push_implicit(&mut self, name: &str, stands_in: Span) -> Name {
        let is = self.told_apart(name, stands_in);
        let name = name.to_string();
        self.locals.push(Local { name, is, mutable: false, ty: None, bound: stands_in, is_implicit: true });
        is
    }

    /// What a new local is called behind this stage: the template of a kind and a use of it do not see each other's
    /// locals, and there a name in a body is one local.
    pub(super) fn told_apart(&self, name: &str, word: Span) -> Name {
        if self.locals.iter().any(|l| l.name == name && l.bound.file != word.file) {
            return Name::new(&format!("${name}{}", self.locals.len()));
        }
        Name::new(name)
    }

    /// The local that `name`, the word at `word`, means: one of the same file, since a kind's template and a use of it
    /// do not see each other's.
    pub(super) fn local(&self, name: &str, word: Span) -> Option<&Local> {
        self.nth(name, word).and_then(|i| self.locals.get(i))
    }

    fn nth(&self, name: &str, word: Span) -> Option<usize> {
        self.locals.iter().rposition(|l| l.name == name && l.bound.file == word.file)
    }

    /// What the local that `name`, the word at `word`, means is called behind this stage.
    pub(super) fn called(&self, name: &str, word: Span) -> Name {
        self.local(name, word).map_or_else(|| Name::new(name), |l| l.is)
    }

    pub(crate) fn is_local(&self, name: &str, word: Span) -> bool {
        self.local(name, word).is_some()
    }

    /// Which of the parameters is a trace: `t.eventually(..)` is no member of another value.
    pub(super) fn traces(&mut self, params: &[Param]) {
        for x in params.iter().filter(|x| matches!(x.ty, Ty::Trace(_))) {
            self.locals.iter_mut().filter(|l| l.name == x.name).for_each(|l| l.ty = Some(x.ty.clone()));
        }
    }

    /// Write a type on the innermost local.
    pub(crate) fn type_last(&mut self, ty: &Ty) {
        if let Some(l) = self.locals.last_mut() {
            l.ty = Some(ty.clone());
        }
    }

    /// The place a changeable local names; `None` for a `let`, a parameter or a loop variable.
    pub(crate) fn place_root(&self, name: &str, word: Span) -> Option<PlaceRoot> {
        let l = self.local(name, word).filter(|l| l.mutable)?;
        Some(PlaceRoot::Local { name: l.is, ty: l.ty.clone() })
    }
}
