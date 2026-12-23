//! `spec-lang land` from a shell: what is weaker than where the change left its branch, and who said a word of it.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_wire::Json;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const SHOP: &str = "\
type Percent = 0..=100;
type Order(day: Int, paid: Bool = true);
state orders: Map[Int, Order];

fn late(days: Int) -> Bool = days > 30;

rule place(no: 1..=9, day: 0..=1000) = { orders[no] = Order(day); }

@guard(no in orders else Unknown)
@guard(not late(today - orders[no].day) else Expired)
rule refund(no: 1..=9, today: 0..=2000) = { orders.remove(no); }

@cases((100, 10) -> 90, (50, 100) -> 0)
fn cut(price: Int, by: Percent) -> Int = price - (price * by).div(100, floor);

law one_day(t: Trace[place]) = t.steps.all(s => s.after.orders[s.event.no].day == s.event.day);

test back = {
  place(1, day: 0);
  refund(1, today: 30);
  refund(1, today: 30) -> fail Unknown;
}
";

/// A repository with one commit, whose program is `shop.slg`.
struct Repo(PathBuf);

impl Repo {
    fn new(name: &str, program: &str) -> Repo {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("land").join(name);
        if dir.exists() {
            std::fs::remove_dir_all(&dir).unwrap();
        }
        std::fs::create_dir_all(&dir).unwrap();
        let repo = Repo(dir);
        repo.git(&["init", "-q", "-b", "main", "."]);
        repo.write(program);
        repo.commit("one");
        repo
    }

    fn write(&self, program: &str) {
        std::fs::write(self.0.join("shop.slg"), program).unwrap();
    }

    fn run(&self, bin: &str, args: &[&str]) -> Output {
        let mut command = Command::new(bin);
        // Under a git hook these name the repository of the hook.
        for of_a_hook in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_COMMON_DIR", "GIT_OBJECT_DIRECTORY"] {
            command.env_remove(of_a_hook);
        }
        command.args(args).current_dir(&self.0).output().unwrap()
    }

    fn git(&self, args: &[&str]) {
        let who = ["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"];
        let out = self.run("git", &[&who, args].concat());
        assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
    }

    fn commit(&self, message: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "--allow-empty", "-m", message]);
    }

    fn land(&self, args: &[&str]) -> (Option<i32>, String, String) {
        let out = self.run(env!("CARGO_BIN_EXE_spec-lang"), &[&["land"], args].concat());
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
        (out.status.code(), text(&out.stdout), text(&out.stderr))
    }

    fn json(&self, base: &str) -> (Option<i32>, Json) {
        let (code, out, err) = self.land(&[base, "--json"]);
        assert_eq!((out.lines().count(), err.as_str()), (1, ""), "{out}");
        (code, Json::parse(&out).unwrap())
    }
}

fn at<'j>(j: &'j Json, path: &str) -> &'j Json {
    path.split('.').fold(j, |j, key| j.get(key).unwrap_or_else(|| panic!("no {key} of {path} in {j}")))
}

fn list<'j>(j: &'j Json, path: &str) -> &'j [Json] {
    at(j, path).as_arr().unwrap()
}

/// What is weaker when `was` in the shop is `is`: each declaration with what is said of it in one text.
fn weaker(name: &str, edits: &[(&str, &str)]) -> (Option<i32>, Vec<(String, String)>) {
    let changed = edits.iter().fold(SHOP.to_string(), |text, (was, is)| {
        assert!(text.contains(was), "{was}");
        text.replace(was, is)
    });
    let repo = Repo::new(name, SHOP);
    repo.write(&changed);
    let (code, reply) = repo.json("HEAD");
    let of = |w: &Json| {
        let what: Vec<&str> = list(w, "what").iter().map(|x| x.as_str().unwrap()).collect();
        let shown = |key: &str| {
            let all = w.get(key).and_then(Json::as_arr).unwrap_or_default().iter();
            all.map(|x| format!("{key} {}", at(x, "asks").as_str().unwrap())).collect::<Vec<_>>().join("\n")
        };
        let said = format!("{}\n{}\n{}", what.join("\n"), shown("passesNow"), shown("refusedNow"));
        (at(w, "decl").as_str().unwrap().to_string(), said)
    };
    (code, list(&reply, "result.weaker").iter().map(of).collect())
}

/// One declaration is weaker, and these texts are in what is said of it.
fn one(name: &str, edits: &[(&str, &str)], decl: &str, says: &[&str]) {
    let (code, all) = weaker(name, edits);
    let [(of, said)] = &all[..] else { panic!("{name}: {all:?}") };
    assert_eq!((code, of.as_str()), (Some(3), decl), "{name}: {said}");
    for part in says {
        assert!(said.contains(part), "{name}: no {part:?} in\n{said}");
    }
}

