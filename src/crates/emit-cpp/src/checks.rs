//! `tests/checks.cpp`: every check of the program as the suite runs it, with
//! the generators its properties and laws draw from.

use crate::decls::{ModuleDecls, Params, Unit, banner, body, origin, params, prologue, result};
use crate::drawn::{Pool, pools, walks};
use crate::emit::{Caller, Code, Declared, Fx, Gen, Ret, int_literal, machine_param, value};
use crate::family::Family;
use crate::names::{path, string_literal};
use crate::patterns;
use crate::reach;
use crate::seen::{Sees, noted, repeats, typed};
use crate::waits;
use spec_lang_ir::num::F64;
use spec_lang_ir::{PretendId, RuleId, TestId};
use spec_lang_lir::facts::Effects;
use spec_lang_lir::node::{Expr, ExprKind, PlaceRoot};
use spec_lang_lir::pending::UNPRINTED;
use spec_lang_lir::program::{Kernel, StateRole};
use spec_lang_lir::{Body, CaseTarget, CheckWhat, DTy, Given, Info, LTy, LabelKind, Law, Lir, TypeDef, set_of};
use std::collections::BTreeSet;
use std::fmt::Write;

/// The generators of every declared type some check draws, numbered as they are first asked for.
struct Gens<'g, 'a> {
    g: &'g Gen<'a>,
    pools: BTreeSet<Pool>,
    types: Vec<DTy>,
}

impl<'g, 'a> Gens<'g, 'a> {
    fn new(g: &'g Gen<'a>, pools: BTreeSet<Pool>) -> Self {
        Gens { g, pools, types: Vec::new() }
    }

    /// The call that draws one value of `d`.
    fn call(&mut self, d: &DTy) -> String {
        let i = match self.types.iter().position(|t| t == d) {
            Some(i) => i,
            None => {
                self.types.push(d.clone());
                self.types.len() - 1
            }
        };
        format!("draw_{i}(g)")
    }

    /// The call that draws the value of a place with these labels, beside those around it.
    fn place(&mut self, labels: &[LabelKind], d: &DTy) -> String {
        let call = self.call(d);
        match set_of(labels).bits() {
            0 => call,
            labels => call.replace("(g)", &format!("(g.under({labels}))")),
        }
    }

