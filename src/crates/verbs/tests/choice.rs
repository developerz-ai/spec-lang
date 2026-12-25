//! `test` of some checks: those a name means, and those that could read something different since a commit.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_testing::Config;
use spec_lang_verbs::test::{all, named, since};
use spec_lang_verbs::{Overlay, Project};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn todo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../pocs/todo-app/src")
}

/// The names of the checks that `names` choose in the todo program.
fn chosen(names: &[&str]) -> Result<Vec<String>, String> {
    let loaded = Project::open(&todo()).unwrap().check(&Overlay::new()).unwrap();
    let p = &loaded.program.prog;
    named(&loaded, names).map(|cs| cs.into_iter().map(|c| c.name(p)).collect())
}

/// Every check of the todo program.
fn every() -> Vec<String> {
    let loaded = Project::open(&todo()).unwrap().check(&Overlay::new()).unwrap();
    all(&loaded).into_iter().map(|c| c.name(&loaded.program.prog)).collect()
}

fn why(name: &str) -> String {
    chosen(&[name]).unwrap_err()
}

#[test]
fn a_name_is_a_check_a_module_or_what_reaches_a_declaration() {
    let rows = |names: &[&str]| chosen(names).unwrap();
    assert_eq!(rows(&["todo.render.tag_text case[1]"]), ["todo.render.tag_text case[1]"]);
    assert_eq!(rows(&["tag_text case[1]"]), ["todo.render.tag_text case[1]"]);
    // The module, by its whole name or the end of it, and nothing of another.
    assert!(rows(&["todo.laws"]).iter().all(|c| c.starts_with("todo.laws.")));
    assert_eq!((rows(&["laws"]).len(), rows(&["todo.laws"]).len()), (7, 7));
    // A directory of modules is all of them.
    assert_eq!(rows(&["todo"]), every());
    // A declaration: its own checks and those that name it, however far.
    assert_eq!(rows(&["next_only_grows"]), ["todo.laws.next_only_grows"]);
    let badge = rows(&["todo.render.tag_text"]);
    assert!(badge.contains(&"todo.render.line case[0]".to_string()) && badge.len() < every().len(), "{badge:?}");
}

#[test]
fn several_names_choose_each_check_once_in_the_order_of_the_program() {
    let both = chosen(&["todo.tests.scenarios", "todo.laws", "next_only_grows"]).unwrap();
    let laws = both.iter().position(|c| !c.starts_with("todo.laws."));
    assert_eq!(laws, Some(7), "{both:?}");
    assert_eq!(both.len(), 7 + chosen(&["todo.tests.scenarios"]).unwrap().len());
}

#[test]
fn a_name_that_chooses_nothing_is_refused() {
    assert_eq!(why("nope"), "`nope` names nothing in this program");
    assert_eq!(why("board.reopne"), "`board.reopne` names nothing in this program: did you mean `todo.board.reopen`?");
    assert_eq!(why("todo.lawz"), "`todo.lawz` names nothing in this program: did you mean `todo.laws`?");
    assert_eq!(
        why("todo.render.tag_t"),
        "`todo.render.tag_t` names nothing in this program: did you mean `todo.render.tag_text`?"
    );
    assert_eq!(why("apps"), "`apps` has no check");
    assert_eq!(why("todo.render.tag_text case[9]"), "the program has no check `todo.render.tag_text case[9]`");
    assert!(chosen(&["todo.laws", "nope"]).is_err(), "one that is right does not hide one that is wrong");
}

/// A repository with a small program and a library in it.
struct Repo(PathBuf);

const MAIN: &str = "use sums;\nuse shop;\nfn one() -> Int = 1;\ntest ones = { assert one() == 1; }\n\
    test twos = { assert sums.two() == 2; }\ntest sold = { shop.sell(); assert shop.n == 1; }\n";

