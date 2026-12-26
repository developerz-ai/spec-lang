//! `src/program/waits.cpp`: what the runtime asks of a program in which something waits (`rt::Waiting`, `rt::Tasks`).
//! The states, functions and rules are printed as any others, in the module `kernel`; here each is given its part.

use crate::decls::{Unit, banner, guards, includes, params};
use crate::emit::{Caller, Code, Fx, Gen, machine_param, no_span, value};
use crate::names::{different, string_literal};
use crate::reach::Reach;
use spec_lang_ir::{EngineOp, FnId, HandlerId, Over, RuleId, RuleKind, TypeId};
use spec_lang_lir::facts::Effects;
use spec_lang_lir::node::{Expr, ExprKind};
use spec_lang_lir::pending::{self, UNPRINTED};
use spec_lang_lir::program::{Fall, Kernel, OpKind, Since, TaskRuns, Wait};
use spec_lang_lir::{GuardKind, LTy, Lir, Module, Param, TypeDef, Variant, walk};
use std::collections::BTreeSet;
use std::fmt::Write;

/// Whether it is the module of what waits, which the program did not write.
pub fn is_made(m: &Module) -> bool {
    m.id.index() > 0 && m.path.is_empty()
}

/// What `rt::Waiting` declares and `Machine` defines here.
const ASKED: &[(&str, &str, &str)] = &[
    ("rt::Counters", "counters", "() const"),
    ("void", "set_counters", "(const rt::Counters& numbers)"),
    ("rt::Time", "now", "() const"),
    ("void", "set_now", "(rt::Time now)"),
    ("void", "set_time", "(rt::Time to)"),
    ("rt::Dyn", "run", "(const rt::Event& event)"),
    ("std::vector<rt::Dyn>", "ready", "()"),
    ("rt::Text", "who", "(const rt::Dyn& turn)"),
    ("rt::Int", "unfinished", "()"),
    ("void", "perform", "(const rt::Dyn& turn)"),
    ("void", "deliver", "(const rt::Dyn& queued)"),
    ("std::optional<rt::Lane>", "lane", "(const rt::Dyn& queued) const"),
    ("std::vector<rt::Due>", "due", "()"),
    ("void", "fall", "(const rt::Dyn& what)"),
    ("void", "forget", "()"),
];

/// The members of `Machine` that this file defines, as `machine.hpp` declares them.
pub fn members(lir: &Lir, k: &Kernel) -> String {
    let mut out = String::from(
        "\n// The world where a trace starts: whatever is in it began now.\nvoid stand(World start);\n\n// What the runtime asks of a program in which something waits.\n",
    );
    for (ty, name, rest) in ASKED {
        let _ = writeln!(out, "{ty} {name}{rest} override;");
    }
    if !k.runs.is_empty() {
        out.push_str("const rt::Task* task(int number) const override;\n");
    }
    if stand_ins(lir).next().is_some() {
        out.push_str("std::optional<int> on_behalf(int number) const override;\n");
    }
    if k.runs.iter().any(|t| t.asks.is_some()) {
        out.push_str("std::optional<rt::RunId> run_of(const rt::Dyn& turn) const override;\n");
    }
    out
}

/// The rules that a step of a task calls in place of another, each with that one.
fn stand_ins(lir: &Lir) -> impl Iterator<Item = (RuleId, RuleId)> {
    let steps = (0..).map(RuleId).zip(&lir.rules).filter(|(_, r)| r.kind != RuleKind::Task);
    steps.filter_map(|(id, r)| Some((id, r.on_behalf?)))
}

/// Whether a call of it from outside is a step of a trace: it is a rule of the program, or it stands for one.
fn is_a_step(lir: &Lir, r: RuleId) -> bool {
    let d = lir.rule(r);
    d.on_behalf.is_some() || !is_made(&lir.modules[d.info.module.index()])
}

/// The variants of the sum that `t` names, with its number.
fn sum<'l>(lir: &'l Lir, t: &LTy) -> (TypeId, &'l [Variant]) {
    match t {
        LTy::Named(id) => match &lir.ty(*id).def {
            TypeDef::Sum { variants } => (*id, variants),
            _ => (*id, &[]),
        },
        _ => (TypeId(0), &[]),
    }
}

fn item_of(t: &LTy) -> &LTy {
    match t {
        LTy::List(x) | LTy::Array(x, _) => x,
        _ => t,
    }
}

