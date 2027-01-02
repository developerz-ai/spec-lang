//! One question put to both programs, and what each answers.

use super::carry::{Lost, Shapes};
use super::pair::{Pairs, Which, matched, params};
use crate::gave::{self, EACH, Gave, Kind, halted, made};
use spec_lang_diag::Diag;
use spec_lang_engine::display::{show_as, show_param};
use spec_lang_engine::watch::Allowance;
use spec_lang_engine::{Event, Interp, Value, World};
use spec_lang_ident::DeclEntry;
use spec_lang_ir::*;
use spec_lang_testing::{Config, Made, Sampler, examples};
use spec_lang_types::Checked;
use spec_lang_world::Rng;
use std::collections::BTreeMap;
use std::rc::Rc;

/// A side that has no end within its steps says something only when the other took less than one in so many of them.
const LONGER: u64 = 20;

/// The evaluation steps one side may take for one question.
pub(super) const STEPS: Allowance = Allowance { together: u64::MAX, each: EACH };

/// The evaluation steps after which no more is asked about one declaration, nor to make one witness smaller. Only a
/// question that never ends comes near [`STEPS`], and a few dozen of those say it as well as four hundred.
pub(super) const ENOUGH: u64 = 5_000_000;

/// A call of a `fn` or a rule of one program.
#[derive(Clone, Debug)]
pub(super) struct Call {
    pub(super) to: DeclRef,
    /// `None` where it takes its default.
    pub(super) args: Vec<Option<Value>>,
}

/// A question, in the values of one of the programs.
#[derive(Clone, Debug)]
pub(super) struct Case {
    pub(super) side: Which,
    /// The pretends that answer in place of those that do so unasked, each with what it is told.
    pub(super) given: Vec<Call>,
    /// The world it starts in; `None`: the initial one of each program.
    pub(super) world: Option<World>,
    /// What both do first. The worlds must be alike after it.
    pub(super) before: Vec<Call>,
    /// The time when a call is asked for, in nanoseconds since the world began; what is done before is done at its start.
    pub(super) now: i128,
    pub(super) asks: Asks,
}

#[derive(Clone, Debug)]
pub(super) enum Asks {
    Call(Call),
    /// What a law says of the trace of these calls, with these other parameters.
    Law {
        law: LawId,
        calls: Vec<Call>,
        others: Vec<Option<Value>>,
    },
}

/// Where something stands that is not alike, as the new program calls it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Spot {
    State(StateId),
    /// The values of this type that somebody owns.
    Owned(TypeId),
    /// What the pretend of a handler keeps.
    Sent(HandlerId),
}

/// Something of the two worlds after a call that is not alike.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Differs {
    pub(super) spot: Spot,
    /// Those of the place.
    pub(super) labels: LabelSet,
    /// Of a map: the key of the one entry it is about, in each program that has it.
    pub(super) keys: [Option<Value>; 2],
    pub(super) values: [Option<Value>; 2],
    pub(super) what: String,
    pub(super) old: String,
    pub(super) new: String,
}

/// Both sides of a question on which the programs come apart.
#[derive(Clone, Debug)]
pub(super) struct Apart {
    pub(super) gave: [Gave; 2],
    /// The world before the call, of the new program.
    pub(super) world: World,
    pub(super) differs: Vec<Differs>,
}

impl Apart {
    pub(super) fn kinds(&self) -> [Kind; 2] {
        [self.gave[0].kind(), self.gave[1].kind()]
    }
}

pub(super) enum Asked {
    Apart(Box<Apart>),
    Same,
    /// It says nothing, and why.
    Nothing(String),
}

/// The state of a pretend that both programs have: the pretend and the place in it, on each side.
struct Sent {
    name: String,
    /// Those that either side has written on it.
    labels: LabelSet,
    at: [(PretendId, usize); 2],
}

/// For each parameter there, the one here; `None` where it takes its default.
type Places = Vec<Option<usize>>;

