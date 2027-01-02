//! A project on disk: edits that are not written yet, and writing them.

#![allow(clippy::unwrap_used, clippy::panic)]

use spec_lang_verbs::reading::Reading;
use spec_lang_verbs::{Overlay, Project, Stage, Stopped};
use spec_lang_wire::shown;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Barrier;

/// A project of its own for each test: `a.slg` with `one`, `shop/b.slg` with `two`, which needs it.
fn project(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("project-{name}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("shop")).unwrap();
    fs::write(dir.join("a.slg"), "pub fn one() -> Int = 1;\r\n").unwrap();
    fs::write(dir.join("shop/b.slg"), "use a.one;\nfn two() -> Int = one() + 1;\n").unwrap();
    dir
}

fn edits(all: &[(&str, Option<&str>)]) -> Overlay {
    all.iter().map(|(path, text)| (PathBuf::from(path), text.map(str::to_string))).collect()
}

/// Every file under `dir` with its text, hidden ones too.
fn files(dir: &Path) -> Vec<(String, String)> {
    let mut found: Vec<PathBuf> = vec![dir.to_path_buf()];
    let mut out = Vec::new();
    while let Some(path) = found.pop() {
        if path.is_dir() {
            found.extend(fs::read_dir(&path).unwrap().map(|e| e.unwrap().path()));
        } else if let Ok(text) = fs::read_to_string(&path) {
            out.push((shown(path.strip_prefix(dir).unwrap()), text));
        }
    }
    out.sort();
    out
}

#[test]
fn an_edit_that_is_not_written_loads_as_if_it_were() {
    let dir = project("overlay");
    let before = files(&dir);
    let project = Project::open(&dir).unwrap();
    let names = |edits: &Overlay| {
        let loaded = project.check(edits).unwrap();
        loaded.index().decls.iter().map(|d| d.name.clone()).collect::<Vec<_>>()
    };
    assert_eq!(names(&Overlay::new()), ["a.one", "shop.b.two"]);
    let replaced = edits(&[("a.slg", Some("pub fn one() -> Int = 1;\nfn more() -> Int = 0;\n"))]);
    assert_eq!(names(&replaced), ["a.one", "a.more", "shop.b.two"]);
    assert_eq!(names(&edits(&[("c.slg", Some("fn three() -> Int = 3;\n"))])), ["a.one", "c.three", "shop.b.two"]);
    assert_eq!(names(&edits(&[("shop/b.slg", None)])), ["a.one"]);
    match project.check(&edits(&[("a.slg", None)])) {
        Err(stopped @ Stopped::Loading { .. }) => assert_eq!(stopped.stage(), Stage::Check),
        other => panic!("`one` is gone, and it loads: {other:?}"),
    }
    assert_eq!(files(&dir), before, "nothing of it is on disk");
}

/// The loader's errors and the check stage's are of one stage, and only the second kind has a program.
/// `test --watch` waits for something else than it has read, so its answer has to be about just that.
#[test]
fn a_program_is_what_was_read_whatever_is_written_meanwhile() {
    let dir = project("as-read");
    let library = |text: &str| {
        fs::create_dir_all(dir.join("libs/pair")).unwrap();
        fs::write(dir.join("libs/pair/contract.slg"), text).unwrap();
    };
    library("pub fn two() -> Int = 2;\n");
    fs::write(dir.join("shop/b.slg"), "use pair;\nfn four() -> Int = 2 * pair.two();\n").unwrap();
    let root = dir.join("shop");
    let opened = Project::open(&root);
    let reading = Reading::of(&root, &opened);
    library("pub fn other() -> Int = 2;\n");
    let project = opened.unwrap();
    assert!(project.check(&Overlay::new()).is_err(), "it reads its library when it is asked");
    assert!(project.as_read(&reading).check(&Overlay::new()).is_ok());
    let again = Reading::of(&root, &Project::open(&root));
    assert_eq!(again.changed(&reading), [shown(dir.canonicalize().unwrap().join("libs/pair/contract.slg"))]);
}

#[test]
fn a_program_stops_at_the_first_stage_with_errors() {
    let dir = project("stages");
    let project = Project::open(&dir).unwrap();
    let stopped = |text: &str| project.check(&edits(&[("a.slg", Some(text))])).unwrap_err();
    let syntax = stopped("pub fn one( = 1;\nfn f() -> Int = nowhere();\n");
    assert_eq!((syntax.stage(), syntax.errors().len()), (Stage::Parse, 1));
    assert!(matches!(stopped("pub fn one() -> Int = nowhere();\n"), Stopped::Loading { stage: Stage::Check, .. }));
    let state = "pub fn one() -> Int = 1;\ntype Small = 1..=5;\nconst n: Small = 9;\n";
    assert!(matches!(stopped(state), Stopped::Checking { .. }));
}

#[test]
fn a_commit_writes_what_was_loaded() {
    let dir = project("commit");
    let mut project = Project::open(&dir).unwrap();
    let all =
        [("a.slg", None), ("new/c.slg", Some("fn c() -> Int = 3;\n")), ("shop/b.slg", Some("fn b() -> Int = 2;\n"))];
    let loaded = project.load(&edits(&all)).unwrap().index().program();
    project.commit(&edits(&all)).unwrap();
    let text = |file: &str, text: &str| (file.to_string(), text.to_string());
    let lock = text("spec-lang.lock", "{\n  \"format\": 1,\n  \"moves\": {}\n}\n");
    assert_eq!(
        files(&dir),
        [text("new/c.slg", "fn c() -> Int = 3;\n"), text("shop/b.slg", "fn b() -> Int = 2;\n"), lock]
    );
    for project in [project, Project::open(&dir).unwrap()] {
        assert_eq!(project.load(&Overlay::new()).unwrap().index().program(), loaded);
    }
}

#[test]
fn a_commit_never_overwrites_what_it_has_not_read() {
    let dir = project("behind");
    let mut project = Project::open(&dir).unwrap();
    let both = edits(&[("a.slg", Some("fn mine() -> Int = 1;\n")), ("shop/b.slg", None)]);
    fs::write(dir.join("shop/b.slg"), "fn theirs() -> Int = 1;\n").unwrap();
    let error = project.commit(&both).unwrap_err().to_string();
    assert!(error.contains("shop/b.slg: changed on disk since it was read"), "{error}");
    assert_eq!(fs::read_to_string(dir.join("a.slg")).unwrap(), "pub fn one() -> Int = 1;\r\n");
    // A file nobody here knew of.
    fs::write(dir.join("d.slg"), "").unwrap();
    assert!(project.commit(&edits(&[("d.slg", Some("fn d() -> Int = 1;\n"))])).is_err());
}

#[test]
fn a_commit_stays_inside_the_project() {
    let dir = project("inside");
    let outside = dir.with_file_name("project-inside-out.slg");
    let _ = fs::remove_file(&outside);
    let mut project = Project::open(&dir).unwrap();
    for path in ["../project-inside-out.slg", outside.to_str().unwrap(), "shop/../../project-inside-out.slg"] {
        let error = project.commit(&edits(&[("a.slg", None), (path, Some(""))])).unwrap_err().to_string();
        assert!(error.contains("not a path inside the project"), "{path}: {error}");
        assert!(!outside.exists() && dir.join("a.slg").exists(), "{path}");
    }
}

/// The last file cannot be written: its directory is a link to nowhere.
#[cfg(unix)]
#[test]
fn a_commit_that_fails_half_way_leaves_every_file_as_it_was() {
    let dir = project("half");
    std::os::unix::fs::symlink("nowhere", dir.join("link")).unwrap();
    let mut project = Project::open(&dir).unwrap();
    let before = files(&dir);
    let some = edits(&[
        ("a.slg", None),
        ("b.slg", Some("fn b() -> Int = 1;\n")),
        ("link/c.slg", Some("fn c() -> Int = 1;\n")),
    ]);
    let error = project.commit(&some).unwrap_err().to_string();
    assert!(error.contains("link/c.slg"), "{error}");
    let mut after = files(&dir);
    after.retain(|(file, _)| file != "spec-lang.lock");
    assert_eq!(after, before);
}

/// A file lock belongs to who opened the file, so threads that open the project apart are as good as processes.
#[test]
fn commits_come_one_after_the_other() {
    const EACH: usize = 20;
    let dir = project("race");
    fs::write(dir.join("a.slg"), "").unwrap();
    let add_a_line = || {
        loop {
            let mut project = Project::open(&dir).unwrap();
            let text = fs::read_to_string(dir.join("a.slg")).unwrap() + "// one more\n";
            if project.commit(&edits(&[("a.slg", Some(&text))])).is_ok() {
                return;
            }
        }
    };
    std::thread::scope(|s| {
        (0..4).for_each(|_| {
            s.spawn(|| (0..EACH).for_each(|_| add_a_line()));
        });
    });
    assert_eq!(fs::read_to_string(dir.join("a.slg")).unwrap().lines().count(), 4 * EACH, "a line is lost");
    assert_eq!(files(&dir).len(), 3, "a.slg, shop/b.slg and the lock file, nothing left over");
}

/// The last file of a project can go too: what is left is no program.
#[test]
fn a_project_without_a_file_is_an_error() {
    let project = Project::open(&project("empty")).unwrap();
    let stopped = project.load(&edits(&[("a.slg", None), ("shop/b.slg", None)])).unwrap_err();
    assert_eq!(stopped.stage(), Stage::Parse);
    assert!(stopped.errors()[0].message.ends_with("project-empty: no .slg files"), "{:?}", stopped.errors());
}

/// A project gets its lock file from whoever commits first, and there is one, however many come at once.
#[test]
fn first_commits_share_one_lock_file() {
    const AT_ONCE: usize = 8;
    for _ in 0..40 {
        let dir = project("first");
        let start = Barrier::new(AT_ONCE);
        let add_a_file = |i: usize| {
            let mut project = Project::open(&dir).unwrap();
            start.wait();
            project.commit(&edits(&[(&format!("new{i}.slg"), Some(""))])).unwrap();
        };
        std::thread::scope(|s| {
            for i in 0..AT_ONCE {
                let add_a_file = &add_a_file;
                s.spawn(move || add_a_file(i));
            }
        });
        assert_eq!(files(&dir).len(), 3 + AT_ONCE, "{:?}", files(&dir));
    }
}

#[test]
fn a_command_that_names_no_project_means_the_nearest_lock_file() {
    let dir = project("nearest");
    let deep = dir.join("shop/deep");
    fs::create_dir_all(&deep).unwrap();
    assert_eq!(Project::nearest(&deep), deep);
    for locked in [&dir, &dir.join("shop"), &deep] {
        fs::write(locked.join("spec-lang.lock"), "").unwrap();
        assert_eq!(Project::nearest(&deep), locked);
    }
}
