//! The program's checks as a test suite: each `test` a function in `test/<module>.ts`, and `test/checks.ts`, every
//! check in the order and with the names `spec-lang test` uses.

use crate::code::{Caller, Code, Contracts, Sink, prec};
use crate::decl::{Body, Function, labels};
use crate::drawn::{self, AMONG, AMOUNTS, Drawing, FLOATS, MEASURED, PATTERNED};
use crate::file::Printed;
use crate::names::{float_literal, string_literal};
use crate::out::Out;
use crate::patterns::table;
use crate::plan::Plan;
use crate::pretend::{reads_world, unasked_read_world};
use spec_lang_diag::Diag;
use spec_lang_ir::num::{F64, Ratio};
use spec_lang_ir::{EngineOp, Mentions, ModuleId, Open, RuleKind};
use spec_lang_lir::LTy;
use spec_lang_lir::facts::Commit;
use spec_lang_lir::node::{Expected, Expr, ExprKind, PlaceRoot};
use spec_lang_lir::program::{CaseTarget, CheckWhat, Given, Law, StateRole, Test, TypeDecl, TypeDef, set_of};
use std::collections::BTreeSet;

/// The type of a printed check, a printed test and the suite.
const RUNNER: &str = "test/support/checks.ts";

/// The file of module `m`'s tests, if it has any.
pub fn test_file(plan: &Plan<'_>, m: ModuleId) -> Option<Result<Printed, Vec<Diag>>> {
    let tests: Vec<&Test> = plan.lir.tests.iter().filter(|t| t.info.module == m).collect();
    if tests.is_empty() {
        return None;
    }
    let about = format!(" from the tests of module {}.", plan.source(m));
    let mut out = Out::new(plan, &plan.module(m).tests, &about, None);
    for t in tests {
        out.declaration("test", &t.info, |out| {
            out.function(&Function {
                info: &t.info,
                params: &t.params,
                // The runner does: it says what a run was given.
                fills: false,
                world: true,
                guards: (&[], &[]),
                contracts: Contracts::default(),
                kept: None,
                caller: Caller::Test,
                recurses: false,
                commit: Commit::ReadOnly,
                result: &t.result,
                result_check: t.result_check.as_ref(),
                body: Body::Block(&t.body),
            });
        });
    }
    Some(out.finish())
}

