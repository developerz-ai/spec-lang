//! A reply for a model, which reads all of it: what is wrong first, each thing once, and with it the call that mends it.
//! What it can do without is left out, and what is long comes in pages ([`Kept::page`]).

use crate::kept::Kept;
use crate::lay::{block, lay};
use spec_lang_verbs::edit::Request;
use spec_lang_verbs::{Overlay, Project, Reply, fix};
use spec_lang_wire::{Json, Object, shown};

/// The members of a result that the first line says.
const IN_THE_HEAD: &[&str] = &[
    "stage", "verdict", "says", "settings", "counts", "cost", "checks", "red", "written", "session", "why", "digest",
    "cache", "decls", "changed",
];

/// What the texts of a reply are about.
pub(crate) struct About<'a> {
    pub(crate) project: &'a Project,
    /// The edits it was asked with, and those that the next call begins with.
    pub(crate) seen: &'a Overlay,
    pub(crate) unwritten: &'a Overlay,
    pub(crate) kept: &'a mut Kept,
}

/// Errors with one cause, or that one word mends alike.
struct Group<'a> {
    first: &'a Json,
    others: Vec<&'a Json>,
}

impl About<'_> {
    pub(crate) fn say(mut self, reply: Reply) -> String {
        let verb = reply.verb;
        let whole = reply.json();
        let result = whole.get("result").and_then(Json::as_obj).cloned().unwrap_or_default();
        let found = whole.get("diagnostics").and_then(Json::as_arr).unwrap_or_default();
        let (warnings, errors): (Vec<&Json>, Vec<&Json>) = found.iter().partition(|d| text(d, "severity") == "warning");
        let mut out = head(verb, &result, errors.len(), warnings.len());
        if verb == "edit" && self.seen != self.unwritten {
            out.push_str("a fix below brings this edit with it\n");
        }
        let (errors, warnings) = (grouped(&errors), grouped(&warnings));
        for group in &errors {
            out.push('\n');
            self.error(group, &mut out);
        }
        for (i, group) in warnings.iter().enumerate() {
            out.push_str(if i == 0 { "\n" } else { "" });
            self.warning(group, &mut out);
        }
        if errors.len() + warnings.len() > 1
            && let Some(all) = self.fix(errors.iter().chain(&warnings).flat_map(Group::edits))
        {
            out.push_str(&format!("\nall of these edits at once: {all}\n"));
        }
        for declared in result.get("decls").and_then(Json::as_arr).unwrap_or_default() {
            let own = text(declared, "decl").rsplit_once('.').map_or("", |(module, _)| module);
            out.push_str(&declaration(declared, own));
        }
        for changed in
            result.get("changed").and_then(Json::as_arr).unwrap_or_default().iter().filter(|_| verb == "edit")
        {
            out.push_str(&format!("\n{} is now {}\n", text(changed, "decl"), text(changed, "handle")));
            block(&mut out, text(changed, "text"), 0);
        }
        let is_said = |key: &str| {
            IN_THE_HEAD.contains(&key) && !(verb == "view" && key == "checks" || verb == "diff" && key == "changed")
        };
        if result.get("looked").is_some() {
            self.filled(&result, &mut out);
            return self.kept.page(out);
        }
        for (key, value) in result.iter().filter(|(key, _)| !is_said(key)) {
            match value.as_arr().filter(|_| key == "offers") {
                Some(offers) => self.offers(offers, &mut out),
                None => lay(&mut out, key, value, 0),
            }
        }
        self.kept.page(out)
    }

    /// What `laws` offers: the words, the law, what speaks for it, and an answer as one short call.
    fn offers(&mut self, offers: &[Json], out: &mut String) {
        for (i, offer) in offers.iter().enumerate() {
            out.push_str(&format!("\n{}. {}\n", i + 1, text(offer, "says")));
            block(out, text(offer, "text"), 2);
            for (key, value) in offer.as_obj().into_iter().flat_map(Object::iter) {
                match key {
                    "says" | "text" => {}
                    "yes" | "no" => {
                        if let Some(request) = value.as_obj().and_then(|members| Request::read(members).ok()) {
                            out.push_str(&format!("  {key}: edit {{\"fix\":\"{}\"}}\n", self.kept.offer(request)));
                        }
                    }
                    _ => lay(out, key, value, 1),
                }
            }
        }
        out.push('\n');
    }

    /// The call that makes `edits`, when there are some.
    fn fix<'j>(&mut self, edits: impl IntoIterator<Item = &'j Json>) -> Option<String> {
        let request = fix::request(self.project, (self.seen, self.unwritten), edits)?;
        Some(format!("edit {{\"fix\":\"{}\"}}", self.kept.offer(request)))
    }

    /// `edits` in words, behind the call that makes them.
    fn offer(&mut self, word: &str, does: &str, edits: &[&Json], out: &mut String) {
        if let Some(call) = self.fix(edits.iter().copied()) {
            out.push_str(&format!("  {word}: {call}  {does}\n"));
        }
    }

    /// The bodies for a hole, each with the call that writes it, and where they differ the row for each answer.
    fn filled(&mut self, result: &Object, out: &mut String) {
        let hole = result.get("hole").unwrap_or(&Json::Null);
        out.push_str(&format!("{}: {} in {}\n", text(hole, "hole"), text(hole, "type"), text(hole, "decl")));
        let all = |key: &str| result.get(key).and_then(Json::as_arr).unwrap_or_default();
        for (i, body) in all("bodies").iter().enumerate() {
            out.push_str(&format!("{}. {}\n  {}\n", i + 1, text(body, "body"), text(body, "passed")));
            self.request(body.get("edit"), "", out);
        }
        for question in all("questions") {
            out.push_str(&format!("\nwhat is meant? {}\n", text(question, "decl")));
            for line in list(question, "lines") {
                out.push_str(&format!("  {} {}\n", text(line, "word"), text(line, "text")));
            }
            for choice in list(question, "choices") {
                let of: Vec<String> = list(choice, "bodies").iter().map(Json::to_string).collect();
                out.push_str(&format!("  {}: that is {}\n", text(choice, "then"), of.join(", ")));
                self.request(choice.get("check"), "  to say so: ", out);
            }
        }
        for (key, word) in [("nearest", "nearest"), ("names", "in scope"), ("looked", "looked at")] {
            let value = if key == "names" { hole.get(key) } else { result.get(key) };
            value.filter(|_| key != "names" || all("bodies").is_empty()).into_iter().for_each(|v| lay(out, word, v, 0));
        }
    }

    /// The call that carries out a request of a reply.
    fn request(&mut self, request: Option<&Json>, word: &str, out: &mut String) {
        if let Some(request) = request.and_then(Json::as_obj).and_then(|r| Request::read(r).ok()) {
            out.push_str(&format!("  {word}edit {{\"fix\":\"{}\"}}\n", self.kept.offer(request)));
        }
    }

    fn error(&mut self, group: &Group<'_>, out: &mut String) {
        let d = group.first;
        out.push_str(&format!("{} {}: {}\n", text(d, "code"), self.place(d), text(d, "message")));
        let message = text(d, "message");
        match (text(d, "expected"), text(d, "found")) {
            ("", "") => {}
            (expected, found) if message.contains(expected) && message.contains(found) => {}
            (expected, found) if expected.contains('\n') || found.contains('\n') => {
                lay(out, "expected", &expected.into(), 1);
                lay(out, "found", &found.into(), 1);
            }
            (expected, found) => out.push_str(&format!("  expected {expected}, found {found}\n")),
        }
        for (key, word) in [("input", "with"), ("saw", "saw"), ("hole", "hole"), ("steps", "step by step")] {
            d.get(key).into_iter().for_each(|value| lay(out, word, value, 1));
        }
        if let Some(broken) = d.get("counterexample") {
            counterexample(broken, out);
        }
        for note in list(d, "notes").iter().filter_map(Json::as_str) {
            block(out, note, 1);
        }
        let also: Vec<String> = group.others.iter().map(|d| self.place(d)).collect();
        let related = list(d, "related").iter().filter_map(Json::as_str).map(str::to_string);
        let also: Vec<String> = also.into_iter().chain(related).collect();
        lay(out, "also", &Json::from(&also), 1);
        let edits: Vec<&Json> = group.edits().collect();
        let does = self.words(&edits);
        self.offer("fix", &does, &edits, out);
        for option in list(d, "alternatives") {
            let edits: Vec<&Json> = list(option, "edits").iter().collect();
            match edits.is_empty() {
                true => out.push_str(&format!("  or: {}\n", text(option, "does"))),
                false => self.offer("either", text(option, "does"), &edits, out),
            }
        }
        for found in list(d, "fixes") {
            let edits: Vec<&Json> = list(found, "edits").iter().collect();
            self.offer("fix", &tried(found), &edits, out);
        }
        if let Some(refused) = d.get("refused") {
            out.push_str(&format!("  not: {}, which asks for less\n", text(refused, "does")));
        }
        d.get("whole").into_iter().for_each(|whole| lay(out, "whole", whole, 1));
        // Where an edit says what is right here, a program about something else does not.
        if edits.is_empty()
            && list(d, "fixes").is_empty()
            && let Some(form) = d.get("lesson").and_then(|l| l.get("form"))
        {
            lay(out, "as in", form, 1);
        }
    }

    fn warning(&mut self, group: &Group<'_>, out: &mut String) {
        let d = group.first;
        let places: Vec<String> =
            std::iter::once(d).chain(group.others.iter().copied()).map(|d| self.place(d)).collect();
        out.push_str(&format!("{} {}: {}\n", text(d, "code"), places.join("; "), text(d, "message")));
        list(d, "notes").iter().filter_map(Json::as_str).for_each(|note| block(out, note, 1));
        let edits: Vec<&Json> = group.edits().collect();
        let does = self.words(&edits);
        self.offer("fix", &does, &edits, out);
    }

    /// `shop.pay guard[1], shop.slg:12`.
    fn place(&self, d: &Json) -> String {
        let decl = [text(d, "decl"), text(d, "at")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ");
        let at = d.get("span").and_then(|span| {
            let file = self.project.path_of(text(span, "file"));
            let file = file.map_or_else(|| text(span, "file").to_string(), shown);
            Some(format!("{file}:{}", span.get("start")?.get("line")?))
        });
        [Some(decl).filter(|d| !d.is_empty()), at].into_iter().flatten().collect::<Vec<_>>().join(", ")
    }

    fn words(&self, edits: &[&Json]) -> String {
        let mut said: Vec<String> = Vec::new();
        for edit in edits.iter().filter_map(|edit| fix::says(self.project, self.seen, edit)) {
            if !said.contains(&edit) {
                said.push(edit);
            }
        }
        said.join("; ")
    }
}

