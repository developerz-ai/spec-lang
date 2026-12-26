//! The edges of a fn or a rule: the two calls beside each choice, and a table that holds as it is pasted.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stdout)]

use spec_lang_ir::DeclRef;
use spec_lang_syntax::FileId;
use spec_lang_testing::{Check, Config, Runner, Status, checks, run_all};
use spec_lang_types::Checked;
use spec_lang_verbs::edges::{Choice, Edges, edges, of};
use spec_lang_verbs::{Loaded, Overlay, Project};
use spec_lang_world::parallel::{RunResult, first_failure};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;

fn load(name: &str, text: &str) -> Loaded<Checked> {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("edges-{name}"));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("m.slg"), text).unwrap();
    let checked = Project::open(&dir).and_then(|p| p.check(&Overlay::new()));
    checked.unwrap_or_else(|s| panic!("{name}: {:?}", s.errors()))
}

fn found(name: &str, text: &str, decl: &str) -> Edges {
    of(&load(name, text), decl, Config::default()).unwrap()
}

/// `(1, today: 30) -> ok | (1, today: 31) -> fail Expired`, and whether nothing is between them.
fn sides(c: &Choice) -> (String, bool) {
    let side = |call: &Option<spec_lang_verbs::edges::Call>| {
        call.as_ref().map_or("none".to_string(), |c| format!("{} -> {}", c.asks, c.gives))
    };
    (format!("{} | {}", side(&c.holds), side(&c.fails)), c.is_edge)
}

const SHOP: &str = "\
type Order(day: Int, paid: Bool = true);
state orders: Map[Int, Order];
fn late(days: Int) -> Bool = days > 30;
@guard(no in orders else Unknown)
@guard(not late(today - orders[no].day) else Expired)
rule refund(no: 1..=9, today: 0..=2000) = { orders.remove(no); }
fn fee(days: Int) -> Int = if days > 7 and days < 100 then days * 2 else 0;
fn grade(n: 0..=100) -> Text = match n { 0 => \"none\"; 1 => \"one\"; _ => \"many\"; }
";

/// The edge of a guard may be in a fn it calls.
#[test]
fn a_rule_has_the_two_calls_beside_each_guard() {
    let e = found("rule", SHOP, "m.refund");
    let all: Vec<_> = e.choices.iter().map(sides).collect();
    assert_eq!(
        all,
        [
            ("refund(1, today: 0) -> ok | refund(2, today: 0) -> fail Unknown".to_string(), true),
            ("refund(1, today: 30) -> ok | refund(1, today: 31) -> fail Expired".to_string(), true),
        ]
    );
    assert_eq!(
        e.choices[1].holds.as_ref().unwrap().world,
        [("orders".into(), "Map(1 -> Order(0, paid: false))".into())]
    );
    let table = "@given(orders -> Map(1 -> Order(0, paid: false)))\n@cases(\n  (1, today: 0) -> (),\n  \
                 (2, today: 0) -> fail Unknown,\n  (1, today: 30) -> (),\n  (1, today: 31) -> fail Expired,\n)\n\
                 test refund_at_its_edges(no: 1..=9, today: 0..=2000) = {\n  refund(no, today: today);\n}\n";
    assert_eq!(e.table, [table]);
    // The example of the documentation.
    assert!(include_str!("../../../README.md").contains(table));
}

/// Whoever has pasted it and asks again gets a test by another name, which can stand below the first.
#[test]
fn a_test_is_named_as_nothing_else_is() {
    let first = found("rule", SHOP, "m.refund").table.concat();
    let again = found("rule-again", &format!("{SHOP}{first}"), "m.refund").table.concat();
    assert!(again.contains("\ntest refund_at_its_edges_2("), "{again}");
    let both = load("rule-both", &format!("{SHOP}{first}{again}"));
    assert!(run_all(&both.program, Config::default()).checks.iter().all(|c| c.status == Status::Pass));
}

/// A row that names what the module has no name for would be refused.
#[test]
fn what_the_module_cannot_name_is_in_no_table() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("edges-names");
    std::fs::create_dir_all(&dir).unwrap();
    let shelf = "pub type Fruit = Apple | Pear;\npub type Basket(fruit: Fruit, size: Int);\n";
    std::fs::write(dir.join("shelf.slg"), shelf).unwrap();
    for (uses, has) in [("use shelf.Basket;\n", false), ("use shelf.Basket;\nuse shelf.Fruit;\n", true)] {
        std::fs::write(dir.join("m.slg"), format!("{uses}fn big(b: Basket) -> Bool = b.size > 7;\n")).unwrap();
        let loaded = Project::open(&dir).and_then(|p| p.check(&Overlay::new())).unwrap();
        let e = of(&loaded, "m.big", Config::default()).unwrap();
        assert!(e.choices.iter().any(|c| c.is_edge), "{e:?}");
        assert_eq!((!e.table.is_empty(), e.hidden == 0), (has, has), "{:?}", e.table);
    }
}

