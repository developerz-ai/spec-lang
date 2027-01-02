//! Diagnostics for agents first: one read says where, what, and what to do.
//!
//! Every stage (parse, check, lint, test) reports a [`Diag`]. It carries a
//! stable code (registry: `codes.md` in this crate, checked by a unit test),
//! the span, the declaration it is in (`todo.board.done`) and the place
//! inside it (`guard[1]`), expected and found in spec-lang terms, and the
//! edits that would fix it: one [`Edit`] list when the fix is mechanical,
//! several [`Alternative`]s when the fix is a question.
//!
//! Beyond these, a diagnostic carries what the contract of
//! `docs/idea/07-agent-loop.md` asks for and its stage knows: the input, the
//! counterexample, the fixes that were run, the lesson ([`contract`]). A field nobody filled is not printed.
//!
//! [`Diag::human`] renders rustc-style with a source line and carets;
//! [`Diag::json`] renders one JSON object, same content.

pub mod contract;
mod elsewhere;
mod render;
mod saw;
mod teach;

use contract::{Cost, Counterexample, Fix};
pub use elsewhere::{Elsewhere, all_elsewhere, idea_elsewhere, member_elsewhere, name_elsewhere};
pub use saw::{Saw, Seen, Was};
use spec_lang_syntax::{Diagnostic, Span};
pub use teach::{Lesson, family, lesson, word, words};

/// Error, warning, a failed check, or a blocked one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
    /// A test, case, property or law that did not hold.
    Failure,
    /// A check that could not run to the end here: it reached a `foreign`
    /// body only a backend can run.
    Blocked,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Failure => "failure",
            Severity::Blocked => "blocked",
        }
    }
}

/// Replace the text of `span` with `text`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    pub span: Span,
    pub text: String,
}

/// One answer to a question: what it does, and its edits. A proposal: nobody
/// has run it, unlike a [`Fix`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alternative {
    pub does: String,
    pub edits: Vec<Edit>,
    /// Whoever looks for what mends a red check tries this first. Then it is a [`Fix`], or it is offered to nobody.
    pub is_guess: bool,
}

/// How much one run may take.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Limit {
    /// Evaluation steps.
    Steps,
    /// Evaluations inside each other.
    Depth,
    /// Deliveries and attempts that follow one call.
    Turns,
    /// The bytes of a text, the items of a collection, the parts of a value.
    Size,
    /// What the steps of a trace hold.
    Kept,
}

impl Limit {
    pub const ALL: [Limit; 5] = [Limit::Steps, Limit::Depth, Limit::Turns, Limit::Size, Limit::Kept];

    pub fn as_str(self) -> &'static str {
        match self {
            Limit::Steps => "steps",
            Limit::Depth => "depth",
            Limit::Turns => "turns",
            Limit::Size => "size",
            Limit::Kept => "kept",
        }
    }
}

/// One diagnostic. Build with [`Diag::error`] and friends, then the `with_*` methods.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diag {
    pub severity: Severity,
    /// Stable code from `codes.md`.
    pub code: &'static str,
    pub message: String,
    pub span: Option<Span>,
    /// The declaration, dotted: `todo.board.done`.
    pub decl: Option<String>,
    /// Where inside the declaration: `guard[1]`, `case[2]`, `body.stmt[3]`.
    pub at: Option<String>,
    pub expected: Option<String>,
    pub found: Option<String>,
    /// What made an `assert` false, besides `expected` and `found`.
    pub saw: Vec<Saw>,
    /// The mechanical fix, if there is exactly one.
    pub edits: Vec<Edit>,
    /// The possible fixes, when there are several (an `E-OPEN` question).
    pub alternatives: Vec<Alternative>,
    /// The failing input, as a call: `accept(#1, t: t1)`.
    pub input: Option<String>,
    pub counterexample: Option<Counterexample>,
    /// Fixes that were run, the best first. None of them weakens the program.
    pub fixes: Vec<Fix>,
    /// The whole declaration with the first of them made, for whoever has come to this error before.
    pub whole: Option<String>,
    /// The run that fails, line by line, for whoever has come to it more than once.
    pub steps: Option<String>,
    /// The tempting wrong one: it turns the check green by asking for less.
    pub refused: Option<Fix>,
    pub cost: Option<Cost>,
    pub lesson: Option<Lesson>,
    /// The section of `lessons.md` that it is taught by, where that of its code is about something else:
    /// `E-OPEN/retry-step`.
    pub about: Option<&'static str>,
    /// Declarations and checks that fail for the same reason, reported here only.
    pub related: Vec<String>,
    /// Further facts, one per line: a counterexample, a seed, a state diff.
    pub notes: Vec<String>,
    /// The limit of the toolchain that ended the run. How it would have ended nobody knows, and whoever runs it again comes
    /// to the limit again. Whoever asks for one asks this, never the message.
    pub limit: Option<Limit>,
}

impl Diag {
    pub fn new(severity: Severity, code: &'static str, message: impl Into<String>) -> Self {
        Diag {
            severity,
            code,
            message: message.into(),
            span: None,
            decl: None,
            at: None,
            expected: None,
            found: None,
            saw: Vec::new(),
            edits: Vec::new(),
            alternatives: Vec::new(),
            input: None,
            counterexample: None,
            fixes: Vec::new(),
            whole: None,
            steps: None,
            refused: None,
            cost: None,
            lesson: None,
            about: None,
            related: Vec::new(),
            notes: Vec::new(),
            limit: None,
        }
    }

