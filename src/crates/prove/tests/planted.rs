//! Programs with a claim that is false, each a temptation, beside one that differs in a word and is true. The false one
//! is never proven, whatever else is said of it.
#![allow(clippy::unwrap_used, clippy::panic)]

use spec_lang_prove::run::{Level, Options, Report, declarations, prove};
use spec_lang_types::Checked;

fn reports(text: &str) -> Vec<Report> {
    reports_of(text, Options::default())
}

fn reports_of(text: &str, options: Options) -> Vec<Report> {
    let loaded = spec_lang_ir::load_sources(vec![("m".into(), "m.slg".into(), text.into())]);
    let checked = Checked::typed(loaded.unwrap_or_else(|f| panic!("{text}\n{}", f.render()))).unwrap();
    let lir = spec_lang_lir::lower(&checked).unwrap();
    let decls = declarations(&checked.prog, &lir);
    let done = prove(&checked.prog, &lir, &decls, options).unwrap();
    for r in &done {
        assert_eq!(r.audit.wrong, Vec::<String>::new(), "{text}");
        assert_eq!(r.unsound, Vec::<String>::new(), "{text}");
        assert_eq!(r.refused, Vec::<String>::new(), "{text}");
        assert!(r.audit.runs > 0, "no run: {text}");
    }
    done
}

/// The claims called `name`, `f#at`, of a program.
fn levels(text: &str, name: &str) -> Vec<Level> {
    let all: Vec<Level> = reports(text)
        .into_iter()
        .flat_map(|r| r.claims)
        .filter(|c| c.key == format!("m.{name}"))
        .map(|c| c.level)
        .collect();
    assert!(!all.is_empty(), "no claim {name}: {text}");
    all
}

fn proven(text: &str, name: &str) {
    for l in levels(text, name) {
        assert!(matches!(l, Level::Proven { .. }), "{name} is {l:?}: {text}");
    }
}

/// A run was found that breaks it.
fn refuted(text: &str, name: &str) {
    assert!(levels(text, name).iter().any(|l| matches!(l, Level::Refuted(_))), "{name}: {text}");
}

/// Not proven, whether a run was found or not.
fn open(text: &str, name: &str) {
    assert!(levels(text, name).iter().any(|l| !matches!(l, Level::Proven { .. })), "{name}: {text}");
}

#[test]
fn a_range_is_off_by_one() {
    proven("pub fn f(n: 0..=9) -> 1..=10 = n + 1;", "f#result");
    refuted("pub fn f(n: 0..=10) -> 1..=10 = n + 1;", "f#result");
    proven("pub fn f(n: 0..<10) -> 1..=10 = n + 1;", "f#result");
    proven("pub fn f(n: Int) -> 0..=9 = if n >= 0 and n <= 9 then n else 0;", "f#result");
    refuted("pub fn f(n: Int) -> 0..=9 = if n >= 0 or n <= 9 then n else 0;", "f#result");
}

/// The default of `below` calls `steps` and leaves `below` out there. As terms that has no end, so nothing is known of it;
/// a call that says it, and defaults that lean on each other and end, are looked into.
#[test]
fn a_default_that_leaves_itself_out() {
    let steps = "fn steps(n: 0..=9, below: Int = if n > 0 then steps(n - 1) + 1 else 0) -> Int = below;";
    open(&format!("{steps}\npub fn down(n: 0..=9) -> 0..=9 = steps(n);"), "down#result");
    proven(&format!("{steps}\npub fn said(n: 0..=9) -> 0..=9 = steps(n, below: n);"), "said#result");
    let circle = "fn far(n: Int, more: Int = near(1)) -> Int = more + n;
        fn near(n: Int, by: Int = if n > 0 then far(0, more: 2) else 3) -> Int = n * by;";
    proven(&format!("{circle}\npub fn there(n: 0..=9) -> 2..=11 = far(n);"), "there#result");
}