/// A test draws other numbers and ids than the calls here did, so a row with one of them would be false as it is pasted.
#[test]
fn what_draws_has_edges_and_no_table() {
    let program = "\
type Ticket(who: Int);
state tickets: Map[Id[Ticket], Ticket];
@uses(tickets[Id.fresh()].write, random.read)
rule made(who: Int) -> Id[Ticket] = { let id = Id.fresh(); tickets[id] = Ticket(who); return id; }
@uses(tickets[Id.fresh()].write, random.read)
rule take(who: 1..=9) -> Id[Ticket] = { if who > 4 { return made(who); } return made(0); }
@uses(random.read)
rule roll(sides: 2..=20) -> Int = { if sides > 6 { return 0; } return random.int(1..=sides); }
@uses(tickets.write)
rule clear(all: 0..=9) = { if all > 4 { tickets = Map(); } }
";
    for rule in ["m.take", "m.roll"] {
        let e = found("draws", program, rule);
        assert!(e.drawn && e.table.is_empty() && e.choices.iter().any(|c| c.is_edge), "{e:?}");
        assert!(e.text().contains("no table: it draws numbers or ids"), "{}", e.text());
    }
    let still = found("draws", program, "m.clear");
    assert!(!still.drawn && still.table.len() == 1, "{still:?}");
}

#[test]
fn a_fn_has_rows_for_its_own_table() {
    let e = found("fn", SHOP, "m.fee");
    let all: Vec<_> = e.choices.iter().map(|c| (c.asks.clone(), sides(c).0)).collect();
    assert_eq!(
        all,
        [
            ("days > 7".to_string(), "fee(8) -> 16 | fee(7) -> 0".to_string()),
            ("days < 100".into(), "fee(99) -> 198 | fee(100) -> 0".into()),
        ]
    );
    assert_eq!(e.table, ["@cases(\n  8 -> 16,\n  7 -> 0,\n  99 -> 198,\n  100 -> 0,\n)\n"]);
    let had = SHOP.replace("fn fee", "@cases(8 -> 16, 100 -> 0)\nfn fee");
    let more = found("rows", &had, "m.fee");
    assert_eq!(more.table, ["@cases(\n  7 -> 0,\n  99 -> 198,\n)\n"]);
    assert_eq!(more.rows, ["7 -> 0", "99 -> 198"]);
    // As text they say whose they are: no declaration stands behind them.
    assert!(
        more.text().contains("\n// rows of `fn fee`: add them to its `@cases(..)`, or put this before it\n@cases(")
    );
    // What decides nothing but the answer has an edge too.
    assert_eq!(sides(&found("late", SHOP, "m.late").choices[0]), ("late(31) -> true | late(30) -> false".into(), true));
}

