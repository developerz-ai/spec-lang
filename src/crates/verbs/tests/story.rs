//! A check in plain words: nothing it says is made up, and what it has no words for is quoted.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use spec_lang_testing::{Config, Status};
use spec_lang_verbs::story::{Story, Word, stories};
use spec_lang_verbs::{Overlay, Project};
use std::path::{Path, PathBuf};

fn told(dir: &Path, name: &str) -> Vec<Story> {
    let loaded = Project::open(dir).and_then(|p| p.check(&Overlay::new()));
    let loaded = loaded.unwrap_or_else(|s| panic!("{name}: {:?}", s.errors()));
    stories(&loaded, &[name], Config::default()).unwrap()
}

fn of(name: &str, text: &str, check: &str) -> Story {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("story-{name}"));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("m.slg"), text).unwrap();
    told(&dir, check).pop().unwrap()
}

fn corpus(program: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus").join(program)
}

/// Every order is number 1, whatever is drawn.
fn one_order(text: &str) -> String {
    text.replace("1..=9", "1..=1")
}

const SHOP: &str = "\
type Order(day: Int, paid: Bool = true);
state orders: Map[Int, Order];
const ana: Int = 2;
@why(\"a customer has thirty days to change their mind\")
@guard(no in orders else Unknown)
@guard(today - orders[no].day <= 30 else Expired)
rule refund(no: 1..=9, today: 0..=2000) = { orders.remove(no); }
rule place(by: Int, no: 1..=9, day: 0..=1000) = { orders[no] = Order(day); }
@cases(30 -> true, 31 -> false)
fn in_time(days: Int) -> Bool = days <= 30;
";

/// The example of the documentation, word for word.
#[test]
fn a_scenario_by_the_names_it_is_written_with() {
    let story = told(&corpus("p03-invites-and-webhooks"), "invites.accepted_once").pop().unwrap();
    let readme = include_str!("../../../README.md");
    assert!(readme.contains(&story.text()), "{}", story.text());
    assert!(story.markdown().contains("```mermaid\nsequenceDiagram\n"), "{}", story.markdown());
}

#[test]
fn the_step_that_went_wrong_is_marked() {
    let text = format!(
        "{SHOP}test late = {{ place(ana, no: 1, day: 0); refund(1, today: 40) -> (); assert orders.size == 0; }}\n"
    );
    let story = of("wrong", &text, "m.late");
    assert_eq!(story.status, Status::Fail);
    let shown = "  When     ana places 1, with day 0
  And      somebody refunds 1, with today 40
  Then     it is done    <- here
  And      the number of orders is 0
  It does not hold: ";
    assert!(story.text().contains(shown), "{}", story.text());
}

#[test]
fn a_property_by_the_smallest_values_that_break_it() {
    let text = format!(
        "{SHOP}@given(orders -> Map(1 -> Order(0)))\ntest any(today: 0..=60) = {{ refund(1, today: today); }}\n"
    );
    let shown = "  for today anything from 0 to 60
  Where    today is 31
  Given    order 1 has day 0
  When     somebody refunds 1, with today    <- here
";
    let story = of("property", &text, "m.any");
    assert!(story.text().contains(shown), "{}", story.text());
}

/// An id says what it is of, wherever its type is known.
#[test]
fn an_id_goes_by_what_it_is_of() {
    let text = told(&corpus("types-ids"), "blog.ids_are_keys").remove(0).text();
    let shown = "  When     somebody joins user 1, with name \"ana\"\n  And      somebody posts user 1, with post 7\n";
    assert!(text.contains(shown) && text.contains("is root (user 1)"), "{text}");
    let law = "type User(name: Text);\nstate users: Map[Id[User], User];\nstate last: Option[Id[User]] = none;\n\
               rule join(u: Id[User]) = { users[u] = User(\"\"); last = Some(u); }\n\
               law nobody(t: Trace[join]) = t.steps.size < 2;\n";
    let text = of("ids", law, "m.nobody").text();
    assert!(text.contains("When     somebody joins user ") && text.contains("last is now user "), "{text}");
}

/// `seats.refill` is done to the seats, and a `by` that a rule counts with is nobody.
#[test]
fn a_rule_of_a_use_acts_on_what_is_used() {
    let story = |name: &str| told(&corpus("vocab-own-kind"), name).remove(0);
    let text = story("hall.a_step_goes_up_to_the_limit").text();
    let shown = "  When     somebody does \"up\" to seats by 2\n  Then     it gives 2\n";
    assert!(text.contains(shown) && text.contains("When     somebody refills seats\n"), "{text}");
    assert_eq!(story("hall.seats.within").title, "seats within");
}

#[test]
fn a_law_by_the_run_that_breaks_it() {
    let text = format!(
        "{SHOP}@why(\"a sale is final after a month\")\nlaw kept(t: Trace[refund], no: 1..=9) =\n  \
         t.steps.all(s => no in s.before.orders implies no in s.after.orders);\n"
    );
    let story = of("law", &one_order(&text), "m.kept");
    let text = story.text();
    assert!(text.contains("  kept: \"a sale is final after a month\"\n"), "{text}");
    assert!(text.contains("  after every step, if no is in orders before, then no is in orders after\n"), "{text}");
    let run = "  Given    caller 0 places 1, with day 0\n  Where    no is 1\n  When     somebody refunds 1, with today 0\n  \
               Then     order 1 is gone\n";
    assert!(text.contains(run), "{text}");
    let diagram = story.diagram.unwrap();
    assert!(diagram.contains("caller->>m_m: refund(1, today: 0)\n"), "{diagram}");
    assert!(diagram.contains("m_m->>s_orders: write 1: Order(0, paid: true) -#gt; nothing\n"), "{diagram}");
}

/// Without a rule that places orders only a drawn world has one.
#[test]
fn a_law_over_two_traces_by_the_two_runs_that_break_it() {
    let law = "
        state n: Int = 0;
        rule up() = { n = n + 1; }
        rule read(by: 1..=1) -> Int = n;
        law same(a: Trace[up | read], b: Trace[up | read]) =
          a.steps.filter(it.event.is(read(_))).map(it.event) == b.steps.filter(it.event.is(read(_))).map(it.event)
            implies a.steps.filter(it.event.is(read(_))).map(it.reply)
              == b.steps.filter(it.event.is(read(_))).map(it.reply);";
    let story = of("two-runs", law, "m.same");
    let told: Vec<(&str, &str)> = story.lines.iter().map(|l| (l.word.as_str(), &*l.text)).collect();
    let second = told.iter().position(|line| *line == ("given", "the same beginning a second time")).unwrap();
    // One of them counts first, and both read.
    let says = |run: &[(&str, &str)], what: &str| run.iter().any(|(_, text)| text.contains(what));
    let (one, other) = (&told[..second], &told[second + 1..]);
    let (more, less) = if says(one, "1") && one.len() > other.len() { (one, other) } else { (other, one) };
    assert!(says(more, "it gives 1") && says(less, "it gives 0"), "{told:?}");
    assert_eq!(story.diagram, None);
}

#[test]
fn a_run_that_begins_in_a_drawn_world_says_so() {
    let (rest, _) = SHOP.split_once("rule place").unwrap();
    let text = format!("{rest}law none(t: Trace[refund]) = t.steps.all(s => s.before.orders.size == 0);\n");
    let text = of("drawn", &one_order(&text), "m.none").text();
    assert!(text.contains(" has day 0 and paid false\n  When     somebody refunds 1, with today 0\n"), "{text}");
    assert!(text.ends_with("Nobody looked whether calls lead to where it begins.\n"), "{text}");
}

#[test]
fn a_law_that_holds_shows_what_it_claims_and_that_it_is_no_proof() {
    let story = told(&corpus("p03-invites-and-webhooks"), "invites.closed_stays_closed").pop().unwrap();
    let claim = "after every step, if (i is in invites before, and the status of invite i before is not pending), \
                 then the status of invite i after is the status of invite i before";
    assert_eq!(story.claims, ["for i any invite id", claim]);
    assert_eq!((story.lines.len(), story.diagram.as_ref()), (0, None));
    assert_eq!(story.ends, "It held in all 200 runs of up to 37 steps that were tried. That is no proof.");
}

/// A paraphrase that says something else would be believed.
#[test]
fn what_has_no_words_is_quoted() {
    let claim = |body: &str| {
        let text = format!("{SHOP}law odd(t: Trace[place | refund]) = {body};\n");
        of("odd", &text, "m.odd").claims.pop().unwrap()
    };
    assert_eq!(claim("t.steps.size < 1000"), "`t.steps.size < 1000`");
    let of_a_step = claim("t.steps.all(s => s.before.orders == s.after.orders or s.reply.is(Ok(_)))");
    assert_eq!(of_a_step, "after every step, orders before is orders after, or `s.reply` is ok");
    let nested =
        claim("t.states.all(w => w.orders.size == 0 or (w.orders.size > 0 and not (3 in w.orders)) or 3 in w.orders)");
    assert_eq!(
        nested,
        "at every moment, the number of orders is 0, or (the number of orders is more than 0, and 3 is not in orders), \
         or 3 is in orders"
    );
}

/// The first program that `init` makes, without the guard its lesson takes out.
#[test]
fn the_first_program_is_told() {
    let text = "type Person = Ana | Bob | Cleo;\nstate cards: Map[Person, Int];\n\
                rule buy(who: Person) -> Int = { cards[who] = (cards[who] else 0) + 1; return cards[who]; }\n\
                @guard(from in cards and to in cards else NoCard)\nrule join(from: Person, to: Person) -> Int = {\n  \
                let both = cards[from] + cards[to];\n  cards[to] = both;\n  cards.remove(from);\n  return both;\n}\n\
                law no_stamp_is_lost(t: Trace[join]) =\n  \
                t.steps.all(s => s.after.cards.values.sum() == s.before.cards.values.sum());\n";
    let story = of("first", text, "m.no_stamp_is_lost");
    let claim = "after every step, the sum of the values of cards after is the sum of the values of cards before";
    assert_eq!(story.claims, [claim]);
    let lines: Vec<String> = story.lines.iter().map(|l| format!("{} {}", l.word.as_str(), l.text)).collect();
    let when = lines.iter().find(|l| l.starts_with("when")).unwrap_or_else(|| panic!("{lines:#?}"));
    // Whoever is drawn: the law breaks where a card is joined to itself.
    let is_told = ["ana", "bob", "cleo"].iter().any(|who| *when == format!("when somebody joins {who}, to {who}"));
    assert!(is_told, "{when}");
}

/// What falls due has its time, and nobody calls it.
#[test]
fn time_that_passes_is_told() {
    let text = "state rung: Int = 0;\n@on(every(1min))\nrule ring() = { rung = rung + 1; }\n\
                law quiet(t: Trace[ring]) = t.states.all(s => s.rung < 2);\n";
    let story = of("time", text, "m.quiet");
    let lines: Vec<String> = story.lines.iter().map(|l| format!("{} {}", l.word.as_str(), l.text)).collect();
    let due = lines.iter().position(|l| l == "when 1min pass").unwrap_or_else(|| panic!("{lines:#?}"));
    assert_eq!(lines[due + 1], "when ring runs by itself");
    assert!(lines.last().unwrap().starts_with("then rung is now 2"), "{lines:#?}");
}

#[test]
fn a_row_of_a_table() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("story-row");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("m.slg"), SHOP).unwrap();
    let all = told(&dir, "m.in_time");
    let lines = |s: &Story| s.lines.iter().map(|l| format!("{} {}", l.word.as_str(), l.text)).collect::<Vec<_>>();
    assert_eq!(lines(&all[0]), ["where days is 30", "then in time is true"]);
    assert_eq!((all.len(), all[1].status), (2, Status::Pass));
}

