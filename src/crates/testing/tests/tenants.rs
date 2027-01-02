//! What the check of `@tenant` lets through tells nobody of a row that is not theirs. Programs are drawn at random; each
//! that passes is run by one caller in two worlds that differ only in the rows of others, and has to reply the same, or
//! fail in both, and to leave the same in the caller's rows and in a place that is nobody's. A contract or a claim that is
//! broken ends a run for good, and with it the test: what runs has a failure in its place.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_ir::{Program, load_sources};
use spec_lang_syntax::{FileId, parse_file};
use spec_lang_testing::{Config, Status, run_all};
use spec_lang_types::{Checked, Typed, infer_and_settle, tenants};
use spec_lang_world::Rng;

const PROGRAMS: u64 = 250;

const WORLD: &str = "
type No = 1..=5;
type Small = 0..=3;
type Who = 1..=2;
type Owner = 1..=13;

@tenant(owner)
type Task(id: Int, owner: Int, n: Int, up: Int, done: Bool);
type Row(no: No, whose: Owner, n: 0..=3, up: No, done: Bool);

state tasks: Map[Int, Task];
state plain: Int = 0;

rule fill(rows: List[Row]) = {
  tasks = Map();
  plain = 0;
  for r in rows { tasks[r.no] = Task(r.no, owner: OWNER, n: r.n, up: r.up, done: r.done); }
}

fn owns(who: Int, id: Int) -> Bool = tasks[id].owner == who;
fn those_of(who: Int) -> List[Task] = tasks.values.filter(it.owner == who);
fn open() -> List[Task] = tasks.values.filter(not it.done);
fn n_of(id: Int) -> Int = tasks[id].n;
fn n_for(who: Int, t: Task) -> Int = if t.owner == who then t.n else 0;
fn plus(a: Int, t: Task) -> Int = a + t.n;
fn pick(a: Task, b: Task, first: Bool) -> Task = if first then a else b;
fn made(id: Int, who: Int, n: Int) -> Task = Task(id, owner: who, n: n, up: 1, done: false);
rule mark(id: Int) = { tasks[id].done = true; }
rule put(id: Int, n: Int) = { tasks[id].n = n; }
rule add_to(place: mut Int, n: Int) = { place = place + n; }
fn small(n: Small) -> Int = 1;

test isolated(n: Who, id: No, mine: List[Row], some: List[Row], more: List[Row]) = {
  let by = CALLER;
  let hers = mine.map(r => r.with(whose: OWN));
  fill(some.map(r => r.with(whose: if IS_OWN then 3 else r.whose)) + hers);
  let one = match try_call(ask(by, id: id)) { Ok(v) => [v]; Err(_) => []; }
  let left = (tasks.values.filter(it.owner == by), plain);
  fill(more.map(r => r.with(whose: if IS_OWN then 3 else r.whose)) + hers);
  let two = match try_call(ask(by, id: id)) { Ok(v) => [v]; Err(_) => []; }
  assert one == two;
  assert left == (tasks.values.filter(it.owner == by), plain);
}
";

/// Whose rows a caller may have.
#[derive(Clone, Copy, PartialEq)]
enum Theirs {
    /// Those that they own.
    Own,
    /// Those of an owner or two, which a `fn` says: of the second caller theirs are not among them.
    Seats,
    /// Those of their organisation, which a row of another state says.
    Org,
}

