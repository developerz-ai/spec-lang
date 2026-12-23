//! A printed project on disk, and what `bun` says of it.

#![allow(clippy::panic, clippy::expect_used)]
#![allow(dead_code, reason = "each test file uses some of it")]

use spec_lang_emit_ts::PRINTER;
use spec_lang_lir::{Lir, Printer, TestsMode};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The project of a program's checks, written where the test named `test` may run it.
pub fn project(test: &str, lir: &Lir) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("emit-ts-{test}"));
    let files = PRINTER.tests(lir, &TestsMode::default());
    for f in files.unwrap_or_else(|ds| panic!("{:?}", ds.iter().map(|d| &d.message).collect::<Vec<_>>())) {
        let path = dir.join(&f.path);
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("mkdir");
        std::fs::write(&path, &f.bytes).expect("write");
    }
    dir
}

pub fn bun(dir: &Path, args: &[&str]) -> Output {
    Command::new("bun").args(args).current_dir(dir).output().unwrap_or_else(|e| panic!("bun: {e}"))
}

pub fn lines(out: &Output) -> Vec<String> {
    String::from_utf8_lossy(&out.stdout).lines().map(str::to_string).collect()
}

/// Writes `script` beside the project's folders and runs it: its lines, one for each of what it was to print.
pub fn script(dir: &Path, name: &str, script: &str) -> Vec<String> {
    std::fs::write(dir.join(name), script).expect("write");
    let out = bun(dir, &[name]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    lines(&out)
}