/// `test/checks.ts`: the program as the runner reads it, and every check.
pub fn checks_file(plan: &Plan<'_>) -> Result<Printed, Vec<Diag>> {
    let lir = plan.lir;
    let about = ": every check of the program, in `spec-lang test`'s order.";
    let mut out = Out::new(plan, "test/checks.ts", about, None);
    out.file.namespace_type(RUNNER, "check");
    out.file.value("src/program.ts", "program");
    out.file.value("test/pretend.ts", "pretend");
    let [world, value] = ["World", "WorldValue"].map(|n| out.machine_type(n));

    out.file.blank();
    out.file.line(format!("const tests: Readonly<Record<string, check.Test<{world}>>> = {{"));
    lir.tests.iter().for_each(|t| out.test(t));
    out.file.line("};");

    let drawings = drawn::drawings(plan);
    out.file.blank();
    out.file.line("/** What each property and each law is written with: the draws lean on it. */");
    out.file.line(format!("const mentions: Readonly<Record<string, check.Mentions<{world}>>> = {{"));
    for c in &lir.checks {
        match &c.what {
            CheckWhat::Property(t) => out.mentions(&lir.test(*t).info.qualified, &lir.test(*t).mentions, &drawings),
            CheckWhat::Law(l) => out.mentions(&lir.law(*l).info.qualified, &lir.law(*l).mentions, &drawings),
            CheckWhat::Case { .. } | CheckWhat::Test(_) => {}
        }
    }
    out.file.line("};");

    let begun: Vec<&Law> = lir.laws.iter().filter(|l| !l.given.is_empty()).collect();
    if !begun.is_empty() {
        out.file.blank();
        out.file.line("/** The world that every trace of a law with a `@given` starts from. */");
        out.file.line(format!("const starts: Readonly<Record<string, check.Begun<{world}>>> = {{"));
        begun.iter().for_each(|l| out.begun(l));
        out.file.line("};");
    }

    out.file.blank();
    out.file.line("/** The program as the checks run it: pretend handlers, fresh for every check. */");
    out.file.line(format!("export const suite: check.Program<{world}, {value}> = {{"));
    if plan.lir.kernel.is_some() {
        out.file.value("src/program.ts", "kernelTable");
        out.file.value("test/support/waiting.ts", "Waiting");
        if unasked_read_world(plan) {
            out.file.line(format!("fresh: () => {{\nconst w: {world} = Waiting.world(program.world(pretend(() => w)), kernelTable);\nreturn w;\n}},"));
        } else {
            out.file.line("fresh: () => Waiting.world(program.world(pretend()), kernelTable),");
        }
        out.file.line("waiting: new Waiting(kernelTable),");
        if lir.laws.iter().any(|l| !l.calls_out.is_empty()) {
            out.file.value("test/support/faults.ts", "planned");
            out.file.line("planned: planned(kernelTable),");
        }
    } else {
        out.file.line("fresh: () => program.world(pretend()),");
    }
    if lir.states.iter().any(|s| matches!(s.role, StateRole::Ledger(_))) {
        out.file.value("test/support/owned.ts", "owners");
        out.file.line("owners,");
    }
    if !lir.devices.is_empty() {
        out.registers();
    }
    if lir.laws.iter().any(|l| l.beside.is_some()) {
        out.file.value("test/support/pair.ts", "pairs");
        if plan.lir.kernel.is_some() {
            out.file.value("test/support/pair-world.ts", "waiting");
            out.file.line("pairs: pairs(waiting(kernelTable)),");
        } else {
            out.file.value("test/support/pair.ts", "plain");
            out.file.line("pairs: pairs(plain),");
        }
    }
    out.file.line("pretends: (w) => w.fx as unknown as Record<string, check.Pretend>,");
    out.file.line("states: program.states,\nvalue: program.value,\ntests,\nlaws: program.laws,");
    out.file.line(format!("recursive: {{ {} }},\nmentions,", recursive(plan).join(", ")));
    if !begun.is_empty() {
        out.file.line("starts,");
    }
    if !drawings.is_empty() {
        drawings.iter().for_each(|(file, name)| out.file.value(&format!("test/support/{file}"), name));
        let names: Vec<String> = drawings
            .iter()
            .map(|(_, name)| match *name {
                PATTERNED => out.patterned(),
                AMONG => {
                    let all: Vec<String> = (0..lir.patterns.len()).map(|i| out.pattern(i as i128)).collect();
                    format!("{AMONG}([{}])", all.join(", "))
                }
                MEASURED => format!("{MEASURED}({{ {} }})", layouts(plan).join(", ")),
                name => name.to_string(),
            })
            .collect();
        out.file.line(format!("drawings: [{}],", names.join(", ")));
    }
    out.file.line("};");

    out.file.blank();
    out.file.line(format!("export const checks: readonly check.Check<{world}, {value}>[] = ["));
    for c in &lir.checks {
        let run = match &c.what {
            CheckWhat::Case { target, args, expect } => out.case(*target, args, expect),
            CheckWhat::Test(t) => format!("r.test({})", string_literal(&lir.test(*t).info.qualified)),
            CheckWhat::Property(t) => format!("r.property({})", string_literal(&lir.test(*t).info.qualified)),
            CheckWhat::Law(l) => format!("r.law({})", string_literal(&lir.law(*l).info.qualified)),
        };
        out.file.line(format!("{{ name: {}, run: (r) => {run} }},", string_literal(&c.name)));
    }
    out.file.line("];");
    out.finish()
}

/// The types that can hold a value of their own type, each with the variants a generator ends one by: those that nest
/// the fewest constructors.
fn recursive(plan: &Plan<'_>) -> Vec<String> {
    let entry = |t: &TypeDecl| {
        let least: Vec<String> = match &t.def {
            TypeDef::Sum { variants } => {
                let height = variants.iter().map(|v| v.height).min();
                variants.iter().filter(|v| Some(v.height) == height).map(|v| string_literal(&v.name)).collect()
            }
            TypeDef::Record { .. } | TypeDef::Alias { .. } | TypeDef::RuleSet { .. } | TypeDef::Template => Vec::new(),
        };
        format!("{}: [{}]", string_literal(&t.info.qualified), least.join(", "))
    };
    plan.lir.types.iter().filter(|t| t.recursive).map(entry).collect()
}

