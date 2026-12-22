//! `spec-lang lsp`: the language server of `spec-lang-lsp` on the standard streams.

use crate::args::Args;
use spec_lang_cache::Store;
use std::io::{BufReader, stdin, stdout};

pub fn run(args: &[String]) -> Result<u8, String> {
    // `--stdio` is what editors add to say how they talk to a server; there is no other way here.
    let args = Args::read(args, &["--no-cache", "--stdio"], &[])?;
    if let Some(extra) = args.words.first() {
        return Err(format!("unexpected argument {extra:?}: the editor says which files are open"));
    }
    let store = if args.has("--no-cache") { Store::Off } else { Store::of_user() };
    let shut_down = spec_lang_lsp::serve(store, BufReader::new(stdin()), stdout().lock());
    Ok(u8::from(!shut_down.unwrap_or(false)))
}
