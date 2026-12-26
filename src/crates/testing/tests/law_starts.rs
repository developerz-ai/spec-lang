//! Where a law's traces start: a random start the law's own parameters
//! refute was never allowed and judges no rule; a start the rules reached
//! judges them, whatever step the law breaks at.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_diag::contract::Reached;
use spec_lang_ir::load_sources;
use spec_lang_testing::{CheckResult, Config, Evidence, Status, run_all};
use spec_lang_types::Checked;

fn law(src: &str) -> CheckResult {
    let loaded = load_sources(vec![("m".into(), "m.slg".into(), src.into())]);
    let program = Checked::typed(loaded.unwrap_or_else(|f| panic!("{}", f.render()))).unwrap();
    let cfg = Config { traces: 200, steps: 6, ..Config::default() };
    run_all(&program, cfg).checks.into_iter().find(|c| c.decl == "m.keyed").unwrap()
}

/// A key `keyed` draws can miss a bad row that the draw of the start world's check missed too.
const KEYED: &str = "
type Key = 1..=4;
type Row(owner: Key, n: Int = 0);
state rows: Map[Key, Row];
pub rule put(k: Key) = { rows[k] = Row(ROW); }
law keyed(t: Trace[put], k: Key) = t.states.all(w => k in w.rows implies w.rows[k].owner == k);
";

#[test]
fn a_start_the_parameters_refute_is_dropped() {
    let law = law(&KEYED.replace("ROW", "k"));
    assert_eq!(law.status, Status::Pass, "{:?}", law.diag);
    // Dropped traces are not counted among the lawful ones.
    let Evidence::Traces(traces) = law.evidence else { panic!("{:?}", law.evidence) };
    assert!(traces.lawful > 0 && traces.lawful < 100, "{} of 100 random starts were judged", traces.lawful);
    assert_eq!((traces.judged, traces.steps), (100 + traces.lawful, 6));
}

#[test]
fn a_rule_that_breaks_the_law_is_still_found() {
    let law = law(&KEYED.replace("ROW", "1"));
    assert_eq!(law.status, Status::Fail);
}

