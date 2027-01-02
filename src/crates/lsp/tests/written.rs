//! What an editor writes for somebody who only pointed at a place is a program that checks, where it was one before.
//! `SPEC_LANG_PROGRAMS=all` asks it of every program of the corpus and of the proofs of concept, and for more names.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use spec_lang_ledger::Lock;
use spec_lang_verbs::{Overlay, Project};
use spec_lang_wire::{Json, Object};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use support::{Editor, get, json};

/// Small ones of several modules, where a move finds a circle of `use`, a private name and the state of another module.
const FEW: [&str; 4] = ["laws-given-a-world", "types-errors-by-path", "f34-host-names", "app-starts"];

/// Whether every program is asked, and for more names.
fn is_wide() -> bool {
    std::env::var("SPEC_LANG_PROGRAMS").is_ok()
}

type Files = BTreeMap<String, String>;

fn read(dir: &Path, under: &Path, out: &mut Files) {
    for entry in std::fs::read_dir(under).unwrap().map(|e| e.unwrap().path()) {
        if entry.is_dir() {
            read(dir, &entry, out);
        } else if entry.extension().is_some_and(|x| x == "slg") || entry.ends_with("spec-lang.lock") {
            let path = entry.strip_prefix(dir).unwrap().display().to_string().replace('\\', "/");
            out.insert(path, std::fs::read_to_string(&entry).unwrap());
        }
    }
}

/// Those named in `SPEC_LANG_PROGRAMS`, or `all`; `1/4` behind it is the second of four parts.
fn programs() -> Vec<PathBuf> {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let corpus = repo.join("src/corpus");
    let asked = std::env::var("SPEC_LANG_PROGRAMS").unwrap_or_else(|_| FEW.join(" "));
    let mut words = asked.split_whitespace();
    if !asked.starts_with("all") {
        return words.map(|name| corpus.join(name)).collect();
    }
    let part = words.nth(1).and_then(|part| part.split_once('/')).unwrap_or(("0", "1"));
    let (i, of): (usize, usize) = (part.0.parse().unwrap(), part.1.parse().unwrap());
    let inside = |dir: PathBuf| std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path());
    let pocs = inside(repo.join("pocs")).map(|poc| poc.join("src"));
    let mut all: Vec<PathBuf> = inside(corpus).chain(pocs).filter(|p| p.is_dir()).collect();
    all.sort();
    all.into_iter().skip(i).step_by(of).collect()
}

/// A project, an editor that has all of it open, and how often it was asked for something that writes.
struct Asked {
    e: Editor,
    name: String,
    project: Project,
    made: BTreeMap<&'static str, [usize; 2]>,
    wrong: Vec<String>,
}

impl Asked {
    /// `what` was asked for and came to this: a refusal is as good as an edit after which the program checks.
    fn holds(&mut self, kind: &'static str, what: &str, came: Result<Json, Json>) {
        let count = self.made.entry(kind).or_default();
        let Ok(edit) = came else {
            count[1] += 1;
            return;
        };
        if edit == Json::Null {
            return;
        }
        count[0] += 1;
        let changed = self.e.applied(&edit);
        let texts: Overlay = changed.into_iter().map(|(path, text)| (PathBuf::from(path), Some(text))).collect();
        if let Err(stopped) = self.project.check(&texts) {
            let errors: Vec<String> = stopped.errors().iter().map(|d| format!("{}: {}", d.code, d.message)).collect();
            self.wrong.push(format!("{} {kind} {what}: {}", self.name, errors.join(" | ")));
        }
    }

    fn at(&self, path: &str, offset: usize) -> Json {
        let before = &self.e.docs[path][..offset];
        let unit = before.rsplit('\n').next().unwrap().encode_utf16().count();
        Object::new().set("line", before.matches('\n').count()).set("character", unit).into()
    }

    fn about(&self, path: &str) -> Object {
        Object::new().set("textDocument", Object::new().set("uri", self.e.uri(path)))
    }

    /// Every word of a file, once for each that is the first of its line and spelling.
    fn words(&self, path: &str) -> Vec<(usize, String)> {
        let text = &self.e.docs[path];
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        let mut out = Vec::new();
        let mut at = 0;
        while let Some(lo) = text[at..].find(is_word).map(|i| at + i) {
            let hi = text[lo..].find(|c| !is_word(c)).map_or(text.len(), |i| lo + i);
            out.push((lo, text[lo..hi].to_string()));
            at = hi;
        }
        out
    }

