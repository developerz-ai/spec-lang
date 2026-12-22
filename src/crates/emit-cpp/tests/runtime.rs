//! The runtime's own test, compiled with every warning an error and run under the address and undefined behaviour
//! sanitizers. It needs `c++`, as every printed project does.

#![allow(clippy::panic, clippy::expect_used)]

use std::path::{Path, PathBuf};
use std::process::Command;

fn sources(dir: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    let mut found: Vec<PathBuf> = entries.map(|e| e.expect("a directory entry").path()).collect();
    found.retain(|p| p.extension().is_some_and(|x| x == "cpp"));
    found.sort();
    found
}

fn compiler() -> Command {
    let mut c = Command::new("c++");
    c.args(["-std=c++23", "-O1", "-g", "-Wall", "-Wextra", "-Wpedantic", "-Werror"]);
    c.args(["-fsanitize=address,undefined", "-fno-sanitize-recover=all", "-pthread"]);
    c
}

fn succeeds(command: &mut Command) {
    let out = command.output().unwrap_or_else(|e| panic!("{command:?}: {e}"));
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn the_runtime_is_clean_under_the_sanitizers() {
    let runtime = Path::new(env!("CARGO_MANIFEST_DIR")).join("runtime");
    let built = Path::new(env!("CARGO_TARGET_TMPDIR")).join("emit-cpp/runtime");
    std::fs::create_dir_all(&built).expect("mkdir");
    let sources = ["test", "src/rt", "tests/rt"].into_iter().flat_map(|dir| sources(&runtime.join(dir)));
    let objects: Vec<(PathBuf, PathBuf)> = (0..).zip(sources).map(|(i, s)| (s, built.join(format!("{i}.o")))).collect();
    std::thread::scope(|scope| {
        for (source, object) in &objects {
            let mut compile = compiler();
            compile.arg("-I").arg(runtime.join("include")).arg("-I").arg(runtime.join("tests"));
            compile.arg("-c").arg(source).arg("-o").arg(object);
            scope.spawn(move || succeeds(&mut compile));
        }
    });
    let program = built.join("test");
    succeeds(compiler().args(objects.iter().map(|(_, object)| object)).arg("-o").arg(&program));
    succeeds(&mut Command::new(&program));
}
