//! A change of a program in a repository of its own, asked of `land`.

#![allow(dead_code, reason = "each test file uses some of it")]

use spec_lang_wire::Json;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A repository with one commit, whose program is `shop.slg`, and how hard `land` looks at it.
pub struct Repo(pub PathBuf, &'static [&'static str]);

impl Repo {
    pub fn new(name: &str, program: &str) -> Repo {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("land").join(name);
        if dir.exists() {
            std::fs::remove_dir_all(&dir).unwrap();
        }
        std::fs::create_dir_all(&dir).unwrap();
        let repo = Repo(dir, &[]);
        repo.git(&["init", "-q", "-b", "main", "."]);
        repo.write(program);
        repo.commit("one");
        repo
    }

    pub fn write(&self, program: &str) {
        std::fs::write(self.0.join("shop.slg"), program).unwrap();
    }

    /// One whose program is `hall.slg`. What is asked of it a few runs show.
    pub fn quick(name: &str, program: &str) -> Repo {
        let repo = Repo(Repo::new(name, "").0, &["--runs", "20", "--traces", "10", "--steps", "10"]);
        std::fs::remove_file(repo.0.join("shop.slg")).unwrap();
        repo.write_hall(program);
        repo.commit("two");
        repo
    }

    pub fn write_hall(&self, program: &str) {
        std::fs::write(self.0.join("hall.slg"), program).unwrap();
    }

    pub fn run(&self, bin: &str, args: &[&str]) -> Output {
        let mut command = Command::new(bin);
        // Under a git hook these name the repository of the hook.
        for of_a_hook in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_COMMON_DIR", "GIT_OBJECT_DIRECTORY"] {
            command.env_remove(of_a_hook);
        }
        command.args(args).current_dir(&self.0).output().unwrap()
    }

    pub fn git(&self, args: &[&str]) {
        let who = ["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"];
        let out = self.run("git", &[&who, args].concat());
        assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
    }

    pub fn commit(&self, message: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "--allow-empty", "-m", message]);
    }

    pub fn land(&self, args: &[&str]) -> (Option<i32>, String, String) {
        let out = self.run(env!("CARGO_BIN_EXE_spec-lang"), &[&["land"], args, self.1].concat());
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
        (out.status.code(), text(&out.stdout), text(&out.stderr))
    }

    pub fn json(&self, base: &str) -> (Option<i32>, Json) {
        let (code, out, err) = self.land(&[base, "--json"]);
        assert_eq!((out.lines().count(), err.as_str()), (1, ""), "{out}");
        (code, Json::parse(&out).unwrap())
    }
}

pub fn at<'j>(j: &'j Json, path: &str) -> &'j Json {
    path.split('.').fold(j, |j, key| j.get(key).unwrap_or_else(|| panic!("no {key} of {path} in {j}")))
}

pub fn list<'j>(j: &'j Json, path: &str) -> &'j [Json] {
    at(j, path).as_arr().unwrap()
}

/// `program` with each `is` for its `was`.
pub fn changed(program: &str, edits: &[(&str, &str)]) -> String {
    edits.iter().fold(program.to_string(), |text, (was, is)| {
        assert!(text.contains(was), "{was}");
        text.replace(was, is)
    })
}

/// What is weaker than in the last commit: each declaration with what is said of it in one text.
pub fn said(repo: &Repo) -> (Option<i32>, Vec<(String, String)>) {
    let (code, reply) = repo.json("HEAD");
    (code, under(&reply, "weaker"))
}

/// Under `key`, each declaration with what is said of it in one text.
pub fn under(reply: &Json, key: &str) -> Vec<(String, String)> {
    let of = |x: &Json| {
        let text = |key: &str| x.get(key).and_then(Json::as_str).map(str::to_string);
        let all = |key: &str| x.get(key).and_then(Json::as_arr).unwrap_or_default().iter();
        let shown = |key: &'static str| all(key).map(move |w| format!("{key} {}", at(w, "asks").as_str().unwrap()));
        let what = all("what").map(|line| line.as_str().unwrap().to_string()).chain(text("how")).chain(text("why"));
        let said: Vec<String> = what.chain(shown("passesNow")).chain(shown("refusedNow")).collect();
        (text("decl").unwrap(), said.join("\n"))
    };
    list(reply, &format!("result.{key}")).iter().map(of).collect()
}
