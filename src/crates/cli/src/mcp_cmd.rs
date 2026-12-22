//! `spec-lang mcp`: the tools of `spec-lang-mcp` on the standard streams.

use crate::args::Args;
use spec_lang_cache::Store;
use std::io::{BufReader, stdin, stdout};

pub fn run(args: &[String]) -> Result<u8, String> {
    let args = Args::read(args, &["--no-cache"], &[])?;
    let (project, _) = args.project(0)?;
    let store = if args.has("--no-cache") { Store::Off } else { Store::of_user() };
    // The client went away, which is how it ends.
    let served = spec_lang_mcp::serve(project, store, BufReader::new(stdin()), stdout().lock());
    Ok(u8::from(served.is_err_and(|e| e.kind() != std::io::ErrorKind::BrokenPipe)))
}
