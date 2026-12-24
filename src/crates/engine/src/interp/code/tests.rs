//! Closures against the tree, over every number of steps and every depth that ends a call early.

use super::super::Interp;
use crate::error::{Halt, Halted};
use crate::eval::Env;
use crate::value::Value;
use spec_lang_ir::{Body, DeclRef, FnId, Program, load_sources};
use spec_lang_types::{Checked, ErrorName};
use std::collections::BTreeSet;

/// Each function without parameters is a call of the others.
const PROGRAM: &str = r##"
type Small = 0..=99;
type Spot(row: Int, col: Small = 3);
type Even = Int where self mod 2 == 0;
type Pair(left: Even, right: Option[Small]);
type Way = Off | On(at: Spot, by: Int) | Both(all: List[Small]);
type Bad(why: Text);
type Tree = Leaf | Node(left: Tree, n: Int, right: Tree);
const unit: Int = [3, 4].sum() + 1;
const few: List[Int] = [1, 2, unit];

fn quotient(a: Int, b: Int) -> Int = {
  var part = b;
  var bit = 1;
  while part <= a - part { part = part + part; bit = bit + bit; }
  var rest = a;
  var found = 0;
  while bit > 0 {
    if part <= rest { rest = rest - part; found = found + bit; }
    part = part shr 1;
    bit = bit shr 1;
  }
  return found;
}
fn bits(a: Int, b: Int) -> Int = ((a band b) + (a bor b)) * 2 - (a bxor b) + (a shl 2) - 3 ^ 2;
fn kind(n: Int) -> Text = {
  if n < 0 { return "less"; }
  let half = n mod 2;
  if half == 0 and n > 10 or n == 7 { return "some {n}"; } else if n == 3 { return "three"; }
  for i in 1..=n { if i * i == n { return "square of {i}"; } }
  return "other";
}
fn doubled(n: Int) -> Int = {
  var text = "ab{n}";
  var xs = [n];
  for i in 1..=n { text = "{text}{text}"; xs = xs + xs.map(it + i); text = "{text}{xs.size}"; }
  return text.size + xs.flat_map([it, it]).size;
}
fn mean(xs: List[Int]) -> Int = xs.sum() mod xs.size;
fn safe(xs: List[Int]) -> Int = mean(xs) else -1;
fn nth(xs: List[Int], i: Int) -> Int = xs[i] + 1;
fn sure(xs: List[Int], i: Int) -> Int = (nth(xs, i: i) + 1 else nth(xs, i: 0)) else 0;
fn strict(n: Int) -> Int = { if n > 3 { fail Bad(why: "too large {n}"); } return n; }
fn lenient(n: Int) -> Int = strict(n) * 2 else (100 + unit);
fn moved(s: Spot, by: Int) -> Spot = s.with(col: s.col + by, row: s.row - by);
fn spots(n: Int) -> List[Spot] = (1..=n).map(i => Spot(i, col: i * 2)) + [Spot(0)];
fn far(s: Spot, w: Way) -> Int = match w {
  Off => 0;
  On(Spot(row, 3), by) => row + by;
  On(at, 1) => at.row * 100 + s.col;
  On(at) => at.col;
  Both(all) => all.fold(s.row, (sum, x) => sum + x);
}
fn pair(n: Int) -> Pair = Pair(n, right: if n < 50 then Some(n) else none);
fn even(n: Even) -> Even = n + 2;
fn sorts(xs: List[Int]) -> Text = {
  var out: List[Int] = [];
  for x in xs.filter(it > 1) { out.push(x); }
  out.insert(0, 9);
  out.remove(1);
  let top = out.max(x => x * x);
  var seen: Set[Int] = Set();
  for x in out { seen.insert(x mod 4); }
  let by = out.group_by(it mod 2).keys;
  match by.size { 1 => { return "one {by}"; } 2 => {} _ => { return "many"; } }
  return "{top} {seen} {out.sort(key: x => -x)} {out.find(it > 4)} {out.position(it == 9)}";
}
fn asks(n: Int, xs: List[Int]) -> Bool =
  (n in 1..<5 implies xs.any(it == n)) and 0 < n < 100 and not (n in xs) and xs.all(x => x > 0 or x < -5);
