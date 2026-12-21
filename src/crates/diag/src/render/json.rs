//! One JSON object a diagnostic. A key whose field is empty is left out, but
//! for `span`, `edits`, `alternatives` and `notes`, which are always there.

use super::range;
use crate::contract::{Cost, Counterexample, Evidence, Fix, Hole, Reached, Suspect};
use crate::{Alternative, Diag, Edit, JsonWriter as Json, Lesson};
use spec_lang_syntax::{SourceMap, Span};

impl Diag {
    /// One JSON object, the same facts as [`Diag::human`].
    pub fn json(&self, map: &SourceMap) -> Json {
        let text = |field: &Option<String>| field.as_ref().map(Json::str);
        Json::obj()
            .set("severity", Json::str(self.severity.as_str()))
            .set("code", Json::str(self.code))
            .set_opt("family", self.family.map(Json::str))
            .set("message", Json::str(&self.message))
            .set("span", self.span.map_or(Json::Null, |s| span(map, s)))
            .set_opt("decl", text(&self.decl))
            .set_opt("at", text(&self.at))
            .set_opt("input", text(&self.input))
            .set_opt("expected", text(&self.expected))
            .set_opt("found", text(&self.found))
            .set_opt("counterexample", self.counterexample.as_ref().map(counterexample))
            .set_opt("suspects", some(&self.suspects, suspect))
            .set("edits", edits(map, &self.edits))
            .set("alternatives", list(&self.alternatives, |a| alternative(map, a)))
            .set_opt("fixes", some(&self.fixes, |f| fix(map, f)))
            .set_opt("refused", self.refused.as_ref().map(|f| fix(map, f)))
            .set_opt("otherwise", text(&self.otherwise))
            .set_opt("evidence", self.evidence.as_ref().map(evidence))
            .set_opt("cost", self.cost.map(cost))
            .set_opt("owner", text(&self.owner))
            .set_opt("hole", self.hole.as_ref().map(hole))
            .set_opt("lesson", self.lesson.map(lesson))
            .set_opt("related", some(&self.related, Json::str))
            .set("notes", list(&self.notes, Json::str))
    }
}

fn list<'a, T>(items: &'a [T], one: impl Fn(&'a T) -> Json) -> Json {
    Json::Arr(items.iter().map(one).collect())
}

/// A list that is left out when it is empty.
fn some<'a, T>(items: &'a [T], one: impl Fn(&'a T) -> Json) -> Option<Json> {
    (!items.is_empty()).then(|| list(items, one))
}

/// Names and what they hold, as an object.
fn values(pairs: &[(String, String)]) -> Json {
    pairs.iter().fold(Json::obj(), |o, (name, value)| o.set(name, Json::str(value)))
}

fn count(n: usize) -> Json {
    Json::Int(n as i128)
}

/// `null` for a span of no file.
fn span(map: &SourceMap, s: Span) -> Json {
    let place =
        |(line, col): (u32, u32)| Json::obj().set("line", Json::Int(line.into())).set("col", Json::Int(col.into()));
    range(map, s).map_or(Json::Null, |(path, start, end)| {
        Json::obj().set("file", Json::str(path)).set("start", place(start)).set("end", place(end))
    })
}

fn edits(map: &SourceMap, edits: &[Edit]) -> Json {
    list(edits, |e| Json::obj().set("at", span(map, e.span)).set("text", Json::str(&e.text)))
}

fn alternative(map: &SourceMap, a: &Alternative) -> Json {
    Json::obj().set("does", Json::str(&a.does)).set("edits", edits(map, &a.edits))
}

fn fix(map: &SourceMap, f: &Fix) -> Json {
    let checked = Json::obj()
        .set("green", Json::Int(f.checked.green.into()))
        .set("red", Json::Int(f.checked.red.into()))
        .set("breaks", list(&f.checked.breaks, Json::str));
    Json::obj()
        .set("does", Json::str(&f.does))
        .set("edits", edits(map, &f.edits))
        .set("effect", Json::str(f.effect.as_str()))
        .set("checked", checked)
}

fn counterexample(c: &Counterexample) -> Json {
    let reached = match &c.start.reached {
        Reached::By(calls) => list(calls, Json::str),
        missing => Json::str(missing.to_string()),
    };
    Json::obj()
        .set_opt("replay", c.replay.as_ref().map(Json::str))
        .set("shrunk", Json::Arr(vec![count(c.shrunk.0), count(c.shrunk.1)]))
        .set("start", Json::obj().set("world", values(&c.start.world)).set("reached", reached))
        .set("trace", list(&c.trace, Json::str))
        .set("brokeAt", count(c.broke_at))
        .set("changed", list(&c.changed, Json::str))
        .set("with", values(&c.with))
        .set("test", Json::str(&c.test))
}

fn suspect(s: &Suspect) -> Json {
    Json::obj().set("kind", Json::str(s.kind.as_str())).set("decl", Json::str(&s.decl))
}

fn evidence(e: &Evidence) -> Json {
    Json::obj()
        .set("before", Json::str(&e.before))
        .set("after", Json::str(&e.after))
        .set("trusts", list(&e.trusts, Json::str))
}

fn cost(c: Cost) -> Json {
    Json::obj()
        .set("ran", Json::Int(c.ran.into()))
        .set("cached", Json::Int(c.cached.into()))
        .set("steps", Json::Int(c.steps.into()))
        .set("dropped", Json::Int(c.dropped.into()))
}

fn hole(h: &Hole) -> Json {
    Json::obj().set("name", Json::str(&h.name)).set("live", values(&h.live))
}

fn lesson(l: Lesson) -> Json {
    Json::obj().set("card", Json::str(l.card)).set("form", Json::str(l.form))
}
