//! `spec-lang init`: a new project, and what to type next.

use crate::args::Args;
use crate::render::emit;
use spec_lang_verbs::build::Target;
use spec_lang_verbs::init::{Made, init};
use std::path::Path;

pub fn run(args: &Args<'_>) -> Result<u8, String> {
    let dir = match args.words.as_slice() {
        [] => ".",
        [dir] => dir,
        [_, extra, ..] => return Err(format!("unexpected argument {extra:?}")),
    };
    let target = match (args.value("--app"), args.value("--target")) {
        (None, None) => None,
        (None, Some(_)) => return Err("--target is the language of an app: it goes with --app cli".into()),
        (Some("cli"), target) => Some(Target::named(target.unwrap_or("ts"))?),
        (Some(other), _) => return Err(format!("there is no example of an app for {other:?}: one of cli")),
    };
    match init(Path::new(dir), target) {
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
    let is = |file: &str| match file {
        "cards.slg" => "a program: two rules, a law, a test",
        "app.slg" => "its app: which rules a shell can call",
        "AGENTS.md" => "how a model works on it",
        ".gitignore" => "out/, where `build` prints",
        _ => "says that this directory is the project",
    };
    let mut out = String::new();
    for (paths, kept) in [(&made.written, ""), (&made.kept, "yours, kept as it is; for ")] {
        for path in paths {
            let file = path.file_name().unwrap_or_default().to_string_lossy();
            out += &format!("{:<28} {kept}{}\n", path.display(), is(&file));
        }
    }
    out += "\nNext\n";
    if dir != "." {
        out += &format!("  cd {dir}\n");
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
