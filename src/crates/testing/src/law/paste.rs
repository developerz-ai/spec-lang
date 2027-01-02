//! The test to paste: the run that breaks a law, written with the names of the law's own module, and at its end an
//! `assert` of what the law asks of that step or state, so the test is red until the law holds of this run.

use super::render::{Shown, choices, reply_labels, step_line};
use super::runs::Runs;
use super::verdict::How;
use super::{Law, Others, replays};
use crate::owned::Names;
use crate::scenario::Ctx;
use crate::trace::{Beside, Choice, Next, Part, Start, TraceRun, replay};
use spec_lang_engine::display::{Named, call_with, is_named, made, made_in, show_in};
use spec_lang_engine::machine::faults::Fate;
use spec_lang_engine::{Env, Event, Snapshot, Step, Value, World};
use spec_lang_ir::laws::{self, asks_each, is_local};
use spec_lang_ir::visit::walk_expr;
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use spec_lang_types::{Checked, Cut, Member, Settles, Type, TypeArg};
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// Through how many rules without a name in a module one is looked for that has one.
const DEEP: usize = 4;

/// A run written with calls: a test where an `assert` can say what the law asks of it, else the calls alone.
#[derive(Default)]
pub(super) struct Paste {
    pub(super) test: Option<String>,
    pub(super) calls: Option<String>,
    /// Without a test: one could ask it, and none is written here.
    pub(super) yet: bool,
}

/// The run that breaks `law`. What is offered as a test is one as it stands: taken without a word, and red for what the
/// law asks. No test compares two runs, or says what nobody is shown.
pub(super) fn paste(ctx: &Ctx<'_>, law: &Law<'_>, runs: &Runs, others: &Others, how: &How) -> Paste {
    let Runs::One(broken) = runs else { return Paste::default() };
    let (p, info) = (ctx.prog, &law.decl.info);
    let home =
        Home { p, program: ctx.program, module: info.module, law: p.snippet(info.span), given: RefCell::default() };
    let is_last = |c: &Choice| !matches!(c.next, Next::Ready(_));
    let ended = broken.after.choices().iter().rposition(is_last).unwrap_or(0);
    let here = home.called_here(ctx, law, broken, ended);
    let are_named = here.is_some();
    let (run, last) = here.unwrap_or((Cow::Borrowed(broken), ended));
    let (mut given, mut body, mut is_ours) = (Vec::new(), Vec::new(), true);
    match &run.start {
        Start::Reached => {}
        Start::Drawn(start) => {
            let initial = ctx.interp().map(|it| it.world).unwrap_or_default();
            is_ours = home.start(start, &initial, &mut given, &mut body);
        }
        Start::Given => given.extend(law.decl.given.iter().map(|g| format!("  {},", p.snippet(g.span())))),
    }
    if ctx.draws && !(ctx.row_is_given && matches!(run.start, Start::Given)) {
        // The test's own world would draw other numbers.
        body.push(format!("random.seed({});", run.seed));
    }
    let mut names = Names::default();
    body.extend(home.lines(&run.before, &run.prefix, &mut names).into_iter().flatten());
    body.push("// the trace starts here".to_string());
    body.extend(dropped(&run));
    // A law of a kind is written with the names its template has.
    let asks =
        if is_ours && are_named && info.origin.is_none() { home.asks(ctx, law, broken, others, how) } else { None };
    let yet = asks.is_none()
        && is_ours
        && are_named
        && info.origin.is_none()
        && matches!(how, How::False)
        && home.could_ask(ctx, law, &run, last);
    let asks = asks.filter(|asks| home.can_write(&run) && home.goes_so(ctx, law, (&run, last), asks, how));
    for (i, lines) in home.lines(&run.after, &run.steps, &mut names).into_iter().enumerate() {
        if let (Some(asks), true) = (&asks, i == last) {
            body.extend(asks.before.iter().map(|(name, here)| format!("let {name} = {here};")));
        }
        body.extend(lines);
    }
    if let Some(asks) = asks.as_ref() {
        body.extend(asks.lets.clone());
        body.push(format!("assert {};", asks.claim));
    }
    let given = if given.is_empty() { String::new() } else { format!("@given(\n{}\n)\n", given.join("\n")) };
    let body: String = body.iter().map(|line| format!("  {line}\n")).collect();
    let name = format!("{}_counterexample", info.name.replace('.', "_"));
    let name = p.free_names(info.module, &name).next().unwrap_or_default();
    let text = format!("{given}test {name} = {{\n{body}}}");
    let hides = ["?pii", "?secret"].iter().any(|hole| text.contains(hole));
    match asks {
        Some(_) if !hides => Paste { test: Some(text), calls: None, yet: false },
        _ => Paste { test: None, calls: Some(text), yet: yet && !hides },
    }
}