#[test]
fn a_guard_that_lets_more_in_or_less() {
    // Red weighs more than weaker: the test of the program sees it, too.
    let (code, all) = weaker("guard-gone", &[("@guard(no in orders else Unknown)\n", "")]);
    let [(of, said)] = &all[..] else { panic!("{all:?}") };
    assert_eq!((code, of.as_str()), (Some(1), "shop.refund"), "{said}");
    assert!(said.contains("`@guard(no in orders else Unknown)` is gone"), "{said}");
    one(
        "guard-wider",
        &[("not late(today - orders[no].day)", "today - orders[no].day <= 60")],
        "shop.refund",
        &["is `@guard(today - orders[no].day <= 60 else Expired)` now", "passesNow refund(1, today: 31)"],
    );
    one(
        "guard-new",
        &[("rule refund", "@guard(today < 100 else Closed)\nrule refund")],
        "shop.refund",
        &["`@guard(today < 100 else Closed)` is new", "refusedNow refund("],
    );
}

#[test]
fn what_a_rule_leans_on() {
    let (code, all) = weaker("through", &[("days > 30", "days > 40")]);
    let refund = all.iter().find(|(decl, _)| decl == "shop.refund").unwrap_or_else(|| panic!("{all:?}"));
    assert_eq!(code, Some(3));
    assert!(
        refund.1.contains("it leans on shop.late") && refund.1.contains("passesNow refund(1, today: 31)"),
        "{all:?}"
    );
}

#[test]
fn a_type_that_takes_more_or_less() {
    let says =
        |all: &[(String, String)], decl: &str| all.iter().find(|(d, _)| d == decl).cloned().unwrap_or_default().1;
    let (code, wider) = weaker("type-wider", &[("0..=100;", "0..=101;")]);
    assert!(code == Some(3) && says(&wider, "shop.Percent").contains("passesNow 101"), "{wider:?}");
    let (code, tighter) = weaker("type-tighter", &[("no: 1..=9, today", "no: 1..=8, today")]);
    let said = "parameter `no` is 1..=8, it was 1..=9";
    assert!(code == Some(3) && says(&tighter, "shop.refund").contains(said), "{tighter:?}");
    let (code, more) = weaker("type-more", &[("paid: Bool = true", "paid: Bool = true, note: Int = 0")]);
    assert_eq!((code, more.len()), (Some(0), 0), "{more:?}");
}

#[test]
fn a_law_or_a_test_that_is_gone_or_asks_for_less() {
    let law = SHOP.lines().find(|l| l.starts_with("law ")).unwrap();
    one("law-gone", &[(law, "")], "shop.one_day", &["it is gone", "the program still does what it asked for"]);
    one(
        "law-gone-and-broken",
        &[(law, ""), ("orders[no] = Order(day);", "orders[no] = Order(day + 1);")],
        "shop.one_day",
        &["it is gone", "the program does not do it any more", "after "],
    );
    one(
        "law-less",
        &[(".day == s.event.day", ".day >= s.event.day")],
        "shop.one_day",
        &["it was `one_day(", "and is `one_day("],
    );
    one("test-less", &[("  refund(1, today: 30) -> fail Unknown;\n", "")], "shop.back", &["it was", "and is"]);
    // One step more is no less.
    let (code, more) = weaker("test-more", &[("  place(1, day: 0);\n", "  place(1, day: 0);\n  place(2, day: 0);\n")]);
    assert_eq!((code, more.len()), (Some(0), 0), "{more:?}");
}

#[test]
fn a_row_that_is_not_what_it_was() {
    one(
        "row",
        &[
            ("(50, 100) -> 0", "(50, 100) -> 1"),
            ("price - (price * by).div(100, floor)", "price - (price * by).div(100, floor) + by.div(100, floor)"),
        ],
        "shop.cut",
        &["the row `(50, 100) -> 0` is gone", "the program does not do it any more", "it asked for 0, and there is 1"],
    );
    one("row-gone", &[(", (50, 100) -> 0", "")], "shop.cut", &["the row `(50, 100) -> 0` is gone", "still does"]);
}

#[test]
fn what_is_no_weaker_lands() {
    let edits = [
        ("fn late(days: Int) -> Bool = days > 30;", "/// A month.\nfn is_late(days: Int) -> Bool = days > 30;"),
        ("not late(", "not is_late("),
        ("(50, 100) -> 0", "(50, 100) -> 0, (0, 0) -> 0"),
    ];
    let (code, all) = weaker("renamed", &edits);
    assert_eq!((code, all.len()), (Some(0), 0), "{all:?}");
}

