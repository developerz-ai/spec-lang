//! The test to paste: the run that breaks a law, written with the names of the law's own module, and at its end an
//! `assert` of what the law asks of that step or state, so the test is red until the law holds of this run.

use super::render::{lines, reply_labels, step_line};
use super::runs::Runs;
use super::verdict::How;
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
use spec_lang_syntax::Span;
use spec_lang_types::Checked;
use std::collections::BTreeMap;
use std::rc::Rc;

/// The last line of a test whose law has no short form there. Whoever writes the `assert` puts it in this place.
pub const UNSAID: &str =
    "// here the law is broken, which one line of a test cannot say: add an `assert` of what should be so";

/// The test, or one for each of two runs. No test compares two of them, so both hold as the program is, and the law says
/// that one of them should not.
pub(super) fn tests(ctx: &Ctx<'_>, law: &Law<'_>, runs: &Runs, others: &Others, how: &How) -> String {
    // `Seat.kept` is a law of `Seat`.
    let name = format!("{}_counterexample", law.decl.info.name.replace('.', "_"));
    match runs {
        Runs::One(run) => test(ctx, law, (run, run), others, how, &name),
        Runs::Two(pair) => {
            let [a, b] = law.names();
            let of = |run, side: &str| test(ctx, law, (&pair.first, run), others, how, &format!("{name}_{side}"));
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
fn test(
    ctx: &Ctx<'_>,
    law: &Law<'_>,
    (first, run): (&TraceRun, &TraceRun),
    others: &Others,
    how: &How,
    name: &str,
) -> String {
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
    let asks = if is_ours { asks_each(p, law.decl).and_then(|asked| home.asked(&asked, how)) } else { None };
    let last = steps.len().saturating_sub(1);
    for (i, step) in steps.into_iter().enumerate() {
        if let (Some(asks), true) = (&asks, i == last) {
            body.extend(asks.before.iter().map(|(state, here)| format!("let before_{state} = {here};")));
        }
        body.push(step);
    }
    if waits > 0 {
        body.push(format!("// here {waits} more wait to run; a test runs them before its next step"));
    }
    match asks {
        Some(asks) => {
            body.extend(others.iter().map(|(name, v)| {
                let param = law.decl.params.iter().find(|x| x.name == *name);
                let labels = param.map_or(LabelSet::NONE, |x| p.labels_of(&x.labels, &x.ty));
                let ty = param.and_then(|x| written_type(p, x)).map_or_else(String::new, |ty| format!(": {ty}"));
                format!("let {name}{ty} = {};", show_in(p, labels, v, info.module))
            }));
            body.push(format!("assert {};", asks.claim));
        }
        // Of two runs none is wrong by itself, and the head of both says so.
        None if law.decl.is_of_pairs() => {}
        None => body.push(UNSAID.into()),
    }
    let given = if given.is_empty() { String::new() } else { format!("@given(\n{}\n)\n", given.join("\n")) };
    let body: String = body.iter().map(|line| format!("  {line}\n")).collect();
    format!("{given}test {name} = {{\n{body}}}")
}

/// The type of `x` as its law has it, `Float` or `Id[User]`: the text of a value alone does not say it.
fn written_type<'p>(p: &'p Program, x: &Param) -> Option<&'p str> {
    let (_, rest) = p.snippet(x.span).split_once(&format!("{}: ", x.name))?;
    rest.split(" = ").next()
}

/// The word before an argument that is a place and no value.
fn lends(mode: Mode) -> Option<&'static str> {
    match mode {
        Mode::Mut => Some("mut "),
        Mode::Ref => Some("ref "),
        Mode::Val | Mode::Own => None,
    }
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

/// Places in a claim with what a test says there, and [`Asks::before`].
type Reads = (Vec<(Span, String)>, BTreeMap<String, String>);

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
        let steps = lines(self.p, part, steps, |what, event, reply| self.step(what, event, reply, names)).0;
        steps.iter().flat_map(|step| step.lines()).map(str::to_string).collect()
    }

    /// The `i`-th argument of a call that lends it, `mut at1`, and the `var` of that name, which holds `v`.
    fn lent(&self, event: &Event, i: usize, v: &Value, number: usize) -> Option<(String, String)> {
        let rule = self.p.rule(event.rule()?);
        let param = rule.params.get(i)?;
        let how = lends(param.mode)?;
        let mut name = format!("{}{number}", param.name);
        while self.declares(&name) {
            name.push('_');
        }
        // Another module may have no name for the type.
        let ty = written_type(self.p, param).filter(|_| rule.info.module == self.module);
        let ty = ty.map_or_else(String::new, |ty| format!(": {}", ty.trim_start_matches(how)));
        let labels = self.p.labels_of(&param.labels, &param.ty);
        let made = format!("var {name}{ty} = {};", show_in(self.p, labels, v, self.module));
        Some((format!("{how}{name}"), made))
    }

    fn declares(&self, name: &str) -> bool {
        self.p.module(self.module).decls.iter().any(|d| self.p.info(*d).name == name)
    }

    /// A call with the names of the module, and in a comment one that has none there or that no call of a test is. A line
    /// before it for each place that it lends.
    fn step(&self, what: &str, event: &Event, reply: &Value, names: &mut Names) -> String {
        let labels = reply_labels(self.program, event);
        let named = event.rule().is_some_and(|r| self.p.name_in(self.module, DeclRef::Rule(r)).is_some());
        let does_lend = event.rule().is_some_and(|r| self.p.rule(r).params.iter().any(|x| lends(x.mode).is_some()));
        let number = if does_lend { names.next() } else { 0 };
        let mut places = String::new();
        let call = |names: Named<'_>| match (what, named) {
            ("", true) => {
                let mut or_lent = |i: usize, v: &Value| {
                    names(i, v).or_else(|| {
                        let (place, made) = self.lent(event, i, v, number)?;
                        places += &format!("{made}\n");
                        Some(place)
                    })
                };
                made_in(self.p, event, self.module, &mut or_lent).unwrap_or_default()
            }
            ("", false) => made(self.p, event, names),
            _ => call_with(self.p, event, names),
        };
        let line = step_line(self.p, (event, reply), names, call, |v| show_in(self.p, labels, v, self.module));
        match (what, named) {
            ("", false) => format!("// {} has no name in this module: {line}", self.rule(event)),
            _ => format!("{places}{what}{line}"),
        }
    }

    fn rule(&self, event: &Event) -> String {
        event.rule().map_or_else(String::new, |r| format!("`{}`", self.p.qualified(&self.p.rule(r).info)))
    }

    /// `w.held <= 3` as `held <= 3`, and `s.after.n == s.before.n` as `n == before_n`. Of `p implies q` only `q` when
    /// `p` speaks of the call or its reply and the law is false here, so `p` holds. One that has no answer may have
    /// stopped in `p`.
    fn asked(&self, asked: &[(laws::Part, &Lambda)], how: &How) -> Option<Asks> {
        let [(part, asks)] = asked else { return None };
        let ([param], LambdaBody::Expr(body)) = (&asks.params[..], &asks.body) else { return None };
        let mut body = body;
        while let ExprKind::Binary(BinOp::Implies, when, then) = &body.kind {
            if self.reads(*part, param, when).is_some() || !matches!(how, How::False) {
                break;
            }
            body = &**then;
        }
        self.claim(*part, param, body)
    }

    /// What `claim` reads of `param`, each place with the name it has in a test. `None` where that is not only states.
    fn reads(&self, part: laws::Part, param: &str, claim: &Expr) -> Option<Reads> {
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
        let is_taken = |name: &String| self.declares(&format!("before_{name}"));
        (reads.len() >= mentions && !before.keys().any(is_taken)).then_some((reads, before))
    }

    fn claim(&self, part: laws::Part, param: &str, claim: &Expr) -> Option<Asks> {
        let (mut reads, before) = self.reads(part, param, claim)?;
        let mut text = self.p.snippet(claim.span).to_string();
        reads.sort_by_key(|(at, _)| std::cmp::Reverse(at.lo));
        for (at, name) in reads {
            text.replace_range((at.lo - claim.span.lo) as usize..(at.hi - claim.span.lo) as usize, &name);
        }
        // A comment would take the rest of the line with it. What stands on one line has none.
        let one_line = !text.contains('\n') || !text.contains("//");
        one_line.then(|| Asks { before, claim: text.lines().map(str::trim).collect::<Vec<_>>().join(" ") })
    }
}
