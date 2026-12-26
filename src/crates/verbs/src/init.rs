//! `init`: what a project needs, a small program that is green among it, an app of it and its checks in CI when they are
//! asked for.

use crate::build::Target;
use crate::{Overlay, Project};
use spec_lang_ir::{DeclRef, Program};
use spec_lang_ledger::Lock;
use spec_lang_wire::shown;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

const PROGRAM: &str = include_str!("init/cards.slg");
const APP: &str = include_str!("init/app.slg");
const GUIDE: &str = include_str!("init/AGENTS.md");
/// What starts `spec-lang mcp`, for each agent that reads its servers from the project.
const SERVERS: [(&str, &str, &str); 4] = [
    (".mcp.json", include_str!("init/mcp.json"), "starts `spec-lang mcp` in Claude Code and Copilot"),
    (".cursor/mcp.json", include_str!("init/cursor.json"), "starts it in Cursor"),
    (".codex/config.toml", include_str!("init/codex.toml"), "starts it in Codex"),
    (".gemini/settings.json", include_str!("init/mcp.json"), "starts it in Gemini CLI"),
];
const WORKFLOW: &str = include_str!("init/workflow.yml");
/// Where GitHub looks for it, from the root of the repository.
const WORKFLOW_AT: &str = ".github/workflows/spec-lang.yml";
/// Where `build` prints when nobody says where; it is no source.
const PRINTED: &str = "out/";

/// What somebody asked `init` for beside the project.
#[derive(Clone, Copy, Debug, Default)]
pub struct Asked {
    /// The example has an app that a shell starts, printed in this language.
    pub app: Option<Target>,
    /// A workflow of GitHub that runs the checks.
    pub ci: bool,
}

/// One file of a project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    pub path: PathBuf,
    /// What it is for.
    pub is: &'static str,
    /// It was there, and stays as it is.
    pub kept: bool,
}

/// What `init` did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    pub files: Vec<File>,
    /// The program is the example.
    pub example: bool,
    /// The name of the example's app.
    pub app: Option<String>,
}

/// Make `dir` a project. A file that is there already stays as it is, but for a line more in `.gitignore`, so a project
/// gets what it lacks; a directory with a program gets no example.
pub fn init(dir: &Path, asked: Asked) -> Result<Made, String> {
    let failed = |path: &Path, e: io::Error| format!("{}: {e}", shown(path));
    std::fs::create_dir_all(dir).map_err(|e| failed(dir, e))?;
    let example = !has_program(dir).map_err(|e| failed(dir, e))?;
    if asked.app.is_some() && !example {
        return Err(format!("{} has a program, and an app is of its rules: write one", shown(dir)));
    }
    let app = asked.app.map(|target| (target, bin_of(dir)));
    let mut made = Made { files: Vec::new(), example, app: app.as_ref().map(|(_, bin)| app_of(bin)) };
    let mut add = |path: PathBuf, text: &str, is: &'static str| -> Result<(), String> {
        path.parent().map_or(Ok(()), std::fs::create_dir_all).map_err(|e| failed(&path, e))?;
        let kept = match std::fs::File::create_new(&path).and_then(|mut f| f.write_all(text.as_bytes())) {
            Ok(()) => false,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => true,
            Err(e) => return Err(failed(&path, e)),
        };
        made.files.push(File { path, is, kept });
        Ok(())
    };
    if example {
        add(dir.join("cards.slg"), PROGRAM, "a program: two rules, a law, a test")?;
    }
    if let Some((target, bin)) = &app {
        add(dir.join("app.slg"), &app_for(target.name, bin), "its app: which rules a shell can call")?;
    }
    let (decl, other) = if example { ("cards.join".into(), "merge".into()) } else { named_in(dir) };
    let guide = GUIDE.replace("{decl}", &decl).replace("{other}", &other);
    add(dir.join("AGENTS.md"), &guide, "how a model works on it")?;
    for (file, text, is) in SERVERS {
        add(dir.join(file), text, is)?;
    }
    if asked.ci {
        let (root, below) = repository_of(dir);
        add(root.join(WORKFLOW_AT), &workflow(&below), "every check, on each pull request")?;
    }
    let ignored = dir.join(".gitignore");
    add(ignored.clone(), &format!("{PRINTED}\n"), "leaves out/ out, where `build` prints")?;
    ignore(&ignored).map_err(|e| failed(&ignored, e))?;
    add(dir.join(Lock::FILE), &Lock::default().to_string(), "the mark of a project, written by the tool alone")?;
    Ok(made)
}

/// The root of the repository that `dir` lies in, and the way from there; without one, `dir` itself.
fn repository_of(dir: &Path) -> (PathBuf, String) {
    let whole = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    let Some((up, root)) = whole.ancestors().enumerate().find(|(_, at)| at.join(".git").exists()) else {
        return (dir.to_path_buf(), String::new());
    };
    let way = whole.strip_prefix(root).unwrap_or(Path::new(""));
    let below = way.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
    // As it was asked for, so that what is said of the file is short.
    (if up == 0 { dir.to_path_buf() } else { root.to_path_buf() }, below)
}

/// The workflow for a project that lies in `below`, with the release that this binary is of.
fn workflow(below: &str) -> String {
    let place = format!("    defaults:\n      run:\n        working-directory: {below:?}\n");
    WORKFLOW
        .replace("{version}", env!("CARGO_PKG_VERSION"))
        .replace("    # {place}\n", if below.is_empty() { "" } else { &place })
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