/// The type of the field of this name of the record that `t` names.
fn field<'l>(lir: &'l Lir, t: &LTy, name: &str) -> &'l LTy {
    let fields = match t {
        LTy::Named(id) => match &lir.ty(*id).def {
            TypeDef::Record { fields } => fields.as_slice(),
            _ => &[],
        },
        _ => &[],
    };
    fields.iter().find(|f| f.name == name).map_or(&LTy::Unit, |f| &f.ty)
}

/// The types that more than one part needs.
struct Roles<'g, 'a> {
    g: &'g Gen<'a>,
    k: &'a Kernel,
    turn: &'a LTy,
    queued: &'a LTy,
    item: &'a LTy,
    what: &'a LTy,
}

impl<'g, 'a> Roles<'g, 'a> {
    fn of(g: &'g Gen<'a>, k: &'a Kernel) -> Self {
        let lir = g.lir;
        let queued = &lir.rule(k.take).result;
        let what = field(lir, item_of(&lir.func(k.due).result), "what");
        Roles { g, k, turn: item_of(&lir.func(k.ready).result), queued, item: field(lir, queued, "item"), what }
    }

    /// The statements for variant `tag` of `on`, whose fields `then` reads as those of `name`.
    fn case(&self, t: &LTy, tag: usize, on: &str, name: &str, then: &str) -> String {
        let (id, _) = sum(self.g.lir, t);
        let variant = self.g.variant_name(id, tag as u32);
        let cond = if self.g.is_enum(id) {
            format!("{on} == {variant}")
        } else if then.contains(&format!("{name}->")) {
            format!("const auto* {name} = std::get_if<{variant}>(&{on}.alt)")
        } else {
            format!("std::holds_alternative<{variant}>({on}.alt)")
        };
        format!("if ({cond}) {{\n{then}}}\n")
    }

    /// The fields of variant `tag`, each as it is read from `name`.
    fn fields(&self, t: &LTy, tag: usize, name: &str) -> Vec<String> {
        let (id, variants) = sum(self.g.lir, t);
        let count = variants[tag].fields.len() as u32;
        (0..count).map(|i| format!("{name}->{}", self.g.field_name(id, Some(tag as u32), i))).collect()
    }

    /// The call of a rule or the start of a task.
    fn come(&self, r: RuleId, given: &[Option<String>], timer: bool) -> String {
        let mut fx = Fx::new(self.g, Some("(*this)"), no_span());
        let event = fx.event(r, given);
        let event = fx.resolve(&event);
        if self.g.lir.rule(r).kind == RuleKind::Task {
            format!("return start({}, {event});\n", self.g.rule_const(r))
        } else if timer {
            format!("return fire({event});\n")
        } else {
            format!("called({event});\nreturn;\n")
        }
    }
}

const NONE: &str = "rt::stop(\"E-RUNTIME\", \"something waits that is none of the program's\");\n";

/// The rules that something calls by their number: a trace, the queue, a timer, a step of a task.
fn called_by_number(lir: &Lir, k: &Kernel) -> BTreeSet<RuleId> {
    let mut all: BTreeSet<RuleId> =
        lir.laws.iter().flat_map(|l| l.traced.iter().chain(&l.start_rules)).copied().collect();
    all.extend(k.waits.iter().map(|w| w.rule).chain(k.timers.iter().map(|t| t.rule)));
    let tasks = lir.rules.iter().filter(|r| r.kind == RuleKind::Task);
    for body in tasks.filter_map(|r| r.body.expr()) {
        walk::exprs(body, &mut |e| {
            if let ExprKind::CallRule { rule, .. } = &e.kind {
                all.insert(*rule);
            }
        });
    }
    all.retain(|r| lir.rule(*r).kind != RuleKind::Task && is_a_step(lir, *r));
    all
}