#[test]
fn a_reached_start_is_never_dropped() {
    // No traced rule changes anything, so the law can break only at a start `spoil` reached.
    let law = law("
        state n: 0..=1 = 0;
        pub rule spoil() = { n = 1; }
        pub rule rest() = { }
        law keyed(t: Trace[rest]) = t.states.all(w => w.n == 0);
    ");
    assert_eq!(law.status, Status::Fail);
    let shown = law.diag.unwrap().counterexample.unwrap();
    assert_eq!((shown.broke_at, shown.start.reached), (0, Reached::By(vec!["m.spoil();".to_string()])));
}

/// What a law cannot be evaluated on is its own fault, and the smallest such world is shown.
#[test]
fn a_law_without_an_answer_on_a_drawn_world_is_red_with_that_world() {
    let law = law("type Key = 1..=4;
        state rows: Map[Key, Int];
        pub rule touch(k: Key) = { rows[k] = rows[k] + 1; }
        law keyed(t: Trace[touch]) = t.states.all(w => w.rows.keys.all(k => w.rows[k + 10] == 0));");
    let said = law.diag.unwrap();
    assert_eq!((law.status, said.code), (Status::Fail, "F-LAW"));
    assert_eq!(said.message, "the law failed with Missing instead of giving a Bool");
    // Which entry it asked for, and how the program begins where the start does not.
    assert!(said.notes.iter().any(|n| n.starts_with("`w.rows[k + 10]` has no entry for `")), "{said:?}");
    assert!(said.notes.iter().any(|n| n.contains("it begins with `rows = Map()`")), "{said:?}");
    let shown = said.counterexample.unwrap();
    assert_eq!((shown.broke_at, shown.start.reached), (0, Reached::NotSearched));
    let (_, rows) = &shown.start.world[0];
    assert!(rows.starts_with("Map(") && rows.ends_with(" -> 0)") && !rows.contains(','), "{rows}");
}

/// It has no answer for one `k` in a hundred. The world is drawn with one that breaks it, and judged with that one.
#[test]
fn the_parameters_that_leave_a_law_without_an_answer_are_kept_with_the_world() {
    let law = law("state n: 0..=1 = 0;
        pub rule rest() = { }
        law keyed(t: Trace[rest], k: 1..=100) = t.states.all(w => w.n == 0 or k != 50 or [1][k] == 1);");
    assert_eq!(law.status, Status::Fail);
    assert_eq!(law.diag.unwrap().counterexample.unwrap().with, [("k".to_string(), "50".to_string())]);
}

const TRUSTING: &str = "
type Row(no: 1..=99, name: Text = \"\");
state rows: Map[1..=99, Row];
pub rule put(no: 1..=99) = { rows[no] = Row(no); }
@guard(no in rows else NoRow)
pub rule drop(no: 1..=99) = { rows.remove(rows[no].no); }
law keyed(t: Trace[drop]) = t.steps.all(s => s.reply.is(Ok(_)) implies not (s.event.no in s.after.rows));
";

/// The law that is offered traces every rule that writes what it reads: with it in the program the check is green.
#[test]
fn the_missing_law_that_is_offered_is_enough() {
    let red = law(TRUSTING);
    assert_eq!(red.status, Status::Fail);
    let offered = red.diag.unwrap().alternatives.into_iter().find_map(|a| a.edits.into_iter().next()).unwrap();
    assert!(offered.text.contains("Trace[rows]"), "{}", offered.text);
    let green = law(&format!("{TRUSTING}{}", offered.text));
    assert_eq!(green.status, Status::Pass, "{:?}", green.diag);
    // The same law over fewer rules says nothing of where a trace starts.
    let fewer = law(&format!("{TRUSTING}{}", offered.text.replace("Trace[rows]", "Trace[drop]")));
    assert_eq!(fewer.status, Status::Fail);
}

/// What a drawn start lacks: the body of the law that is offered, if one is.
fn offers(src: &str) -> Option<String> {
    let said = law(src).diag.unwrap();
    let edit = said.alternatives.into_iter().find_map(|a| a.edits.into_iter().next())?;
    Some(edit.text.rsplit_once(" =\n  ").unwrap().1.to_string())
}

/// The entries that a state begins with, those that one state names in another, and none that a rule takes away.
#[test]
fn the_entries_that_a_drawn_start_lacks_are_offered() {
    let stock = |first: &str, rules: &str, body: &str| {
        offers(&format!(
            "type Article = Pen | Mug;
            state stock: Map[Article, Int] = {first};
            rule sell(a: Article) = {{ stock[a] = stock[a] - 1; }}
            {rules}
            law keyed(t: Trace[sell]) = t.states.all(w => {body});"
        ))
    };
    let (both, asks) = ("Map(Pen -> 1, Mug -> 2)", "w.stock[Pen] <= 1 or w.stock[Mug] < 9 or true");
    let all = "t.states.all(w => [Pen, Mug].all(k => k in w.stock));";
    assert_eq!(stock(both, "", asks).as_deref(), Some(all));
    assert_eq!(
        stock("Map(Pen -> 1)", "", "w.stock[Pen] <= 1 or true").as_deref(),
        Some("t.states.all(w => Pen in w.stock);")
    );
    // A rule that takes one away leads there, and the law is false of what the program does.
    assert_eq!(stock(both, "rule drop(a: Article) = { stock.remove(a); }", asks), None);
    let rows = "type Row(of: Id[Row]);
        state first: Map[Id[Row], Int];
        state rows: Map[Int, ROW];
        rule add(id: Id[Row]) = { first[id] = 1; }
        @guard(id in first else Nobody)
        rule put(id: Id[Row]) = { rows[1] = NEW; }
        law keyed(t: Trace[put]) = t.states.all(w => w.rows.values.all(r => ASK));";
    for (ty, new, ask, body) in [
        ("Row", "Row(id)", "w.first[r.of] > 0 or true", "w.rows.values.all(v => v.of in w.first)"),
        ("Id[Row]", "id", "w.first[r] > 0 or true", "w.rows.values.all(v => v in w.first)"),
        (
            "List[Id[Row]]",
            "[id]",
            "r.all(x => w.first[x] > 0 or true)",
            "w.rows.values.all(v => v.all(k => k in w.first))",
        ),
        (
            "Option[Id[Row]]",
            "Some(id)",
            "r.is(Some(x)) implies w.first[x] > 0 or true",
            "w.rows.values.all(v => v.is(Some(k)) implies k in w.first)",
        ),
    ] {
        let program = rows.replace("ROW", ty).replace("NEW", new).replace("ASK", ask);
        assert_eq!(offers(&program), Some(format!("t.states.all(w => {body});")), "{ty}");
    }
}

/// Whole numbers in a row are said as a range, and nobody is given a law over a hundred keys that are listed.
#[test]
fn many_entries_are_said_as_a_range() {
    let seats = |first: &str| {
        offers(&format!(
            "state seats: Map[Int, Int] = {first};
            rule sit(n: 1..=5) = {{ seats[n] = 1; }}
            law keyed(t: Trace[sit]) = t.states.all(w => w.seats[1] <= 1 or true);"
        ))
    };
    let first = |step: i32, n: i32| (1..=n).map(|i| format!("{} -> 0", i * step)).collect::<Vec<_>>().join(", ");
    assert_eq!(
        seats(&format!("Map({})", first(1, 20))).as_deref(),
        Some("t.states.all(w => (1..=20).all(k => k in w.seats));")
    );
    assert_eq!(seats(&format!("Map(1 -> 0, {})", first(2, 20))), None);
}

/// Where the law is false as the program begins, nobody asks how one gets there.
#[test]
fn a_drawn_start_that_is_the_first_world_is_told_as_that() {
    let law = law("state n: Int = 0;
        rule up() = { n = n + 1; }
        law keyed(t: Trace[up]) = t.steps.all(s => s.before.n != 0) or t.steps.size == 0;");
    let said = law.diag.unwrap();
    assert!(
        said.message.ends_with("after 1 call from the initial world") || said.message.contains("from a reached"),
        "{said:?}"
    );
    let shown = said.counterexample.unwrap();
    assert_eq!((shown.start.reached, said.alternatives.len()), (Reached::By(Vec::new()), 0));
}

/// Where no drawn world is left the evidence says so, and by which laws; where one is, it counts. No drawn list has more
/// than 40 items.
#[test]
fn a_law_that_was_never_judged_from_a_drawn_world_says_which_laws_left_none() {
    let program = |least: &str| {
        format!(
            "state n: List[Int] = [];
            state m: 0..=9 = 0;
            pub rule up() = {{ n = n + [0]; }}
            pub rule on(k: 0..=9) = {{ m = k; }}
            law is_long(t: Trace[up]) = t.states.all(it.n.size >= {least});
            law always(t: Trace[on]) = t.states.all(it.m >= 0);
            law keyed(t: Trace[up]) = t.steps.all(it.after.n.size == it.before.n.size + 1);"
        )
    };
    let evidence = |or| law(&program(or)).evidence;
    let Evidence::Traces(closed) = evidence("50") else { panic!() };
    assert_eq!((closed.lawful, closed.closed_by()), (0, vec!["m.is_long"]));
    assert_eq!(
        evidence("50").to_string(),
        "sampled(200 traces of up to 6 steps, judged only from reached worlds: no drawn one satisfies `is_long`)"
    );
    let Evidence::Traces(open) = evidence("0") else { panic!() };
    assert_eq!((open.lawful, open.closed_by()), (100, vec![]));
}

/// Every trace of a law with a `@given` starts there, odd ones too, and the evidence says from where.
#[test]
fn every_trace_starts_from_the_given() {
    let of = |given: &str, claim: &str| {
        law(&format!(
            "state n: Int = 0;
            state seen: Set[Int];
            rule up(by: 1..=3) = {{ n = n + by; }}
            rule see(x: Int) = {{ seen.insert(x); }}
            test at_five = {{ up(3); up(2); see(7); }}
            {given}
            law keyed(t: Trace[up]) = {claim};"
        ))
    };
    let held = of("@given(at_five)", "t.states.first.n == 5 and t.states.first.seen == Set(7)");
    assert_eq!(held.status, Status::Pass, "{:?}", held.diag);
    assert_eq!(held.evidence.to_string(), "sampled(200 traces of up to 6 steps from at_five)");
    let written = of("@given(at_five, n ->\n  40)", "t.states.first.n == 40 and t.states.first.seen == Set(7)");
    assert_eq!(written.status, Status::Pass, "{:?}", written.diag);
    assert_eq!(written.evidence.to_string(), "sampled(200 traces of up to 6 steps from at_five, n -> 40)");
    // The same without one is false: it starts at 0, or anywhere.
    assert_eq!(of("", "t.states.first.n == 5").status, Status::Fail);
}

/// What breaks it is told from that world: no missing law is offered, for nobody drew the start, and the test starts there.
#[test]
fn a_law_that_is_false_from_its_given_says_so() {
    let law = law("state n: Int = 0;
        rule up(by: 1..=3) = { n = n + by; }
        test at_five = { up(3); up(2); }
        @given(at_five)
        law keyed(t: Trace[up]) = t.states.all(w => w.n <= 7);");
    let said = law.diag.unwrap();
    assert_eq!((law.status, said.code), (Status::Fail, "F-LAW"));
    assert_eq!(said.message, "law keyed is false after 1 call from at_five");
    assert!(said.alternatives.is_empty() && !said.notes.iter().any(|n| n.contains("missing")), "{said:?}");
    let shown = said.counterexample.unwrap();
    assert_eq!((shown.broke_at, shown.start.reached), (1, Reached::Given));
    assert_eq!(shown.start.world, [("m.n".to_string(), "5".to_string())]);
    let test = shown.test.unwrap();
    assert!(test.starts_with("@given(\n  at_five,\n)\ntest keyed_counterexample = {\n"), "{test}");
}

/// Each trace draws numbers of its own, also from one world; `random.seed(n)` in the `@given` says which they are.
#[test]
fn a_row_of_numbers_that_is_given_is_the_row_of_every_trace() {
    let of = |given: &str| {
        law(&format!(
            "state thrown: List[Int];
            rule throw() = {{ thrown.push(random.int(1..=6)); }}
            test nothing = {{ assert thrown == []; }}
            @given({given})
            law keyed(t: Trace[throw]) = t.states.all(w => w.thrown == [1, 4, 2, 5, 2, 3].take(w.thrown.size));"
        ))
    };
    // The row of seed 7, as `corpus/world-random` has it from a model of its own.
    let held = of("random.seed(7)");
    assert_eq!(held.status, Status::Pass, "{:?}", held.diag);
    let test = |held: CheckResult| held.diag.unwrap().counterexample.unwrap().test.unwrap();
    let drawn = test(of("nothing"));
    assert!(drawn.contains("  random.seed("), "{drawn}");
    let given = test(of("random.seed(8)"));
    assert!(given.starts_with("@given(\n  random.seed(8),\n)") && !given.contains("\n  random.seed(1"), "{given}");
    assert_eq!(given.matches("random.seed(").count(), 1, "{given}");
}

/// Nothing is drawn of a type without a value. The law that asks for one is red for it, and says nothing of the starts of
/// the laws beside it: they are tried, and one that is false is red for that.
#[test]
fn a_law_with_a_parameter_that_has_no_value_is_red_alone() {
    let of = |name: &str| {
        law(&"type Never = Int where self > 3 and self < 2;
            state n: 0..=20 = 0;
            pub rule add(by: 1..=5) = { n = (n + by).min(20); }
            law nobody(t: Trace[add], x: Never) = t.states.all(w => w.n <= x);
            law high(t: Trace[add]) = t.states.all(w => w.n <= 9);
            law bounded(t: Trace[add]) = t.states.all(w => w.n <= 20);"
            .replace(name, "keyed"))
    };
    let code = |c: &CheckResult| c.diag.as_ref().map(|d| d.code);
    assert_eq!(code(&of("nobody")), Some("E-GEN"));
    assert_eq!(code(&of("high")), Some("F-LAW"));
    let held = of("bounded");
    assert_eq!(held.status, Status::Pass, "{:?}", held.diag);
    let Evidence::Traces(traces) = held.evidence else { panic!("{:?}", held.evidence) };
    assert_eq!(traces.judged, 200);
}
