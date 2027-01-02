//! `checks.rs`: every check of the program as data for the runner (`rt::runner`), in the LIR's order and with
//! `spec-lang test`'s names: `@cases` rows, scenarios with their `@given` worlds, properties, laws.

use crate::code::{As, Fx, params};
use crate::cx::Cx;
use crate::dty::{draw_for, draw_params};
use crate::kernel::Caller;
use crate::names::{ident, member};
use crate::seen::mentions;
use spec_lang_ir::{LawId, TestId};
use spec_lang_lir::node::{Expected, Expr, ExprKind, PlaceRoot};
use spec_lang_lir::pending::UNPRINTED;
use spec_lang_lir::program::{CaseTarget, CheckWhat, Given, Test};
use spec_lang_lir::{LTy, Law, Lir};

/// `path(m, a, ..)`: a test called with these arguments, `Some(..)` where the parameter has a default.
fn test_call(cx: &Cx<'_>, t: &Test, args: &[Option<String>]) -> String {
    let given = t.params.iter().zip(args).map(|(p, a)| match (a, p.default.is_some()) {
        (Some(a), true) => format!("Some({a})"),
        (Some(a), false) => a.clone(),
        (None, _) => "None".into(),
    });
    let args: Vec<String> = std::iter::once("m".to_string()).chain(given).collect();
    format!("{}({})", cx.names.path(None, t.info.module, &member(&t.info.name)), args.join(", "))
}

/// A test's steps where nobody asks what they give.
fn steps(t: &Test, call: &str) -> String {
    if t.result == LTy::Unit { call.to_string() } else { format!("{call}.map(|_| ())") }
}

fn boxed(body: &str) -> String {
    format!("Ok(Box::new(move |m: &mut Machine| {body}))")
}

/// A function of `checks.rs` that is given the machine, marked when it never touches it.
fn function(doc: &str, name: &str, ret: &str, lines: &[String]) -> String {
    let body = lines.join(" ");
    let m = if touches_m(&body) { "m" } else { "_" };
    format!("/// {doc}\nfn {name}({m}: &mut Machine) -> R<{ret}> {{ {body} }}")
}

/// Whether the text reads `m`, a closure's own parameter of that name apart.
fn touches_m(body: &str) -> bool {
    let outside = body.split("move |m: &mut Machine").next().unwrap_or(body);
    crate::code::uses(outside, "m")
}

/// Holds `got`, what a row's target gave, against what the row expects; evaluated in no scope.
fn expectation(fx: &mut Fx<'_, '_>, result: &LTy, expect: &Expected) -> Vec<String> {
    let mut lines = Vec::new();
    match expect {
        Expected::Value(e) => {
            let want = fx.value(e);
            lines.extend(want.pre.iter().cloned());
            lines.push(format!("let want: {} = {};", fx.ty(result), want.text));
            lines.push("rt::row_value(got, want)".into());
        }
        Expected::Fail { name, args } => {
            let items = args.iter().map(|a| fx.shown_value(a)).collect();
            let (pre, items) = fx.args(items, false);
            lines.extend(pre);
            let data: Vec<String> = items.iter().map(|c| format!("{}.show()", c.receiver())).collect();
            lines.push(format!("rt::row_fail(got, {name:?}, vec![{}])", data.join(", ")));
        }
    }
    lines
}

