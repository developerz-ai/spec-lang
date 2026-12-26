//! An edit that a diagnostic offers was tried: over every refused program of `src/golden`, each one mends what it is
//! offered for, and a program that was taken before is taken with it.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_cache::Store;
use spec_lang_diag::{Diag, Edit, Severity};
use spec_lang_syntax::SourceMap;
use spec_lang_testing::Config;
use spec_lang_verbs::test::Suite;
use spec_lang_verbs::{Overlay, Project};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// What a program is told before anything runs: each diagnostic, how it reads, and the files with its edits made, and
/// with those of each of its alternatives.
struct Told {
    said: Diag,
    reads: String,
    made: Vec<Overlay>,
}

fn told(project: &Project, edits: &Overlay) -> Vec<Told> {
    let all = |said: &[Diag], sources: &SourceMap| {
        let one = |d: &Diag| {
            let ways = [&d.edits].into_iter().chain(d.alternatives.iter().map(|a| &a.edits));
            let made = ways.filter(|edits| !edits.is_empty()).map(|edits| made(project, sources, edits)).collect();
            Told { said: d.clone(), reads: d.human(sources), made }
        };
        said.iter().map(one).collect()
    };
    match project.check_and_advise(edits, Config { jobs: 1, ..Config::default() }, &Store::Off) {
        Ok(loaded) => {
            let suite = Suite::of(loaded, false);
            all(&suite.warnings, &suite.loaded.program.prog.sources)
        }
        Err(stopped) => all(stopped.errors(), stopped.sources()),
    }
}

/// The files of the project with the edits made.
fn made(project: &Project, sources: &SourceMap, edits: &[Edit]) -> Overlay {
    let mut by_file: BTreeMap<_, Vec<&Edit>> = BTreeMap::new();
    edits.iter().for_each(|e| by_file.entry(e.span.file.0).or_default().push(e));
    let text = |mut edits: Vec<&Edit>| {
        let file = sources.get(edits[0].span.file).unwrap();
        edits.sort_by_key(|e| (e.span.lo, e.span.hi));
        let mut text = file.text.clone();
        edits.iter().rev().for_each(|e| text.replace_range(e.span.lo as usize..e.span.hi as usize, &e.text));
        (project.path_of(&file.path).unwrap(), Some(text))
    };
    by_file.into_values().map(text).collect()
}

fn dirs(dir: &Path) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    dirs.retain(|p| p.is_dir());
    dirs.sort();
    dirs
}

/// What stays of a diagnostic when the lines above it change.
fn is(d: &Diag) -> (&str, Option<&str>, &str) {
    (d.code, d.decl.as_deref(), &d.message)
}

#[test]
fn an_edit_that_is_offered_mends() {
    let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../golden");
    let (mut tried, mut wrong) = (0, Vec::new());
    for dir in dirs(&golden).iter().flat_map(|code| dirs(code)) {
        let Ok(project) = Project::open(&dir) else { continue };
        let before = told(&project, &Overlay::new());
        for (one, made) in before.iter().flat_map(|one| one.made.iter().map(move |made| (one, made))) {
            tried += 1;
            let after = told(&project, made);
            let count = |all: &[Told]| all.iter().filter(|t| is(&t.said) == is(&one.said)).count();
            let is_taken = |all: &[Told]| all.iter().all(|t| t.said.severity != Severity::Error);
            // A program that gets further can be told of what nobody came to before.
            if count(&after) >= count(&before) || is_taken(&before) && !is_taken(&after) {
                let after: String = after.iter().map(|t| t.reads.as_str()).collect();
                wrong.push(format!("{}: {}\n{after}", dir.display(), one.reads));
            }
        }
    }
    assert!(tried >= 10, "{tried} edits are offered");
    assert!(wrong.is_empty(), "{} of {tried} do not mend:\n{}", wrong.len(), wrong.join("\n"));
}