fn maybe(xs: List[Int], n: Int) -> Int = xs.get(n) else 7;
fn both(xs: List[Int], n: Int) -> Option[Int] = {
  if xs.get(n).is(Some(x)) and x > 1 { return Some(x + n); }
  return xs.find(it > n);
}
fn tuple(n: Int) -> (Int, Text) = match (n mod 3, n > 4) {
  (0, true) => (n, "zero");
  (1..=2, big) => (n + 1, "{big}");
  _ => (0, "none");
}
fn deep(n: Int) -> Int = if n == 0 then 0 else deep(n - 1) + 1;
fn grown(n: Int) -> Tree = if n == 0 then Leaf else Node(grown(n - 1), n: n, right: Leaf);
fn wide(n: Int) -> Int = {
  var t = Leaf;
  for i in 1..=n { t = around(t, i); }
  return match t { Leaf => 0; Node(_, i, _) => i; }
}
fn around(t: Tree, i: Int) -> Tree = Node(t, n: i, right: t);
fn height(t: Tree) -> Int = match t { Leaf => 0; Node(l, _, r) => height(l).max(height(r)) + 1; }
fn sunk(n: Int, t: Tree) -> Int = if n == 0 then 0 else sunk(n - 1, t: t) + 1;
fn wood(n: Small, high: Int) -> Map[Small, Tree] = Map(n -> grown(high), n + 1 -> Leaf);
fn felled(all: Map[Small, Tree], some: Set[Small]) -> Set[Small] = {
  var left: Set[Small] = Set();
  for no in all.keys { if not (no in some) and height(all[no] else Leaf) < 4 { left.insert(no + 1); } }
  return left;
}
fn table(n: Int) -> Map[Int, Text] = Map(n -> "a", n + 1 -> "b");
fn looks(m: Map[Int, Text], n: Int) -> Text = (m[n] else "nothing").trim();
fn large(n: Int) -> Int = n * 1_000_000_000_000_000_000_000 * 1_000_000_000_000_000_000;
fn steps(n: Int) -> List[Int] = few.map(x => { let y = x * n; return if y > 4 then y else -y; });
fn spread(xs: List[Int]) -> Int = xs.map(abs(it)).max().clamp(2, 5) + xs.min().abs();
fn abs(n: Int) -> Int = if n < 0 then -n else n;
fn ones(xs: List[Int]) -> Int = { var n = 0; for x in xs { match x { 1 => { n = n + 1; } _ => {} } } return n; }
fn ways(ws: List[Way]) -> Int = {
  var n = 0;
  for w in ws { match w { Off => { n = n + 1; } On(at, by) => { if by > at.row { n = n + by; } } Both(_) => {} } }
  return n;
}
type Row(no: Small, tags: List[Int] = []);
type Few = List[Int] where self.size < 4;
fn fills(n: Int) -> Map[Int, List[Int]] = {
  var by: Map[Int, List[Int]] = Map();
  for i in 1..=n {
    by[i mod 3] = (by.get(i mod 3) else []) + [i];
    by[i mod 3].push(-i);
  }
  by[0][1] = 70;
  return by;
}
fn counted(n: Int) -> Int = (1..=n).fold(1, (sum, i) => sum * i) + (1..=n).size + (1..=n).sum();
fn listed(n: Int) -> List[Int] = (1..=n).list + (2..<n).filter(it mod 2 == 0);
fn is_square(n: Int) -> Bool = (1..=n).any(it * it == n);
fn rows(n: Int) -> Map[Small, Row] = {
  var all: Map[Small, Row] = Map(n -> Row(n));
  all[n].tags.push(n);
  all[n].no = n + 1;
  all[n + 1] = Row(n);
  return all;
}
fn loose(n: Int) -> Spot = {
  var s = Spot(n);
  s.col = n;
  return s;
}
fn tight(n: Int) -> Few = {
  var xs: Few = [1, 2];
  for i in 1..=n { xs.push(i); }
  xs[0] = n;
  return xs;
}
@pre(n != 3 and n < few.sum() * 9, [n, 40].find(it > 10).is(Some(x)) and x mod 5 == 0)
fn asked(n: Int) -> Int = { let x = n + 1; return x * 2; }
@post(result > n and result.is(1..=60), result.clamp(0, 30) != 22)
fn promised(n: Int) -> Int = { let x = n * 2; return x + 1; }
@pre(mean([n]) < 5)
fn unanswered(n: Int) -> Int = n;
@pre(mean([]) < n)
fn no_answer(n: Int) -> Int = n;

