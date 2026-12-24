//! Text for people: a header, the place with its source line, then one `= `
//! line for each thing the diagnostic knows, longer ones indented below it.

use super::range;
use crate::contract::{Cost, Counterexample, Evidence, Fix, Hole, Reached, Replay};
use crate::{Diag, Edit, Saw};
use spec_lang_syntax::{SourceMap, Span};
use std::fmt;

/// The bytes of a text that an edit replaces, as far as it is said again.
const OLD: usize = 60;

impl Diag {
    /// rustc-style text: header, location with declaration path, the source
    /// line with carets, then `= ` lines for the rest but for what only a tool needs: what looking for it cost.
    pub fn human(&self, map: &SourceMap) -> String {
        let mut out = format!("{}[{}]: {}\n", self.severity.as_str(), self.code, self.message);
        if self.span.is_some() || self.decl.is_some() {
            let place = self.span.map(|s| format!(" {}", where_text(map, s))).unwrap_or_default();
            let decl = self.decl.as_ref().map(|d| format!("  in {d}")).unwrap_or_default();
            let at = self.at.as_ref().filter(|_| self.decl.is_some()).map(|a| format!(" {a}")).unwrap_or_default();
            out.push_str(&format!("  -->{place}{decl}{at}\n"));
        }
        if let Some(s) = self.span {
            out.push_str(&snippet(map, s));
        }
        out + &self.facts(map).iter().map(|fact| as_fact(fact)).collect::<String>()
    }

    /// Where it is and what it says that `before`, the same diagnostic when less was known, did not. Nothing when that
    /// is nothing.
    pub fn human_since(&self, before: &Diag, map: &SourceMap) -> String {
        let said = before.facts(map);
        let more: String = self.facts(map).iter().filter(|f| !said.contains(f)).map(|fact| as_fact(fact)).collect();
        match self.span {
            Some(s) if !more.is_empty() => format!("  --> {}\n{more}", where_text(map, s)),
            _ => more,
        }
    }

    /// Everything after the source line, one text each.
    fn facts(&self, map: &SourceMap) -> Vec<String> {
        let mut out = Vec::new();
        let named = |name: &str, field: &Option<String>| field.as_ref().map(|text| format!("{name}: {text}"));
        out.extend(named("input", &self.input));
        if let (Some(e), Some(f)) = (&self.expected, &self.found) {
            // The message of a syntax error is this already.
            out.extend(Some(format!("expected {e}, found {f}")).filter(|said| *said != self.message));
        }
        out.extend(self.saw.iter().map(Saw::line));
        out.extend(self.counterexample.as_ref().map(counterexample));
        if !self.suspects.is_empty() {
            let each: Vec<String> = self.suspects.iter().map(|s| format!("{} {}", s.kind.as_str(), s.decl)).collect();
            out.push(format!("one of these is wrong: {}", each.join(", ")));
        }
        let shown = Shown { map, span: self.span };
        out.extend(self.edits.iter().map(|e| format!("edit: {}", shown.edit(e))));
        out.extend(self.alternatives.iter().map(|a| match a.edits.is_empty() {
            true => format!("option: {}", a.does),
            false => format!("option: {}: {}", a.does, shown.edits(&a.edits)),
        }));
        out.extend(self.fixes.iter().map(|f| format!("fix: {}", shown.fix(f))));
        out.extend(self.refused.iter().map(|f| format!("not: {}", shown.fix(f))));
        out.extend(self.whole.iter().map(|text| format!("with the first fix:\n{}", indent(text))));
        out.extend(self.steps.iter().map(|run| format!("the run:\n{}", indent(run))));
        out.extend(named("otherwise", &self.otherwise));
        out.extend(self.evidence.as_ref().map(evidence));
        out.extend(named("who decides", &self.owner));
        out.extend(self.hole.as_ref().map(hole));
        out.extend(self.lesson.map(|l| format!("card: {}\n{}", l.card, indent(l.form))));
        if !self.related.is_empty() {
            out.push(format!("the same cause: {}", self.related.join(", ")));
        }
        out.extend(self.cost.filter(|_| self.fixes.is_empty()).and_then(searched));
        out.extend(self.notes.iter().cloned());
        out
    }
}