    /// Each name of a file gets a new one, and one that is there already.
    fn renames(&mut self, path: &str) {
        let words = self.words(path);
        let mut done = BTreeSet::new();
        let others: Vec<String> = words.iter().map(|(_, w)| w.clone()).collect::<BTreeSet<_>>().into_iter().collect();
        for (i, (lo, word)) in words.iter().enumerate() {
            let place = self.about(path).set("position", self.at(path, *lo));
            let Ok(there) = self.e.ask("textDocument/prepareRename", &Json::from(place.clone()).to_string()) else {
                continue;
            };
            // A word that means the same as one before it is one of its uses.
            let found = self.e.ask("textDocument/definition", &Json::from(place.clone()).to_string());
            if there == Json::Null || !done.insert(format!("{found:?} {word}")) {
                continue;
            }
            let is_large = word.starts_with(char::is_uppercase);
            let new = if is_large { "Zz9".to_string() } else { "zz9".to_string() };
            let taken = others.iter().cycle().skip(i % others.len()).take(others.len());
            let taken = taken.filter(|o| *o != word && o.starts_with(char::is_uppercase) == is_large);
            let taken = taken.take(if is_wide() { 2 } else { 1 }).cloned();
            let of_the_language = ["by", "it"].iter().take(if is_wide() { 2 } else { 0 }).map(|w| w.to_string());
            for to in taken.chain([new]).chain(of_the_language).collect::<Vec<_>>() {
                let came =
                    self.e.ask("textDocument/rename", &Json::from(place.clone().set("newName", &to)).to_string());
                self.holds("rename", &format!("{path}:{lo} {word} -> {to}"), came);
            }
        }
    }

    fn whole(&self, path: &str) -> Object {
        let end = self.at(path, self.e.docs[path].len());
        self.about(path).set("range", Object::new().set("start", self.at(path, 0)).set("end", end))
    }

    /// Each hint that can be taken into the text.
    fn hints(&mut self, path: &str) {
        let all = self.e.ask("textDocument/inlayHint", &Json::from(self.whole(path)).to_string()).unwrap();
        for hint in all.as_arr().unwrap_or_default() {
            let Some(edits) = hint.get("textEdits") else { continue };
            let edit = Object::new().set("changes", Object::new().set(self.e.uri(path), edits.clone()));
            self.holds("hint", &format!("{path} {}", get(hint, "label")), Ok(edit.into()));
        }
    }

    /// Each edit that mends what is said of a file, and each move of a declaration of it.
    fn actions(&mut self, path: &str) {
        let context = json(r#"{"diagnostics":[],"only":["quickfix","source.fixAll"]}"#);
        let params = self.whole(path).set("context", context);
        let all = self.e.ask("textDocument/codeAction", &Json::from(params).to_string()).unwrap();
        for action in all.as_arr().unwrap_or_default() {
            if let Some(edit) = action.get("edit") {
                self.holds("mend", &format!("{path} {}", get(action, "title")), Ok(edit.clone()));
            }
        }
        for (lo, word) in self.words(path) {
            let place = self.at(path, lo);
            let context = json(r#"{"diagnostics":[],"only":["refactor.move"]}"#);
            let range = Object::new().set("start", place.clone()).set("end", place);
            let params = Json::from(self.about(path).set("range", range).set("context", context));
            let all = self.e.ask("textDocument/codeAction", &params.to_string()).unwrap();
            for action in all.as_arr().unwrap_or_default() {
                let command = get(action, "command");
                let params = Object::new()
                    .set("command", get(command, "command").clone())
                    .set("arguments", get(command, "arguments").clone());
                self.e.asked.clear();
                let came = self.e.ask("workspace/executeCommand", &Json::from(params).to_string()).map(|_| {
                    loop {
                        let is_it = |a: &&Json| a.get("method").and_then(Json::as_str) == Some("workspace/applyEdit");
                        if let Some(asked) = self.e.asked.iter().find(is_it) {
                            return get(asked, "params/edit").clone();
                        }
                        self.e.hear();
                    }
                });
                self.holds("move", &format!("{path}:{lo} {word}: {}", get(action, "title")), came);
            }
        }
    }
}

#[test]
fn what_an_editor_writes_checks() {
    let (mut wrong, mut made) = (Vec::new(), BTreeMap::<&str, [usize; 2]>::new());
    for dir in programs() {
        let mut files = Files::new();
        read(&dir, &dir, &mut files);
        // As `spec-lang init` leaves a project: without one an editor has to guess where it begins.
        files.entry(Lock::FILE.to_string()).or_insert_with(|| Lock::default().to_string());
        let name = dir.display().to_string();
        let name = name.trim_end_matches("/src").rsplit('/').next().unwrap().to_string();
        let given: Vec<(&str, &str)> = files.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect();
        let e = Editor::open_on(&format!("written-{name}"), &given);
        let Ok(project) = Project::open(&e.dir) else { continue };
        if project.check(&Overlay::new()).is_err() {
            continue;
        }
        let mut asked = Asked { e, name, project, made: BTreeMap::new(), wrong: Vec::new() };
        let paths: Vec<String> = files.keys().filter(|p| p.ends_with(".slg")).cloned().collect();
        paths.iter().for_each(|p| asked.e.open(p));
        for path in &paths {
            asked.hints(path);
            asked.actions(path);
            asked.renames(path);
        }
        for (kind, [some, none]) in &asked.made {
            let all = made.entry(kind).or_default();
            *all = [all[0] + some, all[1] + none];
        }
        wrong.extend(asked.wrong);
    }
    println!("written and refused: {made:?}");
    assert!(
        ["hint", "move", "rename"].iter().all(|kind| made.get(kind).is_some_and(|[some, _]| *some > 0)),
        "{made:?}"
    );
    assert!(wrong.is_empty(), "{} do not check:\n{}", wrong.len(), wrong.join("\n"));
}
