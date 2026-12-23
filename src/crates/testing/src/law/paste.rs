//! The test to paste: the run that breaks a law, written with the names of the law's own module, and at its end an
//! `assert` of what the law asks of that step or state, so the test is red until the law holds of this run.

use super::render::{lines, reply_labels, step_line};
use super::runs::Runs;
use super::{Law, Others};
use crate::owned::Names;
use crate::scenario::Ctx;
use crate::trace::{Beside, Choice, Part, Start, TraceRun};
use spec_lang_engine::display::{Named, call_with, made, made_in, show_in};
use spec_lang_engine::machine::faults::Fate;
use spec_lang_engine::{Event, Value, World};
use spec_lang_ir::laws::{self, asks_each, is_local};
use spec_lang_ir::visit::walk_expr;
use spec_lang_ir::*;
use spec_lang_types::Checked;
use std::collections::BTreeMap;
use std::rc::Rc;

/// The test, or one for each of two runs. No test compares two of them, so both hold as the program is, and the law says
/// that one of them should not.
pub(super) fn tests(ctx: &Ctx<'_>, law: &Law<'_>, runs: &Runs, others: &Others) -> String {
    // `Seat.kept` is a law of `Seat`.
    let name = format!("{}_counterexample", law.decl.info.name.replace('.', "_"));
    match runs {
        Runs::One(run) => test(ctx, law, run, run, others, &name),
        Runs::Two(pair) => {
            let [a, b] = law.names();
            let of = |run, side: &str| test(ctx, law, &pair.first, run, others, &format!("{name}_{side}"));
            let (first, second) = (of(&pair.first, a), of(&pair.second, b));
            format!(
                "// Both hold as the program is, and `{}` says that one should not.\n{first}\n\n{second}",
                law.decl.info.name
            )
        }
    }
}

/// The text of one, called `name`: what led to the start of `first`, then `run`. What a test there cannot say is a comment
/// in it.
fn test(ctx: &Ctx<'_>, law: &Law<'_>, first: &TraceRun, run: &TraceRun, others: &Others, name: &str) -> String {
    let (p, info) = (ctx.prog, &law.decl.info);
    let home = Home { p, program: ctx.program, module: info.module };
    let (mut given, mut body) = (Vec::new(), Vec::new());
    match &first.start {
        Start::Reached => {}
        Start::Drawn(start) => {
            let initial = ctx.interp().map(|it| it.world).unwrap_or_default();
            home.start(start, &initial, &mut given, &mut body);
        }
        Start::Given => given.extend(law.decl.given.iter().map(|g| format!("  {},", p.snippet(g.span())))),
    }
    if ctx.draws && !(ctx.row_is_given && matches!(first.start, Start::Given)) {
        // The test's own world would draw other numbers.
        body.push(format!("random.seed({});", run.seed));
    }
    let mut names = Names::default();
    body.extend(home.lines(&first.before, &first.prefix, &mut names));
    body.push("// the trace starts here".to_string());
    let dropped = dropped(run);
    body.extend(dropped.clone());
    let steps = home.lines(&run.after, &run.steps, &mut names);
    // A test settles after each call, so the pasted one goes further than the run it shows.
    let waits = run.worlds.last().map_or(0, |w| w.flight.ready());
    let is_said = |(choice, made, beside): (&Choice, std::ops::Range<usize>, &Beside)| {
        (choice.call().is_some() || made.is_empty())
            && beside.ties.is_empty()
            && (beside.wrong.is_empty() || dropped.is_some())
    };
    let by_calls = waits == 0 && run.after.turns().all(is_said);
    // A law of a kind is written with the names its template has.
    let is_ours = by_calls && info.origin.is_none();
    let asks = asks_each(p, law.decl).map(|asked| if is_ours { home.asked(&asked) } else { None });
    let last = steps.len().saturating_sub(1);
    for (i, step) in steps.into_iter().enumerate() {
        if let (Some(Some(asks)), true) = (&asks, i == last) {
            body.extend(asks.before.iter().map(|(state, here)| format!("let before_{state} = {here};")));
        }
        body.push(step);
    }
    if waits > 0 {
        body.push(format!("// here {waits} more wait to run; a test runs them before its next step"));
    }
    match asks {
        Some(Some(asks)) => {
            body.extend(others.iter().map(|(name, v)| {
                let param = law.decl.params.iter().find(|x| x.name == *name);
                let labels = param.map_or(LabelSet::NONE, |x| p.labels_of(&x.labels, &x.ty));
                format!("let {name} = {};", show_in(p, labels, v, info.module))
            }));
            body.push(format!("assert {};", asks.claim));
        }
        Some(None) => body.push("// what the law asks here has no short form in a test: say it with `assert`".into()),
        None => {}
    }
    let given = if given.is_empty() { String::new() } else { format!("@given(\n{}\n)\n", given.join("\n")) };
    let body: String = body.iter().map(|line| format!("  {line}\n")).collect();
    format!("{given}test {name} = {{\n{body}}}")
}

/// What loses the calls of the run in a test: it can say so of the next ones, and only of those.
fn dropped(run: &TraceRun) -> Option<String> {
    let plan = run.faults.filter(|plan| plan.from == 0)?;
    let lost = run.after.turns().map(|(_, _, beside)| beside.wrong.len()).sum::<usize>();
    match plan.fate {
        _ if lost == 0 => None,
        Fate::ReplyLost => Some(format!("net.drop({lost});")),
        Fate::RequestLost => Some(format!("net.drop({lost}, leg: request);")),
        Fate::Answered | Fate::Twice | Fate::CutOff => None,
    }
}

