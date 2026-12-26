//! `spec-lang fmt`: `.slg` files in the one layout of spec-lang ([`format`]), and the `slg` fences of a Markdown file that is named.

use crate::args::Args;
use crate::render::emit;
use crate::sources::{Source, collect};
use spec_lang_syntax::{SourceFile, SourceMap, format};
use spec_lang_wire::shown;
use std::collections::BTreeMap;
use std::path::Path;

pub fn run(args: &Args<'_>) -> Result<u8, String> {
    let check = args.has("--check");
    format_all(sources(&args.words, check)?, check)
}

/// The texts under `paths`. Prose lays out its own examples: the fences of a Markdown file that is only met in a folder are
/// for `--check` alone.
fn sources(paths: &[&str], check: bool) -> Result<Vec<Source>, String> {
    if paths.is_empty() {
        return Err("missing <path>".into());
    }
    let named: Vec<String> = paths.iter().map(|p| shown(Path::new(p))).collect();
    let mut found = collect(paths)?;
    found.retain(|s| check || !is_markdown(&s.path) || named.contains(&s.path));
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
    let mut pages: BTreeMap<String, Bodies> = BTreeMap::new();
    for s in sources {
        let id = map.add(SourceFile::new(s.path.clone(), s.text.clone(), s.first_line));
        match format(id, &s.text) {
            Ok(new) if new == s.text => {}
            Ok(new) => {
                changed += 1;
                if !check && is_markdown(&s.path) {
                    let body = (s.text.lines().count(), new);
                    pages.entry(s.path.clone()).or_default().insert(s.first_line as usize - 1, body);
                } else if !check {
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
    for (page, bodies) in pages {
        put(&page, bodies).map_err(|e| format!("{page}: {e}"))?;
    }
    let verb = if check { "to format" } else { "formatted" };
    emit(&format!("fmt: {texts} texts, {changed} {verb}, {broken} do not parse\n"));
    Ok(u8::from(broken > 0 || check && changed > 0))
}

/// Fences that are laid out anew: how many lines stand before the first of each, how many it has, and its new text.
type Bodies = BTreeMap<usize, (usize, String)>;

/// Puts them into their page, where every other byte stays, and the ends of the lines are those of the page.
fn put(page: &str, bodies: Bodies) -> std::io::Result<()> {
    let old = std::fs::read_to_string(page)?;
    let mut lines = old.split_inclusive('\n');
    let (mut new, mut at) = (String::new(), 0);
    for (first, (count, body)) in bodies {
        let before: Vec<&str> = lines.by_ref().take(first - at).collect();
        let end = if before.last().is_some_and(|fence| fence.ends_with("\r\n")) { "\r\n" } else { "\n" };
        new.extend(before);
        new += &body.replace('\n', end);
        at = first + lines.by_ref().take(count).count();
    }
    new.extend(lines);
    std::fs::write(page, new)
}

fn is_markdown(path: &str) -> bool {
    Path::new(path).extension().is_some_and(|e| e == "md")
}