    /// A fresh base value of `d`, as the statements of a function that returns it. `ends`: unless told it does not,
    /// a type that holds itself ends at its depth limit.
    fn base(&mut self, d: &DTy, ends: bool) -> String {
        let g = self.g;
        let ty = g.dty(d);
        match d {
            DTy::Unit => "return rt::unit;".into(),
            DTy::Bool => "return g.rng.chance(1, 2);".into(),
            DTy::Text => "return g.text();".into(),
            DTy::Token => "return rt::Token{g.text()};".into(),
            DTy::Url => format!("return rt::test::draw_url(g.rng, g.mentions.of.{});", Pool::Addresses.member()),
            DTy::Int | DTy::Range { .. } | DTy::Word(_) | DTy::Qty(..) => format!("return {};", number(d, None).s),
            DTy::Time | DTy::Date => format!("return {};", number(d, None).s),
            DTy::Decimal { .. } | DTy::Exact | DTy::Float => format!("return {};", number(d, None).s),
            DTy::Between { .. } | DTy::FloatRange { .. } => format!("return {};", number(d, None).s),
            // At its depth limit a collection that could hold another recursive value is empty, with nothing drawn.
            DTy::Option(_) | DTy::List(_) | DTy::Set(_) | DTy::Map(..) if ends && g.lir.holds_recursive(d) => {
                format!("if (g.ended()) return {{}};\n{}", self.base(d, false))
            }
            DTy::Option(inner) => {
                format!("if (g.rng.chance(1, 3)) return {{}};\nreturn {ty}{{{}}};", self.call(inner))
            }
            DTy::List(t) => {
                format!("return rt::test::draw_list<{}>(g, [&] {{ return {}; }});", g.dty(t), self.call(t))
            }
            DTy::Array(t, _) => {
                format!("return rt::test::draw_array<{ty}>([&] {{ return {}; }});", self.call(t))
            }
            DTy::Set(t) => {
                format!("return rt::test::draw_set<{}>(g, [&] {{ return {}; }});", g.dty(t), self.call(t))
            }
            DTy::Map(k, v) => format!(
                "return rt::test::draw_map<{}, {}>(g, [&] {{ return {}; }}, [&] {{ return {}; }});",
                g.dty(k),
                g.dty(v),
                self.call(k),
                self.call(v)
            ),
            // A braced list is evaluated in order.
            DTy::Tuple(ts) => {
                let items: Vec<String> = ts.iter().map(|t| self.call(t)).collect();
                format!("return {ty}{{{}}};", items.join(", "))
            }
            DTy::Where(b, claim) => match patterns::drawn(g.lir, *claim) {
                Some(walk) => walk,
                None => format!("return {};", self.call(b)),
            },
            DTy::Len { of, lo, hi } => {
                format!("const rt::Text text = {};\nreturn g.sized(text, {lo}, {hi});", self.call(of))
            }
            DTy::Named(t) => match &g.lir.ty(*t).def {
                TypeDef::Alias { of } => format!("return {};", self.call(of)),
                TypeDef::Record { fields } => {
                    let items: Vec<String> = fields.iter().map(|f| self.place(&f.labels, &f.check)).collect();
                    format!("return {ty}{{{}}};", items.join(", "))
                }
                TypeDef::Sum { variants } if g.is_enum(*t) => {
                    format!("return static_cast<{ty}>(g.rng.below({}));", variants.len())
                }
                TypeDef::Sum { variants } if !g.lir.ty(*t).builtin => {
                    let all = format!("g.rng.below({})", variants.len());
                    let least = variants.iter().map(|v| v.height).min().unwrap_or(0);
                    let lowest: Vec<String> =
                        (0..variants.len()).filter(|i| variants[*i].height == least).map(|i| i.to_string()).collect();
                    // Among several, one draw picks; the only one is still drawn, for the draws after it.
                    let pick = if g.lir.ty(*t).recursive {
                        let some = format!("std::array<std::uint64_t, {}>{{{}}}", lowest.len(), lowest.join(", "));
                        format!("lowest ? {some}.at(g.rng.below({})) : {all}", lowest.len())
                    } else {
                        all
                    };
                    let mut s = format!("switch ({pick}) {{\n");
                    for (i, v) in variants.iter().enumerate() {
                        let items: Vec<String> = v.fields.iter().map(|f| self.place(&f.labels, &f.check)).collect();
                        let label = if i + 1 == variants.len() { "default".to_string() } else { format!("case {i}") };
                        let _ = writeln!(
                            s,
                            "{label}:\nreturn {ty}{{{}{{{}}}}};",
                            g.variant_name(*t, i as u32),
                            items.join(", ")
                        );
                    }
                    s + "}"
                }
                TypeDef::Sum { .. } => "rt::stop(\"E-GEN\", \"no value of a built-in sum can be drawn\");".into(),
                TypeDef::RuleSet { .. } | TypeDef::Template => {
                    "rt::stop(\"E-GEN\", \"no value of a rule set can be drawn\");".into()
                }
            },
            DTy::Id(_) => format!("return {ty}{{g.rng.between(rt::Int{{1}}, rt::Int{{9}})}};"),
            DTy::Regex => {
                let count = g.lir.patterns.len();
                let all: Vec<String> = (0..count).map(|i| format!("{ty}{{{}}}", patterns::name(i as i128))).collect();
                format!("return std::array<{ty}, {count}>{{{}}}.at(g.rng.below({count}));", all.join(", "))
            }
            DTy::Bytes | DTy::Data | DTy::Func(..) | DTy::Unchecked(_) => {
                format!("return {UNPRINTED};")
            }
            DTy::Trace(_) => "rt::stop(\"E-GEN\", \"no value of `Trace` can be drawn\");".into(),
        }
    }

    /// The statements that draw one field of a record at `value` anew, chosen by the draw.
    fn change(&mut self, d: &DTy) -> String {
        let g = self.g;
        let DTy::Named(t) = d else { return String::new() };
        let TypeDef::Record { fields } = &g.lir.ty(*t).def else { return String::new() };
        if fields.is_empty() {
            return String::new();
        }
        let mut out = format!("switch (g.other_field({})) {{\n", fields.len());
        for (i, f) in (0..).zip(fields) {
            let draw = self.place(&f.labels, &f.check);
            let _ = writeln!(out, "case {i}:\nvalue.{} = {draw};\nbreak;", g.field_name(*t, None, i));
        }
        out + "default:\nbreak;\n}\n"
    }

