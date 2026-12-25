//! One guess alone in the program, as somebody would add it: `test` passes it, and so do many more traces, longer ones,
//! and other draws. Then the mistake that it is offered for.

use super::forms::{Asks, Guess, snake};
use super::scratch::{file, law};
use super::sieve::Held;
use super::weigh::with_mistake;
use super::{Hard, Heard, Mistake, Offer, Unseen, adds};
use crate::{Loaded, Overlay, Project};
use spec_lang_cache::Store;
use spec_lang_diag::contract::Counterexample as Broken;
use spec_lang_engine::display::{show_in, show_param};
use spec_lang_ir::*;
use spec_lang_mutate::Mutant;
use spec_lang_syntax::{FileId, Span, format};
use spec_lang_testing::{
    Allowance, Came, Check, CheckResult, Config, Counterexample, Evidence, Judged, Runner, Sampler, Status, UNSAID,
    Uncovered, What, uncovered, undecided,
};
use spec_lang_types::Checked;
use spec_lang_world::{Rng, seed_for};
use std::collections::BTreeSet;

/// So many of its mistakes are tried until one shows with the traces that `test` draws.
pub(super) const SHOWS: usize = 6;

/// So many more checks like that of `test` a law has to pass: of a trace, and of values.
const TRACED: u32 = 5;
const DRAWN: u32 = 20;

/// Then so many with four times the traces, each a quarter as long: what is false after one step alone is false in a
/// world that is rare, and each trace begins in another.
const SHORT: u32 = 20;

/// After so many evaluation steps a law is not tried any harder.
const ENOUGH: u64 = 60_000_000;

/// So many times the size of an argument is doubled when a law is tried harder than `test` tries it.
const GROWTH: u32 = 5;

/// So many seeds are tried for a run that shows a mistake.
const SEEDS: u64 = 4;

/// What one check may take: a program with a mistake may have no end.
const ALLOWED: Allowance = Allowance { together: 100_000_000, each: 1_000_000 };

/// The same for a check that is run on many threads. Together they may take what they take: where that ends which run
/// is stopped hangs on how many there are.
const EACH: Allowance = Allowance { together: u64::MAX, ..ALLOWED };

/// What a guess needs has to be so in each of so many looks, or it was hardly asked.
const LOOKS: u32 = 4;

/// Where guesses are tried alone.
pub(super) struct Bench<'a> {
    pub(super) project: &'a Project,
    pub(super) base: &'a Loaded<Checked>,
    pub(super) config: Config,
    pub(super) store: &'a Store,
    pub(super) heard: Heard<'a>,
}

pub(super) enum Tried {
    Stands(Box<Offer>),
    Broke,
    /// It held, and no run came to a place where it could break.
    Unseen(Unseen),
    /// It asks nothing, or no mistake shows with what `test` draws.
    Idle,
}

/// The program with one more law.
struct With {
    texts: Overlay,
    loaded: Loaded<Checked>,
    law: LawId,
}

