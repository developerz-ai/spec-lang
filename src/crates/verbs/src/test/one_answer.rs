//! What a green program's laws never saw: the other answers of somebody outside, whose pretend gives one until a test says
//! otherwise.

use super::Suite;
use spec_lang_cache::Tested;
use spec_lang_engine::display::show_as;
use spec_lang_engine::{Env, Interp};
use spec_lang_ir::one_answer::{OneAnswer, Told, one_answers};
use spec_lang_ir::{ExprKind, LabelSet, Param};
use spec_lang_wire::Object;

impl Suite {
    /// Of a run of every check that is green.
    fn one_answers(&self, tested: &Tested) -> Vec<OneAnswer> {
        if self.is_whole_and_green(tested) { one_answers(&self.loaded.program.prog) } else { Vec::new() }
    }

    /// Their data: who is asked, what it answers, and what a law's `@given` says for another answer.
    pub(super) fn always_answered(&self, tested: &Tested) -> Vec<Object> {
        let one = |x: OneAnswer| {
            Object::new().set("asked", &x.asked).set_opt("answer", self.answer(&x)).set("given", self.given(&x))
        };
        self.one_answers(tested).into_iter().map(one).collect()
    }

    /// The same as lines for a person.
    pub fn one_answer(&self, tested: &Tested) -> Vec<String> {
        let line = |x: OneAnswer| {
            let answer = self.answer(&x).map_or_else(|| "as its pretend begins".into(), |answer| format!("`{answer}`"));
            format!(
                "in the traces of the laws every `{}` is answered {answer}: a law with `@given({})` asks what happens else",
                x.asked,
                self.given(&x)
            )
        };
        self.one_answers(tested).into_iter().map(line).collect()
    }

    /// What it answers, where that is not a matter of what it is asked.
    fn answer(&self, x: &OneAnswer) -> Option<String> {
        let p = &self.loaded.program.prog;
        let pretend = p.pretend(x.pretend);
        let arm = pretend.arms.get(x.op.op as usize)?.as_ref().filter(|_| x.is_plain)?;
        let mut it = Interp::new(&self.loaded.program).ok()?;
        let config = it.machine.installed.get(&pretend.handler)?.config.clone();
        let holds = it.handlers.get(pretend.handler.index())?.clone();
        let mut env = Env::default();
        for (param, value) in pretend.config.iter().zip(config).chain(pretend.state.iter().zip(holds)) {
            env.push(param.name, value);
        }
        let v = it.eval_in(&mut env, &arm.body).ok()?;
        // No labelled value goes to an answer that is declared without a label.
        let result = p.effect_op(x.op).and_then(|op| op.result.as_ref());
        let labels = result.map_or(LabelSet::NONE, |ty| p.labels_of(&[], ty));
        Some(show_as(p, labels, &v))
    }

    /// `http.reply(status)`, `Bank(refuses: true)`: what is left to fill in has the name of its parameter.
    fn given(&self, x: &OneAnswer) -> String {
        let p = &self.loaded.program.prog;
        let pretend = p.pretend(x.pretend);
        match x.told {
            Told::Call(op) => {
                let params = p.effect_op(op).and_then(|op| op.params.as_deref()).unwrap_or_default();
                let left = params.iter().filter(|p| p.default.is_none()).map(|p| p.name.to_string());
                format!("{}({})", p.effect_name(op), left.collect::<Vec<_>>().join(", "))
            }
            Told::Config(i) => {
                let of = pretend.config.get(i).map(|c| format!("{}: {}", c.name, another(c))).unwrap_or_default();
                format!("{}({of})", pretend.info.name)
            }
        }
    }
}

/// Another value than a pretend is told by default: of a `Bool` the other one.
fn another(c: &Param) -> &'static str {
    match c.default.as_ref().map(|d| &d.kind) {
        Some(ExprKind::Bool(true)) => "false",
        Some(ExprKind::Bool(false)) => "true",
        _ => "..",
    }
}
