//! A name that nobody knows, in the place of one that means something, in any program: that is told, and nothing that
//! follows from it. The rest of the body and of the program is looked at all the same, so what followed would show.

#![allow(clippy::panic, clippy::unwrap_used)]

use spec_lang_diag::Diag;
use spec_lang_ir::{NameTarget, Program};
use spec_lang_syntax::Span;
use spec_lang_verbs::{Overlay, Project};
use spec_lang_world::{Rng, seed_for};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Names a program, unless `SPEC_LANG_NAMES` says how many.
const NAMES: usize = 6;

fn programs() -> Vec<PathBuf> {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let all = std::fs::read_dir(corpus).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_dir());
    let mut all: Vec<PathBuf> = all.collect();
    all.sort();
    assert!(all.len() > 200, "found only {} programs", all.len());
    all
}

/// The names in the program's own files that stand for something declared elsewhere: not where it is declared.
fn uses(p: &Program) -> Vec<Span> {
    let own: Vec<_> = p.modules.iter().filter(|m| m.library.is_none()).filter_map(|m| m.ast.as_ref()).collect();
    let is_own = |at: Span| own.iter().any(|ast| ast.span.file == at.file);
    let is_use = |n: &&spec_lang_ir::NameUse| match n.to {
        NameTarget::Decl(d) => p.info(d).name_span != n.span,
        NameTarget::Local(bound) => bound != n.span,
        NameTarget::Variant(t, _) => !p.ty(t).info.span.meets(n.span),
        NameTarget::Op(_) => true,
        NameTarget::Module(_) => false,
    };
    p.names.iter().filter(is_use).map(|n| n.span).filter(|at| is_own(*at)).collect()
}

/// What is wrong beside the one mistake, for `count` names of the program in `dir`, and how many were asked.
fn beside(dir: &Path, count: usize) -> (usize, Vec<String>) {
    let project = Project::open(dir).unwrap();
    let loaded = project.check(&Overlay::new()).unwrap_or_else(|e| panic!("{}: {:?}", dir.display(), e.errors()));
    let p = &loaded.program.prog;
    let all = uses(p);
    let mut rng = Rng::new(seed_for(0, &dir.file_name().unwrap().to_string_lossy(), 0));
    let mut wrong = Vec::new();
    for _ in 0..count.min(all.len()) {
        let at = *rng.pick(&all).unwrap();
        let file = p.sources.get(at.file).unwrap();
        let word = if p.snippet(at).starts_with(char::is_uppercase) { "NobodyKnowsThis" } else { "nobody_knows_this" };
        let mut text = file.text.clone();
        text.replace_range(at.lo as usize..at.hi as usize, word);
        let path = project.path_of(&file.path).unwrap();
        let Err(stopped) = project.check(&BTreeMap::from([(path, Some(text))])) else { continue };
        let here = Span { hi: at.lo + u32::try_from(word.len()).unwrap(), ..at };
        let is_here = |d: &&Diag| d.span.is_some_and(|x| x.meets(here));
        // The new word can mean something: `Id[Room]` is of whatever is called so. Then the mistake is another one, and may
        // be at more than one place.
        if !stopped.errors().iter().any(|d| is_here(&d) && d.message.contains(word)) {
            continue;
        }
        for d in stopped.errors().iter().filter(|d| !is_here(d)) {
            let (name, place) = (dir.file_name().unwrap().to_string_lossy(), p.location(at).to_string());
            let place = place.rsplit('/').next().unwrap().to_string();
            wrong.push(format!("{} {} [{name} {place} `{}`]", d.code, d.message, p.snippet(at)));
        }
    }
    (count.min(all.len()), wrong)
}

#[test]
fn a_name_that_nobody_knows_is_all_that_is_told() {
    let count = std::env::var("SPEC_LANG_NAMES").ok().and_then(|n| n.parse().ok()).unwrap_or(NAMES);
    let (programs, next, found) = (programs(), AtomicUsize::new(0), Mutex::new((0, Vec::new())));
    let jobs = std::thread::available_parallelism().map_or(4, usize::from).min(8);
    std::thread::scope(|s| {
        for _ in 0..jobs {
            s.spawn(|| {
                spec_lang_world::stack::with_stack(|| {
                    while let Some(dir) = programs.get(next.fetch_add(1, Ordering::Relaxed)) {
                        let (asked, wrong) = beside(dir, count);
                        let mut all = found.lock().unwrap();
                        all.0 += asked;
                        all.1.extend(wrong);
                    }
                });
            });
        }
    });
    let (asked, mut wrong) = found.into_inner().unwrap();
    println!("{asked} names, {} times something beside it", wrong.len());
    assert!(asked > 1_000, "only {asked}");
    wrong.sort_unstable();
    assert!(wrong.is_empty(), "{}:\n{}", wrong.len(), wrong.join("\n"));
}
