//! Looking for questions on which two programs come apart: arguments and worlds are drawn on one side, now the old one,
//! now the new, and what both can represent is put to both.

use super::ask::{Apart, Asked, Asks, Call, Case, Duo, ENOUGH, drawn_of, pretends};
use super::carry::Lost;
use super::limits::{self, limits, of_one, sizes, written};
use super::pair::Which;
use super::smaller::smallest;
use crate::gave::{Gave, Kind, lets_in, shuts_out};
use crate::less::less;
use spec_lang_engine::{Interp, Value};
use spec_lang_ir::laws::called;
use spec_lang_ir::visit::reaches_foreign;
use spec_lang_ir::*;
use spec_lang_testing::{Config, Made};
use spec_lang_world::choice::length;
use spec_lang_world::{Rng, seed_for};
use std::collections::{BTreeMap, BTreeSet};

/// The runs of a declaration go in lots of [`Config::runs`]. After a lot that found something no other is begun.
const LOTS: u32 = 4;

/// The most calls of a trace that a law is asked about.
const TRACE: u64 = 6;

/// The witnesses of one declaration, each of another kind.
pub(super) const SHOWN: usize = 3;

/// A question that tells the programs apart, as small as it gets.
#[derive(Debug)]
pub(super) struct Found {
    pub(super) case: Case,
    pub(super) apart: Apart,
}

/// What came of looking at one declaration.
#[derive(Debug, Default)]
pub(super) struct Looked {
    pub(super) found: Vec<Found>,
    pub(super) runs: u32,
    /// How many of them said nothing, and why the first did not.
    pub(super) silent: u32,
    pub(super) why: Option<String>,
    /// They part by a state or a field that only one of the two has.
    pub(super) beyond: bool,
}

/// Makes two lists of declarations lean the draws of both programs: what one is written with is worth trying on the
/// other.
pub(super) fn study(duo: &mut Duo<'_>, of: [&[DeclRef]; 2]) {
    let [old, new] = Which::BOTH.map(|w| {
        let p = duo.pairs.program(w);
        of[w.i()].iter().map(|d| mentions(p, *d)).fold(Mentions::default(), Mentions::and)
    });
    // A constant is a name of one program; a number, a text and a time are the same in both.
    let shared = |m: &Mentions| Mentions { consts: Vec::new(), ..m.clone() };
    let both = [old.clone().and(shared(&new)), new.and(shared(&old))];
    for (sampler, mentions) in duo.samplers.iter_mut().zip(&both) {
        sampler.study(mentions);
    }
}

/// The rules that lead to other worlds, of each program: a caller calls them, both programs have them, the interpreter
/// runs them, and they are of a module with a state that `reads` names.
pub(super) fn callable(duo: &Duo<'_>, reads: Option<&BTreeSet<ModuleId>>) -> [Vec<RuleId>; 2] {
    let of = |which: Which| {
        let p = duo.pairs.program(which);
        let is_one = |r: &RuleId| {
            let rule = p.rule(*r);
            let hears = rule.triggers.iter().any(|t| matches!(t, Trigger::Event { .. }));
            !hears
                && reads.is_none_or(|modules| modules.contains(&rule.info.module))
                && !p.is_core(&rule.info)
                && !reaches_foreign(p, *r)
        };
        (0..p.rules.len()).filter_map(|i| u32::try_from(i).ok()).map(RuleId).filter(is_one).collect::<Vec<_>>()
    };
    let [old, new] = Which::BOTH.map(of);
    let both = |all: &[RuleId], which: Which, there: &[RuleId]| {
        let is_there = |r: &&RuleId| matches!(duo.pairs.there(which, DeclRef::Rule(**r)), Some(DeclRef::Rule(x)) if there.contains(&x));
        all.iter().filter(is_there).copied().collect()
    };
    [both(&old, Which::Old, &new), both(&new, Which::New, &old)]
}