#[test]
fn a_word_in_a_commit_lets_it_land() {
    let repo = Repo::new("word", SHOP);
    repo.git(&["switch", "-q", "-c", "work"]);
    repo.write(&SHOP.replace("days > 30", "days > 40").replace("test back = {", "test there_and_back = {"));
    repo.commit("Forty days");
    let (code, reply) = repo.json("main");
    let decls = |reply: &Json| -> Vec<String> {
        list(reply, "result.weaker").iter().map(|w| at(w, "decl").as_str().unwrap().to_string()).collect()
    };
    assert_eq!(
        (code, at(&reply, "result.verdict").as_str(), decls(&reply)),
        (Some(3), Some("weaker"), vec!["shop.refund".into()])
    );
    // What the report offers is what says it.
    let (_, text, _) = repo.land(&["main"]);
    let command = text.split("if each is meant:\n").nth(1).unwrap();
    assert!(command.contains("--trailer 'Weakens: shop.refund: <why>'"), "{text}");
    repo.git(&[
        "commit",
        "-q",
        "--allow-empty",
        "-m",
        "Say why",
        "--trailer",
        "Weakens: shop.refund: forty days are kinder",
    ]);
    let (code, reply) = repo.json("main");
    assert_eq!((code, at(&reply, "result.verdict").as_str()), (Some(0), Some("lands")));
    assert_eq!(at(&list(&reply, "result.weaker")[0], "said.why").as_str(), Some("forty days are kinder"));
    // A name with a mistake in it is no word, and is said.
    repo.git(&["commit", "-q", "--allow-empty", "-m", "More", "--trailer", "Weakens: shop.refnd: a mistake"]);
    let (_, reply) = repo.json("main");
    assert_eq!(at(&list(&reply, "result.unheard")[0], "of").as_str(), Some("shop.refnd"));
    // What came into the branch since is no change of this one.
    repo.git(&["switch", "-q", "main"]);
    repo.write(&format!("{SHOP}law new(t: Trace[place]) = t.steps.all(s => s.event.no < 10);\n"));
    repo.commit("Two");
    repo.git(&["switch", "-q", "work"]);
    assert_eq!(repo.json("main").0, Some(0));
}

#[test]
fn a_red_check_and_a_program_with_errors() {
    let repo = Repo::new("red", SHOP);
    repo.write(&SHOP.replace("(50, 100) -> 0", "(50, 100) -> 2"));
    let (code, reply) = repo.json("HEAD");
    assert_eq!(
        (code, at(&reply, "result.verdict").as_str(), at(&reply, "result.red").to_string()),
        (Some(1), Some("red"), r#"["shop.cut case[1]"]"#.into())
    );
    repo.write("fn f() -> Int = ;\n");
    let (code, reply) = repo.json("HEAD");
    assert_eq!((code, at(&reply, "result.stage").as_str()), (Some(1), Some("parse")));
    let (code, _, err) = repo.land(&["no-such-branch"]);
    assert_eq!(code, Some(1));
    assert!(err.contains("error[E-PARSE"), "{err}");
    repo.write(SHOP);
    let (code, _, err) = repo.land(&["no-such-branch"]);
    assert_eq!(code, Some(1));
    assert!(err.starts_with("error: `no-such-branch` is no commit of the repository"), "{err}");
}

#[test]
fn a_base_with_errors_and_one_without_a_program() {
    let repo = Repo::new("broken-base", "fn f() -> Int = ;\n");
    repo.write(SHOP);
    let (code, reply) = repo.json("HEAD");
    assert_eq!((code, at(&list(&reply, "result.weaker")[0], "decl").as_str()), (Some(3), Some("all")));
    repo.commit("Mend it\n\nWeakens: all: the program there was none");
    assert_eq!(repo.json("HEAD~1").0, Some(0));
    let repo = Repo::new("no-base", SHOP);
    repo.git(&["rm", "-q", "--cached", "shop.slg"]);
    repo.git(&["commit", "-q", "-m", "none"]);
    assert_eq!(repo.json("HEAD").0, Some(0));
}

/// The example of the documentation, and the comment made of it.
#[test]
fn as_text_and_as_a_comment() {
    let repo = Repo::new("text", SHOP);
    repo.write(&SHOP.replace("not late(today - orders[no].day)", "today - orders[no].day <= 60"));
    let (code, out, _) = repo.land(&["HEAD"]);
    assert_eq!(code, Some(3), "{out}");
    let shown = "
weaker, and no commit says why
  shop.refund  rule  ./shop.slg:9:1
    `@guard(not late(today - orders[no].day) else Expired)` is `@guard(today - orders[no].day <= 60 else Expired)` now
    passes now, and did not: refund(1, today: 31): fail Expired -> ok
      after shop.place(1, day: 0)
      orders[1]: Order(0, paid: true) -> nothing
";
    assert!(out.contains(shown), "{out}");
    assert!(include_str!("../../../README.md").contains(shown), "the example of the documentation");
    let wrong = Repo::new("text-wrong", SHOP);
    wrong.write(&SHOP.replace("days > 30", "dayz > 30"));
    let (code, comment, _) = wrong.land(&["HEAD", "--markdown"]);
    assert!(code == Some(1) && comment.starts_with("### Does not land: the program has 1 error\n"), "{comment}");
    assert!(comment.contains("error[E-NAME-UNKNOWN]"), "{comment}");
    let (_, comment, _) = repo.land(&["HEAD", "--markdown"]);
    assert!(comment.starts_with("### Does not land yet: 1 is weaker, and no commit says why\n"), "{comment}");
    assert!(comment.contains("- [ ] **`shop.refund`** (rule)\n"), "{comment}");
}