impl Theirs {
    fn world(self) -> String {
        let (caller, own, is_own, owner) = match self {
            Theirs::Own => ("n", "by", "r.whose == by", "r.whose"),
            Theirs::Seats => ("n", "if r.done or by == 2 then by + 10 else by", "r.whose in seats_of(by)", "r.whose"),
            Theirs::Org => ("n * 1s", "n", "people[by].org == \"{r.whose}\"", "\"{r.whose}\""),
        };
        let world =
            WORLD.replace("CALLER", caller).replace("IS_OWN", is_own).replace("OWNER", owner).replace("OWN", own);
        let world = self.said(&world);
        match self {
            Theirs::Own => world,
            Theirs::Seats => {
                let of = "fn seats_of(who: Int) -> Set[Int] = if who == 2 then Set(12) else Set(who, who + 10);\n\n@tenant(owner, of: seats_of)";
                world.replace("@tenant(owner)", of)
            }
            Theirs::Org => {
                // What says who calls, what an organisation is called and the key of a task are of three types.
                let people = "type Person(org: Text);\nstate people: Map[Time, Person] = Map(1s -> Person(\"1\"), 2s -> Person(\"2\"));";
                let world = world.replace("type Task(id: Int, owner: Int,", "type Task(id: Int, owner: Text,");
                format!("{}\n{people}\n", world.replace("owner: who,", "owner: people[who].org,"))
            }
        }
    }

    /// The rule `text` for this one: who is in no organisation is refused at once.
    fn asked(self, text: &str) -> String {
        let first = if self == Theirs::Org { "@guard(by in people else Nobody)\n" } else { "" };
        format!("{first}{}", self.said(text))
    }

    /// `text`, which asks of a task whether `by` or `who` owns it, for this one.
    fn said(self, text: &str) -> String {
        let of = |who: &str| match self {
            Theirs::Own => format!(".owner == {who}"),
            Theirs::Seats => format!(".owner in seats_of({who})"),
            Theirs::Org => format!(".owner == people[{who}].org"),
        };
        let text = text.replace(".owner == who", &of("who")).replace(".owner == by", &of("by"));
        if self != Theirs::Org {
            return text;
        }
        let text = text.replace(".owner != by", ".owner != people[by].org");
        text.replace("by: Int", "by: Time").replace("who: Int", "who: Time")
    }
}

/// The declarations of `text` in another order.
fn mixed(text: &str, rng: &mut Rng) -> String {
    let file = parse_file(FileId(0), text).unwrap();
    let mut decls: Vec<&str> = file.decls.iter().map(|d| &text[d.span.lo as usize..d.span.hi as usize]).collect();
    for i in (1..decls.len()).rev() {
        decls.swap(i, usize::try_from(rng.below(i as u64 + 1)).unwrap());
    }
    decls.join("\n")
}

/// The same, where what stops a run fails.
fn failing(world: &str) -> String {
    let small = "fn small(n: Int) -> Int = if 0 <= n <= 3 then 1 else fail Broken;";
    let run = world.replace("fn small(n: Small) -> Int = 1;", small);
    assert!(run.contains(small));
    run
}

/// A rule `ask(by, id)`: as it is checked, and as it runs.
struct Rule {
    checked: String,
    run: String,
}

/// Draws the text of a [`Rule`].
struct Draw {
    rng: Rng,
    names: u32,
    has_seats: bool,
    /// The names that stand for a row here, for a number, and for the key of one.
    rows: Vec<String>,
    numbers: Vec<String>,
    keys: Vec<String>,
}

impl Draw {
    fn one(&mut self, of: &[&str]) -> String {
        (*self.rng.pick(of).unwrap()).to_string()
    }

    fn either(&mut self) -> bool {
        self.rng.chance(1, 2)
    }

    fn name(&mut self) -> String {
        self.names += 1;
        format!("x{}", self.names)
    }

    fn key(&mut self) -> String {
        match self.rng.below(8) {
            0 => self.one(&["1", "2", "4"]),
            1 if !self.rows.is_empty() => format!("{}.up", self.rng.pick(&self.rows).unwrap()),
            2 if !self.rows.is_empty() => format!("{}.id", self.rng.pick(&self.rows).unwrap()),
            3 | 4 if !self.keys.is_empty() => self.rng.pick(&self.keys).unwrap().clone(),
            _ => "id".into(),
        }
    }

    /// With `f` over a new name for one row.
    fn over(&mut self, f: impl FnOnce(&mut Self, &str) -> String) -> (String, String) {
        let name = self.name();
        self.rows.push(name.clone());
        let text = f(self, &name);
        self.rows.retain(|x| *x != name);
        (name, text)
    }