/// Every check of the corpus has a story, and none that says less than the check: no line is empty.
#[test]
fn every_check_of_the_corpus_is_told() {
    let few = Config { runs: 2, traces: 2, steps: 4, ..Config::default() };
    let mut told = 0;
    let dirs: Vec<_> =
        std::fs::read_dir(corpus("")).unwrap().map(|e| e.unwrap().path()).filter(|d| d.is_dir()).collect();
    assert!(dirs.len() > 200, "found only {} programs", dirs.len());
    for dir in dirs {
        let loaded = Project::open(&dir).and_then(|p| p.check(&Overlay::new())).unwrap();
        let checks: Vec<String> =
            spec_lang_testing::checks(&loaded.program.prog).iter().map(|c| c.name(&loaded.program.prog)).collect();
        let names: Vec<&str> = checks.iter().map(String::as_str).collect();
        for story in stories(&loaded, &names, few).unwrap_or_else(|why| panic!("{}: {why}", dir.display())) {
            told += 1;
            assert!(story.lines.iter().all(|l| !l.text.trim().is_empty()), "{story:#?}");
            assert!(story.kind == "law" || !story.lines.is_empty(), "{story:#?}");
            story.markdown();
        }
    }
    assert!(told > 300, "{told}");
}

/// Whoever approves reads it anywhere.
#[test]
fn what_is_secret_is_not_told() {
    let text = "\
type User(@pii name: Text, @secret key: Text, tries: Int = 0);
state users: Map[Int, User];
@secret state last: Text = \"\";
rule add(@pii name: Text, @secret key: Text) -> User = { last = key; users[1] = User(name, key: key); return users[1]; }
test one(@secret key: Text where self.size == 5) = { assert key != key; }
law nobody(t: Trace[add]) = t.steps.all(s => s.after.users.size == 0);
";
    let law = of("hidden", text, "m.nobody");
    let shown = "  When     somebody adds a private value, with key a secret
  Then     it gives user (name a private value, key a secret, tries 0)
  And      user 1 has name a private value, key a secret and tries 0
";
    let told = law.markdown() + &law.text();
    assert!(told.contains(shown), "{told}");
    assert!(told.contains("caller->>m_m: add(?pii, key: ?secret)"), "{told}");
    assert!(of("hidden", text, "m.one").text().contains("Where    key is a secret\n"));
}