    /// Every generator asked for so far, and those they ask for in turn.
    fn print(&mut self) -> String {
        let g = self.g;
        let mut bodies = Vec::new();
        let mut i = 0;
        while i < self.types.len() {
            let d = self.types[i].clone();
            let ty = g.dty(&d);
            let base = self.base(&d, true);
            let holds = g.lir.holds_recursive(&d);
            let takes = repeats(g, &d);
            let mut first = String::new();
            if takes && holds {
                first.push_str("const bool outside = g.outside();\n");
            }
            // Inside a value of a type that holds itself, one level less is left.
            if let DTy::Named(t) = &d
                && g.lir.ty(*t).recursive
            {
                if matches!(g.lir.ty(*t).def, TypeDef::Sum { .. }) {
                    first.push_str("const bool lowest = g.ended();\n");
                }
                first.push_str("g.enter();\n");
            }
            let conform = g
                .conform(&d, "value", crate::emit::no_span())
                .map_or("[](const auto&) { return true; }".to_string(), |c| {
                    format!("[&](const {ty}& value) {{ return {c}; }}")
                });
            let name = string_literal(&ty);
            let mut body = if takes {
                let change = match self.change(&d) {
                    none if none.is_empty() => "[](auto&) {}".into(),
                    lines => format!("[&]({ty}& value) {{\n{lines}}}"),
                };
                let outside = if holds { "outside" } else { "true" };
                format!(
                    "rt::test::keep_or_take<{ty}>(g, &Typed::of_{i}, {outside}, [&]() -> {ty} {{\n{base}\n}}, {change}, {conform}, {name})"
                )
            } else if g.checks(&d) {
                format!("rt::test::keep<{ty}>([&]() -> {ty} {{\n{base}\n}}, {conform}, {name})")
            } else {
                String::new()
            };
            let noted = match noted(&self.pools, &d, "value", "seen") {
                none if none.is_empty() => none,
                put => format!("g.keep([&](Seen& seen) {{ {} }});\n", put.trim_end()),
            };
            body = match (body.is_empty(), noted.is_empty()) {
                (true, _) => base,
                (false, true) => format!("return {body};"),
                (false, false) => format!("const {ty} value = {body};\n{noted}return value;"),
            };
            bodies.push(format!("{ty} draw_{i}([[maybe_unused]] Gen g) {{\n{first}{body}\n}}\n"));
            i += 1;
        }
        let mut out = String::from(
            "// One generator per declared type a property or a law draws: the engine's algorithm, step for step.\n",
        );
        for (i, d) in self.types.iter().enumerate() {
            let _ = writeln!(out, "{} draw_{i}(Gen g);", g.dty(d));
        }
        out.push('\n');
        out + &bodies.join("\n")
    }
}

