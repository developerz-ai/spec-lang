//! The JSON this repository keeps under version control is what this crate prints, byte for byte:
//! the reports of `src/golden/` on one line a value, the views of `pocs/` laid out for reading.

#![allow(clippy::unwrap_used)]

use spec_lang_wire::Json;
use std::path::{Path, PathBuf};

fn files(under: &str, named: impl Fn(&Path) -> bool) -> Vec<(PathBuf, String)> {
    let mut dirs = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..").join(under)];
    let mut out = Vec::new();
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
            } else if named(&path) {
                let text = std::fs::read_to_string(&path).unwrap();
                out.push((path, text));
            }
        }
    }
    assert!(!out.is_empty(), "no such file under {under}");
    out
}

#[test]
fn reports_are_one_value_a_line() {
    for (path, text) in files("src/golden", |p| p.ends_with("want.json")) {
        for line in text.lines() {
            assert_eq!(Json::parse(line).unwrap().to_string(), line, "{}", path.display());
        }
    }
}

#[test]
fn views_are_laid_out_for_reading() {
    for (path, text) in files("pocs/todo-app/docs/views", |p| p.extension().is_some_and(|e| e == "json")) {
        assert_eq!(Json::parse(&text).unwrap().pretty(), text, "{}", path.display());
    }
}
