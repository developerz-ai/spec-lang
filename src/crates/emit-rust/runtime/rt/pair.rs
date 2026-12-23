//! A law over two traces: a run, and one beside it. The second begins in the same world and is the first with a few of
//! its calls left out, changed, or others added between them, drawn as the engine draws them. In neither does anything
//! happen but calls.

use super::Show;
use super::law::{Executed, Runs, random_event};
use super::program::{LawDecl, Program};
use super::rng::{Rng, seed_for};
use super::runner::Note;
use std::collections::BTreeMap;

/// How often the second run goes its own way, at most.
const EDITS: u64 = 4;

/// A program with such a law.
pub trait Pairs: Program {
    /// The number of the rule of a call that is traced, and how many arguments it has.
    fn called(event: &Self::Event) -> (usize, usize);
    /// `event` with the argument number `at` of `other`, a call of the same rule.
    fn with_argument(event: Self::Event, other: Self::Event, at: usize) -> Self::Event;
    /// What is drawn from here on begins at `seed`, and identities are counted from `ids`.
    fn chance_from(&mut self, _seed: u64, _ids: u64) {}
    /// How many identities were made.
    fn ids(&self) -> u64 {
        0
    }
    /// A call that is drawn, and the step that it is.
    fn step(&mut self, event: Self::Event, run: &mut Executed<Self>) -> Result<(), Note> {
        super::law::step(self, event, run)
    }
}

/// How many identities one call can make here.
const IDS: u64 = 1 << 20;

/// The chance of the two. A call draws from a row of its own, which is given by the call and by how many like it came
/// before: so what one caller is answered does not hang on what the others did.
struct Chances {
    /// Of the world of both.
    seed: u64,
    /// How often each call was made in this run, as text.
    made: BTreeMap<String, u64>,
    /// The number of each call of either run, in the order they were made, those of the first run first. Its identities
    /// are counted from there.
    numbers: BTreeMap<(String, u64), u64>,
    /// The number of the first.
    from: u64,
}

/// One of the two.
struct Side<P: Pairs> {
    m: P,
    chances: Chances,
    run: Executed<P>,
}

impl<P: Pairs> Side<P> {
    fn at(m: P, chances: Chances) -> Self {
        let run = Executed::at(m.world().clone(), m.clock());
        Side { m, chances, run }
    }

    /// False when it stops there.
    fn call(&mut self, event: P::Event) -> bool {
        let Chances { seed, made, numbers, from } = &mut self.chances;
        let call = event.show();
        let like = made.entry(call.clone()).or_default();
        let row = seed_for(*seed, &call, *like);
        let next = *from + numbers.len() as u64;
        let ids = *numbers.entry((call, *like)).or_insert(next) * IDS;
        *like += 1;
        self.m.chance_from(row, ids);
        self.run.stopped = self.m.step(event, &mut self.run).err();
        if self.m.ids() > ids + IDS {
            let what = format!("one call took more than {IDS} fresh ids, where two runs are compared");
            self.run.stopped = Some(Note::new("E-RUNTIME", what));
        }
        self.run.stopped.is_none()
    }

    fn draw(&mut self, rng: &mut Rng, law: &LawDecl<P>, rules: &[usize]) -> Result<Option<P::Event>, Note> {
        random_event(&mut self.m, rng, &law.mentions, rules)
    }
}

/// What the second run does where the first makes a call, and behind the last.
#[derive(Clone, Copy, Debug, Default)]
struct Place {
    /// How many calls of its own it makes first.
    own: u32,
    /// It does not make the call of the first.
    without: bool,
    /// It makes it with another argument.
    changed: bool,
}

fn places(rng: &mut Rng, n: usize) -> Vec<Place> {
    let mut places = vec![Place::default(); n + 1];
    for _ in 0..=rng.below(EDITS) {
        let at = rng.count(n as u64 + 1);
        let how = rng.below(4);
        let Some(place) = places.get_mut(at) else { continue };
        match how {
            0 | 1 if at < n => place.without = true,
            2 if at < n => place.changed = true,
            _ => place.own += 1,
        }
    }
    places
}

/// Two runs of up to `steps` calls and a few from where `m` stands, in a world of `seed`.
pub fn runs<P: Pairs>(m: P, rng: &mut Rng, law: &LawDecl<P>, steps: u32, seed: u64) -> Result<Runs<P>, Note> {
    let chances = Chances { seed, made: BTreeMap::new(), numbers: BTreeMap::new(), from: m.ids() / IDS + 1 };
    let mut first = Side::at(m.clone(), chances);
    for _ in 0..steps {
        match first.draw(rng, law, law.traced) {
            Ok(None) => break,
            Ok(Some(event)) => {
                if !first.call(event) {
                    break;
                }
            }
            Err(note) => {
                first.run.stopped = Some(note);
                break;
            }
        }
    }
    let Side { run: first, chances, .. } = first;
    let mut second = Side::at(m, Chances { made: BTreeMap::new(), ..chances });
    let mut ends = vec![(0, 0)];
    'run: for (at, place) in places(rng, first.steps().len()).into_iter().enumerate() {
        for _ in 0..place.own {
            let Some(own) = second.draw(rng, law, law.traced)? else { continue };
            // The order in which what a call causes would come.
            rng.next_u64();
            let goes_on = second.call(own);
            ends.push((at, second.run.steps().len()));
            if !goes_on {
                break 'run;
            }
        }
        let Some((event, ..)) = first.steps().get(at) else { break };
        let event = match place {
            Place { without: true, .. } => None,
            Place { changed: true, .. } => changed(&mut second, rng, law, event)?,
            Place { .. } => Some(event.clone()),
        };
        let goes_on = event.is_none_or(|event| second.call(event));
        ends.push((at + 1, second.run.steps().len()));
        if !goes_on {
            break;
        }
    }
    Ok(Runs { first, second: Some(second.run), ends })
}

/// The call with one of its arguments taken from another call of its rule, drawn where the second run is; `None` when it
/// has none, or when there is no other call there.
fn changed<P: Pairs>(
    second: &mut Side<P>,
    rng: &mut Rng,
    law: &LawDecl<P>,
    event: &P::Event,
) -> Result<Option<P::Event>, Note> {
    let (rule, args) = P::called(event);
    if args == 0 {
        return Ok(None);
    }
    let other = second.draw(rng, law, &[rule])?;
    Ok(other.map(|other| P::with_argument(event.clone(), other, rng.count(args as u64))))
}