/// An infinity, a third and the least `Int` have a text and no literal: a row works them out.
#[test]
fn a_number_without_a_literal_is_worked_out() {
    let rows = [
        ("far", "fn far(n: Int) -> Float = if n > 5 then -1.0 / 0.0 else 0.5;\n", "6 -> (-1.0 / 0.0)"),
        ("third", "fn third(n: Int) -> Decimal = if n > 5 then 2.0 / 3.0 else 0.5;\n", "6 -> (2.0 / 3.0)"),
        (
            "least",
            "fn least(n: Int) -> Int = if n > 5 then -170141183460469231731687303715884105727 - 1 else 0;\n",
            "6 -> (-170141183460469231731687303715884105727 - 1)",
        ),
    ];
    for (name, text, row) in rows {
        let e = found(name, text, &format!("m.{name}"));
        assert!(e.rows.iter().any(|r| r == row), "{:?}", e.rows);
        let with_rows = load(name, &format!("{}{text}", e.table[0]));
        let all = run_all(&with_rows.program, Config::default()).checks;
        assert!(all.len() == e.rows.len() && all.iter().all(|c| c.status == Status::Pass), "{all:?}");
    }
}

#[test]
fn an_arm_has_the_values_beside_it() {
    let e = found("arm", SHOP, "m.grade");
    let all: Vec<_> = e.choices.iter().map(sides).collect();
    assert_eq!(all.len(), 3);
    assert_eq!(all[0], ("grade(0) -> \"none\" | grade(1) -> \"one\"".into(), true));
    assert!(all.iter().all(|(_, is_edge)| *is_edge), "{all:?}");
}

#[test]
fn what_has_no_edges_says_why() {
    let shop = format!(
        "{SHOP}fn key() -> Int = foreign c \"key\";\nfn two() -> Int = 2;\nrule add(n: mut Int) = {{ n = n + 1; }}\n\
         type Page(n: Int);\nrule take() -> own Page = machine {{ return Page(1); }}\n\
         rule give(p: own Page) = machine {{ add_to(p.n); }}\nrule add_to(n: Int) = {{ }}\n"
    );
    let loaded = load("none", &shop);
    let why = |name: &str| of(&loaded, name, Config::default()).unwrap_err();
    assert_eq!(why("m.key"), "the body of `key` is `foreign`: only a backend runs it");
    assert_eq!(why("m.add"), "`add` changes the place `n` that it is lent: a row has none to lend");
    for name in ["take", "give"] {
        assert_eq!(why(&format!("m.{name}")), format!("`{name}` hands on what somebody owns: a row owns nothing"));
    }
    assert_eq!(why("m.orders"), "`orders` is a state: edges are of a fn or a rule");
    assert_eq!(why("m"), "`m` is more than one declaration: name a fn or a rule");
    assert!(of(&loaded, "m.two", Config::default()).unwrap().choices.is_empty());
}

/// `seats.up` is what `counter seats` stands for: it has edges, and no place of its own for a table.
#[test]
fn a_part_of_a_use_has_edges_and_no_table() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/vocab-own-kind");
    let loaded =
        Project::open(&dir).and_then(|p| p.check(&Overlay::new())).unwrap_or_else(|s| panic!("{:?}", s.errors()));
    let e = of(&loaded, "hall.seats.up", Config::default()).unwrap();
    assert_eq!(e.choices.len(), 1);
    assert!(e.choices[0].is_edge && e.table.is_empty(), "{e:?}");
    assert!(e.text().contains("\n  no table: it is what `counter seats` stands for"), "{}", e.text());
}

/// `Bits.has` is no name for a test, and its table calls it by that name.
/// The calls with one are shown, and no row can say which it is.
#[test]
fn a_function_stands_in_no_table() {
    let text = "fn apply(f: Int -> Int, to: Int) -> Int = if to > 3 then f(to) else 0;
fn of_the_first(by: List[(Int -> Int, 1..=9)]) -> Bool = by.size > 0;
test t = { assert apply(x => x + 1, to: 5) == 6 and of_the_first([(x => x, 2)]); }
";
    let apply = found("function", text, "apply");
    assert!(apply.choices[0].is_edge);
    assert!(apply.table.is_empty() && apply.hidden == 2, "{:?}", apply.table);
    // An empty list has none in it.
    assert_eq!(found("function", text, "of_the_first").table, ["@cases(\n  [] -> false,\n)\n"]);
}

#[test]
fn a_member_has_a_table_of_its_own() {
    let text = "type Bits(low: Int) { fn is_low(b: Bits) -> Bool = b.low < 5; }\n\
                state all: Bits = Bits(3);\nfn now_low(n: 0..=9) -> Bool = n > 4 and all.is_low();\n";
    let e = found("member", text, "m.Bits.is_low");
    assert_eq!(sides(&e.choices[0]).0, "Bits.is_low(Bits(4)) -> true | Bits.is_low(Bits(5)) -> false");
}

