//! The printer on every program of the corpus and the two POCs: it prints, the same bytes twice, and nothing it prints
//! switches a lint off but `src/lib.rs`, once for all. Whether the output means what the engine says is `src/bin/corpus`'s to judge.

#![allow(clippy::panic)]

use spec_lang_diag::Diag;
use spec_lang_emit_rust::PRINTER;
use spec_lang_ir::LibPath;
use spec_lang_lir::{Lir, OutFile, Printer, TestsMode};
use spec_lang_wire::Scratch;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn lowered(path: &Path) -> Result<Lir, String> {
    let prog = spec_lang_ir::load_project(path).map_err(|f| f.render())?;
    let program = spec_lang_check::check(prog).map_err(|f| format!("{:?}", f.errors))?;
    spec_lang_lir::lower(&program).map_err(|ds| format!("{ds:?}"))
}

fn programs() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> =
        std::fs::read_dir(root().join("src/corpus")).into_iter().flatten().flatten().map(|e| e.path()).collect();
    out.retain(|p| p.is_dir());
    out.sort();
    assert!(out.len() > 200, "found only {} programs", out.len());
    out.extend(["todo-app", "platformer"].map(|p| root().join("pocs").join(p).join("src")));
    out
}

/// The program of these `(module, file, text)`.
fn sources(modules: Vec<(String, String, String)>, libs: &LibPath) -> Lir {
    let prog = match spec_lang_ir::load_sources_with(modules, libs) {
        Ok(prog) => prog,
        Err(f) => panic!("{}", f.render()),
    };
    let program = spec_lang_check::check(prog).unwrap_or_else(|f| panic!("{:?}", f.errors));
    match spec_lang_lir::lower(&program) {
        Ok(lir) => lir,
        Err(ds) => panic!("{ds:?}"),
    }
}

/// A program of one module.
fn source(module: &str, text: &str) -> Lir {
    sources(vec![(module.to_string(), format!("{module}.slg"), text.to_string())], &LibPath::from_env())
}

/// The todo app's Rust build with `bin` as its executable and one more module, `todo.more`.
fn todo_with(bin: &str, more: &str) -> Lir {
    let dir = root().join("pocs/todo-app/src");
    let mut modules = vec![("todo.more".to_string(), "todo/more.slg".to_string(), more.to_string())];
    for name in ["todo/model", "todo/board", "todo/render", "apps/rust"] {
        let file = format!("{name}.slg");
        let text = std::fs::read_to_string(dir.join(&file)).unwrap_or_else(|e| panic!("{file}: {e}"));
        modules.push((name.replace('/', "."), file, text.replace("@bin(\"todo\")", &format!("@bin({bin:?})"))));
    }
    sources(modules, &LibPath::for_project(&dir))
}

/// `src/<file>.rs` of its checks project.
fn module(lir: &Lir, file: &str) -> String {
    let files = PRINTER.tests(lir, &TestsMode::default()).unwrap_or_else(|ds| panic!("{ds:?}"));
    text(&files, &format!("src/{file}.rs")).unwrap_or_else(|| panic!("no src/{file}.rs")).to_string()
}

/// The printed function `name`, to its closing brace.
fn function<'t>(text: &'t str, name: &str) -> &'t str {
    let from = text.find(&format!("pub fn {name}(")).unwrap_or_else(|| panic!("no {name} in {text}"));
    let to = text[from..].find("\n}\n").map_or(text.len(), |n| from + n);
    &text[from..to]
}

fn text<'f>(files: &'f [OutFile], path: &str) -> Option<&'f str> {
    files.iter().find(|f| f.path == path).and_then(|f| std::str::from_utf8(&f.bytes).ok())
}

#[test]
fn every_program_prints_the_same_bytes_twice_and_allows_lints_in_one_place() {
    for p in programs() {
        let lir = lowered(&p);
        if refused(&p) {
            let taken = lir.is_ok_and(|lir| PRINTER.tests(&lir, &TestsMode::default()).is_ok());
            assert!(!taken, "{}: Rust takes it; delete the line in its `refused`", p.display());
            continue;
        }
        let Ok(lir) = lir else { panic_at(&p, lir.err()) };
        let first = PRINTER.tests(&lir, &TestsMode::default());
        let Ok(files) = first else { panic_at(&p, first.err().map(|d| format!("{d:?}"))) };
        assert_eq!(Ok(&files), PRINTER.tests(&lir, &TestsMode::default()).as_ref().map_err(|_| ()), "{}", p.display());
        for f in files.iter().filter(|f| f.path != "src/lib.rs") {
            let body = String::from_utf8_lossy(&f.bytes);
            assert!(!body.contains("#![allow"), "{}: {} switches a lint off", p.display(), f.path);
        }
        assert!(files.iter().any(|f| f.path == "bin/test" && f.executable));
    }
}

/// Whether the program says that Rust refuses it (`scripts/corpus/README.md`).
fn refused(p: &Path) -> bool {
    std::fs::read_to_string(p.join("refused")).is_ok_and(|text| text.lines().any(|l| l.starts_with("rust ")))
}

fn panic_at(p: &Path, why: Option<String>) -> ! {
    panic!("{}: {}", p.display(), why.unwrap_or_default())
}

#[test]
fn an_app_is_its_program_its_manifest_and_its_libraries_runtimes() {
    for (poc, app, exe, lib) in [
        ("todo-app", "TodoRust", "todo", "src/libs/cli/mod.rs"),
        ("platformer", "SkyhopRust", "skyhop", "link/raylib.rs"),
    ] {
        let p = root().join("pocs").join(poc).join("src");
        let Ok(lir) = lowered(&p) else { panic_at(&p, None) };
        let printed = PRINTER.app(&lir, app);
        let Ok(files) = printed else { panic_at(&p, printed.err().map(|d| format!("{d:?}"))) };
        assert!(text(&files, "Cargo.toml").is_some_and(|t| t.contains(&format!("name = \"{exe}\""))), "{poc}");
        assert!(text(&files, "src/manifest.rs").is_some(), "{poc}");
        assert!(text(&files, lib).is_some(), "{poc}: {lib}");
        // Both write lines to `out`, a handler of `cli`, whatever library runs the app.
        assert!(text(&files, "src/libs/mod.rs").is_some_and(|t| t.contains("pub mod cli;")), "{poc}");
    }
}

#[test]
fn provenance_names_real_lines() {
    let p = root().join("pocs/todo-app/src");
    let Ok(lir) = lowered(&p) else { panic_at(&p, None) };
    let Ok(files) = PRINTER.tests(&lir, &TestsMode::default()) else { panic_at(&p, None) };
    let Some(prov) = text(&files, "provenance.json") else { panic_at(&p, Some("no provenance.json".into())) };
    for d in lir
        .fns
        .iter()
        .map(|f| &f.info)
        .chain(lir.rules.iter().map(|r| &r.info))
        .chain(lir.tests.iter().map(|t| &t.info))
    {
        let line = prov.lines().find(|l| l.contains(&format!("\"decl\":\"{}\"", d.qualified)));
        let Some(line) = line else { panic_at(&p, Some(format!("{} has no span", d.qualified))) };
        let field = |k: &str| {
            line.split(&format!("\"{k}\":")).nth(1).map(|s| s.split([',', '}']).next().unwrap_or("").trim_matches('"'))
        };
        let lines = field("file").and_then(|f| text(&files, f)).map(|t| t.lines().collect::<Vec<_>>());
        let (start, end) =
            (field("start").and_then(|n| n.parse::<usize>().ok()), field("end").and_then(|n| n.parse::<usize>().ok()));
        let (Some(lines), Some(start), Some(end)) = (lines, start, end) else { panic_at(&p, Some(line.to_string())) };
        let item = lines.get(start - 1..end).unwrap_or_default().join("\n");
        assert!(item.starts_with("///") && item.contains("pub fn "), "{}: {item}", d.qualified);
    }
}