#[test]
fn whole_numbers_are_not_fractions() {
    proven("pub fn f(n: Int) -> 0..=6 = n mod 7;", "f#result");
    refuted("pub fn f(n: Int) -> 0..=5 = n mod 7;", "f#result");
    // Floored: it has the sign of the divisor.
    refuted("pub fn f(n: Int) -> 0..=6 = n mod -7;", "f#result");
    proven("pub fn f(n: Int) -> -6..=0 = n mod -7;", "f#result");
    proven("pub fn f(n: Int) -> 0..=0 = if 2 * n == 7 then 1 else 0;", "f#result");
    refuted("pub fn f(n: Int) -> 0..=0 = if 2 * n == 8 then 1 else 0;", "f#result");
}

#[test]
fn a_product_of_two_signs() {
    proven("pub fn f(a: 0..=9, b: 0..=9) -> 0..=81 = a * b;", "f#result");
    refuted("pub fn f(a: -9..=9, b: 0..=9) -> 0..=81 = a * b;", "f#result");
    refuted("pub fn f(a: 0..=9, b: 0..=9) -> 0..=80 = a * b;", "f#result");
}

#[test]
fn an_index_that_is_almost_there() {
    let at = |guard: &str| format!("pub fn f(xs: List[Int], i: Int) -> Int = if {guard} then xs[i] else 0;");
    proven(&at("0 <= i and i < xs.size"), "f#[]");
    refuted(&at("0 <= i and i <= xs.size"), "f#[]");
    refuted(&at("i < xs.size"), "f#[]");
}

#[test]
fn a_divisor_that_may_be_nothing() {
    proven("pub fn f(a: Int, m: Int) -> Int = if m > 0 then a mod m else 0;", "f#mod");
    refuted("pub fn f(a: Int, m: Int) -> Int = if m >= 0 then a mod m else 0;", "f#mod");
}

#[test]
fn a_key_that_was_taken_out() {
    let of = |second: &str| {
        format!(
            "state m: Map[Int, 0..=9];\n\
             @why(\"w\") @uses(m.write)\n\
             pub rule r(a: Int, b: Int) -> Int = {{ m[a] = 1; m.remove(b); return m[{second}]; }}"
        )
    };
    refuted(&of("a"), "r#[]");
    let kept = "state m: Map[Int, 0..=9];\n\
                @why(\"w\") @uses(m.write)\n\
                pub rule r(a: Int, b: Int) -> Int = { m[b] = 2; m[a] = 1; return m[b]; }";
    proven(kept, "r#[]");
}

#[test]
fn a_value_read_before_the_write() {
    // `x` is what `n` was.
    let stale = "state n: 0..=5 = 0;\n\
                 @why(\"w\") @uses(n.write)\n\
                 pub rule r() = { let x = n; if n < 5 { n = n + 1; } n = x + 1; }";
    open(stale, "r#n~2");
    let fresh = "state n: 0..=5 = 0;\n\
                 @why(\"w\") @uses(n.write)\n\
                 pub rule r() = { let x = n; if x < 5 { n = x + 1; } }";
    proven(fresh, "r#n");
}

#[test]
fn a_loop_forgets_what_it_writes() {
    let twice = "pub fn f(xs: List[Int]) -> 0..=1 = { var n = 0; for x in xs { n = n + 1; } return n; }";
    refuted(twice, "f#result");
    let untouched = "pub fn f(xs: List[Int]) -> 0..=1 = { var n = 0; var k = 1; for x in xs { n = n + 1; } return k; }";
    proven(untouched, "f#result");
    // After the first round `k` is another one.
    let inside = "pub fn f(xs: List[Int]) -> Int = {\n\
                  var k: 0..=9 = 1; var s = 0; for x in xs { let y: 1..=1 = k; k = 2; s = s + y; } return s; }";
    refuted(inside, "f#y");
}

#[test]
fn a_failure_that_is_handled_leaves_no_trace_of_what_it_did() {
    let of = |last: &str| {
        format!(
            "state n: Int = 0;\n\
             @why(\"w\") @uses(n.write)\n\
             rule inner(k: Int) = {{ n = 7; if k > 0 {{ fail Full; }} }}\n\
             @why(\"w\") @uses(n.write)\n\
             pub rule outer(k: Int) -> {last} = {{ n = 1; inner(k) else (); return n; }}"
        )
    };
    proven(&of("1..=7"), "outer#result");
    refuted(&of("7..=7"), "outer#result");
    refuted(&of("1..=1"), "outer#result");
}

