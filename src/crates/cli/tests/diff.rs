//! `spec-lang diff` from a shell: two folders, a file and its commits, and a program that has errors.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_wire::Json;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const SHOP: &str = "\
type Order(day: Int, paid: Bool = true);
state orders: Map[Int, Order];

rule place(no: 1..=9, day: 0..=1000) = { orders[no] = Order(day); }

@guard(no in orders else Unknown)
@guard(today - orders[no].day <= 30 else Expired)
rule refund(no: 1..=9, today: 0..=2000) = { orders.remove(no); }
";

fn folder(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("diff-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("shop")).unwrap();
    dir
}

fn said(bin: &str, dir: &Path, args: &[&str]) -> Output {
    let mut command = Command::new(bin);
    // Under a git hook these name the repository of the hook.
    for of_a_hook in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_COMMON_DIR", "GIT_OBJECT_DIRECTORY"] {
        command.env_remove(of_a_hook);
    }
    command.args(args).current_dir(dir).output().unwrap()
}

fn diff(dir: &Path, args: &[&str]) -> (Option<i32>, String, String) {
    let out = said(env!("CARGO_BIN_EXE_spec-lang"), dir, &[&["diff"], args].concat());
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    (out.status.code(), text(&out.stdout), text(&out.stderr))
}

fn commit(dir: &Path) {
    let who = ["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"];
    for args in [&["init", "-q", "."][..], &["add", "-A"], &["commit", "-q", "-m", "one"]] {
        assert!(said("git", dir, &[&who, args].concat()).status.success(), "{args:?}");
    }
}

#[test]
fn a_file_against_its_last_commit() {
    let dir = folder("commit");
    std::fs::write(dir.join("shop/shop.slg"), SHOP).unwrap();
    commit(&dir);
    std::fs::write(dir.join("shop/shop.slg"), SHOP.replace("<= 30", "<= 20")).unwrap();
    let (code, out, err) = diff(&dir.join("shop"), &["HEAD"]);
    assert_eq!((code, err.as_str()), (Some(0), ""));
    let shown = "
changed
  shop.refund  rule  ./shop.slg:6:1
    refund(1, today: 21): ok -> fail Expired
      after shop.place(1, day: 0)
      orders[1]: nothing -> Order(0, paid: true)

whole programs: 200 traces of up to 40 calls on both, seed 0
";
    assert!(out.ends_with(shown), "{out}");
    assert!(include_str!("../../../README.md").contains(shown), "the example of the documentation");
    // Committed, the same is between two commits.
    commit(&dir);
    let (_, out, _) = diff(&dir.join("shop"), &["HEAD~1", "HEAD"]);
    assert!(out.ends_with(shown), "{out}");
    let (_, out, _) = diff(&dir.join("shop"), &["HEAD"]);
    assert!(out.ends_with("nothing is written differently\n"), "{out}");
}

#[test]
fn a_rule_that_moved_to_another_module_is_no_difference() {
    let dir = folder("moved");
    std::fs::write(dir.join("shop/shop.slg"), format!("fn late(days: Int) -> Bool = days > 30;\n{SHOP}")).unwrap();
    std::fs::create_dir_all(dir.join("new")).unwrap();
    std::fs::write(dir.join("new/shop.slg"), SHOP).unwrap();
    std::fs::write(dir.join("new/late.slg"), "fn late(days: Int) -> Bool = days > 30;\n").unwrap();
    let (code, out, _) = diff(&dir, &["shop", "new", "--json"]);
    let reply = Json::parse(&out).unwrap();
    let of = |key: &str| reply.get("result").and_then(|r| r.get(key)).and_then(Json::as_arr).unwrap().to_vec();
    assert_eq!((code, of("changed").len(), of("added").len(), of("gone").len()), (Some(0), 0, 0, 0), "{out}");
    let moved = Json::parse(r#"[{"from":"shop.late","to":"late.late"}]"#).unwrap();
    assert_eq!(of("renamed").into_iter().collect::<Json>(), moved, "{out}");
}

#[test]
fn a_comment_for_a_pull_request() {
    let dir = folder("markdown");
    std::fs::write(dir.join("shop/shop.slg"), SHOP).unwrap();
    std::fs::write(dir.join("new.slg"), SHOP.replace("<= 30", "<= 20")).unwrap();
    std::fs::rename(dir.join("shop/shop.slg"), dir.join("shop/new.slg")).unwrap();
    let (_, out, _) = diff(&dir, &["shop/new.slg", "new.slg", "--markdown"]);
    let row = "| `new.refund` | `refund(1, today: 21)`<br>after `new.place(1, day: 0)` | `ok`<br>`orders[1] = nothing` | \
               `fail Expired`<br>`orders[1] = Order(0, paid: true)` |\n";
    assert!(out.contains(row), "{out}");
}

#[test]
fn the_story_of_a_change_and_the_test_that_says_it() {
    let dir = folder("story");
    std::fs::write(dir.join("shop/shop.slg"), SHOP).unwrap();
    commit(&dir);
    std::fs::write(dir.join("shop/shop.slg"), SHOP.replace("<= 30", "<= 20")).unwrap();
    let (code, out, err) = diff(&dir.join("shop"), &["HEAD", "--story", "--no-cache"]);
    assert_eq!((code, err.as_str()), (Some(0), ""));
    let shown = "
      when   somebody places 1, with day 0
      when   somebody refunds 1, with today 21
      now    it is refused: expired
      before it goes through
      test   add to shop
               test refund_fails_expired = {
                 place(1, day: 0);
                 refund(1, today: 21) -> fail Expired;
               }
";
    assert!(out.contains(shown), "{out}");
    assert!(include_str!("../../../README.md").contains(shown), "the example of the documentation");
}

#[test]
fn a_side_that_has_errors_is_named() {
    let dir = folder("errors");
    std::fs::write(dir.join("shop/shop.slg"), SHOP).unwrap();
    std::fs::write(dir.join("old.slg"), "fn f() -> Int = ;\n").unwrap();
    let (code, out, err) = diff(&dir, &["old.slg", "shop"]);
    assert_eq!((code, out.as_str()), (Some(1), ""));
    assert!(err.starts_with("the old program has errors\nerror["), "{err}");
    let (code, out, _) = diff(&dir, &["old.slg", "shop", "--json"]);
    let reply = Json::parse(&out).unwrap();
    assert_eq!(
        (code, reply.get("result").and_then(|r| r.get("side")).and_then(Json::as_str)),
        (Some(1), Some("old")),
        "{out}"
    );
    let (code, _, err) = diff(&dir, &["no/such/thing"]);
    assert_eq!(code, Some(1));
    assert!(err.starts_with("error: `no/such/thing` is no path, and as a commit: "), "{err}");
}