#[test]
fn a_library_without_a_rust_runtime_is_unsupported() {
    let dir = Scratch::new("emit-rust").unwrap_or_else(|e| panic!("{e}"));
    let lib = dir.join("libs/cli");
    let src = dir.join("src");
    let made = std::fs::create_dir_all(&lib).and_then(|()| std::fs::create_dir_all(&src)).and_then(|()| {
        for f in ["vocab.slg", "contract.slg", "pretend.slg"] {
            std::fs::copy(root().join("libs/cli").join(f), lib.join(f))?;
        }
        std::fs::write(
            src.join("hello.slg"),
            "use cli;\n\n@why(\"greets\")\n@on(cli(\"hi\"))\n@uses(out.write)\npub rule hi() = { out.line(\"hi\"); }\n\n@why(\"one binary\")\n@target(rust)\n@bin(\"hello\")\napp Hello(rules: [hi]);\n",
        )
    });
    assert!(made.is_ok(), "{made:?}");
    let printed = lowered(&src).map(|lir| PRINTER.app(&lir, "Hello"));
    let codes = |ds: &[Diag]| ds.iter().map(|d| d.code).collect::<Vec<_>>();
    match printed {
        Ok(Err(ds)) => assert_eq!(codes(&ds), ["E-UNSUPPORTED"], "{ds:?}"),
        other => panic_at(&src, Some(format!("{other:?}"))),
    }
}

#[test]
fn every_line_of_a_why_is_a_comment() {
    let lir = source("demo", "@why(\"first line\\nlet second = line;\\n\\nlast\")\npub fn one() -> Int = 1;\n");
    let printed = module(&lir, "demo");
    assert!(
        printed.contains("/// first line\n/// let second = line;\n///\n/// last\n///\n/// Fn `demo.one`"),
        "{printed}"
    );
}

#[test]
fn a_name_the_printer_uses_is_no_longer_the_programs() {
    let lir = source(
        "rt",
        "pub type Machine(m: Int, m_: Int);\n\
         pub type Seats = Int where self > 0;\n\
         pub fn seats_holds(n: Int) -> Int = n;\n\
         pub const max_seats: Int = 3;\n\
         pub const maxSeats: Int = 4;\n\
         pub const top: Int = 9;\n\
         pub fn TOP() -> Int = top;\n\
         pub fn new(m: Int, m_: Int) -> Machine = Machine(m: m, m_: m_);\n\
         pub fn full(n: Seats) -> Bool = n < max_seats + maxSeats;\n\
         pub fn unused() -> Int = { let t = 1; let le = 2; return 5; }\n",
    );
    let printed = module(&lir, "rt_");
    for held in [
        "pub struct Machine_ {\n    pub m_: Int,\n    pub m__: Int,\n}",
        "pub fn new(m_: Int, m__: Int) -> R<Machine_>",
        "pub fn seats_holds(n: Int)",
        "pub fn seats_holds_2(self_: Int)",
        "pub const RT_MAX_SEATS: Int = 3;",
        "pub const RT_MAX_SEATS_2: Int = 4;",
        "pub const TOP_2: Int = 9;",
        "pub fn top_2() -> R<Int> {\n    Ok(TOP_2)",
        "let _t: Int = 1;",
        "let _le: Int = 2;",
    ] {
        assert!(printed.contains(held), "no {held:?} in {printed}");
    }
}

#[test]
fn blocks_that_share_a_name_share_nothing_else() {
    let body = "{ var t = 0; if up { let n = 1; t = t + n; } else { var n = 1; n = n + 1; t = t + n; } return t; }";
    let lir = source("demo", &format!("pub fn blocks(up: Bool) -> Int = {body}\n"));
    let printed = module(&lir, "demo");
    assert_eq!((printed.matches("let n: Int").count(), printed.matches("let mut n: Int").count()), (1, 1), "{printed}");
}

#[test]
fn nothing_follows_statements_that_always_return() {
    let lir = source("demo", "pub fn sign(up: Bool) -> Int = { if up { return 1; } else { return 2; } }\n");
    let printed = module(&lir, "demo");
    assert!(!printed.contains("ended without a value"), "{printed}");
}