impl<'a> Group<'a> {
    /// The edits that are certain. One that leaves something to write, `@why("...")`, is none.
    fn edits(&self) -> impl Iterator<Item = &'a Json> {
        let all = std::iter::once(self.first).chain(self.others.iter().copied()).flat_map(|d| list(d, "edits"));
        all.filter(|edit| !text(edit, "text").contains("\"...\""))
    }
}

/// Errors of one text and code are said once. What a check found is always its own.
fn grouped<'a>(all: &[&'a Json]) -> Vec<Group<'a>> {
    let mut out: Vec<Group<'a>> = Vec::new();
    for d in all {
        let same = |g: &&mut Group<'_>| {
            let alike = |key| text(g.first, key) == text(d, key);
            text(d, "severity") != "failure" && ["code", "message", "found"].into_iter().all(alike)
        };
        match out.iter_mut().find(same) {
            Some(group) => group.others.push(d),
            None => out.push(Group { first: d, others: Vec::new() }),
        }
    }
    out
}

/// What came of it, in a line or two.
fn head(verb: &str, result: &Object, errors: usize, warnings: usize) -> String {
    let number =
        |of: &str, key: &str| result.get(of).and_then(|of| of.get(key)).and_then(Json::as_int).filter(|n| *n > 0);
    let counts = |of: &str| {
        let words = ["passed", "failed", "blocked"].map(|word| Some(format!("{} {word}", number(of, word)?)));
        let words: Vec<String> = words.into_iter().flatten().collect();
        if words.is_empty() { "no check".into() } else { words.join(", ") }
    };
    let mut parts = Vec::new();
    if verb == "edit" {
        let is_written = result.get("written").and_then(Json::as_bool) == Some(true);
        parts.push(if is_written { "written".to_string() } else { "not written".to_string() });
    }
    if let Some(verdict) = result.get("verdict").and_then(Json::as_str) {
        // Of a change the sentence, for it says what is left to look at.
        let says = result.get("says").and_then(Json::as_str).unwrap_or(verdict);
        parts.extend([says.to_string(), counts("counts")]);
    }
    match result.get("stage").and_then(Json::as_str) {
        Some(stage @ ("parse" | "check")) => {
            let what = if stage == "parse" { "the text is not in the grammar" } else { "the program does not check" };
            parts.push(format!("{what}, so nothing ran: {errors} {}", if errors == 1 { "error" } else { "errors" }));
        }
        Some(_) => {
            parts.push(counts("counts"));
            if let Some(n) = number("counts", "notRun") {
                parts.push(format!("{n} not run, for it ended at the first that failed"));
            }
        }
        None if verb == "edit" && result.get("checks").is_some() => {
            parts.push(format!("of the checks that read what changed: {}", counts("checks")));
            let others = result.get("checks").and_then(|c| c.get("others")).and_then(|o| o.get("unknown"));
            if let Some(n) = others.and_then(Json::as_int).filter(|n| *n > 0) {
                let others = if n == 1 { "1 other was".to_string() } else { format!("{n} others were") };
                parts.push(format!("{others} never run: test {{}}"));
            }
        }
        None => {}
    }
    parts.extend(result.get("why").and_then(Json::as_str).map(str::to_string));
    if warnings > 0 {
        parts.push(format!("{warnings} {}", if warnings == 1 { "warning" } else { "warnings" }));
    }
    let mut out = if parts.is_empty() { String::new() } else { format!("{}\n", parts.join("; ")) };
    if let Some(session) = result.get("session") {
        let waits = session.get("edits").and_then(Json::as_int).unwrap_or(0);
        let name = text(session, "name");
        if waits > 0 {
            out.push_str(&format!(
                "session {name}: {waits} not on disk yet: edit {{\"session\":\"{name}\",\"write\":true}}\n"
            ));
        }
        if session.get("rebased").is_some() {
            out.push_str("somebody else wrote these files, and the edits are made again on what they wrote\n");
        }
    }
    out
}

