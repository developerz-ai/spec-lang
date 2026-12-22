//! The runtimes an app's libraries have for one language: which libraries the app needs, where each one's
//! `real/<lang>/` is, what its `runtime.conf` says, and which of them runs the app. No library is known here by name.
//!
//! `runtime.conf` is `key = value` on a line, `#` starting a line that is a comment:
//!
//! | Key | Says |
//! |---|---|
//! | `entry` | the file a printed project loads the runtime by, when the language does not give it one name |
//! | `module` | what that file defines |
//! | `executable` | `note.param`: the app note whose text names the executable. A library with it can run an app |
//! | `requires` | a role some runtime of the app must provide, or a library to bring along |
//! | `provides` | a role it fills: `screen` |
//! | `link` | what the build links |
//! | `package` | a package of the language's registry and its version: `ffi 1.17.4` |
//! | `build` | a file the build runs or includes |
//!
//! `requires`, `provides` and `package` may stand on several lines. Any other key is an error.

use crate::names::kebab;
use spec_lang_diag::{Diag, Severity};
use spec_lang_lir::facts::Facts;
use spec_lang_lir::manifest::{Manifest, NoteValue};
use spec_lang_lir::{Body, Info, Lir, OutFile};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const CONF: &str = "runtime.conf";
const ONCE: &[&str] = &["entry", "module", "executable", "link", "build"];
const REPEATED: &[&str] = &["requires", "provides", "package"];

/// A library's runtime for one language.
#[derive(Clone, Debug)]
pub struct Runtime {
    pub library: String,
    /// `libs/<library>/real/<lang>`.
    pub dir: PathBuf,
    conf: BTreeMap<String, Vec<String>>,
}

/// The runtimes of one app.
#[derive(Clone, Debug)]
pub struct Runtimes {
    /// The one that runs the app: its shape's library's, else the first that can.
    pub runner: Runtime,
    /// The others, in the order the app comes to need them.
    pub others: Vec<Runtime>,
    /// The executable's file name.
    pub executable: String,
}

impl Runtime {
    /// The value of a key of `runtime.conf` that stands once.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.all(key).next()
    }

    /// Every value of a key, in order.
    pub fn all(&self, key: &str) -> impl Iterator<Item = &str> {
        self.conf.get(key).into_iter().flatten().map(String::as_str)
    }

    /// Its files, under `into` (empty: the project's root), in path order. Not `runtime.conf`, a `README.md` or a
    /// dotfile: those are the directory's own.
    pub fn files(&self, into: &str) -> Result<Vec<OutFile>, Diag> {
        let mut out = Vec::new();
        copy(&self.dir, into, &mut out).map_err(|e| unreadable(&self.dir, &e))?;
        let conf = if into.is_empty() { CONF.to_string() } else { format!("{into}/{CONF}") };
        out.retain(|f| f.path != conf);
        out.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(out)
    }

    fn fills(&self, role: &str) -> bool {
        self.library == role || self.all("provides").any(|p| p == role)
    }
}

