//! The `pipe` library's runtime for Rust: the app's one rule with `@on(piped)` gets standard input and the words after
//! the program's name; what it wrote goes to standard output when it has ended well. Exit codes: 0 done, 1 refused,
//! 2 the input is no UTF-8.

use crate::rt::app::App;
use crate::rt::data::Data;
use crate::rt::program::Program;
use crate::rt::{R, Show, settle};
use std::io::{Read, Write};
use std::process::ExitCode;

pub fn main<P: Program>(app: &'static App<P>) -> ExitCode {
    let mut bytes = Vec::new();
    if let Err(e) = std::io::stdin().read_to_end(&mut bytes) {
        return refuse(&format!("standard input: {e}"), 2);
    }
    let Ok(input) = String::from_utf8(bytes) else { return refuse("standard input: not UTF-8", 2) };
    let words = std::env::args_os().skip(1).map(|w| w.into_string().map(Data::Text));
    let Ok(words) = words.collect::<Result<Vec<_>, _>>() else { return refuse("a word is not UTF-8", 2) };
    match run(app, input, words) {
        Ok(Ok(text)) => {
            // A stream that cannot take it (a closed pipe) has no one left to tell.
            let mut out = std::io::stdout();
            let _ = out.write_all(text.as_bytes()).and_then(|()| out.flush());
            ExitCode::SUCCESS
        }
        Ok(Err(refusal)) => refuse(&refusal, 1),
        Err(halt) => refuse(&halt.message(), 1),
    }
}

/// What the rule wrote, or how it refused.
fn run<P: Program>(app: &App<P>, input: String, words: Vec<Data>) -> R<Result<String, String>> {
    let Some(rule) = app.rules.iter().find(|r| r.triggers.iter().any(|t| t.library == "pipe" && t.name == "piped"))
    else {
        return Ok(Err(format!("app {}: no rule has @on(piped)", app.name)));
    };
    let mut m = P::start()?;
    let (input, words) = (Data::Text(input), Data::List(words));
    if let Err(refusal) = settle((rule.call)(&mut m, &[Some(&input), Some(&words)]))? {
        return Ok(Err(refusal.show().trim_start_matches("fail ").to_owned()));
    }
    let written = app.read("out", "text").map(|r| (r.read)(&mut m)).transpose()?;
    Ok(Ok(match written {
        Some(Data::Text(t)) => t,
        _ => String::new(),
    }))
}

fn refuse(message: &str, code: u8) -> ExitCode {
    let _ = std::io::stderr().write_all(format!("error: {message}\n").as_bytes());
    ExitCode::from(code)
}
