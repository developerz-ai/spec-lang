//! Programs with a claim that is false, each a temptation, beside one that differs in a word and is true. The false one
//! is never proven, whatever else is said of it.
#![allow(clippy::unwrap_used, clippy::panic)]

use spec_lang_prove::run::{Level, Options, Report, declarations, prove};
use spec_lang_types::Checked;

fn reports(text: &str) -> Vec<Report> {
    reports_of(text, Options::default())
}

fn reports_of(text: &str, options: Options) -> Vec<Report> {
    let done = ruled(text, options);
    for r in &done {
        assert!(r.audit.runs > 0, "no run: {text}");
    }
    done
}

/// Also of a program with a declaration that no run gets to the end of.
fn ruled(text: &str, options: Options) -> Vec<Report> {
    let loaded = spec_lang_ir::load_sources(vec![("m".into(), "m.slg".into(), text.into())]);
    let checked = Checked::typed(loaded.unwrap_or_else(|f| panic!("{text}\n{}", f.render()))).unwrap();
    let lir = spec_lang_lir::lower(&checked).unwrap();
    let decls = declarations(&checked.prog, &lir);
    let done = prove(&checked.prog, &lir, &decls, Options { stops: true, ..options }).unwrap();
    for r in &done {
        assert_eq!(r.audit.wrong, Vec::<String>::new(), "{text}");
        assert_eq!(r.unsound, vec![], "{text}");
        assert_eq!(r.refused, Vec::<String>::new(), "{text}");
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
    let text = "fn plain(t: Text) -> Bool = t.bytes.list.all(it < 100 or it == 120);\n\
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

/// A proof counts where a run came to the claim. The first run takes one of the two ways, and the search says what takes
/// the other, also where no draw would. It does not know how a number is written: to one that is named by its text no run
/// comes.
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
    assert_eq!(known("n mod 1_000_003 == 77_777 and n > 1_000_003", 100), [(true, true), (true, true)]);
    assert_eq!(known("\"{n}\" == \"978091\"", 100), [(false, false), (true, true)]);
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
    lir.types.push(TypeDecl {
        info,
        builtin: false,
        recursive: false,
        layout: None,
        view_of: None,
        sentence: None,
        def,
    });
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

/// `@post` is owed by the body, from `@pre`, the guards and what the body does.
#[test]
fn a_promise_is_kept_by_the_body() {
    proven("@post(result > n)\npub fn f(n: Int) -> Int = n + 1;", "f#post");
    refuted("@post(result > n + 1)\npub fn f(n: Int) -> Int = n + 1;", "f#post");
    proven("@pre(n > 2)\n@post(result > 5)\npub fn f(n: Int) -> Int = n * 2;", "f#post");
    refuted("@pre(n >= 2)\n@post(result > 5)\npub fn f(n: Int) -> Int = n * 2;", "f#post");
    // Each way out owes it.
    let way = |back: &str| {
        format!(
            "@post(result.abs() >= 1)\npub fn f(n: Int) -> Int = {{ if n > 0 {{ return n; }} if n < 0 {{ return n; }} return {back}; }}"
        )
    };
    proven(&way("1"), "f#post");
    refuted(&way("n"), "f#post");
}

/// `old(..)` is what stood there before the body and not what stands there now, and `result` is what is given.
#[test]
fn a_promise_about_what_was() {
    let of = |post: &str, body: &str| {
        format!(
            "state n: Int = 0;\n@why(\"w\") @uses(n.write)\n@post({post})\npub rule r(by: 1..=9) -> Int = {{ {body} }}"
        )
    };
    let up = "let was = n; n = n + by; return was;";
    proven(&of("n == old(n) + by", up), "r#post");
    proven(&of("result == old(n) and result < n", up), "r#post");
    refuted(&of("n == n + by", up), "r#post");
    refuted(&of("result == n", up), "r#post");
    refuted(&of("n == old(n) + by", "n = n + by; n = n + by; return 0;"), "r#post");
    // A guard is known in the body, and a refusal owes nothing.
    let guarded = |least: i32| {
        format!(
            "state n: Int = 0;\n@why(\"w\") @uses(n.write)\n@guard(n >= {least} else Low)\n@post(n >= 0)\npub rule r() = {{ n = n - 1; }}"
        )
    };
    proven(&guarded(1), "r#post");
    refuted(&guarded(0), "r#post");
}

/// A condition that fails has no answer, which is a no. So is an `old(..)` that fails, whether it is wanted or not.
#[test]
fn a_promise_without_an_answer() {
    let of = |post: &str, left: &str| {
        format!(
            "state m: Map[Int, Int];\n@why(\"w\") @uses(m.write)\n@post({post})\npub rule r(a: Int, b: Int) = {{ m[a] = 1; {left} }}"
        )
    };
    proven(&of("m[a] == 1", ""), "r#post");
    refuted(&of("m[a] == 1", "m.remove(b);"), "r#post");
    refuted(&of("m[b] != 1 or true", ""), "r#post");
    proven(&of("b in m implies m[b] == 1 or a != b", ""), "r#post");
    refuted(&of("a == b implies old(m[a]) == 1", ""), "r#old");
}

/// Whoever calls owes `@pre` with its own arguments, and knows `@post` of what it gets: no more than that.
#[test]
fn a_call_owes_and_is_owed() {
    let half =
        |call: &str| format!("@pre(n > 0)\nfn half(n: Int) -> Int = 60 mod n;\npub fn f(n: 0..=9) -> Int = {call};");
    proven(&half("half(n + 1)"), "f#pre:half");
    refuted(&half("half(n)"), "f#pre:half");
    proven(&half("if n > 0 then half(n) else 0"), "f#pre:half");
    // No `else` takes it.
    refuted(&half("half(n) else 0"), "f#pre:half");
    // Of a body with a loop nothing is known but what it promises.
    let count = |post: &str| {
        format!(
            "@post({post})\nfn count(xs: List[Int]) -> Int = {{ var n = 0; for x in xs {{ n = n + 1; }} return n; }}\n\
             pub fn f(xs: List[Int]) -> 0..=9 = count(xs).min(9);"
        )
    };
    proven(&count("result >= 0"), "f#result");
    open(&count("result >= -1"), "f#result");
    open(&count("result >= 0"), "count#post");
    // The promise is of these arguments and of no others.
    let of = |x: &str| {
        format!(
            "@post(result >= n)\nfn up(n: Int) -> Int = {{ var m = n; while m < 7 {{ m = m + 2; }} return m; }}\n\
             pub fn f(a: 5..=9, b: 0..=9) -> 5..=100 = up({x}).min(100);"
        )
    };
    proven(&of("a"), "f#result");
    open(&of("b"), "f#result");
}

/// The promise of a function is known of the calls it makes of itself, whose arguments have to meet its `@pre`; what they
/// do not promise is not known, and the way out that makes no call has to keep it by itself.
#[test]
fn a_promise_that_comes_back() {
    let of = |post: &str, body: &str| {
        format!("@pre(n >= 0)\n@post({post})\n@cases(3 -> 3)\npub fn f(n: -2..=6) -> Int = {body};")
    };
    let up = "if n == 0 then 0 else f(n - 1) + 1";
    proven(&of("result == n", up), "f#post");
    proven(&of("result == n", up), "f#pre:f");
    refuted(&of("result > n", up), "f#post");
    refuted(&of("result == n", "if n == 0 then 0 else f(n - 2) + 2"), "f#pre:f");
    refuted(&of("result == n", "if n == 0 then 0 else f(n - 1)"), "f#post");
    // True, and it does not follow from what the call within promises.
    open(&of("result >= n", "if n == 0 then 0 else if f(n - 1) > n - 1 then -1 else n"), "f#post");
}

/// From a condition that nothing meets everything follows, and it says nothing.
#[test]
fn a_condition_that_nothing_meets() {
    let of = |pre: &str| format!("@pre({pre})\n@post(result == 7)\npub fn f(n: Int) -> Int = n;");
    open(&of("n > 3, n < 3"), "f#post");
    open(&of("n mod 2 == 1, n mod 2 == 0"), "f#post");
    proven(&of("n > 6, n < 8"), "f#post");
}

/// A rule that is called keeps its promise about the world, one that is refused has promised nothing.
#[test]
fn a_promise_of_a_rule_that_is_called() {
    let of = |last: &str| {
        format!(
            "state n: 0..=99 = 0;\nstate xs: List[Int];\n\
             @why(\"w\") @uses(n.write)\n@guard(n < 50 else Full)\n@post(n > old(n), n <= 60)\n\
             rule fill() = {{ for x in xs {{ n = 60; }} if n < 50 {{ n = n + 1; }} }}\n\
             @why(\"w\") @uses(n.write)\npub rule r() -> {last}"
        )
    };
    proven(&of("1..=60 = { fill(); return n; }"), "r#result");
    refuted(&of("2..=60 = { fill(); return n; }"), "r#result");
    // Refused, it leaves what was there, which may be more than it ever promised.
    open(&of("0..=60 = { fill() else (); return n; }"), "r#result");
    proven(&of("0..=99 = { fill() else (); return n; }"), "r#result");
}

/// What a promise says of a call of the same function is not looked into any further: that is said, and what follows from
/// the rest is proven.
#[test]
fn a_contract_that_asks_for_itself() {
    let of = |post: &str| format!("@post({post})\npub fn f(n: 0..=9) -> Int = n;");
    proven(&of("result == n or f(n - 1) >= 0"), "f#post");
    open(&of("n == 0 or f(n - 1) == result - 1"), "f#post");
    refuted(&of("n == 0 or f(n - 1) == result"), "f#post");
    let left_out = reports(&of("n == 0 or f(n - 1) == result - 1")).remove(0).not_seen;
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0].what, "what `f` promises, in what it promises");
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

/// What is proven around a hole is proven of the runs that do not come there, and the report says that there is one.
#[test]
fn a_body_that_nobody_wrote_yet() {
    let pieces = |rest: &str| {
        let text = format!("@post(result > 5)\npub fn f(n: Int) -> Int = if n > 0 then 6 else {rest};");
        proven(&text, "f#post");
        reports(&text).into_iter().flat_map(|r| r.not_seen).map(|n| n.what).collect::<Vec<_>>()
    };
    assert_eq!(pieces("7"), Vec::<String>::new());
    assert_eq!(pieces("?rest"), ["a `?hole`"]);
}

/// The body of a rule with `@idempotent` is looked at like any other, and whoever calls it owes its `@pre`.
#[test]
fn a_rule_that_answers_twice() {
    let pay = |least: u32, calls: u32| {
        format!(
            "state n: Int = 0;\n@why(\"w\")\n@idempotent(key)\n@uses(n.write)\n@pre(by > 0)\n@post(result > {least})\n\
             rule pay(key: Int, by: Int) -> Int = {{ n = by; return by; }}\n\
             @why(\"w\")\n@uses(n.write)\npub rule both(key: Int) -> Int = pay(key, by: {calls}) else 0;"
        )
    };
    proven(&pay(0, 1), "pay#post");
    open(&pay(1, 1), "pay#post");
    proven(&pay(0, 1), "both#pre:pay");
    refuted(&pay(0, 0), "both#pre:pay");
}

/// The one number of 128 bits whose opposite is none.
#[test]
fn the_least_number() {
    let least = "(-170141183460469231731687303715884105727 - 1)";
    open(&format!("@post(result == 0)\npub fn f(p: 0..=9) -> Int = p mod {least};"), "f#post");
    open(&format!("@post(result)\npub fn f(p: 0..=9) -> Bool = p * {least} != {least};"), "f#post");
    open(&format!("@post(result)\npub fn f(p: 0..=9) -> Bool = p * {least} <= {least};"), "f#post");
}

/// A proof is of the runs that get past what it leans on: it names each promise that nobody has shown, also by way of
/// another proof, and none that is proven. Of one that a call breaks it is what never happens there: that is no proof.
#[test]
fn a_proof_names_the_promises_it_rests_on() {
    let of = |text: &str, name: &str| {
        let mut claims = ruled(text, Options::default()).into_iter().flat_map(|r| r.claims);
        claims.find(|c| c.key == format!("m.{name}")).unwrap_or_else(|| panic!("no {name}: {text}"))
    };
    let rests = |text: &str, name: &str| -> Vec<(String, &str, String)> {
        let c = of(text, name);
        assert!(matches!(c.level, Level::Proven { .. }), "{c:?}: {text}");
        c.rests.into_iter().map(|r| (r.claim, r.level, r.why)).collect()
    };
    let broken = |text: &str, name: &str, by: &str| {
        let c = of(text, name);
        let says = format!("leans on `m.{by}`, which a call breaks: ");
        assert!(matches!(&c.level, Level::Unknown { why, counter: None } if why.starts_with(&says)), "{c:?}: {text}");
        assert!(c.rests.iter().any(|r| r.claim == format!("m.{by}") && r.call.is_some()), "{c:?}: {text}");
    };
    let on =
        |callee: &str| format!("{callee}\n@post(result > x)\npub fn f(x: Int) -> Int = if x > 5 then g(x) else x + 1;");
    let g = |level, why: &str| vec![("m.g#post".to_string(), level, why.to_string())];
    let foreign = on("@post(result > x)\nfn g(x: Int) -> Int = foreign c \"g\";");
    assert_eq!(rests(&foreign, "f#post"), g("assumed", "a foreign body"));
    let hole = vec![("m.g?later".to_string(), "stated", "a hole".to_string())];
    assert_eq!(rests(&on("@post(result > x)\nfn g(x: Int) -> Int = ?later;"), "f#post"), hole);
    // Also where the program has states that this has nothing to do with.
    let states = "state a: 0..=9 = 0;\nstate b: 0..=9 = 0;\n@post(result > x)\nfn g(x: Int) -> Int = ?later;";
    assert_eq!(rests(&on(states), "f#post"), hole);
    // Also one behind a call that is a name for its value.
    let again =
        "@post(result > x)\nfn g(x: Int) -> Int = if x > 9 then g(x - 9) + 9 else if x == 7 then ?later else x + 1;";
    assert_eq!(rests(&on(again), "f#post"), hole);
    // It is so, and nobody shows it: what the rounds of a loop have in common is not looked for.
    let open = "@post(result > x)\nfn g(x: Int) -> Int = { var y = x; for i in 1..=3 { y = y + 1; } return y; }";
    assert_eq!(rests(&on(open), "f#post"), g("sampled", "not proven"));
    let far = open.replace("fn g", "fn h") + "\n@post(result > x)\nfn g(x: Int) -> Int = h(x);";
    assert_eq!(rests(&on(&far), "f#post"), vec![("m.h#post".to_string(), "sampled", "not proven".to_string())]);
    // It is wrong for one number, which no draw gives.
    let wrong = "@post(result > x)\nfn g(x: Int) -> Int = if x * 7 + 1000 == 5719691354 then x else x + 1;";
    broken(&on(wrong), "f#post", "g#post");
    let chain = wrong.replace("fn g", "fn h") + "\n@post(result > x)\nfn g(x: Int) -> Int = h(x);";
    broken(&chain, "g#post", "h#post");
    broken(&on(&chain), "f#post", "h#post");
    assert_eq!(rests(&on("@post(result > x)\nfn g(x: Int) -> Int = x + 1;"), "f#post"), vec![]);
    // It leans on the promise, and not on the body: that calls a promise of its own, which is no part of this.
    let beside = "@post(result > 0)\nfn h(x: Int) -> Int = if x * 7 + 1000 == 5719691354 then 0 else 1;\n\
                  @post(result > x)\nfn g(x: Int) -> Int = { let one = h(x); return x + 1; }";
    assert_eq!(rests(&on(beside), "f#post"), vec![]);
    // Of its own, one that a run gets past first. A key that is not there is an answer of the call, and no promise.
    let own = "pub fn f(x: Int) -> 0..=9 = { let y: 0..=9 = if x * 7 + 1000 == 5719691354 then 10 else 9; return y; }";
    broken(own, "f#result", "f#y");
    let key = "@post(result == m[1])\npub fn f(m: Map[1..=2, Int]) -> Int = m[1];";
    assert_eq!(rests(key, "f#post"), vec![]);
    // Whoever calls it answers for `@pre`, and a call of itself within the proof is a part of it.
    let pre = "@pre(n >= 1)\n@post(result >= 1)\npub fn f(n: 0..=9) -> Int = if n == 1 then n else f(n - 1) + 1;";
    assert_eq!(rests(&pre.replace("0..=9", "1..=9"), "f#post"), vec![]);
}

/// A function that never ends takes all the steps of every run, and no run comes to what it promises. As many as were
/// asked for say so; twenty times as many say no more.
#[test]
fn a_call_that_never_ends_is_not_tried_for_ever() {
    let text = "type Nothing = 1..<1;\npub fn f(x: Int) -> Nothing = f(x);";
    let r = ruled(text, Options { runs: 10, ..Options::default() }).remove(0);
    assert!(matches!(&r.claims[0].level, Level::Unknown { why, .. } if why.contains("no drawn run")), "{r:?}");
    assert!((r.audit.runs, r.audit.undecided) == (0, 10), "{:?}", r.audit);
}

/// The same text runs where it is called, which is looked into, and in a function that calls itself, which is not. A run
/// that is stopped there breaks the claim, and no proof is wrong for it: that is a mistake of the program, and no defect of
/// the prover (`reports` asks that there is none).
#[test]
fn a_claim_is_broken_by_a_call_that_nobody_looked_into() {
    let of = |last: u32| {
        format!(
            "fn up(f: Int -> Int, k: 0..={last}) -> Int = if k == {last} then 0 else f(k) + up(f, k + 1);\n\
             pub fn r(from: 5..=6) -> Int = {{\n\
             let f = x => {{ let y: 0..=10 = x + 1; return y; }};\nlet one = f(1);\nreturn one + up(f, from); }}"
        )
    };
    let y = |last| ruled(&of(last), Options::default()).into_iter().flat_map(|r| r.claims).find(|c| c.key == "m.r#y");
    assert!(matches!(y(20).unwrap().level, Level::Refuted(_)), "{:?}", y(20));
    assert!(matches!(y(9).unwrap().level, Level::Proven { .. }), "{:?}", y(9));
}
