//! Two builds of the toolchain never share a pass: another one may draw other values, or judge them by another rule.
//! A counterexample they do share, because it is run again before it counts.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The binaries are built from a copy of the workspace, edited, in a target directory of their own.
struct Copy(PathBuf);

impl Copy {
    fn new() -> Copy {
        let to = Path::new(env!("CARGO_TARGET_TMPDIR")).join("builds");
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        for part in ["src/crates", "libs", "cache"] {
            let _ = fs::remove_dir_all(to.join(part));
        }
        copy(&repo.join("src/crates"), &to.join("src/crates"));
        copy(&repo.join("libs"), &to.join("libs"));
        for file in ["src/Cargo.toml", "src/Cargo.lock"] {
            fs::copy(repo.join(file), to.join(file)).unwrap();
        }
        Copy(to)
    }

    /// The binary of the workspace with `to` for `from` in one file.
    fn build(&self, name: &str, file: &str, from: &str, to: &str) -> PathBuf {
        let path = self.0.join("src/crates").join(file);
        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(text.matches(from).count(), 1, "{file} has one `{from}`");
        fs::write(&path, text.replace(from, to)).unwrap();
        let mut cargo = Command::new(env!("CARGO"));
        cargo.args(["build", "--offline", "--quiet", "-p", "spec-lang-cache", "--example", "keeps"]);
        cargo.current_dir(self.0.join("src")).env("CARGO_TARGET_DIR", self.0.join("target"));
        // What this test's own build was told is not for that one.
        std::env::vars_os().filter(|(k, _)| k.to_string_lossy().starts_with("CARGO_PKG_")).for_each(|(k, _)| {
            cargo.env_remove(k);
        });
        let out = cargo.output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        fs::write(&path, text).unwrap();
        let binary = self.0.join(name);
        fs::copy(self.0.join("target/debug/examples/keeps"), &binary).unwrap();
        binary
    }

    /// What a binary says of a program, with the one cache they all have.
    fn says(&self, binary: &Path, program: &str) -> String {
        let file = self.0.join("m.slg");
        fs::write(&file, program).unwrap();
        let out = Command::new(binary).arg(self.0.join("cache")).arg(&file).output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8(out.stdout).unwrap()
    }
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().map(|e| e.unwrap().path()) {
        let to = to.join(entry.file_name().unwrap());
        if entry.is_dir() {
            copy(&entry, &to);
        } else {
            fs::copy(&entry, &to).unwrap();
        }
    }
}

const DRAW: &str = "world/src/draw.rs";

#[test]
fn a_pass_is_of_the_build_that_got_it() {
    let copy = Copy::new();
    let head = fs::read_to_string(copy.0.join("src/crates").join(DRAW)).unwrap().lines().next().unwrap().to_string();
    assert!(head.starts_with("//!"), "a line the compiler does not read: {head}");
    // Two dirty trees of one commit, one line apart.
    let one = copy.build("one", DRAW, &head, &format!("{head} One."));
    let two = copy.build("two", DRAW, &head, &format!("{head} Two."));
    let green = "test small(n: 0..=9) = { assert n < 10; }\ntest one = { assert 1 == 1; }\n\
        state k: Int = 0;\nrule up() = { k = k + 1; }\nlaw grows(t: Trace[up]) = t.states.all(w => w.k >= 0);\n";
    let tail = |said: String| said.lines().last().unwrap().to_string();
    assert_eq!(tail(copy.says(&one, green)), "3 run, 0 kept");
    assert_eq!(tail(copy.says(&one, green)), "0 run, 3 kept");
    assert_eq!(tail(copy.says(&two, green)), "3 run, 0 kept", "even what draws nothing: the engine is another");
    assert_eq!(tail(copy.says(&two, green)), "0 run, 3 kept");
    assert_eq!(tail(copy.says(&one, green)), "0 run, 3 kept", "neither took the other's away");
    // What broke it is tried by both, and the one that did not draw it says so.
    let red = "test small(n: 0..=9999) = { assert n < 5000; }\n";
    assert_eq!(copy.says(&one, red).lines().next(), Some("m.small FAIL"));
    assert_eq!(copy.says(&two, red).lines().next(), Some("m.small FAIL earlier"));
    assert_eq!(copy.says(&one, red).lines().next(), Some("m.small FAIL"));
}
