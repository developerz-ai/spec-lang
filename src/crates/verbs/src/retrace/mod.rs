//! `retrace`: the calls that a printed app wrote down, made again in the interpreter: where the app replied something
//! else than the program does, and which law its calls break.
//!
//! | Module | Holds |
//! |---|---|
//! | `log` | the lines of a log |
//! | `stored` | a value as an app writes it |
//! | `kept` | the store as an app writes it, and its hash, call after call |
//! | `step` | a call that was made, and made once more |
//! | `laws` | the laws, asked of what was called |
//! | `unshown` | why no line says what is in a store |
//! | `tell` | the answer as text and JSON |
//!
//! What the program does is what it means, so a reply that differs is a mistake of the app: of a printer, a runtime, or a
//! build of another program. A law that breaks is a mistake of the program that no run of `test` came to.

mod kept;
mod laws;
mod log;
mod step;
mod stored;
mod tell;
#[cfg(test)]
mod tests;
mod unshown;

pub use tell::Verdict;

use crate::diff::{Answer, Called};
use crate::edit::Request;
use crate::gave::{EACH, Gave, made};
use crate::pin::{Pin, Teller, only};
use crate::{Loaded, Overlay, Project, called, rows};
use kept::Kept;
use log::{Call, Line};
use spec_lang_cache::Store;
use spec_lang_diag::Diag;
use spec_lang_engine::{Halt, Interp, Value, World};
use spec_lang_ir::{DeclRef, Program, RuleId, StateId, Ty};
use spec_lang_testing::{Allowance, Config, Sampler};
use spec_lang_types::{Checked, Type};
use spec_lang_wire::{Json, Object};
use spec_lang_world::Digest;
use std::collections::BTreeMap;
use step::Step;

/// The most calls before one that are told with it, and tried without.
const LED: usize = 100;

/// What came of the calls of a log.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Retraced {
    /// How many calls it has, and how many of them were made again.
    pub calls: usize,
    pub made: usize,
    pub differs: Vec<Differs>,
    /// How many laws were asked of the calls; the others compare two runs, speak of values, or begin somewhere else.
    pub laws: usize,
    pub unasked: usize,
    pub broken: Vec<Broken>,
    /// Where the calls could not be followed any more, up to the next line that says what the store was.
    pub gaps: Vec<Gap>,
    /// The last line has no end: it was not read.
    pub cut: bool,
    /// The laws were not asked of all the calls: that took too long.
    pub ran_out: bool,
}

/// A call to which the app replied something else than the program does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Differs {
    pub line: usize,
    /// `board.done(7)`.
    pub call: String,
    pub app: String,
    pub program: String,
    /// The test that says what the program does, which passes; `None` where none can, or an earlier call of the rule has
    /// one.
    pub test: Option<Request>,
}

/// A law that is false of what the log says was done.
#[derive(Clone, Debug, PartialEq)]
pub struct Broken {
    pub law: String,
    pub line: usize,
    /// The call after which it is false; `None` where it is false of the store of that line.
    pub call: Option<String>,
    /// With the calls that break it, as few as they get, and the test to paste.
    pub diag: Option<Diag>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gap {
    pub line: usize,
    pub why: String,
    /// How many calls from there on were not made.
    pub calls: usize,
}

/// Calls that followed each other, all of them made again.
struct Stretch {
    /// Of the line that says what the store was before them.
    line: Option<usize>,
    /// They begin where the program does.
    at_first: bool,
    /// `None`: they begin where the stretch before this one ended.
    start: Option<World>,
    steps: Vec<Step>,
}

/// As few of `all`, in their order, as are `enough`: all of them are.
fn fewest<T: Copy>(mut all: Vec<T>, mut enough: impl FnMut(&[T]) -> bool) -> Vec<T> {
    let mut size = all.len();
    while size > 0 {
        let mut at = 0;
        while at < all.len() {
            let end = (at + size).min(all.len());
            let without: Vec<T> = all.iter().take(at).chain(all.iter().skip(end)).copied().collect();
            if enough(&without) { all = without } else { at = end }
        }
        size /= 2;
    }
    all
}

/// Make the calls of the log `text` again. The error says which line is none.
pub fn retrace(project: &Project, loaded: &Loaded<Checked>, text: &str, config: Config) -> Result<Retraced, String> {
    let (lines, cut) = log::read(text)?;
    let steps = Allowance { together: u64::MAX, each: EACH };
    let sampler = Sampler::new(&loaded.program, config, steps);
    let it = sampler.interp().map_err(|d| format!("the program has no initial world: {}", d.message))?;
    let calls = lines.iter().filter(|(_, line)| matches!(line, Line::Call(_))).count();
    let store = Store::Off;
    let teller = Teller { project, program: &loaded.program.prog, config: Config { jobs: 1, ..config }, store: &store };
    let fresh = it.fork();
    let mut walk = Walk {
        loaded,
        p: &loaded.program.prog,
        teller,
        told: BTreeMap::new(),
        initial: it.world.clone(),
        it,
        store: None,
        lost: false,
        unshown: Unshown::No,
        stretches: Vec::new(),
        marks: Vec::new(),
        out: Retraced { calls, cut, ..Retraced::default() },
    };
    for (n, line) in &lines {
        walk.follow(*n, line);
    }
    // Nobody has called since a line that had a store and did not show it.
    walk.never_shown();
    let Walk { stretches, out, .. } = walk;
    let laws::Asked { asked, unasked, broken, ran_out } = laws::ask(loaded, &sampler, fresh, &stretches, config);
    Ok(Retraced { laws: asked, unasked, broken, ran_out, ..out })
}

/// Whether a line had a store and did not show it, and the calls since then cannot be followed.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Unshown {
    No,
    /// This line, and nothing has been said of it yet.
    At(usize),
    Told,
}