    fn asks(&mut self, deep: u32) -> String {
        let (x, p) = self.over(|d, x| d.of_a_row(x, deep));
        format!("{x} => {p}")
    }

    fn rows(&mut self, deep: u32) -> String {
        if deep == 0 {
            return self.one(&["tasks.values", "tasks.values", "those_of(by)", "open()"]);
        }
        let rows = self.rows(deep - 1);
        match self.rng.below(8) {
            0..=4 => format!("{rows}.filter({})", self.asks(deep)),
            5 => format!("{rows}.sort(it.n)"),
            6 => format!("{rows}.{}", self.one(&["take(2)", "drop(1)", "reversed()", "distinct()"])),
            _ => rows,
        }
    }

    /// A row.
    fn row(&mut self, deep: u32) -> String {
        let more = deep.saturating_sub(1);
        match self.rng.below(if deep == 0 { 4 } else { 8 }) {
            0 | 1 if !self.rows.is_empty() => self.rng.pick(&self.rows).unwrap().clone(),
            0..=2 => format!("tasks[{}]", self.key()),
            3 => format!("made({}, who: by, n: {})", self.key(), self.number(0)),
            4 => format!("pick({}, b: {}, first: {})", self.row(more), self.row(more), self.condition(more)),
            5 => format!("{}.with(n: {})", self.row(more), self.number(more)),
            6 => format!("(tasks.get({}) else {})", self.key(), self.row(more)),
            _ => format!("({}.find({}) else {})", self.rows(more), self.asks(more), self.row(more)),
        }
    }

    /// Whether the row in `x` is of `by` themselves, who may be among those whose rows they may have or not.
    fn own(&mut self, x: &str) -> String {
        match self.rng.below(4) {
            0 => format!("{x}.owner == (by)"),
            1 => format!("({x}.owner == (by) and by in seats_of(by))"),
            _ => format!("(by in seats_of(by) and {x}.owner == (by))"),
        }
    }

    /// Something asked of the row in `x`.
    fn of_a_row(&mut self, x: &str, deep: u32) -> String {
        let more = deep.saturating_sub(1);
        match self.rng.below(if deep == 0 { 6 } else { 15 }) {
            0..=2 if self.has_seats && self.either() => self.own(x),
            0..=2 => format!("{x}.owner == by"),
            3 => format!("{x}.done"),
            4 => format!("{x}.n > 1"),
            13 => format!("3 mod {x}.n == 0"),
            5 => format!("{x}.owner != by"),
            6..=9 => {
                let op = self.one(&["and", "and", "and", "or", "implies"]);
                format!("({} {op} {})", self.of_a_row(x, more), self.of_a_row(x, more))
            }
            10 => format!("not ({})", self.of_a_row(x, more)),
            11 => format!("{x}.up in tasks"),
            12 => format!("{x}.up == {}", self.key()),
            _ => self.condition(more),
        }
    }

    fn condition(&mut self, deep: u32) -> String {
        let more = deep.saturating_sub(1);
        match self.rng.below(if deep == 0 { 5 } else { 14 }) {
            0 | 1 if self.has_seats && self.either() => {
                let key = self.key();
                self.own(&format!("tasks[{key}]"))
            }
            0 | 1 => format!("tasks[{}].owner == by", self.key()),
            2 => format!("owns(by, id: {})", self.key()),
            3 => format!("{} in tasks", self.key()),
            4 if self.either() => format!("{} > 1", self.number(more)),
            4 => format!("0 < {} < {}", self.number(0), self.number(more)),
            5 => format!("{}.any({})", self.rows(more), self.asks(more)),
            6 => format!("{}.all({})", self.rows(more), self.asks(more)),
            7 | 8 => format!("({} and {})", self.condition(more), self.condition(more)),
            9 => format!("({} or {})", self.condition(more), self.condition(more)),
            10 => format!("not ({})", self.condition(more)),
            11 => {
                let of = self.maybe(more);
                let (x, p) = self.over(|d, x| d.of_a_row(x, more));
                format!("({of}.is(Some({x})) and {p})")
            }
            _ => {
                let key = self.key();
                format!("({key} in tasks and tasks[{key}].owner == by)")
            }
        }
    }

