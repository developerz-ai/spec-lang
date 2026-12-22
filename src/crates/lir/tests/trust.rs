//! Which parameters are trusted. That none is trusted wrongly shows in `agree.rs`: the evaluator keeps the check.

#![allow(clippy::unwrap_used, clippy::panic)]

use spec_lang_lir::{Lir, lower};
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

const TYPES: &str = "
    type Small = 0..=9;
    type Point(x: Small, y: Int);
    const five: Small = 5;
    state small: Small = 1;
    state many: Map[Int, Small];
    fn use_it(n: Small) -> Int = n;
";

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
    ];
    let unknown = ["i", "p.y", "10", "-1", "n + 1", "if i > 0 then n else i", "plain(n)", "n else i"];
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

/// One call that says too little is enough, wherever it stands.
#[test]
fn every_call_counts() {
    let good = "fn good(n: Small) -> Int = use_it(n);";
    assert!(trusted(&format!("{TYPES} {good}")).contains(&"use_it.n".to_string()));
    for other in [
        "test t(i: Int) = { assert use_it(i) == i; }",
        "rule r() = {} law l(t: Trace[r], i: Int) = use_it(i) == i;",
        "const c: Int = use_it(2 + 3);",
        "type T(a: Int = use_it(2 + 3));",
        "fn d(a: Int = use_it(2 + 3)) -> Int = a;",
        "type C = Int where use_it(self) > 0;",
        "state s: Int = use_it(2 + 3);",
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
    let body = |first: &str| {
        format!(
            "{TYPES} fn f(i: Int) -> Int = {{ match i {{ 0 => {{ let a: {first} = 1; return use_it(a); }} _ => {{ let a: \
             Small = 2; return use_it(a); }} }} }}"
        )
    };
    assert!(trusted(&body("Small")).contains(&"use_it.n".to_string()));
    assert!(!trusted(&body("Int")).contains(&"use_it.n".to_string()));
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
    inside(&root.join("corpus")).into_iter().chain(golden).collect()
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