pub fn file(cx: &mut Cx<'_>) -> String {
    let lir = cx.lir;
    let mut items = Vec::new();
    let mut tests = Vec::new();
    for ti in 0..lir.tests.len() {
        tests.push(test_item(cx, TestId(ti as u32), &mut items));
    }
    let laws: Vec<String> = over_traces(lir).map(|(li, l)| law_item(cx, li, l, &mut items)).collect();
    let mut checks = Vec::new();
    for (k, c) in lir.checks.iter().enumerate() {
        let what = match &c.what {
            CheckWhat::Test(t) => format!("What::Test({})", t.index()),
            CheckWhat::Law(l) if lir.law(*l).trace.is_none() => claim_item(cx, *l, &mut items),
            CheckWhat::Law(l) => format!("What::Law({})", traced(lir, *l)),
            CheckWhat::Property(t) => {
                let f = format!("draw_{k}");
                items.push(property_item(cx, &f, lir.test(*t)));
                let mentions = mentions(&lir.test(*t).mentions, &format!("test_{}", t.index()));
                format!("What::Property {{ test: {}, mentions: {mentions}, draw: {f} }}", t.index())
            }
            CheckWhat::Case { target: CaseTarget::Test(t), args, expect } => {
                let f = format!("case_{k}");
                items.push(test_row(cx, &f, &c.name, lir.test(*t), args, expect));
                format!("What::TestCase {{ test: {}, args: {f} }}", t.index())
            }
            CheckWhat::Case { target: CaseTarget::Fn(func), args, expect } => {
                let f = format!("case_{k}");
                let d = lir.func(*func);
                let call =
                    Expr::new(ExprKind::CallFn { func: *func, args: args.clone() }, d.result.clone(), d.info.span);
                let mut fx = Fx::new(cx, None, true);
                let got = fx.expr(&call);
                let mut lines = got.pre.clone();
                let text = got.text.strip_suffix('?').unwrap_or(&got.text).to_string();
                lines.push(format!("let got = rt::settle({text})?;"));
                lines.push("rt::digest::reply(&got);".into());
                lines.extend(expectation(&mut fx, &d.result, expect));
                items.push(function(&format!("`{}`.", c.name), &f, "()", &lines));
                format!("What::Case({f})")
            }
        };
        checks.push(format!("Check {{ name: {:?}, what: {what} }},", c.name));
    }
    items.push(format!("/// Every test, by number.\npub static TESTS: &[TestDecl<Machine>] = &[{}];", tests.join(" ")));
    items.push(format!(
        "/// Every law over traces, by number.\npub static LAWS: &[LawDecl<Machine>] = &[{}];",
        laws.join(" ")
    ));
    items.push(format!(
        "/// Every check, in the order `spec-lang test` runs them.\npub static CHECKS: &[Check<Machine>] = &[{}];",
        checks.join(" ")
    ));
    items.join("\n\n")
}

/// A test as `TESTS` has it; its `@given` values become functions of their own.
fn test_item(cx: &mut Cx<'_>, id: TestId, items: &mut Vec<String>) -> String {
    let t = cx.lir.test(id);
    let given = given_items(cx, &t.info.qualified, &format!("given_{}", id.index()), &t.given, items);
    let path = cx.names.path(None, t.info.module, &member(&t.info.name));
    let run = match (t.params.is_empty(), &t.result) {
        (true, LTy::Unit) => path,
        (true, _) => format!("|m| {path}(m).map(|_| ())"),
        (false, _) => {
            "|_| Err(rt::stop(\"E-TYPE-MISMATCH\", \"a test with parameters has no one end world\"))".to_string()
        }
    };
    format!(
        "TestDecl {{ name: {:?}, has_params: {}, given: &[{given}], run: {run} }},",
        t.info.qualified,
        !t.params.is_empty(),
    )
}