impl Runtimes {
    /// The runtimes for `lang` (`rust`, `ts`) of every library the app needs: its shape's, its notes', its rules'
    /// triggers', the handlers' its program performs, the ones its program's `foreign` declarations name, and what
    /// those require.
    pub fn of(lir: &Lir, facts: &Facts, app: &Manifest, lang: &str) -> Result<Runtimes, Vec<Diag>> {
        let mut errors = Vec::new();
        let mut all: Vec<Runtime> = Vec::new();
        for library in needed(lir, facts, app, &mut errors) {
            match find(lir, &library, lang) {
                Some(dir) => read(app, &library, dir).map_or_else(|d| errors.push(d), |r| all.push(r)),
                None => {
                    let place = format!("libs/{library}/real/{lang}/{CONF}");
                    errors.push(refuse(app, format!("library `{library}` has no runtime for {lang} ({place})")));
                }
            }
        }
        // What a runtime requires can require more.
        let mut next = 0;
        while let Some(r) = all.get(next) {
            next += 1;
            for role in r.all("requires").map(String::from).collect::<Vec<_>>() {
                if all.iter().any(|r| r.fills(&role)) {
                    continue;
                }
                match find(lir, &role, lang) {
                    Some(dir) => read(app, &role, dir).map_or_else(|d| errors.push(d), |r| all.push(r)),
                    None => errors.push(refuse(app, format!("none of its libraries provides `{role}` for {lang}"))),
                }
            }
        }
        if !errors.is_empty() {
            return Err(errors);
        }
        let runs = |r: &Runtime| match &app.shape {
            Some(shape) => r.library == *shape,
            None => r.get("executable").is_some(),
        };
        let Some(runner) = all.iter().position(runs) else {
            return Err(vec![refuse(app, format!("it uses no library whose {lang} runtime runs an app"))]);
        };
        let runner = all.remove(runner);
        let executable = executable(app, &runner).map_err(|d| vec![d])?;
        Ok(Runtimes { runner, others: all, executable })
    }

    /// Every runtime, the runner first.
    pub fn all(&self) -> impl Iterator<Item = &Runtime> {
        std::iter::once(&self.runner).chain(&self.others)
    }

    /// The runtime that fills a role: its library is called that, or it `provides` it.
    pub fn provider(&self, role: &str) -> Option<&Runtime> {
        self.all().find(|r| r.fills(role))
    }
}

fn refuse(app: &Manifest, why: String) -> Diag {
    Diag::unsupported(app.span, format!("app {}: {why}", app.name)).with_decl(app.qualified.clone())
}

fn unreadable(path: &Path, e: &std::io::Error) -> Diag {
    Diag::load(format!("{}: {e}", path.display()))
}

/// The libraries an app needs, each once, in this order: shape, notes, triggers, handlers, foreign declarations. The
/// last two are of the whole program, not of what the app reaches: a printed project holds all of it.
fn needed(lir: &Lir, facts: &Facts, app: &Manifest, errors: &mut Vec<Diag>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |library: &str| {
        if !out.iter().any(|l| l == library) {
            out.push(library.to_string());
        }
    };
    app.shape.iter().for_each(|s| add(s));
    app.notes.iter().for_each(|n| add(&n.library));
    app.rules.iter().flat_map(|r| &lir.rule(*r).triggers).for_each(|t| add(&t.library));
    let ops = facts.rules.iter().chain(&facts.fns).flat_map(|fx| &fx.ops);
    ops.for_each(|(h, _)| add(&lir.handler(*h).library));
    let rules = lir.rules.iter().map(|r| (&r.info, &r.body));
    for (info, body) in rules.chain(lir.fns.iter().map(|f| (&f.info, &f.body))) {
        match body {
            Body::Extern(x) if x.library.is_empty() => errors.push(without_library(info, &x.symbol)),
            Body::Extern(x) => add(&x.library),
            Body::Expr(_) | Body::Machine(_) | Body::Template => {}
        }
    }
    out
}

fn without_library(info: &Info, symbol: &str) -> Diag {
    let what = format!("the foreign symbol `{symbol}` in an app: name its library, `\"<library>#{symbol}\"`");
    Diag::unsupported(info.span, what).with_decl(info.qualified.clone())
}

/// `real/<lang>/` of the library: where `use` found it, else beside a library that was found.
fn find(lir: &Lir, library: &str, lang: &str) -> Option<PathBuf> {
    let loaded = lir.libraries.iter().filter(|l| l.name == library).map(|l| PathBuf::from(&l.dir));
    let beside = lir.libraries.iter().filter_map(|l| Some(Path::new(&l.dir).parent()?.join(library)));
    loaded.chain(beside).map(|d| d.join("real").join(lang)).find(|d| d.join(CONF).is_file())
}

