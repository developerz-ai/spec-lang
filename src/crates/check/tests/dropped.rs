//! A statement does something, or it is refused with what was probably meant.

#![allow(clippy::unwrap_used, clippy::panic)]

use spec_lang_check::check;
use spec_lang_diag::Diag;

const DECLS: &str = "type Job(done: Bool, no: Int);
state order: List[Int];
state jobs: Map[Int, Job];
state last: Job = Job(false, no: 0);
fn twice(n: Int) -> Int = n * 2;
fn first(xs: List[Int]) -> Int = xs[0];
fn first_of_twice(xs: List[Int]) -> Int = twice(first(xs));
fn handled(xs: List[Int]) -> Int = first(xs) else 0;
fn later(n: Int) -> Int = ?later;
fn odd(n: Int) -> Bool = n mod 2 == 1;
fn split(n: Int, by: Int) -> Int = n mod by;
rule count() -> Int = order.size;
rule add(n: Int) -> Int = { order.push(n); return order.size; }
rule add_twice(n: Int) -> Int = add(n) + add(n);
@guard(n > 0 else TooSmall)
rule asked(n: Int) -> Int = n;
";

fn errors(line: &str) -> Vec<Diag> {
    let sources = vec![("m".into(), "m.slg".into(), format!("{DECLS}{line}\n"))];
    let p = spec_lang_ir::load_sources(sources).unwrap_or_else(|f| panic!("{line}: {}", f.render()));
    check(p).map_or_else(|f| f.errors, |_| Vec::new())
}

/// `line` with the edit of its only mistake made.
fn mended(line: &str) -> String {
    let found = errors(line);
    let [d] = found.as_slice() else { panic!("{line}: {found:#?}") };
    assert_eq!(d.code, "E-TYPE-MISMATCH", "{line}");
    let [edit] = d.edits.as_slice() else { panic!("{line}: {d:#?}") };
    let (lo, hi) = (edit.span.lo as usize - DECLS.len(), edit.span.hi as usize - DECLS.len());
    let mut out = line.to_string();
    out.replace_range(lo..hi, &edit.text);
    out
}

#[test]
fn what_does_nothing_is_mended_with_what_was_meant() {
    let rule = |body: &str| format!("rule r(k: Int) = {{ {body} }}");
    for (wrong, right) in [
        ("order.sort();", "order = order.sort();"),
        ("order.map(it + 1);", "order = order.map(it + 1);"),
        ("jobs[k].with(done: true);", "jobs[k] = jobs[k].with(done: true);"),
        ("last.with(no: k);", "last = last.with(no: k);"),
        ("last.no == k;", "last.no = k;"),
        ("order == [k];", "order = [k];"),
        ("var xs = order; xs.reversed(); order = xs;", "var xs = order; xs = xs.reversed(); order = xs;"),
        ("let xs = order; xs.reversed(); order = xs;", "let xs = order;  order = xs;"),
        ("k;", ""),
        ("twice(k);", ""),
        ("handled(order);", ""),
        ("count();", ""),
        ("odd(k);", ""),
        ("k mod 2;", ""),
        ("first(order) else 1;", ""),
        ("order.sum();", ""),
        ("jobs.get(k);", ""),
        ("order.map(x => { var y = x; y = y + 1; return y; }).size;", ""),
        ("match k { 1 => add(1); _ => twice(k); }", "match k { 1 => add(1); _ => {} }"),
        ("match k { 1 => { twice(k); } _ => add(1); }", "match k { 1 => {  } _ => add(1); }"),
        ("match k { 1 => { return; } _ => twice(k); }", "match k { 1 => { return; } _ => {} }"),
        (
            "match k { 1 => match k { 1 => k; _ => {} } _ => {} }",
            "match k { 1 => match k { 1 => {} _ => {} } _ => {} }",
        ),
    ] {
        assert_eq!(mended(&rule(wrong)), rule(right));
        assert!(errors(&rule(right)).is_empty(), "{right}");
    }
    let test = |body: &str| format!("test t = {{ {body} }}");
    for (wrong, right) in [
        ("add(1); order == [1];", "add(1); assert order == [1];"),
        ("add(1); order.contains(1);", "add(1); assert order.contains(1);"),
    ] {
        assert_eq!(mended(&test(wrong)), test(right));
        assert!(errors(&test(right)).is_empty(), "{right}");
    }
}

#[test]
fn what_writes_has_an_effect_or_can_fail_is_a_statement() {
    for body in [
        "add(k);",
        "add_twice(k);",
        "add(k) else 0;",
        "try_call(add(k));",
        "asked(k);",
        "first(order);",
        "first_of_twice(order);",
        "order[k];",
        "jobs[k].no;",
        "split(1, by: k);",
        "later(k);",
        "?later;",
        "twice(first(order));",
        "[first(order)];",
        "order.sum(first([it]));",
        "if k > 1 then add(1) else 0;",
        "match k { 1 => ?one; _ => ?other; }",
        "match k { 1 => add(1); _ => {} }",
    ] {
        let line = format!("rule r(k: Int) = {{ {body} }}");
        let found = errors(&line);
        assert!(found.is_empty(), "{line}: {found:#?}");
    }
}

/// Two calls that call each other are looked at once, and each is as able to fail as the other.
#[test]
fn a_failure_is_found_through_calls_in_a_circle() {
    let circle = |end: &str| {
        format!(
            "fn even(n: Int, xs: List[Int]) -> Int = if n == 0 then {end} else uneven(n - 1, xs);
fn uneven(n: Int, xs: List[Int]) -> Int = if n == 0 then 1 else even(n - 1, xs);
rule r(k: Int) = {{ even(k, order); uneven(k, order); }}"
        )
    };
    assert!(errors(&circle("xs[0]")).is_empty());
    assert_eq!(errors(&circle("0")).len(), 2);
}
