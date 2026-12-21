//! `spec-lang fmt`: `.slg` files in the one layout of spec-lang ([`format`]).

use crate::output::emit;
use crate::sources::{Source, collect};
use spec_lang_syntax::{SourceFile, SourceMap, format};
use std::path::Path;

const USAGE: &str = "usage: spec-lang fmt [--check] <path>...";

pub fn run(args: &[String]) -> u8 {
    let (flags, paths): (Vec<_>, Vec<_>) = args.iter().cloned().partition(|a| a.starts_with("--"));
    let check = !flags.is_empty();
    let found = match flags.iter().find(|f| *f != "--check") {
        Some(f) => Err(format!("unknown flag {f}\n{USAGE}")),
        None => sources(&paths, check),
    };
    match found.and_then(|sources| format_all(sources, check)) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e}");
            2
        }
    }
}

/// The texts under `paths`. Only `--check` reads the fences of Markdown files: prose lays out its own examples.
fn sources(paths: &[String], check: bool) -> Result<Vec<Source>, String> {
    if paths.is_empty() {
        return Err(format!("missing <path>\n{USAGE}"));
    }
    if let Some(p) = paths.iter().find(|p| !check && is_markdown(p) && Path::new(p).is_file()) {
        return Err(format!("{p}: fmt rewrites .slg files; it checks the fences of a Markdown file with --check"));
    }
    let mut found = collect(paths)?;
    found.retain(|s| check || !is_markdown(&s.path));
    if found.is_empty() {
        return Err(format!("nothing to format under {}", paths.join(" ")));
    }
    Ok(found)
}

/// Rewrite each text that has another layout, or only name it. A text that
/// does not parse stays as it is, and the others are formatted all the same.
fn format_all(sources: Vec<Source>, check: bool) -> Result<u8, String> {
    let mut map = SourceMap::new();
    let (texts, mut changed, mut broken) = (sources.len(), 0, 0);
    for s in sources {
        let id = map.add(SourceFile::new(s.path.clone(), s.text.clone(), s.first_line));
        match format(id, &s.text) {
            Ok(new) if new == s.text => {}
            Ok(new) => {
                changed += 1;
                if !check {
                    std::fs::write(&s.path, new).map_err(|e| format!("{}: {e}", s.path))?;
                }
                let line = if is_markdown(&s.path) { format!(":{}", s.first_line) } else { String::new() };
                emit(&format!("{}{line}\n", s.path));
            }
            Err(errors) => {
                broken += 1;
                errors.iter().for_each(|e| eprintln!("{}", e.render(&map)));
            }
        }
    }
    let verb = if check { "to format" } else { "formatted" };
    emit(&format!("fmt: {texts} texts, {changed} {verb}, {broken} do not parse\n"));
    Ok(u8::from(broken > 0 || check && changed > 0))
}

fn is_markdown(path: &str) -> bool {
    Path::new(path).extension().is_some_and(|e| e == "md")
}
