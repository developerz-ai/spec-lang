//! The JSON this repository keeps under version control, the replies of `src/golden/` and the views of `pocs/`, is what
//! this crate prints, byte for byte.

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
fn kept_json_is_laid_out_for_reading() {
    let replies = files("src/golden", |p| p.ends_with("want.json"));
    let views = files("pocs/todo-app/docs/views", |p| p.extension().is_some_and(|e| e == "json"));
    for (path, text) in replies.into_iter().chain(views) {
        let value = Json::parse(&text).unwrap();
        assert_eq!(value.pretty(), text, "{}", path.display());
        let line = value.to_string();
        assert!(!line.contains('\n'), "{}", path.display());
        assert_eq!(Json::parse(&line).unwrap(), value, "{}", path.display());
    }
}