const REFUSED: &str = "\
state notes: Map[Int, Text];
rule remark(n: Int, note: Option[Text]) = { if not (n in notes) { fail Unknown; } notes[n] = note else \"\"; }
@on(every(1min))
rule forget() = { notes = Map(); }
test nobody_writes_on_what_is_not_there = { remark(1, note: Some(\"mine\")) -> fail Unknown; }
";

/// What gives nothing is no argument of `Ok`: clippy refuses `Ok({ let a = ..; remark(&a)? })`. With a timer in the program
/// a call goes through its world, and what it borrows has a name before it.
#[test]
fn a_refused_call_that_needs_a_name_first_is_asked_as_it_is() {
    let printed = module(&source("demo", REFUSED), "demo");
    assert!(printed.contains("Opt::Some(String::from(\"mine\"))"), "{printed}");
    assert!(!printed.contains("Ok({"), "{printed}");
}

const STEPS: &str = "\
state n: Int = 0;
rule reads() -> Int = n;
rule sets(k: Int) = { n = k; }
rule refuses(k: Int) = { n = k; if k > 9 { fail Full; } }
rule forever() = { while n < 9 { n = 0; } }
pub fn down(k: Int) -> Int = if k > 0 then down(k - 1) else 0;
";

#[test]
fn a_step_costs_what_its_writes_can_need() {
    let printed = module(&source("demo", STEPS), "demo");
    // Only a refusal after a write has something to put back.
    for (rule, undone) in [("reads", false), ("sets", false), ("refuses", true)] {
        assert_eq!(function(&printed, rule).contains("rt::undo::atomic"), undone, "{rule}");
    }
    // What may not end is counted, and only that.
    assert!(function(&printed, "forever").contains("rt::budget::turn()?"));
    assert!(function(&printed, "down").contains("rt::budget::nested()?"));
    assert_eq!(printed.matches("rt::budget::").count(), 2, "{printed}");
}

#[test]
fn a_function_that_only_fails_returns_its_failure() {
    let printed = module(&source("demo", "@fails(No)\npub fn no(n: Int) -> Int = fail No;\n"), "demo");
    let body = function(&printed, "no");
    assert!(body.trim_end().ends_with("Err(rt::fail(\"No\", vec![]))") && !body.contains("return"), "{body}");
}

#[test]
fn a_literal_that_nothing_types_is_shown_as_an_int() {
    let shown =
        "pub fn pair() -> Text = \"{(2, [3])}\";\n@fails(Full)\npub fn full(n: Int) -> Int = fail Full(5, n + 6);\n";
    let printed = module(&source("demo", shown), "demo");
    assert!(function(&printed, "pair").contains("(2_i128, vec![3_i128]).show()"), "{printed}");
    let full = function(&printed, "full");
    assert!(full.contains("5_i128.show(), rt::int::add(n, 6)?.show()"), "{full}");
}

/// `-1 as u64` is no Rust.
#[test]
fn the_low_bits_of_a_literal_are_written_out() {
    let lir = source("demo", "pub fn full() -> u8 = u8.wrap(-1);\npub fn low() -> i8 = i8.wrap(200);\n");
    let printed = module(&lir, "demo");
    assert!(function(&printed, "full").contains("Ok(255_u8)"), "{printed}");
    assert!(function(&printed, "low").contains("Ok(-56_i8)"), "{printed}");
}

/// What a call leaves in a place is an item of a tuple, which is read where it stands.
#[test]
fn a_place_that_is_lent_is_written_from_an_item_of_a_tuple() {
    let text = "rule next(n: mut Int) -> Int = { let was = n; n = n + 1; return was; }
        test counts = { var n = 1; assert next(mut n) == 1 and n == 2; }\n";
    let printed = module(&source("demo", text), "demo");
    assert!(printed.contains("n = tmp_gave1.1;") && !printed.contains("{ tmp"), "{printed}");
}

#[test]
fn a_program_has_no_file_for_values_it_does_not_use() {
    let files = PRINTER.tests(&source("demo", STEPS), &TestsMode::default()).unwrap_or_else(|ds| panic!("{ds:?}"));
    let modules = text(&files, "src/rt/mod.rs").unwrap_or_else(|| panic!("no mod.rs"));
    for file in ["time", "exact", "wide"] {
        assert!(text(&files, &format!("src/rt/{file}.rs")).is_none(), "{file}.rs");
        assert!(!modules.contains(&format!("pub mod {file};")), "{modules}");
    }
    assert!(!modules.contains("that it uses") && !modules.contains("\n\n\n"), "{modules}");
}

/// Where Rust has a shorter word than `match`: a rule with arguments beside one without, a variant that holds something
/// beside one that does not, a record of one field.
const ONE_OF_TWO: &str = "type Size = 0..=9;
type Asked = Nothing | One(size: Size);
type Crate(size: Size);

state last: Asked = Nothing;
state crates: Map[Size, Crate];

@why(\"a crate stands where it is asked for\")
@uses(last.write, crates.write)
pub rule ask(at: Size, crate_: Crate) = {
  last = One(at);
  crates[at] = crate_;
}

@why(\"nothing was asked\")
@uses(last.write)
pub rule tell() = {
  last = Nothing;
}

law at_most_ten(t: Trace[ask | tell]) = t.states.all(w => w.crates.size <= 10);
";

/// Every call has the one form there is.
const ONE_ALONE: &str = "state total: Int = 0;

@why(\"it adds up\")
@uses(total.write)
pub rule add(n: 0..=9) = {
  total = total + n;
}

law never_less(t: Trace[add]) = t.states.all(w => w.total >= 0);
";

/// A constant in capitals that is worked out, lists and texts that are only looked at, a `return` of a call.
const LOOKED_AT: &str = "const DIGITS = [\"0\", \"1\"];
fn first(of: List[Text]) -> Text = of[0];
fn is_first(t: Text) -> Bool = DIGITS.sort()[0] == t;
fn joined(t: Text, by: Text) -> Text = [t, first(DIGITS)].join(by);
fn has(n: Int) -> Bool = [1, 2].contains(n);
fn first_or_none(of: List[Text]) -> Text = of.first else \"\";

fn named(t: Text) -> Int = match t {
  \"one\" => 1;
  _ => 0;
}

fn sum(n: Int) -> Int = {
  var total = 0;
  for i in [1, 2] { total = total + i; }
  if n > total { return named(first([\"one\"])); }
  return total;
}
";

/// A state much larger than the other, one item given as a list, an arm that gives what it bound, a claim on the only
/// field of what a function gives.
const LARGE_AND_SMALL: &str = "type No = Int where self >= 1;
type Act = Undo(no: No) | Redo(no: No);
type Pane(name: Text = \"a\", more: Text = \"b\", rest: List[Text] = [], last: Text = \"d\");
type Table(left: Pane = Pane(), right: Pane = Pane(), third: Pane = Pane(), fourth: Pane = Pane());

state table: Table = Table();
state count: Int = 0;

rule move(n: Int) = {
  table = table.with(left: Pane(last: \"{n}\"));
  count = count + n;
  if count > 100 { fail TooMany; }
}

fn grown(done: List[Pane], p: Pane) -> List[Pane] = done + [p];

fn found(m: Map[Int, Int], by: Int) -> Int = match m.get(by) {
  Some(no) => no;
  none => 0;
}

fn counted(t: Text) -> Int = {
  if t.size < 1 { fail Nothing; }
  return t.size;
}

fn act(word: Text, rest: Text) -> Act = {
  if word == \"undo\" { return Undo(counted(rest)); }
  return Redo(counted(rest));
}
";

/// Questions in every form Rust has a word of its own for, `else` with each kind of value, a last statement that gives,
/// an arm and a block whose value only begins with a block.
const ASKED: &str = r#"pub type No = 1..=5;

fn is_big(n: Option[Int]) -> Bool = match n {
  Some(big) => (if big > 5 then big else 0) == 6;
  none => false;
}

pub const FIRST: Set[No] = Set(1, 2);

pub fn low(n: Int) -> Int = {
  if n < 1 or n > 5 { return 0; }
  return n;
}

pub fn inside(n: Int, t: Bool) -> Bool = t and n >= 1 and n < 5;

pub fn only(n: Option[Int], of: List[Int]) -> Bool =
  n.is(Some(x)) and of.any(it == x) and not of.any(it > x);

pub fn asks(verb: Text) -> Bool = {
  if verb == "ask" { return true; }
  return false;
}

pub fn held(m: Map[No, Set[No]], no: No) -> Set[No] = (m[no] else Set()) + Set(no);

pub type Turn(no: No, words: List[Text]);

pub fn turned(no: Int, words: List[Text]) -> Turn = {
  if words.size == 0 { return Turn(no, words: ["none"]); }
  return Turn(no, words);
}

pub fn verb_of(words: List[Text]) -> Int = if words[0] == "ask" then 1 else 2;

pub fn chained(n: Int, lo: Int) -> Bool = 1 <= n <= 5 or lo <= n < 9;

pub fn fallen(m: Map[Text, Int], k: Text, least: Int) -> (Int, Int, Int) = (m[k] else 0, m[k] else 7, m[k] else least);

pub fn before(t: Turn, others: List[Text]) -> List[Text] = [t.words[0]] + others;

@cases(3 -> (8, 24))
pub fn counted(n: 0..=9) -> (Int, Int) = {
  var i = 0;
  var k: Int = n;
  while i < 8 { i = i + 1; }
  k = 8 * k;
  return (i, k);
}

state seen: Int = 0;

rule see(n: Int) = {
  if n > 0 {
    if n != seen { seen = n; }
  }
}

test all_of_it = {
  assert low(9) == 0 and asks("ask") and held(Map(1 -> Set(2)), no: 1) == FIRST;
}

type Flag = On(is: Bool) | Off | Num(of: Int);

@cases(On(true) -> 1, On(false) -> 2, Off -> 3, Num(4) -> 4)
pub fn flagged(f: Flag) -> Int = match f {
  On(true) => 1;
  On(false) => 2;
  Off => 3;
  Num(n) => n;
}

@cases((3, true) -> (false, true, true, false), (7, false) -> (true, true, false, true))
pub fn denied(n: Int, t: Bool) -> (Bool, Bool, Bool, Bool) =
  (not (n < 5), n > 3 implies n >= 5, not (n >= 5 and not t), not (n == 3));

@cases([1, 2, 5] -> 5, [1] -> fail Missing)
pub fn first_big(xs: List[Int]) -> Int = {
  var i = 0;
  while true {
    if xs[i] > 4 { return xs[i]; }
    i = i + 1;
  }
}

@cases((1, 2) -> "less", (2, 1) -> "more", (1, 1) -> "same")
pub fn how(a: Int, b: Int) -> Text = {
  if a < b {
    return "less";
  } else {
    if a > b { return "more"; } else { return "same"; }
  }
}

@cases(1 -> 1, 0 -> fail Absent)
@fails(Absent)
pub fn some_of(n: Int) -> Int = {
  if n > 0 { return n; }
  fail Absent;
}

@cases([3, 1] -> (3, 0), [] -> (0, 0))
pub fn there(xs: List[Int]) -> (Int, Int) = (xs[0] else 0, xs[5] else 0);

@cases(On(true) -> 1, Off -> 0, Num(3) -> 3)
pub fn stated(f: Flag) -> Int = {
  match f {
    On(is) => { return if is then 1 else 0; }
    Off => { return 0; }
    Num(n) => { return n; }
  }
}

const LAST: Text = "z";
const ANY: Text = "abc";

@cases("b" -> (true, true, "bc", 0), "~" -> (false, false, "bc", 0))
pub fn letters(c: Text) -> (Bool, Bool, Text, Int) =
  ("a" <= c and c <= LAST, c in Set(ANY, "b"), ANY.drop(1), [c].map(it.size).filter(it > 1).size);

@cases([1, 2] -> true, [] -> false)
pub fn of_size(xs: List[Int]) -> Bool = if 1 <= xs.size <= 3 then true else false;

@cases([1, 2] -> 1, [3] -> 2)
pub fn between_calls(xs: List[Int]) -> Int = if low(xs[0]) <= low(xs[0] + 1) <= low(3) then 1 else 2;
"#;

/// Contracts of a `fn`, of a rule that gives nothing, of one that a trace draws and of a place that is lent; a law from a
/// given world.
const OWED: &str = "state level: 0..=9 = 0;
state seen: List[Text];

@pre(xs.size > 0, xs.all(it != \"\"))
@post(result in old(xs))
pub fn longest(xs: List[Text]) -> Text = xs.max(it.size);

@pre(by > 0)
@guard(level + by <= 9 else Full)
@post(level == old(level) + by, seen.last == name)
rule fill(by: 0..=2, name: Text) = {
  level = level + by;
  if name == \"\" { fail NoName; }
  seen.push(name);
}

@post(n == old(n) + 1, result == seen.size)
rule counted(n: mut Int) -> Int = {
  n = n + 1;
  return seen.size;
}

test it_counts = {
  var n = 1;
  counted(mut n) -> 0;
  fill(2, name: \"a\");
  assert n == 2 and longest([\"a\", \"bc\"]) == \"bc\";
}

@given(it_counts)
law never_less(t: Trace[fill], name: Text) =
  t.states.all(w => w.level >= 2) and t.steps.all(s => not s.event.is(fill(0, name)));
";

/// Laws that look past the end of a trace, one of them over a task whose calls are made to go wrong.
const AHEAD: &str = r#"@why("another machine: it may do what it is asked and not be heard")
@uses(bank.write)
handler bank {
  @uses(bank.write)
  @fails(Unreachable)
  task charge(order: Int, note: Text);
}

@why("counts how often it was asked")
handler PretendBank(asked: mut List[Int] = []) = {
  bank.charge(order, note) -> asked.push(order);
}

type OrderNo = 0..=5;

state captured: Set[OrderNo];
state failed: Set[OrderNo];
state since: Option[Time] = none;

rule keep(order: OrderNo) = {
  captured.insert(order);
}

rule give_up(order: OrderNo, note: Text) = {
  failed.insert(order);
}

@retry(3, backoff: 2s, on: Unreachable, exhausted: give_up)
task capture(order: OrderNo, note: Text) = {
  bank.charge(order, note: note);
  keep(order);
}

@guard(since == none else IsRunning)
rule begin() = {
  since = Some(now());
}

@on(every(1min))
rule stop_old() = {
  if since != none and now() - (since else 0s) >= 2min { since = none; }
}

law it_settles(t: Trace[capture | crash], o: OrderNo, no: OrderNo, note: Text, more: Option[Text]) =
  t.steps.any(it.event.is(capture(o, note))) implies t.eventually(o in it.captured or o in it.failed or no == 9);

law it_stops(t: Trace[begin | stop_old]) =
  t.steps.all(s => s.event.is(begin()) and s.reply.is(Ok(_)) implies t.within(3min, it.since == none) and s.before.at <= s.at);
"#;

/// Owned values: a trace hands on those that somebody has.
const HELD: &str = r#"type Slot(no: 0..<4);

state free: Set[0..<4] = Set(0, 1, 2, 3);

@guard(free != Set() else Full)
rule claim() -> own Slot = machine {
  let no = free.list.min() else fail Full;
  free.remove(no);
  return Slot(no: no);
}

rule release(other: own Slot, why: Text) = machine {
  free.insert(other.no);
}

@pre(times > 0)
rule swap(a: own Slot, b: own Slot, times: Int) -> own Slot = machine {
  release(b, why: "swapped");
  return a;
}

law held_or_free(t: Trace[claim | release | swap]) =
  t.states.all(s => s.free.size + s.live(Slot).size == 4);

law of_two_runs(a: Trace[claim | release], b: Trace[claim | release]) =
  a.states.first == b.states.first and b.states.all(s => s.free.size + s.live(Slot).size == 4);
"#;

/// Tasks that a task calls and what they ask of their runs, a step done for whoever called, and two runs of them.
const CALLED: &str = r#"use jobs;

type Who = Ann | Bob;
type Note(owner: Who, tries: Int, key: Text, due: Time);

@access(owner -> all)
state notes: Map[0..=3, Note];
state opens: Time = 0s;

@access(true)
rule write(by: Who, id: 0..=3, tries: Int, key: Text, due: Time) = {
  notes[id] = Note(by, tries: tries, key: key, due: due);
}

rule wipe(id: 0..=3, key: Text = "none") = {
  notes[id].key = key;
}

rule close(until: Time) = {
  opens = until;
}

rule look() = {
  if now() < opens { fail Closed; }
}

@idempotent(id)
@retry(3, backoff: 5s)
task fill(id: 0..=3, by: Who, times: Int = 1) -> Text = {
  look();
  write(by, id: id, tries: run.attempt + times, key: run.key, due: run.due);
  return "{id}";
}

@access(true)
task wipe_both(by: Who, a: 0..=3, b: 0..=3) = {
  let told = fill(a, by: by);
  wipe(a, key: told);
  let first = race(fill(b, by: by, times: 2), timeout(7s)) else "late";
  wipe(b, key: first);
}

test it_waits = {
  close(5s);
  wipe_both(Ann, a: 0, b: 1);
  assert now() == 5s and notes[0].tries == 3;
}

law whoever_wrote(t: Trace[wipe_both | close], who: Who) =
  t.steps.all(s => s.event.is(wipe_both(who, a, b)) and s.reply.is(Ok(_)) implies a in s.after.notes or b in s.after.notes);

law told_alike(a: Trace[close | fill], b: Trace[close | fill], id: 0..=3) =
  id in a.states.last.notes and id in b.states.last.notes implies
  a.states.last.notes[id].key == b.states.last.notes[id].key;
"#;

/// Writes a printed workspace over the one of an earlier run, whose build it goes on with. The workspace takes every folder
/// in it as a member, so a program that is not printed any more has to go: it would be linted beside a runtime of today.
fn write_workspace(dir: &Path, files: Vec<OutFile>) {
    let printed: BTreeSet<_> = files.iter().filter_map(|f| f.path.split('/').next().map(str::to_string)).collect();
    for old in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = old.file_name().to_string_lossy().into_owned();
        if old.path().is_dir() && name != "target" && !printed.contains(&name) {
            std::fs::remove_dir_all(old.path()).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
    }
    for f in files {
        let path = dir.join(&f.path);
        let made = std::fs::create_dir_all(path.parent().unwrap_or(dir));
        made.and_then(|()| std::fs::write(&path, f.bytes)).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    }
}

#[test]
fn a_program_that_is_not_printed_any_more_leaves_the_workspace() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("emit-rust-workspace");
    let print = |names: &[&'static str]| {
        let lir = source("demo", "fn one() -> Int = 1;\n");
        let programs: Vec<_> = names.iter().map(|n| (*n, &lir)).collect();
        write_workspace(&dir, PRINTER.batch(&programs).unwrap_or_else(|ds| panic!("{ds:?}")));
    };
    let built = dir.join("target/kept");
    std::fs::create_dir_all(&built).unwrap_or_else(|e| panic!("{e}"));
    print(&["first", "second"]);
    assert!(dir.join("first").is_dir() && dir.join("second").is_dir());
    print(&["second"]);
    assert!(!dir.join("first").exists() && dir.join("second").is_dir() && built.is_dir());
}

/// What filters pick out: looked at, kept, given back, and picked from once more.
const PICKED: &str = r#"type Row(no: Int, name: Text, at: Option[Int] = none);
type Table(rows: List[Row], limit: Int);

state table: Table = Table([], limit: 3);
state seen: Set[Int];

fn low(rows: List[Row], under: Int) -> Int = {
  let hits = rows.filter(it.no < under);
  if hits.size == 0 { return 0; }
  var sum = 0;
  for r in hits { sum = sum + r.no; }
  return hits.map(it.no).min() + sum;
}

fn names(t: Table) -> List[Text] = {
  let named = t.rows.filter(r => r.name != "");
  let first = named.find(it.at != none);
  let late = named.filter(it.no > t.limit);
  return late.map(it.name) + [(first else Row(0, name: "nobody")).name];
}

fn kept(rows: List[Row]) -> List[Row] = {
  let all = rows.filter(it.no > 0);
  return all;
}

rule add(no: Int, name: Text) = {
  table.rows.push(Row(no, name: name));
}

rule look() = {
  for r in table.rows {
    if r.no in seen { fail Seen(r.name); }
    seen.insert(r.no);
  }
}
"#;

/// Numbers of literals alone, and values that end in a block before an operator.
const BLOCKS: &str = r#"fn odd(n: Int) -> Int = if n == 0 then (fail Held(9 + 3)) else n;
fn told(b: Bool) -> Text = "{1 + 2} {(if b then 2 else 3) * 2} {2000000000 * 2 > 1}";
fn less(xs: List[Time], b: Bool) -> Bool = if b then ((xs.max() else 40h) < 0s) else false;
fn minus(x: Option[Float], b: Bool) -> Float = if b then ((x else 1.5) - 2.0) else 0.0;
fn inside(xs: List[Int], b: Bool) -> Bool = if b then ((xs[0] else 3) in Set(3, 4)) and b else false;
fn plus(a: 0..=9, b: Bool) -> Int = if b then ((if a > 4 then a else 1) + a) else 0;
"#;

/// A question in an arm or in a branch, with a value of either side and with nothing on the other.
const ARMS: &str = r#"type Move = Up(by: Int) | Down(by: Int) | Stay;
state at: Int = 0;

fn far(m: Move, wide: Bool) -> Int = match m { Up(by) => if wide then by else 0; Down(by) => if by > 3 then 1 else 2; Stay => 0; }
fn first(xs: Option[Int]) -> Int = match xs { Some(n) => if n > 3 then n else 0; none => 0; }
fn named(m: Move) -> Text = match m { Up(by) => if by > 9 then "high" else ""; _ => ""; }
fn found(x: Option[Int], least: Int) -> Int = if x.is(Some(n)) and n > least then n else least;
fn told(x: Option[Int], b: Bool) -> Text = if x.is(Some(n)) and n > 3 and b then "{n}" else "few";
fn both(a: Bool, b: Bool, n: Int) -> Int = if a then (if b then n else 0) else 0;
fn either(a: Bool, b: Bool, n: Int) -> Int = if a then n else (if b then 1 else 2);

rule go(m: Move, x: Option[Int]) = {
  match m {
    Up(by) => { if by > at { at = by; } }
    Down(by) => { if by < at { at = by; } else { at = 0; } }
    Stay => {}
  }
  match x {
    Some(n) => { if n > 3 { at = n; } }
    none => {}
  }
}
"#;

/// Where a printer that does not look writes more than it needs: a `String` made of a constant to show it or to compare
/// it, a block around one value, a zero before a digit, a large value in one variant of what is written down.
const PLAIN: &str = r#"
const NAME = "Ada";
type Wide(
  a: Text, b: Text, c: Text, d: Text, e: Text, f: Text, g: Text, h: Text, i: Text, j: Text, k: Text, l: Text,
);
type Row(names: List[Text], at: Int);
pub state wide: Map[Int, Wide];
state n: Int = 0;
fn hello(of: Text) -> Text = "{NAME}, {of}";
fn zero_one() -> Text = "\u{0}1";
fn is_one(row: Row, names: List[Text]) -> Bool = match row {
  Row(names, at: 1) => true;
  _ => false;
}
fn all_of(rows: List[Row]) -> Int = rows.filter(Row(_, at: _) => true).size;
fn without(name: Text) -> Int = {
  var left: Set[Text] = Set("a", "b");
  left.remove(name);
  if (left.size > 5 or left.contains("c")) { return 9; }
  return left.size;
}
fn is_first(o: Option[Row]) -> Bool = match o {
  Some(_) => (o else Row([], at: 9)).at < 1;
  _ => true;
}
@guard(by < "b" else Late)
rule early(by: Text) = { n = n + 1; }
rule greet(into: mut Text, of: Text) = { into = "{of}, {n}"; }
fn one_less(o: Option[Int]) -> Int = {
  if o.is(Some(of)) and of > 1 { return of - 1; } else { return 0; }
}
rule forget(k: Int) = {
  wide.remove(k);
  n = n + 1;
}
test all = {
  assert hello("Bo") == "Ada, Bo";
  assert zero_one().size == 2;
  assert is_one(Row(["a"], 1), ["a"]);
  assert all_of([]) == 0;
  assert without("a") == 1;
  assert one_less(Some(4)) == 3 and one_less(none) == 0;
  assert is_first(none) and is_first(Some(Row(["\u{0}7"], at: 0)));
  early("c") -> fail Late;
  var said = "";
  greet(mut said, of: "Bo");
  assert said == "Bo, 0";
  forget(1);
  assert n == 1;
}
"#;

/// A block that ends a function or is given out of another block, a value that is asked for its failure alone, a list of
/// one that is lent.
const SHAPES: &str = r#"
type Pairs = List[List[Int]];
fn lists(n: Int) -> Pairs = [[n]];
fn ended(t: Text) -> Text = {
  match lists(t.size) {
    n => { return t; }
  }
}
fn among(k: Int) -> Bool = {
  let found = match k {
    1 => {
      if k < 9 { return lists(k)[0] in lists(k); }
      return false;
    }
    _ => true;
  }
  return found;
}
fn sized(xs: Array[Text, 1]) -> Int = xs.size;
fn each(of: List[Text]) -> Int = {
  var n = 0;
  for t in of { n = n + sized([t]); }
  return n;
}
fn stands_before(s: Text, n: Int) -> Bool = "{s}" < "{n} bax" and s.trim() < "{s} ";
fn low_bits(is_large: Bool) -> List[u8] = [u8.wrap(-(-1)), u8.wrap(1 - 2), u8.wrap(if is_large then 300 else -2)];
test all = { assert ended("a") == "a" and among(1) and among(2) and each(["a", "b"]) == 2; }
test more = { assert stands_before("1", 3) and low_bits(true).size == 3; }
"#;

/// Nobody but a user starts anything here, and a step is a loop.
const TASKS_ALONE: &str = r#"
use cli;
@uses(out.write)
task greet(n: 1..=3) = {
  for i in 1..=n { out.line("hello {i}"); }
}
test t = { greet.start(2); }
"#;

/// One variant far larger than the other, as its author made it.
const ONE_LARGE: &str = r#"
type Wide(
  a: Text, b: Text, c: Text, d: Text, e: Text, f: Text, g: Text, h: Text, i: Text, j: Text, k: Text, l: Text,
);
type Held = Nothing | Big(of: Wide);
fn is_big(h: Held) -> Bool = h.is(Big(_));
test small = { assert not is_big(Nothing); }
"#;

#[test]
fn what_is_printed_passes_the_linter() {
    let programs = [
        ("two", ONE_OF_TWO),
        ("alone", ONE_ALONE),
        ("looked", LOOKED_AT),
        ("large", LARGE_AND_SMALL),
        ("asked", ASKED),
        ("sent", SENT),
        ("kept", KEPT),
        ("left_out", LEFT_OUT),
        ("owed", OWED),
        ("ahead", AHEAD),
        ("held", HELD),
        ("called", CALLED),
        ("picked", PICKED),
        ("blocks", BLOCKS),
        ("arms", ARMS),
        ("plain", PLAIN),
        ("one_large", ONE_LARGE),
        ("shapes", SHAPES),
        ("tasks_alone", TASKS_ALONE),
    ];
    let programs = programs.map(|(name, text)| (name, source("demo", text)));
    let programs = programs.each_ref().map(|(name, lir)| (*name, lir));
    let files = PRINTER.batch(&programs).unwrap_or_else(|ds| panic!("{ds:?}"));
    passes_the_linter("emit-rust-linted", files);
}

/// Of such an app the printer writes one part and the runtime of `cli` another: nothing of either may be left over.
#[test]
fn an_app_in_which_something_waits_passes_the_linter() {
    for (program, app) in [("app-calls", "CallsRust"), ("app-remind", "RemindRust")] {
        let lir = lowered(&root().join("src/corpus").join(program)).unwrap_or_else(|why| panic!("{program}: {why}"));
        passes_the_linter(app, PRINTER.app(&lir, app).unwrap_or_else(|ds| panic!("{ds:?}")));
    }
}

/// What nobody but an author can mend is no fault of the project: it passes its own `bin/check`.
#[test]
fn a_program_that_says_things_twice_passes_as_it_is_printed() {
    let program = root().join("src/corpus/lines-that-decide-nothing");
    let lir = lowered(&program).unwrap_or_else(|why| panic!("{why}"));
    let files = || PRINTER.tests(&lir, &TestsMode::default()).unwrap_or_else(|ds| panic!("{ds:?}"));
    linted("odd", files()).unwrap_or_else(|said| panic!("{said}"));
    let said = linted("odd", with_nothing_off(files())).expect_err("clippy says so when it is asked");
    for lint in [
        "almost_swapped",
        "confusable_idents",
        "doc_suspicious_footnotes",
        "eq_op",
        "ifs_same_cond",
        "mixed_script_confusables",
        "reversed_empty_ranges",
        "uncommon_codepoints",
        "vec_init_then_push",
        "while_immutable_condition",
    ] {
        assert!(said.contains(lint), "{lint} is off for nothing:\n{said}");
    }
}

/// The files of a project, or of a batch, in which a `src/lib.rs` switches nothing off but how wide a function and how
/// deep a type may be, which its author chooses: what is asked of the printer.
fn with_nothing_off(mut files: Vec<OutFile>) -> Vec<OutFile> {
    let mut off = 0;
    for f in files.iter_mut().filter(|f| f.path.ends_with("src/lib.rs")) {
        let text = String::from_utf8_lossy(&f.bytes).into_owned();
        let Some(from) = text.find("#![allow") else { continue };
        let Some(to) = text.find("pub mod") else { panic!("{text}") };
        let shape = "#![allow(clippy::too_many_arguments, clippy::type_complexity)]\n";
        f.bytes = [&text[..from], shape, &text[to..]].concat().into_bytes();
        off += 1;
    }
    assert!(off > 0, "none of these switches a lint off");
    files
}

fn passes_the_linter(name: &str, files: Vec<OutFile>) {
    linted(name, with_nothing_off(files)).unwrap_or_else(|said| panic!("{name}: {said}"));
}

/// Clippy of a project, every warning an error; what it says against it.
fn linted(name: &str, files: Vec<OutFile>) -> Result<(), String> {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    write_workspace(&dir, files);
    let mut run = Command::new(env!("CARGO"));
    run.args(["clippy", "--quiet", "--offline", "--workspace", "--all-targets", "--", "-D", "warnings"]);
    let out = run.current_dir(&dir).env("CARGO_TARGET_DIR", dir.join("target")).output();
    let out = out.unwrap_or_else(|e| panic!("{e}"));
    if out.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&out.stderr).into_owned()) }
}

#[test]
fn a_name_of_the_program_is_no_use_of_the_runtimes() {
    let text = "type Bound = Check(no: Int) | Param;
state law: Int = 0;
rule claim(no: Int) = { law = no; }
fn program(b: Bound) -> Int = match b { Check(no) => no; Param => 0; }
law claimed(t: Trace[claim]) = t.steps.all(it.event.is(claim(_)));
";
    let files = PRINTER.tests(&source("demo", text), &TestsMode::default()).unwrap_or_else(|ds| panic!("{ds:?}"));
    for f in files.iter().filter(|f| !f.path.starts_with("src/rt") && f.path.ends_with(".rs")) {
        let body = String::from_utf8_lossy(&f.bytes);
        let imported = body.lines().filter(|l| l.starts_with("use ")).collect::<Vec<_>>().join("\n");
        for name in ["Claim", "Param"] {
            assert!(!imported.contains(name), "{}: {imported}", f.path);
        }
    }
}

#[test]
fn a_question_is_asked_as_rust_asks_it() {
    let printed = module(&source("demo", ASKED), "demo");
    for (name, asked) in [
        ("low", "if !(1..=5).contains(&n)"),
        ("inside", "Ok(t && (1..5).contains(&n))"),
        ("asks", "Ok(verb == \"ask\")"),
        ("chained", "Ok((1..=5).contains(&n) || (lo <= n && n < 9))"),
        ("fallen", "m_.get(k).copied().unwrap_or(least)"),
        ("denied", "Ok((n >= 5, n <= 3 || n >= 5, !(n >= 5 && !t), n != 3))"),
        ("first_big", "loop {"),
        ("counted", "        i += 1;\n"),
        ("counted", "    k *= 8;\n"),
        ("see", "if n > 0 && n != m.world.seen {"),
        ("how", "} else if a > b {"),
        ("some_of", "}\n    Err(rt::fail(\"Absent\", vec![]))"),
        ("letters", "(\"a\"..=LAST).contains(&c)"),
        ("of_size", "Ok(1 <= rt::int::count(xs.len()) && rt::int::count(xs.len()) <= 3)"),
    ] {
        let body = function(&printed, name);
        assert!(body.contains(asked), "{name}: no `{asked}` in\n{body}");
    }
}

#[test]
fn what_is_lent_is_not_copied() {
    let text = "type Row(name: Text, cells: List[Int]);
const rows: List[Row] = [Row(\"a\", [1])];
fn cell(row: Row, i: Int) -> Int = row.cells[i];
fn first(all: List[Row]) -> Int = cell(all[0], 0) + cell(rows[0], 0);
fn wide(all: List[Row]) -> Int = all.filter(it.cells.size > 1).size;
";
    let printed = module(&source("demo", text), "demo");
    for (name, called) in [("cell", "at(&row.cells, i)"), ("first", "at(rows()?, 0)"), ("wide", "|it: &Row|")] {
        let body = function(&printed, name);
        assert!(body.contains(called) && !body.contains("clone") && !body.contains("to_owned"), "{body}");
    }
}

#[test]
fn a_batch_shares_one_runtime_whatever_its_programs() {
    let (a, b) = (source("demo", STEPS), source("demo", "pub fn one() -> Int = 1;\n"));
    let shared = |programs: &[(&str, &Lir)]| {
        let files = PRINTER.batch(programs).unwrap_or_else(|ds| panic!("{ds:?}"));
        let own = |f: &OutFile| programs.iter().any(|(name, _)| f.path.starts_with(&format!("{name}/")));
        let (own, shared): (Vec<_>, Vec<_>) = files.into_iter().partition(own);
        assert!(own.iter().all(|f| !f.path.contains("/rt/")), "a runtime of its own");
        shared
    };
    let both = shared(&[("a", &a), ("b", &b)]);
    assert_eq!(both, shared(&[("b", &b)]));
    for file in ["budget.rs", "exact.rs"] {
        assert_eq!(both.iter().filter(|f| f.path.ends_with(file)).count(), 1, "{file}");
    }
    for taken in ["rt", "bin", "target", "../a", ""] {
        assert!(PRINTER.batch(&[(taken, &b)]).is_err(), "{taken:?}");
    }
}

#[test]
fn an_app_checks_what_comes_from_outside_and_says_what_it_writes() {
    let p = root().join("pocs/todo-app/src");
    let Ok(lir) = lowered(&p) else { panic_at(&p, None) };
    let Ok(files) = PRINTER.app(&lir, "TodoRust") else { panic_at(&p, None) };
    let manifest = text(&files, "src/manifest.rs").unwrap_or_default();
    // A record is checked field by field where it is read from data, and by nothing after that.
    let title = manifest.find("title: AsData::from_data").map(|at| &manifest[at..at + 160]);
    assert!(title.is_some_and(|t| t.contains("crate::conform::title(v)")), "{title:?}");
    let writes = |rule: &str| {
        let at = manifest.find(&format!("qualified: {rule:?}"))?;
        manifest[at..].split("writes: ").nth(1)?.split(',').next()
    };
    assert_eq!((writes("todo.board.add"), writes("todo.board.list")), (Some("true"), Some("false")));
    // Where a declaration is written does not say where the build ran.
    let provenance = text(&files, "provenance.json").unwrap_or_default();
    assert!(provenance.contains("\"origin\":\"todo/board.slg:"), "{}", &provenance[..300]);
}

#[test]
fn an_executable_is_a_file_of_its_own() {
    let refusal = |bin: &str| match PRINTER.app(&todo_with(bin, ""), "TodoRust") {
        Ok(_) => panic!("{bin} is taken"),
        Err(ds) => ds.iter().map(|d| d.message.clone()).collect::<String>(),
    };
    assert!(refusal("checks").contains("`checks`"), "{}", refusal("checks"));
    // It names a file in the project's build directory, nothing outside it.
    assert!(refusal("../todo").contains("../todo"), "{}", refusal("../todo"));
    // Cargo would write what it built the project of over it.
    assert!(refusal("checks.d").contains("`checks.d`"), "{}", refusal("checks.d"));
    // Cargo takes no `.` in its name.
    let files = PRINTER.app(&todo_with("to.do", ""), "TodoRust").unwrap_or_else(|ds| panic!("{ds:?}"));
    assert!(text(&files, "Cargo.toml").is_some_and(|t| t.contains("[[bin]]\nname = \"to-do\"\n")));
    let build = text(&files, "bin/build").unwrap_or_default();
    assert!(build.ends_with("\nln -f target/release/to-do target/release/to.do\n"), "{build}");
}

#[test]
fn what_a_foreign_body_gives_is_checked() {
    let more = "pub type Digit = Int where 0 <= self < 10;\n\
                pub fn digit(n: Int) -> Digit = foreign rust \"cli#digit\";\n\
                pub fn plain(n: Int) -> Int = foreign rust \"cli#plain\";\n\
                @pre(n > 0)\n@post(result > old(n))\n\
                pub fn more(n: Int) -> Int = foreign rust \"cli#more\";\n";
    let files = PRINTER.app(&todo_with("todo", more), "TodoRust").unwrap_or_else(|ds| panic!("{ds:?}"));
    let printed = text(&files, "src/todo/more.rs").unwrap_or_default();
    for (name, checked) in [("digit", true), ("plain", false)] {
        let body = function(printed, name);
        assert!(body.contains(&format!("crate::libs::cli::call({:?}", name)), "{body}");
        assert_eq!(body.contains("crate::conform::"), checked, "{body}");
    }
    let more = function(printed, "more");
    let order =
        ["contract::pre(n > 0", "let tmp_old1: Int = n;", "let result: Int = ", "contract::post(result > tmp_old1"];
    let places: Vec<Option<usize>> = order.iter().map(|part| more.find(part)).collect();
    assert!(places.is_sorted() && places.iter().all(Option::is_some), "{places:?} in {more}");
}

const COUNTED: &str = r"
const START: Time = 90s;

state due: Time = START;
state seen: Map[Time, Int] = Map(90s -> 2);

pub fn moved(a: u8, n: 0..=7) -> (u8, u8) = (a shl 3, a shr n);

rule times() -> Int = seen[due] else 0;

test a_wait_and_none_is_a_wait(wait: Time) = {
  assert wait + 0s == wait;
}
";

#[test]
fn numbers_are_moved_and_drawn_by_what_they_are() {
    let lir = source("demo", COUNTED);
    let printed = module(&lir, "demo");
    let files = PRINTER.tests(&lir, &TestsMode::default()).unwrap_or_else(|ds| panic!("{ds:?}"));
    // A distance that is written is known to be one; another is asked.
    let moved = function(&printed, "moved");
    assert!(moved.contains("a << 3") && moved.contains("a >> rt::word::shift(n, 8)?"), "{moved}");
    // Two parts of the world are looked at where they are.
    let times = function(&printed, "times");
    assert!(times.contains("m.world.seen.get(&m.world.due).copied()"), "{times}");
    // Only what the program draws has its draws.
    let has = |name: &str| files.iter().any(|f| f.path == format!("src/rt/{name}.rs"));
    assert!(has("draw_time") && !has("draw_amount") && !has("draw_float"));
}

const SENT: &str = r#"
@uses(post.write, post.read)
handler post {
  @uses(post.write)
  rule send(to: Text);

  @uses(post.write)
  rule forget(to: Text);

  test sent -> List[Text];
}

handler Kept(sent: mut List[Text] = []) = {
  post.send(to) -> sent.push(to);
  post.forget(_) -> ();
  post.sent -> sent;
}

handler Late(by: Int, sent: mut List[Text] = []) = {
  post.send(to) -> sent.push("{to} {by}");
  post.forget(_) -> ();
  post.sent -> sent;
}

@uses(post.write)
rule lose(to: Text) = {
  post.send("{to}, who never hears of it");
  fail Lost(to);
}

@uses(post.write)
rule both(to: Text) = {
  lose(to) else ();
  post.send(to);
}

test nothing_is_kept_of_a_failure = {
  both("ana");
  assert post.sent == ["ana"];
}

@given(Late(by: 3))
test another_answers = {
  both("ana");
  assert post.sent == ["ana 3"];
}
"#;

#[test]
fn a_pretend_answers_with_what_it_is_told() {
    let lir = source("demo", SENT);
    let machine = module(&lir, "machine");
    // Its own name is nobody else's: this one is told a `by`.
    let send = function(&machine, "post_send");
    assert!(send.contains("Post::Late(by_2) => {") && send.contains("let by = by_2.by;"), "{send}");
    assert!(send.contains("m.set_post(Post::Late(Late { sent, ..by_2 }));"), "{send}");
    // An arm has its statements as they are, then writes what it changed.
    let kept = "sent.push(to.clone());\n            m.set_post(Post::Kept(Kept { sent }));";
    assert!(send.contains(kept), "{send}");
    assert!(module(&lir, "checks").contains("Given::Answer(0, given_1_0)"));
}

const BANK: &str = r"
type Refused(by: Option[Int]);

fn take(n: Int) -> Int = if n > 0 then n else fail Refused(if n == 0 then none else Some(n));

pub fn who(n: Int) -> Int = match try_call(take(n)) {
  Ok(m) => m;
  Err(Refused(Some(by))) => by * 10;
  Err(_) => 100;
}
";

const GATE: &str = r#"
type Refused(n: Int, at: (Int, Text));

fn pass(n: Int) -> Int = if n > 0 then n else fail Refused(n, (n, "gate"));

pub fn asked(n: Int) -> Int = match try_call(pass(n)) {
  Ok(_) => 0;
  Err(Refused(_, (-1, _))) => 50;
  Err(Refused(m, _)) => m;
  Err(_) => 100;
}
"#;

#[test]
fn a_pattern_reads_each_datum_by_its_own_type() {
    let two = [("bank", BANK), ("gate", GATE)].map(|(m, text)| (m.into(), format!("{m}.slg"), text.to_string()));
    let lir = sources(two.to_vec(), &LibPath::from_env());
    // Each module has a record of this name, and a pattern goes by its own.
    let (bank, gate) = (module(&lir, "bank"), module(&lir, "gate"));
    assert!(function(&bank, "who").contains(".datum::<Opt<Int>>(0)"), "{bank}");
    let asked = function(&gate, "asked");
    assert!(asked.contains(".datum::<(Int, String)>(1)") && asked.contains(".datum::<Int>(0)"), "{asked}");
    assert!(gate.contains("rt::datum::<Int>(n)") && gate.contains("rt::datum::<(Int, String)>("), "{gate}");
}

const KEPT: &str = r#"
type Row(name: Text, cells: List[Int]);
type Pair(a: Row, b: Row);
type Seen(all: Option[Row], one: Row);

fn grown(r: Row) -> Row = {
  var cells = r.cells;
  cells.push(1);
  return Row(r.name, cells);
}

fn twice(r: Row) -> Pair = {
  let row = grown(r);
  return Pair(row, row);
}

fn renamed(r: Row) -> Row = {
  let row = grown(r);
  return Row("{row.name}!", row.cells);
}

fn look(r: Row, n: Int) -> Option[Row] = if n > 0 then Some(grown(r)) else none;

fn seen(r: Row, n: Int) -> Option[Seen] = {
  let got = look(r, n);
  match got {
    Some(one) => { return Some(Seen(got, one)); }
    none => { return none; }
  }
}

fn all_of(r: Row, n: Int) -> List[Row] = {
  var out: List[Row] = [];
  let row = grown(r);
  for i in 0..<n {
    out.push(row);
  }
  let last = grown(row);
  if n > 3 { return [last]; }
  out.push(last);
  return out;
}

fn or_else(r: Row, n: Int) -> Row = {
  let row = grown(r);
  let other = look(row, n) else row;
  return other;
}

fn changed(r: Row, n: Int) -> List[Row] = {
  let row = grown(r);
  let names = [1, 2].map(it + row.cells.size + n);
  return [row.with(cells: names), row];
}

test a_copy_is_no_part_of_another = {
  let r = Row("a", [7]);
  assert twice(r) == Pair(Row("a", [7, 1]), Row("a", [7, 1]));
  assert renamed(r) == Row("a!", [7, 1]);
  assert seen(r, 0) == none and seen(r, 1) == Some(Seen(Some(Row("a", [7, 1])), Row("a", [7, 1])));
  assert all_of(r, 2).size == 3 and all_of(r, 4) == [Row("a", [7, 1, 1])];
  assert or_else(r, 0) == Row("a", [7, 1]) and or_else(r, 1) == Row("a", [7, 1, 1]);
  assert changed(r, 1) == [Row("a", [4, 5]), Row("a", [7, 1])];
}
"#;

#[test]
fn a_last_read_gives_the_value_and_no_other_does() {
    let printed = module(&source("demo", KEPT), "demo");
    let shown = [
        // The first of two keeps a copy, the last one takes the value, or the part it reads.
        ("twice", "Pair { a: row.clone(), b: row }"),
        ("renamed", "cells: row.cells,"),
        // A loop may come by again; after it, and on the way out before it, the read is the last.
        ("all_of", "out.push(row.clone());"),
        ("all_of", "return Ok(vec![last]);"),
        ("all_of", "out.push(last);"),
        // `one` is a part of `got`, which is there as long as it.
        ("seen", "all: got.clone(),"),
        // A function that runs later has read it before.
        ("changed", "Ok(vec![tmp1, row])"),
        // The fallback comes when the value is known not to be there.
        ("or_else", "Opt::None => row,"),
    ];
    for (name, text) in shown {
        assert!(function(&printed, name).contains(text), "{name}: no `{text}` in\n{}", function(&printed, name));
    }
}

const LEFT_OUT: &str = r#"
fn thrice(f: (Int, Text, Bool) -> Int) -> Int = f(1, "a", true);

type Few = 0..=100;

fn third(_: Few, _: Few, n: Int) -> Int = n;

fn skipped(xs: List[Int]) -> Int = xs.fold(0, (_, _) => 1) + thrice((a, _, _) => a);

// What a fold begins with is a function, and the one that it goes on with is another.
fn begun(xs: List[Int]) -> List[Int] = xs.filter([7, 8].fold(n => n > 1, (f, _) => f));

state sold: Int = 0;

@uses(sold.write)
rule sell(_: Int, _: Text, n: Int) = {
  for _ in 0..<2 {
    sold = n;
  }
}

law kept(t: Trace[sell]) = t.steps.all(s => s.event.is(sell(_, _, _)));
"#;

#[test]
fn a_parameter_left_out_is_left_out() {
    let lir = source("demo", LEFT_OUT);
    let printed = module(&lir, "demo");
    // Nothing reads what a lambda leaves out; what a declaration does, its callers and its traces name.
    let skipped = function(&printed, "skipped");
    assert!(skipped.contains("|_: Int, _: &Int|") && skipped.contains("(a, _, _): (Int, String, bool)"), "{skipped}");
    let third = function(&printed, "third");
    assert!(third.contains("few(&left_out)?") && third.contains("few(&left_out_2)?"), "{third}");
    let machine = module(&lir, "machine");
    assert!(machine.contains("Sell { left_out: Int, left_out_2: String, n: Int },"), "{machine}");
}

const LOWER: &str = r#"
use cli;
use control;

@period(10ms)
pub controller Lower(n: Int) -> Int = n - 1;

fn lower(n: Int) -> Int = Lower(n) - 1;

@on(cli("lower"))
@uses(out.write)
pub rule lowered(n: Int) = { out.line("{lower(n)}"); }

@target(rust)
@bin("lower")
app Lowers(rules: [lowered]);
"#;

#[test]
fn an_app_calls_a_kind_by_the_name_of_a_function_and_takes_a_reply_of_nothing_as_data() {
    let program = vec![("demo".into(), "demo.slg".into(), LOWER.to_string())];
    let lir = sources(program, &LibPath::for_project(&root().join("pocs/todo-app/src")));
    let files = PRINTER.app(&lir, "Lowers").unwrap_or_else(|ds| panic!("{ds:?}"));
    let file = |path: &str| text(&files, path).unwrap_or_else(|| panic!("no {path}"));
    assert!(function(file("src/demo.rs"), "lower_2").contains("rt::int::sub(n, 1)"), "{}", file("src/demo.rs"));
    assert!(function(file("src/demo.rs"), "lower").contains("lower_2(n)?"), "{}", file("src/demo.rs"));
    let manifest = file("src/manifest.rs");
    let import = manifest.lines().find(|l| l.starts_with("use crate::rt::data")).unwrap_or_default();
    assert!(import.contains("AsData"), "{manifest}");
}

const LEVEL: &str = r#"
use control;

pub type Seen(last: Int = 0);

@period(10ms)
pub controller Level(n: Int, m: Seen = Seen()) -> (Int, Seen) = (n - m.last, Seen(n));

test two_samples = { assert Level.sample(3) == Level(3); assert Level.sample(5) == Level(5, m: Seen(3)); }
"#;

#[test]
fn what_a_kind_remembers_is_a_field_like_any_other() {
    let program = vec![("demo".into(), "demo.slg".into(), LEVEL.to_string())];
    let lir = sources(program, &LibPath::for_project(&root().join("pocs/todo-app/src")));
    let machine = module(&lir, "machine");
    assert!(machine.contains("pub level_kept_m: crate::demo::Seen,") && !machine.contains("Level_"), "{machine}");
}
