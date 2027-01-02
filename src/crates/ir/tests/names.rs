//! What each word of a text means: that no way of naming something is forgotten, and that the table is one.

#![allow(clippy::unwrap_used, clippy::panic)]

mod support;

use spec_lang_ir::*;
use std::path::PathBuf;
use support::programs;

const VOCAB: &str = "\
@allows(app) note box(size: 1..=9);
@allows(on) note knock(times: Int);
@uses(ink.write) handler pen { @uses(ink.write) rule dot(at: Int); test dots -> List[Int]; }
";
const PRETEND: &str = "handler Pretend(seen: mut List[Int] = []) = { pen.dot(at) -> seen.push(at); pen.dots -> seen; }";

const BOARD: &str = "\
pub type Status = Open | Done(at: Int);
pub type Size = Int where self > 0 and self < limit;
pub const limit: Int = 9;
state tasks: List[Size] = [];
pub fn twice(n: Size, by: Int = limit) -> Int = n * by;
@guard(n < limit else Full) pub rule add(n: Size) = { tasks.push(n); }
pub rule clear() = { tasks = []; }
@given(tasks -> [1]) test busy = { }
";

const APP: &str = "\
use yard.board;
use yard.board.Status;
use box;
type Change = board.add | board.clear;
@on(knock(2)) @uses(board.tasks.write, ink.write) rule draw() = {
  var last = limits(3);
  for x in [1, 2] { last = last + x; }
  board.add(last);
  pen.dot(last);
}
fn limits(k: Int) -> Int = [k].map(it + board.limit).map(y => y + k).sum;
fn when(s: Status) -> Text = match s { Open => \"open\"; Done(t) => \"at {t}\"; }
@given(board.busy) test drawn = { draw(); assert pen.dots == [1]; assert when(Done(1)).len > 0; }
law kept(t: Trace[Change | draw]) = t.after(board.tasks).len >= 0;
@box(3) @target(rust) app yard(rules: [draw]);
";

fn load(modules: &[(&str, &str)]) -> Program {
    let sources = modules.iter().map(|(name, text)| (name.to_string(), format!("{name}.slg"), text.to_string()));
    let files = [("vocab", VOCAB), ("pretend", PRETEND)]
        .map(|(name, text)| (PathBuf::from(format!("libs/box/{name}.slg")), text.to_string()));
    let libs = LibPath { dirs: vec!["libs".into()], files: files.into(), ..LibPath::default() };
    load_sources_with(sources.collect(), &libs).unwrap_or_else(|e| panic!("{}", e.render()))
}

/// What a word means, in words.
fn meaning(p: &Program, to: &NameTarget) -> String {
    match to {
        NameTarget::Decl(d) => p.qualified(p.info(*d)),
        NameTarget::Variant(t, tag) => {
            let TypeDef::Sum(variants) = &p.ty(*t).def else { panic!("a variant of no sum") };
            format!("{}.{}", p.ty(*t).info.name, variants[*tag as usize].name)
        }
        NameTarget::Module(m) => format!("module {}", p.module(*m).name),
        NameTarget::Local(bound) => {
            let at = p.location(*bound);
            format!("local {}:{} `{}`", at.line, at.col, p.snippet(*bound))
        }
        NameTarget::Op(e) => format!("operation {}", p.effect_name(*e)),
    }
}

/// Each name of a module: its line, the word, what it means.
fn table(p: &Program, module: &str) -> String {
    let path = &p.find_module(module).unwrap().path;
    let here = p.names.iter().filter(|n| p.sources.get(n.span.file).unwrap().path == *path);
    let row = |n: &NameUse| format!("{} {} = {}\n", p.location(n.span).line, p.snippet(n.span), meaning(p, &n.to));
    here.map(row).collect()
}

#[test]
fn every_way_to_name_something_is_recorded() {
    let p = load(&[("yard.board", BOARD), ("yard.app", APP)]);
    let board = "\
1 Status = yard.board.Status
1 Open = Status.Open
1 Done = Status.Done
2 Size = yard.board.Size
2 self = local 2:27 `self > 0 and self < limit`
2 self = local 2:27 `self > 0 and self < limit`
2 limit = yard.board.limit
3 limit = yard.board.limit
4 tasks = yard.board.tasks
4 Size = yard.board.Size
5 twice = yard.board.twice
5 n = local 5:14 `n`
5 Size = yard.board.Size
5 by = local 5:23 `by`
5 limit = yard.board.limit
5 n = local 5:14 `n`
5 by = local 5:23 `by`
6 n = local 6:42 `n`
6 limit = yard.board.limit
6 add = yard.board.add
6 n = local 6:42 `n`
6 Size = yard.board.Size
6 tasks = yard.board.tasks
6 n = local 6:42 `n`
7 clear = yard.board.clear
7 tasks = yard.board.tasks
8 tasks = yard.board.tasks
8 busy = yard.board.busy
";
    assert_eq!(table(&p, "yard.board"), board);
    let app = "\
1 yard.board = module yard.board
2 yard.board = module yard.board
2 Status = yard.board.Status
4 Change = yard.app.Change
4 board = module yard.board
4 add = yard.board.add
4 board = module yard.board
4 clear = yard.board.clear
5 knock = box.knock
5 board = module yard.board
5 tasks = yard.board.tasks
5 ink = box.pen
5 draw = yard.app.draw
6 last = local 6:7 `last`
6 limits = yard.app.limits
7 x = local 7:7 `x`
7 last = local 6:7 `last`
7 last = local 6:7 `last`
7 x = local 7:7 `x`
8 board = module yard.board
8 add = yard.board.add
8 last = local 6:7 `last`
9 pen = box.pen
9 dot = operation pen.dot
9 last = local 6:7 `last`
11 limits = yard.app.limits
11 k = local 11:11 `k`
11 k = local 11:11 `k`
11 it = local 11:36 `it + board.limit`
11 board = module yard.board
11 limit = yard.board.limit
11 y = local 11:58 `y`
11 y = local 11:58 `y`
11 k = local 11:11 `k`
12 when = yard.app.when
12 s = local 12:9 `s`
12 Status = yard.board.Status
12 s = local 12:9 `s`
12 Open = Status.Open
12 Done = Status.Done
12 t = local 12:61 `t`
12 t = local 12:61 `t`
13 board = module yard.board
13 busy = yard.board.busy
13 drawn = yard.app.drawn
13 draw = yard.app.draw
13 pen = box.pen
13 dots = operation pen.dots
13 when = yard.app.when
13 Done = Status.Done
14 kept = yard.app.kept
14 t = local 14:10 `t`
14 Change = yard.app.Change
14 draw = yard.app.draw
14 t = local 14:10 `t`
14 board = module yard.board
14 tasks = yard.board.tasks
15 box = box.box
15 yard = yard.app.yard
15 draw = yard.app.draw
";
    assert_eq!(table(&p, "yard.app"), app);
}

#[test]
fn a_word_in_a_pretend_means_something_too() {
    let p = load(&[("yard.board", BOARD), ("yard.app", APP)]);
    let of = |n: &&NameUse| p.sources.get(n.span.file).unwrap().path.ends_with("pretend.slg");
    let rows = p.names.iter().filter(of).map(|n| (p.snippet(n.span), meaning(&p, &n.to)));
    let words = rows.map(|(word, to)| format!("{word} = {to}")).collect::<Vec<_>>();
    let seen = "seen = local 1:17 `seen`";
    let at = "at = local 1:55 `at`";
    let dot = ["pen = box.pen", "dot = operation pen.dot", at, seen, at];
    let dots = ["pen = box.pen", "dots = operation pen.dots", seen];
    assert_eq!(words, [&["Pretend = box.Pretend", seen][..], &dot, &dots].concat());
}

/// A label calls a module by the last part of its name, and never the one it stands in.
#[test]
fn a_label_names_the_state_of_the_other_module() {
    let far = "state tasks: Int = 0;\npub rule add() = { tasks = 1; }\n";
    let near = "use far.board;\nstate tasks: Int = 0;\n@uses(board.tasks.write) rule go() = { board.add(); }\n";
    let p = load(&[("far.board", far), ("near.board", near)]);
    let label = table(&p, "near.board").lines().skip(2).take(2).map(str::to_string).collect::<Vec<_>>();
    assert_eq!(label, ["3 board = module far.board", "3 tasks = far.board.tasks"]);
}

#[test]
fn an_underscore_names_nothing() {
    let p = load(&[("m", "fn f(xs: List[Int]) -> List[Int] = { let _ = xs.len; return xs.map(_ => 1); }\n")]);
    let words: Vec<&str> = p.names.iter().map(|n| p.snippet(n.span)).collect();
    assert_eq!(words, ["f", "xs", "xs", "xs"]);
}

#[test]
fn a_name_is_found_from_any_byte_of_it() {
    let p = load(&[("m", "state tasks: Int = 0;\nrule add() = { tasks = tasks + 1; }\n")]);
    let add = p.find_decl("add").unwrap();
    let file = p.info(add).span.file;
    let text = &p.sources.get(file).unwrap().text;
    let at = |word: &str| text.rfind(word).unwrap() as u32;
    let tasks = NameTarget::Decl(p.find_decl("tasks").unwrap());
    for offset in at("tasks")..at("tasks") + 5 {
        assert_eq!(p.name_at(file, offset).map(|n| &n.to), Some(&tasks));
    }
    assert_eq!(p.name_at(file, at("tasks") + 5), None);
    assert_eq!(p.name_at(file, at("tasks") - 1), None);
    assert_eq!(p.ast_of(add).unwrap().name.name, "add");
    assert_eq!(p.ast_of(DeclRef::Type(p.option_type)), None);
}

/// Read back from the text alone: a word is called what it means.
#[test]
fn a_word_is_the_name_of_what_it_means() {
    for p in programs() {
        for pair in p.names.windows(2) {
            let (a, b) = (pair[0].span, pair[1].span);
            assert!((a.file, a.hi) <= (b.file, b.lo), "{} {}", p.location(a), p.location(b));
        }
        for n in &p.names {
            let word = p.snippet(n.span);
            let right = match &n.to {
                NameTarget::Decl(DeclRef::Handler(h)) => {
                    let handler = p.handler(*h);
                    handler.info.name == word || handler.labels.iter().any(|l| l.starts_with(&format!("{word}.")))
                }
                // A member is called by its own name behind that of its type, and `up` in `seats.up` is a part of the use
                // `counter seats`.
                NameTarget::Decl(d) if p.is_part(*d) => p.info(*d).name.ends_with(&format!(".{word}")),
                NameTarget::Decl(d) => p.info(*d).name.rsplit('.').next() == Some(word),
                NameTarget::Variant(..) => meaning(&p, &n.to).ends_with(&format!(".{word}")),
                NameTarget::Module(m) => format!(".{}", p.module(*m).name).ends_with(&format!(".{word}")),
                NameTarget::Local(bound) if ["it", "self", "result"].contains(&word) && p.snippet(*bound) != word => {
                    bound.file == n.span.file && bound.lo <= n.span.lo && n.span.hi <= bound.hi
                }
                NameTarget::Local(bound) => {
                    let binder = p.name_at(bound.file, bound.lo).unwrap();
                    p.snippet(*bound) == word && binder.span == *bound && binder.to == n.to
                }
                NameTarget::Op(e) => p.effect_op(*e).unwrap().name == word,
            };
            assert!(right, "{}: `{word}` is not {}", p.location(n.span), meaning(&p, &n.to));
        }
        for d in p.modules.iter().skip(1).flat_map(|m| &m.decls) {
            let info = p.info(*d);
            let named = p.name_at(info.name_span.file, info.name_span.lo).unwrap().to;
            if p.is_part(*d) {
                // Its name is that of the use, whose tree it is of.
                assert!(named != NameTarget::Decl(*d) && p.ast_of(*d).is_none(), "{}", info.name);
                continue;
            }
            assert_eq!(named, NameTarget::Decl(*d));
            assert_eq!(p.ast_of(*d).unwrap().span, info.span);
            let why = info.why_span.map(|s| p.snippet(s));
            assert_eq!(why.is_some_and(|w| w.starts_with("@why(")), info.why.is_some(), "{}", info.name);
        }
    }
}

/// A type of the program goes before a word of the language, as a parameter of a test and of a law too.
#[test]
fn a_type_that_is_called_like_a_trace_is_that_type() {
    let text = "type Trace[T](value: T);\n\
                test holds(x: Trace[Int]) = { assert of(x) == x.value; }\n\
                law same(x: Trace[Int]) = of(x) == x.value;\n\
                fn of(x: Trace[Int]) -> Int = x.value;";
    let p = load_sources(vec![("m".into(), "m.slg".into(), text.into())]).unwrap_or_else(|f| panic!("{}", f.render()));
    for params in [&p.tests[0].params, &p.laws[0].params, &p.fns[0].params] {
        assert!(matches!(params[0].ty, Ty::Named(..)), "{:?}", params[0].ty);
    }
}
