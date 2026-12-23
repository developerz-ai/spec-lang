//! The one layout of spec-lang.
//!
//! [`format`] prints a text as every spec-lang text is printed: two spaces a
//! level, at most 100 columns, ASCII operators. The layout follows from the
//! words alone. Of the author's own layout two things count: an empty line
//! between two statements, declarations or comments stays (one of them), and
//! a comma after the last item of a list keeps it at one item per line.
//!
//! Three laws, tested on every text of this repository (`tests/format.rs`)
//! and on the same texts laid out at random (`tests/mutants.rs`): formatting
//! twice changes nothing more, the parsed tree is the same, and so are the
//! words and the comments, in order; only that last comma may be added.

mod decl;
mod doc;
mod expr;
mod list;
mod source;
mod stmt;

use crate::diag::Diagnostic;
use crate::parser::read;
use crate::span::FileId;
use source::Source;

/// `src` in the one layout, or every error of a text that does not parse.
pub fn format(file: FileId, src: &str) -> Result<String, Vec<Diagnostic>> {
    let read = read(file, src, true);
    if !read.errors.is_empty() {
        return Err(read.errors);
    }
    let words = Source::new(src, &read.toks, &read.file.comments);
    Ok(doc::print(&Formatter { words, level: 0, in_unit: false }.file(&read.file)))
}

/// Turns the tree into a [`doc::Doc`], taking the words as it meets them.
struct Formatter<'a> {
    words: Source<'a>,
    /// How many declarations are open around this one.
    level: usize,
    /// Inside the `[ ]` of a unit, `9.81[m/s²]`, where operators stand close.
    in_unit: bool,
}