    /// Of a run that this limit has ended.
    pub fn with_limit(mut self, limit: Limit) -> Self {
        self.limit = Some(limit);
        self
    }

    pub fn error(code: &'static str, span: Span, message: impl Into<String>) -> Self {
        Diag::new(Severity::Error, code, message).with_span(span)
    }

    pub fn warning(code: &'static str, span: Span, message: impl Into<String>) -> Self {
        Diag::new(Severity::Warning, code, message).with_span(span)
    }

    /// Whether it is about a note: that there is none of this name, where it stands, what it is given.
    pub fn is_of_a_note(&self) -> bool {
        self.code.split('-').nth(1) == Some("NOTE")
    }

    /// A form the toolchain does not implement: never a silent wrong answer.
    pub fn unsupported(span: Span, what: impl std::fmt::Display) -> Self {
        Diag::error("E-UNSUPPORTED", span, format!("unsupported: {what}"))
    }

    /// A file that cannot be read.
    pub fn load(message: impl Into<String>) -> Self {
        Diag::new(Severity::Error, "E-LOAD", message)
    }

    /// A syntax error from the parser.
    pub fn syntax(d: &Diagnostic) -> Self {
        let code = match d.kind {
            spec_lang_syntax::diag::DiagKind::Lex => "E-PARSE-LEX",
            spec_lang_syntax::diag::DiagKind::Parse => "E-PARSE",
        };
        let mut out = Diag::error(code, d.span, d.message.clone());
        if let Some((exp, found)) = d.message.strip_prefix("expected ").and_then(|m| m.split_once(", found ")) {
            out.expected = Some(exp.to_string());
            out.found = Some(found.to_string());
        }
        out.notes.extend(d.help.clone());
        out.edits.extend(d.edits.iter().map(|(span, text)| Edit { span: *span, text: text.clone() }));
        out
    }

    pub fn with_span(mut self, span: Span) -> Self {
        self.span = Some(span);
        self
    }

    pub fn with_decl(mut self, decl: impl Into<String>) -> Self {
        self.decl = Some(decl.into());
        self
    }

    pub fn with_at(mut self, at: impl Into<String>) -> Self {
        self.at = Some(at.into());
        self
    }

    pub fn with_expected(mut self, expected: impl Into<String>, found: impl Into<String>) -> Self {
        self.expected = Some(expected.into());
        self.found = Some(found.into());
        self
    }

    /// The two sides of a check, as a reader gets them. What makes them differ may be a value nobody is shown.
    pub fn with_sides(self, expected: impl Into<String>, found: impl Into<String>) -> Self {
        let (expected, found) = (expected.into(), found.into());
        let hidden = expected == found;
        let d = self.with_expected(expected, found);
        if hidden { d.with_note("they differ in what is not shown") } else { d }
    }

    pub fn with_edit(mut self, span: Span, text: impl Into<String>) -> Self {
        self.edits.push(Edit { span, text: text.into() });
        self
    }

    pub fn with_alternative(mut self, does: impl Into<String>, edits: Vec<Edit>) -> Self {
        self.alternatives.push(Alternative { does: does.into(), edits, is_guess: false });
        self
    }

    pub fn with_guess(mut self, does: impl Into<String>, edit: Edit) -> Self {
        self.alternatives.push(Alternative { does: does.into(), edits: vec![edit], is_guess: true });
        self
    }

    pub fn guess(&self) -> Option<&Alternative> {
        self.alternatives.iter().find(|a| a.is_guess)
    }

    pub fn take_guess(&mut self) -> Option<Alternative> {
        let at = self.alternatives.iter().position(|a| a.is_guess)?;
        Some(self.alternatives.remove(at))
    }

    /// Whether mending one mends the other: the same thing is wrong at the same place, whoever ran into it. A refuted
    /// claim (`F-`) is refuted in its own way each time.
    pub fn has_the_cause_of(&self, other: &Diag) -> bool {
        !self.code.starts_with("F-")
            && self.span.is_some()
            && (self.code, self.span, &self.message) == (other.code, other.span, &other.message)
    }

    pub fn with_note(mut self, note: impl Into<String>) -> Self {
        self.notes.push(note.into());
        self
    }

    /// The lesson it has is that of the case `about` of its code, `E-OPEN/retry-step`.
    pub fn about(mut self, about: &'static str) -> Self {
        self.about = Some(about);
        self
    }

    /// Add its lesson, if there is one.
    pub fn taught(mut self) -> Self {
        self.lesson = lesson(self.about.unwrap_or(self.code));
        self
    }

    /// Fill the declaration path if it is not set yet.
    pub fn in_decl(mut self, decl: &str) -> Self {
        if self.decl.is_none() {
            self.decl = Some(decl.to_string());
        }
        self
    }
}

impl std::fmt::Display for Diag {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}[{}]: {}", self.severity.as_str(), self.code, self.message)
    }
}

impl std::error::Error for Diag {}

/// Every code in `codes.md`, for the registry test and for tools.
pub const CODES: &str = include_str!("../codes.md");

#[cfg(test)]
mod tests;