/// The two programs, each ready to run, on one thread.
pub(super) struct Duo<'p> {
    pub(super) pairs: &'p Pairs<'p>,
    pub(super) shapes: Shapes<'p>,
    pub(super) samplers: [Sampler<'p>; 2],
    pub(super) checked: [&'p Checked; 2],
    /// How the arguments of a `fn`, rule or law of one program go to the other: why not, when they cannot.
    places: [BTreeMap<DeclRef, Result<Places, Lost>>; 2],
    sent: Vec<Sent>,
}

impl<'p> Duo<'p> {
    pub(super) fn of(pairs: &'p Pairs<'p>, checked: [&'p Checked; 2], cfg: Config) -> Result<Self, Diag> {
        let samplers = checked.map(|p| Sampler::new(p, cfg, STEPS));
        let mut its = [samplers[0].interp()?, samplers[1].interp()?];
        let shapes = Shapes::of(pairs, &mut its);
        let mut places = [BTreeMap::new(), BTreeMap::new()];
        let [old, new] = pairs.programs;
        for [a, b] in pairs.all() {
            if let (Some(x), Some(y)) = (drawn_of(old, a), drawn_of(new, b)) {
                let same = matched(&params(old, &x), &params(new, &y));
                let turned: Vec<(usize, usize)> = same.iter().map(|(i, j)| (*j, *i)).collect();
                let there = places_of(&y, &same);
                // What every caller has to say now, no question to both can say.
                places[1].insert(b, there.clone().and_then(|_| places_of(&x, &turned)));
                places[0].insert(a, there);
            }
        }
        Ok(Duo { pairs, shapes, samplers, checked, places, sent: sent(pairs) })
    }

    /// The calls of `d` that the examples of `side` make: whatever the two programs do differently in one of them, they do
    /// at a call of something that changed. An example that both have makes the same calls up to there, so it is run only
    /// on the old side.
    pub(super) fn examples(&self, side: Which, d: DeclRef, cfg: Config) -> Vec<Made> {
        let [old, index] = [Which::Old, side].map(|w| &self.pairs.indexes[w.i()]);
        let is_known = |e: &DeclEntry| side == Which::New && old.by_id(&e.id).is_some_and(|was| was.body == e.body);
        let mut leaning = index.leaning_on(d);
        leaning.retain(|check| !index.get(*check).is_some_and(is_known));
        // One scripted run may be long.
        let steps = Allowance { together: ENOUGH, each: ENOUGH };
        examples(self.checked[side.i()], cfg, steps, &[d].into(), |check| leaning.contains(&check))
    }

    /// The evaluation steps that its questions took so far.
    pub(super) fn spent(&self) -> u64 {
        self.samplers.iter().map(Sampler::spent).sum()
    }

    /// Put `case` to both.
    pub(super) fn ask(&self, case: &Case) -> Asked {
        self.asked(case).map_or_else(|why| Asked::Nothing(why.0), |(asked, _)| asked)
    }

    /// The same, and each program as it is after it.
    pub(super) fn asked(&self, case: &Case) -> Result<(Asked, [Interp<'p>; 2]), Lost> {
        let mut its = [self.interp(Which::Old)?, self.interp(Which::New)?];
        let asked = self.put(case, &mut its)?;
        Ok((asked, its))
    }

    fn put(&self, case: &Case, its: &mut [Interp<'p>; 2]) -> Result<Asked, Lost> {
        for call in &case.given {
            for which in Which::BOTH {
                self.install(&mut its[which.i()], which, case.side, call)?;
            }
        }
        if let Some(world) = &case.world {
            self.start(case, world, its)?;
        }
        for call in &case.before {
            for which in Which::BOTH {
                let gave = self.call(&mut its[which.i()], which, case.side, call)?;
                if gave.is_silent() {
                    return Ok(Asked::Nothing(self.text(which, LabelSet::NONE, &gave)));
                }
            }
        }
        if !case.before.is_empty() && !self.differs(its)?.is_empty() {
            return Ok(Asked::Nothing("the worlds differ before it is asked".into()));
        }
        its.iter_mut().for_each(|it| it.world.now = case.now);
        match &case.asks {
            Asks::Call(call) => self.shapes.leaving_out(|| self.called(its, case.side, call)),
            Asks::Law { law, calls, others } => self.law(case.side, *law, calls, others, its),
        }
    }

    /// Make one call in both, from worlds that are alike, and leave them where it does.
    pub(super) fn both(&self, its: &mut [Interp<'p>; 2], side: Which, call: &Call) -> Asked {
        self.called(its, side, call).unwrap_or_else(|why| Asked::Nothing(why.0))
    }

    fn called(&self, its: &mut [Interp<'p>; 2], side: Which, call: &Call) -> Result<Asked, Lost> {
        let world = its[1].world.clone();
        let full = its.each_ref().map(Interp::steps_left);
        let gave = [self.call(&mut its[0], Which::Old, side, call)?, self.call(&mut its[1], Which::New, side, call)?];
        let took = [full[0] - its[0].steps_left(), full[1] - its[1].steps_left()];
        self.compare(gave, took, its, world)
    }

    /// Let a pretend of `side` answer from here on.
    pub(super) fn install(&self, it: &mut Interp<'p>, which: Which, side: Which, call: &Call) -> Result<(), Lost> {
        let (DeclRef::Pretend(pretend), args) = self.args(which, side, call)? else {
            return Err(Lost("nothing of it answers".into()));
        };
        it.install(pretend, args).map_err(|h| Lost(self.text(which, LabelSet::NONE, &halted(it, h))))
    }

    /// The worlds of `case` as each side has it: of its types, and one that no law of the program rules out.
    fn start(&self, case: &Case, world: &World, its: &mut [Interp<'p>; 2]) -> Result<(), Lost> {
        let there = case.side.other();
        let at_first = its.each_ref().map(|it| it.world.clone());
        let carry = || self.shapes.world(case.side, world, &at_first);
        let is_law = matches!(case.asks, Asks::Law { .. });
        let carried = if is_law { carry() } else { self.shapes.leaving_out(carry) }?;
        for (which, world) in [(case.side, world.clone()), (there, carried)] {
            let p = self.pairs.program(which);
            let it = &mut its[which.i()];
            for (s, v) in p.states.iter().zip(&world.states) {
                if !matches!(it.conform_whole(v, &s.ty), Ok(None)) {
                    return Err(Lost(format!("a world that has no `{}` of its type", s.info.name)));
                }
            }
            let is_any = self.pairs.asks_of_any(is_law);
            if !is_any && !self.samplers[which.i()].allows(&world, &mut Rng::new(0)).map_err(why)? {
                return Err(Lost("a law rules the world out".into()));
            }
            it.world = world;
        }
        Ok(())
    }

    pub(super) fn interp(&self, which: Which) -> Result<Interp<'p>, Lost> {
        self.samplers[which.i()].interp().map_err(why)
    }

    /// Whether the other program has the parameter number `i` of `d`, a declaration of `side`.
    pub(super) fn has_place(&self, side: Which, d: DeclRef, i: usize) -> bool {
        let places = self.places[side.i()].get(&d).and_then(|places| places.as_ref().ok());
        places.is_none_or(|places| places.contains(&Some(i)))
    }

    /// Whether the parameter number `i` of `d`, a declaration of `side`, is written as something else in the other program
    /// when nobody gives it.
    pub(super) fn has_another_default(&self, side: Which, d: DeclRef, i: usize) -> bool {
        let default = |which: Which, d: DeclRef, i: usize| {
            let p = self.pairs.program(which);
            Some(p.snippet(drawn_of(p, d)?.get(i)?.default.as_ref()?.span))
        };
        let there = || {
            let places = self.places[side.i()].get(&d)?.as_ref().ok()?;
            let at = places.iter().position(|place| *place == Some(i))?;
            default(side.other(), self.pairs.there(side, d)?, at)
        };
        default(side, d, i).zip(there()).is_some_and(|(here, there)| here != there)
    }

    /// Whether the question is a call with a parameter that the other program does not know.
    pub(super) fn gives_more(&self, case: &Case) -> bool {
        let Asks::Call(Call { to, args }) = &case.asks else { return false };
        args.iter().enumerate().any(|(i, x)| x.is_some() && !self.has_place(case.side, *to, i))
    }

    /// Whether the question is a call in a world, or with a value, that has a state or a field the other program does not
    /// know.
    pub(super) fn goes_beyond(&self, case: &Case) -> bool {
        let Asks::Call(Call { args, .. }) = &case.asks else { return false };
        let is_known = |world: &World| {
            let at_first = Which::BOTH.map(|w| self.interp(w).map(|it| it.world.clone()));
            let [Ok(old), Ok(new)] = at_first else { return true };
            self.shapes.world(case.side, world, &[old, new]).is_ok()
        };
        args.iter().flatten().any(|x| self.shapes.carry(case.side, x).is_err())
            || case.world.as_ref().is_some_and(|world| !is_known(world))
    }

    /// The arguments of a call of `side` as `which` takes them.
    pub(super) fn args(&self, which: Which, side: Which, call: &Call) -> Result<(DeclRef, Vec<Option<Value>>), Lost> {
        if which == side {
            return Ok((call.to, call.args.clone()));
        }
        let to = self.pairs.there(side, call.to).ok_or_else(|| Lost("it is not there".into()))?;
        Ok((to, self.places_there(side, call.to, &call.args)?))
    }

    fn places_there(&self, side: Which, d: DeclRef, args: &[Option<Value>]) -> Result<Vec<Option<Value>>, Lost> {
        let places = self.places[side.i()].get(&d).ok_or_else(|| Lost("it takes no arguments".into()))?;
        let places = places.as_ref().map_err(Lost::clone)?;
        let one =
            |i: &Option<usize>| i.and_then(|i| args.get(i)?.as_ref()).map(|v| self.shapes.carry(side, v)).transpose();
        places.iter().map(one).collect()
    }

    /// Make the call, and let everything it causes happen: a test goes on only then.
    pub(super) fn call(&self, it: &mut Interp<'p>, which: Which, side: Which, call: &Call) -> Result<Gave, Lost> {
        let (to, args) = self.args(which, side, call)?;
        made(it, to, args).ok_or_else(|| Lost("nobody can call it".into()))
    }

    fn compare(&self, gave: [Gave; 2], took: [u64; 2], its: &[Interp<'p>; 2], world: World) -> Result<Asked, Lost> {
        for (a, b) in [(0, 1), (1, 0)] {
            if matches!(gave[a], Gave::NoEnd) && took[b] > STEPS.each / LONGER {
                return Ok(Asked::Nothing(format!("it takes more than {} steps", STEPS.each)));
            }
        }
        if gave[0].kind() == gave[1].kind() && gave[0].is_silent() {
            // Both break a claim of their own there: that is an answer.
            if gave[0].breaks_a_claim() {
                return Ok(Asked::Same);
            }
            return Ok(Asked::Nothing(self.text(Which::New, LabelSet::NONE, &gave[1])));
        }
        // Where one stopped there is no world after the call.
        let stopped = gave.iter().any(Gave::is_silent);
        let differs = if stopped { Vec::new() } else { self.differs(its)? };
        let alike = !stopped && self.alike(&gave)?;
        Ok(if alike && differs.is_empty() {
            Asked::Same
        } else {
            Asked::Apart(Box::new(Apart { gave, world, differs }))
        })
    }

    pub(super) fn alike(&self, gave: &[Gave; 2]) -> Result<bool, Lost> {
        let both = |a: &Value, b: &Value| Ok(self.shapes.shared(Which::Old, a)? == self.shapes.shared(Which::New, b)?);
        match gave {
            [Gave::Ok(a), Gave::Ok(b)] => both(a, b),
            [Gave::Refused(a), Gave::Refused(b)] => both(&Value::Failure(a.clone()), &Value::Failure(b.clone())),
            [a, b] => Ok(a.kind() == b.kind()),
        }
    }

    /// What of the worlds and of what was sent out of them is not alike, of all that both programs have.
    fn differs(&self, its: &[Interp<'p>; 2]) -> Result<Vec<Differs>, Lost> {
        let mut out = Vec::new();
        type At<'x> = &'x dyn Fn() -> (String, Spot);
        let mut look = |place: At<'_>, labels: LabelSet, a: Option<&Value>, b: Option<&Value>| {
            let (Some(a), Some(b)) = (a, b) else { return Ok(()) };
            if self.shapes.shared(Which::Old, a)? != self.shapes.shared(Which::New, b)? {
                out.extend(self.apart(place(), labels, [a, b])?);
            }
            Ok(())
        };
        for [a, b] in self.pairs.all() {
            if let (DeclRef::State(a), DeclRef::State(b)) = (a, b) {
                let name = || (self.pairs.program(Which::New).state(b).info.name.clone(), Spot::State(b));
                let labels = |w: Which, s: StateId| {
                    let (p, s) = (self.pairs.program(w), self.pairs.program(w).state(s));
                    p.labels_of(&s.info.labels, &s.ty)
                };
                let labels = labels(Which::Old, a).join(labels(Which::New, b));
                look(&name, labels, its[0].world.states.get(a.index()), its[1].world.states.get(b.index()))?;
            }
        }
        let owned = |w: Which, ty| Value::List(its[w.i()].world.live.get(&ty).cloned().unwrap_or_default());
        for [a, b] in self.pairs.all().filter(|_| its.iter().any(|it| !it.world.live.is_empty())) {
            if let (DeclRef::Type(a), DeclRef::Type(b)) = (a, b) {
                let every =
                    || (format!("every owned {}", self.pairs.program(Which::New).ty(b).info.name), Spot::Owned(b));
                let labels = |w: Which, ty| LabelSet::of(&self.pairs.program(w).ty(ty).info.labels);
                let labels = labels(Which::Old, a).join(labels(Which::New, b));
                look(&every, labels, Some(&owned(Which::Old, a)), Some(&owned(Which::New, b)))?;
            }
        }
        for s in &self.sent {
            let at = |w: Which| {
                let ((pretend, i), it) = (s.at[w.i()], &its[w.i()]);
                let handler = self.pairs.program(w).pretend(pretend).handler;
                it.machine.installed.get(&handler).filter(|x| x.pretend == pretend)?;
                it.handlers.get(handler.index())?.get(i)
            };
            let place = || {
                let (pretend, _) = s.at[Which::New.i()];
                (s.name.clone(), Spot::Sent(self.pairs.program(Which::New).pretend(pretend).handler))
            };
            look(&place, s.labels, at(Which::Old), at(Which::New))?;
        }
        Ok(out)
    }

    /// Two values of one place that are not alike: of maps only the entries that are not.
    fn apart(&self, (name, spot): (String, Spot), labels: LabelSet, raw: [&Value; 2]) -> Result<Vec<Differs>, Lost> {
        let shown = |w: Which, v: &Value| show_as(self.pairs.program(w), labels, v);
        let ([Value::Map(a), Value::Map(b)], [old, new], true) = (raw, Which::BOTH, labels.is_empty()) else {
            let [a, b] = raw;
            let (old, new) = (shown(Which::Old, a), shown(Which::New, b));
            let values = raw.map(|v| Some(v.clone()));
            return Ok(vec![Differs { spot, labels, keys: [None, None], values, what: name, old, new }]);
        };
        // An entry is known by the part of its key that both have.
        let mut entries: BTreeMap<Value, [Option<(&Value, &Value)>; 2]> = BTreeMap::new();
        for (which, m) in [(old, a), (new, b)] {
            for e in m.iter() {
                entries.entry(self.shapes.shared(which, e.0)?).or_default()[which.i()] = Some(e);
            }
        }
        let mut out = Vec::new();
        for [x, y] in entries.values() {
            let value = |w, e: &Option<(&Value, &Value)>| e.map(|(_, v)| self.shapes.shared(w, v)).transpose();
            if value(old, x)? == value(new, y)? {
                continue;
            }
            let shown_key = y.map(|(k, _)| shown(new, k)).or(x.map(|(k, _)| shown(old, k))).unwrap_or_default();
            let said = |w, e: &Option<(&Value, &Value)>| e.map_or("nothing".into(), |(_, v)| shown(w, v));
            let keys = [x, y].map(|e| e.map(|(k, _)| k.clone()));
            let values = [x, y].map(|e| e.map(|(_, v)| v.clone()));
            let what = format!("{name}[{shown_key}]");
            out.push(Differs { spot, labels, keys, values, what, old: said(old, x), new: said(new, y) });
        }
        Ok(out)
    }

    /// The same calls from the same world on both sides, and what each program's law says of them. Only of traces that
    /// are alike: else it is the rules that differ, and their own to say.
    fn law(
        &self,
        side: Which,
        law: LawId,
        calls: &[Call],
        others: &[Option<Value>],
        its: &[Interp<'p>; 2],
    ) -> Result<Asked, Lost> {
        let mut said = Vec::new();
        for which in Which::BOTH {
            let (l, given) = if which == side {
                (law, others.to_vec())
            } else {
                let Some(DeclRef::Law(l)) = self.pairs.there(side, DeclRef::Law(law)) else {
                    return Err(Lost("it is not there".into()));
                };
                (l, self.places_there(side, DeclRef::Law(law), others)?)
            };
            let others: Option<Vec<Value>> = given.into_iter().collect();
            let others = others.ok_or_else(|| Lost("a parameter is new".into()))?;
            let events = calls.iter().map(|c| {
                let (to, args) = self.args(which, side, c)?;
                let args = args.into_iter().collect::<Option<Vec<_>>>();
                match (to, args) {
                    (DeclRef::Rule(r), Some(args)) => Ok(Rc::new(Event::call(r, args))),
                    _ => Err(Lost("a parameter is new".into())),
                }
            });
            let events = events.collect::<Result<Vec<_>, Lost>>()?;
            let start = &its[which.i()].world;
            said.push(self.samplers[which.i()].says(l, start, &events, &others).map_err(why)?);
        }
        let [old, new] = &said[..] else { return Err(Lost("there are two programs".into())) };
        let mut worlds = old.worlds.iter().zip(&new.worlds);
        let shared = |w: Which, world: &World| {
            let of = |[a, b]: [DeclRef; 2]| {
                let DeclRef::State(s) = [a, b][w.i()] else { return None };
                Some(self.shapes.shared(w, world.states.get(s.index())?))
            };
            self.pairs.all().filter_map(of).collect::<Result<Vec<_>, Lost>>()
        };
        let alike = worlds.try_fold(true, |all, (a, b)| Ok(all && shared(Which::Old, a)? == shared(Which::New, b)?))?;
        if !alike || old.worlds.len() != new.worlds.len() {
            return Ok(Asked::Nothing("the rules make another trace of the same calls".into()));
        }
        let gave = [old, new].map(|s| match &s.broke {
            None => Gave::Says(true),
            Some((_, None)) => Gave::Says(false),
            Some((_, Some(d))) => Gave::Stopped(Box::new(d.clone())),
        });
        if gave[0].kind() == gave[1].kind() {
            return Ok(Asked::Same);
        }
        Ok(Asked::Apart(Box::new(Apart { gave, world: its[1].world.clone(), differs: Vec::new() })))
    }

    /// A question as `which` is asked it: a call as its tests write one, a law with its other parameters.
    pub(super) fn asks_text(&self, which: Which, case: &Case) -> String {
        match &case.asks {
            Asks::Call(call) => self.call_text(which, case.side, call),
            Asks::Law { law, others, .. } => {
                self.call_text(which, case.side, &Call { to: DeclRef::Law(*law), args: others.clone() })
            }
        }
    }

    pub(super) fn call_text(&self, which: Which, side: Which, call: &Call) -> String {
        let p = self.pairs.program(which);
        let Ok((to, args)) = self.args(which, side, call) else { return String::new() };
        let params = drawn_of(p, to).unwrap_or_default();
        let given = params.iter().zip(&args).enumerate().filter_map(|(i, (x, v))| {
            let v = show_param(p, x, v.as_ref()?);
            Some(if i == 0 { v } else { format!("{}: {v}", x.name) })
        });
        format!("{}({})", p.info(to).name, given.collect::<Vec<_>>().join(", "))
    }

    /// The labels of what a declaration of `which` is or gives.
    fn labels(&self, which: Which, d: DeclRef) -> LabelSet {
        self.checked[which.i()].labels.at(self.pairs.program(which).info(d).name_span)
    }

    /// Those of what `which` answers to `case`.
    pub(super) fn gives(&self, which: Which, case: &Case) -> LabelSet {
        let Asks::Call(call) = &case.asks else { return LabelSet::NONE };
        let to = if which == case.side { Some(call.to) } else { self.pairs.there(case.side, call.to) };
        to.map_or(LabelSet::NONE, |d| gave::labels(self.checked[which.i()], d))
    }

    /// The value of the constant or the state `d`.
    pub(super) fn standing(&self, which: Which, d: DeclRef, v: &Value) -> String {
        show_as(self.pairs.program(which), self.labels(which, d), v)
    }

    /// An answer in the words of the program that gave it.
    pub(super) fn text(&self, which: Which, labels: LabelSet, gave: &Gave) -> String {
        gave.text(self.pairs.program(which), labels)
    }
}

fn why(d: Diag) -> Lost {
    Lost(d.message)
}

pub(super) fn params_of(p: &Program, d: DeclRef) -> Option<&[Param]> {
    match d {
        DeclRef::Fn(f) => Some(&p.func(f).params),
        DeclRef::Rule(r) => Some(&p.rule(r).params),
        DeclRef::Pretend(x) => Some(&p.pretend(x).config),
        _ => None,
    }
}

/// The parameters that somebody draws: all, and of a law all but its trace.
pub(super) fn drawn_of(p: &Program, d: DeclRef) -> Option<Vec<&Param>> {
    match d {
        DeclRef::Law(l) => Some(p.law(l).others().collect()),
        d => params_of(p, d).map(|all| all.iter().collect()),
    }
}

/// `same` are places here and there.
fn places_of(there: &[&Param], same: &[(usize, usize)]) -> Result<Places, Lost> {
    let one = |(j, x): (usize, &&Param)| match same.iter().find(|(_, b)| *b == j) {
        Some((i, _)) => Ok(Some(*i)),
        None if x.default.is_some() => Ok(None),
        None => Err(Lost(format!("it needs `{}`, which the other does not take", x.name))),
    };
    there.iter().enumerate().map(one).collect()
}

/// What the pretends keep: the lines `out.line` sent.
fn sent(pairs: &Pairs<'_>) -> Vec<Sent> {
    let [p, q] = pairs.programs;
    let mut out = Vec::new();
    for [a, b] in pairs.all() {
        let (DeclRef::Handler(a), DeclRef::Handler(b)) = (a, b) else { continue };
        for (x, y) in pretends(p, a).flat_map(|x| pretends(q, b).map(move |y| (x, y))) {
            let (of, there) = (p.pretend(x), q.pretend(y));
            for (i, s) in of.state.iter().enumerate().filter(|_| of.info.name == there.info.name) {
                if let Some(j) = there.state.iter().position(|t| t.name == s.name) {
                    let name = format!("{}.{}", q.handler(b).info.name, s.name);
                    let t = &there.state[j];
                    let labels = p.labels_of(&s.labels, &s.ty).join(q.labels_of(&t.labels, &t.ty));
                    out.push(Sent { name, labels, at: [(x, i), (y, j)] });
                }
            }
        }
    }
    out
}

/// Whoever may answer for a handler.
pub(super) fn pretends(p: &Program, of: HandlerId) -> impl Iterator<Item = PretendId> + '_ {
    let all = (0..p.pretends.len()).filter_map(|i| u32::try_from(i).ok()).map(PretendId);
    all.filter(move |x| p.pretend(*x).handler == of)
}
