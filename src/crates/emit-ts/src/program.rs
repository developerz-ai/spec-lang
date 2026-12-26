//! `src/program.ts`: the program as data, its rules, functions, laws and foreign calls: what a library's runtime and
//! the checks read.

use crate::file::Printed;
use crate::names::{int_literal, string_literal};
use crate::out::Out;
use crate::plan::Plan;
use spec_lang_diag::Diag;
use spec_lang_ir::laws::Thing;
use spec_lang_ir::{FnId, HandlerId, LawId, RuleId};
use spec_lang_lir::manifest::{Note, NoteArg, NoteValue};
use spec_lang_lir::pending::UNPRINTED;
use spec_lang_lir::program::{Body, Func, Law, Rule};
use spec_lang_lir::{Info, LTy, Param};

pub fn program_file(plan: &Plan<'_>) -> Result<Printed, Vec<Diag>> {
    let lir = plan.lir;
    let about = ": the program as data, what a library's runtime and the checks read.";
    let mut out = Out::new(plan, "src/program.ts", about, None);
    let rules = || (0..).map(RuleId).zip(&lir.rules).filter(|(_, r)| !r.is_generic());
    rules().for_each(|(id, r)| out.rule_info(id, r));
    let printed = || (0..).map(FnId).zip(&lir.fns).filter(|(_, f)| !f.is_generic());
    printed().for_each(|(id, f)| out.fn_info(id, f));
    (0..).map(LawId).zip(&lir.laws).for_each(|(id, l)| out.law_info(id, l));

    let rules = names(rules().map(|(id, _)| plan.rule_info(id)));
    let fns = names(printed().map(|(id, _)| plan.fn_info(id)));
    let laws = names((0..).map(LawId).zip(&lir.laws).map(|(id, _)| plan.law_info(id)));
    let handlers: Vec<String> =
        (0..).map(HandlerId).zip(&lir.handlers).map(|(id, _)| string_literal(plan.handler(id))).collect();
    let bodies = lir.fns.iter().map(|f| (&f.info, &f.body)).chain(lir.rules.iter().map(|r| (&r.info, &r.body)));
    let foreign: Vec<&Info> = bodies.filter(|(_, b)| matches!(b, Body::Extern(_))).map(|(info, _)| info).collect();
    let externs: Vec<String> = foreign.into_iter().map(|info| out.foreign(info)).collect();

    lir.kernel.iter().for_each(|k| out.kernel(k));

    let class = out.rt_type("Program");
    let [world, states] = ["World", "states"].map(|n| out.machine_value(n));
    let [value, held] = ["WorldValue", "Handlers"].map(|n| out.machine_type(n));
    out.file.blank();
    out.file.line("/** The program as data. */");
    out.file.line(format!("export const program: {class}<{world}, {value}> = {{"));
    out.file.line(format!("world: (handlers) => new {world}(handlers as unknown as {held}),"));
    out.file.line(format!("states: {states}(),\nvalue: (w) => w.value(),"));
    out.file.line(format!("rules: [{rules}],\nfns: [{fns}],\nlaws: [{laws}],"));
    out.file.line(format!("externs: [{}],\nhandlers: [{}],\n}};", externs.join(", "), handlers.join(", ")));
    out.finish()
}

fn names<'a>(names: impl Iterator<Item = &'a str>) -> String {
    names.collect::<Vec<_>>().join(", ")
}

impl Out<'_, '_> {
    /// `export const boardAddRule: rt.RuleInfo<World> = { ... };`.
    fn info(&mut self, name: &str, class: &str, properties: &[String]) {
        let (class, world) = (self.rt_type(class), self.machine_type("World"));
        self.file.blank();
        self.file.line(format!("export const {name}: {class}<{world}> = {{ {} }};", properties.join(", ")));
    }

    fn rule_info(&mut self, id: RuleId, r: &Rule) {
        let plan = self.plan;
        let module = plan.lir.modules[r.info.module.index()].name.rsplit('.').next().unwrap_or("");
        let triggers: Vec<String> = r.triggers.iter().map(note).collect();
        let mut all = self.callable(&r.info, &r.params, &r.result, true);
        all.push(format!("module: {}", string_literal(module)));
        all.push(format!("triggers: [{}]", triggers.join(", ")));
        all.extend(r.on_behalf.map(|of| format!("onBehalf: {}", plan.rule_info(of))));
        all.push(format!("reads: {}", plan.facts.rules[id.index()].writes.is_empty()));
        self.info(plan.rule_info(id), "RuleInfo", &all);
    }

    fn fn_info(&mut self, id: FnId, f: &Func) {
        let plan = self.plan;
        let mut all = self.callable(&f.info, &f.params, &f.result, plan.worlds.is_given_to(id));
        if !f.triggers.is_empty() {
            all.push(format!("triggers: [{}]", f.triggers.iter().map(note).collect::<Vec<_>>().join(", ")));
        }
        self.info(plan.fn_info(id), "FnInfo", &all);
    }