/// The type of `x` as its law has it, `Float` or `Id[User]`: the text of a value alone does not say it.
fn written_type<'p>(p: &'p Program, x: &Param) -> Option<&'p str> {
    let (_, rest) = p.snippet(x.span).split_once(&format!("{}: ", x.name))?;
    rest.split(" = ").next()
}

/// Whether a value of the type is written so that nobody has to say of which it is.
fn says_its_type(ty: &Type) -> bool {
    matches!(ty, Type::Unit | Type::Bool | Type::Text | Type::Bytes | Type::Time | Type::Date | Type::Url)
        || matches!(ty, Type::Int(unit) if unit.is_none())
        || matches!(ty, Type::Named(_, args) if args.is_empty())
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
struct Asks<'p> {
    /// What the test calls the value that a state had before the last step, and the name of each such state there.
    before: BTreeMap<String, String>,
    /// The names it says that a test has not: the parameters of the law, and what a premise that is left out has bound.
    lets: Vec<String>,
    claim: String,
    /// The same as the law has it, and what its names are where it breaks.
    body: &'p Expr,
    /// The premises that are left out.
    when: Vec<&'p Expr>,
    param: Name,
    env: Env,
}

/// What a claim reads.
#[derive(Default)]
struct Reads<'e> {
    /// Places in it, with what a test says there.
    places: Vec<(Span, String)>,
    /// [`Asks::before`], and those states.
    before: BTreeMap<String, String>,
    compares: BTreeSet<StateId>,
    /// Where it says each name first, those that it binds itself among them.
    names: Vec<(Name, &'e Expr)>,
}

/// The names that a test has for places of its own.
#[derive(Default)]
struct Given {
    all: BTreeSet<String>,
    /// Of those [`Asks::before`], each by the name of its state.
    before: BTreeMap<String, String>,
}

/// The module whose names a test is written with.
struct Home<'p> {
    p: &'p Program,
    program: &'p Checked,
    module: ModuleId,
    /// The text of the law, whose own names the test says too.
    law: &'p str,
    given: RefCell<Given>,
}

impl<'p> Home<'p> {
    /// The start world, as far as it is not the initial one: a line of `@given` for each state of the module. Whether that
    /// is all of it.
    fn start(&self, world: &World, initial: &World, given: &mut Vec<String>, body: &mut Vec<String>) -> bool {
        let mut is_all = true;
        for (i, (s, v)) in self.p.states.iter().zip(&world.states).enumerate() {
            if initial.states.get(i) == Some(v) {
                continue;
            }
            is_all &= is_named(self.p, v, self.module);
            let v = show_in(self.p, self.p.labels_of(&s.info.labels, &s.ty), v, self.module);
            if s.info.module == self.module {
                given.push(format!("  {} -> {v},", s.info.name));
            } else {
                // Only a test of its own module starts from another value.
                is_all = false;
                body.push(format!(
                    "// it begins with {} = {v}: first the calls that lead there",
                    self.p.qualified(&s.info)
                ));
            }
        }
        is_all
    }

