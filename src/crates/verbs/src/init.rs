//! `init`: a new project, a small program that is green among it.

use spec_lang_ledger::Lock;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

const PROGRAM: &str = include_str!("init/level.slg");
const GUIDE: &str = include_str!("init/AGENTS.md");
/// Where `build` is told to print, by habit; it is no source.
const PRINTED: &str = "out/";

/// Make `dir` a project and give the files that were written. A file that is there already stays as it is, but for
/// a line more in `.gitignore`; a directory with a program gets no example.
pub fn init(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let lock = dir.join(Lock::FILE);
    if lock.exists() {
        return Err(format!("{} is a project already: it has a {}", dir.display(), Lock::FILE));
    }
    let failed = |path: &Path, e: io::Error| format!("{}: {e}", path.display());
    std::fs::create_dir_all(dir).map_err(|e| failed(dir, e))?;
    let mut written = Vec::new();
    let mut add = |name: &str, text: &str| -> Result<(), String> {
        let path = dir.join(name);
        match std::fs::File::create_new(&path).and_then(|mut f| f.write_all(text.as_bytes())) {
            Ok(()) => written.push(path),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(failed(&path, e)),
        }
        Ok(())
    };
    if !has_program(dir).map_err(|e| failed(dir, e))? {
        add("level.slg", PROGRAM)?;
    }
    add("AGENTS.md", GUIDE)?;
    add(".gitignore", &format!("{PRINTED}\n"))?;
    ignore(&dir.join(".gitignore")).map_err(|e| failed(&dir.join(".gitignore"), e))?;
    // Last: until it is there, the same command can be given again.
    add(Lock::FILE, &Lock::default().to_string())?;
    Ok(written)
}

/// Whether a source file lies in the directory or below it, hidden ones apart.
fn has_program(dir: &Path) -> io::Result<bool> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let (name, path) = (entry.file_name(), entry.path());
        if name.to_string_lossy().starts_with('.') {
            continue;
        }
        let is_source = path.extension().is_some_and(|x| x == "slg");
        if is_source || entry.file_type()?.is_dir() && has_program(&path)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The directory of printed code is a line of `.gitignore`.
fn ignore(path: &Path) -> io::Result<()> {
    let text = std::fs::read_to_string(path)?;
    if text.lines().any(|line| line.trim() == PRINTED) {
        return Ok(());
    }
    let end = if text.is_empty() || text.ends_with('\n') { "" } else { "\n" };
    std::fs::OpenOptions::new().append(true).open(path)?.write_all(format!("{end}{PRINTED}\n").as_bytes())
}