/// The file; `None` when nothing waits.
pub fn waits(g: &Gen<'_>) -> Option<Unit> {
    let lir = g.lir;
    let k = lir.kernel.as_ref()?;
    let roles = Roles::of(g, k);
    let mut text = banner("what waits, falls due and is under way in the program");
    text.push_str("#include \"program/machine.hpp\"\n\n");
    let mut reach = Reach::default();
    let rules = called_by_number(lir, k);
    rules.iter().for_each(|r| {
        reach.modules.insert(lir.rule(*r).info.module);
    });
    for r in &lir.rules {
        r.params.iter().filter_map(|p| p.default.as_ref()).for_each(|d| reach.expr(g, d));
        r.guards.iter().filter(|x| x.kind == GuardKind::Access).for_each(|x| reach.expr(g, &x.cond));
    }
    for t in &k.runs {
        reach.modules.insert(lir.rule(t.task).info.module);
    }
    reach.modules.insert(lir.rule(k.take).info.module);
    text.push_str(&g.family_includes(&reach, None));
    text.push_str(&includes(g, &reach.modules));
    text.push_str("\nnamespace program {\n\n");
    if !k.runs.is_empty() {
        text.push_str("namespace {\n\n");
        k.runs.iter().for_each(|t| task(g, t, &mut text));
        text.push_str("}  // namespace\n\n");
    }
    for (ty, name, rest) in ASKED {
        let _ = writeln!(text, "{ty} Machine::{name}{rest} {{\n{}}}\n", member(&roles, name, &rules));
    }
    if !k.runs.is_empty() {
        let cases: String = k
            .runs
            .iter()
            .map(|t| format!("case {}:\nreturn &{};\n", g.rule_const(t.task), g.names.rule_numbers[t.task.index()]))
            .collect();
        let _ = writeln!(
            text,
            "const rt::Task* Machine::task(int number) const {{\nswitch (number) {{\n{cases}default:\nreturn nullptr;\n}}\n}}\n"
        );
    }
    if stand_ins(lir).next().is_some() {
        let case = |(r, of)| format!("case {}:\nreturn {};\n", g.rule_const(r), g.rule_const(of));
        let cases: String = stand_ins(lir).map(case).collect();
        let _ = writeln!(
            text,
            "std::optional<int> Machine::on_behalf(int number) const {{\nswitch (number) {{\n{cases}default:\nreturn std::nullopt;\n}}\n}}\n"
        );
    }
    if k.runs.iter().any(|t| t.asks.is_some()) {
        let run = |(i, t): (usize, &TaskRuns)| {
            let number = &roles.fields(roles.turn, i + 1, "run")[0];
            let then = format!("return rt::RunId{{{}, {number}}};\n", g.rule_const(t.task));
            t.asks.map(|_| roles.case(roles.turn, i + 1, "next", "run", &then))
        };
        let cases: String = k.runs.iter().enumerate().filter_map(run).collect();
        let _ = writeln!(
            text,
            "std::optional<rt::RunId> Machine::run_of(const rt::Dyn& turn) const {{\nconst auto& next = turn.as<{}>();\n{cases}return std::nullopt;\n}}\n",
            g.ty(roles.turn)
        );
    }
    let since: String = k.since.iter().map(|s| since(g, s, "*this", "")).collect();
    let _ = writeln!(
        text,
        "void Machine::stand(World start) {{\nworld = std::move(start);\n{since}}}\n\n}}  // namespace program"
    );
    Some(Unit { path: "src/program/waits.cpp".into(), text })
}

/// `kernel.orders_since = stays(world.orders, kernel.now);`: what the places of a flow in a state are since, once it was
/// written from outside every rule. `at` comes before a member of `machine`: `ctx.`, or nothing in a member function.
pub fn since(g: &Gen<'_>, s: &Since, machine: &str, at: &str) -> String {
    let Some(k) = &g.lir.kernel else { return UNPRINTED.into() };
    let lead = if g.fn_ctx(s.stays) { format!("{machine}, ") } else { String::new() };
    let of = |state| format!("{at}{}", g.member(state));
    format!("{} = {}({lead}{}, {});\n", of(s.since), g.fn_name(s.stays), of(s.state), of(k.now))
}

/// A call of a function without parameters in a member of the machine.
fn asked_of(g: &Gen<'_>, f: FnId) -> String {
    format!("{}({})", g.fn_name(f), if g.fn_ctx(f) { "*this" } else { "" })
}

/// The same of a function with one parameter.
fn asked_with(g: &Gen<'_>, f: FnId, arg: &str) -> String {
    format!("{}({}{arg})", g.fn_name(f), if g.fn_ctx(f) { "*this, " } else { "" })
}

