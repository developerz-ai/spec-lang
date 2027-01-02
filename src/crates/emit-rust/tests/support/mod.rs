//! A printed project on disk, and what its checks say.

#![allow(clippy::panic, clippy::expect_used)]
#![allow(dead_code, reason = "each test file uses some of it")]

use spec_lang_lir::OutFile;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Takes away what an earlier run wrote and nobody prints any more, but for what cargo built: a `clippy.toml` of old would
/// go on deciding what the linter says.
pub fn without_leftovers(dir: &Path, files: &[OutFile]) {
    let printed: BTreeSet<PathBuf> = files.iter().map(|f| dir.join(&f.path)).collect();
    let mut folders = vec![dir.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for old in std::fs::read_dir(&folder).into_iter().flatten().flatten().map(|entry| entry.path()) {
            if old == dir.join("target") || printed.contains(&old) {
                continue;
            }
            let is_folder = old.is_dir();
            if is_folder && printed.iter().any(|path| path.starts_with(&old)) {
                folders.push(old);
                continue;
            }
            let gone = if is_folder { std::fs::remove_dir_all(&old) } else { std::fs::remove_file(&old) };
            gone.unwrap_or_else(|e| panic!("{}: {e}", old.display()));
        }
    }
}

/// The folder of these files. A file that is as it was is not written, so nothing of it is compiled again.
pub fn laid(name: &str, files: Vec<OutFile>) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("emit-rust-{name}"));
    without_leftovers(&dir, &files);
    for f in files {
        let path = dir.join(&f.path);
        std::fs::create_dir_all(path.parent().unwrap_or(&dir)).expect("a folder");
        if std::fs::read(&path).ok().as_ref() != Some(&f.bytes) {
            std::fs::write(&path, &f.bytes).expect("a file");
        }
    }
    dir
}

/// Runs cargo there: what it wrote, when it had nothing to say against it.
pub fn cargo(dir: &Path, args: &[&str]) -> String {
    let mut run = Command::new(env!("CARGO"));
    let run =
        run.args(args).args(["--quiet", "--offline"]).current_dir(dir).env("CARGO_TARGET_DIR", dir.join("target"));
    let out = run.output().expect("cargo");
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(said.is_empty(), "{said}");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// `"key": "value"` of a line of the checks.
pub fn field(line: &str, key: &str) -> Option<String> {
    let from = line.split_once(&format!("\"{key}\": \""))?.1;
    Some(from[..from.find('"')?].to_string())
}