/// The layouts some of whose parts say how large others are, each with how these share its room.
fn layouts(plan: &Plan<'_>) -> Vec<String> {
    let entry = |t: &TypeDecl| {
        let layout = t.layout.as_ref()?;
        let mut said = layout.room.map_or(String::new(), |room| format!("room: {room}, "));
        let counted = layout.open.iter().filter_map(|(field, open)| match open {
            Open::Counted { count, each } => Some(format!("{field}: [{count}, {each}]")),
            Open::Rest => None,
        });
        said.push_str(&format!("counted: {{ {} }}", counted.collect::<Vec<_>>().join(", ")));
        if let Some((rest, _)) = layout.open.iter().find(|(_, open)| *open == Open::Rest) {
            said.push_str(&format!(", rest: {rest}"));
        }
        Some(format!("{}: {{ {said} }}", string_literal(&t.info.qualified)))
    };
    plan.lir.types.iter().filter_map(entry).collect()
}

impl Out<'_, '_> {
    /// `patterned({ 3: { table: patterns.re0, least: 1 } })`: what each claim that asks a pattern leaves, by its number.
    fn patterned(&mut self) -> String {
        let lir = self.plan.lir;
        let mut rows = Vec::new();
        for (i, claim) in lir.claims.iter().enumerate() {
            let Some(texts) = &claim.texts else { continue };
            let table = match lir.patterns.iter().position(|p| p.automaton == texts.table) {
                Some(at) => self.pattern(at as i128),
                None => format!("new {}(-1, \"\", {})", self.rt("Pattern"), table(&texts.table)),
            };
            let most = texts.most.map_or(String::new(), |most| format!(", most: {most}"));
            rows.push(format!("{i}: {{ table: {table}, least: {}{most} }}", texts.least));
        }
        format!("{PATTERNED}({{ {} }})", rows.join(", "))
    }

    /// What the devices change before a call that a trace draws: `registers: (w, draw) => { .. },`.
    fn registers(&mut self) {
        let plan = self.plan;
        self.file.line("registers: (w, draw) => {");
        for d in &plan.lir.devices {
            let LTy::Named(ty) = plan.lir.state(d.registers).ty else { continue };
            let TypeDef::Record { fields } = &plan.lir.ty(ty).def else { continue };
            let device = plan.state(d.registers);
            for i in &d.readable {
                let f = &fields[*i as usize];
                let (property, ty) = (plan.field(ty, 0, *i as usize).to_string(), self.type_text(&f.ty));
                let (of, labels) = (self.declared_value(&f.check), set_of(&f.labels).bits());
                self.file.line(format!(
                    "if (draw.keeps()) w.{device} = {{ ...w.{device}, {property}: draw.at({of}, {labels}) as {ty} }};"
                ));
            }
        }
        self.file.line("},");
    }

    /// A test as the runner reads it: `"todo.scenarios.adds": { ... },`.
    fn test(&mut self, t: &Test) {
        let plan = self.plan;
        let id = string_literal(&t.info.qualified);
        let module = plan.module(t.info.module);
        let alias = &module.tests_alias;
        self.file.namespace(&module.tests, alias);
        let body = self.applied(&format!("{alias}.{}", plan.name(&t.info)), true, &t.params, false);
        let params = self.test_params(t);
        let given: Vec<String> = t.given.iter().map(|g| self.given(g)).collect();
        let result = self.type_value(&t.result);
        self.file.line(format!(
            "{id}: {{ id: {id}, params: [{params}], result: {result}, given: [{}], body: {body} }},",
            given.join(", ")
        ));
    }