fn member(roles: &Roles<'_, '_>, name: &str, rules: &BTreeSet<RuleId>) -> String {
    let Roles { g, k, .. } = *roles;
    let lir = g.lir;
    let numbers = ["commits", "starts", "ids", "seed", "words"];
    let fields = |of: &str| numbers.map(|n| format!("{of}.{n}")).join(", ");
    match name {
        "counters" => {
            format!("const auto& now = {};\nreturn {{{}}};\n", g.member(k.counters), fields("now"))
        }
        "set_counters" => format!("assign({}, {{{}}});\n", g.member(k.counters), fields("numbers")),
        "now" => format!("return {};\n", g.member(k.now)),
        "set_now" => format!("{} = now;\n", g.member(k.now)),
        "set_time" => format!("{}(*this, to);\n", g.rule_name(k.set)),
        "forget" => format!("{}(*this);\n", g.rule_name(k.forget)),
        "run" => {
            let case = |r: &RuleId| {
                format!("case {}:\nreturn rt::run({}, *this, event.args);\n", g.rule_const(*r), g.rule_name(*r))
            };
            let cases: String = rules.iter().map(case).collect();
            format!(
                "switch (event.rule) {{\n{cases}default:\nrt::stop(\"E-RUNTIME\", \"a call of a rule that nothing calls by its number\");\n}}\n"
            )
        }
        "ready" => {
            format!("const auto turns = {};\nreturn {{turns.begin(), turns.end()}};\n", asked_of(g, k.ready))
        }
        "who" => format!("return {};\n", asked_with(g, k.who, &format!("turn.as<{}>()", g.ty(roles.turn)))),
        "unfinished" => format!("return {};\n", asked_of(g, k.unfinished)),
        "perform" => {
            let asked = (!k.waits.is_empty()).then(|| {
                let at = &roles.fields(roles.turn, 0, "asked")[0];
                let then = format!("return take(rt::Dyn{{{}(*this, {at})}});\n", g.rule_name(k.take));
                roles.case(roles.turn, 0, "next", "asked", &then)
            });
            let run = |(i, t): (usize, &TaskRuns)| {
                let then = format!(
                    "return go_on({}, rt::Dyn{{{}}});\n",
                    g.rule_const(t.task),
                    roles.fields(roles.turn, i + 1, "run")[1]
                );
                roles.case(roles.turn, i + 1, "next", "run", &then)
            };
            let cases: String = asked.into_iter().chain(k.runs.iter().enumerate().map(run)).collect();
            if cases.is_empty() {
                return format!("static_cast<void>(turn);\n{NONE}");
            }
            format!("const auto& next = turn.as<{}>();\n{cases}{NONE}", g.ty(roles.turn))
        }
        "deliver" => {
            let to = |(tag, w): (usize, &Wait)| {
                let mut fields = roles.fields(roles.item, tag, "to").into_iter();
                let given: Vec<Option<String>> =
                    w.given.iter().map(|given| if *given { fields.next() } else { None }).collect();
                roles.case(roles.item, tag, "item", "to", &roles.come(w.rule, &given, false))
            };
            let cases: String = k.waits.iter().enumerate().map(to).collect();
            if cases.is_empty() {
                return format!("static_cast<void>(queued);\n{NONE}");
            }
            format!("const auto& item = queued.as<{}>().item;\n{cases}{NONE}", g.ty(roles.queued))
        }
        "lane" => {
            let to = |(tag, w): (usize, &Wait)| {
                let then = format!("return rt::Lane{{from.commit, {}}};\n", g.rule_const(w.rule));
                w.event.map(|_| roles.case(roles.item, tag, "from.item", "to", &then))
            };
            let cases: String = k.waits.iter().enumerate().filter_map(to).collect();
            if cases.is_empty() {
                return "static_cast<void>(queued);\nreturn std::nullopt;\n".into();
            }
            format!("const auto& from = queued.as<{}>();\n{cases}return std::nullopt;\n", g.ty(roles.queued))
        }
        "due" => {
            let kind = |(tag, f): (usize, &Fall)| {
                let (kind, rule) = match f {
                    Fall::Timer(i) => ("timer", k.timers[*i as usize].rule),
                    Fall::Deadline(r) => ("deadline", *r),
                    Fall::Wake(i) => ("wake", k.runs[*i as usize].task),
                };
                let then = format!(
                    "all.push_back({{next.at, rt::Due::Kind::{kind}, {}, rt::Dyn{{next.what}}}});\n",
                    g.rule_const(rule)
                );
                roles.case(roles.what, tag, "next.what", "it", &then)
            };
            let cases: String = k.falls.iter().enumerate().map(kind).collect();
            if cases.is_empty() {
                return "return {};\n".into();
            }
            format!(
                "std::vector<rt::Due> all;\nfor (const auto& next : {}) {{\n{cases}}}\nreturn all;\n",
                asked_of(g, k.due)
            )
        }
        "fall" => {
            let fall = |(tag, f): (usize, &Fall)| {
                let then = match f {
                    Fall::Timer(i) => {
                        let t = &k.timers[*i as usize];
                        let none = vec![None; lir.rule(t.rule).params.len()];
                        format!("{}(*this);\n{}", g.rule_name(t.fired), roles.come(t.rule, &none, true))
                    }
                    Fall::Deadline(r) => {
                        let of = roles.fields(roles.what, tag, "of");
                        let args: Vec<String> =
                            std::iter::once("*this".to_string()).chain(of.iter().cloned()).collect();
                        let event: Vec<String> = of.iter().map(|x| format!("rt::Dyn{{{x}}}")).collect();
                        format!(
                            "{}({});\nreturn passed(rt::Event{{{}, {{{}}}}});\n",
                            g.rule_name(*r),
                            args.join(", "),
                            g.rule_const(*r),
                            event.join(", ")
                        )
                    }
                    Fall::Wake(i) => {
                        let key = &roles.fields(roles.what, tag, "of")[1];
                        format!("return {}(*this, {key});\n", g.rule_name(k.runs[*i as usize].wake))
                    }
                };
                roles.case(roles.what, tag, "due", "of", &then)
            };
            let cases: String = k.falls.iter().enumerate().map(fall).collect();
            if cases.is_empty() {
                return format!("static_cast<void>(what);\n{NONE}");
            }
            format!("const auto& due = what.as<{}>();\n{cases}{NONE}", g.ty(roles.what))
        }
        _ => UNPRINTED.into(),
    }
}