/// What a call or a law leans on beyond its arguments.
struct Ground {
    /// The rules that may be called first.
    callable: [Vec<RuleId>; 2],
    /// The pretends that may answer for a handler it reaches, but for one that does so unasked and is told nothing.
    pretends: [Vec<PretendId>; 2],
    /// The lengths of time that either program names, where it reads the clock.
    times: Option<Vec<i128>>,
    /// It reads or writes a state.
    has_world: bool,
    /// The calls of it that the examples of each program make.
    examples: [Vec<Made>; 2],
}

impl Ground {
    fn of(duo: &Duo<'_>, d: [DeclRef; 2], cfg: Config) -> Ground {
        let states = Which::BOTH.map(|w| {
            let index = &duo.pairs.indexes[w.i()];
            let p = duo.pairs.program(w);
            let of = |r: DeclRef| if let DeclRef::State(s) = r { Some(p.state(s).info.module) } else { None };
            let reached = index.reached(&[d[w.i()]]);
            reached.into_iter().filter_map(|e| of(e.r)).collect::<BTreeSet<ModuleId>>()
        });
        let pretends = Which::BOTH.map(|w| {
            let (p, it) = (duo.pairs.program(w), duo.interp(w).ok());
            let unasked = |x: &PretendId| {
                let answers = it.as_ref().is_some_and(|it| it.machine.installed.values().any(|i| i.pretend == *x));
                answers && p.pretend(*x).config.is_empty()
            };
            let reached = duo.pairs.indexes[w.i()].reached(&[d[w.i()]]);
            let handlers =
                reached.into_iter().filter_map(|e| if let DeclRef::Handler(h) = e.r { Some(h) } else { None });
            let all = handlers.collect::<BTreeSet<_>>().into_iter().flat_map(|h| pretends(p, h));
            all.filter(|x| !unasked(x) && duo.pairs.there(w, DeclRef::Pretend(*x)).is_some()).collect::<Vec<_>>()
        });
        let reads_clock = |w: Which| matches!(d[w.i()], DeclRef::Rule(r) if duo.pairs.program(w).reads_clock(r));
        let times = Which::BOTH.into_iter().any(reads_clock).then(|| {
            let all = Which::BOTH.into_iter().flat_map(|w| duo.pairs.program(w).lengths());
            all.collect::<BTreeSet<_>>().into_iter().collect()
        });
        let [old, new] = &states;
        let callable = [callable(duo, Some(old))[0].clone(), callable(duo, Some(new))[1].clone()];
        let examples = Which::BOTH.map(|w| duo.examples(w, d[w.i()], cfg));
        Ground { callable, pretends, times, has_world: !(old.is_empty() && new.is_empty()), examples }
    }
}

/// Looks for questions about the declaration `d`, a `fn`, a rule or a law of both programs: `most` of them, each of
/// another kind.
pub(super) fn look(duo: &mut Duo<'_>, d: [DeclRef; 2], name: &str, most: usize, cfg: Config) -> Looked {
    study(duo, [&d[..1], &d[1..]]);
    let ground = Ground::of(duo, d, cfg);
    let mut seen = Seen::default();
    for which in Which::BOTH {
        // Half of all is for what is drawn.
        let until = duo.spent() + ENOUGH / 4;
        for made in ground.examples[which.i()].iter().take_while(|_| duo.spent() < until) {
            seen.put(duo, Ok(example(duo, which, made, &ground)));
        }
    }
    'lots: for lot in 0..LOTS {
        for i in lot * cfg.runs..(lot + 1) * cfg.runs {
            if duo.spent() > ENOUGH {
                break 'lots;
            }
            let mut rng = Rng::new(seed_for(cfg.seed, &format!("diff {name}"), u64::from(i)));
            seen.put(duo, drawn(duo, d, &ground, i, &mut rng, cfg));
        }
        if seen.is_enough() {
            break;
        }
    }
    if !seen.is_enough() {
        sized(duo, d, &mut Rng::new(seed_for(cfg.seed, &format!("size {name}"), 0)), &mut seen);
    }
    Looked { found: shown(duo, seen.found.into_values().collect(), most), ..seen.looked }
}

