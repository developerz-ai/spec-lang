//! `test/pretend.ts`: what the checks run for each effect handler, from its library's `pretend.slg` or the module that
//! declares it: a class for each pretend that may answer, whose state the world saves and puts back with its own.

use crate::code::Code;
use crate::file::Printed;
use crate::machine::handler_type;
use crate::names::{camel, pascal, string_literal};
use crate::out::Out;
use crate::plan::Plan;
use spec_lang_diag::Diag;
use spec_lang_emit::names::Unique;
use spec_lang_ir::{HandlerId, PretendId};
use spec_lang_lir::node::ExprKind;
use spec_lang_lir::program::{Given, Handler, HandlerOp, Param, Pretend, PretendArm};
use spec_lang_lir::{Lir, walk};
use std::collections::BTreeSet;

pub fn pretend_file(plan: &Plan<'_>) -> Result<Printed, Vec<Diag>> {
    let about = ": the effect handlers the checks run, from each library's pretend.slg.";
    let mut out = Out::new(plan, "test/pretend.ts", about, None);
    let mut made = Vec::new();
    let named = named(plan.lir);
    for (id, h) in (0..).map(HandlerId).zip(&plan.lir.handlers) {
        for p in named.iter().filter(|p| plan.lir.pretends[p.index()].handler == id) {
            out.pretend_class(id, plan.pretend(*p), Some(&plan.lir.pretends[p.index()]), true);
        }
        // The one that answers unasked may be named as well.
        let class = match h.pretend.filter(|p| named.contains(p)) {
            Some(p) => plan.pretend(p).to_string(),
            None => {
                let class = unasked_class(&h.name);
                out.pretend_class(id, &class, plan.lir.pretend_of(h), false);
                class
            }
        };
        let world = if plan.lir.pretend_of(h).is_some_and(|p| reads_world(plan, p)) { "world" } else { "" };
        made.push(format!("{}: new {class}({world})", plan.handler(id)));
    }
    let handlers = out.machine_type("Handlers");
    let given =
        if unasked_read_world(plan) { format!("world: () => {}", out.machine_type("World")) } else { String::new() };
    out.file.blank();
    out.file.line("/** Fresh handlers: each check starts with none of their state. */");
    out.file.line(format!("export function pretend({given}): {handlers} {{\nreturn {{ {} }};\n}}", made.join(", ")));
    if !named.is_empty() {
        let world = out.machine_type("World");
        out.file.blank();
        out.file.line("/** These answer from here on, in place of those that did. */");
        out.file.line(format!(
            "export function answered(w: {world}, by: Partial<{handlers}>): void {{\nObject.assign(w.fx, by);\n}}"
        ));
    }
    out.finish()
}

/// The pretends that a test names, each once.
fn named(lir: &Lir) -> BTreeSet<PretendId> {
    let given = lir.tests.iter().flat_map(|t| &t.given).chain(lir.laws.iter().flat_map(|l| &l.given));
    given.filter_map(|g| if let Given::Install { pretend, .. } = g { Some(*pretend) } else { None }).collect()
}

/// Whether what it answers is read in the world that asks: the clock, where nothing else is a pretend's to read.
pub fn reads_world(plan: &Plan<'_>, p: &Pretend) -> bool {
    p.arms.iter().flatten().any(|arm| plan.worlds.is_read_by(&arm.body))
}

/// The same of one that answers where a test names nobody.
pub fn unasked_read_world(plan: &Plan<'_>) -> bool {
    plan.lir.handlers.iter().filter_map(|h| plan.lir.pretend_of(h)).any(|p| reads_world(plan, p))
}

/// The class of what answers for a handler where a test names nobody: `PostPretend`.
pub fn unasked_class(handler: &str) -> String {
    format!("{}Pretend", pascal(handler))
}

/// What a pretend keeps between calls: the state's parameter, and its private field.
struct Kept<'l> {
    param: &'l Param,
    field: String,
    /// Only the test reads it: it begins anew where a test starts from another.
    is_record: bool,
}

