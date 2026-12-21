//! Syntax diagnostics.

use crate::span::{SourceMap, Span};
use std::fmt;

/// Which stage refused the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiagKind {
    Lex,
    Parse,
}

/// One syntax error at one place. Rendered as `path:line:col: message`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub kind: DiagKind,
    pub span: Span,
    /// `expected <what>, found <what>`, or what is wrong with a character.
    pub message: String,
    /// The nearest legal form, in words.
    pub help: Option<String>,
    /// What to replace, by what, to get that form: given only when the
    /// parser has read the declaration with it and the error was gone.
    pub edits: Vec<(Span, String)>,
}

impl Diagnostic {
    pub fn lex(span: Span, message: impl Into<String>) -> Self {
        Diagnostic { kind: DiagKind::Lex, span, message: message.into(), help: None, edits: Vec::new() }
    }

    pub fn parse(span: Span, message: impl Into<String>) -> Self {
        Diagnostic { kind: DiagKind::Parse, span, message: message.into(), help: None, edits: Vec::new() }
    }

    pub fn with_help(mut self, help: impl Into<String>) -> Self {
        self.help = Some(help.into());
        self
    }

    pub fn render(&self, map: &SourceMap) -> String {
        format!("{}: {}", map.location(self.span), self)
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.kind {
            DiagKind::Lex => write!(f, "cannot read: {}", self.message)?,
            DiagKind::Parse => write!(f, "does not parse: {}", self.message)?,
        }
        self.help.iter().try_for_each(|h| write!(f, "; {h}"))
    }
}

impl std::error::Error for Diagnostic {}
