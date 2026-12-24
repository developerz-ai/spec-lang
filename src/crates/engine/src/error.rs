//! Why evaluation stopped.

use crate::display::show_as;
use crate::interp::Interp;
use crate::value::{Failure, Value};
use crate::world::Held;
use spec_lang_diag::Diag;
use spec_lang_syntax::Span;
use std::rc::Rc;

/// Evaluation did not produce a value.
#[derive(Clone, Debug)]
pub enum Halt {
    /// A failure of the language (`fail E`, `Missing`, a guard): handled by
    /// `else`, reported by a rule as its refusal.
    Fail(Rc<Failure>),
    /// The engine stopped: a runtime type error, a broken claim, an overflow,
    /// an unsupported form. Never handled by `else`.
    Fatal(Box<Diag>),
    /// A test check did not hold (`assert`, `->`).
    Check(Box<Diag>),
    /// A `?hole` (`F-BLOCKED`) or a `foreign` body (`B-FOREIGN`) was
    /// reached: the check cannot run further here.
    Blocked(Box<Diag>),
    /// A task reached a second new step: it goes on from its journal, at a later choice. Never leaves `machine`.
    Paused,
    /// A task waits for runs that it called. It goes on when one ends, or at a time. Never leaves `machine`.
    Held(Box<Held>),
    /// The world stopped inside an outside call. Never leaves `machine`.
    Crashed,
    /// `eventually` or `within` of a trace that neither shows it nor rules it out. Only a law can end so.
    Unknown,
}

/// The failure of `m[k]`, `xs.first` and whatever else asks for what is not there.
pub const MISSING: &str = "Missing";

/// A `c[k]` that had no entry.
#[derive(Clone, Debug)]
pub struct Missed {
    pub at: Span,
    pub key: Value,
}

impl Missed {
    /// `` `stock[a]` has no entry for `Pen` ``.
    pub fn says(&self, it: &Interp<'_>) -> String {
        format!("`{}` has no entry for `{}`", it.source(self.at), show_as(it.prog, it.labels.at(self.at), &self.key))
    }
}

pub type Halted<T> = Result<T, Halt>;

impl Halt {
    pub fn fail(name: &str) -> Halt {
        Halt::Fail(Rc::new(Failure { name: name.to_string(), ty: None, data: Vec::new() }))
    }

    pub fn missing() -> Halt {
        Halt::fail(MISSING)
    }

    /// A form the engine does not run.
    pub fn unsupported(span: spec_lang_syntax::Span, form: impl std::fmt::Display) -> Halt {
        Diag::unsupported(span, form).into()
    }

    /// [`Halt::unsupported`] where no place is known; whoever asked adds it.
    pub fn unplaced(form: impl std::fmt::Display) -> Halt {
        Diag::new(spec_lang_diag::Severity::Error, "E-UNSUPPORTED", format!("unsupported: {form}")).into()
    }

    /// The value has another type than `what` asks for.
    pub fn untyped(span: spec_lang_syntax::Span, what: impl Into<String>) -> Halt {
        Diag::error("E-TYPE-MISMATCH", span, what).into()
    }

    /// What `Paused`, `Crashed` and `Unknown` are where nobody waits for them: a bug of the engine.
    pub fn escaped() -> Diag {
        let message = "a run stopped where nothing can take it up again, a bug of the interpreter";
        Diag::new(spec_lang_diag::Severity::Error, "E-RUNTIME", message)
    }

    /// A `?hole` was reached.
    pub fn hole(name: &str, span: spec_lang_syntax::Span) -> Halt {
        Halt::Blocked(Box::new(
            Diag::new(spec_lang_diag::Severity::Failure, "F-BLOCKED", format!("reached ?{name}")).with_span(span),
        ))
    }

    /// A call reached a `foreign` declaration `decl`: only a backend runs it.
    pub fn foreign(decl: &str, f: &spec_lang_ir::Foreign) -> Halt {
        Halt::Blocked(Box::new(
            Diag::new(
                spec_lang_diag::Severity::Blocked,
                "B-FOREIGN",
                format!("reached {decl}, which is {f}: only a backend runs it"),
            )
            .with_span(f.span)
            .with_expected("a body the interpreter runs", f.to_string())
            .with_note("card, Altitude is the form of the body: foreign evidence starts at assumed; a backend linked to the symbol checks it"),
        ))
    }
}

impl From<Diag> for Halt {
    fn from(d: Diag) -> Self {
        Halt::Fatal(Box::new(d))
    }
}