/// Calls with a text or a list that has as many characters or items as a limit says, one less and one more. What is drawn
/// is never as long. Each is asked before the next is made: a program may have a thousand limits, each of a long text.
fn sized(duo: &Duo<'_>, d: [DeclRef; 2], rng: &mut Rng, seen: &mut Seen) {
    let all = limits(duo, d);
    // Where both have the same, they may still hold different things against them.
    let one = of_one(&all);
    let sizes = sizes(&if one.is_empty() { written(&all[1]) } else { one });
    let (side, to) = (Which::New, d[1]);
    let params = drawn_of(duo.pairs.program(side), to).unwrap_or_default();
    if sizes.is_empty() || matches!(to, DeclRef::Law(_)) {
        return;
    }
    let until = duo.spent() + ENOUGH;
    let places: Vec<_> = params.iter().map(|x| duo.samplers[side.i()].place(x)).collect();
    for i in 0..params.len() {
        for n in sizes.iter().take_while(|_| duo.spent() < until) {
            let drawn = duo.interp(side).and_then(|mut it| {
                let all = duo.samplers[side.i()].values(&mut it, rng, params[i].span, &places);
                all.map_err(|d| Lost(d.message))
            });
            let Some(mut args) = drawn.ok() else { continue };
            let Some(arg) = limits::sized(&args[i], *n) else { continue };
            args[i] = arg;
            let asks = Asks::Call(Call { to, args: known(duo, side, to, args) });
            seen.put(duo, Ok(Case { side, given: Vec::new(), world: None, before: Vec::new(), now: 0, asks }));
        }
    }
}

/// What the questions came to so far: of each kind of difference the first, or the first after calls.
#[derive(Default)]
struct Seen {
    found: BTreeMap<[Kind; 2], Found>,
    looked: Looked,
}

impl Seen {
    /// Who is refused now is found sooner than who gets in, and tells nothing of the others.
    fn is_enough(&self) -> bool {
        let is_one_way = self.found.keys().any(shuts_out) && !self.found.keys().any(lets_in);
        !self.found.is_empty() && !is_one_way
    }

    fn put(&mut self, duo: &Duo<'_>, case: Result<Case, Lost>) {
        self.looked.runs += 1;
        let why = match case.map(|case| (duo.ask(&case), case)) {
            Ok((Asked::Same, _)) => return,
            Ok((Asked::Apart(apart), case)) => {
                let kinds = apart.kinds();
                // What a new parameter is there for is no difference, but where it lets somebody in; nor what a new state
                // or a new field is, but where who passed is refused or the other way round.
                let (is_new, goes_beyond) = (duo.gives_more(&case), duo.goes_beyond(&case));
                let is_told = lets_in(&kinds) || !is_new && (shuts_out(&kinds) || !goes_beyond);
                self.looked.beyond |= goes_beyond;
                if !is_told {
                    return;
                }
                // Where calls lead there, somebody can get there.
                if self.found.get(&kinds).is_none_or(|f| f.case.world.is_some() && case.world.is_none()) {
                    self.found.insert(kinds, Found { case, apart: *apart });
                }
                return;
            }
            Ok((Asked::Nothing(why), _)) | Err(Lost(why)) => why,
        };
        self.looked.silent += 1;
        self.looked.why.get_or_insert(why);
    }
}

/// The most telling of what was found, made as small as they get.
fn shown(duo: &Duo<'_>, mut found: Vec<Found>, most: usize) -> Vec<Found> {
    found.sort_by_key(|f| weight(&f.apart));
    found.truncate(most);
    found.into_iter().map(|f| smallest(duo, f)).collect()
}