/// The items of the `@given` of the test or law `of`, each a function of `items` whose name begins with `name`, where it
/// is not another test.
fn given_items(cx: &mut Cx<'_>, of: &str, name: &str, all: &[Given], items: &mut Vec<String>) -> String {
    let mut given = Vec::new();
    for (k, g) in all.iter().enumerate() {
        let f = format!("{name}_{k}");
        match g {
            Given::Test(parent) => given.push(format!("Given::Test({})", parent.index())),
            Given::Place { place, value } => {
                let PlaceRoot::State(state) = place.root else {
                    given.push(UNPRINTED.into());
                    continue;
                };
                let s = cx.lir.state(state);
                let mut fx = Fx::new(cx, None, true);
                let v = fx.value(value);
                let mut lines = Vec::new();
                if place.whole_state().is_some() {
                    lines.extend(v.pre.iter().cloned());
                    lines.push(format!("let v = {};", v.text));
                    lines.extend(fx.check(&s.check, "v", &format!("the `@given` value of {}", s.info.qualified)));
                    lines.push(format!("m.{} = v;", fx.cx.state(state)));
                } else {
                    fx.assign(place, v, &mut lines);
                }
                let to = cx.state(state);
                for since in cx.lir.kernel.iter().flat_map(|k| &k.since).filter(|x| x.state == state) {
                    let stays = crate::kernel::stays(cx, since, "m", &format!("m.{to}"));
                    lines.push(format!("m.{} = {stays};", cx.state(since.since)));
                }
                lines.push("Ok(())".into());
                let doc = format!("`@given({} -> ..)` of `{of}`.", s.info.qualified);
                items.push(function(&doc, &f, "()", &lines));
                given.push(format!("Given::State({f})"));
            }
            Given::Do(call) => {
                let mut fx = Fx::new(cx, None, true);
                // Of a rule in what it is told a test is the caller: what that emits is heard before the test begins.
                if fx.cx.lir.kernel.is_some() {
                    fx.caller = Caller::Test;
                }
                let v = fx.value(call);
                let lines = v.pre.iter().cloned().chain([format!("{};", v.text), "Ok(())".into()]).collect::<Vec<_>>();
                items.push(function(&format!("A call in `@given` of `{of}`."), &f, "()", &lines));
                given.push(format!("Given::State({f})"));
            }
            Given::Install { pretend, args } => {
                let pretend = &cx.lir.pretends[pretend.index()];
                let handler = pretend.handler.index();
                let lines = crate::pretend::install(cx, pretend, args);
                let doc = format!("`@given({}(..))` of `{of}`.", pretend.name);
                items.push(function(&doc, &f, "()", &lines));
                given.push(format!("Given::Answer({handler}, {f})"));
            }
            Given::Join { test, takes, call } => {
                let mut fx = Fx::new(cx, None, true);
                let mut lines = Vec::new();
                for (name, state) in takes {
                    let is_copy = fx.cx.copy(&fx.cx.lir.state(*state).ty);
                    let lend = if is_copy { "" } else { "&" };
                    lines.push(format!("let {} = {lend}end.{};", ident(name), fx.cx.state(*state)));
                    if !is_copy {
                        fx.lent.insert(ident(name), As::Whole);
                    }
                }
                let v = fx.value(call);
                lines.extend(v.pre.iter().cloned());
                lines.extend([format!("{};", v.text), "Ok(())".into()]);
                let end = &cx.lir.test(*test).info.qualified;
                items.push(format!(
                    "/// The end of `{end}`, in `@given` of `{of}`.\nfn {f}(m: &mut Machine, end: &Machine) -> R<()> {{ {} }}",
                    lines.join(" ")
                ));
                given.push(format!("Given::Join({}, {f})", test.index()));
            }
        }
    }
    given.join(", ")
}

/// A law as `LAWS` has it, and the function drawing its other parameters: they are copied into each use, for the law
/// is asked of more than one prefix.
fn law_item(cx: &mut Cx<'_>, number: usize, l: &Law, items: &mut Vec<String>) -> String {
    let f = format!("law_{number}");
    let (mut lines, mut seen) = (Vec::new(), Vec::new());
    let mut args = vec!["m".to_string()];
    let beside = if l.beside.is_some() { "beside" } else { "_" };
    let (taken, written) = crate::faults::taken(cx, l);
    for (pi, p) in l.params.iter().enumerate() {
        if matches!(p.ty, LTy::Trace(_)) {
            args.push(if Some(pi) == l.trace { "t" } else { beside }.into());
            continue;
        }
        let mutable = if written.contains(&pi) { "mut " } else { "" };
        lines.push(format!("let {mutable}a{pi} = {};", draw_for(cx, &p.labels, &p.check)));
        seen.push(format!("rt::digest::value({:?}, &a{pi});", p.name));
        args.push(if cx.copy(&p.ty) { format!("a{pi}") } else { format!("a{pi}.clone()") });
    }
    lines.extend(taken);
    lines.extend(seen);
    let path = cx.names.path(None, l.info.module, &member(&l.info.name));
    let drawn = lines.join(" ");
    lines.push(format!("Ok(Box::new(move |m: &mut Machine, t: Trace, {beside}: Trace| {path}({})))", args.join(", ")));
    items.push(format!(
        "/// The parameters of `{}` besides its trace, drawn after it.\nfn {f}({}) -> R<LawBody<Machine>> {{ {} }}",
        l.info.qualified,
        params(&draw_params(), &drawn),
        lines.join(" ")
    ));
    let numbers = |ids: &mut dyn Iterator<Item = usize>| ids.map(|i| i.to_string()).collect::<Vec<_>>().join(", ");
    let given = given_items(cx, &l.info.qualified, &format!("given_law_{number}"), &l.given, items);
    format!(
        "LawDecl {{ name: {:?}, given: &[{given}], traced: &[{}], start: &[{}], whole_decides: {}, ahead: {}, starts_under: &[{}], binds_stored: {}, has_params: {}, compares: {}, planned: {}, things: &[{}], mentions: {}, draw: {f} }},",
        l.info.qualified,
        numbers(&mut l.traced.iter().map(|r| r.index())),
        numbers(&mut l.start_rules.iter().map(|r| r.index())),
        l.whole_decides,
        l.ahead,
        numbers(&mut l.starts_under.iter().map(|l| traced(cx.lir, *l))),
        l.binds_stored,
        l.others().next().is_some(),
        if l.beside.is_some() { "Some(rt::pair::runs)" } else { "None" },
        if l.calls_out.is_empty() { "None" } else { "Some(rt::faults::planned)" },
        numbers(&mut crate::things::of(cx.lir, l).into_iter()),
        mentions(&l.mentions, &format!("law_{number}"))
    )
}