/// The name of a function beside what stands for the task `name`: another task may be called `foo_given`.
fn beside(g: &Gen<'_>, name: &str, what: &str) -> String {
    let is_free = |s: &String| !g.names.rule_numbers.contains(s);
    let numbered = (2..).map(|n| format!("{name}_{what}{n}"));
    std::iter::once(format!("{name}_{what}")).chain(numbered).find(is_free).unwrap_or_default()
}

/// Prints the function that gives the arguments of a run, which keeps a record of them; gives its name.
fn given(g: &Gen<'_>, t: &TaskRuns, name: &str, out: &mut String) -> String {
    let lir = g.lir;
    let LTy::Map(_, run) = &lir.state(t.runs).ty else { return UNPRINTED.into() };
    let LTy::Named(run) = **run else { return UNPRINTED.into() };
    let TypeDef::Record { fields } = &lir.ty(run).def else { return UNPRINTED.into() };
    let Some(LTy::Named(kept)) = fields.iter().find(|f| f.name == "args").map(|f| &f.ty) else {
        return UNPRINTED.into();
    };
    let info = &lir.rule(t.task).info;
    let all: Vec<String> = (0..)
        .zip(&lir.rule(t.task).params)
        .map(|(i, _)| format!("rt::Dyn{{{}}}", g.field("of", *kept, None, i)))
        .collect();
    let given = beside(g, name, "given");
    let _ = writeln!(
        out,
        "// What a run of {} was given.\nrt::Task::Args {given}(const {}&{}) {{\nreturn {{{}}};\n}}\n",
        info.qualified,
        g.ty(&LTy::Named(*kept)),
        if all.is_empty() { "" } else { " of" },
        all.join(", ")
    );
    given
}