fn either(a: Option[Int], b: Option[Int]) -> Int = if a.is(Some(y)) then y else if b.is(Some(y)) then y * 10 else 0;
fn blamed(a: Option[Text], n: Int) -> Text = {
  let b = a.is(Some(y));
  if try_call(strict(n)).is(Err(Bad(why: y))) { return y; }
  if b or try_call(strict(n)).is(Ok(y)) and y > 1 { return "well"; }
  return "ill";
}
fn tried(n: Int) -> Text = match try_call(strict(n)) { Ok(v) => "ok {v}"; Err(Bad(why)) => why; Err(_) => "else"; }
fn taken(n: Int) -> Int = { if n > 5 { fail Taken(n, n + 1); } return n; }
fn near(xs: List[Int], by: Int) -> List[Int] = { let off = by + 1; return xs.sort(key: x => (x - off).abs()); }
fn written(n: Int) -> Text = "{n * 0.5} {n * 2s + 1min} {u8.wrap(n) + 200u8} {day + n}";
const day: Date = date"2026-01-30";
const note: Text = "a";
fn word(n: Int) -> u8 = u8(n);
fn late(t: Time) -> Bool = t in 1s..=3s;
"##;

/// Calls, as they are written, each alone.
const CALLS: &[&str] = &[
    "quotient(1000, 7)",
    "quotient(5, 9)",
    "bits(12, 10)",
    "bits(-1, 10)",
    "kind(-1)",
    "kind(12)",
    "kind(7)",
    "kind(3)",
    "kind(9)",
    "kind(5)",
    "doubled(0)",
    "doubled(5)",
    "wide(3)",
    "wide(40)",
    "mean([4, 5, 6])",
    "mean([])",
    "safe([])",
    "safe([7, 1, 2])",
    "nth([1], i: 4)",
    "sure([1, 2], i: 1)",
    "sure([1, 2], i: 5)",
    "sure([], i: 5)",
    "strict(9)",
    "lenient(9)",
    "lenient(1)",
    "moved(Spot(1, col: 2), by: 4)",
    "moved(Spot(1, col: 98), by: 4)",
    "spots(3)",
    "spots(60)",
    "far(Spot(1), w: Off)",
    "far(Spot(1), w: On(Spot(5), by: 7))",
    "far(Spot(1), w: On(Spot(5, col: 9), by: 1))",
    "far(Spot(1), w: On(Spot(5, col: 9), by: 2))",
    "far(Spot(1), w: Both([1, 2, 3]))",
    "pair(6)",
    "pair(7)",
    "pair(80)",
    "even(4)",
    "sorts([5, 2, 1, 8, 4])",
    "sorts([2, 3])",
    "asks(3, xs: [1, 4])",
    "asks(7, xs: [1, 4])",
    "asks(7, xs: [1, -4])",
    "maybe([1, 2], n: 1)",
    "maybe([1, 2], n: 3)",
    "both([1, 2], n: 1)",
    "both([1, 2], n: 0)",
    "tuple(6)",
    "tuple(7)",
    "tuple(3)",
    "deep(9)",
    "height(grown(4))",
    "sunk(9, t: grown(7))",
    "wood(3, high: 3)",
    "wood(99, high: 1)",
    "felled(wood(3, high: 5), some: Set(4))",
    "felled(wood(3, high: 2), some: Set())",
    "felled(wood(98, high: 2), some: Set(98))",
    "looks(table(4), n: 5)",
    "looks(table(4), n: 7)",
    "large(3)",
    "large(3_000_000_000)",
    "steps(2)",
    "spread([1, -9, 3])",
    "spread([])",
    "ones([1, 2, 1])",
    "ones([1, 2, 1]) + ones([1, 2])",
    "ways([Off, On(Spot(1), by: 7), Both([]), Off])",
    "fills(7)",
    "fills(1)",
    "counted(5)",
    "listed(6)",
    "is_square(9)",
    "is_square(7)",
    "rows(5)",
    "rows(99)",
    "loose(3)",
    "loose(100)",
    "tight(1)",
    "tight(5)",
    "asked(4)",
    "asked(20) + asked(1)",
    "asked(3)",
    "asked(12)",
    "asked(9999)",
    "promised(4)",
    "promised(-1)",
    "promised(30)",
    "promised(15) + promised(7)",
    "unanswered(4)",
    "no_answer(4)",
    "either(Some(1), b: Some(2))",
    "either(none, b: Some(2))",
    "either(none, b: none)",
    "blamed(Some(note), n: 9)",
    "blamed(Some(note), n: 1)",
    "blamed(none, n: 9)",
    "blamed(none, n: 2)",
    "blamed(none, n: 1)",
    "tried(3)",
    "tried(4)",
    "taken(5)",
    "taken(6)",
    "taken(6) else 7",
    "near([1, 5, 9], by: 5)",
    "written(3)",
    "written(300)",
    "word(255)",
    "word(256)",
    "late(2s)",
    "late(4s)",
];

