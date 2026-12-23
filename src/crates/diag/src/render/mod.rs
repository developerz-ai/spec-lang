//! The two renderings of a [`Diag`](crate::Diag): text for people, JSON for agents.

mod json;
mod text;

use spec_lang_syntax::{SourceMap, Span};

/// A file, and the line and column where a span starts and ends.
type Range = (String, (u32, u32), (u32, u32));

fn range(map: &SourceMap, span: Span) -> Option<Range> {
    let f = map.get(span.file)?;
    Some((f.path.clone(), f.line_col(span.lo), f.line_col(span.hi)))
}