/// Each part of a choice has its two sides, whatever it asks; a number of any kind has an edge, one step wide.
#[test]
fn every_part_of_a_choice_is_shown() {
    let text = "\
state paid: Map[Int, Money[USD]] = Map(1 -> 20USD);
@guard(no in paid and amount <= paid[no] else TooMuch)
rule refund(no: 1..=9, amount: 0USD..=50USD) = { paid[no] = paid[no] - amount; }
fn wait(since: Time, tries: u8) -> Bool = if since > 30min or tries >= 200 then false else true;
fn between(a: 0..=9, b: 0..=9) -> Text = if 2 < a <= b then \"in\" else \"out\";
fn small(xs: List[Int]) -> Bool = xs.all(x => x < 5);
";
    let loaded = load("parts", text);
    let all = |name: &str| {
        let e = of(&loaded, name, Config::default()).unwrap();
        e.choices.iter().map(|c| (c.asks.clone(), sides(c).0, c.is_edge)).collect::<Vec<_>>()
    };
    let is = |asks: &str, sides: &str, edge: bool| (asks.to_string(), sides.to_string(), edge);
    assert_eq!(
        all("m.refund"),
        [
            is("no in paid", "refund(1, amount: 0.00USD) -> ok | refund(2, amount: 0.00USD) -> fail TooMuch", true),
            is(
                "amount <= paid[no]",
                "refund(1, amount: 20.00USD) -> ok | refund(1, amount: 20.01USD) -> fail TooMuch",
                true
            ),
        ]
    );
    assert_eq!(
        all("m.wait"),
        [
            is("since > 30min", "wait(1800000000001ns, tries: 0u8) -> false | wait(30min, tries: 0u8) -> true", true),
            is("tries >= 200", "wait(0s, tries: 200u8) -> false | wait(0s, tries: 199u8) -> true", true),
        ]
    );
    let two = all("m.between");
    assert_eq!(two.iter().map(|x| (x.0.as_str(), x.2)).collect::<Vec<_>>(), [("2 < a", true), ("a <= b", true)]);
    assert_eq!(all("m.small").len(), 1);
}

/// A text that a pattern takes is made smaller, and is one still.
#[test]
fn a_text_with_a_pattern_is_as_small_as_that_lets_it_be() {
    let text = "type Slug = Text where self.matches(re\"[a-z]+-[0-9]{2}\");\n\
                fn fee(of: Slug, days: Int) -> Int = if days > 30 then 5 else 0;\n";
    let all: Vec<_> = found("pattern", text, "m.fee").choices.iter().map(sides).collect();
    assert_eq!(all, [("fee(\"a-00\", days: 31) -> 5 | fee(\"a-00\", days: 30) -> 0".to_string(), true)]);
}

/// The time is a number like the others.
#[test]
fn a_guard_on_the_time_has_its_edge() {
    let text = "\
state held: Map[Int, Time] = Map(1 -> 0s);
@guard(no in held else Unknown)
@guard(now() - held[no] < 30min else Late)
rule keep(no: 1..=9) = { held.remove(no); }
";
    let e = found("time", text, "m.keep");
    let late = &e.choices[1];
    let (holds, fails) = (late.holds.as_ref().unwrap(), late.fails.as_ref().unwrap());
    assert_eq!((&*holds.asks, &*holds.gives, holds.now.as_deref()), ("keep(1)", "ok", Some("1799999999999ns")));
    assert_eq!((&*fails.asks, &*fails.gives, fails.now.as_deref()), ("keep(1)", "fail Late", Some("30min")));
    let table = "@given(clock.at(30min))\n@cases(\n  1 -> fail Late,\n)\n";
    assert!(late.is_edge && e.table.iter().any(|t| t.starts_with(table)), "{:#?}", e.table);
}

/// What the tables of one program came to: declarations looked at, their choices, those with an edge, tables.
type Count = [usize; 4];

