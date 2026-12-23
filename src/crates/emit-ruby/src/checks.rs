//! `test/checks/`: the program's own tests, cases, properties and laws, one file per module, registered
//! under the names `spec-lang test` gives them.

use crate::code;
use crate::decls::def;
use crate::expr::lambda_text;
use crate::file::{ModuleFile, Printed};
use crate::gen_::{Fx, Gen, R};
use crate::names;
use crate::program::{labels, pretend_name};
use spec_lang_ir::{Mentions, ModuleId, TestId};
use spec_lang_lir::node::{Expected, Expr, ExprKind, PlaceRoot};
use spec_lang_lir::{CaseTarget, Check, CheckWhat, Given, Test, set_of};

fn fx<'a>(g: &'a Gen<'a>) -> Fx<'a> {
    let mut fx = Fx::outside(g);
    // Inside `module Checks`, a module of the program named like one of the checks' modules would hide.
    fx.outside_rules = g.lir.kernel.is_some();
    fx.rooted = g.lir.modules.iter().any(|m| g.names.module(m.id).first().is_some_and(|c| g.names.is_checks(c)));
    fx
}

/// The checks file of module `m`, or nothing when it has no test and no check.
pub(crate) fn module_file(g: &Gen<'_>, m: ModuleId) -> R<Option<Printed>> {
    let mut file = ModuleFile::new(g, m);
    let lir = g.lir;
    let module = &lir.modules[m.index()];
    let mut parts = Vec::new();
    for t in lir.tests.iter().filter(|t| t.info.module == m) {
        parts.push(file.declared("test", &t.info, &test(g, t)?));
    }
    let mut checks = Vec::new();
    for c in lir.checks.iter().filter(|c| c.module == module.name) {
        checks.push(check(g, c)?);
    }
    if parts.is_empty() && checks.is_empty() {
        return Ok(None);
    }
    if !checks.is_empty() {
        parts.push(checks.join("\n"));
    }
    let body = format!("SUITE = Spec::Testing.suite\n\n{}", parts.join("\n\n"));
    file.finish("the tests of module", &["Checks".to_string(), g.names.checks(m).to_string()], &body).map(Some)
}

/// A test: a method that runs its steps and gives its body's value, registered with its parameters and its `@given`
/// items.
fn test(g: &Gen<'_>, t: &Test) -> R<String> {
    let mut f = fx(g);
    let name = g.names.method(&t.info);
    let mut arguments = Vec::new();
    let params = names::params(&t.params);
    for (i, (p, ruby)) in t.params.iter().zip(&params).enumerate() {
        let mut args = vec![code::string(&p.name), thunk(&f.dty(&p.check)?)];
        if let Some(d) = &p.default {
            let default = f.scoped(|f| f.value_lines(d))?;
            args.push(format!("default: {}", lambda_text(&params[..i], &default)));
        }
        args.extend(labels(&p.labels));
        arguments.push(code::call("SUITE.argument", &args).s);
        f.bind_named(&p.name, ruby);
    }
    let check = f.result_type(t.result_check.as_ref())?;
    let body = f.body_lines(&t.body, check, true)?;
    let mut args = vec![code::string(&t.info.qualified), format!("method(:{name})")];
    if !arguments.is_empty() {
        args.push(format!("params: {}", code::list("", "[", &arguments, "]")));
    }
    if !t.given.is_empty() {
        let given = given(&mut f, &t.given)?;
        args.push(format!("given: {given}"));
    }
    Ok(format!("{}\n{}", def(name, &params, &body), code::call("SUITE.test", &args).s))
}

/// The items of a `@given`, in order: `[SUITE.set("shop.open") { true }, SUITE.after("shop.sells")]`.
fn given(f: &mut Fx<'_>, items: &[Given]) -> R<String> {
    let lir = f.g.lir;
    let named = |t: &TestId| code::string(&lir.test(*t).info.qualified);
    let mut given = Vec::new();
    for item in items {
        given.push(match item {
            Given::Test(parent) => format!("SUITE.after({})", named(parent)),
            Given::Place { place, value } => {
                let PlaceRoot::State(state) = &place.root else {
                    return Err(f.g.unsupported(value.span, "a place in no state in `@given`"));
                };
                let state = code::string(&lir.state(*state).info.qualified);
                let (does, lines) = if place.path.is_empty() {
                    ("set", f.in_block(|f| f.value_lines(value))?)
                } else {
                    ("put", f.in_block(|f| f.assign(value.span, place, value))?)
                };
                code::block(&format!("SUITE.{does}({state})"), &[], &lines).s
            }
            Given::Do(call) => {
                let call = f.in_block(|f| f.value_lines(call))?;
                code::block("SUITE.does", &[], &call).s
            }
            Given::Join { test, takes, call } => {
                let (ended, call) = f.in_block(|f| {
                    let ended = f.fresh("ended");
                    for (name, state) in takes {
                        f.bind_named(name, &format!("{ended}.{}", f.g.names.world[state.index()]));
                    }
                    // The rule is a part of no commit.
                    let outside = std::mem::replace(&mut f.outside_rules, false);
                    let call = f.value_lines(call);
                    f.outside_rules = outside;
                    Ok((ended, call?))
                })?;
                code::block(&format!("SUITE.join({})", named(test)), &[ended], &call).s
            }
            Given::Install { pretend, args } => {
                let head = format!("SUITE.with({})", code::string(&pretend_name(lir, *pretend)));
                let absent =
                    |a: &Option<Expr>| if let Some(a) = a { Ok(f.expr(a)?.s) } else { Ok("Spec::ABSENT".into()) };
                match args.iter().map(absent).collect::<R<Vec<_>>>()?.as_slice() {
                    [] => head,
                    told => code::block(&head, &[], &[code::list("", "[", told, "]")]).s,
                }
            }
        });
    }
    Ok(code::list("", "[", &given, "]"))
}