/// The laws over traces, as `LAWS` and `passing()` number them, each with its place among all laws.
pub(crate) fn over_traces(lir: &Lir) -> impl Iterator<Item = (usize, &Law)> {
    lir.laws.iter().enumerate().filter(|(_, l)| l.trace.is_some())
}

/// The number of a law over traces in `LAWS`.
fn traced(lir: &Lir, l: LawId) -> usize {
    over_traces(lir).take_while(|(place, _)| *place < l.index()).count()
}

/// A law without a trace as `CHECKS` has it, and the function that draws its parameters.
fn claim_item(cx: &mut Cx<'_>, id: LawId, items: &mut Vec<String>) -> String {
    let (l, f) = (cx.lir.law(id), format!("law_{}", id.index()));
    let mut lines = Vec::new();
    let mut args = vec!["m".to_string()];
    for (pi, p) in l.params.iter().enumerate() {
        lines.push(format!("let a{pi} = {};", draw_for(cx, &p.labels, &p.check)));
        lines.push(format!("rt::digest::value({:?}, &a{pi});", p.name));
        args.push(format!("a{pi}"));
    }
    let drawn = lines.join(" ");
    let path = cx.names.path(None, l.info.module, &member(&l.info.name));
    lines.push(format!("Ok(Box::new(move |m: &mut Machine| {path}({})))", args.join(", ")));
    items.push(format!(
        "/// The parameters of `{}`.\nfn {f}({}) -> R<Claim<Machine>> {{ {} }}",
        l.info.qualified,
        params(&draw_params(), &drawn),
        lines.join(" ")
    ));
    format!(
        "What::Claim {{ law: {:?}, has_params: {}, mentions: {}, draw: {f} }}",
        l.info.qualified,
        !l.params.is_empty(),
        mentions(&l.mentions, &f)
    )
}

fn property_item(cx: &mut Cx<'_>, f: &str, t: &Test) -> String {
    let mut lines = Vec::new();
    let mut args = Vec::new();
    for (pi, p) in t.params.iter().enumerate() {
        lines.push(format!("let a{pi} = {};", draw_for(cx, &p.labels, &p.check)));
        args.push(Some(format!("a{pi}")));
    }
    lines.push(boxed(&steps(t, &test_call(cx, t, &args))));
    format!(
        "/// Arguments of `{}` drawn from its parameters' types.\nfn {f}(m: &mut Machine, draw: &mut Draw<'_>) -> R<Body<Machine>> {{ {} }}",
        t.info.qualified,
        lines.join(" ")
    )
}

/// A row of a test: its arguments, then the test and what the row says it ends in.
fn test_row(cx: &mut Cx<'_>, f: &str, name: &str, t: &Test, args: &[Option<Expr>], expect: &Expected) -> String {
    let mut fx = Fx::new(cx, None, true);
    let mut lines = Vec::new();
    let mut given = Vec::new();
    for (pi, (p, a)) in t.params.iter().zip(args).enumerate() {
        if a.is_none() && p.default.is_none() {
            fx.cx.unsupported(t.info.span, format!("a `@cases` row without `{}`", p.name));
        }
        given.push(a.as_ref().map(|e| {
            let v = fx.value(e);
            lines.extend(v.pre.iter().cloned());
            lines.push(format!("let a{pi} = {};", v.text));
            format!("a{pi}")
        }));
    }
    let held = expectation(&mut fx, &t.result, expect);
    let call = test_call(cx, t, &given);
    lines.push(boxed(&format!("{{ let got = rt::settle({call})?; rt::digest::row(m, &got); {} }}", held.join(" "))));
    function(&format!("`{name}`: the row's values."), f, "Body<Machine>", &lines)
}
