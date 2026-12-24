//! `spec-lang mcp`: the verbs as tools of a Model Context Protocol server. One JSON-RPC message a line on standard
//! input, one a line on standard output, and nothing else there.
//!
//! * `protocol`: the messages of both eras of the protocol, checked against the published schemas of the versions
//!   `2026-07-28` (each request says its version) and `2025-11-25` (a handshake says it once);
//! * `tools`: what each tool takes and does; the sessions, which live as long as the process;
//! * `say`, `lay`: a reply as a text for a model: nothing it can do without, and the call that mends what is wrong;
//! * `kept`: what a reply speaks of by a handle: the next page, a fix;
//! * `resources`, `prompts`: what a client reads by an address, and what a person begins with.

mod kept;
mod lay;
mod prompts;
mod protocol;
mod resources;
mod say;
mod schema;
mod tools;

use protocol::Server;
use spec_lang_cache::Store;
use spec_lang_wire::{Json, rpc};
use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use tools::Tools;

/// Serve the project in `dir` until `input` ends or nobody reads `output`.
pub fn serve(
    dir: PathBuf,
    store: Store,
    input: impl BufRead + Send + 'static,
    mut output: impl Write,
) -> io::Result<()> {
    let lines = input.split(b'\n').map_while(Result::ok).map(|line| String::from_utf8_lossy(&line).into_owned());
    let messages = lines.filter(|line| !line.trim().is_empty());
    let send = |message: &Json| {
        writeln!(output, "{message}")?;
        output.flush()
    };
    rpc::serve(&mut Server::new(Tools::new(dir, store)), messages, send)
}
