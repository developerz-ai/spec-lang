//! `src/machine.ts`: the world of the program, every state and what each effect handler keeps, with its value at one
//! moment, how to save it and how to put it back.

use crate::code::Code;
use crate::decl::labels;
use crate::file::Printed;
use crate::names::{camel, pascal, string_literal};
use crate::out::Out;
use crate::plan::Plan;
use spec_lang_diag::Diag;
use spec_lang_ir::{HandlerId, StateId};
use spec_lang_lir::LTy;
use spec_lang_lir::program::{State, StateRole};

/// The TypeScript interface of a handler: `out` gives `OutHandler`.
pub fn handler_type(name: &str) -> String {
    format!("{}Handler", pascal(name))
}

pub fn machine_file(plan: &Plan<'_>) -> Result<Printed, Vec<Diag>> {
    let mut out = Out::new(plan, "src/machine.ts", ": the world of the program, every state and effect handler.", None);
    if plan.lir.has_labels() {
        let hide = out.rt("hideValues");
        out.file.line(format!("{hide}();"));
    }
    out.handlers();
    out.world_value();
    out.world_class();
    out.finish()
}

impl Out<'_, '_> {
    /// One interface for each handler, and the set a world holds.
    fn handlers(&mut self) {
        let plan = self.plan;
        let base = self.rt_type("Handler");
        for (id, h) in (0..).map(HandlerId).zip(&plan.lir.handlers) {
            let ty = handler_type(&h.name);
            self.file.blank();
            self.file.line(format!("/** The `{}` effects of library `{}`. */", h.name, h.library));
            if h.ops.is_empty() {
                self.file.line(format!("export type {ty} = {base};"));
                continue;
            }
            self.file.line(format!("export interface {ty} extends {base} {{"));
            for (i, o) in h.ops.iter().enumerate() {
                let param = |p: &spec_lang_lir::Param| format!("{}: {}", camel(&p.name), self.type_text(&p.ty));
                let params: Vec<String> = o.params.iter().flatten().map(param).collect();
                let result = self.type_text(&o.result);
                self.file.line(format!("{}({}): {result};", plan.op(id, i), params.join(", ")));
            }
            self.file.line("}");
        }
        self.file.blank();
        self.file.line(format!("export interface Handlers {{\nreadonly [name: string]: {base};"));
        for (id, h) in (0..).map(HandlerId).zip(&plan.lir.handlers) {
            self.file.line(format!("readonly {}: {};", plan.handler(id), handler_type(&h.name)));
        }
        self.file.line("}");
    }

    /// The world's value at one moment, its type, and each state as data.
    fn world_value(&mut self) {
        let plan = self.plan;
        // What waits is no part of the world a program sees.
        let states = (0..).map(StateId).zip(&plan.lir.states).filter(|(_, s)| s.role != StateRole::Kernel);
        let states: Vec<(StateId, &State)> = states.collect();
        self.file.blank();
        self.file.line("/** Every state at one moment. */");
        if states.is_empty() {
            self.file.line("export type WorldValue = Readonly<Record<string, never>>;");
        } else {
            self.file.line("export interface WorldValue {");
            for (id, s) in &states {
                let ty = self.type_text(&s.ty);
                self.file.line(format!("readonly {}: {ty};", plan.state(*id)));
            }
            self.file.line("}");
        }

        let mut infos = Vec::new();
        for (id, s) in &states {
            let (property, ty) = (plan.state(*id), self.type_text(&s.ty));
            infos.push(format!(
                "{{ name: {}, prop: {}, type: {}{}{}, set: (w, v) => {{ w.{property} = v as {ty}; }} }}",
                string_literal(&s.info.qualified),
                string_literal(property),
                self.declared_value(&s.check),
                labels(&s.info.labels),
                if let StateRole::Ledger(_) = s.role { ", ledger: true" } else { "" },
            ));
        }
        let (info, lazy, world_type) = (self.rt_type("StateInfo"), self.rt("lazy"), self.rt("WorldType"));
        self.file.blank();
        self.file.line("/** Read on first use: a module that shows a world and this file import each other. */");
        self.file
            .line(format!("export const states = {lazy}((): readonly {info}<World>[] => [{}]);", infos.join(", ")));
        self.file.blank();
        self.file.line(format!("export const worldType = new {world_type}<WorldValue>(states);"));
    }