    /// `"tank.stays_full": { given: [{ test: "tank.full" }], goesOn: [] },`: the items, and the tasks whose runs may be
    /// under way there, for the law traces them.
    fn begun(&mut self, l: &Law) {
        let plan = self.plan;
        let given: Vec<String> = l.given.iter().map(|g| self.given(g)).collect();
        let tasks = l.caused.iter().filter(|r| plan.lir.rule(**r).kind == RuleKind::Task);
        let tasks: Vec<&str> = tasks.map(|r| plan.rule_info(*r)).collect();
        tasks.iter().for_each(|name| self.file.value("src/program.ts", name));
        let is_seed = |g: &Given| matches!(g, Given::Do(call) if matches!(call.kind, ExprKind::Engine { op: EngineOp::RandomSeed, .. }));
        self.file.line(format!(
            "{}: {{ given: [{}], goesOn: [{}]{} }},",
            string_literal(&l.info.qualified),
            given.join(", "),
            tasks.join(", "),
            if l.given.iter().any(is_seed) { ", seeded: true" } else { "" }
        ));
    }

    /// `"todo.laws.grows": { ints: [..], texts: [..], consts: (w) => [[type, value], ..] },`.
    fn mentions(&mut self, id: &str, m: &Mentions, drawings: &BTreeSet<Drawing>) {
        let plan = self.plan;
        let whole = |ns: &[i128]| ns.iter().map(|n| format!("{n}n")).collect::<Vec<String>>().join(", ");
        let texts: Vec<String> = m.texts.iter().map(|t| string_literal(t)).collect();
        let consts = m.consts.iter().map(|id| (*id, plan.lir.constant(*id)));
        let consts: Vec<(String, Expr, u8)> = consts
            .filter_map(|(id, c)| {
                let ty = self.declared_value(c.declared.as_ref()?);
                Some((ty, Expr::new(ExprKind::Const(id), c.ty.clone(), c.info.span), set_of(&c.info.labels).bits()))
            })
            .collect();
        let consts = self.of_world(|code| {
            let places = consts.iter().map(|(ty, value, labels)| {
                let labels = if *labels == 0 { String::new() } else { format!(", {labels}") };
                format!("[{ty}, {}{labels}]", code.expr(value).at(prec::ARROW))
            });
            format!("[{}]", places.collect::<Vec<_>>().join(", "))
        });
        let mut numbers = format!("ints: [{}],", whole(&m.ints));
        // Few programs mention a length of time, a date or an address.
        if !m.times.is_empty() {
            numbers.push_str(&format!(" times: [{}],", whole(&m.times)));
        }
        if !m.dates.is_empty() {
            let days: Vec<i128> = m.dates.iter().map(|d| d.days()).collect();
            numbers.push_str(&format!(" dates: [{}],", whole(&days)));
        }
        if !m.urls.is_empty() {
            let urls: Vec<String> = m.urls.iter().map(|t| string_literal(t)).collect();
            numbers.push_str(&format!(" urls: [{}],", urls.join(", ")));
        }
        // Any number written without a unit may be an amount or a float, whole ones last.
        let every: Vec<Ratio> = m.decimals.iter().copied().chain(m.ints.iter().copied().map(Ratio::from)).collect();
        for (_, name) in drawings {
            let each: Vec<String> = match *name {
                AMOUNTS => {
                    let of = self.rt("Exact.of");
                    every.iter().map(|x| format!("{of}({}n, {}n)", x.num(), x.den())).collect()
                }
                FLOATS => every.iter().map(|x| float_literal(F64::ratio(x.num(), x.den()))).collect(),
                _ => continue,
            };
            numbers.push_str(&format!(" {name}: [{}],", each.join(", ")));
        }
        self.file.line(format!(
            "{}: {{ {numbers} texts: [{}], consts: {consts} }},",
            string_literal(id),
            texts.join(", ")
        ));
    }

    /// The parameters, each with its default as a function of the world and the arguments before it.
    fn test_params(&mut self, t: &Test) -> String {
        let mut out = Vec::new();
        for (i, p) in t.params.iter().enumerate() {
            let mut info = format!("name: {}, type: {}", string_literal(&p.name), self.declared_value(&p.check));
            if let Some(default) = self.default_of(&t.params, i, Caller::Test) {
                info.push_str(&format!(", default: {default}"));
            }
            info.push_str(&labels(&p.labels));
            out.push(format!("{{ {info} }}"));
        }
        out.join(", ")
    }

