//! Whoever does what the edits say, and nothing else, arrives. An edit that leads astray costs more than none, so a row is
//! never made to fit an edit: the edit is.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_cache::Store;
use spec_lang_diag::Diag;
use spec_lang_testing::Config;
use spec_lang_verbs::{Overlay, Project};
use std::path::{Path, PathBuf};

/// What each text may name.
const STATES: &str = "state stock: Map[Text, Int];\nstate sold: List[Int];\n";

/// A text as somebody writes it who knows another language, what it is when no error has an edit any more, and the code of
/// the error that is then left to its author: none, if the program checks. What only the author can say is a hole, `?on_rest`.
#[rustfmt::skip]
const ROWS: &[(&str, &str, &str)] = &[
    // Declarations.
    ("struct Cup { size: i32, milk: bool }", "type Cup(size: i32, milk: Bool);", ""),
    ("export interface Cup { size: number; milk?: boolean }", "pub type Cup(size: Int, milk: Option[Bool]);", ""),
    ("type Cup = { size: number; milk: boolean };", "type Cup(size: Int, milk: Bool);", ""),
    ("class Cup { size: Int }", "type Cup(size: Int);", ""),
    ("enum Size { Small, Large }", "type Size = Small | Large;", ""),
    ("type Cup(size: Int; milk: Bool);", "type Cup(size: Int, milk: Bool);", ""),
    ("let limit = 5;", "const limit = 5;", ""),
    ("var limit = 5;", "state limit: Int = 5;", ""),
    ("limit = 5;", "state limit: Int = 5;", ""),
    ("static mut LIMIT: i32 = 5;", "state LIMIT: i32 = 5;", ""),
    ("state name = 'a';", "state name: Text = \"a\";", ""),
    ("const patience: Time = 5 minutes;", "const patience: Time = 5min;", ""),
    ("const LIMITS = {\"a\": 1, \"b\": 2};", "const LIMITS = Map(\"a\" -> 1, \"b\" -> 2);", ""),
    ("def f(n: int) -> int = n;", "fn f(n: Int) -> Int = n;", ""),
    ("function f(n: number): number { return n; }", "fn f(n: Int) -> Int = { return n; }", ""),
    ("fn f(n: i32) -> i32 { n + 1 }", "fn f(n: i32) -> i32 = { return n + 1; }", ""),
    ("pub fn f(n: Int) = n + 1;", "pub fn f(n: Int) -> Int = n + 1;", ""),
    ("test \"adds one\" { assert 1 + 1 == 2; }", "test adds_one = { assert 1 + 1 == 2; }", ""),
    // Types.
    ("fn f(xs: Vec<i64>) -> Int = xs.len();", "fn f(xs: List[i64]) -> Int = xs.size;", ""),
    ("fn f(xs: Int[]) -> Int = xs.length;", "fn f(xs: List[Int]) -> Int = xs.size;", ""),
    ("fn f(xs: [Int]) -> Int = xs.count();", "fn f(xs: List[Int]) -> Int = xs.size;", ""),
    ("fn f(xs: &[Int]) -> Int = xs.size;", "fn f(xs: List[Int]) -> Int = xs.size;", ""),
    ("fn f(t: &str) -> Text = t;", "fn f(t: Text) -> Text = t;", ""),
    ("fn f(n: Int?) -> Bool = n == null;", "fn f(n: Option[Int]) -> Bool = n == none;", ""),
    // Values.
    ("fn f(n: Int) -> Int = n ** 2;", "fn f(n: Int) -> Int = n ^ 2;", ""),
    ("fn f(n: Int) -> Int = n % 2;", "fn f(n: Int) -> Int = n mod 2;", ""),
    ("fn f(n: Int) -> Int = n / 2;", "fn f(n: Int) -> Int = n / 2;", "E-OPEN"),
    ("fn f(n: Int) -> Bool = n !== 0 && !(n === 1);", "fn f(n: Int) -> Bool = n != 0 and not (n == 1);", ""),
    ("fn f(a: Int, b: Int) -> Int = a > b ? a : b;", "fn f(a: Int, b: Int) -> Int = if a > b then a else b;", ""),
    ("fn f(n: Int) -> Int = if n > 0 { 1 } else { 2 };", "fn f(n: Int) -> Int = if n > 0 then 1 else 2;", ""),
    ("fn f(n: Int) -> Int = Math.max(n, 1);", "fn f(n: Int) -> Int = n.max(1);", ""),
    ("fn f(n: Int) -> Float = float(n);", "fn f(n: Int) -> Float = n.float;", ""),
    ("fn f(n: Int) -> Float = n as f64;", "fn f(n: Int) -> Float = n.float;", ""),
    ("fn f(t: Text) -> Int = int(t);", "fn f(t: Text) -> Int = int(t);", "E-NAME-UNKNOWN"),
    ("fn f(n: Int) -> Text = str(n);", "fn f(n: Int) -> Text = \"{n}\";", ""),
    ("fn f(n: Int) -> Text = f\"n is {n}\";", "fn f(n: Int) -> Text = \"n is {n}\";", ""),
    ("fn f(n: Int) -> Text = `n is ${n}`;", "fn f(n: Int) -> Text = \"n is {n}\";", ""),
    ("fn f(n: Int) -> Text = \"n is \" + n + \"!\";", "fn f(n: Int) -> Text = \"n is {n}!\";", ""),
    ("fn f(xs: List[Text]) -> Text = \"{xs.join(\", \")}\";", "fn f(xs: List[Text]) -> Text = { let part = xs.join(\", \"); return \"{part}\"; }", ""),
    ("rule f(k: Text) = { let line = \"{stock[\"a\"]} of {k}\"; stock[line] = 1; }", "rule f(k: Text) = { let part = stock[\"a\"]; let line = \"{part} of {k}\"; stock[line] = 1; }", ""),
    ("fn f(b: Bool) -> Text = \"it is {if b then \"so\" else \"not\"}\";", "fn f(b: Bool) -> Text = { let part = if b then \"so\" else \"not\"; return \"it is {part}\"; }", ""),
    ("fn f(t: Text) -> Bool = t.isEmpty();", "fn f(t: Text) -> Bool = t.size == 0;", ""),
    ("fn f(n: Option[Int]) -> Int = n ?? 0;", "fn f(n: Option[Int]) -> Int = n else 0;", ""),
    ("fn f(n: Option[Int]) -> Bool = n.is_some();", "fn f(n: Option[Int]) -> Bool = n.is(Some(_));", ""),
    ("fn f() -> (Int, Int) = { return 1, 2; }", "fn f() -> (Int, Int) = { return (1, 2); }", ""),
    // What other languages have, and this one does not.
    ("fn f(grid: Map[(Int, Int), Int]) -> Int = grid[1, 2];", "fn f(grid: Map[(Int, Int), Int]) -> Int = grid[(1, 2)];", ""),
    ("type P(x: Int, y: Int); fn f() -> P = (x: 1, y: 2);", "type P(x: Int, y: Int); fn f() -> P = P(x: 1, y: 2);", ""),
    ("type Size = \"small\" | \"in progress\";", "type Size = Small | InProgress;", ""),
    ("type Any = Int | Text;", "type Any = OfInt(value: Int) | OfText(value: Text);", ""),
    ("type Small(n: Int); type Big(n: Int); type Any = Small | Big;", "type Small(n: Int); type Big(n: Int); type Any = OfSmall(value: Small) | OfBig(value: Big);", ""),
    ("type Row = 1..=3 | 7..=9;", "type Row = Int where self in 1..=3 or self in 7..=9;", ""),
    ("fn top() -> Int = 3; type Row = 1..=top();", "fn top() -> Int = 3; type Row = Int where self >= 1 and self <= top();", ""),
    ("fn f(t: Text | none) -> Bool = t == none;", "fn f(t: Option[Text]) -> Bool = t == none;", ""),
    ("fn f(n: Int[m]) -> Int[m] = n;", "fn f(n: Float[m]) -> Float[m] = n;", ""),
    ("fn f[T: Ord](xs: List[T]) -> Int = xs.size;", "fn f[T](xs: List[T]) -> Int = xs.size;", ""),
    ("const t: Text = \"it\\'s\\x20\\u0041\\033[0m\";", "const t: Text = \"it's A\\u{1B}[0m\";", ""),
    ("const u: Url = url\"https://a.example/?q=a\\b\";", "const u: Url = url\"https://a.example/?q=a%5Cb\";", ""),
    ("rule f(n: Int) = { if n > 1 { fail \"too many\"; } sold.push(n); }", "rule f(n: Int) = { if n > 1 { fail TooMany; } sold.push(n); }", ""),
    ("rule f(n: Int) = { if n > 3 { fail Taken(n); } sold.push(n); } rule g(n: Int) -> Int = match try_call(f(n)) { Err(Taken(by)) => by; _ => 0; }", "rule f(n: Int) = { if n > 3 { fail Taken(n); } sold.push(n); } type Taken(n: Int);\n\nrule g(n: Int) -> Int = match try_call(f(n)) { Err(Taken(by)) => by; _ => 0; }", ""),
    ("@why(\"kept {n} days\") rule f(n: Int) = { sold.push(n); }", "@why(\"kept \\{n} days\") rule f(n: Int) = { sold.push(n); }", ""),
    // What is kept for a later version.
    ("fn next(n: Int) -> Int;", "fn next(n: Int) -> Int = ?next;", ""),
    ("state seen: Replicated[Int, causal] = 0;", "state seen: Int = 0;", ""),
    ("rule sell(n: Int) = { sold.push(n); } @pre(n > 0) task f(n: Int) = { sell(n); }", "rule sell(n: Int) = { sold.push(n); } @guard(n > 0 else Refused) task f(n: Int) = { sell(n); }", ""),
    ("@assume(\"one at a time\") rule f(n: Int) = { sold.push(n); }", "@why(\"one at a time\") rule f(n: Int) = { sold.push(n); }", ""),
    // Lists and maps.
    ("fn f(xs: List[Int]) -> Int = len(xs);", "fn f(xs: List[Int]) -> Int = xs.size;", ""),
    ("fn f(xs: List[Int]) -> Int = sum(xs);", "fn f(xs: List[Int]) -> Int = xs.sum();", ""),
    ("fn f(xs: List[Int]) -> List[Int] = xs[1:3];", "fn f(xs: List[Int]) -> List[Int] = xs.drop(1).take(2);", ""),
    ("fn f(xs: List[Int]) -> List[Int] = [...xs, 1];", "fn f(xs: List[Int]) -> List[Int] = xs + [1];", ""),
    ("fn f(xs: List[Int]) -> List[Int] = [x * 2 for x in xs];", "fn f(xs: List[Int]) -> List[Int] = xs.map(x => x * 2);", ""),
    ("fn f(xs: List[Int]) -> Int = xs.iter().filter(|x| x > 1).count();", "fn f(xs: List[Int]) -> Int = xs.filter(x => x > 1).size;", ""),
    ("fn f(xs: List[Int]) -> Int = xs.filter(x -> x > 1).size;", "fn f(xs: List[Int]) -> Int = xs.filter(x => x > 1).size;", ""),
    ("fn f(xs: List[Int]) -> Int = xs.reduce((a, b) => a + b);", "fn f(xs: List[Int]) -> Int = xs.reduce((a, b) => a + b);", "E-TYPE-MISMATCH"),
    ("fn f(xs: List[Int]) -> Text = xs.join(\", \");", "fn f(xs: List[Int]) -> Text = xs.map(\"{it}\").join(\", \");", ""),
    ("fn f(m: Map[Text, Int]) -> Bool = m.has(\"a\");", "fn f(m: Map[Text, Int]) -> Bool = \"a\" in m;", ""),
    ("fn f(m: Map[Text, Int]) -> Int = m.get(\"a\", 0);", "fn f(m: Map[Text, Int]) -> Int = (m.get(\"a\") else 0);", ""),
    ("fn f(xs: List[Int]) -> Option[Int] = xs.first;", "fn f(xs: List[Int]) -> Option[Int] = xs.get(0);", ""),
    ("fn f(xs: List[Int]) -> Option[Int] = xs.filter(it > 1).first;", "fn f(xs: List[Int]) -> Option[Int] = xs.find(it > 1);", ""),
    ("type P(first: Int); fn f(p: P) -> Option[Int] = p.first;", "type P(first: Int); fn f(p: P) -> Option[Int] = Some(p.first);", ""),
    // The time.
    ("fn late () -> Time = now(); test t = { assert late() == now(); }", "fn late (at: Time) -> Time = at; test t = { assert late(now()) == now(); }", ""),
    ("fn late(n: Int) -> Time = now(); test t = { assert late(1,) == now(); }", "fn late(n: Int, at: Time) -> Time = at; test t = { assert late(1, at: now()) == now(); }", ""),
    // Bodies.
    ("rule f(n: Int) { sold.append(n) }", "rule f(n: Int) = { sold.push(n); }", ""),
    ("rule f(n: Int) = sold.push(n);", "rule f(n: Int) = { sold.push(n); }", ""),
    ("rule f(k: Text) = { stock.set(k, 1); }", "rule f(k: Text) = { stock[k] = 1; }", ""),
    ("rule f(n: Int) = { sold[0] += n; }", "rule f(n: Int) = { sold[0] = sold[0] + n; }", ""),
    ("rule f(n: Int) = { x = n * 2; sold.push(x); }", "rule f(n: Int) = { let x = n * 2; sold.push(x); }", ""),
    ("rule f(n: Int) = { const x = n * 2; sold.push(x); }", "rule f(n: Int) = { let x = n * 2; sold.push(x); }", ""),
    ("rule f() = { let mut n = 1; n = 2; sold.push(n); }", "rule f() = { var n = 1; n = 2; sold.push(n); }", ""),
    ("rule f() = { let n = 1; n = 2; sold.push(n); }", "rule f() = { var n = 1; n = 2; sold.push(n); }", ""),
    ("rule f(n: Int) = { if (n > 0) sold.push(n); }", "rule f(n: Int) = { if (n > 0) { sold.push(n); } }", ""),
    ("rule f(n: Int) = { if n < 0 { throw Bad; } sold.push(n); }", "rule f(n: Int) = { if n < 0 { fail Bad; } sold.push(n); }", ""),
    ("rule f(n: Int) = { for i in range(n) { sold.push(i); } }", "rule f(n: Int) = { for i in 0..<n { sold.push(i); } }", ""),
    ("rule f(xs: List[Int]) = { for (const x of xs) { sold.push(x); } }", "rule f(xs: List[Int]) = { for x in xs { sold.push(x); } }", ""),
    ("rule f(n: Int) = { switch n { case 1: sold.push(1); } }", "rule f(n: Int) = { match n { 1 => { sold.push(1); } _ => ?on_rest; } }", ""),
    ("fn f(n: Int) -> Int = match n { 0 => 1, _ => 2 }", "fn f(n: Int) -> Int = match n { 0 => 1; _ => 2; }", ""),
    ("fn f(n: Int) -> Int = match n { 0 => return 1; _ => return 2; }", "fn f(n: Int) -> Int = match n { 0 => { return 1; } _ => { return 2; } }", ""),
    ("@guard(n > 0) rule f(n: Int) = { sold.push(n); }", "@guard(n > 0 else Refused) rule f(n: Int) = { sold.push(n); }", ""),
    // Checks.
    ("rule f() -> Int = { return 1; } test t = { assert_eq!(f(), 1); }", "rule f() -> Int = { return 1; } test t = { assert f() == 1; }", ""),
    ("test t = { assert sold.size == 0, \"empty\"; }", "test t = { assert sold.size == 0; }", ""),
    ("rule f() = { fail No; } test t = { assert f() == fail No; }", "rule f() = { fail No; } test t = { f() -> fail No; }", ""),
    ("rule f() = { sold.push(1); } law l(t: Trace) = t.states.all(s => s.sold.length < 1000);", "rule f() = { sold.push(1); } law l(t: Trace[f]) = t.states.all(s => s.sold.size < 1000);", ""),
];

