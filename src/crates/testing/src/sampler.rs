//! Runs that no check of a program makes: worlds and arguments drawn as a check draws them, for whoever asks a program
//! something of their own, as what it does otherwise than another one.

use crate::generate::{Draw, value};
use crate::law::{Law, says, says_of_values};
use crate::plan::{Check, checks};
use crate::property::{args_of, run_with};
use crate::reach::Around;
use crate::scenario::{Ctx, run_case};
use crate::shrink::candidates;
use crate::watched::Together;
use spec_lang_diag::Diag;
use spec_lang_engine::fill::Reached;
use spec_lang_engine::watch::{Allowance, Came, Made, Meter, Took};
use spec_lang_engine::{Event, Interp, Value, World};
use spec_lang_ir::laws::of_every_world;
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use spec_lang_types::Checked;
use spec_lang_world::{Config, Rng};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// The calls that are kept of the examples of one program.
const CALLS: usize = 2000;

/// The runs of a property that count as examples.
const DRAWS: u32 = 5;

/// Tries to draw a world that no law rules out.
const TRIES: u32 = 100;

/// One program, on one thread.
pub struct Sampler<'p> {
    ctx: Ctx<'p>,
    laws: BTreeMap<LawId, Law<'p>>,
    /// Those that say what every world the program reaches is.
    of_worlds: Vec<LawId>,
    /// For what those say: nobody asks which way their choices went, and they are asked of thousands of worlds.
    quiet: Ctx<'p>,
}

impl std::fmt::Debug for Sampler<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Sampler").field("cfg", &self.ctx.cfg).finish_non_exhaustive()
    }
}

/// The calls of `of` that the examples of a program make: its `@cases` rows, its scenarios, and of each property and
/// each law over values the first few runs. Only of the checks that `asks` picks.
pub fn examples(
    program: &Checked,
    cfg: Config,
    steps: Allowance,
    of: &BTreeSet<DeclRef>,
    asks: impl Fn(DeclRef) -> bool,
) -> Vec<Made> {
    let mut ctx = Ctx::watching(program, cfg, &Together::calling(of.clone(), CALLS, Meter::of(steps)));
    let p = ctx.prog;
    for check in checks(p).into_iter().filter(|c| asks(c.decl())) {
        run_some(&mut ctx, check);
    }
    ctx.watched.by.made()
}

/// Where the runs of each check are that come to the hole at `hole`, each run up to there and no further, the first `most`
/// of a check. Of a property and of a law over values the first few runs are made; a law of a trace has none here.
pub fn reaching(
    program: &Checked,
    cfg: Config,
    steps: Allowance,
    hole: Span,
    most: usize,
    answers: &dyn Fn(Check) -> Vec<Value>,
) -> Vec<(Check, Vec<Reached>)> {
    let mut ctx = Ctx::watching(program, cfg, &Together::at_hole(hole, most, Meter::of(steps)));
    let mut found = Vec::new();
    for check in checks(ctx.prog) {
        // The test that another begins in comes to the hole for each of them.
        ctx.forget();
        ctx.watched.by.answers(answers(check));
        run_some(&mut ctx, check);
        let reached = ctx.watched.by.reached();
        if !reached.is_empty() {
            found.push((check, reached));
        }
    }
    found
}

/// Runs a check, of one that draws its values the first few runs. How it ends is a check's to say.
fn run_some(ctx: &mut Ctx<'_>, check: Check) {
    let p = ctx.prog;
    let decl = p.qualified(p.info(check.decl()));
    match check {
        Check::Row(table, i) => drop(run_case(ctx, table, i, &decl)),
        Check::Test(t) => drop(ctx.run_test(t, Vec::new())),
        Check::Property(_) | Check::Law(_) => {
            let Some(subject) = check.of_values(p) else { return };
            ctx.study(&mentions(p, subject.decl()));
            for run in 0..if subject.is_drawn(p) { DRAWS } else { 1 } {
                if let Ok(args) = args_of(ctx, subject, &decl, run) {
                    run_with(ctx, subject, &args);
                }
            }
        }
    }
}

/// What a value is drawn for.
#[derive(Clone, Copy, Debug)]
pub struct Place<'x> {
    pub ty: &'x Ty,
    pub labels: LabelSet,
}

/// What a law says of one trace.
#[derive(Clone, Debug)]
pub struct Said {
    /// `None`: it holds of every prefix. Else the fewest steps after which it does not, and the error that stopped it
    /// where it is not simply false.
    pub broke: Option<(usize, Option<Diag>)>,
    /// The start world, then the world after each step.
    pub worlds: Vec<World>,
}

impl<'p> Sampler<'p> {
    /// No run may take more evaluation steps than `steps` allows.
    pub fn new(program: &'p Checked, cfg: Config, steps: Allowance) -> Self {
        Sampler::with(program, cfg, false, Meter::of(steps))
    }

    fn with(program: &'p Checked, cfg: Config, all: bool, meter: Meter) -> Self {
        let mut quiet = Ctx::watching(program, cfg, &Together::of(false, meter.clone()));
        quiet.recalls();
        let ctx = Ctx::watching(program, cfg, &Together::of(all, meter));
        let laws = checks(&program.prog).into_iter().filter_map(|c| if let Check::Law(l) = c { Some(l) } else { None });
        let laws = laws.filter_map(|l| Some((l, Law::new(&program.prog, l)?))).collect();
        Sampler { ctx, laws, of_worlds: of_every_world(&program.prog), quiet }
    }

