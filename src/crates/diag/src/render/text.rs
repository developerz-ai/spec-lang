//! Text for people: a header, the place with its source line, then one `= `
//! line for each thing the diagnostic knows, longer ones indented below it.

use super::range;
use crate::contract::{Cost, Counterexample, Evidence, Fix, Hole, Reached};
use crate::{Diag, Edit};
use spec_lang_syntax::{SourceMap, Span};
use std::fmt;

impl Diag {
    /// rustc-style text: header, location with declaration path, the source
    /// line with carets, then `= ` lines for all the rest.
    pub fn human(&self, map: &SourceMap) -> String {
        let mut out = format!("{}[{}]: {}\n", self.severity.as_str(), self.code, self.message);
        let mut loc = match self.span {
            Some(s) => format!("  --> {}", where_text(map, s)),
            None => "  -->".to_string(),
        };
        if let Some(d) = &self.decl {
            loc.push_str(&format!("  in {d}"));
            if let Some(a) = &self.at {
                loc.push_str(&format!(" {a}"));
            }
        }
        out.push_str(&loc);
        out.push('\n');
        if let Some(s) = self.span {
            out.push_str(&snippet(map, s));
        }
        for fact in self.facts(map) {
            for (i, line) in fact.lines().enumerate() {
                let lead = if i == 0 { "   = " } else { "     " };
                out.push_str(&format!("{lead}{line}\n"));
            }
        }
        out
    }

    /// Everything after the source line, one text each.
    fn facts(&self, map: &SourceMap) -> Vec<String> {
        let mut out = Vec::new();
        let named = |name: &str, field: &Option<String>| field.as_ref().map(|text| format!("{name}: {text}"));
        out.extend(named("input", &self.input));
        if let (Some(e), Some(f)) = (&self.expected, &self.found) {
            out.push(format!("expected {e}, found {f}"));
        }
        out.extend(self.counterexample.as_ref().map(counterexample));
        if !self.suspects.is_empty() {
            let each: Vec<String> = self.suspects.iter().map(|s| format!("{} {}", s.kind.as_str(), s.decl)).collect();
            out.push(format!("one of these is wrong: {}", each.join(", ")));
        }
        out.extend(self.edits.iter().map(|e| format!("edit: {}", edit_text(map, e))));
        out.extend(self.alternatives.iter().map(|a| format!("option: {}: {}", a.does, edits_text(map, &a.edits))));
        out.extend(self.fixes.iter().map(|f| format!("fix: {}", fix(map, f))));
        out.extend(self.refused.iter().map(|f| format!("not: {}", fix(map, f))));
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
        out.extend(self.cost.map(cost));
        out.extend(self.notes.iter().cloned());
        out
    }
}

fn where_text(map: &SourceMap, span: Span) -> String {
    match range(map, span) {
        Some((path, (l1, c1), (l2, c2))) => format!("{path}:{l1}:{c1}-{l2}:{c2}"),
        None => "<no source>".to_string(),
    }
}

fn edit_text(map: &SourceMap, e: &Edit) -> String {
    if e.span.lo == e.span.hi {
        format!("insert {:?} at {}", e.text, where_text(map, e.span))
    } else if e.text.is_empty() {
        format!("delete {}", where_text(map, e.span))
    } else {
        format!("replace {} with {:?}", where_text(map, e.span), e.text)
    }
}

fn edits_text(map: &SourceMap, edits: &[Edit]) -> String {
    edits.iter().map(|e| edit_text(map, e)).collect::<Vec<_>>().join("; ")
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
        }
    }
}

fn counterexample(c: &Counterexample) -> String {
    let mut out = format!("counterexample, shrunk from {} to {} call(s)", c.shrunk.0, c.shrunk.1);
    if let Some(handle) = &c.replay {
        out.push_str(&format!(", {handle}"));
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

/// `refuses it: replace m.slg:2:3-2:5 with "<" (strengthens; 4 checks green)`.
fn fix(map: &SourceMap, f: &Fix) -> String {
    let mut came = format!("{}; {} checks green", f.effect.as_str(), f.checked.green);
    if f.checked.red > 0 {
        came.push_str(&format!(", {} red", f.checked.red));
    }
    if !f.checked.breaks.is_empty() {
        came.push_str(&format!("; no longer compile: {}", f.checked.breaks.join(", ")));
    }
    format!("{}: {} ({came})", f.does, edits_text(map, &f.edits))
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

fn cost(c: Cost) -> String {
    let counted = [
        (u64::from(c.ran), "checks run"),
        (u64::from(c.cached), "from the cache"),
        (c.steps, "steps"),
        (u64::from(c.dropped), "edits that mend nothing"),
        (u64::from(c.untried), "edits not tried"),
    ];
    let counted = counted.iter().filter(|(n, _)| *n > 0).map(|(n, what)| format!("{n} {what}"));
    format!("cost: {}", counted.collect::<Vec<_>>().join(", "))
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