#[test]
fn a_member_of_one_list_is_none_of_another() {
    let of = |range: &str| {
        format!(
            "pub fn f(xs: List[Int], ys: List[Int]) -> Bool =\n\
             xs.filter(it > 3 and it < 9).all(x => {{ let z: {range} = x; return z in ys; }});"
        )
    };
    proven(&of("4..=8"), "f#z");
    refuted(&of("4..=7"), "f#z");
    refuted(&of("5..=8"), "f#z");
}

/// What is said of a list without its third item must not be said of a list that has none.
#[test]
fn an_item_taken_from_nowhere() {
    let of = |last: &str| {
        format!(
            "state xs: List[Int];\n\
             @why(\"w\") @uses(xs.write)\n\
             rule out(i: Int) -> Int = {{ xs.remove(i); return xs.size; }}\n\
             @why(\"w\") @uses(xs.write)\n\
             pub rule r(i: Int) -> {last} = {{ let n = out(i) else -1; if n == -1 {{ return xs.size; }} return n + 1; }}"
        )
    };
    refuted(&of("1..=1000000000000000000000000"), "r#result");
    let two = "pub fn f(xs: List[Int], p: Int) -> 0..=0 = {\n\
               let both = at => { var a = xs; var b = xs; a.insert(at, 1); b.insert(at, 2); return a[0] + b[0]; };\n\
               let n = both(p) else 0;\n\
               return if p < 0 then 1 else 0; }";
    refuted(two, "f#result");
}

/// The audit knows that a condition within another is false of a member it has not looked for.
#[test]
fn a_condition_within_a_condition() {
    let text = "fn plain(t: Text) -> Bool = t.bytes.all(it < 100 or it == 120);\n\
                pub fn f(ts: List[Text]) -> Int = ts.position(not plain(it)) else ts.size;\n\
                pub fn g(ts: List[Text]) -> 0..=9 = if ts.all(plain(it)) then 1 else 2;";
    reports(text);
    proven(text, "g#result");
}

/// Two values that are not equal and not of one variant: no field of the one is held against a field of the other.
#[test]
fn values_of_two_variants() {
    let text = "type E = Num(n: 0..=9) | Name(t: Text);\n\
                pub fn f(a: E, b: E) -> 0..=9 = {\n\
                if a == b { return 0; }\n\
                return match a { Num(n) => match b { Name(_) => n; Num(m) => m; } Name(_) => 1; } }";
    proven(text, "f#result");
}

/// A proof counts where a run came to the claim. The first run takes one of the two ways, and more are drawn until one
/// takes the other; to a number that no draw gives and no test names, none ever comes.
#[test]
fn a_claim_no_run_came_to() {
    let known = |only: &str, runs| {
        let text = format!(
            "pub fn f(n: Int) -> Int = {{\n\
             if {only} {{ let big: 6..=9 = n.clamp(6, hi: 9); return big; }}\n\
             let small: 0..=5 = n.clamp(0, hi: 5);\n\
             return small; }}"
        );
        let done = reports_of(&text, Options { runs, ..Options::default() });
        let lets =
            done.into_iter().flat_map(|r| r.claims).filter(|c| c.key.ends_with("big") || c.key.ends_with("small"));
        lets.map(|c| (matches!(c.level, Level::Proven { .. }), c.reached > 0)).collect::<Vec<_>>()
    };
    assert_eq!(known("n > 5", 1), [(true, true), (true, true)]);
    let never_drawn = "n mod 1_000_003 == 77_777 and n > 1_000_003";
    assert_eq!(known(never_drawn, 100), [(false, false), (true, true)]);
}

/// A claim about a member of a list is tried by the runs that come to it.
#[test]
fn a_claim_of_every_member() {
    let text = "pub fn f(xs: List[0..=9]) -> List[Int] = xs.map(x => { let y: 1..=10 = x + 1; return y; });";
    let of: Vec<_> = reports(text).into_iter().flat_map(|r| r.claims).filter(|c| c.key == "m.f#y").collect();
    assert!(matches!(of[0].level, Level::Proven { .. }) && of[0].reached > 0, "{of:?}");
}