/// What tells most comes first: a caller who got through and does not any more, or the other way round.
fn weight(apart: &Apart) -> u8 {
    let any = |is: fn(&Gave) -> bool| apart.gave.iter().any(is);
    if any(|g| matches!(g, Gave::Stopped(_) | Gave::NoEnd)) {
        3
    } else if any(|g| matches!(g, Gave::NotTaken(_))) {
        2
    } else if apart.gave.iter().all(|g| matches!(g, Gave::Refused(_))) {
        1
    } else {
        0
    }
}

/// A call that an example makes, as a question to both.
fn example(duo: &Duo<'_>, side: Which, made: &Made, ground: &Ground) -> Case {
    let call = Call { to: made.to, args: known(duo, side, made.to, made.args.clone()) };
    let world = ground.has_world.then(|| made.world.clone());
    let unasked = duo.interp(side).map(|it| it.machine.installed.clone()).unwrap_or_default();
    let given = made.answers.iter().filter(|(h, x)| unasked.get(h) != Some(x)).map(|(_, x)| {
        let to = DeclRef::Pretend(x.pretend);
        Call { to, args: known(duo, side, to, x.config.clone()) }
    });
    Case { side, given: given.collect(), world, before: Vec::new(), now: made.now, asks: Asks::Call(call) }
}

/// One of `pretends`, told something drawn.
fn answering(duo: &Duo<'_>, side: Which, pretends: &[PretendId], rng: &mut Rng) -> Result<Option<Call>, Lost> {
    let Some(pretend) = rng.pick(pretends).copied() else { return Ok(None) };
    let of = duo.pairs.program(side).pretend(pretend);
    let sampler = &duo.samplers[side.i()];
    let places: Vec<_> = of.config.iter().map(|x| sampler.place(x)).collect();
    let drawn = sampler.values(&mut duo.interp(side)?, rng, of.info.name_span, &places);
    let to = DeclRef::Pretend(pretend);
    Ok(Some(Call { to, args: known(duo, side, to, drawn.map_err(|d| Lost(d.message))?) }))
}

/// A question beside an example: another argument, or a state as another example has it, or a smaller one.
fn beside(duo: &Duo<'_>, side: Which, ground: &Ground, rng: &mut Rng) -> Result<Option<Case>, Lost> {
    let all = &ground.examples[side.i()];
    let Some(made) = rng.pick(all) else { return Ok(None) };
    let mut made = made.clone();
    let params = drawn_of(duo.pairs.program(side), made.to).unwrap_or_default();
    if let Some(times) = ground.times.as_ref().filter(|_| rng.chance(1, 2)) {
        made.now = length(rng, times);
    }
    for _ in 0..rng.between(1, 2) {
        let states = if ground.has_world { made.world.states.len() } else { 0 };
        let at = usize::try_from(rng.below((params.len() + states) as u64)).unwrap_or(0);
        if let Some(x) = params.get(at) {
            made.args[at] = match &made.args[at] {
                Value::Int(n) if rng.chance(1, 2) => {
                    Value::Int(n.saturating_add(if rng.chance(1, 2) { 1 } else { -1 }))
                }
                _ => {
                    let mut it = duo.interp(side)?;
                    it.world = made.world.clone();
                    let sampler = &duo.samplers[side.i()];
                    let drawn = sampler.values(&mut it, rng, x.span, &[sampler.place(x)]);
                    drawn.map_err(|d| Lost(d.message))?.pop().unwrap_or(Value::Unit)
                }
            };
        } else if let Some(slot) = made.world.states.get_mut(at - params.len()) {
            let other = rng.pick(all).and_then(|other| other.world.states.get(at - params.len()));
            let smaller = less(&duo.samplers[side.i()], slot);
            *slot = match (rng.pick(&smaller), other) {
                (Some(v), _) if rng.chance(1, 2) => v.clone(),
                (_, Some(v)) => v.clone(),
                _ => continue,
            };
        }
    }
    Ok(Some(example(duo, side, &made, ground)))
}

