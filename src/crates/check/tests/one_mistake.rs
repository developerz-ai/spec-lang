//! What is wrong with one declaration says nothing of the others: a program that is right gets a `fn` with a result of the
//! wrong type, and that is all it is told. Which `insert` or `load` a call means only the types say, so what is asked behind
//! them could take a right call for a wrong one.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_ir::{LibPath, Texts, load_texts, read_project};
use std::path::{Path, PathBuf};

const MISTAKE: &str = "\nfn mistaken_here(given_here: Int) -> Text = given_here;\n";

/// What the program is told, a line for each error. `None`: it is right.
fn told(dir: &Path, texts: &Texts) -> Option<Vec<String>> {
    let errors = match load_texts(dir, texts, &LibPath::for_project(dir)) {
        Err(failure) => failure.errors,
        Ok(program) => spec_lang_check::check(program).err()?.errors,
    };
    Some(errors.iter().map(|d| format!("{} of {}: {}", d.code, d.decl.as_deref().unwrap_or("?"), d.message)).collect())
}

#[test]
fn a_mistake_is_the_only_thing_that_is_said() {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(corpus).unwrap().map(|e| e.unwrap().path()).collect();
    dirs.sort();
    let (mut planted, mut wrong) = (0, Vec::new());
    for dir in dirs.iter().filter(|dir| dir.is_dir()) {
        let texts = read_project(dir).unwrap();
        if told(dir, &texts).is_some() {
            continue;
        }
        for file in texts.keys() {
            let mut with = texts.clone();
            with.get_mut(file).unwrap().push_str(MISTAKE);
            let said = told(dir, &with).unwrap_or_default();
            planted += 1;
            if !matches!(&said[..], [one] if one.starts_with("E-TYPE-MISMATCH of ") && one.contains("mistaken_here")) {
                wrong.push(format!("{}: {said:#?}", file.display()));
            }
        }
    }
    assert!(planted > 250, "only {planted} files had a mistake put in");
    assert!(wrong.is_empty(), "{} of {planted} files:\n{}", wrong.len(), wrong.join("\n"));
}