fn read(app: &Manifest, library: &str, dir: PathBuf) -> Result<Runtime, Diag> {
    let path = dir.join(CONF);
    let text = std::fs::read_to_string(&path).map_err(|e| unreadable(&path, &e))?;
    let conf = parse(&text).map_err(|(line, why)| {
        let at = format!("{}:{line}: {why}", path.display());
        Diag::new(Severity::Error, "E-UNSUPPORTED", at).with_decl(app.qualified.clone())
    })?;
    Ok(Runtime { library: library.to_string(), dir, conf })
}

/// The keys of a `runtime.conf`, or the line that is wrong and why.
fn parse(text: &str) -> Result<BTreeMap<String, Vec<String>>, (usize, String)> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (n, line) in (1..).zip(text.lines().map(str::trim)) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = line.split_once('=').map(|(k, v)| (k.trim(), v.trim())).unwrap_or((line, ""));
        if !ONCE.contains(&key) && !REPEATED.contains(&key) {
            return Err((n, format!("unknown key `{key}`")));
        }
        if value.is_empty() {
            return Err((n, format!("`{key}` has no value")));
        }
        let values = out.entry(key.to_string()).or_default();
        if ONCE.contains(&key) && !values.is_empty() {
            return Err((n, format!("`{key}` stands twice")));
        }
        values.push(value.to_string());
    }
    Ok(out)
}

/// The text of the app note the runner's `executable` names; without that note, the app's name in kebab case.
fn executable(app: &Manifest, runner: &Runtime) -> Result<String, Diag> {
    let named = runner.get("executable").and_then(|spec| {
        let (note, param) = spec.split_once('.')?;
        let note = app.notes.iter().find(|n| n.name == note)?;
        match &note.args.iter().find(|a| a.param == param)?.value {
            NoteValue::Text(t) => Some(t.clone()),
            NoteValue::Int(_)
            | NoteValue::Quantity { .. }
            | NoteValue::Variant { .. }
            | NoteValue::Bool(_)
            | NoteValue::Name(_)
            | NoteValue::List(_)
            | NoteValue::Expr(_) => None,
        }
    });
    let name = named.unwrap_or_else(|| kebab(&app.name));
    let plain = |c: char| c.is_ascii_alphanumeric() || "._-".contains(c);
    if name.is_empty() || !name.chars().all(plain) || name.starts_with(['-', '.']) {
        return Err(refuse(app, format!("an executable named {name:?}: letters, digits, `.`, `_` and `-` only")));
    }
    Ok(name)
}

fn copy(dir: &Path, into: &str, out: &mut Vec<OutFile>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        let name = path.file_name().and_then(|n| n.to_str());
        let name = name.ok_or_else(|| std::io::Error::other(format!("{}: not a UTF-8 name", path.display())))?;
        if name.starts_with('.') || name == "README.md" {
            continue;
        }
        let to = if into.is_empty() { name.to_string() } else { format!("{into}/{name}") };
        if path.is_dir() {
            copy(&path, &to, out)?;
        } else {
            out.push(OutFile::new(to, std::fs::read(&path)?, is_executable(&path)?));
        }
    }
    Ok(())
}

#[cfg(unix)]
fn is_executable(path: &Path) -> std::io::Result<bool> {
    use std::os::unix::fs::PermissionsExt;
    Ok(std::fs::metadata(path)?.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable(_: &Path) -> std::io::Result<bool> {
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_conf_has_known_keys_with_values_each_once_unless_it_may_repeat() {
        let conf = parse("# what\n\nentry = mod.rs\npackage = a 1\n  package = b 2\n").expect("a conf");
        assert_eq!((conf["entry"].as_slice(), conf["package"].len()), (["mod.rs".to_string()].as_slice(), 2));
        for (text, line, why) in [
            ("\ngem = ffi", 2, "unknown key `gem`"),
            ("entry", 1, "`entry` has no value"),
            ("link = a\nlink = b", 2, "`link` stands twice"),
        ] {
            assert_eq!(parse(text), Err((line, why.to_string())), "{text:?}");
        }
    }
}