    /// A row, or none.
    fn maybe(&mut self, deep: u32) -> String {
        if self.either() {
            return format!("tasks.get({})", self.key());
        }
        format!("{}.find({})", self.rows(deep), self.asks(deep))
    }

    fn number(&mut self, deep: u32) -> String {
        let more = deep.saturating_sub(1);
        match self.rng.below(if deep == 0 { 5 } else { 18 }) {
            0 => self.one(&["0", "1", "id", "plain"]),
            17 => format!("small({})", self.number(more)),
            1 if !self.rows.is_empty() => format!("{}.n", self.rng.pick(&self.rows).unwrap()),
            2 if !self.numbers.is_empty() => self.rng.pick(&self.numbers).unwrap().clone(),
            1..=4 => format!("tasks[{}].n", self.key()),
            5 => format!("{}.size", self.rows(more)),
            6 => format!("{}.sum(it.n)", self.rows(more)),
            7 => format!("{}.fold(0, (a, x) => plus(a, t: x))", self.rows(more)),
            8 => format!("(tasks[{}].n else 7)", self.key()),
            9 => format!("({}.first.n else 7)", self.rows(more)),
            10 | 11 => {
                format!("(if {} then {} else {})", self.condition(more), self.number(more), self.number(more))
            }
            12 => format!("({} + {})", self.number(more), self.number(more)),
            13 => format!("n_of({})", self.key()),
            14 => format!("n_for(by, t: {})", self.row(more)),
            15 => format!("{}.n", self.row(more)),
            _ => format!("({} mod {})", self.number(more), self.number(more)),
        }
    }

    fn block(&mut self, deep: u32) -> String {
        let (rows, numbers) = (self.rows.len(), self.numbers.len());
        let out: Vec<String> = (0..=self.rng.below(3)).map(|_| self.statement(deep)).collect();
        self.numbers.truncate(numbers);
        self.rows.truncate(rows);
        out.join("\n  ")
    }

    fn statement(&mut self, deep: u32) -> String {
        let more = deep.saturating_sub(1);
        match self.rng.below(if deep == 0 { 10 } else { 22 }) {
            0 => {
                let (name, value) = (self.name(), self.number(more));
                self.numbers.push(name.clone());
                format!("let {name} = {value};")
            }
            1 | 2 => format!("sum = sum + {};", self.number(more)),
            3 => format!("tasks[{}].n = {};", self.key(), self.number(more)),
            4 => format!("mark({});", self.key()),
            5 => format!("put({}, n: {});", self.key(), self.number(more)),
            6 => format!("plain = {};", self.number(0)),
            7 => format!("seen = {};", self.row(more)),
            8 => {
                let place = if self.either() { "sum".into() } else { format!("tasks[{}].n", self.key()) };
                format!("add_to(mut {place}, n: {});", self.number(more))
            }
            9 => format!("tasks[{}] = {};", self.key(), self.row(more)),
            10 => format!("tasks.remove({});", self.key()),
            11 | 12 => {
                let (name, value) = (self.name(), self.row(more));
                self.rows.push(name.clone());
                format!("let {name} = {value};")
            }
            13 | 14 => {
                let rows = self.rows(more);
                let (x, body) = self.over(|d, x| format!("if {} {{ {} }}", d.of_a_row(x, more), d.block(more)));
                format!("for {x} in {rows} {{ {body} }}")
            }
            15 => {
                let key = self.name();
                let asks = if self.either() { ".filter(tasks[it].owner == by)" } else { "" };
                self.keys.push(key.clone());
                let body = self.block(more);
                self.keys.pop();
                format!("for {key} in tasks.keys{asks} {{ {body} }}")
            }
            16 | 17 => format!("if {} {{ {} }}", self.condition(more), self.block(more)),
            18 => {
                let (none, of) = (self.number(more), self.maybe(more));
                let (x, some) = self
                    .over(|d, x| format!("if {} then {} else {}", d.of_a_row(x, more), d.number(more), d.number(more)));
                let name = self.name();
                self.numbers.push(name.clone());
                format!("let {name} = match {of} {{ Some({x}) => {some}; none => {none}; }}")
            }
            20 | 21 => {
                let (first, asks, then) = (self.block(more), self.condition(more), self.block(more));
                let (early, late) = (self.number(0), self.number(0));
                let name = self.name();
                self.numbers.push(name.clone());
                format!("let {name} = {{ {first} if {asks} {{ {then} return {early}; }} return {late}; }}")
            }
            _ => {
                let leaves =
                    if self.either() { "fail Never;".into() } else { format!("return {};", self.number(more)) };
                format!("if {} {{ {leaves} }}", self.condition(more))
            }
        }
    }