impl Out<'_, '_> {
    fn pretend_class(&mut self, id: HandlerId, class: &str, pretend: Option<&Pretend>, named: bool) {
        let h = self.plan.lir.handler(id);
        let interface = handler_type(&h.name);
        self.file.type_only("src/machine.ts", &interface);
        self.file.blank();
        let what = pretend.filter(|_| named).map(|p| format!(", as `{}` answers for it", p.name)).unwrap_or_default();
        self.file.line(format!("/** `{}` of library `{}` in the checks{what}. */", h.name, h.library));
        let export = if named { "export " } else { "" };
        self.file.line(format!("{export}class {class} implements {interface} {{"));
        let mut taken = Unique::new("");
        taken.reserve("world");
        let reads_world = pretend.is_some_and(|p| reads_world(self.plan, p));
        if reads_world {
            let world = self.machine_type("World");
            self.file.line(format!("#world: () => {world};"));
        }
        let mut field = |(param, is_record): (_, &bool)| {
            let param: &Param = param;
            Kept { param, field: format!("#{}", taken.take(&camel(&param.name))), is_record: *is_record }
        };
        let kept: Vec<Kept<'_>> =
            pretend.into_iter().flat_map(|p| p.state.iter().zip(&p.records)).map(&mut field).collect();
        let told: Vec<Kept<'_>> = pretend.into_iter().flat_map(|p| &p.config).map(|c| field((c, &false))).collect();
        match pretend.filter(|p| !p.config.is_empty()) {
            None => {
                for k in &kept {
                    let ty = self.type_text(&k.param.ty);
                    let first = k.param.default.as_ref().map(|d| Code::new(self, false).expr(d).s);
                    self.file.line(format!("{}: {ty} = {};", k.field, first.unwrap_or_else(|| "undefined".into())));
                }
                if reads_world {
                    let world = self.machine_type("World");
                    self.file.line(format!("\nconstructor(world: () => {world}) {{\nthis.#world = world;\n}}"));
                }
            }
            Some(p) => self.told(p, &told, &kept, reads_world),
        }
        for (i, op) in h.ops.iter().enumerate() {
            let arm = pretend.and_then(|p| p.arms.get(i)).and_then(Option::as_ref);
            let stops = if pretend.is_none() { self.plan.lir.unanswered(id) } else { "E-UNSUPPORTED" };
            self.file.blank();
            self.operation(self.plan.op(id, i), h, op, arm.ok_or(stops), (&told, &kept));
        }
        let fields: Vec<String> = kept.iter().map(|k| format!("this.{}", k.field)).collect();
        let fields = fields.join(", ");
        self.file.line(format!("\nsave(): unknown {{\nreturn [{fields}];\n}}\n"));
        if kept.is_empty() {
            self.file.line("restore(): void {}");
        } else {
            let types: Vec<String> = kept.iter().map(|k| self.type_text(&k.param.ty)).collect();
            self.file
                .line(format!("restore(saved: unknown): void {{\n[{fields}] = saved as [{}];\n}}", types.join(", ")));
        }
        self.copied(class, &told, &kept, reads_world);
    }

    /// What the runner of the checks has beside its operations, `check.Pretend`: what goes on where a test starts from
    /// another, and another like it for that one.
    fn copied(&mut self, class: &str, told: &[Kept<'_>], kept: &[Kept<'_>], reads_world: bool) {
        let this = |k: &Kept<'_>| format!("this.{}", k.field);
        let held: Vec<&Kept<'_>> = kept.iter().filter(|k| !k.is_record).collect();
        let all: Vec<String> = told.iter().map(this).chain(held.iter().map(|k| this(k))).collect();
        self.file.line(format!("\ntold(): readonly unknown[] {{\nreturn [{}];\n}}\n", all.join(", ")));
        let world = reads_world.then(|| format!("world: () => {}", self.machine_type("World")));
        let args: Vec<String> =
            reads_world.then(|| "world".to_string()).into_iter().chain(told.iter().map(this)).collect();
        let made = format!("new {class}({})", args.join(", "));
        let body = if held.is_empty() {
            format!("return {made};")
        } else {
            let lines: String = held.iter().map(|k| format!("other.{0} = this.{0};\n", k.field)).collect();
            format!("const other = {made};\n{lines}return other;")
        };
        self.file.line(format!("copy({}): {class} {{\n{body}\n}}\n}}", world.unwrap_or_default()));
    }