    /// The live world.
    fn world_class(&mut self) {
        let plan = self.plan;
        let states: Vec<(&str, &State)> = (0..).map(StateId).map(|id| plan.state(id)).zip(&plan.lir.states).collect();
        let handlers: Vec<&str> =
            (0..).map(HandlerId).zip(&plan.lir.handlers).map(|(id, _)| plan.handler(id)).collect();
        let machine = self.rt_type("Machine");
        self.file.blank();
        self.file.line("/** The world a rule changes: every state, and what each effect handler keeps. */");
        self.file.line(format!("export class World implements {machine} {{"));
        for (name, s) in &states {
            let ty = self.type_text(&s.ty);
            self.file.line(format!("{name}: {ty};"));
        }
        if plan.lir.kernel.is_some() {
            let engine = self.rt_type("Engine");
            self.file.line("/** Whoever runs the program: calls it from outside, and performs what waits. */");
            self.file.line(format!("engine!: {engine}<World>;"));
        }
        self.file.blank();
        self.file.line("/** Every state at its initial value, each checked against its type. */");
        self.file.line("constructor(readonly fx: Handlers) {");
        for (name, s) in &states {
            let value = self.initial(s);
            self.file.line(format!("this.{name} = {value};"));
        }
        for (name, s) in states.iter().filter(|(_, s)| !plan.facts.check_is_trivial(&s.check)) {
            let ty = self.declared_value(&s.check);
            let what = string_literal(&format!("the initial value of {}", s.info.qualified));
            let check = self.rt("check");
            self.file.line(format!("{check}({ty}, this.{name}, {what});"));
        }
        self.file.line("}\n");

        let each = |f: &dyn Fn(&str) -> String, names: &[&str]| names.iter().map(|n| f(n)).collect::<Vec<_>>();
        let of_kernel = |kernel: bool| {
            let mine = states.iter().filter(|(_, s)| (s.role == StateRole::Kernel) == kernel);
            mine.map(|(n, _)| *n).collect::<Vec<&str>>()
        };
        let [names, waiting] = [of_kernel(false), of_kernel(true)];
        let values = |names: &[&str]| each(&|n| format!("{n}: this.{n}"), names).join(", ");
        let saved = each(&|h| format!("this.fx.{h}.save()"), &handlers).join(", ");
        self.file.line(format!("value(): WorldValue {{\nreturn {{ {} }};\n}}\n", values(&names)));
        let kernel = if waiting.is_empty() { String::new() } else { format!("kernel: {{ {} }}, ", values(&waiting)) };
        self.file.line(format!("save(): unknown {{\nreturn {{ world: this.value(), {kernel}fx: [{saved}] }};\n}}\n"));
        let parts = [("world", names.is_empty()), ("kernel", waiting.is_empty()), ("fx", handlers.is_empty())];
        let held: Vec<&str> = parts.iter().filter(|h| !h.1).map(|h| h.0).collect();
        if held.is_empty() {
            self.file.line("restore(): void {}\n}");
            return;
        }
        self.file.line("restore(saved: unknown): void {");
        let kernel = if waiting.is_empty() {
            String::new()
        } else {
            let of: Vec<String> = waiting.iter().map(|n| string_literal(n)).collect();
            format!("kernel: Pick<World, {}>; ", of.join(" | "))
        };
        self.file.line(format!(
            "const {{ {} }} = saved as {{ world: WorldValue; {kernel}fx: unknown[] }};",
            held.join(", ")
        ));
        self.file.line(each(&|n| format!("this.{n} = world.{n};"), &names).join("\n"));
        self.file.line(each(&|n| format!("this.{n} = kernel.{n};"), &waiting).join("\n"));
        let put_back = |(i, h): (usize, &&str)| format!("this.fx.{h}.restore(fx[{i}]);");
        self.file.line(handlers.iter().enumerate().map(put_back).collect::<Vec<_>>().join("\n"));
        self.file.line("}\n}");
    }

    /// The value a state starts with: what is written, or its type's empty one.
    fn initial(&mut self, s: &State) -> String {
        if let Some(e) = &s.init {
            return Code::new(self, false).expr(e).s;
        }
        match &s.ty {
            LTy::Map(k, v) => {
                let (key, value) = (self.type_text(k), self.type_text(v));
                let of = self.type_value(k);
                format!("{}<{key}, {value}>({of})", self.rt("OrdMap.empty"))
            }
            LTy::Set(x) => {
                let of = self.type_value(x);
                format!("{}({of})", self.rt("OrdSet.empty"))
            }
            LTy::List(_) => "[]".into(),
            _ => self.rt("none"),
        }
    }
}
