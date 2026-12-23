//! Programs printed as one batch project, built, and run. The tests of every crate write into one folder: what these
//! make is under `emit-cpp` there.

use spec_lang_emit_cpp::PRINTER;
use spec_lang_lir::{Lir, Printer};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A batch project on disk, built.
pub struct Batch(PathBuf);

impl Batch {
    pub fn built(project: &str, programs: &[(String, &Lir)]) -> Batch {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("emit-cpp").join(project);
        // What an earlier run built is kept: only a file that changed is compiled again.
        let batch: Vec<(&str, &Lir)> = programs.iter().map(|(name, lir)| (name.as_str(), *lir)).collect();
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
        let names: Vec<&str> = batch.iter().map(|(name, _)| *name).collect();
        let built = run(&dir.join("bin/build"), &names);
        assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
        Batch(dir)
    }

    /// The checks of a program: how the run ended, what it said and what it complained of.
    pub fn run(&self, program: &str, args: &[&str]) -> (Option<i32>, String, String) {
        let out = run(&self.0.join("bin/test"), &[&[program], args].concat());
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
        (out.status.code(), text(&out.stdout), text(&out.stderr))
    }
}

fn run(script: &Path, args: &[&str]) -> Output {
    Command::new(script).args(args).output().unwrap_or_else(|e| panic!("{}: {e}", script.display()))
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