/// What `rt::TaskOf` is told of a task.
fn task(g: &Gen<'_>, t: &TaskRuns, out: &mut String) {
    let rule = g.lir.rule(t.task);
    let name = &g.names.rule_numbers[t.task.index()];
    let mut parts = vec![format!("&Kernel::{}", g.state_field(t.runs)), given(g, t, name, out)];
    parts.extend([t.start, t.began, t.note, t.well, t.failed, t.task].map(|r| g.rule_name(r)));
    let has_access = rule.guards.iter().any(|x| x.kind == GuardKind::Access);
    if has_access {
        let mut fx = Fx::new(g, Some("ctx"), rule.info.span);
        fx.caller = Caller::Task;
        let plain = params(g, &mut fx, &rule.params, Some(&machine_param())).plain;
        let mut body = String::new();
        guards(&mut fx, &rule.guards, GuardKind::Access, &mut body);
        let access = beside(g, name, "access");
        let head = format!("// Who may call {} from outside.\nvoid {access}({plain})", rule.info.qualified);
        let _ = writeln!(out, "{}\n", fx.resolve(&format!("{head} {{\n{body}}}")));
        parts.push(access);
    }
    // Null for each that it lacks, up to the last that it has.
    let more = [
        t.facts.map(|f| g.fn_name(f)),
        t.hold.map(|r| g.rule_name(r)),
        t.called.map(|c| g.fn_name(c.waits)),
        t.called.map(|c| g.rule_name(c.ended)),
        t.asks.map(|a| g.fn_name(a.said)),
        t.asks.and_then(|a| a.sleep).map(|r| g.rule_name(r)),
    ];
    if let Some(last) = more.iter().rposition(Option::is_some) {
        parts.extend((!has_access).then(|| "nullptr".to_string()));
        parts.extend(more.into_iter().take(last + 1).map(|part| part.unwrap_or_else(|| "nullptr".into())));
    }
    let within = rule.budget.within.as_ref().map_or("{}".to_string(), |w| {
        let over = match w.over {
            Over::Stop => "stop",
            Over::Refuse => "refuse",
            Over::Report => "report",
        };
        format!("rt::Within{{{}, rt::Within::Over::{over}}}", value::number(w.limit, &LTy::Time).at(2))
    });
    let _ = writeln!(
        out,
        "// The runs of {}.\nconst rt::TaskOf<{}> {name}{{{}, {within}}};\n",
        rule.info.qualified,
        parts.join(", "),
        g.rule_const(t.task)
    );
}

// ---- nodes ----