/// A fresh number of a declared type; from a range, whose `ends` are as they are stored.
fn number(d: &DTy, ends: Option<(i128, i128)>) -> Code {
    let whole = |n: i128| int_literal(n).s;
    // Of `lo..<hi` the last one is before `hi`.
    let last = |hi: i128, inclusive: bool| if inclusive { hi } else { hi - 1 };
    let ends_as =
        |of: &dyn Fn(i128) -> String| ends.map_or(String::new(), |(lo, hi)| format!(", {}, {}", of(lo), of(hi)));
    let known = |pool: Pool| format!("g.rng, g.known(&Typed::{})", pool.member());
    Code::atom(match d {
        DTy::Int => "g.number()".into(),
        DTy::Range { lo, hi, inclusive } => format!("g.range({}, {})", whole(*lo), whole(last(*hi, *inclusive))),
        DTy::Word(w) => {
            let w = *w;
            format!("rt::to_word<{}>(g.range({}, {}))", value::word(w), whole(w.min()), whole(w.max()))
        }
        DTy::Time => {
            let ends = ends_as(&|n| value::number(n, &LTy::Time).s);
            format!("rt::test::draw_time({}{ends})", known(Pool::Lengths))
        }
        DTy::Date => format!("rt::test::draw_date({})", known(Pool::Days)),
        DTy::Decimal { scale } => {
            let ends = ends_as(&whole);
            format!("rt::Decimal<{scale}>{{rt::test::draw_units({}, {scale}{ends})}}", known(Pool::Amounts))
        }
        DTy::Exact => format!("rt::test::draw_exact({})", known(Pool::Amounts)),
        DTy::Float => format!("rt::test::draw_float({})", known(Pool::Floats)),
        DTy::Qty(of, unit) => return value::quantity(&number(of, ends), unit),
        DTy::Between { of, lo, hi, inclusive } => return number(of, Some((*lo, last(*hi, *inclusive)))),
        DTy::FloatRange { of, lo, hi, inclusive } => {
            let hi = if *inclusive { *hi } else { F64::new(hi.get().next_down()) };
            let ends = format!("{}, {}", value::float(*lo).s, value::float(hi).s);
            let drawn = format!("rt::test::draw_float({}, {ends})", known(Pool::Floats));
            match &**of {
                DTy::Qty(_, unit) => return value::quantity(&Code::atom(drawn), unit),
                _ => drawn,
            }
        }
        // `drawn::refused` has refused any other.
        _ => UNPRINTED.into(),
    })
}

fn test_fn<'g>(g: &'g Gen<'_>, t: TestId) -> &'g str {
    &g.names.tests[t.index()]
}

