//! `init`: a new project, a small program that is green among it, and an app of it when one is asked for.

use crate::build::Target;
use crate::{Overlay, Project};
use spec_lang_ir::{DeclRef, Program};
use spec_lang_ledger::Lock;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

const PROGRAM: &str = include_str!("init/cards.slg");
const APP: &str = include_str!("init/app.slg");
const GUIDE: &str = include_str!("init/AGENTS.md");
/// Where `build` prints when nobody says where; it is no source.
const PRINTED: &str = "out/";

/// What `init` did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    pub written: Vec<PathBuf>,
    /// What it would have written, and was there.
    pub kept: Vec<PathBuf>,
    /// The program is the example.
    pub example: bool,
    /// The name of the example's app.
    pub app: Option<String>,
}

/// Make `dir` a project. A file that is there already stays as it is, but for a line more in `.gitignore`; a directory
/// with a program gets no example. With `target` the example has an app that a shell starts, printed in that language.
pub fn init(dir: &Path, target: Option<Target>) -> Result<Made, String> {
    let lock = dir.join(Lock::FILE);
    if lock.exists() {
        let is = format!("{} is a project already: it has a {}", dir.display(), Lock::FILE);
        return Err(format!("{is}. `spec-lang test` runs what is there, `spec-lang view` lists it"));
    }
    let failed = |path: &Path, e: io::Error| format!("{}: {e}", path.display());
    std::fs::create_dir_all(dir).map_err(|e| failed(dir, e))?;
    let example = !has_program(dir).map_err(|e| failed(dir, e))?;
    if target.is_some() && !example {
        return Err(format!("{} has a program, and an app is of its rules: write one", dir.display()));
    }
    let app = target.map(|target| (target, bin_of(dir)));
    let mut made =
        Made { written: Vec::new(), kept: Vec::new(), example, app: app.as_ref().map(|(_, bin)| app_of(bin)) };
    let mut add = |name: &str, text: &str| -> Result<(), String> {
        let path = dir.join(name);
        match std::fs::File::create_new(&path).and_then(|mut f| f.write_all(text.as_bytes())) {
            Ok(()) => made.written.push(path),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => made.kept.push(path),
            Err(e) => return Err(failed(&path, e)),
        }
        Ok(())
    };
    if example {
        add("cards.slg", PROGRAM)?;
    }
    if let Some((target, bin)) = &app {
        add("app.slg", &app_for(target.name, bin))?;
    }
    let (decl, other) = if example { ("cards.join".into(), "merge".into()) } else { named_in(dir) };
    add("AGENTS.md", &GUIDE.replace("{decl}", &decl).replace("{other}", &other))?;
    add(".gitignore", &format!("{PRINTED}\n"))?;
    ignore(&dir.join(".gitignore")).map_err(|e| failed(&dir.join(".gitignore"), e))?;
    // Last: until it is there, the same command can be given again.
    add(Lock::FILE, &Lock::default().to_string())?;
    Ok(made)
}

/// The command of an app in `dir`: the directory's name, as far as a shell takes it without quotes.
fn bin_of(dir: &Path) -> String {
    let whole = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    let name = whole.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    let words = name.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty());
    let bin = words.collect::<Vec<_>>().join("-");
    if bin.starts_with(|c: char| c.is_ascii_lowercase()) { bin } else { format!("app{bin}") }
}

/// The app of `init/app.slg`, which is a program itself, in another language and under another name.
fn app_for(target: &str, bin: &str) -> String {
    APP.replace("@target(ts)", &format!("@target({target})"))
        .replace("@bin(\"app\")", &format!("@bin(\"{bin}\")"))
        .replace(".app.json", &format!(".{bin}.json"))
        .replace("app App(", &format!("app {}(", app_of(bin)))
}

/// `my-shop` as the name of a declaration: `MyShop`.
fn app_of(bin: &str) -> String {
    let capital = |word: &str| word[..1].to_uppercase() + &word[1..];
    bin.split('-').filter(|w| !w.is_empty()).map(capital).collect()
}

/// A declaration of the program in `dir` to speak of, and another name for it. A program that does not load has none.
fn named_in(dir: &Path) -> (String, String) {
    let loaded = Project::open(dir).and_then(|p| p.load(&Overlay::new())).ok();
    let found = loaded.and_then(|l| {
        let p: &Program = &l.program;
        let own = || p.own().filter(|d| p.module(p.info(*d).module).library.is_none());
        let of = |kind: fn(&DeclRef) -> bool| own().find(kind);
        let d = of(|d| matches!(d, DeclRef::Rule(_))).or_else(|| of(|d| matches!(d, DeclRef::Fn(_))))?;
        Some((p.qualified(p.info(d)), format!("{}_again", p.info(d).name)))
    });
    found.unwrap_or(("<name>".into(), "<another>".into()))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_directory_names_its_app() {
        let of = |dir: &str| {
            let bin = bin_of(Path::new(dir));
            (app_of(&bin), bin)
        };
        assert_eq!(of("no/such/hello"), ("Hello".into(), "hello".into()));
        assert_eq!(of("no/such/My Shop_2"), ("MyShop2".into(), "my-shop-2".into()));
        assert_eq!(of("no/such/2024"), ("App2024".into(), "app2024".into()));
        assert_eq!(of("no/such/ñ"), ("App".into(), "app".into()));
    }
}
