//! A name that nobody knows, in the place of one that means something, in any program: that is told, and nothing that
//! follows from it. The rest of the body and of the program is looked at all the same, so what followed would show.

#![allow(clippy::panic, clippy::unwrap_used)]

use spec_lang_diag::Diag;
use spec_lang_ir::{DeclRef, NameTarget, NameUse, Program};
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

/// The names in the program's own files that stand for something declared elsewhere, in a place where another name is a
/// mistake. In what declares a word, a `kind`, a `note` or a `handler`, it is one of those who use the word.
fn uses(p: &Program) -> Vec<Span> {
    let own: Vec<_> = p.modules.iter().filter(|m| m.library.is_none()).filter_map(|m| m.ast.as_ref()).collect();
    let is_own = |at: Span| own.iter().any(|ast| ast.span.file == at.file);
    let is_use = |n: &&NameUse| match n.to {
        NameTarget::Decl(d) => p.info(d).name_span != n.span,
        NameTarget::Local(bound) => bound != n.span,
        NameTarget::Variant(t, _) => !p.ty(t).info.span.meets(n.span),
        NameTarget::Op(_) => true,
        NameTarget::Module(_) => false,
    };
    let words = own
        .iter()
        .flat_map(|ast| &ast.decls)
        .filter(|d| ["kind", "note", "handler"].contains(&d.kind.dotted().as_str()));
    let words: Vec<Span> =
        words.map(|d| Span { lo: d.notes.first().map_or(d.span.lo, |n| n.span.lo), ..d.span }).collect();
    let is_free = |n: &NameUse| words.iter().any(|w| w.meets(n.span)) || stands_for_any(p, n);
    p.names.iter().filter(is_use).filter(|n| is_own(n.span) && !is_free(n)).map(|n| n.span).collect()
}

/// Whether any name may stand where `n` does: an error is whatever a `fail`, a guard or a `@fails` names, `Id[Room]` is of
/// whatever is called so, and in a pattern another name is a new one.
fn stands_for_any(p: &Program, n: &NameUse) -> bool {
    let (before, behind) = p.sources.get(n.span.file).unwrap().text.split_at(n.span.lo as usize);
    match n.to {
        NameTarget::Decl(DeclRef::Type(_)) => {
            let is_listed = before.rsplit_once("@fails(").is_some_and(|(_, list)| !list.contains(')'));
            is_listed || ["Id[", "fail", "else"].iter().any(|x| before.trim_end().ends_with(x))
        }
        NameTarget::Local(_) => {
            let line = before.rsplit('\n').next().unwrap_or_default();
            let is_side = |text: &str| !text.contains(['=', ';', '{']);
            let is_open = |text: &str| text.matches('(').count() >= text.matches(')').count();
            let is_of_an_arm = is_side(line) && behind.split_once("=>").is_some_and(|(side, _)| is_side(side));
            is_of_an_arm || line.rsplit_once(".is(").is_some_and(|(_, asked)| is_open(asked))
        }
        _ => false,
    }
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
        let here = Span { hi: at.lo + u32::try_from(word.len()).unwrap(), ..at };
        // Of `Orders.room`, a part of a use of a kind, `Orders` is told.
        let before =
            file.text[..at.lo as usize].trim_end_matches(|c: char| c.is_alphanumeric() || c == '_' || c == '.');
        let here = Span { lo: u32::try_from(before.len()).unwrap(), ..here };
        let is_here = |d: &Diag| d.span.is_some_and(|x| x.meets(here));
        let names_it = |d: &Diag| d.message.contains(word);
        let stopped = project.check(&BTreeMap::from([(path, Some(text))]));
        let errors = stopped.as_ref().err().map(|e| e.errors()).unwrap_or_default();
        // Where the word stands for something else than the name did, as an argument of a kind, that is said of its place.
        let told = errors.iter().position(|d| is_here(d) && names_it(d));
        let told = told.or_else(|| errors.iter().position(|d| is_here(d) || names_it(d)));
        let (name, place) = (dir.file_name().unwrap().to_string_lossy(), p.location(at).to_string());
        let place = place.rsplit('/').next().unwrap().to_string();
        if told.is_none() {
            wrong.push(format!("nobody tells it [{name} {place} `{}`]", p.snippet(at)));
        }
        for d in errors.iter().enumerate().filter(|(i, _)| Some(*i) != told).map(|(_, d)| d) {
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
