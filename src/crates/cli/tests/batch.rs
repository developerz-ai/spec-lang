//! `build --batch` prints a program as deep as `build` does alone: its workers have the same stack.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;
use std::process::Command;

#[test]
fn a_deeply_nested_program_prints_in_a_batch_for_every_target() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("batch-deep");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("deep")).unwrap();
    let body =
        (0..60).fold("n".to_string(), |inner, i| format!("[n].map(x{i} => {{ let a{i} = 1; return {inner}; }}).sum()"));
    let source = format!("fn f(n: Int) -> Int = {body};\ntest t = {{ f(3) -> 3; }}\n");
    std::fs::write(dir.join("deep/deep.slg"), source).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_spec-lang"))
        .args(["build", "--batch"])
        .arg(dir.join("deep"))
        .args(["--target", "all", "--out"])
        .arg(dir.join("out"))
        .output()
        .unwrap();
    let said = String::from_utf8(out.stdout).unwrap();
    assert!(out.status.success(), "{:?}: {said}{}", out.status, String::from_utf8_lossy(&out.stderr));
    assert_eq!(said.matches("\"printed\"").count(), 4, "{said}");
}
