//! The `slow` library's runtime for Rust: somebody who takes their time.

use crate::rt::Int;
use crate::rt::data::Data;
use crate::rt::live::Key;
use std::fs::OpenOptions;
use std::io::Write;
use std::thread;
use std::time::Duration;

/// The answer to a call, or nothing when it is lost.
pub fn call(name: &str, key: &Key, args: Vec<Data>) -> Option<Data> {
    let [asked, Data::Int(ms)] = args.as_slice() else { return None };
    let key = &key.run;
    log(&format!("ask {name} {key} {ms} {}\n", said(asked)));
    thread::sleep(Duration::from_millis(u64::try_from(ms.unsigned_abs()).unwrap_or(u64::MAX)));
    log(&format!("end {name} {key}\n"));
    match asked {
        _ if *ms < 0 => None,
        Data::Text(word) => Some(Data::Text(format!("{word}!"))),
        Data::List(words) => {
            let letters = words.iter().map(|w| if let Data::Text(w) = w { w.chars().count() } else { 0 });
            let count = |n: usize| Data::Int(Int::try_from(n).unwrap_or(0));
            Some(Data::Record(vec![("words", count(words.len())), ("letters", count(letters.sum()))]))
        }
        _ => None,
    }
}

/// What is asked, as the log has it: a word, or several with a space between them.
fn said(asked: &Data) -> String {
    match asked {
        Data::Text(word) => word.to_string(),
        Data::List(words) => words.iter().map(said).collect::<Vec<_>>().join(" "),
        _ => String::new(),
    }
}

/// A line of its own, whoever else writes at the time.
fn log(line: &str) {
    let Some(path) = std::env::var_os("SLOW_LOG") else { return };
    let written =
        OpenOptions::new().create(true).append(true).open(&path).and_then(|mut f| f.write_all(line.as_bytes()));
    if let Err(why) = written {
        eprintln!("{}: {why}", path.display());
    }
}