    /// `name`, or that with a mark behind it where the module, the law or the test so far has one of that name.
    fn free(&self, mut name: String) -> String {
        let is_said =
            |name: &str| self.law.split(|c: char| !(c.is_alphanumeric() || c == '_')).any(|word| word == name);
        let given = &mut self.given.borrow_mut().all;
        while self.p.declares(self.module, &name) || is_said(&name) || given.contains(&name) {
            name.push('_');
        }
        given.insert(name.clone());
        name
    }

    /// What the test calls the value that a state had before the last step: one name, wherever it says it.
    fn before(&self, state: &str) -> String {
        let known = self.given.borrow().before.get(state).cloned();
        known.unwrap_or_else(|| {
            let name = self.free(format!("before_{state}"));
            self.given.borrow_mut().before.insert(state.to_string(), name.clone());
            name
        })
    }

    fn names(&self, r: RuleId) -> bool {
        self.p.name_in(self.module, DeclRef::Rule(r)).is_some()
    }

    /// `run` with calls that the module has a name for: a rule that it has none for, an entry of an app, is what that one
    /// calls. With it the choice from which on it does what `run` does in the one at `last`. `None` where some have no name
    /// still.
    fn called_here<'r>(
        &self,
        ctx: &Ctx<'_>,
        law: &Law<'_>,
        run: &'r TraceRun,
        last: usize,
    ) -> Option<(Cow<'r, TraceRun>, usize)> {
        let (mut run, mut last) = (Cow::Borrowed(run), last);
        for _ in 0..=DEEP {
            let mut called = run.before.choices().iter().chain(run.after.choices()).filter_map(|c| c.call()?.rule());
            if called.all(|r| self.names(r)) {
                return Some((run, last));
            }
            let heard = run.listened(ctx, &law.moves)?;
            let [before, after] = [&heard.before, &heard.after].map(|part| part.passed_on(|r| self.names(r)));
            last = after.iter().take(last).map(Vec::len).sum();
            let TraceRun { start, seed, faults, .. } = &heard;
            let made = replay(ctx, &law.moves, start, *seed, *faults, &before.concat(), &after.concat());
            run = Cow::Owned(made.ok()?);
        }
        None
    }

    /// Whether the module has a name for all that is given to the calls of `run` and that they reply.
    fn can_write(&self, run: &TraceRun) -> bool {
        let is_named = |v: &Value| is_named(self.p, v, self.module);
        [(&run.before, &run.prefix), (&run.after, &run.steps)].into_iter().all(|(part, steps)| {
            let mut calls = part.turns().filter(|(choice, ..)| choice.call().is_some());
            calls.all(|(_, made, _)| {
                let steps = steps.get(made).unwrap_or_default();
                steps.iter().all(|(e, reply)| e.args.iter().all(is_named) && is_named(reply))
            })
        })
    }

    /// Whether the calls of `run`, made by a test, come to a world of which the law asks its claim, and that is what it is in
    /// the law, with the one before the choice at `last` as that before the step.
    fn goes_so(
        &self,
        ctx: &Ctx<'_>,
        law: &Law<'_>,
        (run, last): (&TraceRun, usize),
        asks: &Asks<'_>,
        how: &How,
    ) -> bool {
        if dropped(run).is_some() {
            // The first calls to the outside get no answer: nothing else may stand between two of the run.
            let is_said = |(choice, made, beside): (&Choice, std::ops::Range<usize>, &Beside)| {
                (choice.call().is_some() || made.is_empty()) && beside.ties.is_empty()
            };
            return run.after.turns().all(is_said) && run.worlds.last().is_none_or(|w| w.flight.ready() == 0);
        }
        let Some([before, after]) = replays::as_a_test(ctx, law, run, last) else { return false };
        let world = |world: World| Value::World(Rc::new(Snapshot { world, index: 0 }));
        let here: Vec<Value> = match asks.env.get(asks.param) {
            Some(Value::Step(step)) => {
                let broke = Step { before: world(before), after: world(after), ..(**step).clone() };
                let is_replaced = matches!(&step.event, Value::Event(e) if e.rule().is_some_and(|r| !self.names(r)));
                let calls = run.after.turns().skip(last).filter(|(choice, ..)| choice.call().is_some());
                let calls = calls.filter_map(|(_, made, _)| run.steps.get(made)?.first());
                // The test makes no call of that name, so what the law asks of its own calls is what decides.
                let made = calls.map(|(e, reply)| (Value::Event(Rc::clone(e)), reply.clone()));
                let made = made.map(|(event, reply)| Step { event, reply, ..broke.clone() });
                let steps: Vec<Step> = if is_replaced { made.collect() } else { vec![broke.clone()] };
                steps.into_iter().map(|step| Value::Step(Rc::new(step))).collect()
            }
            _ => vec![world(after)],
        };
        let is_so = |here: Value| {
            let mut env = asks.env.clone();
            env.push(asks.param, here);
            let Ok(mut it) = ctx.interp() else { return false };
            let mut says = |e: &Expr| ctx.watched.by.apart(|| it.eval_in(&mut env, e));
            let is_asked = asks.when.iter().all(|when| matches!(says(when), Ok(Value::Bool(true))));
            let answer = says(asks.body);
            match how {
                _ if !is_asked => false,
                How::False => matches!(answer, Ok(Value::Bool(false))),
                How::Stopped(_) => !matches!(answer, Ok(Value::Bool(_))),
            }
        };
        !here.is_empty() && here.into_iter().all(is_so)
    }

    /// Those of each choice.
    fn lines(&self, part: &Part, steps: &[(Rc<Event>, Value)], names: &mut Names) -> Vec<Vec<String>> {
        let shown = choices(self.p, part, steps, |what, event, reply| self.step(what, event, reply, names));
        let lines = |shown: Shown| shown.lines.iter().flat_map(|step| step.lines()).map(str::to_string).collect();
        shown.into_iter().map(lines).collect()
    }

    /// The `i`-th argument of a call that lends it, `mut at1`, and the `var` of that name, which holds `v`.
    fn lent(&self, event: &Event, i: usize, v: &Value, number: usize) -> Option<(String, String)> {
        let rule = self.p.rule(event.rule()?);
        let param = rule.params.get(i)?;
        let how = lends(param.mode)?;
        let name = self.free(format!("{}{number}", param.name));
        // Another module may have no name for the type.
        let ty = written_type(self.p, param).filter(|_| rule.info.module == self.module);
        let ty = ty.map_or_else(String::new, |ty| format!(": {}", ty.trim_start_matches(how)));
        let labels = self.p.labels_of_param(param);
        let made = format!("var {name}{ty} = {};", show_in(self.p, labels, v, self.module));
        Some((format!("{how}{name}"), made))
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

    /// Whether a test could ask what `law` does of `run`, in words that nobody writes here: of the whole trace, of a call
    /// or its reply. The run is calls alone, each done with before the next, nothing after it decides, and the module has
    /// a name for each state that the law looks at.
    fn could_ask(&self, ctx: &Ctx<'_>, law: &Law<'_>, run: &TraceRun, last: usize) -> bool {
        let mut are_named = true;
        walk_expr(self.p, &law.decl.body, &mut |e| are_named &= self.state(e).is_none_or(|(_, here)| here.is_some()));
        are_named
            && law.moves.ahead.is_none()
            && run.after.choices().iter().all(|c| c.call().is_some())
            && run.worlds.last().is_none_or(|w| w.flight.ready() == 0)
            && dropped(run).is_none()
            && self.can_write(run)
            && replays::as_a_test(ctx, law, run, last).is_some()
    }

    /// What `law` asks, where that is of each step or of each state, as `run` breaks it.
    fn asks(&self, ctx: &Ctx<'_>, law: &Law<'_>, run: &TraceRun, others: &Others, how: &How) -> Option<Asks<'p>> {
        let asked = asks_each(self.p, self.p.law(law.id))?;
        let [(part, asks)] = asked.as_slice() else { return None };
        let ([param], LambdaBody::Expr(body)) = (&asks.params[..], &asks.body) else { return None };
        let mut env = Env::default();
        let trace = run.trace();
        let here = match part {
            laws::Part::Steps => trace.steps.last()?.clone(),
            laws::Part::States => trace.states.last()?.clone(),
        };
        env.push(*param, here);
        for x in &law.decl.params {
            others.iter().filter(|(name, _)| x.name == *name).for_each(|(_, v)| env.push(x.name, v.clone()));
        }
        self.asked(ctx, law, (*part, *param), body, how, env)
    }

    /// `w.held <= 3` as `held <= 3`, and `s.after.n == s.before.n` as `n == before_n`. Of `p implies q` only `q` when
    /// `p` speaks of the call or its reply and the law is false here, so `p` holds. One that has no answer may have
    /// stopped in `p`. What asks nothing beside the rest is left out: in a law over a trace it is a word too many, and an
    /// `assert` that has it is refused. `env`: what the names of the law are there; what `p` binds they are with it.
    fn asked(
        &self,
        ctx: &Ctx<'_>,
        law: &Law<'_>,
        of: (laws::Part, Name),
        mut body: &'p Expr,
        how: &How,
        mut env: Env,
    ) -> Option<Asks<'p>> {
        let (mut it, mut left_out) = (ctx.interp().ok()?, Vec::new());
        while let ExprKind::Binary(BinOp::Implies, when, then) = &body.kind {
            if self.reads(of, when, &[]).is_some() || !matches!(how, How::False) {
                break;
            }
            let holds = ctx.watched.by.apart(|| it.eval_in(&mut env, when));
            matches!(holds, Ok(Value::Bool(true))).then_some(())?;
            left_out.push(&**when);
            body = &**then;
        }
        let its = Settles { p: self.p, typed: &self.program.typed, params: &law.decl.params, this: None };
        let (claim, reads) = self.claim(of, body, &its.cuts(body))?;
        let named = |(name, at): &(Name, &Expr)| Some(self.said(law, *name, at, env.get(*name)?));
        let lets = reads.names.iter().filter_map(named).collect::<Option<_>>()?;
        Some(Asks { before: reads.before, lets, claim, body, when: left_out, param: of.1, env })
    }

    /// `let by: Id[User] = Id(3);`, for a name of the law that is `v` where it breaks. `None`: the module has no name for
    /// its type, and the text of the value alone does not say it.
    fn said(&self, law: &Law<'_>, name: Name, at: &Expr, v: &Value) -> Option<String> {
        let param = law.decl.params.iter().find(|x| x.name == name);
        let (ty, labels) = match param {
            Some(x) => (written_type(self.p, x).map(str::to_string), self.p.labels_of_param(x)),
            None => {
                let ty = self.program.typed.ty(at)?;
                let ty = if says_its_type(ty) { None } else { Some(self.type_here(ty)?) };
                (ty, self.program.labels.at(at.span))
            }
        };
        is_named(self.p, v, self.module).then_some(())?;
        let ty = ty.map_or_else(String::new, |ty| format!(": {ty}"));
        Some(format!("let {name}{ty} = {};", show_in(self.p, labels, v, self.module)))
    }

    /// The type as this module writes it.
    fn type_here(&self, ty: &Type) -> Option<String> {
        self.has_names(ty).then(|| ty.text(self.p))
    }

    fn has_names(&self, ty: &Type) -> bool {
        match ty {
            Type::Named(t, args) => {
                let is_plain =
                    self.p.name_in(self.module, DeclRef::Type(*t)).as_ref() == Some(&self.p.ty(*t).info.name);
                is_plain && args.iter().all(|a| if let TypeArg::Ty(t) = a { self.has_names(t) } else { true })
            }
            Type::Id(t) | Type::Option(t) | Type::List(t) | Type::Set(t) => self.has_names(t),
            Type::Map(k, v) => self.has_names(k) && self.has_names(v),
            Type::Tuple(ts) => ts.iter().all(|t| self.has_names(t)),
            Type::Int(_) | Type::Float(_) | Type::Decimal(..) | Type::Word(_) | Type::Brand(_) => true,
            _ => says_its_type(ty),
        }
    }

    /// What `claim` reads of `param`, each place with the name it has in a test, but for what `gone` leaves out. `None`
    /// where that is not only states.
    fn reads(&self, (part, param): (laws::Part, Name), claim: &'p Expr, gone: &[Span]) -> Option<Reads<'p>> {
        let (mut mentions, mut reads) = (0, Reads::default());
        walk_expr(self.p, claim, &mut |e| {
            if gone.iter().any(|gone| gone.lo <= e.span.lo && e.span.hi <= gone.hi) {
                return;
            }
            mentions += usize::from(is_local(e, &param));
            if let ExprKind::Local(name) = &e.kind
                && !is_local(e, &param)
                && reads.names.iter().all(|(known, _)| known != name)
            {
                reads.names.push((*name, e));
            }
            let ExprKind::Prop { recv, name } = &e.kind else { return };
            let world = match (&recv.kind, part) {
                (_, laws::Part::States) if is_local(recv, &param) => "after",
                (ExprKind::Prop { recv, name }, laws::Part::Steps) if is_local(recv, &param) => name.as_str(),
                _ => return,
            };
            let Some((s, Some(here))) = self.state(e) else { return };
            match world {
                "after" => reads.places.push((e.span, here)),
                "before" => {
                    let before = self.before(name);
                    reads.places.push((e.span, before.clone()));
                    reads.compares.insert(s);
                    reads.before.insert(before, here);
                }
                _ => {}
            }
        });
        // Two modules may have a state of one name.
        let is_one_each = reads.compares.len() == reads.before.len();
        (is_one_each && reads.places.len() >= mentions).then_some(reads)
    }

    /// The state that `e` is in a world, `w.held`, and what this module calls it.
    fn state(&self, e: &Expr) -> Option<(StateId, Option<String>)> {
        let Some(Member::WorldState(s)) = self.program.typed.member(e) else { return None };
        Some((*s, self.p.name_in(self.module, DeclRef::State(*s))))
    }

    /// The text of `claim` in a test, with what it reads.
    fn claim(&self, of: (laws::Part, Name), claim: &'p Expr, cuts: &[Cut]) -> Option<(String, Reads<'p>)> {
        let sides = |c: &Cut| [Span { hi: c.kept.lo, ..c.whole }, Span { lo: c.kept.hi, ..c.whole }];
        let gone: Vec<Span> = cuts.iter().flat_map(sides).collect();
        let mut reads = self.reads(of, claim, &gone)?;
        let mut places = std::mem::take(&mut reads.places);
        for c in cuts {
            let marks = if c.grouped { ["(", ")"] } else { ["", ""] };
            places.extend(sides(c).into_iter().zip(marks).map(|(side, mark)| (side, mark.to_string())));
        }
        let mut text = self.p.snippet(claim.span).to_string();
        // Those of a cut in another one that begin at one place are empty, but for that of the inner one.
        places.sort_by_key(|(at, _)| (std::cmp::Reverse(at.lo), std::cmp::Reverse(at.hi)));
        for (at, name) in places {
            text.replace_range((at.lo - claim.span.lo) as usize..(at.hi - claim.span.lo) as usize, &name);
        }
        // A comment would take the rest of the line with it. What stands on one line has none.
        let one_line = !text.contains('\n') || !text.contains("//");
        let claim = text.lines().map(str::trim).filter(|line| !line.is_empty()).collect::<Vec<_>>().join(" ");
        one_line.then(|| (claim.trim().to_string(), reads))
    }
}
