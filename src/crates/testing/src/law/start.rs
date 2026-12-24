//! What a trace starts from: a random lawful world, and the law's other parameters.

use super::Others;
use super::verdict::{How, ask};
use crate::generate::{Draw, value};
use crate::reach::Around;
use crate::scenario::Ctx;
use crate::trace::TraceRun;
use spec_lang_diag::Diag;
use spec_lang_engine::display::exact;
use spec_lang_engine::{Event, Value, World};
use spec_lang_ir::{LabelSet, LawDecl, LawId, Param};
use spec_lang_world::Rng;
use spec_lang_world::draw::SETS;
use std::collections::BTreeSet;
use std::rc::Rc;

/// Tries to draw one lawful start world.
const WORLD_TRIES: u32 = 200;

/// A world drawn for a trace to start from.
pub(super) struct Drawn {
    pub(super) world: World,
    /// The other parameters with which the law itself cannot be evaluated on this world: the trace is judged with
    /// these.
    pub(super) broke_with: Option<Others>,
    /// How many worlds were drawn for it. Each takes one number of the trace's stream, and which one it is follows from
    /// the number.
    tries: u32,
}

/// The start of a trace, or the laws that were false of every world drawn for it.
pub(super) type Begins = Result<Drawn, BTreeSet<LawId>>;

/// All that a trace takes from the laws that narrow its start: two programs that differ in those laws alone, and say the
/// same here, go on with the same trace.
pub(super) fn began(ctx: &Ctx<'_>, start: &Begins) -> String {
    let p = ctx.prog;
    match start {
        Ok(Drawn { tries, broke_with, .. }) => {
            let with = |(name, v): &(String, Value)| format!(" {name}={}", exact(p, v));
            broke_with.iter().flatten().fold(tries.to_string(), |says, other| says + &with(other))
        }
        Err(laws) => laws.iter().fold("none".to_string(), |says, l| says + " " + &p.qualified(&p.law(*l).info)),
    }
}

/// What the laws that narrow a law's starts say of a world.
pub(super) enum Admitted {
    /// This one is false of it.
    No(LawId),
    Yes,
    /// The law itself cannot be evaluated on it with these parameters. That is no reason to look elsewhere.
    Breaks(Others),
}

/// A world drawn from the states' types (claims included) on which none of the laws `under` is false, `judged` among them
/// when the start is one for that law: the card's "any world its types, flows and laws allow". When no try gave one, the laws that were false; the
/// trace then starts reached.
pub(super) fn lawful_world(
    ctx: &Ctx<'_>,
    under: &[LawId],
    judged: Option<LawId>,
    rng: &mut Rng,
) -> Result<Begins, Diag> {
    let mut it = ctx.interp()?;
    let (initial, known) = (it.world.clone(), ctx.known()?);
    let mut refused_by = BTreeSet::new();
    for attempt in 0..WORLD_TRIES {
        let tries = attempt + 1;
        // A stream of its own, so that a world may be refused before all of it is drawn.
        let rng = &mut Rng::new(rng.next_u64());
        let mut draw = Draw::new(rng, Around::world(&initial), &ctx.fits, ctx.marks, &known);
        let mut states = Vec::new();
        for (s, at_first) in ctx.prog.states.iter().zip(&initial.states) {
            // Where a world of values that have nothing to do with each other is refused, half of them stay as they are
            // at the beginning: those that must agree then often do.
            let drawn = if attempt > 0 && draw.keeps() {
                at_first.clone()
            } else {
                value(&mut it, &mut draw, &s.ty, ctx.marks.state(s)).map_err(|e| e.into_diag(s.info.span))?
            };
            states.push(drawn);
        }
        let world = World { devices: initial.devices.clone(), ..World::new(states) };
        match admits(ctx, under, judged, &world, rng)? {
            Admitted::No(by) => {
                refused_by.insert(by);
            }
            Admitted::Yes => return Ok(Ok(Drawn { world, broke_with: None, tries })),
            Admitted::Breaks(others) => return Ok(Ok(Drawn { world, broke_with: Some(others), tries })),
        }
    }
    Ok(Err(refused_by))
}

