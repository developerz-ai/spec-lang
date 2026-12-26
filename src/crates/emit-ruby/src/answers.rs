//! What whoever asks an app is told. `App::SENTENCES`: what the program has for whoever is refused. `App::ANSWERS`, for a
//! library that answers from outside: its errors that say more than their name, and of each call the errors it can end with,
//! the schemas of its parameters and what it gives.

use crate::code;
use crate::expr::{keyword, keywords_from};
use crate::gen_::{Fx, Gen, R};
use crate::names;
use spec_lang_emit::model::{Answers, AppModel, Sentence};

/// `{"Taken" => ->(data) { Seats.taken_cause(data[0]) }}`: by the name of an error, its sentence from its data.
pub(crate) fn sentences(g: &Gen<'_>, model: &AppModel) -> String {
    let fx = Fx::outside(g);
    let one = |(name, s): (&String, &Sentence)| {
        let told = g.lir.func(s.told);
        let by_name = keywords_from(&told.params);
        let datum = |(i, name): (usize, String)| {
            let datum = format!("data[{i}]");
            if i < by_name { datum } else { keyword(&name, &datum) }
        };
        let data: Vec<String> = names::params(&told.params).into_iter().enumerate().map(datum).collect();
        let told = code::call(&fx.callee(&told.info, !data.is_empty()), &data).s;
        format!("{} => ->({}) {{ {told} }}", code::string(name), if data.is_empty() { "_data" } else { "data" })
    };
    code::list("SENTENCES = ", "{", &model.sentences.iter().map(one).collect::<Vec<_>>(), "}.freeze")
}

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
        says.extend(e.says.then(|| "says: true".to_string()));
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