/// Pastes every table that `edges` prints of a program into it, all at once, and runs them.
fn pasted_holds(dir: &Path, config: Config) -> Count {
    let project = Project::open(dir).unwrap();
    let loaded = project.check(&Overlay::new()).unwrap();
    let p = &loaded.program.prog;
    let mut count = Count::default();
    // By file: what to put in, and where.
    let mut pasted: BTreeMap<FileId, Vec<(usize, String)>> = BTreeMap::new();
    let mut names = Vec::new();
    for d in p.own().filter(|d| matches!(d, DeclRef::Fn(_) | DeclRef::Rule(_))) {
        let info = p.info(d);
        let file = p.sources.get(info.span.file).unwrap();
        if project.path_of(&file.path).is_none() {
            // Of a library: nothing is pasted there, so nothing is looked for, which takes seconds a function.
            continue;
        }
        let Ok(e) = edges(&loaded, d, config) else { continue };
        let with_edge = e.choices.iter().filter(|c| c.is_edge).count();
        for table in &e.table {
            let own = table.contains("\ntest ") || table.starts_with("test ");
            if !own && matches!(d, DeclRef::Fn(f) if !p.func(f).cases.is_empty()) {
                // It has a table: the rows go into that one.
                continue;
            }
            let at = if own { file.text.len() } else { info.span.lo as usize };
            let text = if own { format!("\n{table}") } else { table.clone() };
            pasted.entry(info.span.file).or_default().push((at, text));
            let test = || table.split("test ").nth(1).and_then(|t| t.split(['(', ' ']).next()).unwrap().to_string();
            names.push((info.module, if own { test() } else { info.name.clone() }, own));
            count[3] += 1;
        }
        for (all, more) in count.iter_mut().zip([1, e.choices.len(), with_edge]) {
            *all += more;
        }
    }
    let overlay = pasted.into_iter().map(|(file, mut texts)| {
        let file = p.sources.get(file).unwrap();
        let mut text = file.text.to_string();
        texts.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
        texts.iter().for_each(|(at, new)| text.insert_str(*at, new));
        (project.path_of(&file.path).unwrap(), Some(text))
    });
    let new = project.check(&overlay.collect());
    let new = new.unwrap_or_else(|s| panic!("{}:\n{:#?}", dir.display(), s.errors()));
    let q = &new.program.prog;
    let mut runner = Runner::new(&new.program, config);
    for (module, name, own) in names {
        let is_it = |c: &Check| {
            let info = q.info(c.decl());
            info.module == module && if own { info.name.starts_with(&name) } else { info.name == name }
        };
        let its: Vec<Check> = checks(q).into_iter().filter(is_it).collect();
        assert!(!its.is_empty(), "{}: {name}", dir.display());
        for check in its {
            let ended = runner.check(check).check;
            assert_eq!(ended.status, Status::Pass, "{} {name}:\n{ended:#?}", dir.display());
        }
    }
    count
}

/// On as many threads as there are, each program by itself.
#[test]
fn every_table_of_the_corpus_holds_as_it_is_pasted() {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let config = Config { runs: 20, jobs: 1, ..Config::default() };
    let dirs: Vec<_> = std::fs::read_dir(corpus).unwrap().map(|e| e.unwrap().path()).filter(|d| d.is_dir()).collect();
    assert!(dirs.len() > 200, "found only {} programs", dirs.len());
    let counts = Mutex::new(Vec::new());
    first_failure(
        u32::try_from(dirs.len()).unwrap(),
        std::thread::available_parallelism().map_or(1, usize::from),
        || (),
        |(), i| {
            let count = pasted_holds(&dirs[i as usize], config);
            counts.lock().unwrap().push(count);
            RunResult::<()> { tally: 0, failure: None, record: None }
        },
    );
    let counts = counts.into_inner().unwrap();
    assert_eq!(counts.len(), dirs.len());
    let [looked, choices, found, tables] = [0, 1, 2, 3].map(|i| counts.iter().map(|c| c[i]).sum::<usize>());
    println!("{looked} looked at, {choices} choices, {found} with an edge, {tables} tables pasted");
    assert!(tables > 60, "{tables}");
}