/// Who is refused in a story hears what the app says to them, in the text of a test and in a run that breaks a law; an
/// error without a sentence goes by its name.
#[test]
fn a_refusal_in_the_words_of_the_app() {
    let text = "\
use errors;
error NotPaid(no: Int) = \"ticket {no} is not paid\";
state paid: Set[Int];
state left: Int = 0;
@guard(no in paid else NotPaid(no))
@uses(left.write, paid.read)
rule leave(no: 1..=3) = { left = left + 1; }
@guard(no > 1 else TooLow)
@uses(paid.write)
rule pay(no: 1..=3) = { paid.insert(no); }
test unpaid = { leave(2) -> fail NotPaid(2); leave(3) -> fail NotPaid; pay(1) -> fail TooLow; }
law nobody_waits(t: Trace[leave | pay]) = t.steps.all(s => s.reply.is(Ok(_)));
";
    let story = of("sentence", text, "m.unpaid");
    let then: Vec<&str> = story.lines.iter().filter(|l| l.word == Word::Then).map(|l| l.text.as_str()).collect();
    let by_name = ["it is refused: not paid", "it is refused: too low"];
    assert_eq!(then, ["it is refused: ticket 2 is not paid", by_name[0], by_name[1]]);
    let broken = of("sentence", text, "m.nobody_waits").text();
    let refused = broken.lines().rfind(|l| l.contains("it is refused: ")).unwrap().to_string();
    assert!(refused.contains("is not paid") || refused.contains("too low"), "{broken}");
}