/// Run number `i`: drawn on the new side when it is even. Of three pairs one is after calls from the initial world, one
/// in a drawn world and one beside an example.
fn drawn(duo: &Duo<'_>, d: [DeclRef; 2], ground: &Ground, i: u32, rng: &mut Rng, cfg: Config) -> Result<Case, Lost> {
    let side = if i.is_multiple_of(2) { Which::New } else { Which::Old };
    let d = d[side.i()];
    let p = duo.pairs.program(side);
    let sampler = &duo.samplers[side.i()];
    let mut it = duo.interp(side)?;
    let (mut world, mut before, mut given) = (None, Vec::new(), Vec::new());
    let way = (i / 2) % 3;
    if way == 2
        && let Some(case) = beside(duo, side, ground, rng)?
    {
        return Ok(case);
    }
    let pretends = &ground.pretends[side.i()];
    // Of what a law says the answers are those that come unasked.
    if !pretends.is_empty() && !matches!(d, DeclRef::Law(_)) && rng.chance(1, 2) {
        given.extend(answering(duo, side, pretends, rng)?);
        given.iter().try_for_each(|call| duo.install(&mut it, side, side, call))?;
    }
    if ground.has_world && way == 0 {
        for _ in 0..rng.below(u64::from(cfg.prefix) + 1) {
            before.extend(next(duo, &mut it, side, &ground.callable[side.i()], rng)?);
        }
    } else if ground.has_world {
        let drawn = if duo.pairs.asks_of_any(matches!(d, DeclRef::Law(_))) {
            sampler.any_world(rng).map(Some)
        } else {
            sampler.world(rng)
        };
        let drawn = drawn.map_err(|d| Lost(d.message))?;
        let mut drawn = drawn.ok_or_else(|| Lost("the laws leave no drawn world".into()))?;
        // What only this program keeps, the other knows nothing of. A law would ask of it, and a call may be let in by it.
        let is_law = matches!(d, DeclRef::Law(_));
        for (i, (slot, initial)) in (0..).zip(drawn.states.iter_mut().zip(&it.world.states)) {
            if duo.pairs.state(side, StateId(i)).is_none() && (is_law || rng.chance(1, 2)) {
                *slot = initial.clone();
            }
        }
        it.world = drawn.clone();
        world = Some(drawn);
    }
    let values = |it: &Interp<'_>, rng: &mut Rng| {
        let places: Vec<_> = drawn_of(p, d).unwrap_or_default().into_iter().map(|x| sampler.place(x)).collect();
        let (mut own, at) = (duo.interp(side)?, p.info(d).name_span);
        own.world = it.world.clone();
        let all = sampler.values(&mut own, rng, at, &places).map_err(|d| Lost(d.message))?;
        Ok(all)
    };
    // Half of what reads the clock is asked at another time than the beginning.
    if let Some(times) = ground.times.as_ref().filter(|_| rng.chance(1, 2)) {
        it.world.now = length(rng, times);
    }
    let now = it.world.now;
    let asks = if let DeclRef::Law(law) = d {
        let traced = p.law(law).trace().map(|(_, set)| called(p, set)).unwrap_or_default();
        let both: Vec<RuleId> =
            traced.into_iter().filter(|r| duo.pairs.there(side, DeclRef::Rule(*r)).is_some()).collect();
        let mut calls = Vec::new();
        for _ in 0..rng.below(TRACE + 1) {
            calls.extend(next(duo, &mut it, side, &both, rng)?);
        }
        Asks::Law { law, calls, others: known(duo, side, d, values(&it, rng)?) }
    } else {
        let all = values(&it, rng)?;
        let is_more = |i: usize| side == Which::New && !duo.has_place(side, d, i);
        // Nobody who called before gives what is new, and whoever does may get past what refused them.
        let args: Vec<Option<Value>> = if (0..all.len()).any(is_more) && rng.chance(1, 2) {
            all.into_iter().map(Some).collect()
        } else {
            known(duo, side, d, all)
        };
        // Who gives nothing gets something else.
        let is_left = |i: usize, rng: &mut Rng| duo.has_another_default(side, d, i) && rng.chance(1, 2);
        let args = args.into_iter().enumerate().map(|(i, v)| if is_left(i, rng) { None } else { v }).collect();
        Asks::Call(Call { to: d, args })
    };
    Ok(Case { side, given, world, before, now, asks })
}

