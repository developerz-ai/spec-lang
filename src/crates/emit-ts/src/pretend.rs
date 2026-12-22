//! `test/pretend.ts`: what the checks run for each effect handler, from its library's `pretend.slg`: a class whose
//! state the world saves and puts back with its own.

use crate::code::Code;
use crate::file::Printed;
use crate::machine::handler_type;
use crate::names::{camel, pascal, string_literal};
use crate::out::Out;
use crate::plan::Plan;
use spec_lang_diag::Diag;
use spec_lang_emit::names::Unique;
use spec_lang_ir::HandlerId;
use spec_lang_lir::node::ExprKind;
use spec_lang_lir::program::{Handler, HandlerOp, Param, PretendArm};
use spec_lang_lir::walk;

pub fn pretend_file(plan: &Plan<'_>) -> Result<Printed, Vec<Diag>> {
    let about = ": the effect handlers the checks run, from each library's pretend.slg.";
    let mut out = Out::new(plan, "test/pretend.ts", about, None);
    let mut made = Vec::new();
    for (id, h) in (0..).map(HandlerId).zip(&plan.lir.handlers) {
        let class = format!("{}Pretend", pascal(&h.name));
        out.pretend_class(id, h, &class);
        made.push(format!("{}: new {class}()", plan.handler(id)));
    }
    let handlers = out.machine_type("Handlers");
    out.file.blank();
    out.file.line("/** Fresh handlers: each check starts with none of their state. */");
    out.file.line(format!("export function pretend(): {handlers} {{\nreturn {{ {} }};\n}}", made.join(", ")));
    out.finish()
}

/// What a pretend keeps between calls: the state's parameter, and its private field.
struct Kept<'l> {
    param: &'l Param,
    field: String,
}

impl Out<'_, '_> {
    fn pretend_class(&mut self, id: HandlerId, h: &Handler, class: &str) {
        let interface = handler_type(&h.name);
        self.file.type_only("src/machine.ts", &interface);
        self.file.blank();
        self.file.line(format!("/** `{}` of library `{}` in the checks. */", h.name, h.library));
        self.file.line(format!("class {class} implements {interface} {{"));
        let mut taken = Unique::new("");
        let pretend = self.plan.lir.pretend_of(h);
        let state = pretend.into_iter().flat_map(|p| &p.state);
        let kept: Vec<Kept<'_>> =
            state.map(|param| Kept { param, field: format!("#{}", taken.take(&camel(&param.name))) }).collect();
        for k in &kept {
            let ty = self.type_text(&k.param.ty);
            let first = k.param.default.as_ref().map(|d| Code::new(self, false).expr(d).s);
            self.file.line(format!("{}: {ty} = {};", k.field, first.unwrap_or_else(|| "undefined".into())));
        }
        for (i, op) in h.ops.iter().enumerate() {
            let arm = pretend.and_then(|p| p.arms.get(i)).and_then(Option::as_ref);
            self.file.blank();
            self.operation(self.plan.op(id, i), h, op, arm, &kept);
        }
        let fields: Vec<String> = kept.iter().map(|k| format!("this.{}", k.field)).collect();
        let fields = fields.join(", ");
        self.file.line(format!("\nsave(): unknown {{\nreturn [{fields}];\n}}\n"));
        if kept.is_empty() {
            self.file.line("restore(): void {}\n}");
        } else {
            let types: Vec<String> = kept.iter().map(|k| self.type_text(&k.param.ty)).collect();
            self.file.line(format!(
                "restore(saved: unknown): void {{\n[{fields}] = saved as [{}];\n}}\n}}",
                types.join(", ")
            ));
        }
    }

    /// One operation: its arm runs with the state and the arguments as locals; the state's as they end are the state.
    fn operation(&mut self, name: &str, h: &Handler, op: &HandlerOp, arm: Option<&PretendArm>, kept: &[Kept<'_>]) {
        let result = self.type_text(&op.result);
        let mut code = Code::new(self, false);
        let mut params = Vec::new();
        for (i, p) in op.params.iter().flatten().enumerate() {
            let read = arm.and_then(|a| Some((a, &a.params.get(i)?.0)));
            let bound = match read {
                Some((a, n)) if walk::mentions(&a.body, n) => code.bind(n),
                Some((_, n)) => code.bind_unused(n),
                None => code.bind_unused(&p.name),
            };
            params.push(format!("{bound}: {}", code.out.type_text(&p.ty)));
        }
        match arm {
            Some(arm) => code.arm(arm, kept),
            None => {
                let why = format!("`{}.{}` has no pretend in library `{}`", h.name, op.name, h.library);
                let stop = code.out.rt("stop");
                code.line(format!("{stop}(\"E-UNSUPPORTED\", {});", string_literal(&why)));
            }
        }
        let body = code.finish().0.join("\n");
        self.file.line(format!("{name}({}): {result} {{\n{body}\n}}", params.join(", ")));
    }
}

impl Code<'_, '_, '_> {
    fn arm(&mut self, arm: &PretendArm, kept: &[Kept<'_>]) {
        let found = walk::locals(&arm.body);
        let mut changed = Vec::new();
        for k in kept {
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