fn program() -> Checked {
    let mut text = PROGRAM.to_string();
    for (i, call) in CALLS.iter().enumerate() {
        text += &format!("fn call_{i}() -> Text = \"{{{call}}}\";\n");
    }
    let loaded = load_sources(vec![("m".into(), "m.slg".into(), text)]);
    let loaded = loaded.unwrap_or_else(|f| panic!("{}", f.render()));
    let mut p = Checked::typed(loaded).unwrap_or_else(|e| panic!("{e:#?}"));
    // What the crate `check` says of a program.
    for name in ["mean", "nth", "strict", "spread", "fills", "taken"] {
        p.typed.fails.insert(DeclRef::Fn(named(&p.prog, name)), BTreeSet::from([ErrorName::Name("Some".into())]));
    }
    p
}

fn named(p: &Program, name: &str) -> FnId {
    FnId(u32::try_from(p.fns.iter().position(|f| f.info.name == name).unwrap()).unwrap())
}

fn said(gave: Halted<Value>) -> String {
    match gave {
        Ok(v) => format!("{v:?}"),
        Err(Halt::Fatal(d)) => format!("{} {} {:?}", d.code, d.message, d.span),
        Err(other) => format!("{other:?}"),
    }
}

/// What the call gives, how many steps are left, and which constants it has read.
fn run(base: &Interp<'_>, f: FnId, steps: u64, depth: u32) -> (String, u64, Vec<bool>) {
    let mut it = base.fork();
    it.fuel.left.set(steps);
    it.depth_left = depth;
    let gave = said(it.call_bound(f, Env::default()));
    assert!(it.slots.is_empty() && it.base == 0 && it.trees == 0 && it.depth_left == depth);
    let read = (0u32..).zip(&base.prog.consts).map(|(c, _)| it.constants.read[c as usize]).collect();
    (gave, it.steps_left(), read)
}

/// One that makes closures of what is called for the `after`th time, and knows no answer from before.
fn makes(p: &Checked, after: u32) -> Interp<'_> {
    let mut it = Interp::new(p).unwrap();
    it.recalls(after);
    it.recall = Some(std::rc::Rc::new(super::super::recall::Recall::new(vec![false; p.prog.fns.len()].into())));
    it
}