struct Walk<'p> {
    loaded: &'p Loaded<Checked>,
    p: &'p Program,
    teller: Teller<'p>,
    /// The rules of which a test says something, each with its name.
    told: BTreeMap<RuleId, String>,
    it: Interp<'p>,
    initial: World,
    /// Once a line has said what is in it.
    store: Option<Kept>,
    /// Nobody knows what the store holds.
    lost: bool,
    unshown: Unshown,
    stretches: Vec<Stretch>,
    /// Worlds of the last stretch in which the test of a call can begin, each behind so many calls of it.
    marks: Vec<(usize, World)>,
    out: Retraced,
}

impl<'p> Walk<'p> {
    fn follow(&mut self, line: usize, of: &Line) {
        let came = match of {
            Line::World(None) => {
                self.lost = true;
                // The calls behind it are in the gap that is there, if it is one for this.
                if self.unshown == Unshown::No {
                    self.unshown = Unshown::At(line);
                }
                return;
            }
            Line::World(Some(world)) => self.begin(line, world),
            Line::Call(call) if self.lost && !call.from.as_ref().is_some_and(|from| self.is_next(from)) => {
                self.never_shown();
                if let Some(gap) = self.out.gaps.last_mut() {
                    gap.calls += 1;
                }
                return;
            }
            Line::Call(call) => {
                self.unshown = Unshown::No;
                if std::mem::take(&mut self.lost) {
                    // What was not made changed nothing: the store is the one that is known.
                    self.stretches.push(self.stretch(None));
                }
                self.call(line, call)
            }
        };
        if let Err(why) = came {
            self.lost = true;
            let calls = usize::from(matches!(of, Line::Call(_)));
            self.out.gaps.push(Gap { line, why, calls });
        }
    }

    /// Says why nobody knows what the store holds, once for the line that did not.
    fn never_shown(&mut self) {
        if let Unshown::At(line) = self.unshown {
            self.unshown = Unshown::Told;
            self.out.gaps.push(Gap { line, why: unshown::why(self.p), calls: 0 });
        }
    }

    /// The world is that of a store.
    fn begin(&mut self, line: usize, store: &Object) -> Result<(), String> {
        if store.get("version") != Some(&Json::Int(1)) {
            return Err("the store is not of version 1".into());
        }
        if store.get("kernel").is_some() {
            return Err("something waits in the app, and its log does not say when that ran".into());
        }
        let mut world = self.initial.clone();
        let mut keys = Vec::new();
        for (key, json) in store.iter().filter(|(key, _)| *key != "version") {
            let s = self.state(key).ok_or_else(|| format!("the program has no state `{key}`"))?;
            let value = stored::decode(self.p, &self.p.state(s).ty, json).map_err(|why| format!("`{key}`: {why}"))?;
            if let Some(slot) = world.states.get_mut(s.index()) {
                *slot = value;
            }
            keys.push((s, key));
        }
        self.store = Some(Kept::new(self.p, &keys, &world.states));
        (self.it.world, self.lost, self.unshown) = (world, false, Unshown::No);
        self.stretches.push(self.stretch(Some(line)));
        Ok(())
    }