/// A name or a number: whatever stands beside it takes nothing out of it.
fn is_a_word(text: &str) -> bool {
    text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// `head` with `call` as its last argument, which it evaluates when it is time, or more than once.
fn wrapped(head: &str, call: &Code) -> Code {
    match call.s.strip_suffix(", rt::unit") {
        Some(call) => Code::new(format!("{head}[&] {{ {call}; }}), rt::unit"), 1),
        None => Code::atom(format!("{head}[&] {{ return {}; }})", call.at(2))),
    }
}

impl Fx<'_, '_> {
    /// The arguments of a call of `r` by its number, `{rt::Dyn{n}, rt::Dyn{by}}`, when these are given; and the statements
    /// before it, the defaults of the others.
    pub fn arguments(&mut self, r: RuleId, given: &[Option<String>]) -> (String, String) {
        let g = self.g;
        let rule = g.lir.rule(r);
        let mut before = String::new();
        let mut args = Vec::new();
        self.push_scope();
        let names = different(rule.params.iter().map(|p| p.name.as_str()));
        let read: BTreeSet<String> = (rule.params.iter().zip(given).filter(|(_, given)| given.is_none()))
            .filter_map(|(p, _)| p.default.as_ref())
            .flat_map(|d| walk::locals(d).read)
            .collect();
        for ((p, given), name) in rule.params.iter().zip(given).zip(names) {
            let mut named = |fx: &mut Self, value: &str| {
                let name = fx.fresh(&name);
                let _ = writeln!(before, "const {} {name} = {value};", g.ty(&p.ty));
                name
            };
            let text = match (given, &p.default) {
                // A default says it as a part of something larger: `b + 1` times two is not `b + 1 * 2`.
                (Some(text), _) if read.contains(&p.name) && !is_a_word(text) => named(self, text),
                (Some(text), _) => text.clone(),
                (None, Some(d)) => {
                    let value = self.expr_typed(d);
                    named(self, &value)
                }
                (None, None) => UNPRINTED.into(),
            };
            self.bind(&p.name, &text);
            args.push(format!("rt::Dyn{{{text}}}"));
        }
        self.pop_scope();
        (before, format!("{{{}}}", args.join(", ")))
    }

    /// `[&] { return rt::Event{rule::sells, {..}}; }`: a call by its number. A default is evaluated in it, for it is a part
    /// of the call's commit.
    pub fn event(&mut self, r: RuleId, given: &[Option<String>]) -> String {
        let (before, args) = self.arguments(r, given);
        format!("[&] {{ {before}return rt::Event{{{}, {args}}}; }}", self.g.rule_const(r))
    }

    /// Whether nobody can tell that `e` is evaluated in the commit of a call and not before it. A failure can: a call
    /// whose argument fails never began.
    fn is_quiet(&self, e: &Expr) -> bool {
        let fx = self.g.facts.expr(e);
        fx.writes.is_empty() && fx.ops.is_empty() && fx.locals_written.is_empty() && fx.fails.is_empty()
    }

    /// The arguments that are given, as texts to say where they are needed. Where one does something they are all
    /// evaluated in `out` first, in order.
    fn given(&mut self, params: &[Param], args: &[Option<Expr>], out: &mut String) -> Vec<Option<String>> {
        let quiet = args.iter().flatten().all(|a| self.is_quiet(a));
        let one = |(p, a): (&Param, &Option<Expr>)| {
            let a = a.as_ref()?;
            if quiet {
                return Some(self.expr(a).at(2));
            }
            let name = self.fresh("arg");
            let _ = writeln!(out, "const {} {name} = {};", self.g.ty(&p.ty), self.expr_typed(a));
            Some(name)
        };
        params.iter().zip(args).map(one).collect()
    }

    /// A call of a rule from outside every rule: by a test, or by a task.
    pub fn call_outside(&mut self, r: RuleId, args: &[Option<Expr>], e: &Expr) -> Code {
        let g = self.g;
        let (rule, ctx) = (g.lir.rule(r), self.ctx(e.span));
        let is_task = rule.kind == RuleKind::Task;
        let is_start = g.lir.kernel.iter().flat_map(|k| &k.runs).any(|t| t.start == r);
        let mut before = String::new();
        let how = match self.caller {
            // By its number: it is a step of a trace.
            Caller::Task if !is_task && !is_start => {
                let given = self.given(&rule.params, args, &mut before);
                let call = format!("{ctx}.asked<{}>({})", g.ty(&e.ty), self.event(r, &given));
                return self.after(before, Code::atom(call), &e.ty);
            }
            Caller::Test if is_task => {
                let given = self.given(&rule.params, args, &mut before);
                let (defaults, args) = self.arguments(r, &given);
                before.push_str(&defaults);
                let call = format!("{ctx}.direct({}, {args})", g.rule_const(r));
                let call = match e.ty {
                    LTy::Unit => Code::new(format!("{call}, rt::unit"), 1),
                    _ => Code::atom(format!("{call}.as<{}>()", g.ty(&e.ty))),
                };
                return self.after(before, call, &e.ty);
            }
            Caller::Task if is_start => "commit",
            Caller::Task => "inlined",
            _ => "call",
        };
        let call = if args.iter().flatten().all(|a| self.is_quiet(a)) {
            self.call(&g.rule_name(r), Some(ctx.clone()), &rule.params, args, &e.ty, &g.facts.expr(e))
        } else {
            let given = self.given(&rule.params, args, &mut before);
            let named = |(a, name): (&Option<Expr>, Option<String>)| {
                let (a, name) = (a.as_ref()?, name?);
                self.bind(&name, &name);
                Some(Expr::new(ExprKind::Local(name), a.ty.clone(), a.span))
            };
            let named: Vec<Option<Expr>> = args.iter().zip(given).map(named).collect();
            self.call(&g.rule_name(r), Some(ctx.clone()), &rule.params, &named, &e.ty, &Effects::default())
        };
        let call = wrapped(&format!("{ctx}.{how}("), &call);
        self.after(before, call, &e.ty)
    }

    /// `code` once `before` is done.
    fn after(&self, before: String, code: Code, ty: &LTy) -> Code {
        if before.is_empty() {
            return code;
        }
        Code::atom(format!("[&]() -> {} {{\n{before}return {};\n}}()", self.g.ty(ty), code.at(2)))
    }

    /// A call to the outside, `call`, which may be lost or come twice; the call itself when the operation is none.
    pub fn sent(&mut self, handler: HandlerId, op: u32, call: Code, e: &Expr) -> Code {
        let o = &self.g.lir.handler(handler).ops[op as usize];
        if o.kind != OpKind::Task || self.g.lir.kernel.is_none() {
            return call;
        }
        let fails = o.fails.as_ref().map_or("nullptr".to_string(), |f| string_literal(f));
        wrapped(&format!("{}.send({fails}, ", self.ctx(e.span)), &call)
    }

    /// `Step`, `Await`, `Look`, `All`, `Race`.
    pub fn of_task(&mut self, e: &Expr) -> Code {
        let ctx = self.ctx(e.span);
        let made = |what: &str, site: u32, rest: Vec<String>| {
            Code::atom(format!("rt::{what}<{site}>({ctx}, {})", rest.join(", ")))
        };
        match &e.kind {
            ExprKind::Step { site, call } => {
                if let ExprKind::Effect { handler, op, args, .. } = &call.kind
                    && let of = self.g.lir.handler(*handler)
                    && let Some(o) = of.ops.get(*op as usize).filter(|o| o.kind == OpKind::Task)
                {
                    let given: Vec<String> =
                        args.iter().map(|a| format!("rt::Dyn{{{}}}", self.expr(a).at(2))).collect();
                    let name = string_literal(&format!("{}.{}", of.name, o.name));
                    let fails = o.fails.as_ref().map_or("nullptr".to_string(), |f| string_literal(f));
                    let given = format!("[&] {{ return std::vector<rt::Dyn>{{{}}}; }}", given.join(", "));
                    return made("ask", *site, vec![name, fails, given, self.thunk(call)]);
                }
                // An argument is a part of the step: one that ends without a value does so once, when the step is made.
                let total = |a: &Option<Expr>| a.as_ref().is_some_and(|a| self.g.facts.expr(a).is_total());
                if let ExprKind::CallRule { rule, args } = &call.kind
                    && args.iter().all(total)
                    && is_a_step(self.g.lir, *rule)
                {
                    let mut rest = vec![self.g.rule_const(*rule)];
                    rest.extend(args.iter().flatten().map(|a| self.expr(a).at(2)));
                    return made("step", *site, rest);
                }
                let call = self.thunk(call);
                made("step", *site, vec![call])
            }
            ExprKind::Await { site, task, start } => {
                let start = self.thunk(start);
                made("await", *site, vec![self.g.rule_const(*task), start])
            }
            ExprKind::Look { site, value } => {
                let read = self.thunk(value);
                made("look", *site, vec![read])
            }
            ExprKind::All { site, branches } => {
                let branches = branches.iter().map(|b| self.thunk(b)).collect();
                made("all", *site, branches)
            }
            ExprKind::Race { site, branches, timeout } => {
                let timeout = timeout.as_ref().map_or("{}".to_string(), |t| self.expr(t).at(2));
                let branches = branches.iter().map(|b| self.thunk(b));
                made("race", *site, std::iter::once(timeout).chain(branches).collect())
            }
            _ => Code::atom(UNPRINTED),
        }
    }

    /// What a body asks of its run: the record that has it, and the field.
    fn fact(&self, op: EngineOp) -> Option<(String, &str)> {
        let field = match op {
            EngineOp::RunAttempt => 0,
            EngineOp::RunDue => 1,
            EngineOp::RunKey => 2,
            _ => return None,
        };
        let facts = &self.g.lir.func(self.g.lir.kernel.as_ref()?.runs.iter().find_map(|t| t.facts)?).result;
        let LTy::Named(record) = facts else { return None };
        Some((self.g.ty(facts), self.g.field_name(*record, None, field)))
    }

    /// `Id.fresh()`, `random.*`, and what only a test says of its world.
    pub fn engine(&mut self, op: EngineOp, args: &[Expr], e: &Expr) -> Code {
        let ctx = self.ctx(e.span);
        if let Some((facts, field)) = self.fact(op) {
            return Code::atom(format!("{ctx}.facts<{facts}>().{field}"));
        }
        let mut all: Vec<String> = args.iter().map(|a| self.expr(a).at(2)).collect();
        let (member, name) = match op {
            EngineOp::IdFresh => (false, "rt::fresh_id"),
            EngineOp::RandomInt => (false, "rt::random_int"),
            EngineOp::RandomToken => (false, "rt::random_token"),
            EngineOp::RandomSeed => (true, "seed"),
            EngineOp::ClockAt => (true, "at"),
            EngineOp::ClockAdvance => (true, "advance"),
            EngineOp::TasksDrain => (true, "drain"),
            EngineOp::StoreConflict => (true, "conflict"),
            EngineOp::NetDuplicate => (true, "duplicate"),
            EngineOp::NetDrop => (true, "drop"),
            // Nothing is under way between two steps of a test but runs that sleep, and those lose nothing.
            EngineOp::Crash => return Code::atom("rt::unit"),
            _ => {
                self.g.unsupported(e.span, pending::name(&e.kind));
                return Code::atom(UNPRINTED);
            }
        };
        if member {
            return Code::new(format!("{ctx}.{name}({}), rt::unit", all.join(", ")), 1);
        }
        all.insert(0, ctx);
        Code::atom(format!("{name}({})", all.join(", ")))
    }
}
