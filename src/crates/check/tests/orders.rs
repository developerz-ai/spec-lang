//! Where in a file a declaration stands says nothing: the programs with labels are read with their declarations in other
//! orders, and each is told the same.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_diag::Diag;
use spec_lang_ir::{LibPath, Program, Texts, load_texts, read_project};
use spec_lang_syntax::{FileId, Span, parse_file};
use spec_lang_world::Rng;
use std::path::{Path, PathBuf};

/// How many orders each program is read in, beside the one it is written in.
const ORDERS: u64 = 12;

/// The programs of the corpus and of `golden/` that say a label or a tenant.
fn programs() -> Vec<(PathBuf, Texts)> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let within = |dir: PathBuf| std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_dir());
    let mut dirs: Vec<PathBuf> =
        within(src.join("golden")).flat_map(within).chain(within(src.join("corpus"))).collect();
    dirs.sort();
    assert!(dirs.len() > 700, "found only {} programs", dirs.len());
    let texts = dirs.into_iter().filter_map(|dir| Some((read_project(&dir).ok()?, dir)));
    let has_labels =
        |texts: &Texts| texts.values().any(|t| ["@tenant", "@secret", "@pii"].iter().any(|n| t.contains(n)));
    texts.filter(|(texts, _)| has_labels(texts)).map(|(texts, dir)| (dir, texts)).collect()
}

/// `text` with its declarations in another order; the comments between them go.
fn mixed(text: &str, rng: &mut Rng) -> Option<String> {
    let file = parse_file(FileId(0), text).ok()?;
    let part = |span: Span| &text[span.lo as usize..span.hi as usize];
    let mut decls: Vec<&str> = file.decls.iter().map(|d| part(d.span)).collect();
    for i in (1..decls.len()).rev() {
        decls.swap(i, usize::try_from(rng.below(i as u64 + 1)).unwrap());
    }
    let uses = file.uses.iter().map(|u| part(u.span));
    Some(uses.chain(decls).collect::<Vec<_>>().join("\n\n"))
}

/// What is said of a program, without where: the code, the message, the text it stands at, its notes and its edits.
fn told(dir: &Path, texts: &Texts) -> Vec<String> {
    let mut said = match load_texts(dir, texts, &LibPath::for_project(dir)) {
        Err(failure) => failure.errors.iter().map(|d| format!("{} {}", d.code, d.message)).collect(),
        Ok(program) => match spec_lang_check::check(program) {
            Ok(_) => Vec::new(),
            Err(failure) => failure.errors.iter().map(|d| one(&failure.prog, d)).collect(),
        },
    };
    said.sort();
    said
}

fn one(p: &Program, d: &Diag) -> String {
    let mut ways: Vec<String> = d
        .alternatives
        .iter()
        .map(|a| format!("{}: {:?}", a.does, a.edits.iter().map(|e| &e.text).collect::<Vec<_>>()))
        .collect();
    ways.sort();
    // A place in the text is in brackets, at the end of a note.
    let notes: Vec<&str> = d.notes.iter().map(|n| n.rsplit_once(" (").map_or(n.as_str(), |(what, _)| what)).collect();
    let at = d.span.map(|s| p.snippet(s));
    format!("{} {} at {at:?}\n  {notes:?}\n  {ways:?}", d.code, d.message)
}

#[test]
fn the_order_of_the_declarations_changes_nothing_that_is_said() {
    let (mut read, mut wrong) = (0, Vec::new());
    for (dir, texts) in programs() {
        let first = told(&dir, &texts);
        for seed in 0..ORDERS {
            let mut rng = Rng::new(seed);
            let other: Option<Texts> =
                texts.iter().map(|(path, text)| Some((path.clone(), mixed(text, &mut rng)?))).collect();
            let Some(other) = other else { break };
            read += 1;
            let then = told(&dir, &other);
            if first != then {
                let only = |a: &[String], b: &[String]| -> String {
                    a.iter().filter(|x| !b.contains(x)).map(|x| format!("{x}\n")).collect()
                };
                wrong.push(format!(
                    "{}, order {seed}\nas written, and not then:\n{}then, and not as written:\n{}",
                    dir.display(),
                    only(&first, &then),
                    only(&then, &first)
                ));
                break;
            }
        }
    }
    assert!(read > 300, "{read} orders were read");
    assert!(wrong.is_empty(), "{} programs:\n{}", wrong.len(), wrong.join("\n"));
}