    /// The constructor of a pretend with a configuration: what it is told is checked as the arguments of a call are, and
    /// its state starts from it.
    fn told(&mut self, p: &Pretend, told: &[Kept<'_>], kept: &[Kept<'_>], reads_world: bool) {
        for k in told.iter().chain(kept) {
            let ty = self.type_text(&k.param.ty);
            self.file.line(format!("{}: {ty};", k.field));
        }
        let world = reads_world.then(|| format!("world: () => {}", self.machine_type("World")));
        let mut code = Code::new(self, false);
        if reads_world {
            code.reserve("world");
            code.line("this.#world = world;");
        }
        let (mut names, mut declared) = (Vec::new(), Vec::new());
        for x in &p.config {
            let default = x.default.as_ref().map(|d| format!(" = {}", code.default(d))).unwrap_or_default();
            let name = code.bind(&x.name);
            declared.push(format!(": {}{default}", code.out.type_text(&x.ty)));
            names.push(name);
        }
        code.check_params(&p.config, &names);
        for (k, name) in told.iter().zip(&names) {
            code.line(format!("this.{} = {name};", k.field));
        }
        for k in kept {
            let first = k.param.default.as_ref().map_or_else(|| "undefined".into(), |d| code.expr(d).s);
            code.line(format!("this.{} = {first};", k.field));
            code.bind_as(&k.param.name, &format!("this.{}", k.field), false);
        }
        let body = code.finish().0;
        let params = names.iter().zip(declared).map(|(name, rest)| format!("{name}{rest}"));
        let params: Vec<String> = world.into_iter().chain(params).collect();
        self.file.line(format!("\nconstructor({}) {{\n{}\n}}", params.join(", "), body.join("\n")));
    }

    /// One operation: its arm runs with what the pretend is told, its state and the arguments as locals; the state's as
    /// they end are the state. Without an arm it stops with that code.
    fn operation(
        &mut self,
        name: &str,
        h: &Handler,
        op: &HandlerOp,
        arm: Result<&PretendArm, &str>,
        (told, kept): (&[Kept<'_>], &[Kept<'_>]),
    ) {
        let result = self.type_text(&op.result);
        let mut code = Code::new(self, true);
        let mut params = Vec::new();
        for (i, p) in op.params.iter().flatten().enumerate() {
            let read = arm.ok().and_then(|a| Some((a, &a.params.get(i)?.0)));
            let bound = match read {
                Some((a, n)) if walk::mentions(&a.body, n) => code.bind(n),
                Some((_, n)) => code.bind_unused(n),
                None => code.bind_unused(&p.name),
            };
            params.push(format!("{bound}: {}", code.out.type_text(&p.ty)));
        }
        match arm {
            Ok(arm) => code.arm(arm, told, kept),
            Err(stops) => {
                let why = match stops {
                    "E-NAME-AMBIG" => format!("`{}.{}`: a test names the pretend that answers", h.name, op.name),
                    _ => format!("`{}.{}` has no pretend in library `{}`", h.name, op.name, h.library),
                };
                let stop = code.out.rt("stop");
                code.line(format!("{stop}({}, {});", string_literal(stops), string_literal(&why)));
            }
        }
        let world = if code.world_used { "const w = this.#world();\n" } else { "" };
        let body = code.finish().0.join("\n");
        self.file.line(format!("{name}({}): {result} {{\n{world}{body}\n}}", params.join(", ")));
    }
}

impl Code<'_, '_, '_> {
    fn arm(&mut self, arm: &PretendArm, told: &[Kept<'_>], kept: &[Kept<'_>]) {
        let found = walk::locals(&arm.body);
        let mut changed = Vec::new();
        for k in told.iter().chain(kept) {
            let name = &k.param.name;
            let written = found.written.contains(name);
            if written || found.read.contains(name) {
                let local = self.bind_var(name, written);
                self.line(format!("{} {local} = this.{};", if written { "let" } else { "const" }, k.field));
                changed.extend(written.then(|| format!("this.{} = {local};", k.field)));
            }
        }
        self.opened(&arm.body, |c, reply| {
            let mut value = reply.map_or_else(|| "null".into(), |e| c.expr(e).s);
            if !changed.is_empty() && reply.is_some_and(|e| !matches!(e.kind, ExprKind::Unit | ExprKind::Local(_))) {
                value = c.hold("reply", &value, None);
            }
            changed.into_iter().for_each(|line| c.line(line));
            c.line(format!("return {value};"));
        });
    }
}