/// Asks the laws `under` which a trace starts about a world alone, in their order, each with as many sets of its
/// other parameters as a trace is judged with. Only a clean `false` says no, and the first one ends it: another law that
/// cannot be evaluated, or has a parameter no value is drawn of, is red by its own check and hides no world.
pub(super) fn admits(
    ctx: &Ctx<'_>,
    under: &[LawId],
    judged: Option<LawId>,
    world: &World,
    rng: &mut Rng,
) -> Result<Admitted, Diag> {
    let alone = TraceRun::at(world.clone());
    let mut breaks = None;
    let still = [Value::Trace(Rc::new(alone.trace()))];
    for l in under {
        let asked = ctx.prog.law(*l);
        for _ in 0..sets(asked) {
            let others = match other_params(ctx, asked, &alone, rng) {
                Ok(others) => others,
                Err(_) if Some(*l) != judged => break,
                Err(d) => return Err(d),
            };
            match ask(ctx, asked, &still, &others) {
                None => {}
                Some(How::False) => return Ok(Admitted::No(*l)),
                Some(How::Stopped(_)) if Some(*l) == judged && breaks.is_none() => breaks = Some(others),
                Some(How::Stopped(_)) => {}
            }
        }
    }
    Ok(breaks.map_or(Admitted::Yes, Admitted::Breaks))
}

/// How many sets of its other parameters a law is asked with. Without any there is one way to ask.
pub(super) fn sets(law: &LawDecl) -> usize {
    if law.others().next().is_none() { 1 } else { SETS }
}

/// One set of the parameters besides the trace, generated after it, all with one of its worlds in reach and the call
/// that led there: what a law says of a user and an order it says of two that belong together.
pub(super) fn other_params(ctx: &Ctx<'_>, law: &LawDecl, run: &TraceRun, rng: &mut Rng) -> Result<Others, Diag> {
    if law.others().next().is_none() {
        return Ok(Vec::new());
    }
    let at = usize::try_from(rng.below(run.worlds.len() as u64)).unwrap_or(0);
    let call = at.checked_sub(1).and_then(|i| run.steps.get(i)).map(|(e, _)| &**e);
    let known = ctx.known()?;
    let mut draw = Draw::new(rng, Around { call, world: run.worlds.get(at) }, &ctx.fits, ctx.marks, &known);
    let mut it = ctx.interp()?;
    let mut out = Vec::new();
    for p in law.others() {
        out.push((
            p.name.to_string(),
            value(&mut it, &mut draw, &p.ty, ctx.marks.param(p)).map_err(|e| e.into_diag(p.span))?,
        ));
    }
    Ok(out)
}

/// The set with the arguments of a call in the place of what was drawn, each for the first parameter it is a value of
/// and that has its labels: the set is shown.
pub(super) fn with_arguments(ctx: &Ctx<'_>, law: &LawDecl, mut set: Others, call: &Event) -> Others {
    let Ok(mut it) = ctx.interp() else { return set };
    let labels = |p: &Param| ctx.prog.labels_of(&p.labels, &p.ty);
    let params = call.rule().map(|r| &ctx.prog.rule(r).params[..]).unwrap_or_default();
    let mut left: Vec<_> = params.iter().map(labels).zip(&call.args).collect();
    for (p, (_, drawn)) in law.others().zip(&mut set) {
        let fits = |(has, v): &(LabelSet, &Value)| {
            has.without(labels(p)).is_empty() && matches!(it.conform_whole(v, &p.ty), Ok(None))
        };
        if let Some(at) = left.iter().position(fits) {
            *drawn = left.remove(at).1.clone();
        }
    }
    set
}

#[cfg(test)]
mod tests {
    use super::*;
    use spec_lang_ir::DeclRef;
    use spec_lang_types::Checked;

    /// The law's own parameters are shown by what is written on them.
    #[test]
    fn a_parameter_takes_an_argument_with_no_label_that_it_has_not() {
        const SRC: &str = "
            rule enter(@secret key: Text, name: Text) = { }
            law open(t: Trace[enter], a: Text, b: Text) = true;
            law shut(t: Trace[enter], @secret a: Text, b: Text) = true;
        ";
        let loaded = spec_lang_ir::load_sources(vec![("m".into(), "m.slg".into(), SRC.into())]);
        let p = Checked::typed(loaded.unwrap_or_else(|f| panic!("{}", f.render()))).unwrap();
        let ctx = Ctx::new(&p, spec_lang_world::Config::default());
        let Ok(DeclRef::Rule(enter)) = p.prog.find_decl("m.enter") else { panic!("no rule") };
        let text = |s: &str| Value::Text(s.into());
        let call = Event::call(enter, vec![text("key"), text("name")]);
        let given = |law: &str| {
            let Ok(DeclRef::Law(l)) = p.prog.find_decl(law) else { panic!("no law") };
            let drawn = vec![("a".to_string(), text("a")), ("b".to_string(), text("b"))];
            with_arguments(&ctx, p.prog.law(l), drawn, &call).into_iter().map(|(_, v)| v).collect::<Vec<_>>()
        };
        assert_eq!(given("m.open"), [text("name"), text("b")]);
        assert_eq!(given("m.shut"), [text("key"), text("name")]);
    }
}
