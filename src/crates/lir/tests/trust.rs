//! Which parameters, results and writes are trusted. That none is trusted wrongly shows in `agree.rs`: the evaluator keeps the check.

#![allow(clippy::unwrap_used, clippy::panic)]

use spec_lang_lir::node::StmtKind;
use spec_lang_lir::{Lir, lower, walk};
use spec_lang_types::Checked;
use std::path::{Path, PathBuf};

fn lowered(text: &str) -> Lir {
    let loaded = spec_lang_ir::load_sources(vec![("m".into(), "m.slg".into(), text.into())]);
    lower(&Checked::typed(loaded.unwrap_or_else(|f| panic!("{}", f.render()))).unwrap()).unwrap()
}

/// `f.n` of every trusted parameter.
fn trusted(text: &str) -> Vec<String> {
    let lir = lowered(text);
    let of = |f: &spec_lang_lir::Func| {
        let name = f.info.name.clone();
        f.params.iter().filter(|p| p.trusted).map(move |p| format!("{name}.{}", p.name)).collect::<Vec<_>>()
    };
    lir.fns.iter().flat_map(of).collect()
}

/// The functions and rules whose result is trusted.
fn trusted_results(text: &str) -> Vec<String> {
    let lir = lowered(text);
    let fns = lir.fns.iter().filter(|f| f.result_trusted).map(|f| &f.info);
    fns.chain(lir.rules.iter().filter(|r| r.result_trusted).map(|r| &r.info)).map(|i| i.name.clone()).collect()
}

/// Of each assignment in a rule, whether it is trusted.
fn trusted_writes(text: &str) -> Vec<bool> {
    let lir = lowered(text);
    let mut out = Vec::new();
    for body in lir.rules.iter().filter_map(|r| r.body.expr()) {
        walk::stmts(body, &mut |s| {
            if let StmtKind::Assign { place, .. } = &s.kind {
                out.push(place.trusted);
            }
        });
    }
    out
}

const TYPES: &str = "
    type Small = 0..=9;
    type Point(x: Small, y: Int);
    const five: Small = 5;
    state small: Small = 1;
    state many: Map[Int, Small];
    fn use_it(n: Small) -> Int = n;
";

/// A default is worked out before any argument is checked, so what a parameter is declared as holds in none of them. In
/// the body it does.
#[test]
fn a_default_is_worked_out_before_the_checks() {
    let of = |default: &str, body: &str| {
        trusted(&format!("{TYPES}\nfn asked(a: Small, b: Int = {default}, c: Int = {default}) -> Int = {body};"))
    };
    assert_eq!(of("use_it(a)", "c"), Vec::<String>::new());
    assert_eq!(of("1", "use_it(a)"), ["use_it.n"]);
    assert_eq!(of("use_it(5)", "use_it(a)"), ["use_it.n"]);
    assert_eq!(of("use_it(if a >= 0 and a <= 9 then a else 0)", "c"), ["use_it.n"]);
}

/// The call in a `@pre` runs before any clause of `@guard`, so what those say is not known in it. Behind them it is, and
/// so is what a `@pre` says.
#[test]
fn a_pre_is_asked_before_the_guards() {
    let rule = |notes: &str| format!("{TYPES}\n{notes}\nrule asked(i: Int) -> Int = i;");
    let small = "i >= 0 and i <= 9";
    assert!(trusted(&rule(&format!("@pre(use_it(i) >= 0)\n@guard({small} else Off)"))).is_empty());
    assert_eq!(trusted(&rule(&format!("@pre({small}, use_it(i) >= 0)"))), ["use_it.n"]);
    assert_eq!(trusted(&rule(&format!("@pre({small})\n@guard(use_it(i) >= 0 else Off)"))), ["use_it.n"]);
}

/// What is given to `use_it`, and whether that says enough. `n` is a `Small`, `i` an `Int`, `p` a `Point`, `ns` a
/// `List[Small]`.
#[test]
fn an_argument_is_known_by_where_it_comes_from() {
    let known = [
        "n",
        "p.x",
        "five",
        "small",
        "many[i]",
        "ns[0]",
        "ns.first",
        "3",
        "if i > 0 then n else 0",
        "same(n)",
        "p.with(y: 2).x",
        "9 - n",
        "if n < 9 then n + 1 else 0",
        "ns.max(x => 0 - x)",
        "ns[0] else 3",
    ];
    let unknown = ["i", "p.y", "10", "-1", "n + 1", "if i > 0 then n else i", "plain(n)", "n else i", "ns.sum()"];
    for (gives, all) in [(true, &known[..]), (false, &unknown[..])] {
        for e in all {
            let text = format!(
                "{TYPES} fn same(n: Small) -> Small = n;\nfn plain(n: Small) -> Int = n;\n\
                 fn caller(n: Small, i: Int, p: Point, ns: List[Small]) -> Int = use_it({e});"
            );
            assert_eq!(trusted(&text).contains(&"use_it.n".to_string()), gives, "{e}");
        }
    }
}

