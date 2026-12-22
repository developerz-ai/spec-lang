//! The interface hash moves with what a caller is checked against, and with nothing else.

#![allow(clippy::unwrap_used, clippy::panic)]

mod support;

use spec_lang_ident::Moves;
use support::*;

const PROGRAM: &str = "\
type Task(no: Int);
state n: Int = 0;
state log: List[Int];
rule quiet(k: Int) = { n = k; }
@guard(k > 0 else Zero, k < 9 else Big) @uses(n.write) pub rule put(k: Int = 1) -> Int = { n = k; return n; }
fn read() -> Int = n;
";

/// Whether the interface of `name` is another one in the program with `new` for `old`.
fn moves_with(name: &str, old: &str, new: &str) -> bool {
    let changed = PROGRAM.replacen(old, new, 1);
    assert_ne!(PROGRAM, changed, "no `{old}`");
    entry(PROGRAM, name).iface != entry(&changed, name).iface
}

#[test]
fn a_body_is_not_part_of_it() {
    assert!(!moves_with("put", "return n;", "return n + 1;"));
    assert!(!moves_with("quiet", "{ n = k; }", "{ n = k + k; }"));
    assert!(!moves_with("n", "Int = 0", "Int = 5"));
    assert!(!moves_with("put", "k > 0", "k > 1"));
    assert!(!moves_with("put", "@guard(", "@why(\"asked for\") @guard("));
}

#[test]
fn a_new_law_or_a_new_caller_changes_nothing() {
    let more = format!(
        "{PROGRAM}law small(t: Trace[put]) = t.states.all(w => w.n < 9);\ntest puts = {{ put(2); quiet(1); }}\n"
    );
    for name in ["Task", "n", "quiet", "put", "read"] {
        assert_eq!(entry(PROGRAM, name).iface, entry(&more, name).iface, "{name}");
    }
}

#[test]
fn what_a_caller_writes_and_gets_is_part_of_it() {
    assert!(moves_with("put", "k: Int = 1", "k: Int"));
    assert!(moves_with("put", "k: Int = 1", "k: Int where self > 0 = 1"));
    assert!(moves_with("quiet", "(k: Int) = { n = k; }", "(j: Int) = { n = j; }"));
    assert!(moves_with("put", "-> Int", "-> (Int)"));
    assert!(moves_with("put", "pub rule", "rule"));
    assert!(moves_with("Task", "no: Int", "no: Int, name: Text"));
    assert!(moves_with("n", "Int = 0", "1..=9 = 1"));
}

/// Written effects are a promise: the body may do less. Without `@uses`, what it does is what it says.
#[test]
fn effects_are_part_of_it() {
    assert!(moves_with("quiet", "{ n = k; }", "{ n = k; log.push(k); }"));
    assert!(moves_with("read", "= n;", "= n + log.size;"));
    // Who writes a state may read it.
    assert!(!moves_with("quiet", "{ n = k; }", "{ n = n + k; }"));
    // Through what it calls.
    let calls = |inner: &str| {
        entry(&format!("{PROGRAM}rule outer() = {{ quiet(1); }}\n").replace("{ n = k; }", inner), "outer").iface
    };
    assert_ne!(calls("{ n = k; }"), calls("{ log.push(k); }"));
    let written = |uses: &str, body: &str| {
        let rule = format!("@uses({uses}) pub rule put(k: Int) = {{ {body} }}");
        entry(&format!("state n: Int = 0;\nstate log: List[Int];\n{rule}"), "put").iface
    };
    let both = "n = k; log.push(k);";
    assert_eq!(written("n.write, log.write", both), written("log.write, n.write", both));
    assert_eq!(written("n.write, log.write", both), written("n.write, log.write", "n = k;"));
    assert_ne!(written("n.write, log.write", "n = k;"), written("n.write", "n = k;"));
}

#[test]
fn what_it_refuses_is_part_of_it() {
    assert!(moves_with("put", "else Big", "else Huge"));
    assert!(moves_with("put", ", k < 9 else Big", ""));
    // The order says which error comes first; a caller has to expect either.
    assert!(!moves_with("put", "k > 0 else Zero, k < 9 else Big", "k < 9 else Big, k > 0 else Zero"));
}

/// The same signature is another interface under another identity; a move keeps the identity.
#[test]
fn it_belongs_to_one_declaration() {
    let a = module("fn one(k: Int) -> Int = k;\nfn two(k: Int) -> Int = k;");
    let before = index(&a);
    let of = |name: &str| before.by_name(name).unwrap().clone();
    assert_ne!(of("m.one").iface, of("m.two").iface);
    assert_eq!(of("m.one").body, of("m.two").body);
    let mut moves = Moves::default();
    moves.moved("m.one", "m.first");
    let b = module("fn first(k: Int) -> Int = k;");
    assert_eq!(spec_lang_ident::Index::of(&b, &moves).by_name("m.first").unwrap().iface, of("m.one").iface);
}

/// A state in `@uses` goes by its identity, and a label of a library as it is written.
#[test]
fn a_written_effect_names_its_state() {
    let with = |state: &str, moves: &Moves| {
        let owner = format!("state {state}: Int = 0;\n@uses({state}.write) pub rule up() = {{ {state} = 1; }}");
        let user = format!(
            "use box;\nuse a.b;\n@uses(b.{state}.write, ink.write) pub rule takes() = {{ b.up(); pen.dot(); }}"
        );
        let p = program(&[("a.b", &owner), ("m", &user)]);
        spec_lang_ident::Index::of(&p, moves).by_name("m.takes").unwrap().iface
    };
    let none = Moves::default();
    let mut moves = Moves::default();
    moves.moved("a.b.n", "a.b.k");
    assert_eq!(with("n", &none), with("k", &moves));
    assert_ne!(with("n", &none), with("k", &none));
}

/// A caller is held to the entries that a rule names, so their keys are in its interface: a parameter by its place, and
/// the state by its identity.
#[test]
fn a_named_entry_is_part_of_it() {
    let with = |state: &str, param: &str, uses: &str, moves: &Moves| {
        let body = format!("{state}[{param}] = 1; {state}[j] = 1;");
        let rule = format!("@uses({uses}) pub rule put({param}: Int, j: Int) = {{ {body} }}");
        let p = module(&format!("state {state}: Map[Int, Int];\n{rule}"));
        spec_lang_ident::Index::of(&p, moves).by_name("m.put").unwrap().iface
    };
    let none = Moves::default();
    let both = with("n", "k", "n[k].write, n[j].write", &none);
    assert_ne!(both, with("n", "k", "n.write", &none));
    assert_ne!(both, with("n", "k", "n[k].write, n[j + 1].write", &none));
    let mut moves = Moves::default();
    moves.moved("m.n", "m.all");
    assert_eq!(both, with("all", "k", "all[k].write, all[j].write", &moves));
    assert_eq!(with("n", "k", "n.write", &none), with("all", "k", "all.write", &moves));
}

/// What a rule does is in its interface, written down or not: who calls one that emits causes what listens.
#[test]
fn an_event_that_is_emitted_is_in_the_interface() {
    let of = |body: &str| {
        let events = "event said(); event sung(); @on(said) rule hear() = { } @on(sung) rule hum() = { }";
        entry(&format!("{events} rule talk() = {{ {body} }}"), "talk").iface
    };
    assert_ne!(of(""), of("said.emit();"));
    assert_ne!(of("sung.emit();"), of("said.emit();"));
    assert_eq!(of("said.emit();"), of("said.emit(); said.emit();"));
}
