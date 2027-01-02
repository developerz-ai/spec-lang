//! Two builds of the toolchain never share a pass: another one may draw other values, or judge them by another rule.
//! A counterexample they do share, because it is run again before it counts.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

/// A copy of the workspace with one line of it another, and what is built of it. The copy stays, with the times its
/// files have here, so that cargo builds again only what has changed since the last run.
struct Copy(PathBuf);

impl Copy {
    /// `with` put after the first line of `file`, which must be one that the compiler does not read.
    fn new(name: &str, file: &str, with: &str) -> Copy {
        let to = Path::new(env!("CARGO_TARGET_TMPDIR")).join("builds").join(name);
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let _ = fs::remove_dir_all(to.join("src"));
        copy(&repo.join("src/crates"), &to.join("src/crates"));
        copy(&repo.join("libs"), &to.join("libs"));
        for file in ["src/Cargo.toml", "src/Cargo.lock", "src/.cargo/config.toml"] {
            copy(&repo.join(file), &to.join(file));
        }
        // Three small checks need no optimised engine, which is nearly all the time that a build takes.
        let settings = to.join("src/Cargo.toml");
        let (written, text) = (time(&settings), fs::read_to_string(&settings).unwrap());
        let (kept, _) = text.split_once("[profile.dev.package").expect("the settings of packages come last");
        fs::write(&settings, kept).unwrap();
        set_time(&settings, written);
        let path = to.join("src/crates").join(file);
        let (written, text) = (time(&path), fs::read_to_string(&path).unwrap());
        let (first, rest) = text.split_once('\n').unwrap();
        assert!(first.starts_with("//!"), "{first}");
        fs::write(&path, format!("{first}\n//! {with}\n{rest}")).unwrap();
        set_time(&path, written);
        Copy(to)
    }

    fn build(&self) -> PathBuf {
        let mut cargo = Command::new(env!("CARGO"));
        cargo.args(["build", "--offline", "--quiet", "-p", "spec-lang-cache", "--example", "keeps"]);
        cargo.current_dir(self.0.join("src")).env("CARGO_TARGET_DIR", self.0.join("target"));
        // What this test's own build was told is not for that one.
        std::env::vars_os().filter(|(k, _)| k.to_string_lossy().starts_with("CARGO_PKG_")).for_each(|(k, _)| {
            cargo.env_remove(k);
        });
        let out = cargo.output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        self.0.join("target/debug/examples/keeps")
    }
}

/// What a binary says of a program, with the one cache they all have.
fn says(binary: &Path, program: &str) -> String {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("builds");
    let file = dir.join("m.slg");
    fs::write(&file, program).unwrap();
    let out = Command::new(binary).arg(dir.join("cache")).arg(&file).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap()
}

fn time(file: &Path) -> SystemTime {
    fs::metadata(file).unwrap().modified().unwrap()
}

fn set_time(file: &Path, time: SystemTime) {
    fs::File::options().write(true).open(file).unwrap().set_modified(time).unwrap();
}

/// A file or a directory, with the times of the files.
fn copy(from: &Path, to: &Path) {
    if from.is_dir() {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap().map(|e| e.unwrap().path()) {
            copy(&entry, &to.join(entry.file_name().unwrap()));
        }
    } else {
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        fs::copy(from, to).unwrap();
        set_time(to, time(from));
    }
}

const DRAW: &str = "world/src/draw.rs";

#[test]
fn a_pass_is_of_the_build_that_got_it() {
    // Two dirty trees of one commit, one line apart.
    let [one, two] = ["One.", "Two."].map(|line| Copy::new(line, DRAW, line));
    let (one, two) = std::thread::scope(|s| {
        let one = s.spawn(|| one.build());
        (two.build(), one.join().unwrap())
    });
    let _ = fs::remove_dir_all(Path::new(env!("CARGO_TARGET_TMPDIR")).join("builds/cache"));
    let green = "test small(n: 0..=9) = { assert n * 2 < 20; }\ntest one = { assert 1 + 1 == 2; }\n\
        state k: Int = 0;\nrule up() = { k = k + 1; }\nlaw grows(t: Trace[up]) = t.states.all(w => w.k >= 0);\n";
    let tail = |said: String| said.lines().last().unwrap().to_string();
    assert_eq!(tail(says(&one, green)), "3 run, 0 kept");
    assert_eq!(tail(says(&one, green)), "0 run, 3 kept");
    assert_eq!(tail(says(&two, green)), "3 run, 0 kept", "even what draws nothing: the engine is another");
    assert_eq!(tail(says(&two, green)), "0 run, 3 kept");
    assert_eq!(tail(says(&one, green)), "0 run, 3 kept", "neither took the other's away");
    // What broke it is tried by both, and the one that did not draw it says so.
    let red = "test small(n: 0..=9999) = { assert n < 5000; }\n";
    assert_eq!(says(&one, red).lines().next(), Some("m.small FAIL"));
    assert_eq!(says(&two, red).lines().next(), Some("m.small FAIL earlier"));
    assert_eq!(says(&one, red).lines().next(), Some("m.small FAIL"));
}