fn errors(project: &Project, text: &str) -> Vec<Diag> {
    let edits = Overlay::from([(PathBuf::from("main.slg"), Some(text.to_string()))]);
    match project.check_and_advise(&edits, Config { jobs: 1, ..Config::default() }, &Store::Off) {
        Ok(_) => Vec::new(),
        Err(stopped) => stopped.errors().to_vec(),
    }
}

/// `text` with what the first error offers that offers something, or nothing if none does.
fn mended(text: &str, errors: &[Diag]) -> Option<String> {
    let mut edits = errors.iter().map(|d| &d.edits).find(|edits| !edits.is_empty())?.clone();
    edits.sort_by_key(|e| (e.span.lo, e.span.hi));
    let mut text = text.to_string();
    edits.iter().rev().for_each(|e| text.replace_range(e.span.lo as usize..e.span.hi as usize, &e.text));
    Some(text)
}

#[test]
fn the_edits_lead_to_a_program_that_checks() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("followed");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.slg"), STATES).unwrap();
    let project = Project::open(&dir).unwrap();
    let mut astray = Vec::new();
    for (written, arrives, left) in ROWS {
        let mut text = format!("{STATES}{written}\n");
        let mut said = errors(&project, &text);
        for _ in 0..12 {
            let Some(next) = mended(&text, &said) else { break };
            text = next;
            said = errors(&project, &text);
        }
        let (now, code) = (text.strip_prefix(STATES).unwrap_or(&text).trim_end(), said.first().map_or("", |d| d.code));
        if (now, code) != (*arrives, *left) {
            let said: Vec<&str> = said.iter().map(|d| d.message.as_str()).collect();
            astray.push(format!("{written}\n  is    {now}\n  not   {arrives}\n  {code} {said:?}, not {left:?}"));
        }
    }
    assert!(astray.is_empty(), "{} of {} lead astray:\n{}", astray.len(), ROWS.len(), astray.join("\n"));
}
