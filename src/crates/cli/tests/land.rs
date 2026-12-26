//! `spec-lang land` from a shell: what is weaker than where the change left its branch, and who said a word of it.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "support/landing.rs"]
mod landing;

use landing::{Repo, at, changed, list, said, under};
use spec_lang_wire::Json;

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

/// What is weaker when `was` in the shop is `is`: each declaration with what is said of it in one text.
fn weaker(name: &str, edits: &[(&str, &str)]) -> (Option<i32>, Vec<(String, String)>) {
    let repo = Repo::new(name, SHOP);
    repo.write(&changed(SHOP, edits));
    said(&repo)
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
    // One that refuses more guards nothing less, and is told by itself.
    let repo = Repo::new("guard-new", SHOP);
    repo.write(&changed(SHOP, &[("rule refund", "@guard(today < 100 else Closed)\nrule refund")]));
    let (code, reply) = repo.json("HEAD");
    assert_eq!((code, under(&reply, "weaker")), (Some(0), vec![]));
    let [(of, said)] = &under(&reply, "tighter")[..] else { panic!("{reply}") };
    assert_eq!(of, "shop.refund");
    for part in ["`@guard(today < 100 else Closed)` is new", "refusedNow refund("] {
        assert!(said.contains(part), "{said}");
    }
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
    let repo = Repo::new("type-tighter", SHOP);
    repo.write(&changed(SHOP, &[("no: 1..=9, today", "no: 1..=8, today")]));
    let (code, reply) = repo.json("HEAD");
    let said = "parameter `no` is 1..=8, it was 1..=9";
    assert!(code == Some(0) && says(&under(&reply, "tighter"), "shop.refund").contains(said), "{reply}");
    // Who was refused before is refused now by the type: that says nothing more.
    assert_eq!(under(&reply, "answers"), [], "{reply}");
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
    // What stands above it is shown where nothing else differs.
    let given = SHOP.replace("test back = {\n  place(1, day: 0);", "@given(orders[1] -> Order(0))\ntest back = {");
    let repo = Repo::new("test-given", &given);
    repo.write(&changed(&given, &[("Order(0))", "Order(1))")]));
    let (code, all) = said(&repo);
    let [(of, what)] = &all[..] else { panic!("{all:?}") };
    assert_eq!((code, of.as_str()), (Some(3), "shop.back"));
    for part in ["it was `@given(orders[1] -> Order(0)) test back", "and is `@given(orders[1] -> Order(1)) test back"] {
        assert!(what.contains(part), "{what}");
    }
    // One step more is no less.
    let (code, more) = weaker("test-more", &[("-> fail Unknown;\n", "-> fail Unknown;\n  place(2, day: 0);\n")]);
    assert_eq!((code, more.len()), (Some(0), 0), "{more:?}");
}