    /// With a `@post` or without. What runs is `inner` and then the condition, for a run that a broken one stops has no reply.
    fn rule(&mut self) -> Rule {
        let (has_post, old, new) = (self.rng.chance(1, 3), self.number(1), self.condition(1));
        let checked = self.body();
        if !has_post {
            return Rule { run: checked.clone(), checked };
        }
        let holds = |old: &str| format!("({old} != 2 or result > 0) and ({new} or result != 1)");
        let post = format!("@post({})\n", holds(&format!("old({old})")));
        let inner = checked.replace("rule ask(", "rule inner(");
        let run = format!(
            "{inner}\nrule ask(by: Int, id: Int) -> Int = {{\n  let before = {old};\n  let result = inner(by, id: id);\n  if not ({}) {{ fail Broken; }}\n  return result;\n}}",
            holds("before")
        );
        Rule { checked: format!("{post}{checked}"), run }
    }

    fn body(&mut self) -> String {
        let access = match self.rng.below(4) {
            0 if self.has_seats => format!("@access({})\n", self.own("tasks[id]")),
            0 | 1 => "@access(tasks[id].owner == by)\n".into(),
            2 => format!("@access({})\n", self.condition(2)),
            _ => String::new(),
        };
        if self.rng.chance(1, 3) {
            return format!("{access}rule ask(by: Int, id: Int) -> Int = {};", self.number(3));
        }
        self.rows.push("seen".into());
        let (body, gives) = (self.block(3), self.number(1));
        let begins = "var sum = 0;\n  var seen = made(0, who: by, n: 0);";
        format!("{access}rule ask(by: Int, id: Int) -> Int = {{\n  {begins}\n  {body}\n  return {gives};\n}}")
    }
}

/// The program `text`, typed.
fn typed(text: String) -> (Program, Typed) {
    let sources = vec![("m".into(), "m.slg".into(), text.clone())];
    let mut p = load_sources(sources).unwrap_or_else(|e| panic!("{text}\n{}", e.render()));
    let (typed, errors) = infer_and_settle(&mut p);
    assert!(errors.is_empty(), "{text}\n{errors:?}");
    (p, typed)
}

/// Whether the check lets the program through.
fn passes(text: String) -> bool {
    let (p, known) = typed(text);
    tenants(&p, &known).is_empty()
}

/// Whether the check lets the program with this rule through in the order it is drawn in and in another, and what the runs
/// found it to tell of others.
fn judged(world: &str, rule: &Rule, rng: &mut Rng) -> ([bool; 2], Option<String>) {
    let checked = format!("{world}\n{}\n", rule.checked);
    let passes = [passes(mixed(&checked, rng)), passes(checked)];
    let passes_once = passes.contains(&true);
    let (p, known) = typed(format!("{}\n{}\n", failing(world), rule.run));
    let program = Checked::new(p, known, Default::default());
    let runs = if passes_once { 200 } else { 20 };
    let check = run_all(&program, Config { runs, verdict_only: !passes_once, jobs: 1, ..Config::default() });
    let check = check.checks.into_iter().next().unwrap();
    let told = (check.status != Status::Pass).then(|| check.diag.map(|d| d.notes.join("\n")).unwrap_or_default());
    (passes, told)
}