/// `rule pay(id: Id[Order]) -> Money[EUR]`, of the module that `own` calls.
fn declaration(d: &Json, own: &str) -> String {
    let is_pub = if d.get("pub").and_then(Json::as_bool) == Some(true) { "pub " } else { "" };
    let why = match text(d, "why") {
        "" => String::new(),
        why => format!("  // {why}"),
    };
    format!("{own}: {is_pub}{} {}{why}\n", text(d, "kind"), text(d, "form"))
}

/// What breaks a law: where it starts, what is called, and what that changes.
fn counterexample(broken: &Json, out: &mut String) {
    let start = broken.get("start");
    start.and_then(|s| s.get("world")).into_iter().for_each(|world| lay(out, "from", world, 1));
    match start.and_then(|s| s.get("reached")) {
        Some(Json::Null) | None => {}
        Some(reached) => lay(out, "reached by", reached, 1),
    }
    for (key, word) in [("with", "with"), ("trace", "then"), ("changed", "changes"), ("test", "as a test")] {
        broken.get(key).into_iter().for_each(|value| lay(out, word, value, 1));
    }
    broken.get("noTest").and_then(Json::as_str).into_iter().for_each(|why| block(out, why, 1));
}

/// What a fix does, and what the checks say with it.
fn tried(found: &Json) -> String {
    let count = |key: &str| found.get("checked").and_then(|c| c.get(key)).and_then(Json::as_int).unwrap_or(0);
    let breaks = found.get("checked").map(|c| list(c, "breaks")).unwrap_or_default();
    let breaks: Vec<&str> = breaks.iter().filter_map(Json::as_str).collect();
    let breaks = if breaks.is_empty() { String::new() } else { format!(", and breaks {}", breaks.join(", ")) };
    let effect = match text(found, "effect") {
        effect @ ("weakens" | "strengthens") => format!("; it {effect} what is promised"),
        _ => String::new(),
    };
    format!("{}: {} checks green{breaks}{effect}", text(found, "does"), count("green"))
}

fn text<'a>(json: &'a Json, key: &str) -> &'a str {
    json.get(key).and_then(Json::as_str).unwrap_or_default()
}

fn list<'a>(json: &'a Json, key: &str) -> &'a [Json] {
    json.get(key).and_then(Json::as_arr).unwrap_or_default()
}