impl Bench<'_> {
    fn p(&self) -> &Program {
        &self.base.program.prog
    }

    pub(super) fn try_out(
        &self,
        held: &Held,
        mistakes: &[(&Mutant, Option<String>)],
        names: &mut BTreeSet<String>,
    ) -> Tried {
        let (p, g) = (self.p(), &held.guess);
        let name = self.free(&g.name, names);
        let Some(text) = law(p, g, &name, (!held.is_whole).then_some(&held.rules)) else { return Tried::Broke };
        let text = format(FileId(0), &text).map_or(text, |laid_out| laid_out.trim_end().to_string());
        let Some(with) = self.with(g.home, &name, &text) else { return Tried::Broke };
        for never in &g.never {
            let met = self.looks_that_meet(g, never);
            if met < LOOKS {
                return self.for_want_of(g, never, met);
            }
        }
        let hard = match self.attack(&with) {
            Ok(hard) => hard,
            Err(why) => return why.for_a_law(&g.says),
        };
        for (m, noticed_by) in mistakes.iter().take(SHOWS) {
            let Some((run, no)) = self.shows(&with, m, g.home, &name) else { continue };
            let at = p.location(m.span).to_string();
            let mistake =
                Mistake { at, was: m.was(p).to_string(), is: m.text.clone(), run, noticed_by: noticed_by.clone() };
            let module = p.module(g.home).name.clone();
            names.insert(name.clone());
            return Tried::Stands(Box::new(Offer {
                name,
                says: self.says(held),
                yes: adds(&module, text.clone()),
                no: no.map(|test| adds(&module, test)),
                law: text,
                hard,
                catches: 0,
                alone: 0,
                mistake,
                module,
            }));
        }
        Tried::Idle
    }

    /// Whether the function goes the way that no run of a law went, once it is called by itself: then the law never sends
    /// it there. What reads a text again has a branch for the empty one, and what writes such texts writes none.
    fn is_open(&self, program: &Checked, u: &Uncovered) -> bool {
        let DeclRef::Fn(f) = u.decl else { return false };
        let p = &program.prog;
        let config = Config { jobs: 1, digests: false, ..self.config };
        let mut sampler = Sampler::watching(program, config, ALLOWED);
        sampler.study(&mentions(p, u.decl));
        let of = p.func(f);
        if !of.generics.is_empty() {
            return false;
        }
        let places: Vec<_> = of.params.iter().map(|x| sampler.place(x)).collect();
        for run in 0..u64::from(self.config.runs) * 20 {
            let mut rng = Rng::new(seed_for(self.config.seed, "laws#alone", run));
            let Ok(mut it) = sampler.interp() else { return false };
            let Ok(args) = sampler.values(&mut it, &mut rng, of.info.span, &places) else { return false };
            // How it ends does not matter here, only where it went.
            drop(it.call_fn(f, &[], args.into_iter().map(Some).collect()));
        }
        let came = sampler.came();
        let mut missed = uncovered(p, &came, [u.decl]);
        missed.extend(undecided(p, &came, [u.decl]));
        !missed.iter().any(|m| (m.at, m.missing) == (u.at, u.missing))
    }

    /// In how many looks something that is drawn makes `never` false, asked as the guess is. A look is 200 draws or 50
    /// traces where `test` makes half and four times as many.
    fn looks_that_meet(&self, g: &Guess, never: &str) -> u32 {
        let never = Guess { claim: never.to_string(), ..g.clone() };
        let name = self.free(&format!("{}_never", g.name), &BTreeSet::new());
        let with = law(self.p(), &never, &name, None).and_then(|text| self.with(g.home, &name, &text));
        let Some(with) = with else { return 0 };
        let Config { seed, runs, traces, .. } = self.config;
        let meets = |n: &u32| {
            let config =
                Config { seed: seed.wrapping_add((*n).into()), runs: runs * 2, traces: traces / 4, ..self.config };
            let config = Config { digests: false, verdict_only: true, ..config };
            let mut runner = Runner::allowed(&with.loaded.program, config, EACH).growing(GROWTH);
            runner.check(Check::Law(with.law)).check.diag.is_some_and(|d| d.code == "F-LAW")
        };
        u32::try_from((1..=LOOKS).take_while(meets).count()).unwrap_or(0)
    }

    /// A guess about a function says what nobody drew: whoever has a test with such values knows more.
    fn for_want_of(&self, g: &Guess, never: &str, met: u32) -> Tried {
        let of = if let Asks::Values { of, .. } = &g.asks { of.first() } else { None };
        let Some(f) = of else { return Tried::Idle };
        let what = never.strip_prefix("not (").and_then(|what| what.strip_suffix(')')).unwrap_or(never).to_string();
        let at = self.p().location(self.p().func(*f).info.name_span).to_string();
        let how = if met == 0 { "was never true" } else { "was hardly ever true" }.to_string();
        Tried::Unseen(Unseen { at, what, how, says: vec![g.says.clone()] })
    }

    /// What the guess says, and of whose calls where it is not of all.
    fn says(&self, held: &Held) -> String {
        let says = &held.guess.says;
        let of_all =
            held.is_whole || matches!(held.guess.asks, Asks::Values { .. } | Asks::Steps { only: Some(_), .. });
        if of_all {
            return says.clone();
        }
        let names: Vec<String> = held.rules.iter().map(|r| format!("`{}`", self.p().rule(*r).info.name)).collect();
        let does = if names.len() == 1 { "does" } else { "do" };
        format!("{says}, whatever {} {does}", crate::story::listed(&names))
    }

    fn free(&self, name: &str, names: &BTreeSet<String>) -> String {
        let is_taken = |name: &str| names.contains(name) || self.p().own().any(|d| self.p().info(d).name == name);
        let name = snake(name);
        let numbered = (2..).map(|n| format!("{name}_{n}"));
        std::iter::once(name.clone()).chain(numbered).find(|name| !is_taken(name)).unwrap_or_default()
    }

    /// The program with `text` behind what the module says.
    fn with(&self, home: ModuleId, name: &str, text: &str) -> Option<With> {
        let path = file(self.project, self.p(), home)?;
        let whole = format!("{}\n{text}\n", self.project.texts(&Overlay::new()).get(&path)?);
        let texts = Overlay::from([(path, Some(whole))]);
        let loaded = self.project.check_known(&texts, self.store).ok()?;
        let law = law_called(&loaded, home, name)?;
        Some(With { texts, loaded, law })
    }

    /// The check of `test`, then the same with larger arguments and another seed each time, then traces that are five
    /// times as long, then many short ones, until the steps are spent.
    fn attack(&self, with: &With) -> Result<Hard, Fell> {
        let program = &with.loaded.program;
        let is_of_traces = program.prog.law(with.law).trace().is_some();
        let Config { seed, traces, steps, .. } = self.config;
        let again = |n: u32| Config { seed: seed.wrapping_add(n.into()), ..self.config };
        let rounds: Vec<Config> = if is_of_traces {
            let long = Config { traces: traces / 2, steps: steps * 5, ..again(TRACED + 1) };
            let short = |n| Config { traces: traces * 4, steps: (steps / 4).max(1), ..again(TRACED + 1 + n) };
            (0..=TRACED).map(again).chain([long]).chain((1..=SHORT).map(short)).collect()
        } else {
            (0..=DRAWN).map(again).collect()
        };
        let (mut hard, mut came, mut spent) = (Hard::default(), Came::default(), 0);
        for (n, config) in rounds.into_iter().enumerate() {
            let config = Config { digests: false, verdict_only: true, ..config };
            // First as `test` asks it, for that is what it has to pass.
            let growth = if n == 0 { 0 } else { GROWTH };
            let mut runner = Runner::tracing(program, config, EACH).growing(growth);
            let Judged { check, came: of_it, .. } = runner.check(Check::Law(with.law));
            match (check.status, check.ran_out(), n) {
                (Status::Pass, ..) => {}
                (_, true, 0) => return Err(Fell::AsksNothing),
                (_, true, _) => break,
                _ => return Err(self.fallen(program, with.law, &check)),
            }
            if check.vacuous || !check.unmet.is_empty() && n == 0 {
                return Err(Fell::AsksNothing);
            }
            hard.add(&check);
            came.add(of_it);
            spent += check.took.steps;
            // The next takes as much, or somewhat more.
            if spent + check.took.steps > ENOUGH {
                break;
            }
        }
        hard.largest = came.largest;
        let p = &program.prog;
        let reached = with.loaded.index().reached(&[DeclRef::Law(with.law)]).into_iter().map(|e| e.r);
        let is_own = |d: &DeclRef| {
            matches!(d, DeclRef::Fn(_) | DeclRef::Rule(_)) && p.module(p.info(*d).module).library.is_none()
        };
        let reached: Vec<DeclRef> = reached.filter(is_own).collect();
        let mut missed = uncovered(p, &came, reached.iter().copied());
        missed.extend(undecided(p, &came, reached));
        let hides = |u: &&Uncovered| match u.what {
            What::Edge => false,
            // Somebody who is never refused was let in everywhere.
            What::Guard => u.missing == "accepted",
            _ => true,
        };
        let of_values = with.loaded.program.prog.law(with.law).trace().is_none();
        let is_open = |u: &Uncovered| of_values && self.is_open(program, u);
        match missed.iter().filter(hides).find(|u| !is_open(u)) {
            Some(u) => Err(Fell::Unseen(Unseen {
                at: p.location(u.at).to_string(),
                what: in_a_line(p.snippet(u.at)),
                how: format!("was never {}", u.missing),
                says: Vec::new(),
            })),
            None => Ok(hard),
        }
    }

    /// A law that is false, or has no answer; or one that a run said nothing of, for something else stopped it.
    fn fallen(&self, program: &Checked, law: LawId, check: &CheckResult) -> Fell {
        let p = &program.prog;
        let own = p.info(DeclRef::Law(law)).span;
        let is_its_own = |at: Span| at.file == own.file && own.lo <= at.lo && at.hi <= own.hi;
        let stopped = check.diag.as_ref().filter(|d| d.code != "F-LAW").and_then(|d| Some((d, d.span?)));
        match stopped.filter(|(_, at)| !is_its_own(*at)) {
            Some((d, at)) => Fell::Unseen(Unseen {
                at: p.location(at).to_string(),
                what: in_a_line(p.snippet(at)),
                how: format!("stopped a run with {}", d.code),
                says: Vec::new(),
            }),
            None => Fell::Broke,
        }
    }

    /// The run on which the law is false of the program with this mistake, as `test` would show it, and a test that is
    /// green there and red today.
    fn shows(&self, with: &With, m: &Mutant, home: ModuleId, name: &str) -> Option<(Vec<String>, Option<String>)> {
        let texts = with_mistake(self.project, self.p(), &with.texts, m)?;
        let changed = self.project.check_known(&texts, self.store).ok()?;
        let q = &changed.program.prog;
        // A mistake may stop a run before it makes the law false: other draws come to the one before the other.
        let look = |n: u64| {
            let seed = self.config.seed.wrapping_add(n);
            let quick = Config { digests: false, verdict_only: true, seed, ..self.config };
            let red = Runner::allowed(&changed.program, quick, EACH).check(Check::Law(with.law)).check.diag?;
            if red.code != "F-LAW" {
                return Some((red, None));
            }
            // On one thread, for how small the run gets hangs on the steps that are left for that.
            let config = Config { jobs: 1, verdict_only: false, ..quick };
            let judged = Runner::allowed(&changed.program, config, ALLOWED).check(Check::Law(with.law));
            judged.check.diag.map(|d| (d, judged.found.map(|f| f.case)))
        };
        let (d, case) = (0..SEEDS).map_while(look).find(|(d, _)| d.code == "F-LAW")?;
        let (run, test) = match (&d.counterexample, case) {
            (Some(c), _) => (lines(c), of_a_run(c, &q.module(home).name, name)),
            (None, Some(Counterexample::Args(args))) => {
                let of = q.law(with.law);
                let values = of.params.iter().zip(&args);
                let run = values.clone().map(|(x, v)| format!("{} = {}", x.name, show_param(q, x, v))).collect();
                let lets = values.map(|(x, v)| {
                    format!("  let {} = {};\n", x.name, show_in(q, q.labels_of(&x.labels, &x.ty), v, home))
                });
                let claim = q.snippet(of.body.span);
                let test =
                    format!("test {name}_may_fail = {{\n{}  assert not ({claim});\n}}", lets.collect::<String>());
                (run, Some(test))
            }
            _ => return None,
        };
        let is_green = |texts: &Overlay, test: &str| self.is_green(texts, home, &format!("{name}_may_fail"), test);
        let test = test.and_then(|t| Some(format(FileId(0), &t).ok()?.trim_end().to_string()));
        let test = test.filter(|t| is_green(&with.texts, t) == Some(false) && is_green(&texts, t) == Some(true));
        Some((run, test))
    }

    /// Whether a test passes in the program with these texts; `None` when it is none.
    fn is_green(&self, texts: &Overlay, home: ModuleId, name: &str, test: &str) -> Option<bool> {
        let path = file(self.project, self.p(), home)?;
        let whole = format!("{}\n{test}\n", texts.get(&path)?.as_ref()?);
        let mut texts = texts.clone();
        texts.insert(path, Some(whole));
        let there = self.project.check_known(&texts, self.store).ok()?;
        let q = &there.program.prog;
        let Ok(DeclRef::Test(t)) = q.find_decl(&format!("{}.{name}", q.module(home).name)) else { return None };
        let judged = Runner::allowed(&there.program, self.config, ALLOWED).check(Check::Test(t));
        Some(judged.check.status == Status::Pass)
    }
}