    /// One that begins now.
    fn stretch(&self, line: Option<usize>) -> Stretch {
        let world = &self.it.world;
        let start = (line.is_some() || self.stretches.is_empty()).then(|| world.clone());
        Stretch { line, at_first: world.states == self.initial.states, start, steps: Vec::new() }
    }

    /// Keeps the world for the calls to come, and lets go of what is too far behind the next one.
    fn mark(&mut self) {
        let calls = self.stretches.last().map_or(0, |stretch| stretch.steps.len());
        if calls == 0 {
            self.marks.clear();
        }
        if calls.is_multiple_of(LED / 2) {
            self.marks.push((calls, self.it.world.clone()));
        }
        self.marks.retain(|(behind, _)| behind + LED >= calls);
    }

    /// The state with this key: its name where no other has it, else its whole one.
    fn state(&self, key: &str) -> Option<StateId> {
        let all = || (0..).map(StateId).zip(&self.p.states);
        let mut named = all().filter(|(_, s)| s.info.name == key);
        let whole = || all().find(|(_, s)| self.p.qualified(&s.info) == key);
        let one = named.next().filter(|_| named.next().is_none());
        one.or_else(whole).map(|(s, _)| s)
    }

    /// Whether the call read the store that the program has now.
    fn is_next(&mut self, from: &str) -> bool {
        let no_file = from == Digest::default().to_string();
        match &mut self.store {
            _ if no_file => self.it.world.states == self.initial.states,
            Some(store) => store.hash(self.p, &self.it.world.states).is_some_and(|hash| hash.to_string() == from),
            None => false,
        }
    }

    fn call(&mut self, line: usize, call: &Call) -> Result<(), String> {
        if call.from.as_ref().is_some_and(|from| !self.is_next(from)) {
            return Err(match (&self.store, self.stretches.last()) {
                (None, None) => {
                    "no line says what the store was that this call read: the log has lost its first lines".into()
                }
                _ => "the app read another store here than the program has: calls are missing before it, or the app \
                      wrote something else"
                    .into(),
            });
        }
        let Ok(to @ DeclRef::Rule(rule)) = called::decl(self.p, &call.rule) else {
            return Err(format!("the program has no rule `{}`", call.rule));
        };
        let (p, decl) = (self.p, self.p.rule(rule));
        let result = self.result(rule).ok_or_else(|| format!("no store holds what `{}` replies", call.rule))?;
        if let Some(name) = call.hidden.iter().find(|name| *name != "reply") {
            return Err(format!("the argument `{name}` is not shown"));
        }
        let mut given = Vec::new();
        for x in &decl.params {
            given.push(match call.args.get(&x.name) {
                Some(json) => Some(stored::decode(p, &x.ty, json).map_err(|why| format!("`{}`: {why}", x.name))?),
                None if x.default.is_some() => None,
                None => return Err(format!("no argument `{}`", x.name)),
            });
        }
        if self.stretches.is_empty() {
            self.stretches.push(self.stretch(None));
        }
        if let Some(at) = call.at {
            self.it.world.now = at.max(self.it.world.now);
        }
        self.mark();
        // One that was left out is what its default gives here and now.
        let before = self.it.world.clone();
        let bound = match self.it.bind(p.info(to), &decl.params, given.clone()) {
            Ok(bound) => bound,
            // A default that failed is what the app has answered. It is no call, so no law hears of it, and changed nothing.
            Err(Halt::Fail(f)) => {
                self.it.world = before;
                self.out.made += 1;
                if let Some((app, program)) = self.apart(rule, &result, call, &Gave::Refused(f)) {
                    let shown = rows::args(p, decl.info.module, &decl.params, given.iter().map(Option::as_ref));
                    let call = format!("{}({shown})", decl.info.name);
                    self.out.differs.push(Differs { line, call, app, program, test: None });
                }
                return Ok(());
            }
            Err(Halt::Fatal(d)) => return Err(format!("the program does not take this: {}", d.message)),
            Err(_) => return Err("the program does not take this".into()),
        };
        let args: Vec<Value> = decl.params.iter().filter_map(|x| bound.get(x.name).cloned()).collect();
        let shown = rows::args(p, decl.info.module, &decl.params, args.iter().map(Some));
        let shown = format!("{}({shown})", decl.info.name);
        let step = Step::here(&self.it.world, line, shown, rule, args);
        let gave = step.again(&mut self.it).ok_or_else(|| format!("nobody calls `{}`", call.rule))?;
        self.out.made += 1;
        if let Some((app, program)) = self.apart(rule, &result, call, &gave) {
            let test = self.test(&step, &gave);
            self.out.differs.push(Differs { line, call: step.call.clone(), app, program, test });
        }
        if let Some(stretch) = self.stretches.last_mut() {
            stretch.steps.push(step);
        }
        match gave {
            Gave::Stopped(d) => Err(format!("the program stops here: {}", d.message)),
            Gave::NoEnd => Err("the program comes to no end here".into()),
            _ => Ok(()),
        }
    }

