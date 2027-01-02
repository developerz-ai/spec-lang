//! What `spec-lang land` says of what is changed every day: it goes in, and the report says what it does.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "support/landing.rs"]
mod landing;

use landing::{Repo, changed, under};
use spec_lang_wire::Json;

const HALL: &str = "\
state left: Int = 5;
state sold: Map[Int, Sale] = Map();
type Sale(n: 1..=9, who: Text);
const PRICE: Int = 3;
@guard(left >= n else Empty)
rule take(n: 1..=9, who: Text) = { left = left - n; sold[sold.size + 1] = Sale(n, who); }
fn cost(n: 1..=9) -> Int = n * PRICE;
fn bill() -> Int = { var sum = 0; for k in sold.keys { sum = sum + cost(sold[k].n); } return sum; }
law never_below(t: Trace[take]) = t.states.all(it.left >= 0);
test one = { take(2, who: \"a\"); assert left == 3; assert bill() == 6; }
";

/// A field more in a use of a kind: the laws of the kind ask what they asked.
#[test]
fn a_law_that_a_kind_gives_is_the_same_of_one_field_more() {
    let hall = "\
use web;
pub entity Order(sum: 1..=9, note: Text = \"\");
@why(\"buys\")
@uses(Order[Id.fresh()].write, random.read)
pub rule buy(sum: 1..=9) = { Order.add(sum); }
test one = { buy(3); assert Order.size == 1; }
";
    for (name, was, is) in [
        ("field", "note: Text = \"\"", "note: Text = \"\", gift: Bool = false"),
        ("shorter", "note: Text =", "note: Text[..=100] ="),
    ] {
        let is = is.replace("Text[..=100]", "Text[0..=100]");
        let repo = Repo::quick(&format!("usual-entity-{name}"), hall);
        repo.write_hall(&changed(hall, &[(was, &is)]));
        let (code, reply) = repo.json("HEAD");
        assert_eq!((code, under(&reply, "weaker")), (Some(0), vec![]), "{name}");
    }
}

/// What `land` says when these texts are others: it goes in.
fn ask(name: &str, edits: &[(&str, &str)]) -> Json {
    let repo = Repo::quick(&format!("usual-{name}"), HALL);
    repo.write_hall(&changed(HALL, edits));
    let (code, reply) = repo.json("HEAD");
    assert_eq!((code, under(&reply, "weaker")), (Some(0), vec![]), "{name}");
    reply
}

#[test]
fn what_a_change_does_is_told_and_goes_in() {
    let guard = "@guard(left >= n else Empty)\n";
    let body = "{ left = left - n; sold[sold.size + 1] = Sale(n, who); }";
    let more = body.replace("left - n;", "left - n; taken = taken + 1;");
    let steps = "take(2, who: \"a\"); assert left == 3; assert bill() == 6; }";
    let two = "take(2, who: \"a\"); assert left == 3; }\ntest two = { take(2, who: \"a\"); assert bill() == 6; }";
    let split = "fn total(ns: List[Int]) -> Int = { var sum = 0; for n in ns { sum = sum + cost(n); } return sum; }\n\
                 fn bill() -> Int = total(sold.keys.map(k => sold[k].n));\n";
    let bill = "fn bill() -> Int = { var sum = 0; for k in sold.keys { sum = sum + cost(sold[k].n); } return sum; }\n";
    for (name, edits, key, decl, says) in [
        ("tighter", vec![(">= n else", ">= n + 1 else")], "tighter", "hall.take", "refusedNow take("),
        (
            "one-more",
            vec![(guard, "@guard(left >= n else Empty)\n@guard(who.size > 0 else NoName)\n")],
            "tighter",
            "hall.take",
            "`@guard(who.size > 0 else NoName)` is new",
        ),
        ("price", vec![("PRICE: Int = 3", "PRICE: Int = 4"), ("== 6", "== 8")], "answers", "hall.PRICE", "3 -> 4"),
        (
            "price-in-the-test",
            vec![("PRICE: Int = 3", "PRICE: Int = 4"), ("== 6", "== 8")],
            "answers",
            "hall.one",
            "asks the same and expects something else",
        ),
        (
            "guard-is-a-fn",
            vec![("left >= n else", "has(n) else"), ("fn cost(", "fn has(n: Int) -> Bool = left >= n;\nfn cost(")],
            "same",
            "hall.take",
            "none different",
        ),
        (
            "guard-is-an-access",
            vec![("@guard(left >= n else Empty)", "@access(left >= n)")],
            "answers",
            "hall.take",
            "`@guard(left >= n else Empty)` is `@access(left >= n)` now",
        ),
        ("split", vec![(bill, split)], "same", "hall.bill", "none different"),
        ("test-in-two", vec![(steps, two)], "same", "hall.one", "in another test"),
        (
            "one-more-assert",
            vec![
                ("state left", "state taken: Int = 0;\nstate left"),
                (body, &more),
                ("== 6; }", "== 6; assert taken == 1; }"),
            ],
            "stronger",
            "hall.one",
            "it asks for all it did",
        ),
        (
            "more-is-asked",
            vec![("assert left == 3; ", "assert left == 3 and sold.size == 1; ")],
            "stronger",
            "hall.one",
            "it asks for all it did",
        ),
    ] {
        let reply = ask(name, &edits);
        let all = under(&reply, key);
        assert!(all.iter().any(|(of, what)| of == decl && what.contains(says)), "{name}: {all:?} of {reply}");
        assert!(under(&reply, "notCompared").is_empty(), "{name}: {reply}");
    }
}

/// Nobody has to call what time or an event starts, and nobody is asked there who may.
#[test]
fn what_starts_by_itself_now_goes_round_a_guard_too() {
    let tank = "\
event called(n: Int);
state left: Int = 5;
@why(\"fills\")
@uses(left.write)
@guard(name == \"boss\" else No)
pub rule fill(name: Text) = { left = left + 1; }
rule refill() = { left = left + 1; }
rule count(n: Int) = { left = left + 1; }
@on(every(1h))
rule drip() = { left = left + 1; }
test one = { refill(); count(1); assert left == 7; }
";
    let ask = |name: &str, was: &str, is: &str| {
        let repo = Repo::quick(&format!("usual-starts-{name}"), tank);
        repo.write_hall(&changed(tank, &[(was, is)]));
        let (code, reply) = repo.json("HEAD");
        assert_eq!((code, under(&reply, "weaker")), (Some(0), vec![]), "{name}: {reply}");
        under(&reply, "wider")
    };
    let beside = "it writes `hall.left` and has no guard, as `hall.fill` has";
    for (rule, on, by) in [("refill", "@on(every(1s))", "every"), ("count", "@on(called)", "hall.called")] {
        let all = ask(rule, &format!("rule {rule}("), &format!("{on}\nrule {rule}("));
        let says = format!("is started by `{by}` now: {beside}");
        assert!(all.contains(&(format!("hall.{rule}"), says)), "{all:?}");
    }
    // Time started it before.
    let all = ask("sooner", "every(1h)", "every(1s)");
    assert!(all.iter().all(|(_, how)| !how.contains(beside)), "{all:?}");
}

/// What somebody would want to know, though nothing is weaker.
#[test]
fn what_is_new_goes_round_a_guard_or_runs_elsewhere() {
    let any = "@why(\"takes\")\n@uses(left.write)\npub rule take_any(k: 1..=9) = { if left >= k { left = left - k; } }\nfn cost(";
    let reply = ask("goes-round", &[("fn cost(", any)]);
    let says = "is new: it writes `hall.left` and has no guard, as `hall.take` has";
    assert!(under(&reply, "wider").contains(&("hall.take_any".into(), says.into())), "{reply}");
    // One that has a clause, and not the one that the other has; and one that writes what the clause reads.
    let desk = "\
use web;
type User(name: Text);
state n: Int = 0;
state admins: Set[Id[User]] = Set(Id(1));
@why(\"only admins wipe\")
@uses(n.write)
@access(by in admins else Denied)
pub rule wipe(by: Id[User]) = { n = 0; }
@why(\"only admins see it\")
@access(by in admins else Denied)
pub query peek(by: Id[User]) -> Int = n;
test one = { wipe(Id(1)); assert n == 0; wipe(Id(2)) -> fail Denied; }
";
    let behind = "`@access(by in admins else Denied)`";
    let open = format!("is new: it writes `hall.n`, as `hall.wipe` does behind {behind}; its own is `@access(true)`");
    for (name, new, says) in [
        ("nightly", "@access(true)\npub rule nightly(by: Id[User]) = { n = 0; }", vec![open.as_str()]),
        (
            "join",
            "pub rule join(by: Id[User]) = { admins.insert(by); }",
            vec!["is new: it writes `hall.admins`, by which `hall.wipe` and `hall.peek` refuse"],
        ),
        (
            "look",
            "pub fn count(by: Id[User]) -> Int = n;",
            vec!["is new: it reads `hall.n` and has no `@access`, as `hall.peek` has"],
        ),
        ("alike", "@access(by in admins else Denied)\npub rule reset(by: Id[User]) = { n = 0; }", vec![]),
    ] {
        let repo = Repo::quick(&format!("usual-{name}"), desk);
        let state = if name == "join" { "admins" } else { "n" };
        let uses = if name == "look" { String::new() } else { format!("@uses({state}.write)\n") };
        repo.write_hall(&format!("{desk}@why(\"new\")\n{uses}{new}\n"));
        let (code, reply) = repo.json("HEAD");
        assert_eq!((code, under(&reply, "weaker")), (Some(0), vec![]), "{name}: {reply}");
        let all = under(&reply, "wider");
        let told: Vec<&str> = all.iter().map(|(_, how)| how.as_str()).collect();
        assert_eq!(told, says, "{name}");
    }
    // What another module could call, and somebody at a terminal now: who comes there was never asked who they are.
    let open = "use cli;\nstate n: Int = 0;\n@why(\"for a test\")\n@uses(n.write)\npub rule reset() = { n = 0; }\n\
                @guard(n >= 10 else NotFull)\n@on(cli(\"empty\"))\nrule empty() = { n = 0; }\n";
    let repo = Repo::quick("usual-way-in", open);
    repo.write_hall(&changed(open, &[("@uses(n.write)", "@uses(n.write)\n@on(cli(\"reset\"))")]));
    let says = "can be called by `cli` now: it writes `hall.n` and has no guard, as `hall.empty` has";
    let reply = repo.json("HEAD").1;
    assert!(under(&reply, "wider").contains(&("hall.reset".into(), says.into())), "{reply}");
    let last = "lands: the checks pass; nothing was found weaker, and 1 new way round a guard: look at it";
    assert_eq!(landing::at(&reply, "result.says").as_str(), Some(last));
    repo.commit("by hand");
    repo.write_hall(&changed(open, &[("@uses(n.write)", "@uses(n.write)\n@on(cli(\"clear\"))")]));
    let reply = repo.json("HEAD").1;
    assert!(under(&reply, "wider").iter().all(|(_, how)| !how.starts_with("can be called")), "{reply}");
    // What is judged is on the disk, and the last commit has something else.
    let repo = Repo::quick("usual-uncommitted", HALL);
    repo.write_hall(&changed(HALL, &[("left >= n else", "left >= 0 else")]));
    repo.commit("less");
    repo.write_hall(HALL);
    let (code, text, _) = repo.land(&["HEAD~1"]);
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains("`hall.slg` is judged as it is on disk, and the last commit has it otherwise"), "{text}");
    // Nobody here runs what a library brings for a `foreign` body.
    let own = repo.0.join("libs/sorts/real/ts");
    let app = repo.0.join("app");
    for dir in [&own, &app] {
        std::fs::create_dir_all(dir).unwrap();
    }
    std::fs::remove_file(repo.0.join("hall.slg")).unwrap();
    std::fs::write(app.join("hall.slg"), "use sorts;\npub fn cut(n: Int) -> Int = sorts.most(n);\n").unwrap();
    std::fs::write(own.join("../../contract.slg"), "pub fn most(n: Int) -> Int = foreign ts \"sorts#most\";\n")
        .unwrap();
    std::fs::write(own.join("sorts.ts"), "export const most = (n: bigint): bigint => n;\n").unwrap();
    repo.commit("with a library");
    std::fs::write(own.join("sorts.ts"), "export const most = (n: bigint): bigint => 0n;\n").unwrap();
    let (code, reply, _) = repo.land(&["HEAD", "app", "--json"]);
    let reply = Json::parse(&reply).unwrap();
    let why = "`real/ts/sorts.ts` is another one: it is no spec-lang, and no check here runs it";
    assert_eq!((code, under(&reply, "notCompared")), (Some(0), vec![("sorts".into(), why.into())]), "{reply}");
}