/// What a function gives, and whether that says enough: a `Small`, a `Point`, a `Kept`, a list of `Small`, one or none.
#[test]
fn a_result_is_known_by_where_it_comes_from() {
    let known = [
        ("Small", "n"),
        ("Small", "{ let a = n; let b = a; return b; }"),
        ("Small", "{ var a: Small = n; a = 3; return a; }"),
        ("Small", "{ for x in ns { if x > i { return x; } } return 0; }"),
        ("Small", "m.get(i) else 0"),
        ("Small", "ns.fold(n, (a, x) => x)"),
        ("Point", "Point(n, y: i)"),
        ("Point", "{ let q = p.with(y: i); return q; }"),
        ("Kept", "k"),
        ("List[Small]", "ns.filter(it > 3)"),
        ("List[Small]", "ns.sort().take(2) + [n, 4]"),
        ("List[Small]", "ns.map(same(it))"),
        ("List[Small]", "ns.map(x => x)"),
        ("List[Small]", "[1, 2].flat_map(x => ns)"),
        ("List[Small]", "m.values"),
        ("Option[Small]", "ns.find(it > 3)"),
        ("Option[Small]", "if i > 0 then Some(n) else none"),
    ];
    let unknown = [
        ("Small", "i"),
        ("Small", "{ var a = n; a = i; return a; }"),
        ("Small", "{ if i > 0 { return i; } return n; }"),
        ("Small", "{ let a = i; return a; }"),
        ("Small", "m.get(i) else i"),
        ("Small", "ns.fold(n, (a, x) => a + x)"),
        ("Kept", "p"),
        ("Kept", "Point(1, y: 2)"),
        ("List[Small]", "ns.map(it + 1)"),
        ("List[Small]", "ns + [i]"),
        ("List[Small]", "[1, 2].flat_map(x => [i])"),
        ("Option[Small]", "Some(i)"),
    ];
    for (gives, all) in [(true, &known[..]), (false, &unknown[..])] {
        for (ty, body) in all {
            let end = if body.starts_with('{') { "" } else { ";" };
            let text = format!(
                "{TYPES} type Kept = Point where self.y >= self.x;\nfn same(n: Small) -> Small = n;\n\
                 fn f(n: Small, i: Int, p: Point, k: Kept, ns: List[Small], m: Map[Int, Small]) -> {ty} = {body}{end}"
            );
            assert_eq!(trusted_results(&text).contains(&"f".to_string()), gives, "{ty}: {body}");
        }
    }
}

#[test]
fn a_write_is_known_by_what_is_written() {
    let writes = [
        ("small = n;", true),
        ("small = five;", true),
        ("many[i] = n;", true),
        ("many[i] = small;", true),
        ("small = i;", false),
        ("many[i] = i;", false),
        ("small = n + 1;", false),
    ];
    for (statement, is_known) in writes {
        let text = format!("{TYPES} rule r(n: Small, i: Int) = {{ {statement} }}");
        assert_eq!(trusted_writes(&text), [is_known], "{statement}");
    }
}

/// One call that says too little is enough, wherever it stands.
#[test]
fn every_call_counts() {
    let good = "fn good(n: Small) -> Int = use_it(n);";
    assert!(trusted(&format!("{TYPES} {good}")).contains(&"use_it.n".to_string()));
    for other in [
        "test t(i: Int) = { assert use_it(i) == i; }",
        "rule r() = {} law l(t: Trace[r], i: Int) = use_it(i) == i;",
        "const c: Int = use_it(20 + 3);",
        "type T(a: Int = use_it(20 + 3));",
        "fn d(a: Int = use_it(20 + 3)) -> Int = a;",
        "type C = Int where use_it(self) > 0;",
        "state s: Int = use_it(20 + 3);",
        "fn e(i: Int) -> List[Int] = [i].map(use_it(it));",
    ] {
        assert!(!trusted(&format!("{TYPES} {good} {other}")).contains(&"use_it.n".to_string()), "{other}");
    }
}

/// A row of `@cases` calls from outside, a rule is entered from outside, and of a function that no call names nothing is
/// known.
#[test]
fn what_is_called_from_outside_keeps_its_check() {
    assert_eq!(trusted(TYPES), [""; 0]);
    let cases = "@cases(3 -> 3) fn f(n: Small) -> Int = n; fn g(n: Small) -> Int = f(n);";
    assert!(!trusted(&format!("{TYPES} {cases}")).contains(&"f.n".to_string()));
    let rules = "rule r(n: Small) = { small = n; } rule s(n: Small) = { r(n); }";
    assert!(trusted(&format!("{TYPES} {rules}")).iter().all(|p| p == "use_it.n"));
}

/// Two locals of one name in blocks beside each other: the one that says less decides.
#[test]
fn a_name_is_of_both_blocks_that_bind_it() {
    let body = |first: &str, is: &str| {
        format!(
            "{TYPES} fn f(i: Int) -> Int = {{ match i {{ 0 => {{ let a: {first} = {is}; return use_it(a); }} _ => {{ let a: \
             Small = 2; return use_it(a); }} }} }}"
        )
    };
    assert!(trusted(&body("Small", "1")).contains(&"use_it.n".to_string()));
    assert!(!trusted(&body("Int", "i + 20")).contains(&"use_it.n".to_string()));
}

fn projects() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let inside = |dir: &Path| {
        let mut all: Vec<PathBuf> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
        all.retain(|p| p.is_dir());
        all.sort();
        all
    };
    let golden = inside(&root.join("golden")).into_iter().flat_map(|code| inside(&code));
    let all: Vec<PathBuf> = inside(&root.join("corpus")).into_iter().chain(golden).collect();
    assert!(all.len() > 400, "found only {} programs", all.len());
    all
}

/// What `tests/agree.rs` runs has parameters to be wrong about.
#[test]
fn the_programs_there_are_have_trusted_parameters() {
    let mut parameters = 0;
    for dir in projects() {
        let Ok(prog) = spec_lang_ir::load_project(&dir) else { continue };
        let Ok(program) = Checked::typed(prog) else { continue };
        let Ok(lir) = lower(&program) else { continue };
        parameters += lir.fns.iter().flat_map(|f| &f.params).filter(|p| p.trusted).count();
    }
    assert!(parameters > 20, "{parameters} parameters");
}
