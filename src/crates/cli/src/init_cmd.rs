//! `spec-lang init`: a new project, and what to type next.

use crate::args::Args;
use crate::render::emit;
use spec_lang_verbs::build::Target;
use spec_lang_verbs::init::{Asked, Made, init};
use spec_lang_wire::{shown, typed};
use std::path::Path;

pub fn run(args: &Args<'_>) -> Result<u8, String> {
    let dir = match args.words.as_slice() {
        [] => ".",
        [dir] => dir,
        [_, extra, ..] => return Err(format!("unexpected argument {extra:?}")),
    };
    let app = match (args.value("--app"), args.value("--target")) {
        (None, None) => None,
        (None, Some(_)) => return Err("--target is the language of an app: it goes with --app cli".into()),
        (Some("cli"), target) => Some(Target::named(target.unwrap_or("ts"))?),
        (Some(other), _) => return Err(format!("there is no example of an app for {other:?}: one of cli")),
    };
    let ci = match args.value("--ci") {
        None => false,
        Some("github") => true,
        Some(other) => return Err(format!("there is no workflow for {other:?}: one of github")),
    };
    match init(Path::new(dir), Asked { app, ci }) {
        Ok(made) => {
            emit(&said(dir, &made));
            Ok(0)
        }
        Err(why) => {
            eprintln!("error: {why}");
            Ok(1)
        }
    }
}

/// The files, and what to do with them.
fn said(dir: &str, made: &Made) -> String {
    let mut out = String::new();
    for file in made.files.iter().filter(|f| !f.kept) {
        out += &format!("{:<28} {}\n", shown(&file.path), file.is);
    }
    for file in made.files.iter().filter(|f| f.kept) {
        out += &format!("{:<28} yours, kept as it is\n", shown(&file.path));
    }
    out += "\nNext\n";
    if dir != "." {
        out += &format!("  cd {}\n", typed(dir));
    }
    out += "  spec-lang test                 run its examples and tests, try to break its laws\n";
    if made.example {
        out += "  spec-lang view cards.join      read a rule, and what checks it\n";
    }
    if let Some(app) = &made.app {
        out += &format!("  spec-lang build                print {app} into out/\n");
    }
    out += "  spec-lang explain 1            the language, in ten small lessons\n";
    if made.example {
        out += "\nThen take the line `@guard(from != to else SameCard)` out of cards.slg and test again: the test still\n\
                passes, and the law finds what nobody asked.\n";
    }
    out
}