impl Repo {
    fn new(name: &str) -> Repo {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("choice-{name}"));
        let _ = fs::remove_dir_all(&dir);
        let repo = Repo(dir);
        repo.write("src/main.slg", MAIN);
        repo.write("src/sums.slg", "pub fn two() -> Int = 2;\n");
        repo.write("libs/shop/vocab.slg", "@allows(app) note shop_note(name: Text);\n");
        repo.write(
            "libs/shop/contract.slg",
            "state n: Int = 0;\n@why(\"sold\") @uses(n.read, n.write) pub rule sell() = { n = n + 1; }\n",
        );
        repo.git(&["init", "-q", "."]);
        repo.commit();
        repo
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn git(&self, args: &[&str]) {
        let who = ["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"];
        let mut git = Command::new("git");
        // Under a git hook these name the repository of the hook, and `commit` would write to that one.
        for of_a_hook in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_COMMON_DIR", "GIT_OBJECT_DIRECTORY"] {
            git.env_remove(of_a_hook);
        }
        let out = git.arg("-C").arg(&self.0).args(who).args(args).output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    }

    fn commit(&self) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "--allow-empty", "-m", "one"]);
    }

    fn since(&self, rev: &str) -> Result<Vec<String>, String> {
        let project = Project::open(&self.0.join("src")).unwrap();
        let loaded = project.check(&Overlay::new()).unwrap_or_else(|e| panic!("{:?}", e.errors()));
        let p = &loaded.program.prog;
        assert_eq!(all(&loaded).len(), 3);
        Ok(since(&project, &loaded, rev, &Config::default())?.into_iter().map(|c| c.name(p)).collect())
    }
}

const ALL: [&str; 3] = ["main.ones", "main.twos", "main.sold"];

#[test]
fn since_a_commit_only_what_reads_something_else() {
    let repo = Repo::new("since");
    assert_eq!(repo.since("HEAD").unwrap(), [""; 0]);
    repo.write("src/main.slg", &format!("// Laid out anew.\n\n{MAIN}"));
    assert_eq!(repo.since("HEAD").unwrap(), [""; 0]);
    repo.write("src/sums.slg", "pub fn two() -> Int = 1 + 1;\n");
    assert_eq!(repo.since("HEAD").unwrap(), ["main.twos"]);
    // Committed or not is the same; an older commit is asked by its name.
    repo.commit();
    assert_eq!(repo.since("HEAD").unwrap(), [""; 0]);
    assert_eq!(repo.since("HEAD~1").unwrap(), ["main.twos"]);
}

#[test]
fn since_a_commit_with_another_library_or_with_errors_everything() {
    let repo = Repo::new("whole");
    repo.write("libs/shop/pretend.slg", "// One more file of the library.\n");
    assert_eq!(repo.since("HEAD").unwrap(), ALL);
    repo.commit();
    assert_eq!(repo.since("HEAD").unwrap(), [""; 0]);
    repo.write("src/sums.slg", "pub fn two() -> Int = ;\n");
    repo.commit();
    repo.write("src/sums.slg", "pub fn two() -> Int = 2;\n");
    assert_eq!(repo.since("HEAD").unwrap(), ALL);
    assert_eq!(repo.since("HEAD~1").unwrap(), [""; 0]);
}

/// A file somebody deleted since is in the program of then.
#[test]
fn since_a_commit_that_had_another_file() {
    let repo = Repo::new("gone");
    repo.write("src/more.slg", "pub fn two() -> Int = 2;\n");
    repo.write("src/out/more.slg", "this is no program");
    repo.write("src/main.slg", &MAIN.replace("sums", "more"));
    repo.commit();
    fs::remove_file(repo.0.join("src/more.slg")).unwrap();
    repo.write("src/main.slg", MAIN);
    assert_eq!(repo.since("HEAD").unwrap(), ["main.twos"]);
}

#[test]
fn a_revision_that_is_none_is_said_to_be_none() {
    let repo = Repo::new("none");
    for rev in ["nope", "--all", "", "HEAD:src"] {
        let why = repo.since(rev).unwrap_err();
        assert!(why.starts_with(&format!("`{rev}` is no commit")), "{why}");
    }
}
