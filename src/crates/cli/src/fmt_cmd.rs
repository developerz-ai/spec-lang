//! `spec-lang fmt`: `.slg` files in the one layout of spec-lang ([`format`]), and the `slg` fences of a Markdown file that is named.

use crate::args::Args;
use crate::render::emit;
use crate::sources::{Source, collect};
use spec_lang_syntax::{SourceFile, SourceMap, format};
use spec_lang_wire::shown;
use std::collections::BTreeMap;
use std::path::Path;
use std::rc::Rc;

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
    let mut pages: BTreeMap<String, (Rc<str>, Bodies)> = BTreeMap::new();
    for s in sources {
        let id = map.add(SourceFile::new(s.path.clone(), s.text.clone(), s.first_line));
        match format(id, &s.text) {
            Ok(new) if new == s.text => {}
            Ok(new) => {
                changed += 1;
                if !check && is_markdown(&s.path) {
                    let body = (s.text.lines().count(), new);
                    let (_, bodies) = pages.entry(s.path.clone()).or_insert_with(|| (s.file, Bodies::new()));
                    bodies.insert(s.first_line as usize - 1, body);
                } else if !check {
                    put(&s.path, &s.file, &new)?;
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
    for (path, (page, bodies)) in pages {
        put(&path, &page, &laid_out(&page, bodies))?;
    }
    let verb = if check { "to format" } else { "formatted" };
    emit(&format!("fmt: {texts} texts, {changed} {verb}, {broken} do not parse\n"));
    Ok(u8::from(broken > 0 || check && changed > 0))
}

/// Fences that are laid out anew: how many lines stand before the first of each, how many it has, and its new text.
type Bodies = BTreeMap<usize, (usize, String)>;

/// Gives a file this text for the one that was read, or leaves it alone when somebody has written to it since. One that is
/// named twice has it already. Between the look and the writing nobody can be kept out: no file system writes only where a
/// file holds what it held, and an editor asks for no lock.
fn put(path: &str, read: &str, new: &str) -> Result<(), String> {
    let at = |e: std::io::Error| format!("{path}: {e}");
    match std::fs::read_to_string(path).map_err(at)? {
        now if now == new => Ok(()),
        now if now == read => std::fs::write(path, new).map_err(at),
        _ => Err(format!("{path}: changed on disk since it was read")),
    }
}

/// The page with them in it, where every other byte stays, and the ends of the lines are those of the page.
fn laid_out(page: &str, bodies: Bodies) -> String {
    let mut lines = page.split_inclusive('\n');
    let (mut new, mut at) = (String::new(), 0);
    for (first, (count, body)) in bodies {
        let before: Vec<&str> = lines.by_ref().take(first - at).collect();
        let end = if before.last().is_some_and(|fence| fence.ends_with("\r\n")) { "\r\n" } else { "\n" };
        new.extend(before);
        new += &body.replace('\n', end);
        at = first + lines.by_ref().take(count).count();
    }
    new.extend(lines);
    new
}

fn is_markdown(path: &str) -> bool {
    Path::new(path).extension().is_some_and(|e| e == "md")
}

#[cfg(test)]
mod tests {
    use super::*;
    use spec_lang_wire::Scratch;

    /// Somebody saves between the reading and the writing: their text stays, whole.
    #[test]
    fn what_was_written_meanwhile_is_kept() {
        let dir = Scratch::new("fmt").unwrap();
        let fence = "```slg\nfn  f()->Int=1;\n```\n";
        for (name, text, now) in [
            ("page.md", format!("# T\n\n{fence}"), format!("# T\n\nOne line more.\n\n{fence}")),
            ("a.slg", "fn  f()->Int=1;\n".to_string(), "fn  f()->Int=2;\n".to_string()),
        ] {
            let path = dir.join(name);
            std::fs::write(&path, text).unwrap();
            let read = sources(&[path.to_str().unwrap()], false).unwrap();
            std::fs::write(&path, &now).unwrap();
            let said = format_all(read, false);
            assert_eq!(std::fs::read_to_string(&path).unwrap(), now);
            assert!(said.is_err_and(|why| why.ends_with("changed on disk since it was read")));
        }
    }
}
