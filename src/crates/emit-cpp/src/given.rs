//! `@given`, of a test and of a law: the function that puts a machine into the world where a run starts.

use crate::emit::{Caller, Fx, Gen};
use crate::names::string_literal;
use crate::waits;
use spec_lang_ir::{PretendId, TestId};
use spec_lang_lir::facts::Effects;
use spec_lang_lir::node::{Expr, PlaceRoot};
use spec_lang_lir::{Given, Info, Law, Lir};
use std::collections::BTreeSet;
use std::fmt::Write;

/// The parameters of such a function; `Checks` is the part of the suite that every program's has.
const PARAMS: &str = "[[maybe_unused]] Checks& suite, [[maybe_unused]] Machine& ctx";

/// The function that builds a test's start world, or `{}` when that is the initial one.
pub fn of_test(g: &Gen<'_>, t: TestId) -> String {
    if g.lir.test(t).given.is_empty() { "{}".into() } else { format!("given_{}", g.names.tests[t.index()]) }
}

/// What a test does first, as a function: its declaration and its definition; nothing when it begins in the initial world.
pub fn functions(g: &Gen<'_>, t: TestId) -> (String, String) {
    let test = g.lir.test(t);
    if test.given.is_empty() {
        return Default::default();
    }
    let name = of_test(g, t);
    let body = if is_in_circle(g.lir, t) {
        "rt::stop(\"E-TYPE-MISMATCH\", \"`@given` tests form a cycle\");\n".into()
    } else {
        items(g, &test.info, &test.given, BTreeSet::from([t]))
    };
    let decl = format!("void {name}(Checks& suite, Machine& ctx);\n");
    (decl, format!("void {name}({PARAMS}) {{\n{body}}}\n"))
}

/// The items of a law's `@given` as a function of the suite; `None`: its traces start anywhere.
pub fn of_law(g: &Gen<'_>, law: &Law) -> Option<String> {
    let body = (!law.given.is_empty()).then(|| items(g, &law.info, &law.given, BTreeSet::new()))?;
    Some(format!("[]({PARAMS}) {{\n{body}}}"))
}

/// Whether following `@given(test)` from `t` comes back to it.
fn is_in_circle(lir: &Lir, t: TestId) -> bool {
    let mut seen = vec![t];
    let mut next = vec![t];
    while let Some(cur) = next.pop() {
        for item in &lir.test(cur).given {
            if let Given::Test(p) | Given::Join { test: p, .. } = item {
                if *p == t {
                    return true;
                }
                if !seen.contains(p) {
                    seen.push(*p);
                    next.push(*p);
                }
            }
        }
    }
    false
}

/// The pretends that a `@given` leaves, in the order they are installed: those of the tests it names, then its own.
fn installs<'l>(
    lir: &'l Lir,
    given: &'l [Given],
    met: &mut BTreeSet<TestId>,
    out: &mut Vec<(PretendId, &'l [Option<Expr>])>,
) {
    for item in given {
        if let Given::Test(parent) | Given::Join { test: parent, .. } = item
            && met.insert(*parent)
        {
            installs(lir, &lir.test(*parent).given, met, out);
        }
    }
    out.extend(given.iter().filter_map(|item| match item {
        Given::Install { pretend, args } => Some((*pretend, args.as_slice())),
        _ => None,
    }));
}

/// `@given(Late(by: 3))`: this pretend answers for its handler from here on, at its starting state.
fn install(g: &Gen<'_>, fx: &mut Fx<'_, '_>, pretend: PretendId, args: &[Option<Expr>], out: &mut String) {
    let p = &g.lir.pretends[pretend.index()];
    let names = &g.names.handlers[p.handler.index()];
    let Some(at) = g.lir.answers(p.handler).iter().position(|x| std::ptr::eq(*x, p)) else { return };
    let new = format!("ctx.{} = std::make_unique<program::{}>", names.field, names.pretends[at].class);
    if let Some(exprs) = fx.handed_over(&p.config, args) {
        let args = fx.siblings(&exprs, None, "told", &Effects::default(), &Effects::default(), out);
        let _ = writeln!(out, "{new}({});", args.iter().map(|a| a.at(2)).collect::<Vec<_>>().join(", "));
    } else {
        let mut steps = String::new();
        let names = fx.in_steps(&p.config, args, &mut steps);
        let _ = writeln!(out, "{{\n{steps}{new}({});\n}}", names.join(", "));
    }
}

/// The pretends that answer, then every other item in order. `on`: the test or the law that has them; `met`: that test.
fn items(g: &Gen<'_>, on: &Info, given: &[Given], mut met: BTreeSet<TestId>) -> String {
    let lir = g.lir;
    let mut fx = Fx::new(g, Some("ctx"), on.span);
    fx.reserve("suite");
    if lir.kernel.is_some() {
        fx.caller = Caller::Test;
    }
    let mut out = String::new();
    let mut named = Vec::new();
    installs(lir, given, &mut met, &mut named);
    named.into_iter().for_each(|(pretend, args)| install(g, &mut fx, pretend, args, &mut out));
    for item in given {
        match item {
            Given::Place { place, value } => {
                let since = |state| {
                    let all = lir.kernel.iter().flat_map(|k| &k.since).filter(move |s| s.state == state);
                    all.map(|s| waits::since(g, s, "ctx", "ctx.")).collect::<String>()
                };
                let Some(state) = place.whole_state() else {
                    fx.assign(place, value, &mut out);
                    if let PlaceRoot::State(state) = &place.root {
                        out.push_str(&since(*state));
                    }
                    continue;
                };
                let s = lir.state(state);
                let v = fx.fresh("value");
                let _ = writeln!(out, "{} {v} = {};", g.dty(&s.check), fx.expr_typed(value));
                if let Some(c) = fx.conform(&s.check, &v) {
                    let what = string_literal(&format!("this `@given` value of {}", s.info.qualified));
                    let _ = writeln!(out, "rt::claim({c}, {what});");
                }
                let _ = writeln!(out, "ctx.world.{} = std::move({v});", g.state_field(state));
                out.push_str(&since(state));
            }
            // `clock.at(9h)`, `random.seed(7)`.
            Given::Do(call) => fx.discard(call, &mut out),
            // Before the rest.
            Given::Install { .. } => {}
            Given::Test(parent) | Given::Join { test: parent, .. } if !lir.test(*parent).params.is_empty() => {
                out.push_str("rt::stop(\"E-TYPE-MISMATCH\", \"`@given` names a test with parameters; it has no one end world\");\n");
            }
            Given::Test(parent) => {
                let _ = writeln!(out, "suite.starts_from(ctx, {});", ended(g, *parent));
            }
            Given::Join { test: parent, takes, call } => {
                fx.push_scope();
                takes.iter().for_each(|(name, state)| fx.bind(name, &format!("end.{}", g.member(*state))));
                // It is evaluated as a rule would evaluate it: it is no commit.
                let outside = std::mem::take(&mut fx.caller);
                let mut join = String::new();
                fx.discard(call, &mut join);
                fx.caller = outside;
                fx.pop_scope();
                let _ = writeln!(out, "suite.joins({}, [&](const Machine& end) {{\n{join}}});", ended(g, *parent));
            }
        }
    }
    fx.resolve(&out)
}

/// A test that another check starts from, as the suite asks for its end.
fn ended(g: &Gen<'_>, t: TestId) -> String {
    let name = string_literal(&g.lir.test(t).info.qualified);
    format!("{}, {name}, {}, steps_{}", t.0, of_test(g, t), g.names.tests[t.index()])
}