const STEPS: u64 = 100_000;
const DEPTH: u32 = 200;

#[test]
fn closures_give_what_the_tree_gives_wherever_it_ends() {
    let p = program();
    let (tree, codes) = (Interp::new(&p).unwrap(), makes(&p, 1));
    for (i, call) in CALLS.iter().enumerate() {
        let f = named(&p.prog, &format!("call_{i}"));
        let whole = run(&tree, f, STEPS, DEPTH);
        assert_eq!(run(&codes, f, STEPS, DEPTH), whole, "{call}");
        let took = STEPS - whole.1;
        for steps in 0..=took + 1 {
            assert_eq!(run(&codes, f, steps, DEPTH), run(&tree, f, steps, DEPTH), "{call}: {steps} of {took} steps");
        }
        for depth in 0..60 {
            assert_eq!(run(&codes, f, STEPS, depth), run(&tree, f, STEPS, depth), "{call}: a depth of {depth}");
        }
    }
}

/// Every one of these bodies runs by closures, but for those that say they end otherwise.
#[test]
fn every_body_here_is_made_into_closures() {
    let p = program();
    let codes = makes(&p, 1);
    for (i, call) in CALLS.iter().enumerate() {
        run(&codes, named(&p.prog, &format!("call_{i}")), STEPS, DEPTH);
        let known = codes.codes.as_ref().unwrap();
        let troubles = known.fns[named(&p.prog, &format!("call_{i}")).index()].troubles.get();
        let ends_badly = [
            "bits(-1",
            "col: 98",
            "spots(60",
            "pair(7",
            "large(",
            "rows(99",
            "loose(100",
            "tight(5",
            "wood(9",
            "wide(40",
            "asked(3",
            "asked(12",
            "asked(9999",
            "promised(-1",
            "promised(30",
            "no_answer(",
            "word(256",
        ]
        .iter()
        .any(|bad| call.contains(bad));
        assert_eq!(troubles, u32::from(ends_badly), "{call}");
    }
    let known = codes.codes.as_ref().unwrap();
    for (f, d) in known.fns.iter().zip(&p.prog.fns) {
        let is_made = f.code.get().is_some_and(Option::is_some);
        assert!(is_made || !matches!(d.body, Body::Define(_)) || !d.info.name.contains("call_"), "{}", d.info.name);
    }
}

/// A body is made into closures when it has been called often, and one that they do not suit goes back to the tree.
#[test]
fn what_comes_to_trouble_is_left_to_the_tree() {
    let p = program();
    let mut it = Interp::new(&p).unwrap();
    it.recalls(12);
    let codes = it.codes.clone().unwrap();
    let (f, known) = (named(&p.prog, "large"), &codes.fns[named(&p.prog, "large").index()]);
    let call = |n: i128| {
        let mut env = Env::default();
        env.push(p.prog.func(f).params[0].name, Value::Int(n));
        said(it.fork().call_bound(f, env))
    };
    for n in 1..12 {
        call(n);
    }
    assert!(known.code.get().is_none());
    call(1);
    assert!(known.code.get().is_some());
    for _ in 0..100 {
        call(i128::MAX);
    }
    assert!(known.troubles.get() < 30, "{}", known.troubles.get());
}

/// A `match` in a loop is evaluated often long before the body around it is made into closures.
#[test]
fn what_writes_a_local_around_it_is_the_trees() {
    let p = program();
    let (tree, it) = (Interp::new(&p).unwrap(), makes(&p, 12));
    for call in ["ones([1, 2, 1])", "ways([Off, On(Spot(1), by: 7), Both([]), Off])"] {
        let f = named(&p.prog, &format!("call_{}", CALLS.iter().position(|c| *c == call).unwrap()));
        let whole = run(&tree, f, STEPS, DEPTH);
        for time in 1..=24 {
            assert_eq!(run(&it, f, STEPS, DEPTH), whole, "{call}, time {time}");
        }
    }
}
