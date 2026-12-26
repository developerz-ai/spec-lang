//! What runs again after an edit, and what does not.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_cache::{Cache, Store, run};
use spec_lang_ident::{Index, Moves};
use spec_lang_ir::{LibFrom, LibPath, load_sources, load_texts, read_project};
use spec_lang_testing::{Check, Config, Status, checks};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const FEW: Config = Config {
    seed: 0,
    runs: 3,
    traces: 2,
    steps: 5,
    prefix: 2,
    reached_only: false,
    verdict_only: false,
    jobs: 1,
    closures_after: Some(12),
    kept: 256 << 20,
    digests: false,
};

/// A directory with nothing in it.
fn fresh(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("narrow-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// The todo program in a cache of its own, where it has run once.
struct Todo {
    dir: PathBuf,
    libs: LibPath,
    store: Store,
}

impl Todo {
    fn new(name: &str) -> Todo {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../pocs/todo-app/src");
        let todo = Todo { libs: LibPath::for_project(&dir), dir, store: Store::On(Cache::at(&fresh(name))) };
        assert_eq!(todo.reruns(&[], FEW), todo.all());
        assert_eq!(todo.reruns(&[], FEW), NONE);
        todo
    }

    /// Every check of the program.
    fn all(&self) -> BTreeSet<String> {
        let texts = read_project(&self.dir).unwrap();
        let p = load_texts(&self.dir, &texts, &self.libs).unwrap_or_else(|e| panic!("{}", e.render()));
        let all: BTreeSet<String> = checks(&p).into_iter().map(|c| c.name(&p)).collect();
        assert!(!all.is_empty(), "a program without a check says nothing here");
        all
    }

    /// The checks that run once `edits` are made: file, text, its replacement.
    fn reruns(&self, edits: &[(&str, &str, &str)], config: Config) -> BTreeSet<String> {
        let mut texts = read_project(&self.dir).unwrap();
        for (file, from, to) in edits {
            let text = texts.get_mut(Path::new(file)).unwrap();
            assert!(text.contains(from), "{file} has no {from:?}");
            *text = text.replace(from, to);
        }
        let p = load_texts(&self.dir, &texts, &self.libs).unwrap_or_else(|e| panic!("{}", e.render()));
        let p = spec_lang_check::check(p).unwrap();
        let index = Index::of(&p.prog, &Moves::default());
        let one = |c: Check| run(&p, &index, &[c], config, &self.store).cost.ran == 1;
        checks(&p.prog).into_iter().filter(|c| one(*c)).map(|c| c.name(&p.prog)).collect()
    }
}

const NONE: BTreeSet<String> = BTreeSet::new();
const BOARD: &str = "todo/board.slg";

fn named(names: &BTreeSet<String>) -> Vec<&str> {
    names.iter().map(String::as_str).collect()
}

#[test]
fn what_says_the_same_runs_nothing() {
    let todo = Todo::new("same");
    assert_eq!(todo.reruns(&[(BOARD, "  let no = next_no;", "  // The next one.\n  let no   = next_no;")], FEW), NONE);
    assert_eq!(
        todo.reruns(
            &[(BOARD, "let shown", "let seen"), (BOARD, "shown.", "seen."), (BOARD, "in shown", "in seen")],
            FEW
        ),
        NONE
    );
    assert_eq!(todo.reruns(&[(BOARD, "a count at a glance", "how many there are")], FEW), NONE);
}

#[test]
fn an_edit_runs_what_reaches_it() {
    let todo = Todo::new("edit");
    let laws = |all: &BTreeSet<String>| all.iter().filter(|c| c.starts_with("todo.laws.")).count();
    // A start world is built by calls of any rule beside the traced ones, so every law reads `stats`.
    let stats = todo.reruns(&[(BOARD, "{open} open,", "{open} open and")], FEW);
    let tests: Vec<&str> = named(&stats).into_iter().filter(|c| !c.starts_with("todo.laws.")).collect();
    assert_eq!(tests, ["todo.tests.scenarios.clear_removes_only_done", "todo.tests.scenarios.empty_board_says_so"]);
    assert_eq!(laws(&stats), 7);
    // A row is a check of its declaration, and nothing to anybody else.
    let row = todo.reruns(&[("todo/render.slg", "Set() -> \"\"", "Set() -> \"\", Set(\"a\") -> \" #a\"")], FEW);
    assert_eq!(
        named(&row),
        ["todo.render.tag_text case[0]", "todo.render.tag_text case[1]", "todo.render.tag_text case[2]"]
    );
    // A test is read by those that start from it.
    let given = todo.reruns(&[(BOARD, "title: \"plain\"", "title: \"simple\"")], FEW);
    assert_eq!((given.len(), laws(&given)), (7, 0), "{given:?}");
}

#[test]
fn a_new_declaration_runs_what_draws_on_its_kind() {
    let todo = Todo::new("new");
    let add = |text: &str| todo.reruns(&[(BOARD, "state next_no", &format!("{text}\nstate next_no"))], FEW);
    assert_eq!(add("fn unused(n: Int) -> Int = n;"), NONE);
    assert_eq!(named(&add("test one = { assert 1 + 1 == 2; }")), ["todo.board.one"]);
    // Every law draws a world of every state, and holds it against the laws that say what every world is: one of these
    // traces the only rule that writes what it reads. This one lets in what was let in without it.
    let positive = "law positive(t: Trace[add]) = t.states.all(w => w.next_no > 0);";
    assert_eq!(named(&add(positive)), ["todo.board.positive"]);
    // And this one does not.
    let laws = add(&positive.replace("> 0", "> 1"));
    assert_eq!((laws.len(), laws.iter().filter(|c| c.starts_with("todo.laws.")).count()), (8, 7), "{laws:?}");
    assert_eq!(add("state more: Int = 0;").len(), 7);
}

/// A world is drawn state by state from one stream: what a state that only the narrowing law reads is made of says which
/// worlds there are, also where as many are let in as before.
#[test]
fn a_state_that_only_the_narrowing_law_reads_is_part_of_the_starts() {
    const MANY: Config = Config { traces: 40, digests: true, ..FEW };
    let checked = |most: &str, first: &str, small: &str| {
        let text = format!(
            "state m: 0..={most} = {first};
state n: 0..=99 = 0;
rule up() = {{ if n < 50 {{ n = n + 1; }} }}
law small(t: Trace[up]) = t.states.all(w => {small});
law grows(t: Trace[up]) = t.steps.all(it.after.n >= it.before.n);
law stays(t: Trace[up]) = t.steps.all(it.before.n >= 50 implies it.after.n == it.before.n);
"
        );
        let p = load_sources(vec![("m".into(), "m.slg".into(), text)]).unwrap_or_else(|e| panic!("{}", e.render()));
        spec_lang_check::check(p).unwrap_or_else(|e| panic!("{:?}", e.errors))
    };
    let store = Store::On(Cache::at(&fresh("starts-of-another")));
    // The law always lets the first world in, so how many were drawn tells the programs apart nowhere.
    let edits = [
        ("9", "0", "w.m + w.n <= 108"),
        ("900", "0", "w.m + w.n <= 999"),
        ("900", "7", "w.m + w.n <= 999"),
        ("900", "7", "w.m + w.n <= 1000"),
        ("900", "7", "w.n + 1 <= 100"),
        ("3", "1", "w.n + 1 <= 100"),
    ];
    for (most, first, small) in edits {
        let p = checked(most, first, small);
        let index = Index::of(&p.prog, &Moves::default());
        let all = checks(&p.prog);
        let (kept, anew) = (run(&p, &index, &all, MANY, &store), run(&p, &index, &all, MANY, &Store::Off));
        for (kept, anew) in kept.report.checks.iter().zip(&anew.report.checks) {
            assert_eq!(
                (kept.status, kept.digest, &kept.evidence),
                (anew.status, anew.digest, &anew.evidence),
                "0..={most} = {first}, {small}"
            );
        }
    }
}

/// How many checks of `text` run with what `store` holds. They end as they do without it.
fn ran(store: &Store, text: String) -> u32 {
    const MANY: Config = Config { traces: 40, digests: true, ..FEW };
    let p = load_sources(vec![("m".into(), "m.slg".into(), text.clone())]).unwrap_or_else(|e| panic!("{}", e.render()));
    let p = spec_lang_check::check(p).unwrap_or_else(|e| panic!("{:?}", e.errors));
    let index = Index::of(&p.prog, &Moves::default());
    let all = checks(&p.prog);
    let (kept, anew) = (run(&p, &index, &all, MANY, store), run(&p, &index, &all, MANY, &Store::Off));
    for (kept, anew) in kept.report.checks.iter().zip(&anew.report.checks) {
        assert_eq!(
            (kept.status, kept.digest, kept.took, &kept.evidence),
            (anew.status, anew.digest, anew.took, &anew.evidence),
            "{text}"
        );
    }
    kept.cost.ran
}

/// A law over single states says where the traces of the others start. What they take from it is the worlds it lets in,
/// not its words: an edit that lets the same ones in runs that law alone.
#[test]
fn a_law_that_lets_the_same_worlds_in_runs_no_other() {
    let store = Store::On(Cache::at(&fresh("starts")));
    let ran = |small: &str, rule: &str| {
        let text = format!(
            "state n: 0..=99 = 0;
rule up() = {{ if n < {rule} {{ n = n + 1; }} }}
law small(t: Trace[up]) = t.states.all(w => {small});
law grows(t: Trace[up]) = t.steps.all(it.after.n >= it.before.n);
law stays(t: Trace[up]) = t.steps.all(it.before.n >= 50 implies it.after.n == it.before.n);
"
        );
        ran(&store, text)
    };
    assert_eq!([ran("w.n <= 50", "50"), ran("w.n <= 50", "50")], [3, 0]);
    assert_eq!([ran("w.n < 51", "50"), ran("50 >= w.n", "50")], [1, 1]);
    // Other worlds are let in, and then those of the start again.
    assert_eq!([ran("w.n <= 70", "50"), ran("not (w.n > 50)", "50")], [3, 1]);
    // What the laws trace is another rule: the worlds are the same, and nothing is known.
    assert_eq!(ran("w.n <= 50", "(40 + 10)"), 3);
}

/// A law goes on where every call of a rule was refused, and those traces have starts of their own: how many there were is
/// known after an edit, and that under other starts there are fewer.
#[test]
fn a_law_that_went_on_runs_for_no_other_either() {
    let store = Store::On(Cache::at(&fresh("went-on")));
    let ran = |small: &str| {
        let text = format!(
            "state n: 0..=99 = 0;
rule up() = {{ if n < 50 {{ n = n + 1; }} }}
@guard(n > 50 else Early)
rule late() = {{ n = 0; }}
law small(t: Trace[up | late]) = t.states.all(w => {small});
law grows(t: Trace[up | late]) = t.steps.all(it.after.n >= it.before.n or it.after.n == 0);
"
        );
        ran(&store, text)
    };
    assert_eq!([ran("w.n <= 50"), ran("w.n <= 50")], [2, 0]);
    assert_eq!([ran("w.n < 51"), ran("50 >= w.n")], [1, 1]);
    // `late` is accepted in a world of these, so the law does not go on; then it does again.
    assert_eq!([ran("w.n <= 70"), ran("w.n < 71")], [2, 1]);
    assert_eq!([ran("not (w.n > 50)"), ran("w.n <= 50 and w.n >= 0")], [2, 1]);
}

/// A setting counts where it is used. A seed is used everywhere: the order in which events arrive comes from it, and
/// the ids a test draws.
#[test]
fn another_setting_runs_what_goes_by_it() {
    let todo = Todo::new("seed");
    assert_eq!(todo.reruns(&[], Config { seed: 1, ..FEW }), todo.all());
    assert_eq!(
        named(&todo.reruns(&[], Config { runs: 4, ..FEW })),
        ["todo.tests.scenarios.unknown_numbers_are_refused"]
    );
    assert_eq!(todo.reruns(&[], Config { steps: 6, ..FEW }).len(), 7);
    assert_eq!(todo.reruns(&[], Config { jobs: 3, ..FEW }), NONE);
}

/// A law over values goes by what a property goes by, and reads no world.
#[test]
fn a_law_over_values_runs_as_a_property_does() {
    let store = Store::On(Cache::at(&fresh("values")));
    let ran = |more: &str, config: Config| {
        let text = format!("fn twice(n: Int) -> Int = n + n;{more}law doubled(n: Int) = twice(n) == 2 * n;");
        let p = load_sources(vec![("m".into(), "m.slg".into(), text)]).unwrap_or_else(|e| panic!("{}", e.render()));
        let p = spec_lang_check::check(p).unwrap();
        run(&p, &Index::of(&p.prog, &Moves::default()), &checks(&p.prog), config, &store).cost.ran
    };
    assert_eq!([ran("", FEW), ran("", FEW)], [1, 0]);
    assert_eq!(ran("", Config { traces: 9, steps: 9, ..FEW }), 0);
    assert_eq!(ran("", Config { runs: 9, ..FEW }), 1);
    assert_eq!(ran("state level: Int = 0; rule fill() = { level = 1; }", FEW), 0);
}

/// A declaration that got another name says the same, but a program can print the name.
#[test]
fn a_renamed_type_is_printed_by_its_new_name() {
    let store = Store::On(Cache::at(&fresh("renamed")));
    let ran = |name: &str| {
        let text = format!("type {name}(n: Int);\ntest printed = {{ assert \"{{{name}(1)}}\" == \"Old(1)\"; }}");
        let p = load_sources(vec![("m".into(), "m.slg".into(), text)]).unwrap_or_else(|e| panic!("{}", e.render()));
        let p = spec_lang_check::check(p).unwrap();
        let mut moves = Moves::default();
        moves.moved("m.Old", &format!("m.{name}"));
        let tested = run(&p, &Index::of(&p.prog, &moves), &checks(&p.prog), FEW, &store);
        (tested.cost.ran, tested.report.checks[0].status)
    };
    assert_eq!([ran("Old"), ran("Old"), ran("New")], [(1, Status::Pass), (0, Status::Pass), (1, Status::Fail)]);
}

/// The libraries are read from memory here: one that changed is another one under the same name.
#[test]
fn another_library_runs_everything() {
    let mut todo = Todo::new("library");
    let Some(LibFrom::Dir(cli)) = todo.libs.find("cli") else { panic!("it is beside the program") };
    let pretend = cli.join("pretend.slg");
    let text = std::fs::read_to_string(&pretend).unwrap();
    todo.libs.files.insert(pretend, format!("{text}\n// Another one."));
    assert_eq!(todo.reruns(&[], FEW), todo.all());
}

/// Runs the only check of a program: how it ends, and whether it was run.
fn only(text: &str, store: &Store) -> (Status, bool) {
    let p = load_sources(vec![("m".into(), "m.slg".into(), text.into())]).unwrap_or_else(|e| panic!("{}", e.render()));
    let p = spec_lang_check::check(p).unwrap_or_else(|e| panic!("{:?}", e.errors));
    let index = Index::of(&p.prog, &Moves::default());
    let tested = run(&p, &index, &checks(&p.prog), FEW, store);
    (tested.report.checks[0].status, tested.cost.ran == 1)
}

/// The pretend that answers for a handler is named by nobody: neither by the rule that sends, nor by the test that
/// calls the rule.
#[test]
fn a_pretend_of_the_program_is_read_by_every_check() {
    let store = Store::On(Cache::at(&fresh("pretend")));
    let ran = |each: &str| {
        let text = format!(
            "handler mail {{ rule send(to: Text); test count -> Int; }}
handler Kept(sent: mut List[Int] = []) = {{ mail.send(to) -> sent.push({each}); mail.count -> sent.sum(); }}
rule greet() = {{ mail.send(\"ana\"); }}
test greets = {{ greet(); assert mail.count == 1; }}
"
        );
        only(&text, &store)
    };
    assert_eq!(ran("1"), (Status::Pass, true));
    assert_eq!(ran("1"), (Status::Pass, false));
    assert_eq!(ran("2"), (Status::Fail, true));
}

/// What listens to an event is named by nobody either, and hears it in the order it is written in.
#[test]
fn what_listens_is_read_by_every_check_and_so_is_its_order() {
    let store = Store::On(Cache::at(&fresh("listens")));
    let ran = |listeners: &str| {
        let text = format!(
            "event rung();
state heard: Set[Int] = Set();
{listeners}
rule ring() = {{ rung.emit(); }}
test rings = {{ ring(); assert heard == Set(1, 2); }}
"
        );
        only(&text, &store)
    };
    let [one, two, three] = [1, 2, 3].map(|n| format!("@on(rung)\nrule hears{n}() = {{ heard.insert({n}); }}\n"));
    assert_eq!(ran(&format!("{one}{two}")), (Status::Pass, true));
    assert_eq!(ran(&format!("{one}{two}")), (Status::Pass, false));
    assert_eq!(ran(&format!("{two}{one}")), (Status::Pass, true));
    assert_eq!(ran(&format!("{one}{two}{three}")), (Status::Fail, true));
    assert_eq!(ran(&one), (Status::Fail, true));
}

/// Time moves the records of a state that no check names, and breaks what is claimed of them.
#[test]
fn what_time_moves_is_read_by_every_check() {
    let store = Store::On(Cache::at(&fresh("moves")));
    let ran = |more: &str| {
        let text = format!(
            "type Status = Open | Lapsed;
type Offer(status: Status = Open);
@edge(Open -> Lapsed, after: 5s)
flow Life(at: Offer.status);
state offers: Map[Int, Offer] = Map(1 -> Offer());
{more}
test lapses = {{ clock.advance(5s); offers[1].status -> Lapsed; }}
"
        );
        only(&text, &store)
    };
    assert_eq!(ran(""), (Status::Pass, true));
    assert_eq!(ran("state seen: Set[Int];"), (Status::Pass, false), "time moves nothing of it");
    let open = "state kept: Map[Int, Offer where self.status == Open] = Map(1 -> Offer());";
    assert_eq!(ran(open), (Status::Fail, true));
}

/// A draw leans on the numbers, the texts and the constants a check is written with, wherever they are: an edit of one
/// draws other values, so what passed says nothing any more.
#[test]
fn what_a_draw_leans_on_runs_again() {
    const PROGRAM: &str = "
        type Slot = Int where self != blocked and self > -1000;
        const blocked: Int = 77;
        const spare: Slot = 5;
        state seats: Map[Slot, Int];
        fn enough(n: Int) -> Bool = n < 40;
        fn few() -> Int = 3;
        @guard(enough(n) else TooMany)
        rule sit(at: Slot, n: 0..=99) = { seats[at] = n; }
        law seated(t: Trace[sit]) = t.states.all(w => w.seats.values.all(it < 40));
        fn same(a: Int, b: Int) -> Bool = a == b;
        test any_slot(s: Slot) = { assert same(s, b: s); }
        test one_more(n: Int) = { assert same(n, b: n) and same(spare, b: spare); }
    ";
    let store = Store::On(Cache::at(&fresh("draws")));
    let ran = |edit: Option<(&str, &str)>| {
        let text = edit.map_or(PROGRAM.to_string(), |(from, to)| {
            assert!(PROGRAM.contains(from), "{from:?}");
            PROGRAM.replace(from, to)
        });
        let p = load_sources(vec![("m".into(), "m.slg".into(), text)]).unwrap_or_else(|e| panic!("{}", e.render()));
        let p = spec_lang_check::check(p).unwrap();
        let index = Index::of(&p.prog, &Moves::default());
        let one = |c: &Check| run(&p, &index, &[*c], FEW, &store).cost.ran == 1;
        checks(&p.prog).into_iter().filter(one).map(|c| c.name(&p.prog)).collect::<BTreeSet<_>>()
    };
    assert_eq!(named(&ran(None)), ["m.any_slot", "m.one_more", "m.seated"]);
    assert_eq!(ran(None), NONE);
    // In a `fn` that only the guard of a traced rule calls.
    assert_eq!(named(&ran(Some(("n < 40;", "n < 39;")))), ["m.seated"]);
    // In a constant that only the claim of a type names; the state is of that type, and the law names only `w.seats`.
    assert_eq!(named(&ran(Some(("blocked: Int = 77", "blocked: Int = 78")))), ["m.any_slot", "m.one_more", "m.seated"]);
    // In a constant that one test names.
    assert_eq!(named(&ran(Some(("spare: Slot = 5", "spare: Slot = 6")))), ["m.one_more"]);
    // In a `fn` that no check reaches.
    assert_eq!(ran(Some(("few() -> Int = 3", "few() -> Int = 4"))), NONE);
}