fn as_fact(text: &str) -> String {
    let lead = |i: usize| if i == 0 { "   = " } else { "     " };
    text.lines().enumerate().map(|(i, line)| format!("{}{line}\n", lead(i))).collect()
}

fn where_text(map: &SourceMap, span: Span) -> String {
    match range(map, span) {
        Some((path, (l1, c1), (l2, c2))) => format!("{path}:{l1}:{c1}-{l2}:{c2}"),
        None => "<no source>".to_string(),
    }
}

/// Edits as somebody reads them who has the source line of the diagnostic before them.
struct Shown<'a> {
    map: &'a SourceMap,
    /// What the diagnostic is about.
    span: Option<Span>,
}

impl Shown<'_> {
    fn edit(&self, e: &Edit) -> String {
        let old = self.map.get(e.span.file).and_then(|f| f.text.get(e.span.lo as usize..e.span.hi as usize));
        let old = match old.unwrap_or("") {
            long if long.contains('\n') || long.len() > OLD => "this".to_string(),
            old => format!("`{old}`"),
        };
        let place = self.place(e.span).map(|place| format!(" at {place}")).unwrap_or_default();
        let new = e.text.trim_matches('\n');
        // More than a line is easier to copy where it stands alone.
        let (new, below) = match new.contains('\n') {
            true => ("this", format!(":\n{}", indent(new))),
            false => (new, String::new()),
        };
        let new = if below.is_empty() { format!("`{new}`") } else { new.to_string() };
        if e.span.lo == e.span.hi {
            format!("insert {new}{place}{below}")
        } else if e.text.is_empty() {
            format!("delete {old}{place}")
        } else {
            format!("replace {old} with {new}{place}{below}")
        }
    }

    /// Where an edit begins: nothing for a text in the line that is shown, no file when it is the diagnostic's.
    fn place(&self, span: Span) -> Option<String> {
        let (path, (line, col), _) = range(self.map, span)?;
        let shown = self.span.filter(|s| s.file == span.file).and_then(|s| range(self.map, s));
        match shown {
            Some((_, (first, _), _)) if first == line && span.lo < span.hi => None,
            Some(_) => Some(format!("{line}:{col}")),
            None => Some(format!("{path}:{line}:{col}")),
        }
    }

    fn edits(&self, edits: &[Edit]) -> String {
        edits.iter().map(|e| self.edit(e)).collect::<Vec<_>>().join("; ")
    }

    /// `refuses it: replace `>` with `>=` (strengthens; 4 checks green)`.
    fn fix(&self, f: &Fix) -> String {
        let checks = if f.checked.green == 1 { "check" } else { "checks" };
        let mut came = format!("{}; {} {checks} green", f.effect.as_str(), f.checked.green);
        if f.checked.red > 0 {
            came.push_str(&format!(", {} red", f.checked.red));
        }
        if !f.checked.breaks.is_empty() {
            came.push_str(&format!("; no longer compile: {}", f.checked.breaks.join(", ")));
        }
        // One small change is said by what it does: "`2` for `1` in level.up".
        match f.edits.as_slice() {
            [e] if f.does.starts_with(&format!("`{}` for `", e.text)) => {
                let place = self.place(e.span).map(|place| format!(" at {place}")).unwrap_or_default();
                format!("{}{place} ({came})", f.does)
            }
            edits => format!("{}: {} ({came})", f.does, self.edits(edits)),
        }
    }
}

fn indent(text: &str) -> String {
    text.lines().map(|l| format!("  {l}")).collect::<Vec<_>>().join("\n")
}

