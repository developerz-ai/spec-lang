//! `spec-lang lsp`: a server of the Language Server Protocol 3.17 on standard input and output.
//!
//! * `server`: the methods, and what the server says it can do;
//! * `workspace`: the open documents and the project each belongs to;
//! * `state`: what is known of a project: the program as it was when it last loaded, the errors of now, how its checks do;
//! * `view`: where a place of that program is in the text of now;
//! * `place`: a byte of a text and the line and UTF-16 unit an editor calls it by;
//! * `checks`: the checks of a program that was opened or saved, run beside the server;
//! * `nodes`: the tree of a text, as one kind of node;
//! * `panel`: what only an editor with a place for checks is told;
//! * `diagnose`, `act`, `navigate`, `calls`, `complete`, `signature`, `colour`, `hint`, `lens`, `outline`, `shape`: the answers.
//!
//! A document is what the editor has, not what is on disk. While it does not load, questions are answered from the
//! program before, for the places that are still the same.

mod act;
mod calls;
mod checks;
mod colour;
mod complete;
mod diagnose;
mod frame;
mod hint;
mod lens;
mod navigate;
mod nodes;
mod outline;
mod panel;
mod place;
mod server;
mod shape;
mod signature;
mod state;
mod uri;
mod view;
mod workspace;

use server::Server;
use spec_lang_cache::Store;
use spec_lang_wire::{Json, rpc};
use std::io::{self, BufRead, Write};
use std::sync::mpsc::channel;

/// Serve until the client says `exit`, `input` ends or nobody reads `output`. True when the client said `shutdown`
/// before, as it must.
pub fn serve(store: Store, input: impl BufRead + Send + 'static, mut output: impl Write) -> io::Result<bool> {
    // The messages of the client, and those the checks send when they have found something. `None` is the end.
    let (tell, messages) = channel();
    let mut server = Server::new(store, tell.clone());
    std::thread::spawn(move || {
        let all = frame::Messages(input).map(Some).chain([None]);
        // Nobody hears it once the server has ended.
        all.map(|message| tell.send(message)).take_while(Result::is_ok).for_each(drop);
    });
    let send = |message: &Json| frame::write(&mut output, &message.to_string());
    rpc::serve(&mut server, messages.into_iter().map_while(|message| message), send)?;
    Ok(server.was_shut_down())
}
