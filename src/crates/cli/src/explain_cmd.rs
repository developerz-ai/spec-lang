//! `spec-lang explain`: a code, a word or a lesson, with programs.

use crate::args::Args;
use crate::render::{self, emit, tell};
use spec_lang_verbs::explain::{explain, lesson_file};
use std::io::Write;
use std::path::Path;

pub fn run(args: &Args<'_>) -> Result<u8, String> {
    let topic = match args.words.as_slice() {
        [] => None,
        [topic] => Some(*topic),
        [_, extra, ..] => return Err(format!("unexpected argument {extra:?}")),
    };
    if args.has("--write") {
        let (file, text) = topic.and_then(lesson_file).ok_or("--write goes with the number of a lesson")?;
        return Ok(match std::fs::File::create_new(file).and_then(|mut f| f.write_all(text.as_bytes())) {
            Ok(()) => {
                emit(&format!("{file}\n\n`spec-lang test {file}` runs it\n"));
                0
            }
            Err(e) => {
                eprintln!("error: {file}: {e}");
                1
            }
        });
    }
    match explain(topic, Path::new(".")) {
        Ok(page) if args.has("--json") => emit(&format!("{}\n", page.json())),
        Ok(page) => tell(&render::page(&page)),
        Err(why) => {
            eprintln!("error: {why}");
            return Ok(1);
        }
    }
    Ok(0)
}
