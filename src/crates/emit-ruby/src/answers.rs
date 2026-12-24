//! `App::ANSWERS`: what whoever asks an app from outside is told, for a library that answers. Its errors that say more than
//! their name, and of each call the errors it can end with, the schemas of its parameters and what it gives.

use crate::code;
use crate::gen_::{Fx, Gen, R};
use spec_lang_emit::model::{Answers, AppModel};

/// `{errors: {"Taken" => {status: 409, data: [["seat", -> { .. }]], schema: ".."}}, calls: {..}, schemas: ".."}`
pub(crate) fn constant(g: &Gen<'_>, model: &AppModel, answers: &Answers) -> R<String> {
    let mut fx = Fx::outside(g);
    let mut thunk = |t: usize| Ok(format!("-> {{ {} }}", fx.dty(&model.types[t].declared)?));
    let mut errors = Vec::new();
    for e in &answers.errors {
        let mut data = Vec::new();
        for f in &e.data {
            data.push(format!("[{}, {}]", code::string(&f.name), thunk(f.ty)?));
        }
        let mut says: Vec<String> = e.status.map(|n| format!("status: {n}")).into_iter().collect();
        says.push(code::list("data: ", "[", &data, "]"));
        says.push(format!("schema: {}", code::string(&e.schema)));
        errors.push(entry(&e.name, &says));
    }
    let mut calls = Vec::new();
    for c in model.named() {
        let Some(asked) = answers.calls.get(&c.info.qualified) else { continue };
        let fails: Vec<String> = asked.fails.iter().cloned().collect();
        let params: Vec<String> = asked.params.iter().map(|p| code::string(p)).collect();
        let says = [
            format!("fails: {}", code::words(&fails)),
            code::list("params: ", "[", &params, "]"),
            format!("gives: {}", thunk(c.result)?),
            format!("result: {}", code::string(&asked.result)),
        ];
        calls.push(entry(&c.info.qualified, &says));
    }
    let all = [
        code::list("errors: ", "{", &errors, "}"),
        code::list("calls: ", "{", &calls, "}"),
        format!("schemas: {}", code::string(&answers.schemas)),
    ];
    Ok(code::list("ANSWERS = ", "{", &all, "}.freeze"))
}

fn entry(name: &str, says: &[String]) -> String {
    code::list(&format!("{} => ", code::string(name)), "{", says, "}")
}