    /// The type of what a rule replies, also where nobody wrote it.
    fn result(&self, rule: RuleId) -> Option<Ty> {
        let inferred =
            || self.loaded.program.typed.results.get(&DeclRef::Rule(rule)).map_or(Some(Ty::Unit), Type::written);
        self.p.rule(rule).result.clone().or_else(inferred)
    }

    /// What the app replied and what the program does, where that is not the same.
    fn apart(&self, rule: RuleId, result: &Ty, call: &Call, gave: &Gave) -> Option<(String, String)> {
        let labels = crate::gave::labels(&self.loaded.program, DeclRef::Rule(rule));
        let program = gave.text(self.p, labels);
        match (&call.gave, gave) {
            (log::Gave::Hidden, _) => None,
            (log::Gave::Fails(name), Gave::Refused(f)) if f.name == *name => None,
            (log::Gave::Fails(name), _) => Some((format!("fail {name}"), program)),
            (log::Gave::Ok(json), Gave::Ok(v)) => match stored::decode(self.p, result, json) {
                Ok(app) if app == *v => None,
                Ok(app) => Some((Gave::Ok(app).text(self.p, labels), program)),
                // No store holds what the program gives, so no log says what the app gave.
                Err(_) if stored::encode(self.p, result, v).is_none() => None,
                Err(_) => Some((json.to_string(), program)),
            },
            (log::Gave::Ok(json), _) => {
                Some((if *json == Json::Null { "ok".into() } else { json.to_string() }, program))
            }
        }
    }

    /// The test that says what the program gives, with as few of the calls before it as lead there. One for each rule:
    /// what is wrong with one is often wrong in every call of it.
    fn test(&mut self, made_now: &Step, gave: &Gave) -> Option<Request> {
        let (rule, now) = (made_now.rule, made_now.now);
        if self.told.contains_key(&rule) {
            return None;
        }
        let (behind, start) = self.marks.first()?;
        let labels = crate::gave::labels(&self.loaded.program, DeclRef::Rule(rule));
        let wanted = gave.text(self.p, labels);
        let led: Vec<&Step> = self.stretches.last()?.steps.iter().skip(*behind).collect();
        let gives = |led: &[&Step]| {
            let mut it = self.it.fork();
            it.world = start.clone();
            for step in led {
                it.world.now = step.now;
                made(&mut it, DeclRef::Rule(step.rule), step.args.iter().cloned().map(Some).collect())?;
            }
            it.world.now = now;
            let gave = made(&mut it, DeclRef::Rule(rule), made_now.args.iter().cloned().map(Some).collect())?;
            Some(gave.text(self.p, labels))
        };
        let led = fewest(led, |led| gives(led).as_ref() == Some(&wanted));
        let of = |rule: RuleId, args: &[Value]| Called {
            to: DeclRef::Rule(rule),
            args: args.iter().cloned().map(Some).collect(),
        };
        let answer = Answer {
            given: Vec::new(),
            initial: self.initial.clone(),
            world: (start.states != self.initial.states).then(|| start.clone()),
            before: led.iter().map(|step| of(step.rule, &step.args)).collect(),
            now,
            call: of(rule, &made_now.args),
            gave: gave.clone(),
            is_alike: false,
            left: Vec::new(),
        };
        let pin = Pin::of(&self.loaded.program, &answer);
        let pinned = (!pin.hides()).then(|| pin.write())??;
        self.teller.told(&Overlay::new(), &pinned).ok()?;
        let name = self.teller.free(pinned.name(), &self.told.values().cloned().collect());
        let test = only(pinned.edit(&name));
        self.told.insert(rule, name);
        Some(test)
    }
}