/// Whether following `@given(test)` from `t` comes back to it.
fn given_cycle(g: &Gen<'_>, t: TestId) -> bool {
    let mut seen = vec![t];
    let mut next = vec![t];
    while let Some(cur) = next.pop() {
        for item in &g.lir.test(cur).given {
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

/// The function that builds a test's start world, or `{}` when that is the initial one.
fn given_fn(g: &Gen<'_>, t: TestId) -> String {
    if g.lir.test(t).given.is_empty() { "{}".into() } else { format!("given_{}", test_fn(g, t)) }
}

/// The pretends of a test in the order they are installed: those of the tests it starts from, then its own.
fn installs<'l>(lir: &'l Lir, t: TestId, met: &mut BTreeSet<TestId>, out: &mut Vec<(PretendId, &'l [Option<Expr>])>) {
    met.insert(t);
    for item in &lir.test(t).given {
        if let Given::Test(parent) | Given::Join { test: parent, .. } = item
            && !met.contains(parent)
        {
            installs(lir, *parent, met, out);
        }
    }
    out.extend(lir.test(t).given.iter().filter_map(|item| match item {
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
        let args = fx.siblings(&exprs, "told", &Effects::default(), &Effects::default(), out);
        let _ = writeln!(out, "{new}({});", args.iter().map(|a| a.at(2)).collect::<Vec<_>>().join(", "));
    } else {
        let mut steps = String::new();
        let names = fx.in_steps(&p.config, args, &mut steps);
        let _ = writeln!(out, "{{\n{steps}{new}({});\n}}", names.join(", "));
    }
}

/// What a test does first: the pretends that answer in it, then every other `@given` item in order.
fn given(g: &Gen<'_>, t: TestId) -> String {
    let lir = g.lir;
    let test = lir.test(t);
    let mut fx = Fx::new(g, Some("ctx"), test.info.span);
    fx.reserve("suite");
    let cycle = given_cycle(g, t);
    let mut out = String::new();
    if cycle {
        out.push_str("rt::stop(\"E-TYPE-MISMATCH\", \"`@given` tests form a cycle\");\n");
    }
    let mut named = Vec::new();
    installs(lir, t, &mut BTreeSet::new(), &mut named);
    named.into_iter().for_each(|(pretend, args)| install(g, &mut fx, pretend, args, &mut out));
    for item in &test.given {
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
            Given::Test(_) | Given::Join { .. } if cycle => {}
            Given::Test(parent) => {
                let _ = writeln!(out, "suite.starts_from(ctx, {});", ended(g, *parent));
            }
            Given::Join { test: parent, takes, call } => {
                fx.push_scope();
                takes.iter().for_each(|(name, state)| fx.bind(name, &format!("end.{}", g.member(*state))));
                let mut join = String::new();
                fx.discard(call, &mut join);
                fx.pop_scope();
                let _ = writeln!(out, "suite.joins({}, [&](const Machine& end) {{\n{join}}});", ended(g, *parent));
            }
        }
    }
    fx.resolve(&out)
}

/// A test that another starts from, as the suite asks for its end.
fn ended(g: &Gen<'_>, t: TestId) -> String {
    let name = string_literal(&g.lir.test(t).info.qualified);
    format!("{}, {name}, {}, steps_{}", t.0, given_fn(g, t), test_fn(g, t))
}

/// `rt::test::begins(ctx, "shop.sells(3, _)");`: a run of a test begins, whose name has its arguments as they are given.
fn begins(fx: &mut Fx<'_, '_>, test: &Info, args: Vec<Option<String>>) -> String {
    if args.is_empty() {
        let name = string_literal(&format!("{}()", test.qualified));
        return format!("rt::test::begins({}, {name});\n", fx.ctx(test.span));
    }
    let name = string_literal(&test.qualified);
    let args: Vec<String> =
        args.into_iter().map(|a| a.map_or("\"_\"".to_string(), |a| format!("rt::str({a})"))).collect();
    format!("rt::test::begins({}, rt::test::named({name}, {{{}}}));\n", fx.ctx(test.span), args.join(", "))
}

/// A test as functions: its start world when it says one, and its steps, whose parameters are bound as a call binds
/// them. Forward declarations, then definitions.
fn test(g: &Gen<'_>, t: TestId) -> (String, String) {
    let d = g.lir.test(t);
    let name = test_fn(g, t);
    let mut decl = String::new();
    let mut def = origin(g, "test", &d.info);
    if !d.given.is_empty() {
        // The part of the suite that both have, where something waits.
        let suite = if g.lir.kernel.is_some() { "Suite::Base" } else { "Suite" };
        let head = format!("void given_{name}([[maybe_unused]] {suite}& suite, [[maybe_unused]] Machine& ctx)");
        let _ = writeln!(decl, "void given_{name}({suite}& suite, Machine& ctx);");
        let _ = writeln!(def, "{head} {{\n{}}}", given(g, t));
    }
    let mut fx = Fx::new(g, Some("ctx"), d.info.span);
    let Params { plain, defaulted, names } = params(g, &mut fx, &d.params, Some(&machine_param()));
    let res = result(g, &d.result, &d.result_check);
    let mut out = String::new();
    if g.lir.kernel.is_some() {
        fx.caller = Caller::Test;
        if d.params.is_empty() {
            out.push_str(&begins(&mut fx, &d.info, Vec::new()));
        }
    }
    prologue(&mut fx, &d.params, &names, &mut out);
    for (p, local) in d.params.iter().zip(&names) {
        let _ = writeln!(out, "rt::test::argument({}, {});", string_literal(&p.name), fx.read(local));
    }
    let steps = Body::Expr(Expr::new(ExprKind::Block(d.body.clone()), d.result.clone(), d.info.span));
    body(&mut fx, &steps, &names, &d.result, d.result_check.as_ref(), &mut out);
    decl.push_str(&fx.resolve(&format!("{res} steps_{name}({defaulted});\n")).replace("[[maybe_unused]] ", ""));
    let _ = writeln!(def, "{}", fx.resolve(&format!("{res} steps_{name}({plain}) {{\n{out}}}\n")));
    (decl, g.marked("test", &d.info, &def))
}

/// What the traces of each law have beside calls, and the lengths of time they draw.
fn passing(g: &Gen<'_>, k: &Kernel) -> String {
    let lir = g.lir;
    let law = |l: &spec_lang_lir::Law| {
        let fires: Vec<String> = l.fires.iter().map(|r| g.rule_const(*r)).collect();
        format!("{{{}, {}, {{{}}}}}", l.timed, l.crash, fires.join(", "))
    };
    let laws: Vec<String> = lir.laws.iter().map(law).collect();
    let lengths: Vec<String> = lir.durations.iter().map(|n| value::number(*n, &LTy::Time).at(2)).collect();
    let crash = k.crash.map_or(String::new(), |r| format!("suite.crash = {};\n", g.rule_const(r)));
    format!("suite.passing = {{{}}};\nsuite.lengths = {{{}}};\n{crash}", laws.join(", "), lengths.join(", "))
}

/// `tests/checks.cpp`.
pub fn checks(g: &Gen<'_>) -> Unit {
    let lir = g.lir;
    let pools = pools(lir);
    let mut gens = Gens::new(g, pools.clone());
    let mut sees = Sees::new(g, pools.clone());
    let tests: Vec<(String, String)> = (0..lir.tests.len()).map(|i| test(g, TestId(i as u32))).collect();

    // Laws and the rules their traces call.
    let mut laws = String::new();
    let mut driven: Vec<RuleId> = Vec::new();
    for l in &lir.laws {
        let mut fx = Fx::new(g, Some("ctx"), l.info.span);
        let mut draws = String::new();
        let mut lines = Vec::new();
        let (mut trace, mut beside) = (String::from("trace"), String::new());
        for (i, p) in l.params.iter().enumerate() {
            let Declared { mark, name, .. } = fx.declare(&p.name);
            if Some(i) == l.trace {
                trace = name;
            } else if Some(i) == l.beside {
                beside = format!(" {name}");
            } else {
                let _ = writeln!(draws, "{mark}const auto {name} = {};", gens.place(&p.labels, &p.check));
                lines.push(format!("rt::test::line({}, {name})", string_literal(&p.name)));
            }
        }
        let mut body = String::new();
        fx.tail(&l.body, &mut body, Ret::Value);
        let ids = |rs: &[RuleId]| rs.iter().map(|r| g.rule_const(*r)).collect::<Vec<_>>().join(", ");
        let under: Vec<String> = l.starts_under.iter().map(|u| u.index().to_string()).collect();
        let name = string_literal(&l.info.qualified);
        let drawn = if lines.is_empty() { String::new() } else { format!(", [=] {{ return {}; }}", lines.join(" + ")) };
        let text = format!(
            "suite.laws.push_back({{{name}, []([[maybe_unused]] Gen g) -> Suite::Bound {{\n{draws}return {{[=]([[maybe_unused]] Machine& ctx, [[maybe_unused]] const rt::Trace<World>& {trace}, const rt::Trace<World>&{beside}) -> bool {{\n{body}}}{drawn}}};\n}}, {{{}}}, {{{}}}, {}, {{{}}}, {}, {}}});",
            ids(&l.traced),
            ids(&l.start_rules),
            l.whole_decides,
            under.join(", "),
            l.others().next().is_some(),
            sees.mentions(&l.mentions)
        );
        // A parameter is read by its line too.
        let law = origin(g, "law", &l.info) + &fx.resolve(&text) + "\n";
        laws.push_str(&g.marked("law", &l.info, &law));
        for r in l.traced.iter().chain(&l.start_rules) {
            if !driven.contains(r) {
                driven.push(*r);
            }
        }
    }
    driven.sort();
    let mut drivers = String::new();
    // What a trace causes and calls nowhere itself (a listener's rule, a timer's, a deadline, a crash) is only looked at.
    let looks = |l: &&Law| l.others().next().is_some();
    let caused: BTreeSet<RuleId> = lir.laws.iter().filter(looks).flat_map(|l| l.caused.iter().copied()).collect();
    for r in caused.iter().filter(|r| !driven.contains(r)) {
        let _ =
            writeln!(drivers, "suite.rules[{}] = {{{{}}, {{}}, {}}};", g.rule_const(*r), sees.of_event(lir.rule(*r)));
    }
    for r in &driven {
        let d = lir.rule(*r);
        let draws: Vec<String> =
            d.params.iter().map(|p| format!("rt::Dyn{{{}}}", gens.place(&p.labels, &p.check))).collect();
        let args: Vec<String> = std::iter::once("ctx".to_string())
            .chain(d.params.iter().enumerate().map(|(i, p)| format!("e.args.at({i}).as<{}>()", g.ty(&p.ty))))
            .collect();
        let id = g.rule_const(*r);
        let give = if d.result == LTy::Unit { "" } else { "return " };
        let call = match lir.kernel {
            // The machine calls it by its number.
            Some(_) => "{}".to_string(),
            None => format!(
                "[](Machine& ctx, [[maybe_unused]] const rt::Event& e) {{ return rt::reply_of([&] {{ {give}{}({}); }}); }}",
                g.rule_name(*r),
                args.join(", ")
            ),
        };
        // A braced list is evaluated in order: the arguments are drawn left to right.
        let _ = writeln!(
            drivers,
            "suite.rules[{id}] = {{[]([[maybe_unused]] Gen g) {{ return rt::Event{{{id}, {{{}}}}}; }},\n{call},\n{}}};",
            draws.join(", "),
            sees.of_event(d)
        );
    }
    let mut world = String::from("suite.world_lines = []([[maybe_unused]] const World& world) {\nstd::string lines;\n");
    for (id, st) in g.states(StateRole::Program) {
        let name = string_literal(&st.info.qualified);
        let _ = writeln!(world, "lines += rt::test::line({name}, world.{});", g.state_field(id));
    }
    world.push_str("return lines;\n};\n");
    if lir.has_traces() {
        world.push_str("suite.draw_world = []([[maybe_unused]] Gen g, [[maybe_unused]] bool whole) {\n");
        world.push_str("World world = Machine{}.world;\n");
        for (id, st) in g.states(StateRole::Program) {
            let (field, drawn) = (g.state_field(id), gens.place(&st.info.labels, &st.check));
            let _ = writeln!(world, "if (whole || !g.keeps()) world.{field} = {drawn};");
        }
        world.push_str("return world;\n};\n");
        let _ = write!(
            world,
            "suite.see_world = []([[maybe_unused]] const World& world, [[maybe_unused]] Seen& seen) {{\n{}}};\n",
            sees.world()
        );
    }
    if let Some(k) = lir.kernel.as_ref().filter(|_| lir.has_traces()) {
        world.push_str(&passing(g, k));
    }
    let mut rule_names = String::from("rt::name_rules({\n");
    for r in &lir.rules {
        let module = lir.modules[r.info.module.index()].name.rsplit('.').next().unwrap_or("").to_string();
        let ps: Vec<String> = r.params.iter().map(|p| string_literal(&p.name)).collect();
        let _ = writeln!(
            rule_names,
            "{{{}, {}, {{{}}}}},",
            string_literal(&module),
            string_literal(lir.written(&r.info)),
            ps.join(", ")
        );
    }
    rule_names.push_str("});\n");

    // The checks, in the order and with the names `spec-lang test` uses.
    let mut main = String::new();
    let mut law_index = 0;
    for c in &lir.checks {
        let name = string_literal(&c.name);
        match &c.what {
            CheckWhat::Test(t) => {
                let _ = writeln!(main, "suite.test({name}, {}, {}, steps_{});", t.0, given_fn(g, *t), test_fn(g, *t));
            }
            CheckWhat::Property(t) => {
                let test = lir.test(*t);
                let mut draws = String::new();
                let mut args = vec!["ctx".to_string()];
                for (i, p) in test.params.iter().enumerate() {
                    let _ = writeln!(draws, "const auto arg_{i} = {};", gens.place(&p.labels, &p.check));
                    args.push(format!("arg_{i}"));
                }
                let begins = lir.kernel.is_some().then(|| {
                    let mut fx = Fx::new(g, Some("ctx"), test.info.span);
                    begins(&mut fx, &test.info, args[1..].iter().cloned().map(Some).collect())
                });
                let begins = begins.unwrap_or_default();
                let _ = writeln!(
                    main,
                    "suite.property({name}, {}, {}, {}, []([[maybe_unused]] Gen g) -> Suite::Steps {{\n{draws}return [=](Machine& ctx) {{ {begins}steps_{}({}); }};\n}});",
                    string_literal(&test.info.qualified),
                    given_fn(g, *t),
                    sees.mentions(&test.mentions),
                    test_fn(g, *t),
                    args.join(", ")
                );
            }
            CheckWhat::Law(l) => {
                let over = if lir.law(*l).trace.is_some() { "law" } else { "value_law" };
                let _ = writeln!(main, "suite.{over}({law_index});");
                law_index += 1;
            }
            CheckWhat::Case { target, args, expect } => {
                let mut fx = Fx::new(g, Some("ctx"), crate::emit::no_span());
                let mut row = String::new();
                let mut given: Vec<Option<Expr>> = Vec::new();
                for (i, a) in args.iter().enumerate() {
                    given.push(a.as_ref().map(|a| {
                        fx.span = a.span;
                        let n = format!("arg_{i}");
                        let _ = writeln!(row, "const auto {n} = {};", fx.expr(a).at(2));
                        fx.bind(&n, &n);
                        Expr::new(ExprKind::Local(n), a.ty.clone(), a.span)
                    }));
                }
                let how = match target {
                    CaseTarget::Test(t) => {
                        let steps = format!("steps_{}", test_fn(g, *t));
                        let d = lir.test(*t);
                        if lir.kernel.is_some() {
                            let args = given.iter().enumerate().map(|(i, a)| a.as_ref().map(|_| format!("arg_{i}")));
                            row.push_str(&begins(&mut fx, &d.info, args.collect()));
                        }
                        let answer = fx.answer_of_call(&steps, &d.params, &given, &d.result, expect);
                        let _ = writeln!(row, "return {answer};");
                        format!("suite.case_test({name}, {}, ", given_fn(g, *t))
                    }
                    CaseTarget::Fn(f) => {
                        let result = lir.func(*f).result.clone();
                        let call = Expr::new(ExprKind::CallFn { func: *f, args: given }, result, fx.span);
                        let _ = writeln!(row, "return {};", fx.answer(&call, expect));
                        format!("suite.case_fn({name}, ")
                    }
                };
                let text = format!("{how}[]([[maybe_unused]] Machine& ctx) {{\n{row}}});");
                let _ = writeln!(main, "{}", fx.resolve(&text));
            }
        }
    }

    let hides = lir.has_labels();
    let mut text = banner("every check of the program");
    text.push_str("// Each check as `spec-lang test` runs it; one JSON line per check on standard output.\n#include \"program/machine.hpp\"\n#include \"rt/suite.hpp\"\n");
    let mut used = reach::of_program(lir);
    used.families.extend(pools.iter().map(|p| p.family()).chain(lir.kernel.as_ref().map(|_| Family::Choice)));
    if walks(lir) {
        used.families.extend([Family::Pattern, Family::DrawPattern]);
    }
    let paired: Vec<String> =
        (0..lir.laws.len()).filter(|i| lir.laws[*i].beside.is_some()).map(|i| i.to_string()).collect();
    used.families.extend((!paired.is_empty()).then_some(Family::Pair));
    text.push_str(&g.family_includes(&used, None));
    for m in &lir.modules {
        if !ModuleDecls::of(g, m.id).is_empty() {
            let _ = writeln!(text, "#include \"{}.hpp\"", path(&m.name));
        }
    }
    // What is kept are the values of the types that are drawn: every generator has been asked for.
    let (draws, seen) = (gens.print(), sees.print(&gens.types));
    let mut suite =
        format!("rt::test::{}<Machine, World, Typed>", if lir.kernel.is_some() { "WaitingSuite" } else { "Suite" });
    if !paired.is_empty() {
        suite = format!("rt::test::PairSuite<{suite}, Machine, World>");
        let _ = writeln!(laws, "suite.pairs = {{{}}};", paired.join(", "));
    }
    let _ = writeln!(
        text,
        "\nnamespace {{\n\nusing program::Machine;\nusing program::World;\n\n{}\nusing Suite = {suite};\nusing Gen = rt::test::Gen<Typed>;\nusing Mentions = rt::test::Mentions<Typed>;\nusing Seen = rt::test::Seen<Typed>;\n",
        typed(g, &gens.types, &pools)
    );
    let _ = writeln!(text, "{draws}\n{seen}");
    tests.iter().for_each(|(decl, _)| text.push_str(decl));
    text.push('\n');
    tests.iter().for_each(|(_, def)| text.push_str(def));
    let _ = writeln!(
        text,
        "\nvoid run(const rt::test::Config& config) {{\nSuite suite{{config}};\n{rule_names}{world}{drivers}{laws}\n{main}}}\n\n}}  // namespace\n\nint main(int argc, char** argv) {{\nreturn rt::test::run_checks(argc, argv, run, {hides});\n}}"
    );
    Unit { path: "tests/checks.cpp".into(), text }
}