/// The arguments of a call of `d`, but for a parameter that has a default and that the other program does not know:
/// nobody who calls both alike gives it.
fn known(duo: &Duo<'_>, side: Which, d: DeclRef, all: Vec<Value>) -> Vec<Option<Value>> {
    let params = drawn_of(duo.pairs.program(side), d).unwrap_or_default();
    let has_default = |i: usize| params.get(i).is_some_and(|x| x.default.is_some());
    let given = |(i, v): (usize, Value)| (!has_default(i) || duo.has_place(side, d, i)).then_some(v);
    all.into_iter().enumerate().map(given).collect()
}

/// A call of one of `rules`, made in `it`; `None` when there is none to call.
fn next<'p>(
    duo: &Duo<'p>,
    it: &mut Interp<'p>,
    side: Which,
    rules: &[RuleId],
    rng: &mut Rng,
) -> Result<Option<Call>, Lost> {
    let Some(rule) = rng.pick(rules).copied() else { return Ok(None) };
    let decl = duo.pairs.program(side).rule(rule);
    let sampler = &duo.samplers[side.i()];
    let places: Vec<_> = decl.params.iter().map(|x| sampler.place(x)).collect();
    let drawn = sampler.values(it, rng, decl.info.name_span, &places);
    let to = DeclRef::Rule(rule);
    let call = Call { to, args: known(duo, side, to, drawn.map_err(|d| Lost(d.message))?) };
    duo.call(it, side, side, &call)?;
    Ok(Some(call))
}

/// The first call on which the two programs come apart in trace number `i`, of any of the rules `callable`: all calls
/// before it gave the same. With the rule it is of, as the new program has it.
pub(super) fn trace<'p>(duo: &Duo<'p>, callable: &[Vec<RuleId>; 2], i: u32, cfg: Config) -> Option<(DeclRef, Found)> {
    let side = if i.is_multiple_of(2) { Which::New } else { Which::Old };
    let mut rng = Rng::new(seed_for(cfg.seed, "diff", u64::from(i)));
    let mut its = [duo.interp(Which::Old).ok()?, duo.interp(Which::New).ok()?];
    let mut before = Vec::new();
    for _ in 0..cfg.steps {
        let rule = *rng.pick(&callable[side.i()])?;
        let decl = duo.pairs.program(side).rule(rule);
        let sampler = &duo.samplers[side.i()];
        let places: Vec<_> = decl.params.iter().map(|x| sampler.place(x)).collect();
        let args = sampler.values(&mut its[side.i()], &mut rng, decl.info.name_span, &places).ok()?;
        let to = DeclRef::Rule(rule);
        let call = Call { to, args: known(duo, side, to, args) };
        let was = its.each_ref().map(Interp::fork);
        match duo.both(&mut its, side, &call) {
            Asked::Same => before.push(call),
            // It said nothing of either, and it is not known where it left them.
            Asked::Nothing(_) => its = was,
            Asked::Apart(apart) => {
                let rule = if side == Which::New { Some(call.to) } else { duo.pairs.there(side, call.to) };
                let case = Case { side, given: Vec::new(), world: None, before, now: 0, asks: Asks::Call(call) };
                return Some((rule?, Found { case, apart: *apart }));
            }
        }
    }
    None
}
