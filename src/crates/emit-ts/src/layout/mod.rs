//! The layout of printed TypeScript: the text the printer wrote, read back as a tree and laid out in lines of at
//! most 120 columns, as `biome format` with the project's `biome.json` lays it out. `token.rs` and `parse*.rs`
//! read it, `stmt.rs` and the modules beside it turn the tree into a document, `print.rs` prints that.

mod assign;
mod call;
mod chain;
mod doc;
mod expr;
mod parse;
mod parse_expr;
mod print;
mod stmt;
#[cfg(test)]
mod tests;
mod token;
mod tree;
mod ty;

/// The `lineWidth` of the project's `biome.json`.
const WIDTH: usize = 120;

/// A TypeScript module, laid out; why not, when it is not one this printer writes.
pub fn typescript(text: &str) -> Result<String, String> {
    let once = lay_out(text)?;
    // An object whose first property stands on its own line stays open when it is read again, and one that broke is
    // such an object now: what is laid out is laid out until nothing moves.
    let twice = lay_out(&once)?;
    if twice == once { Ok(once) } else { lay_out(&twice) }
}

fn lay_out(text: &str) -> Result<String, String> {
    let module = parse::module(text)?;
    Ok(print::print(&stmt::module(&module), WIDTH))
}