    /// One that also says which way each choice of a run went, by [`Self::came`].
    pub fn watching(program: &'p Checked, cfg: Config, steps: Allowance) -> Self {
        Sampler::with(program, cfg, true, Meter::of(steps))
    }

    /// What its runs came to since somebody last asked.
    pub fn came(&self) -> Came {
        self.ctx.watched.by.take()
    }

    /// The evaluation steps of everything it ran and is done with.
    pub fn spent(&self) -> u64 {
        self.ctx.watched.by.meter.spent()
    }

    /// Count so many evaluation steps, of something that is known and not run again.
    pub fn charge(&self, steps: u64) {
        self.ctx.watched.by.meter.charge(Took { steps, ..Took::default() });
    }

    /// Lean the draws from here on on what these mention.
    pub fn study(&mut self, mentions: &Mentions) {
        self.ctx.study(mentions);
    }

    /// An interpreter at the initial world, with a full budget.
    pub fn interp(&self) -> Result<Interp<'p>, Diag> {
        self.ctx.interp()
    }

    /// What [`Self::values`] has to know of a parameter.
    pub fn place<'x>(&self, x: &'x Param) -> Place<'x> {
        Place { ty: &x.ty, labels: self.ctx.marks.param(x) }
    }

    /// One value for each place, near what the world of `it` holds and near each other, but for what a place's labels
    /// hide from it. The places are written `at` a place of the source.
    pub fn values(
        &self,
        it: &mut Interp<'p>,
        rng: &mut Rng,
        at: Span,
        places: &[Place<'_>],
    ) -> Result<Vec<Value>, Diag> {
        let (world, known) = (it.world.clone(), self.ctx.known()?);
        let mut draw = Draw::new(rng, Around::world(&world), &self.ctx.fits, self.ctx.marks, &known);
        places.iter().map(|x| value(it, &mut draw, x.ty, x.labels).map_err(|e| e.into_diag(at))).collect()
    }

    /// A world of values of the states' types, whatever the laws say of it.
    pub fn any_world(&self, rng: &mut Rng) -> Result<World, Diag> {
        let mut it = self.interp()?;
        let known = self.ctx.known()?;
        let initial = it.world.clone();
        let mut draw = Draw::new(rng, Around::world(&initial), &self.ctx.fits, self.ctx.marks, &known);
        let mut states = Vec::new();
        for (s, at_first) in self.ctx.prog.states.iter().zip(&initial.states) {
            // States that must agree often do where half of them stay as they are at the beginning.
            states.push(if draw.keeps() {
                at_first.clone()
            } else {
                value(&mut it, &mut draw, &s.ty, self.ctx.marks.state(s)).map_err(|e| e.into_diag(s.info.span))?
            });
        }
        Ok(World::new(states))
    }

    /// [`Self::any_world`] that no law rules out; `None` when no try gave one.
    pub fn world(&self, rng: &mut Rng) -> Result<Option<World>, Diag> {
        for _ in 0..TRIES {
            let world = self.any_world(&mut Rng::new(rng.next_u64()))?;
            if self.allows(&world, rng)? {
                return Ok(Some(world));
            }
        }
        Ok(None)
    }

    /// Whether no law that says what every world is says it of this one, each asked with one set of its other
    /// parameters.
    pub fn allows(&self, world: &World, rng: &mut Rng) -> Result<bool, Diag> {
        for l in &self.of_worlds {
            let others = self.others(*l, world, rng)?;
            let said = self.says_in(&self.quiet, *l, world, &[], &others)?;
            if said.broke.is_some_and(|(_, stopped)| stopped.is_none()) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// One set of the parameters of a law besides its trace, near what `world` holds.
    pub fn others(&self, l: LawId, world: &World, rng: &mut Rng) -> Result<Vec<Value>, Diag> {
        let params = self.ctx.prog.law(l).params.iter().filter(|p| !matches!(p.ty, Ty::Trace(_)));
        let places: Vec<_> = params.map(|p| self.place(p)).collect();
        let mut it = self.interp()?;
        it.world = world.clone();
        self.values(&mut it, rng, self.ctx.prog.law(l).info.span, &places)
    }

    /// What `l` says of the trace that these calls make from `start`, with these other parameters in their order. A law
    /// over values is asked with them alone.
    pub fn says(&self, l: LawId, start: &World, calls: &[Rc<Event>], others: &[Value]) -> Result<Said, Diag> {
        self.says_in(&self.ctx, l, start, calls, others)
    }

    fn says_in(
        &self,
        ctx: &Ctx<'p>,
        l: LawId,
        start: &World,
        calls: &[Rc<Event>],
        others: &[Value],
    ) -> Result<Said, Diag> {
        match self.laws.get(&l) {
            Some(law) => says(ctx, law, start, calls, others),
            None => says_of_values(ctx, ctx.prog.law(l), start, others),
        }
    }

    /// Values smaller than `v`, the smallest first. A text that a pattern of the program takes has some among them that it
    /// takes too; the others may be of no type that `v` is of.
    pub fn smaller(&self, v: &Value) -> Vec<Value> {
        candidates(v, self.ctx.fits.tables())
    }

    /// Whether `v` is of the type `ty`, claims included.
    pub fn conforms(&self, v: &Value, ty: &Ty) -> bool {
        self.interp().is_ok_and(|mut it| matches!(it.conform_whole(v, ty), Ok(None)))
    }
}