fn check(g: &Gen<'_>, c: &Check) -> R<String> {
    let name = code::string(&c.name);
    Ok(match &c.what {
        CheckWhat::Test(_) => format!("SUITE.scenario({name})"),
        CheckWhat::Property(t) => code::call("SUITE.property", &[name, mentions(g, &g.lir.test(*t).mentions)?]).s,
        CheckWhat::Law(l) => {
            let law = g.lir.law(*l);
            let mut args = vec![name, mentions(g, &law.mentions)?];
            if !law.given.is_empty() {
                args.push(format!("given: {}", given(&mut fx(g), &law.given)?));
            }
            code::call("SUITE.law", &args).s
        }
        CheckWhat::Case { target, args, expect } => {
            let mut f = fx(g);
            let ty;
            let (head, run) = match target {
                CaseTarget::Test(t) => {
                    let mut values = Vec::new();
                    for a in args {
                        values.push(match a {
                            Some(a) => f.expr(a)?.s,
                            None => "Spec::ABSENT".into(),
                        });
                    }
                    let test = code::string(&g.lir.test(*t).info.qualified);
                    ty = g.lir.test(*t).result.clone();
                    ("SUITE.case_of", vec![name, test, thunk(&code::list("", "[", &values, "]"))])
                }
                CaseTarget::Fn(func) => {
                    let d = g.lir.func(*func);
                    let args = f.args(d.info.span, &d.params, args)?;
                    let call = f.call_named(&d.info, &args).s;
                    ty = d.result.clone();
                    ("SUITE.case", vec![name, thunk(&call)])
                }
            };
            let expected = match expect {
                Expected::Value(v) => code::block("SUITE.gives", &[], &f.scoped(|f| f.value_lines(v))?).s,
                Expected::Fail { name, args } => {
                    let head = format!("SUITE.refuses({})", code::string(name));
                    match args.as_slice() {
                        [] => head,
                        data => code::block(&head, &[], &[code::list("", "[", &f.exprs(data)?, "]")]).s,
                    }
                }
            };
            let shown = f.shown_as(&ty).map(|t| format!("type: {t}"));
            code::call(head, &[run, vec![expected], shown.into_iter().collect()].concat()).s
        }
    })
}

/// `5r`, `-1/8r`.
fn rational(num: i128, den: i128) -> String {
    if den == 1 { format!("{num}r") } else { format!("{num}/{den}r") }
}

/// What a property or a law is written with: `SUITE.mentions([1, 90], ["west"], times: [0]) { [[NO, LIMIT]] }`.
fn mentions(g: &Gen<'_>, m: &Mentions) -> R<String> {
    let mut f = fx(g);
    let ints: Vec<String> = m.ints.iter().map(i128::to_string).collect();
    let texts: Vec<String> = m.texts.iter().map(|t| code::string(t)).collect();
    let mut consts = Vec::new();
    for id in &m.consts {
        let c = g.lir.constant(*id);
        if let Some(declared) = &c.declared {
            let value = f.expr(&Expr::new(ExprKind::Const(*id), c.ty.clone(), c.info.span))?.s;
            let labels = set_of(&c.info.labels).bits();
            let labels = (labels != 0).then(|| labels.to_string());
            let place: Vec<String> = [f.dty(declared)?, value].into_iter().chain(labels).collect();
            consts.push(code::list("", "[", &place, "]"));
        }
    }
    // Only what there is: most programs have none of these.
    let more = |name: &str, all: Vec<String>| {
        if all.is_empty() { String::new() } else { format!(", {name}: [{}]", all.join(", ")) }
    };
    let times = more("times", m.times.iter().map(i128::to_string).collect());
    let dates = more("dates", m.dates.iter().map(|d| d.days().to_string()).collect());
    let urls = more("urls", m.urls.iter().map(|t| code::string(t)).collect());
    let decimals = more("decimals", m.decimals.iter().map(|d| rational(d.num(), d.den())).collect());
    let head = format!("SUITE.mentions([{}], [{}]{times}{dates}{urls}{decimals})", ints.join(", "), texts.join(", "));
    if consts.is_empty() {
        return Ok(head);
    }
    Ok(code::block(&head, &[], &[code::list("", "[", &consts, "]")]).s)
}

fn thunk(body: &str) -> String {
    if body.contains('\n') { format!("lambda do\n{}\nend", code::indent(body)) } else { format!("-> {{ {body} }}") }
}