/// Where the run starts, its calls, and what the last of them changed. The test to paste is an answer of its own.
fn lines(c: &Broken) -> Vec<String> {
    let steps = c.steps();
    let own = steps.lines().take_while(|line| line.trim() != "as a test:").filter(|line| !line.trim().is_empty());
    own.map(|line| line.trim().to_string()).collect()
}

/// The test that a counterexample gives, asking that the law does not hold there. A law whose claim has no short form in
/// a test is false of what the last call left, so the test asks for that.
fn of_a_run(c: &Broken, home: &str, name: &str) -> Option<String> {
    let test = c.test.replacen(&format!("test {name}_counterexample"), &format!("test {name}_may_fail"), 1);
    if let Some((before, claim)) = test.rsplit_once("  assert ") {
        let claim = claim.trim_end().strip_suffix('}')?.trim_end().strip_suffix(';')?;
        return Some(format!("{before}  assert not ({claim});\n}}"));
    }
    let (calls, _) = test.rsplit_once(&format!("  {UNSAID}"))?;
    let left = c.changed.iter().filter_map(|line| {
        let (place, values) = line.strip_prefix(home)?.strip_prefix('.')?.split_once(": ")?;
        let (_, after) = values.split_once(" -> ")?;
        (after != "absent").then(|| format!("  assert {place} == {after};\n"))
    });
    let left: String = left.collect();
    (!left.is_empty()).then(|| format!("{calls}{left}}}"))
}

fn law_called(there: &Loaded<Checked>, home: ModuleId, name: &str) -> Option<LawId> {
    let q = &there.program.prog;
    match q.find_decl(&format!("{}.{name}", q.module(home).name)) {
        Ok(DeclRef::Law(l)) => Some(l),
        _ => None,
    }
}

/// Why a guess is not offered.
enum Fell {
    Broke,
    AsksNothing,
    Unseen(Unseen),
}

impl Fell {
    fn for_a_law(self, says: &str) -> Tried {
        match self {
            Fell::Broke => Tried::Broke,
            Fell::AsksNothing => Tried::Idle,
            Fell::Unseen(place) => Tried::Unseen(Unseen { says: vec![says.to_string()], ..place }),
        }
    }
}

fn in_a_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Hard {
    fn add(&mut self, check: &CheckResult) {
        match &check.evidence {
            Evidence::Traces(t) => {
                self.runs += t.judged;
                self.lawful += t.lawful;
                self.steps = self.steps.max(t.steps);
            }
            Evidence::Sampled(n) => self.runs += n,
            Evidence::Example | Evidence::Assumed(_) => {}
        }
    }
}