/// What an error is told with may hang on what the test did before: then it is told as it is written, for nobody has run it.
#[test]
fn what_a_refusal_says_of_a_state_is_told_as_written() {
    let text = "\
use errors;
error Empty(still: Int, of: Int) = \"{still} of {of} are left\";
const ALL: Int = 2;
state left: Int = 2;
fn rest() -> Int = left;
@guard(left > 1 else Empty(left, of: ALL))
rule take() = { left = left - 1; }
test named = { take(); take() -> fail Empty(left, of: ALL); }
test asked = { take(); take() -> fail Empty(rest(), of: ALL); }
test fixed = { take(); take() -> fail Empty(2 - 1, of: ALL); }
";
    for (check, says) in [
        ("m.named", "it is refused: empty (left, all)"),
        ("m.asked", "it is refused: empty (rest, all)"),
        ("m.fixed", "it is refused: 1 of 2 are left"),
    ] {
        let story = of("state-in-a-refusal", text, check);
        assert_eq!((story.status, story.lines.last().unwrap().text.as_str()), (Status::Pass, says), "{}", story.text());
    }
}

/// `is` between two claims read as one of a thing: "paid is 1 is lost is less than 5".
#[test]
fn a_claim_that_goes_with_another_is_told_so() {
    let says = |claim: &str| {
        let text = format!("test when(lost: 0..=9, late: Bool) = {{ assert {claim}; }}\n");
        let story = of("claims", &text, "m.when").text();
        story.lines().find_map(|l| l.trim().strip_prefix("Then     ")).unwrap_or_else(|| panic!("{story}")).to_string()
    };
    assert_eq!(says("(lost + 1 == 1) == (lost < 1)"), "(lost + 1) is 1 exactly when lost is less than 1");
    assert_eq!(
        says("(lost < 5) == (not (lost >= 5))"),
        "lost is less than 5 exactly when it is not so that lost is at least 5"
    );
    assert_eq!(says("late == (late and lost >= 0)"), "late exactly when (late, and lost is at least 0)");
    assert_eq!(says("(lost < 5) != (lost > 4)"), "lost is less than 5 or else, and never both, lost is more than 4");
    assert_eq!(says("(lost < 10) == true"), "lost is less than 10");
    assert_eq!(says("(lost > 9) == false"), "it is not so that lost is more than 9");
}