/// What a law asks, as a test can.
struct Asks {
    /// The states whose value before the last step it compares: their own name, and the one they have in the test.
    before: BTreeMap<String, String>,
    claim: String,
}

/// The module whose names a test is written with.
struct Home<'p> {
    p: &'p Program,
    program: &'p Checked,
    module: ModuleId,
}

impl Home<'_> {
    /// The start world, as far as it is not the initial one: a line of `@given` for each state of the module.
    fn start(&self, world: &World, initial: &World, given: &mut Vec<String>, body: &mut Vec<String>) {
        for (i, (s, v)) in self.p.states.iter().zip(&world.states).enumerate() {
            let v = match initial.states.get(i) {
                Some(first) if first == v => continue,
                _ => show_in(self.p, self.p.labels_of(&s.info.labels, &s.ty), v, self.module),
            };
            if s.info.module == self.module {
                given.push(format!("  {} -> {v},", s.info.name));
            } else {
                // Only a test of its own module starts from another value.
                body.push(format!(
                    "// it begins with {} = {v}: first the calls that lead there",
                    self.p.qualified(&s.info)
                ));
            }
        }
    }

    fn lines(&self, part: &Part, steps: &[(Rc<Event>, Value)], names: &mut Names) -> Vec<String> {
        lines(self.p, part, steps, |what, event, reply| self.step(what, event, reply, names)).0
    }

    /// A call with the names of the module, and in a comment one that has none there or that no call of a test is.
    fn step(&self, what: &str, event: &Event, reply: &Value, names: &mut Names) -> String {
        let labels = reply_labels(self.program, event);
        let named = event.rule().is_some_and(|r| self.p.name_in(self.module, DeclRef::Rule(r)).is_some());
        let call = |names: Named<'_>| match (what, named) {
            ("", true) => made_in(self.p, event, self.module, names).unwrap_or_default(),
            ("", false) => made(self.p, event, names),
            _ => call_with(self.p, event, names),
        };
        let line = step_line(self.p, (event, reply), names, call, |v| show_in(self.p, labels, v, self.module));
        match (what, named) {
            ("", false) => format!("// {} has no name in this module: {line}", self.rule(event)),
            _ => format!("{what}{line}"),
        }
    }

    fn rule(&self, event: &Event) -> String {
        event.rule().map_or_else(String::new, |r| format!("`{}`", self.p.qualified(&self.p.rule(r).info)))
    }

    /// `w.held <= 3` as `held <= 3`, and `s.after.n == s.before.n` as `n == before_n`. Of `p implies q` only `q` when
    /// `p` speaks of the call or its reply: the law is false here, so `p` holds.
    fn asked(&self, asked: &[(laws::Part, &Lambda)]) -> Option<Asks> {
        let [(part, asks)] = asked else { return None };
        let ([param], LambdaBody::Expr(body)) = (&asks.params[..], &asks.body) else { return None };
        let mut body = body;
        loop {
            match (self.claim(*part, param, body), &body.kind) {
                (Some(asks), _) => return Some(asks),
                (None, ExprKind::Binary(BinOp::Implies, _, then)) => body = &**then,
                _ => return None,
            }
        }
    }

    fn claim(&self, part: laws::Part, param: &str, claim: &Expr) -> Option<Asks> {
        let state = |name: &str| {
            let at = self.p.states.iter().position(|s| s.info.name == name)?;
            self.p.name_in(self.module, DeclRef::State(StateId(u32::try_from(at).ok()?)))
        };
        let (mut mentions, mut reads, mut before) = (0, Vec::new(), BTreeMap::new());
        walk_expr(self.p, claim, &mut |e| {
            mentions += usize::from(is_local(e, param));
            let ExprKind::Prop { recv, name } = &e.kind else { return };
            let world = match (&recv.kind, part) {
                (_, laws::Part::States) if is_local(recv, param) => "after",
                (ExprKind::Prop { recv, name }, laws::Part::Steps) if is_local(recv, param) => name.as_str(),
                _ => return,
            };
            let Some(here) = state(name) else { return };
            match world {
                "after" => reads.push((e.span, here)),
                "before" => {
                    before.insert(name.to_string(), here);
                    reads.push((e.span, format!("before_{name}")));
                }
                _ => {}
            }
        });
        let taken = |name: &String| {
            self.p.module(self.module).decls.iter().any(|d| self.p.info(*d).name == format!("before_{name}"))
        };
        if reads.len() < mentions || before.keys().any(taken) {
            return None;
        }
        let mut text = self.p.snippet(claim.span).to_string();
        reads.sort_by_key(|(at, _)| std::cmp::Reverse(at.lo));
        for (at, name) in reads {
            text.replace_range((at.lo - claim.span.lo) as usize..(at.hi - claim.span.lo) as usize, &name);
        }
        // A comment would take the rest of the line with it.
        let one_line = !text.contains("//");
        one_line.then(|| Asks { before, claim: text.lines().map(str::trim).collect::<Vec<_>>().join(" ") })
    }
}