#[test]
fn what_passes_tells_nobody_of_the_rows_of_others() {
    let (mut passed, mut told) = (0, 0);
    for seed in 0..PROGRAMS {
        let theirs = [Theirs::Own, Theirs::Own, Theirs::Org, Theirs::Seats][usize::try_from(seed % 4).unwrap()];
        let draw = Draw {
            rng: Rng::new(seed),
            names: 0,
            has_seats: theirs == Theirs::Seats,
            rows: Vec::new(),
            numbers: Vec::new(),
            keys: Vec::new(),
        };
        let Rule { checked, run } = { draw }.rule();
        let rule = Rule { checked: theirs.asked(&checked), run: theirs.asked(&run) };
        match judged(&theirs.world(), &rule, &mut Rng::new(seed)) {
            ([true, _] | [_, true], Some(how)) => {
                panic!("seed {seed}: the check lets it through\n{}\n{how}", rule.checked)
            }
            ([one, other], _) if one != other => {
                panic!("seed {seed}: the order of the declarations decides whether it passes\n{}", rule.checked)
            }
            ([true, _], None) => passed += 1,
            (_, how) => told += usize::from(how.is_some()),
        }
    }
    // Both sides are looked at: enough gets through, and the runs do find what does not.
    assert!(passed > 12 && told > 50, "{passed} passed, {told} of the others told of somebody else's rows");
}

/// `row.owner == by` says that a row is of the caller, and `by in seats_of(by)` that the caller may have those. The second of
/// the two callers may not: whoever asks the first alone tells them of a row that is not theirs.
#[test]
fn a_row_of_the_caller_is_theirs_where_the_set_has_the_caller() {
    let is_theirs = "ROW.owner in seats_of(by)";
    let asks = [
        ("ROW.owner == (by)", false),
        ("by in seats_of(by) and ROW.owner == (by)", true),
        ("ROW.owner == (by) and by in seats_of(by)", true),
        ("ROW.owner in seats_of(by) and ROW.owner == (by)", true),
        ("by in seats_of(by) or ROW.owner == (by)", false),
        ("ROW.owner == (by) and ROW.n > 0", false),
        (is_theirs, true),
    ];
    let bodies = [
        "@access(ASKS[tasks[id]])\nrule ask(by: Int, id: Int) -> Int = tasks[id].n;",
        "rule ask(by: Int, id: Int) -> Int = tasks.values.filter(ASKS[it]).size;",
        "rule ask(by: Int, id: Int) -> Int = if id in tasks and ASKS[tasks[id]] then 1 else 0;",
        "@access(ASKS[tasks[id]])\nrule inner(by: Int, id: Int) = { tasks[id].n = 2; }\nrule ask(by: Int, id: Int) -> Int = { inner(by, id: id); return 1; }",
    ];
    let mut told = 0;
    for (ask, passes) in asks {
        for body in bodies {
            let row = if body.contains("ASKS[it]") { "it" } else { "tasks[id]" };
            let text = body.replace(&format!("ASKS[{row}]"), &format!("({})", ask.replace("ROW", row)));
            let rule = Rule { checked: text.clone(), run: text };
            let (found, how) = judged(&Theirs::Seats.world(), &rule, &mut Rng::new(1));
            assert_eq!(found, [passes; 2], "{}\n{how:?}", rule.checked);
            assert!(!passes || how.is_none(), "the check lets it through\n{}\n{how:?}", rule.checked);
            told += usize::from(how.is_some());
        }
    }
    // Twelve are refused, and the few runs of each do find what most of them tell.
    assert!(told > 6, "{told}");
}