/// `a = 1, b = 2`.
fn values(pairs: &[(String, String)]) -> String {
    pairs.iter().map(|(name, value)| format!("{name} = {value}")).collect::<Vec<_>>().join(", ")
}

/// How the start was reached, when that is not a list of calls.
impl fmt::Display for Reached {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Reached::By(calls) if calls.is_empty() => f.write_str("the initial world"),
            Reached::By(calls) => f.write_str(&calls.join("; ")),
            Reached::NotFound { within } => write!(f, "none found, {within}"),
            Reached::NotSearched => f.write_str("not searched"),
            Reached::Given => f.write_str("the world of the `@given`"),
        }
    }
}

fn calls(n: usize) -> String {
    format!("{n} call{}", if n == 1 { "" } else { "s" })
}

fn counterexample(c: &Counterexample) -> String {
    let mut out = format!("counterexample, shrunk from {} to {}", calls(c.shrunk.0), calls(c.shrunk.1));
    match &c.replay {
        Replay::By(handle) => out.push_str(&format!(", {handle}")),
        Replay::Hidden => out.push_str(", no --replay: it has a value that is not shown, so it is not kept"),
        Replay::Unasked => {}
    }
    out + &c.steps()
}

impl Counterexample {
    /// The run itself, a line each: where it starts, its calls, what the last changed, and the test to paste.
    pub fn steps(&self) -> String {
        steps(self)
    }
}

fn steps(c: &Counterexample) -> String {
    let mut out = String::new();
    let mut line = |name: &str, text: String| {
        if !text.is_empty() {
            out.push_str(&format!("\n  {name:<8} {text}"));
        }
    };
    line("start", values(&c.start.world));
    line("reached", c.start.reached.to_string());
    line("with", values(&c.with));
    for (i, call) in (1..).zip(&c.trace) {
        let mark = if i == c.broke_at { "   <- broke here" } else { "" };
        line(&format!("call {i}"), format!("{call}{mark}"));
    }
    if c.broke_at == 0 {
        line("broke", "already at the start".to_string());
    }
    line("changed", c.changed.join("; "));
    out.push_str("\n  as a test:\n");
    out.push_str(&indent(&indent(&c.test)));
    out
}

fn evidence(e: &Evidence) -> String {
    let trusts = if e.trusts.is_empty() { String::new() } else { format!(", trusts {}", e.trusts.join(", ")) };
    format!("evidence: {} -> {}{trusts}", e.before, e.after)
}

fn hole(h: &Hole) -> String {
    if h.live.is_empty() {
        format!("hole: ?{}", h.name)
    } else {
        format!("hole: ?{}, where {}", h.name, values(&h.live))
    }
}

/// What came of looking for a fix, when none was found. What it cost is for tools.
fn searched(c: Cost) -> Option<String> {
    let tried = if c.dropped == 1 { "1 was".to_string() } else { format!("{} were", c.dropped) };
    (c.dropped > 0).then(|| match c.untried {
        0 => format!("no small change mends it: {tried} tried"),
        left => {
            format!("no small change mends it so far: {tried} tried; {left} more were not, to keep the search short")
        }
    })
}

/// The first line of the span with carets under it.
fn snippet(map: &SourceMap, span: Span) -> String {
    let Some(f) = map.get(span.file) else {
        return String::new();
    };
    let (line, col) = f.line_col(span.lo);
    let idx = (line - f.first_line) as usize;
    let Some(text) = f.text.lines().nth(idx) else {
        return String::new();
    };
    let start = col.saturating_sub(1) as usize;
    let (end_line, end_col) = f.line_col(span.hi);
    let end = if end_line == line {
        (end_col.saturating_sub(1) as usize).max(start + 1)
    } else {
        text.chars().count().max(start + 1)
    };
    let gutter = " ".repeat(line.to_string().len());
    format!("{gutter} |\n{line} | {text}\n{gutter} | {}{}\n", " ".repeat(start), "^".repeat(end - start))
}
