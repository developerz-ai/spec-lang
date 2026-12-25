//! Programs printed as one batch project, built, and run. The tests of every crate write into one folder: what these
//! make is under `emit-cpp` there.

use spec_lang_emit_cpp::PRINTER;
use spec_lang_lir::{Lir, Printer};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The programs of one test, built in the project that all tests of this crate share: the runtime and its precompiled
/// header are compiled once. One test at a time writes and builds there; what another one runs meanwhile stays as it is.
pub struct Batch {
    dir: PathBuf,
    test: String,
}

impl Batch {
    pub fn built(test: &str, programs: &[(String, &Lir)]) -> Batch {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("emit-cpp/batch");
        std::fs::create_dir_all(&dir).expect("mkdir");
        let alone = File::create(dir.join("lock")).expect("a lock");
        alone.lock().expect("the lock");
        let names: Vec<String> = programs.iter().map(|(name, _)| format!("{test}-{name}")).collect();
        let batch: Vec<(&str, &Lir)> = names.iter().map(String::as_str).zip(programs.iter().map(|(_, l)| *l)).collect();
        // What an earlier run built is kept: only a file that changed is compiled again.
        for f in PRINTER.batch(&batch).unwrap_or_else(|ds| panic!("{ds:?}")) {
            let path = dir.join(&f.path);
            if std::fs::read(&path).is_ok_and(|old| old == f.bytes) {
                continue;
            }
            std::fs::create_dir_all(path.parent().expect("a file has a folder")).expect("mkdir");
            std::fs::write(&path, &f.bytes).expect("write");
            #[cfg(unix)]
            if f.executable {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
            }
        }
        let built = run(&dir.join("bin/build"), &names.iter().map(String::as_str).collect::<Vec<_>>());
        assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
        Batch { dir, test: test.to_string() }
    }

    /// The checks of a program: how the run ended, what it said and what it complained of.
    pub fn run(&self, program: &str, args: &[&str]) -> (Option<i32>, String, String) {
        let program = format!("{}-{program}", self.test);
        let out = run(&self.dir.join("bin/test"), &[&[program.as_str()], args].concat());
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
        (out.status.code(), text(&out.stdout), text(&out.stderr))
    }
}

fn run(script: &Path, args: &[&str]) -> Output {
    let mut command = Command::new(script);
    if has_ccache() {
        command.envs(CACHED);
    }
    command.args(args).output().unwrap_or_else(|e| panic!("{}: {e}", script.display()))
}

/// What is printed as it was before is not compiled again, also in a folder made anew: as the judge of the corpus has it
/// (`scripts/corpus/target.ts`, which says why with these).
const CACHED: [(&str, &str); 3] = [
    ("CMAKE_CXX_COMPILER_LAUNCHER", "ccache"),
    ("CCACHE_SLOPPINESS", "pch_defines,time_macros"),
    ("CXXFLAGS", "-fpch-preprocess"),
];

fn has_ccache() -> bool {
    std::env::var_os("PATH").is_some_and(|path| std::env::split_paths(&path).any(|dir| dir.join("ccache").is_file()))
}

/// The text of a field of a check's line, if it has one.
pub fn said<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let rest = line.split_once(&format!("\"{name}\": \""))?.1;
    Some(rest.split_once('"').map_or(rest, |(text, _)| text))
}

/// The same of a field that every line has.
pub fn field<'a>(line: &'a str, name: &str) -> &'a str {
    said(line, name).unwrap_or_else(|| panic!("no {name} in {line}"))
}