    fn given(&mut self, g: &Given) -> String {
        match g {
            Given::Test(parent) => {
                format!("{{ test: {} }}", string_literal(&self.plan.lir.test(*parent).info.qualified))
            }
            Given::Place { place, value } => {
                let Some(state) = place.whole_state() else {
                    let changed = self.change(|code| code.assign(place, value, value.span));
                    let PlaceRoot::State(state) = &place.root else { return changed };
                    let state = string_literal(&self.plan.lir.state(*state).info.qualified);
                    return format!("{{ state: {state}, {} }}", changed);
                };
                let value = self.of_world(|code| code.expr(value).at(prec::ARROW));
                let name = string_literal(&self.plan.lir.state(state).info.qualified);
                format!("{{ state: {name}, value: {value} }}")
            }
            Given::Do(call) => format!("{{ {} }}", self.change(|code| code.tail(call, Sink::Discard))),
            Given::Install { pretend, args } => {
                let plan = self.plan;
                let class = plan.pretend(*pretend);
                let handler = plan.handler(plan.lir.pretends[pretend.index()].handler);
                self.file.value("test/pretend.ts", "answered");
                self.file.value("test/pretend.ts", class);
                let answers = self.of_world(|code| {
                    code.world_used = true;
                    let world = reads_world(plan, &plan.lir.pretends[pretend.index()]).then(|| "() => w".to_string());
                    let args: Vec<String> = world.into_iter().chain(code.args(args)).collect();
                    format!("answered(w, {{ {handler}: new {class}({}) }})", args.join(", "))
                });
                format!("{{ handler: {}, answers: {answers} }}", string_literal(handler))
            }
            Given::Join { test, takes, call } => {
                let plan = self.plan;
                let mut code = Code::new(self, true);
                code.reserve("end");
                for (name, state) in takes {
                    code.bind_as(name, &format!("end.{}", plan.state(*state)), false);
                }
                code.tail(call, Sink::Discard);
                let test = string_literal(&plan.lir.test(*test).info.qualified);
                format!("{{ test: {test}, joins: (w, end) => {{\n{}\n}} }}", code.finish().0.join("\n"))
            }
        }
    }

    /// `change: (w) => { ... }`: statements that change the world.
    fn change(&mut self, f: impl FnOnce(&mut Code<'_, '_, '_>)) -> String {
        let mut code = Code::new(self, true);
        code.caller = Caller::Test;
        f(&mut code);
        let world = if code.world_used { "w" } else { "" };
        format!("change: ({world}) => {{\n{}\n}}", code.finish().0.join("\n"))
    }

    /// `r.fnCase(boardSplitFn, () => [7n, 2n], { gives: () => [3n, 1n] })`.
    fn case(&mut self, target: CaseTarget, args: &[Option<Expr>], expect: &Expected) -> String {
        let plan = self.plan;
        let (method, target) = match target {
            CaseTarget::Fn(f) => {
                let info = plan.fn_info(f);
                self.file.value("src/program.ts", info);
                ("fnCase", info.to_string())
            }
            CaseTarget::Test(t) => ("testCase", string_literal(&plan.lir.test(t).info.qualified)),
        };
        let args = self.of_world(|code| format!("[{}]", code.args(args).join(", ")));
        let expect = match expect {
            Expected::Value(want) => format!("gives: {}", self.of_world(|code| code.expr(want).at(prec::ARROW))),
            Expected::Fail { name, args } if args.is_empty() => format!("fails: {}", string_literal(name)),
            Expected::Fail { name, args } => {
                let data = self.of_world(|code| format!("[{}]", code.list(args)));
                format!("fails: {}, data: {data}", string_literal(name))
            }
        };
        format!("r.{method}({target}, {args}, {{ {expect} }})")
    }

    /// A function of the world, `w` left out where nothing reads it.
    fn of_world(&mut self, f: impl FnOnce(&mut Code<'_, '_, '_>) -> String) -> String {
        let mut code = Code::new(self, true);
        code.caller = Caller::Test;
        let value = f(&mut code);
        let value = crate::code::guarded(&value);
        format!("{} => {value}", if code.world_used { "(w)" } else { "()" })
    }
}
