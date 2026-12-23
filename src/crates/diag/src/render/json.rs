//! One JSON object a diagnostic. A key whose field is empty is left out, but
//! for `span`, `edits`, `alternatives` and `notes`, which are always there.

use super::range;
use crate::contract::{Cost, Counterexample, Evidence, Fix, Hole, Reached, Replay, Suspect};
use crate::{Alternative, Diag, Edit, Lesson, Saw, Was, family};
use spec_lang_syntax::{SourceMap, Span};
use spec_lang_wire::{Json, Object};

impl Diag {
    /// One JSON object, the same facts as [`Diag::human`].
    pub fn json(&self, map: &SourceMap) -> Object {
        Object::new()
            .set("severity", self.severity.as_str())
            .set("code", self.code)
            .set("family", family(self.code))
            .set("message", &self.message)
            .set("span", self.span.and_then(|s| span(map, s)))
            .set_opt("decl", self.decl.as_ref())
            .set_opt("at", self.at.as_ref())
            .set_opt("input", self.input.as_ref())
            .set_opt("expected", self.expected.as_ref())
            .set_opt("found", self.found.as_ref())
            .set_opt("saw", some(&self.saw, saw))
            .set_opt("counterexample", self.counterexample.as_ref().map(counterexample))
            .set_opt("suspects", some(&self.suspects, suspect))
            .set("edits", edits(map, &self.edits))
            .set("alternatives", list(&self.alternatives, |a| alternative(map, a)))
            .set_opt("fixes", some(&self.fixes, |f| fix(map, f)))
            .set_opt("refused", self.refused.as_ref().map(|f| fix(map, f)))
            .set_opt("whole", self.whole.as_ref())
            .set_opt("steps", self.steps.as_ref())
            .set_opt("otherwise", self.otherwise.as_ref())
            .set_opt("evidence", self.evidence.as_ref().map(evidence))
            .set_opt("cost", self.cost.map(cost))
            .set_opt("owner", self.owner.as_ref())
            .set_opt("hole", self.hole.as_ref().map(hole))
            .set_opt("lesson", self.lesson.map(lesson))
            .set_opt("related", some(&self.related, Json::from))
            .set("notes", &self.notes)
    }
}

fn list<'a, T, J: Into<Json>>(items: &'a [T], one: impl Fn(&'a T) -> J) -> Json {
    items.iter().map(one).collect()
}

/// A list that is left out when it is empty.
fn some<'a, T, J: Into<Json>>(items: &'a [T], one: impl Fn(&'a T) -> J) -> Option<Json> {
    (!items.is_empty()).then(|| list(items, one))
}

/// Names and what they hold.
fn values(pairs: &[(String, String)]) -> Object {
    pairs.iter().map(|(name, value)| (name, value)).collect()
}

/// `None` for a span of no file.
fn span(map: &SourceMap, s: Span) -> Option<Object> {
    let place = |(line, col): (u32, u32)| Object::new().set("line", line).set("col", col);
    let (path, start, end) = range(map, s)?;
    Some(Object::new().set("file", path).set("start", place(start)).set("end", place(end)))
}

fn edits(map: &SourceMap, edits: &[Edit]) -> Json {
    list(edits, |e| Object::new().set("at", span(map, e.span)).set("text", &e.text))
}

fn alternative(map: &SourceMap, a: &Alternative) -> Object {
    Object::new().set("does", &a.does).set("edits", edits(map, &a.edits))
}

fn fix(map: &SourceMap, f: &Fix) -> Object {
    let checked =
        Object::new().set("green", f.checked.green).set("red", f.checked.red).set("breaks", &f.checked.breaks);
    Object::new()
        .set("does", &f.does)
        .set("edits", edits(map, &f.edits))
        .set("effect", f.effect.as_str())
        .set("checked", checked)
}

impl Counterexample {
    pub fn json(&self) -> Object {
        counterexample(self)
    }
}

fn counterexample(c: &Counterexample) -> Object {
    let reached: Json = match &c.start.reached {
        Reached::By(calls) => calls.into(),
        missing => missing.to_string().into(),
    };
    Object::new()
        .set_opt("replay", c.replay.handle())
        .set_opt("kept", (c.replay == Replay::Hidden).then_some(false))
        .set("shrunk", vec![c.shrunk.0, c.shrunk.1])
        .set("start", Object::new().set("world", values(&c.start.world)).set("reached", reached))
        .set("trace", &c.trace)
        .set("brokeAt", c.broke_at)
        .set("changed", &c.changed)
        .set("with", values(&c.with))
        .set("test", &c.test)
}

fn saw(s: &Saw) -> Object {
    let o = Object::new().set_opt("part", s.part.as_ref());
    match s.was.cut() {
        Was::Compared { left, sign, right } => o.set("left", left).set("sign", sign).set("right", right),
        Was::Item { item, holds } => o.set("item", item).set("holds", holds),
        Was::LookedAt(value) => o.set("value", value),
        Was::Held(holds) => o.set("holds", holds),
    }
}

fn suspect(s: &Suspect) -> Object {
    Object::new().set("kind", s.kind.as_str()).set("decl", &s.decl)
}

fn evidence(e: &Evidence) -> Object {
    Object::new().set("before", &e.before).set("after", &e.after).set("trusts", &e.trusts)
}

fn cost(c: Cost) -> Object {
    let ran = Object::new().set("ran", c.ran).set("cached", c.cached).set("steps", c.steps);
    ran.set("dropped", c.dropped).set("untried", c.untried)
}

fn hole(h: &Hole) -> Object {
    Object::new().set("name", &h.name).set("live", values(&h.live))
}

fn lesson(l: Lesson) -> Object {
    Object::new().set("card", l.card).set("form", l.form)
}