/// An amount, a length of time and a quantity are the whole numbers they are counted in.
#[test]
fn amounts_are_whole_numbers() {
    let of = |most: &str| {
        format!(
            "type Price = 0USD..=500USD;\npub fn f(p: Price, off: 0USD..=5USD) -> Price = (p + off).clamp(0USD, hi: {most});"
        )
    };
    proven(&of("500USD"), "f#result");
    refuted(&of("500.01USD"), "f#result");
    proven("type Wait = 0s..=1h;\npub fn f(w: Wait) -> 0s..=2h = w + 1h;", "f#result");
    refuted("type Wait = 0s..=1h;\npub fn f(w: Wait) -> 0s..=2h = w + 61min;", "f#result");
}

/// A sum of machine words goes round, and one that does not fit is no number: nothing is said of either.
#[test]
fn a_machine_word_goes_round() {
    let text = "type Some1 = Int where self >= 1;\n\
                pub fn f(a: u8, b: u8) -> Some1 = if a > 0 then (a + b).int else 1;";
    open(text, "f#result");
    let result = reports(text).into_iter().flat_map(|r| r.claims).find(|c| c.key == "m.f#result");
    assert!(result.unwrap().reached > 50);
}

/// The LIR adds a type without a value where a program waits for nothing: a list of it is always empty.
#[test]
fn a_type_without_a_value() {
    use spec_lang_lir::{DTy, LTy, TypeDecl, TypeDef};
    let text = "state xs: List[Int];\npub fn f(n: 0..=9) -> 1..=10 = n + 1;";
    let loaded = spec_lang_ir::load_sources(vec![("m".into(), "m.slg".into(), text.into())]);
    let checked = Checked::typed(loaded.unwrap()).unwrap();
    let mut lir = spec_lang_lir::lower(&checked).unwrap();
    let none = spec_lang_ir::TypeId(u32::try_from(lir.types.len()).unwrap());
    let (info, def) = (lir.fns[0].info.clone(), TypeDef::Sum { variants: Vec::new() });
    lir.types.push(TypeDecl { info, builtin: false, recursive: false, def });
    lir.states[0].ty = LTy::list(LTy::Named(none));
    lir.states[0].check = DTy::List(Box::new(DTy::Named(none)));
    let done = prove(&checked.prog, &lir, &declarations(&checked.prog, &lir), Options::default()).unwrap();
    assert_eq!((done[0].refused.len(), done[0].count("proven")), (0, 2), "{:?}", done[0]);
}

/// What the LIR adds for a program that waits is in a module the text does not have, and nobody's declaration.
#[test]
fn what_the_lir_adds_is_not_asked_about() {
    let loaded = spec_lang_ir::load_sources(vec![("m".into(), "m.slg".into(), "pub fn f(n: Int) -> Int = n;".into())]);
    let checked = Checked::typed(loaded.unwrap()).unwrap();
    let mut lir = spec_lang_lir::lower(&checked).unwrap();
    let kernel = spec_lang_ir::ModuleId(u32::try_from(lir.modules.len()).unwrap());
    let module =
        |id| spec_lang_lir::Module { id, name: "kernel".into(), path: String::new(), vocabularies: Vec::new() };
    lir.modules.push(module(kernel));
    let mut next = spec_lang_lir::lower(&checked).unwrap().fns.swap_remove(0);
    (next.info.module, next.info.qualified) = (kernel, "kernel.next".into());
    lir.fns.push(next);
    let names: Vec<_> = declarations(&checked.prog, &lir).iter().map(|d| d.info(&lir).qualified.clone()).collect();
    assert_eq!(names, ["m.f"]);
}

/// An argument is owed where the call is, and a run that gets past the call came to it: also inside a lambda, which the
/// terms look at with any member.
#[test]
fn an_argument_is_owed_at_the_call() {
    let text = "fn twice(n: 0..=9) -> Int = n * 2;\n\
                pub fn f(xs: List[0..=9]) -> List[Int] = xs.map(x => twice(x));";
    let of: Vec<_> = reports(text).into_iter().flat_map(|r| r.claims).filter(|c| c.key == "m.f#arg:twice.n").collect();
    assert!(matches!(of[0].level, Level::Proven { .. }) && of[0].reached > 0, "{of:?}");
    assert_eq!(&text[of[0].span.lo as usize..of[0].span.hi as usize], "twice(x)");
}