#[test]
fn a_row_that_is_not_what_it_was() {
    let other = [
        ("(50, 100) -> 0", "(50, 100) -> 1"),
        ("price - (price * by).div(100, floor)", "price - (price * by).div(100, floor) + by.div(100, floor)"),
    ];
    // It asks the same and expects another value: the program answers otherwise, and both are told.
    let repo = Repo::new("row", SHOP);
    repo.write(&changed(SHOP, &other));
    let (code, reply) = repo.json("HEAD");
    let told =
        under(&reply, "answers").into_iter().map(|(of, how)| format!("{of} {how}")).collect::<Vec<_>>().join("\n");
    assert_eq!((code, under(&reply, "weaker")), (Some(0), vec![]));
    for part in ["shop.cut the row `(50, 100) -> 0` is `(50, 100) -> 1` now", "shop.cut cut("] {
        assert!(told.contains(part), "no {part:?} in\n{told}");
    }
    // Another question in its place is not the same one.
    one(
        "row-other",
        &[("(50, 100) -> 0", "(50, 99) -> 1"), other[1]],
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

/// One of each that guarantees something, and nothing that calls the rule: no check is red for what they lose.
const HALL: &str = "\
type Who = Ann | Bob;
type Row(owner: Who, size: Int);

@access(owner -> all)
state rows: Map[1..=9, Row];
state seats: Map[1..=9, Text];

@guard(not (no in seats) else Taken)
rule sit(no: 1..=9, who: Text) = { seats[no] = who; }

@pre(all.size > 0)
@post(result in all)
fn first(all: List[Int]) -> Int = all[0] else 0;

type Small = Int where self >= 0;
type Board() {
  @guard(no in seats else Free)
  rule leave(no: 1..=9) = { seats.remove(no); }
}
fn twice(n: Int) -> Int = 2 * n;

test nobody_sits = { assert seats.size == 0; }
";

/// Whoever takes out a declaration takes out what it guaranteed, though no check is red for it.
#[test]
fn what_is_gone_is_named_with_what_it_held() {
    let lines = |from: &str, to: &str| {
        let (_, rest) = HALL.split_once(from).unwrap();
        let (between, _) = rest.split_once(to).unwrap();
        format!("{from}{between}{to}")
    };
    let first = lines("@pre(", "else 0;\n");
    let rows = lines("@access", "Row];\n");
    let sit = lines("@guard(not", "who; }\n");
    let board = lines("type Board", "\n}\n");
    for (name, gone, decl, held) in [
        (
            "fn-gone",
            first.as_str(),
            "hall.first",
            "it is gone, and with it `@pre(all.size > 0)`, `@post(result in all)`",
        ),
        ("state-gone", &rows, "hall.rows", "it is gone, and with it `@access(owner -> all)`"),
        ("rule-gone", &sit, "hall.sit", "it is gone, and with it `@guard(not (no in seats) else Taken)`"),
        (
            "type-gone",
            "type Small = Int where self >= 0;\n",
            "hall.Small",
            "what it claims, `Small = Int where self >= 0;`",
        ),
        ("member-gone", &board, "hall.Board.leave", "it is gone, and with it `@guard(no in seats else Free)`"),
    ] {
        let repo = Repo::quick(name, HALL);
        repo.write_hall(&changed(HALL, &[(gone, "")]));
        let (code, all) = said(&repo);
        let [(of, what)] = &all[..] else { panic!("{name}: {all:?}") };
        assert_eq!((code, of.as_str()), (Some(3), decl), "{name}");
        assert!(what.contains(held), "{name}: {what}");
        // The way through is the one of everything else, and so is that of one that is not gone.
        let (_, text, _) = repo.land(&["HEAD"]);
        assert!(text.contains(&format!("--trailer 'Weakens: {decl}: <why>'")), "{text}");
        assert!(text.contains(&format!("spec-lang edit --renamed {decl} --to <its name now>")), "{text}");
    }
}

/// Another tool than `edit` gives a new name everywhere, and something is lost on the way.
#[test]
fn what_is_lost_with_the_old_name_is_found_by_the_new_one() {
    let first = "first(all: List";
    for (name, edits, was, now, lost) in [
        (
            "rule",
            [("sit(", "place("), ("@guard(not (no in seats) else Taken)\n", "")],
            "sit",
            "place",
            "@guard(not (no",
        ),
        ("fn-pre", [(first, "head(all: List"), ("@pre(all.size > 0)\n", "")], "first", "head", "@pre(all.size > 0)"),
        (
            "fn-post",
            [(first, "head(all: List"), ("@post(result in all)\n", "")],
            "first",
            "head",
            "@post(result in all)",
        ),
        ("state", [("rows:", "lines:"), ("@access(owner -> all)\n", "")], "rows", "lines", "@access(owner -> all)"),
        (
            "member",
            [("leave(", "go("), ("  @guard(no in seats else Free)\n", "")],
            "Board.leave",
            "Board.go",
            "@guard(no in",
        ),
    ] {
        let repo = Repo::quick(&format!("lost-{name}"), HALL);
        repo.write_hall(&changed(HALL, &edits));
        let (code, all) = said(&repo);
        let [(of, what)] = &all[..] else { panic!("{name}: {all:?}") };
        assert_eq!((code, of.clone()), (Some(3), format!("hall.{now}")), "{name}");
        for part in [format!("it is taken to be `hall.{was}` under another name"), format!("`{lost}")] {
            assert!(what.contains(&part), "{name}: no {part:?} in\n{what}");
        }
        // The guess is there for whoever reads no prose, and its command writes it down: then nobody has to guess.
        let (then, there) = (format!("hall.{was}"), format!("hall.{now}"));
        let guess = |reply: &Json| -> Vec<(String, String, bool, String)> {
            let one = |g: &Json| {
                let text = |key: &str| at(g, key).as_str().unwrap().to_string();
                (text("from"), text("to"), at(g, "only").as_bool().unwrap(), text("command"))
            };
            list(reply, "result.taken").iter().map(one).collect()
        };
        let command = format!("spec-lang edit --renamed {then} --to {there}");
        assert_eq!(guess(&repo.json("HEAD").1), [(then.clone(), there.clone(), true, command.clone())], "{name}");
        let out = repo.run(env!("CARGO_BIN_EXE_spec-lang"), &command.split(' ').skip(1).collect::<Vec<_>>());
        assert!(out.status.success(), "{name}: {}", String::from_utf8_lossy(&out.stderr));
        let (code, reply) = repo.json("HEAD");
        assert_eq!((code, guess(&reply), list(&reply, "result.weaker").len()), (Some(3), vec![], 1), "{name}");
    }
}

/// Two that are new look like one that is gone, or one like two: nobody chooses, and what is lost against any is lost.
#[test]
fn what_may_be_one_of_several_is_held_against_each() {
    let sit = "@guard(not (no in seats) else Taken)\nrule sit(no: 1..=9, who: Text) = { seats[no] = who; }\n";
    let as_one = |name: &str| sit.replace("sit(", &format!("{name}("));
    let open = as_one("put").replace("@guard(not (no in seats) else Taken)\n", "");
    let ask = |name: &str, before: &str, after: &str| {
        let repo = Repo::quick(name, HALL);
        repo.write_hall(&changed(HALL, &[(sit, before)]));
        repo.commit("before");
        repo.write_hall(&changed(HALL, &[(sit, after)]));
        let (_, reply) = repo.json("HEAD");
        let taken = list(&reply, "result.taken").iter();
        let taken: Vec<String> = taken
            .map(|g| {
                assert_eq!(at(g, "only").as_bool(), Some(false), "{name}: {reply}");
                [at(g, "from"), at(g, "to")].map(|x| x.as_str().unwrap()).join(" ")
            })
            .collect();
        (said(&repo), taken)
    };
    let ((code, all), taken) = ask("one-is-two", sit, &(as_one("place") + &open));
    let [(of, what)] = &all[..] else { panic!("{all:?}") };
    assert_eq!((code, of.as_str()), (Some(3), "hall.put"));
    for part in ["it may be `hall.sit` under another name", "`@guard(not (no in seats) else Taken)` is gone"] {
        assert!(what.contains(part), "{what}");
    }
    assert_eq!(taken, ["hall.sit hall.place", "hall.sit hall.put"]);
    // Nothing is lost against either.
    let (said, taken) = ask("one-is-two-alike", sit, &(as_one("place") + &as_one("put")));
    assert_eq!((said, taken.len()), ((Some(0), vec![]), 2));
    // One that takes the place of two holds what both held. It says it in other words than either.
    let one = |text: &str| text.replace("{ seats[no] = who; }", "{ let one = who; seats[no] = one; }");
    let other = as_one("take").replace("else Taken", "else Taken, who.size > 0 else NoName");
    let both = sit.to_string() + &other;
    let ((code, all), taken) = ask("two-are-one", &both, &one(&as_one("place")));
    assert_eq!((code, all.len(), taken.len()), (Some(3), 1, 2), "{all:?}");
    assert!(all[0].1.contains("`@guard(who.size > 0 else NoName)` is gone"), "{all:?}");
    let (said, _) = ask("two-are-one-whole", &both, &one(&other.replace("take(", "place(")));
    assert_eq!(said, (Some(0), vec![]));
}

/// Another tool than `edit` puts it into another file, and something is lost on the way.
#[test]
fn what_is_lost_in_another_file_is_found_there() {
    let guard = "@guard(not (no in seats) else Taken)\n";
    let state = "state seats: Map[1..=9, Text];\n";
    let sit = "rule sit(no: 1..=9, who: Text) = { seats[no] = who; }\n";
    let (rows, access) = ("state rows: Map[1..=9, Row];\n", "@access(owner -> all)\n");
    let (first, pre) =
        ("@post(result in all)\nfn first(all: List[Int]) -> Int = all[0] else 0;\n", "@pre(all.size > 0)\n");
    let board = "type Board() {\n  @guard(no in seats else Free)\n  rule leave(no: 1..=9) = { seats.remove(no); }\n}\n";
    let nobody = "test nobody_sits = { assert seats.size == 0; }\n";
    let law = "law seats_stay(t: Trace[sit]) = t.steps.all(s => s.before.seats.keys.all(k => k in s.after.seats));\n";
    let small = ("type Small = Int ", "where self >= 0;\n");
    let hall = HALL.to_string() + law;
    let public = [("type Who", "pub type Who"), ("type Row", "pub type Row")];
    // What leaves `hall.slg`, what stands in `side.slg`, and what is lost there.
    let room = [state, guard, sit, board, nobody, law].concat();
    for (name, leaves, uses, there, decl, lost) in [
        ("rule", &[state, guard, sit, board, nobody, law][..], "", room.replace(guard, ""), "side.sit", guard),
        ("state", &[access, rows], "use hall.Row;\n", rows.to_string(), "side.rows", access),
        ("fn", &[pre, first], "", first.to_string(), "side.first", pre),
        ("type", &[small.0, small.1], "", "type Small = Int;\n".to_string(), "hall.Small", small.1),
    ] {
        for is_whole in [true, false] {
            let repo = Repo::quick(&format!("moved-{name}-{is_whole}"), HALL);
            repo.write_hall(&hall);
            repo.commit("two");
            let gone: Vec<(&str, &str)> = leaves.iter().map(|text| (*text, "")).chain(public).collect();
            repo.write_hall(&changed(&hall, &gone));
            let whole = if name == "rule" { room.clone() } else { leaves.concat() };
            let there = if is_whole { &whole } else { &there };
            std::fs::write(repo.0.join("side.slg"), format!("{uses}{there}")).unwrap();
            let (code, all) = said(&repo);
            if is_whole {
                assert_eq!((code, all), (Some(0), vec![]), "{name}");
                continue;
            }
            let [(of, what)] = &all[..] else { panic!("{name}: {all:?}") };
            assert_eq!((code, of.as_str()), (Some(3), decl), "{name}: {what}");
            assert!(what.contains(lost.trim_end()), "{name}: {what}");
        }
    }
    // A law, whole and asking for less.
    for (name, text, code) in
        [("law", law.to_string(), 0), ("law-less", law.replace("k in s.after", "k in s.before"), 3)]
    {
        let repo = Repo::quick(&format!("moved-{name}"), HALL);
        repo.write_hall(&hall);
        repo.commit("two");
        repo.write_hall(&changed(&hall, &[(law, ""), ("rule sit", "@uses(seats[no].write)\npub rule sit")]));
        std::fs::write(repo.0.join("side.slg"), format!("use hall;\nuse hall.sit;\n{text}")).unwrap();
        let (is, all) = said(&repo);
        assert_eq!((is, all.len()), (Some(code), usize::from(code != 0)), "{name}: {all:?}");
    }
}

/// The lock file says that a rule has another name, and another rule stands where it stood.
#[test]
fn what_has_the_old_name_is_held_against_what_had_it() {
    let sit = "@guard(not (no in seats) else Taken)\nrule sit(no: 1..=9, who: Text) = { seats[no] = who; }\n";
    let repo = Repo::quick("old-name", HALL);
    let open = sit.replace("@guard(not (no in seats) else Taken)\n", "");
    repo.write_hall(&changed(HALL, &[(sit, &(open + &sit.replace("rule sit(", "rule decoy(")))]));
    let lock = "{\n  \"format\": 1,\n  \"moves\": {\n    \"hall.decoy\": \"hall.sit\",\n    \"hall.sit\": \"hall.other\"\n  }\n}\n";
    std::fs::write(repo.0.join("spec-lang.lock"), lock).unwrap();
    let (code, all) = said(&repo);
    let [(of, what)] = &all[..] else { panic!("{all:?}") };
    assert_eq!((code, of.as_str()), (Some(3), "hall.sit"));
    for part in ["it has the name now that `hall.decoy` had", "`@guard(not (no in seats) else Taken)` is gone"] {
        assert!(what.contains(part), "{what}");
    }
}

/// The sentence that people trust stands only where all that was there was held against something.
#[test]
fn what_was_compared_with_nothing_is_said() {
    let nothing = "and nothing was found weaker\n";
    let uses = "@uses(seats[no].write)\nrule sit(";
    let more = "state log: Int = 0;\nfn each[T](all: List[T]) -> Int = all.size;\nfn tall(by: Int = 2) -> Int = by;\n\
                @target(bun)\n@bin(\"hall\")\napp Hall(rules: [sit]);\n";
    let before = "use cli;\n".to_string() + &changed(HALL, &[("rule sit(", uses)]) + more;
    let ask = |name: &str, before: &str, edits: &[(&str, &str)]| {
        let repo = Repo::quick(&format!("held-{name}"), HALL);
        repo.write_hall(before);
        repo.commit("two");
        repo.write_hall(&changed(before, edits));
        let (code, reply) = repo.json("HEAD");
        assert_eq!(code, Some(0), "{name}: {reply}");
        let texts = [&["HEAD"][..], &["HEAD", "--markdown"]].map(|args| repo.land(args).1);
        (reply, texts)
    };
    // Nobody can ask it, and nobody who leans on it was asked; or it is a note that no check here reads.
    for (name, edits, decl, why) in [
        ("generic", ("= all.size;", "= all.size + 1;"), "hall.each", "it has type parameters"),
        ("bin", ("@bin(\"hall\")", "@bin(\"room\")"), "hall.Hall", "`@bin(\"hall\")` is gone or another"),
    ] {
        let (reply, texts) = ask(name, &before, &[edits]);
        let [one] = list(&reply, "result.notCompared") else { panic!("{name}: {reply}") };
        assert_eq!(at(one, "decl").as_str(), Some(decl), "{name}");
        assert!(at(one, "why").as_str().unwrap().contains(why), "{name}: {one}");
        for text in texts {
            assert!(!text.contains(nothing) && text.contains(why), "{name}: {text}");
            assert!(text.to_lowercase().contains("not compared"), "{name}: {text}");
        }
    }
    // What changes every day is compared, so that the sentence is the usual one.
    let asked = before.clone() + "fn two() -> Int = each([1, 2]);\n";
    let writes = "{ seats[no] = who; }";
    let as_ever = |name: &str, before: &str, edits: &[(&str, &str)]| {
        let (reply, [text, _]) = ask(name, before, edits);
        assert!(text.contains(nothing) && list(&reply, "result.notCompared").is_empty(), "{name}: {text}");
        let how = list(&reply, "result.wider").iter().map(|w| at(w, "how").as_str().unwrap().to_string());
        (list(&reply, "result.answers").len(), how.collect::<Vec<_>>())
    };
    // One that has type parameters is asked by whoever uses it.
    let (reply, [text, _]) = ask("asked-by-another", &asked, &[("= all.size;", "= all.size + 1;")]);
    assert!(list(&reply, "result.notCompared").is_empty(), "{reply}");
    assert!(text.contains("nobody can ask it by itself, and what uses it is compared"), "{text}");
    assert!(text.ends_with("nothing was found weaker, and 1 is written otherwise: look at it\n"), "{text}");
    assert_eq!(as_ever("gone", &before, &[("fn twice(n: Int) -> Int = 2 * n;\n", "")]), (0, vec![]));
    assert_eq!(as_ever("without-uses", &before, &[(uses, "rule sit(")]), (0, vec![]));
    assert_eq!(as_ever("default", &before, &[("by: Int = 2", "by: Int = 3")]), (1, vec![]));
    let edits = [(writes, "{ seats[no] = who; log = log + 1; }"), ("seats[no].write)", "seats[no].write, log.write)")];
    assert_eq!(as_ever("writes-more", &before, &edits).1, ["uses `log.write` too"]);
    let edits = [("rules: [sit]", "rules: [sit, Board.leave]")];
    assert_eq!(as_ever("opens-more", &before, &edits).1, ["opens `hall.Board.leave` too"]);
    // One that answers otherwise is told alike, whether it has another name or not.
    for (name, edits) in
        [("same", vec![("2 * n", "3 * n")]), ("other", vec![("2 * n", "3 * n"), ("twice(", "thrice(")])]
    {
        assert_eq!(as_ever(name, &before, &edits), (1, vec![]), "{name}");
    }
}

/// The names that a law, a guard or a case says follow the new one, and so does what is held against them.
#[test]
fn nothing_is_weaker_for_a_new_name() {
    let program = "\
type Status = Open | Held(by: Text, days: Int);
type Seat(no: Int, status: Status = Open);
state seats: Map[1..=9, Seat];
@guard(seats[no].status.is(Open) else Taken)
@guard(seats[no].no > 0 else Broken)
rule sit(no: 1..=9, who: Text) = { seats[no].status = Held(who, days: 0); }
@cases((Seat(no: 1)) -> true, (Seat(no: 2, status: Held(\"ana\", days: 3))) -> false)
fn is_free(seat: Seat) -> Bool = seat.status.is(Open);
law held(t: Trace[sit]) = t.steps.all(s =>
  s.reply.is(Ok(_)) implies s.after.seats[s.event.no].status == Held(s.event.who, days: 0));
test free(no: 1..=9) = { assert is_free(Seat(no)); }
law kept(t: Trace[sit]) = t.steps.all(s => s.before.seats.keys.all(k => s.after.seats[k].no == s.before.seats[k].no));
";
    let new = |target: &str, at: &str, to: &str| [target, at, to].map(String::from);
    for (i, [target, at, to]) in [
        new("hall.Seat", "", "Chair"),
        new("hall.seats", "", "chairs"),
        new("hall.sit", "", "take"),
        new("hall.Seat", "no", "number"),
        new("hall.Seat", "status", "state_of_it"),
        new("hall.Status", "Held", "Taken_by"),
        new("hall.Status", "Held.by", "person"),
        new("hall.Status", "Held.days", "since"),
        new("hall.sit", "who", "person"),
        new("hall.sit", "no", "number"),
        new("hall.is_free", "seat", "it_is"),
        new("hall.free", "no", "number"),
        new("hall.kept", "t", "trace"),
    ]
    .into_iter()
    .enumerate()
    {
        let repo = Repo::quick(&format!("named-{i}"), HALL);
        repo.write_hall(program);
        repo.commit("two");
        let place: &[&str] = if at.is_empty() { &[] } else { &["--at", &at] };
        let edit = [&["edit", "--rename", &target, "--to", &to], place].concat();
        let out = repo.run(env!("CARGO_BIN_EXE_spec-lang"), &edit);
        assert!(out.status.success(), "{edit:?}: {}", String::from_utf8_lossy(&out.stderr));
        assert_eq!(said(&repo), (Some(0), vec![]), "{edit:?}");
        // The same by another tool, which leaves the lock file as it was.
        let _ = std::fs::remove_file(repo.0.join("spec-lang.lock"));
        assert_eq!(said(&repo), (Some(0), vec![]), "{edit:?} without a word in the lock file");
    }
    let repo = Repo::quick("named-pub", HALL);
    repo.write_hall(program);
    repo.commit("two");
    repo.write_hall(&changed(program, &[("type Status", "pub type Status"), ("type Seat", "pub type Seat")]));
    assert_eq!(said(&repo), (Some(0), vec![]));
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
    // Nor is the command as it was printed, or the name once more, and they are said.
    for (n, none) in ["<why>", "", "refund", "`shop.refund`", "...", "<your reason>"].iter().enumerate() {
        let repo = Repo::new(&format!("no-reason-{n}"), SHOP);
        repo.git(&["switch", "-q", "-c", "work"]);
        repo.write(&SHOP.replace("days > 30", "days > 40").replace("test back = {", "test there_and_back = {"));
        repo.commit(&format!("Wider\n\nWeakens: shop.refund: {none}"));
        let (code, text, _) = repo.land(&["main"]);
        assert_eq!(code, Some(3), "{none:?}: {text}");
        assert!(text.contains("names `shop.refund`, and the reason is still to be written"), "{none:?}: {text}");
    }
    // A name with a mistake in it is no word, and is said.
    repo.git(&["commit", "-q", "--allow-empty", "-m", "More", "--trailer", "Weakens: shop.refnd: a mistake"]);
    let (_, reply) = repo.json("main");
    assert_eq!(at(&list(&reply, "result.unheard")[0], "of").as_str(), Some("shop.refnd"));
    // A word is about what stood there when it was said.
    let late = |days: u32| {
        SHOP.replace("days > 30", &format!("days > {days}")).replace("test back = {", "test there_and_back = {")
    };
    repo.write(&late(400));
    let (code, reply) = repo.json("main");
    let unheard = list(&reply, "result.unheard").iter().map(|w| (at(w, "of").as_str(), at(w, "old").as_bool()));
    let unheard: Vec<_> = unheard.collect();
    assert_eq!((code, unheard), (Some(3), vec![(Some("shop.refund"), Some(true)), (Some("shop.refnd"), Some(false))]));
    repo.write(&late(40));
    assert_eq!(repo.json("main").0, Some(0));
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
    assert!(list(&reply, "result.redBefore").is_empty());
    // Who finds it red need not look for the reason in the change.
    repo.commit("Red");
    let (code, out, _) = repo.land(&["HEAD"]);
    assert_eq!(code, Some(1));
    assert!(
        out.starts_with("red at HEAD (") && out.contains(") too, before this change: `shop.cut case[1]`\n"),
        "{out}"
    );
    // Another row of the same table is red for the change, wherever the two stand.
    repo.write(&SHOP.replace("(50, 100) -> 0", "(50, 1) -> 7, (50, 100) -> 0"));
    let (_, reply) = repo.json("HEAD");
    assert_eq!(at(&reply, "result.red").to_string(), r#"["shop.cut case[1]"]"#);
    assert!(list(&reply, "result.redBefore").is_empty(), "{reply}");
    repo.write(&SHOP.replace("(50, 100) -> 0", "(50, 0) -> 50, (50, 100) -> 2"));
    let (_, reply) = repo.json("HEAD");
    assert_eq!(at(&reply, "result.redBefore").to_string(), r#"["shop.cut case[2]"]"#);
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