    /// What a rule and a `fn` have alike.
    fn callable(&mut self, info: &Info, params: &[Param], result: &LTy, world: bool) -> Vec<String> {
        let callee = self.decl(info);
        let call = self.applied(&callee, world, params, true);
        let params = self.param_infos(params);
        let result = self.type_value(result);
        vec![
            format!("id: {}", string_literal(&info.qualified)),
            format!("name: {}", string_literal(self.plan.lir.written(info))),
            format!("why: {}", info.why.as_ref().map_or_else(|| "undefined".into(), |w| string_literal(w))),
            format!("params: [{params}]"),
            format!("result: {result}"),
            format!("call: {call}"),
        ]
    }

    fn law_info(&mut self, id: LawId, l: &Law) {
        let plan = self.plan;
        let callee = self.decl(&l.info);
        let body = self.applied(&callee, plan.worlds.is_read_by(&l.body), &l.params, false);
        let params = self.param_infos(&l.params);
        let rules = |ids: &[RuleId]| names(ids.iter().map(|r| plan.rule_info(*r)));
        let lir = plan.lir;
        let under: Vec<String> = l.starts_under.iter().map(|u| string_literal(&lir.law(*u).info.qualified)).collect();
        let mut all = vec![
            format!("id: {}", string_literal(&l.info.qualified)),
            format!("params: [{params}]"),
            format!("trace: {}", l.trace.map_or_else(|| "undefined".to_string(), |i| i.to_string())),
            format!("traced: [{}]", rules(&l.traced)),
            format!("start: [{}]", rules(&l.start_rules)),
            format!("wholeDecides: {}", l.whole_decides),
            format!("startsUnder: [{}]", under.join(", ")),
            format!("bindsStored: {}", l.binds_stored),
            format!("body: {body}"),
        ];
        all.extend(l.beside.map(|i| format!("beside: {i}")));
        if !l.things.is_empty() {
            let things: Vec<String> = l.things.iter().map(|t| thing(plan, t)).collect();
            all.push(format!("things: [{}]", things.join(", ")));
        }
        if lir.kernel.is_some() {
            let (fires, calls_out) = (rules(&l.fires), rules(&l.calls_out));
            let calls_out = if calls_out.is_empty() { calls_out } else { format!(", callsOut: [{calls_out}]") };
            let prompt = if l.prompt { ", prompt: true" } else { "" };
            all.push(format!(
                "waits: {{ fires: [{fires}], timed: {}{prompt}, crash: {}{calls_out} }}",
                l.timed, l.crash
            ));
        }
        if l.ahead {
            let horizon = l.horizon.map(|d| format!("horizon: {}", int_literal(d, &LTy::Time)));
            all.push(format!("ahead: {{ {} }}", horizon.unwrap_or_default()));
        }
        self.info(plan.law_info(id), "LawInfo", &all);
    }
}

/// The states by their property, the parameters by their rule and their number.
fn thing(plan: &Plan<'_>, t: &Thing) -> String {
    let states = t.states.iter().map(|s| string_literal(plan.state(*s))).collect::<Vec<_>>().join(", ");
    let params = t.params.iter().map(|(r, i)| format!("[{}, {i}]", plan.rule_info(*r))).collect::<Vec<_>>().join(", ");
    format!("{{ states: [{states}], params: [{params}] }}")
}

/// A library's note as a value of the runtime: `cli("add")`, `tick(60Hz)`.
pub fn note(n: &Note) -> String {
    let (library, name) = (string_literal(&n.library), string_literal(&n.name));
    format!("{{ library: {library}, name: {name}, args: [{}] }}", note_args(&n.args))
}

fn note_args(args: &[NoteArg]) -> String {
    let arg = |a: &NoteArg| format!("{{ param: {}, value: {} }}", string_literal(&a.param), note_value(&a.value));
    args.iter().map(arg).collect::<Vec<_>>().join(", ")
}

fn note_value(v: &NoteValue) -> String {
    match v {
        NoteValue::Int(n) => format!("{{ kind: \"int\", value: {n}n }}"),
        NoteValue::Text(t) => format!("{{ kind: \"text\", value: {} }}", string_literal(t)),
        NoteValue::Quantity { value, unit } => {
            format!("{{ kind: \"quantity\", value: {value}n, unit: {} }}", string_literal(unit))
        }
        NoteValue::Variant { name, args } => {
            format!("{{ kind: \"variant\", name: {}, args: [{}] }}", string_literal(name), note_args(args))
        }
        NoteValue::Bool(_) | NoteValue::Name(_) | NoteValue::List(_) | NoteValue::Expr(_) => UNPRINTED.into(),
    }
}