/// No drawn text is such a word: the test of the program has one.
#[test]
fn the_calls_of_the_tests_are_runs_too() {
    let of = |test: &str| {
        let text = format!(
            "pub fn f(word: Text) -> Int = {{\n\
             if word.size == 6 and word.take(3) == \"abc\" and word.drop(3) == \"def\" {{ let small: 0..=9 = word.size; return small; }}\n\
             return 0; }}\n{test}"
        );
        let mut all = reports(&text).into_iter().flat_map(|r| r.claims);
        all.find(|c| c.key == "m.f#small").unwrap().level
    };
    assert!(matches!(of(""), Level::Unknown { .. }));
    assert!(matches!(of("test one = { f(\"abcdef\") -> 6; }"), Level::Proven { .. }));
}

/// Who can make the call that breaks a promise: a user where a trigger opens the rule, `pub` or not, the next code where
/// it is only `pub`. Of a private one no call may ever be made, so nothing is refuted.
#[test]
fn who_can_make_the_call() {
    let of = |head: &str| {
        let text =
            format!("use cli;\n{head} twice(n: Int) -> 0..=9 = {{ return n.max(0); }}\ntest t = {{ twice(4) -> 4; }}");
        let r = reports(&text).remove(0);
        let run = r.claims.iter().find_map(|c| if let Level::Refuted(k) = &c.level { Some(r.who(k)) } else { None });
        (r.caller.as_str(), run.unwrap_or_default())
    };
    let (user, says) = of("@on(cli(\"twice\"))\nrule");
    assert!(user == "user" && says.starts_with("a user can make this call: `@on(cli"), "{says}");
    let (code, says) = of("@why(\"for others\")\npub rule");
    assert!(code == "code" && says.starts_with("no user can make this call, the next code"), "{says}");
    assert!(says.ends_with("; 1 call of the program's tests gets past here"), "{says}");
    assert_eq!(of("rule"), ("module", String::new()));
}

/// The looks of a declaration run out in the middle of it: each claim is ruled on or listed as not looked into, none is
/// left out, and one that a run breaks is refuted all the same.
#[test]
fn no_claim_is_lost_where_the_looks_run_out() {
    let fields: Vec<String> = (1..=200).map(|i| format!("a{i}: 0..=9")).collect();
    let lets: String = (1..=8).map(|i| format!("let x{i}: 0..=9 = b.a{i};\n")).collect();
    let text =
        format!("type Wide({});\npub fn f(b: Wide, n: 0..=9) -> 0..=3 = {{\n{lets}return n; }}", fields.join(", "));
    let claims = |steps| {
        let r = reports_of(&text, Options { steps, ..Options::default() }).remove(0);
        assert!(
            r.not_seen.iter().all(|n| n.what.ends_with("for a claim; `--budget 2` gives twice as many")),
            "{:?}",
            r.not_seen
        );
        let refuted = r.claims.iter().any(|c| c.key == "m.f#result" && matches!(c.level, Level::Refuted(_)));
        (r.claims.len(), r.not_seen.len(), r.count("proven"), refuted)
    };
    let (all, none, proven, refuted) = claims(4_000);
    assert!(none == 0 && proven == 8 && refuted, "{all} {none} {proven} {refuted}");
    let (ruled, left, fewer, refuted) = claims(1);
    assert!(ruled + left == all && left > 0 && fewer < proven && refuted, "{ruled} {left} {fewer} {refuted}");
}

/// One of sixteen texts against one of sixteen: what is worked out of a part that both sides share is worked out once.
/// Each time anew it is hundreds of millions of times, and the body counts as too large.
#[test]
fn a_choice_against_a_choice() {
    let of = |f: fn(usize) -> String| (0..16).map(f).collect::<Vec<_>>().join(", ");
    let text = format!(
        "type Sixteen({});\n\
         pub fn f(r: Sixteen, n: 0..=15, m: 0..=15) -> 0..=1 = {{\n\
         let all = [{}];\nreturn if all[n] == all[m] then 1 else 0; }}",
        of(|i| format!("a{i}: Text")),
        of(|i| format!("r.a{i}"))
    );
    let r = reports(&text).remove(0);
    assert!(r.not_seen.is_empty(), "{:?}", r.not_seen);
    proven(&text, "f#result");
}
