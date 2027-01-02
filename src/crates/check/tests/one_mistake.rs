//! What is wrong with one declaration says nothing of the others: a program that is right gets a `fn` that is wrong, and
//! that is all it is told. Which `insert` or `load` a call means only the types say, so what is asked behind them could take
//! a right call for a wrong one. And of a program that does not load less is known: which rules write a state that a law
//! traces is read off all bodies.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_ir::refs::decl_refs;
use spec_lang_ir::{DeclRef, LibPath, Program, Texts, Ty, load_texts, read_project};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// What is wrong, by the stage that finds it: the types, or the notes, before there is a program to ask for its types.
const MISTAKES: [(&str, &str); 2] = [
    ("E-TYPE-MISMATCH", "\nfn mistaken_here(given_here: Int) -> Text = given_here;\n"),
    ("E-NOTE-PLACE", "\n@retry(max: 2, on: Missing)\nfn mistaken_here(given_here: Int) -> Int = given_here;\n"),
];

/// The program, or a line for each error that it is told.
fn check(dir: &Path, texts: &Texts) -> Result<Program, Vec<String>> {
    let errors = match load_texts(dir, texts, &LibPath::for_project(dir)) {
        Err(failure) => match failure.rest {
            Some(mut rest) => {
                let types = spec_lang_types::infer_and_settle(&mut rest.prog);
                failure.errors.into_iter().chain(spec_lang_check::check_rest(*rest, types)).collect()
            }
            None => failure.errors,
        },
        Ok(program) => match spec_lang_check::check(program) {
            Ok(checked) => return Ok(checked.prog),
            Err(failure) => failure.errors,
        },
    };
    Err(errors.iter().map(|d| format!("{} of {}: {}", d.code, d.decl.as_deref().unwrap_or("?"), d.message)).collect())
}

/// The program with the rules in a `Trace[..]` as the states of its module that they name, for each law that is right so too
/// ([a trace of a state](../../../../docs/decisions/014-a-trace-of-a-state.md)), and how many there are.
fn traced_by_state(dir: &Path, texts: &Texts, p: &Program) -> (Texts, usize) {
    let refs = decl_refs(p);
    let mut traces: Vec<_> = p.laws.iter().filter(|l| p.module(l.info.module).library.is_none()).collect();
    traces.sort_by_key(|l| std::cmp::Reverse(l.info.span.lo));
    let (mut with, mut count) = (texts.clone(), 0);
    for l in traces {
        let named = |r| refs.get(&DeclRef::Rule(r)).into_iter().flatten().copied();
        let [(at, rules)] = l
            .params
            .iter()
            .filter_map(|x| if let Ty::Trace(set) = &x.ty { Some((x.span, &set.rules)) } else { None })
            .collect::<Vec<_>>()[..]
        else {
            continue;
        };
        let states: BTreeSet<&str> = rules
            .iter()
            .flat_map(|r| named(*r))
            .filter_map(|d| if let DeclRef::State(s) = d { Some(&p.state(s).info) } else { None })
            .filter(|info| info.module == l.info.module)
            .map(|info| info.name.as_str())
            .collect();
        let Some((name, _)) = p.snippet(at).split_once("Trace[") else { continue };
        let written = format!("{name}Trace[{}]", states.into_iter().collect::<Vec<_>>().join(", "));
        let path = Path::new(&p.sources.get(at.file).unwrap().path);
        // A law that a kind stands for is written in a library.
        let Some(file) = with.keys().filter(|f| path.ends_with(f)).max_by_key(|f| f.as_os_str().len()).cloned() else {
            continue;
        };
        let mut one = with.clone();
        one.get_mut(&file).unwrap().replace_range(at.lo as usize..at.hi as usize, &written);
        if check(dir, &one).is_ok() {
            (with, count) = (one, count + 1);
        }
    }
    (with, count)
}

#[test]
fn a_mistake_is_the_only_thing_that_is_said() {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(corpus).unwrap().map(|e| e.unwrap().path()).collect();
    dirs.sort();
    let (mut planted, mut traced, mut wrong) = (0, 0, Vec::new());
    for dir in dirs.iter().filter(|dir| dir.is_dir()) {
        let texts = read_project(dir).unwrap();
        let Ok(p) = check(dir, &texts) else { continue };
        let (texts, count) = traced_by_state(dir, &texts, &p);
        traced += count;
        for file in texts.keys() {
            for (code, mistake) in MISTAKES {
                let mut with = texts.clone();
                with.get_mut(file).unwrap().push_str(mistake);
                let said = check(dir, &with).err().unwrap_or_default();
                planted += 1;
                let is_it = |one: &str| one.starts_with(&format!("{code} of ")) && one.contains("mistaken_here");
                if !matches!(&said[..], [one] if is_it(one)) {
                    wrong.push(format!("{}: {said:#?}", file.display()));
                }
            }
        }
    }
    println!("{planted} mistakes, {traced} laws that trace a state");
    assert!(planted > 500 && traced > 50, "only {planted} mistakes, and {traced} laws that trace a state");
    assert!(wrong.is_empty(), "{} of {planted}:\n{}", wrong.len(), wrong.join("\n"));
}
