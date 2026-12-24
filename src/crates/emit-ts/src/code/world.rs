//! What a world does beside its states: who calls a rule, the steps of a task, the clock and chance. The runtime's
//! engine performs all of it (`runtime/src/runtime/{kernel,task}.ts`); a program without a kernel has no engine, and
//! its rules are plain calls.

use super::{Code, prec, thunk};
use crate::names::string_literal;
use spec_lang_emit::Text;
use spec_lang_ir::{EngineOp, HandlerId, RuleId, RuleKind};
use spec_lang_lir::node::{Expr, ExprKind};
use spec_lang_lir::pending;
use spec_lang_lir::pending::UNPRINTED;
use spec_lang_lir::program::OpKind;

/// Whose code it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Caller {
    /// A rule's, or a value's: what it calls is a part of the same commit.
    #[default]
    Rule,
    /// A task's: each call is a commit.
    Task,
    /// A test's: each call is a commit, and then happens what it causes.
    Test,
}

impl Code<'_, '_, '_> {
    /// Whether anything of the program waits or falls due.
    fn has_engine(&self) -> bool {
        self.out.plan.lir.kernel.is_some()
    }

    /// The engine as the checks have it, which a test tells what goes wrong and how time passes.
    fn test_engine(&mut self, e: &Expr) -> String {
        let w = self.world(e.span);
        self.out.file.value("test/support/world.ts", "engine");
        format!("engine({w})")
    }

    pub(super) fn call_rule(&mut self, rule: RuleId, args: &[Option<Expr>], e: &Expr) -> Text {
        let plan = self.out.plan;
        let r = plan.lir.rule(rule);
        let task = r.kind == RuleKind::Task;
        if self.caller == Caller::Test && task && self.has_engine() {
            let engine = self.test_engine(e);
            let args = self.args(args).join(", ");
            let result = self.out.type_text(&e.ty);
            let turn = string_literal(&plan.turn(rule));
            return Text::new(format!("{engine}.direct<{result}>({turn}, [{args}])"), prec::CALL);
        }
        let call = self.call(&r.info, true, args, e.span);
        if self.caller == Caller::Rule || !self.has_engine() {
            return call;
        }
        let call = thunk(&call);
        let text = match (self.caller, task) {
            (Caller::Test, _) => format!("{}.call({call})", self.test_engine(e)),
            (_, true) => format!("{}.engine.inline({call})", self.world(e.span)),
            (_, false) => format!("{}.engine.commit({call})", self.world(e.span)),
        };
        Text::new(text, prec::CALL)
    }

    /// `Step`, `Await`, `Look`, `All` and `Race`.
    pub(super) fn task_node(&mut self, e: &Expr) -> Text {
        let w = self.world(e.span);
        let mut args = Vec::new();
        let method = match &e.kind {
            ExprKind::Step { site, call } => {
                args.push(self.site(*site));
                match &call.kind {
                    ExprKind::CallRule { rule, args: given } if !self.out.plan.starts(*rule) => {
                        args.push(self.out.decl(&self.out.plan.lir.rule(*rule).info));
                        args.extend(self.args(given));
                        "step"
                    }
                    ExprKind::Effect { handler, op, args: given, .. } if self.is_asked(*handler, *op) => {
                        let of = self.out.plan.lir.handler(*handler);
                        let o = &of.ops[*op as usize];
                        args.push(string_literal(&format!("{}.{}", of.name, o.name)));
                        args.push(fails(o.fails.as_deref()));
                        args.push(format!("[{}]", self.list(given)));
                        args.push(self.apart(|c| {
                            let call = c.effect(*handler, *op as usize, given, call.span);
                            thunk(&call)
                        }));
                        "ask"
                    }
                    _ => {
                        args.push(self.apart(|c| c.thunk(call)));
                        "make"
                    }
                }
            }
            ExprKind::Await { site, task, start } => {
                args.extend([self.site(*site), self.apart(|c| c.thunk(start)), self.waits(*site, *task)]);
                "wait"
            }
            ExprKind::Look { site, value } => {
                args.push(self.site(*site));
                args.push(self.apart(|c| c.thunk(value)));
                "look"
            }
            ExprKind::All { site, branches } => {
                args.extend([self.site(*site), self.thunks(branches)]);
                "all"
            }
            ExprKind::Race { site, branches, timeout } => {
                args.extend([self.site(*site), self.thunks(branches)]);
                args.extend(timeout.as_ref().map(|t| self.expr(t).s));
                "race"
            }
            _ => return Text::atom(UNPRINTED),
        };
        let ty = match method {
            "all" | "wait" => format!("<{}>", self.out.type_text(&e.ty)),
            _ => String::new(),
        };
        Text::new(format!("{w}.engine.{method}{ty}({})", args.join(", ")), prec::CALL)
    }

    /// Whether a library makes this operation in the app that is printed.
    fn is_asked(&self, handler: HandlerId, op: u32) -> bool {
        let plan = self.out.plan;
        plan.is_app && plan.lir.handler(handler).ops.get(op as usize).is_some_and(|o| o.kind == OpKind::Task)
    }

    /// The kind of a journal's entry for a step at this site.
    fn site(&self, site: u32) -> String {
        let lir = self.out.plan.lir;
        lir.kernel.as_ref().map_or_else(String::new, |k| string_literal(super::expr::variant_name(lir, k.entry, site)))
    }

    /// `(key) => kernel.shipWaits(2n, key as string)`: what a journal has at this site until the run of that key has ended.
    fn waits(&mut self, site: u32, task: RuleId) -> String {
        let lir = self.out.plan.lir;
        let runs = lir.kernel.iter().flat_map(|k| &k.runs).find(|r| r.task == task);
        let Some(waits) = runs.and_then(|r| r.called).map(|c| lir.func(c.waits)) else { return UNPRINTED.into() };
        let key = waits.params.last().map(|p| self.out.type_text(&p.ty)).unwrap_or_default();
        format!("(key) => {}({site}n, key as {key})", self.out.decl(&waits.info))
    }

    fn thunks(&mut self, branches: &[Expr]) -> String {
        let all: Vec<String> = branches.iter().map(|b| self.apart(|c| c.thunk(b))).collect();
        format!("[{}]", all.join(", "))
    }

    /// An operation of core that no state answers.
    pub(super) fn engine_op(&mut self, op: EngineOp, args: &[Expr], e: &Expr) -> Text {
        let fact = match op {
            EngineOp::RunAttempt => Some("attempt"),
            EngineOp::RunDue => Some("due"),
            EngineOp::RunKey => Some("key"),
            _ => None,
        };
        if let Some(fact) = fact {
            return Text::new(format!("{}.engine.facts().{fact}", self.world(e.span)), prec::CALL);
        }
        let method = match op {
            EngineOp::IdFresh => "freshId",
            EngineOp::RandomInt => "randomInt",
            EngineOp::RandomToken => "randomToken",
            EngineOp::ClockAt => "at",
            EngineOp::ClockAdvance => "advance",
            EngineOp::TasksDrain => "drain",
            EngineOp::RandomSeed => "seed",
            EngineOp::StoreConflict => "conflict",
            EngineOp::NetDuplicate => "duplicate",
            EngineOp::NetDrop => "drop",
            EngineOp::Crash => "crash",
            _ => {
                self.out.unsupported(e.span, &format!("{} `{}`", pending::name(&e.kind), op.symbol()));
                return Text::atom(UNPRINTED);
            }
        };
        let engine = match op {
            EngineOp::IdFresh | EngineOp::RandomInt | EngineOp::RandomToken => {
                format!("{}.engine", self.world(e.span))
            }
            _ => self.test_engine(e),
        };
        let args = self.list(args);
        Text::new(format!("{engine}.{method}({args})"), prec::CALL)
    }

    /// A call to the outside that a fault can hit, through the engine; any other operation is a plain call.
    pub(super) fn sent(&mut self, kind: OpKind, lost: Option<&str>, call: Text, e: &Expr) -> Text {
        if kind != OpKind::Task || !self.has_engine() {
            return call;
        }
        let text = format!("{}.engine.send({}, {})", self.world(e.span), fails(lost), thunk(&call));
        Text::new(text, prec::CALL)
    }
}

/// What a call to the outside fails with when it is lost.
fn fails(name: Option<&str>) -> String {
    name.map_or_else(|| "undefined".into(), string_literal)
}
