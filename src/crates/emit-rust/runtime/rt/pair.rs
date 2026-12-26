//! A law over two traces: a run, and one beside it. The second begins in the same world and does what the first does, with
//! a few of its choices left out, changed, or others added between them, drawn as the engine draws them.

use super::Show;
use super::close::Close;
use super::draw::LONG;
use super::law::{Executed, Next, Runs, random_event, step};
use super::program::Program;
use super::rng::{Rng, seed_for};
use super::runner::Note;
use std::collections::BTreeMap;

/// How often the second run goes its own way, at most.
const EDITS: u64 = 4;

/// A program with such a law. Where nothing waits in it a run is calls alone.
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
    /// What happens next in a trace of this law, a `close` one or any other; `None` when nothing can.
    fn chosen(
        &mut self,
        rng: &mut Rng,
        law: usize,
        close: Option<&mut Close<Self>>,
    ) -> Result<Option<Next<Self::Event>>, Note> {
        let law = &Self::laws()[law];
        let rules = Close::rules(close.as_deref(), law);
        Ok(random_event(self, rng, &law.mentions, &rules, close)?.map(Next::Call))
    }
    /// Does it, and the steps that it is; false when it is not possible here.
    fn happens(&mut self, _rng: &mut Rng, next: &Next<Self::Event>, run: &mut Executed<Self>) -> Result<bool, Note> {
        let Next::Call(event) = next else { return Ok(false) };
        step(self, event.clone(), run)
    }
}

/// How many identities one choice can make here.
const IDS: u64 = 1 << 20;

/// One thing that happens, and where the numbers begin that say which of several comes first while it does.
#[derive(Clone, Debug)]
struct Choice<E> {
    next: Next<E>,
    order: u64,
}

/// The chance of the two. A call draws from a row of its own, which is given by the call and by how many like it came
/// before: so what one caller is answered does not hang on what the others did.
struct Chances {
    /// Of the world of both.
    seed: u64,
    /// How often each choice was made in this run, as text: a call as it is shown, any other by its order.
    made: BTreeMap<String, u64>,
    /// The number of each choice of either run, in the order they were made, those of the first run first. Its identities
    /// are counted from there.
    numbers: BTreeMap<(String, u64), u64>,
    /// The number of the first.
    from: u64,
}

/// One of the two.
struct Side<P: Pairs> {
    m: P,
    law: usize,
    chances: Chances,
    run: Executed<P>,
}

impl<P: Pairs> Side<P> {
    fn at(m: P, law: usize, chances: Chances) -> Self {
        let run = Executed::at(m.world().clone(), m.clock());
        Side { m, law, chances, run }
    }

    /// Whether it was possible; `None`: the run stops there.
    fn does(&mut self, choice: &Choice<P::Event>, rng: &mut Rng) -> Option<bool> {
        let done = self.tries(choice, rng);
        done.map_err(|note| self.run.stopped = Some(note)).ok()
    }

    fn tries(&mut self, Choice { next, order }: &Choice<P::Event>, rng: &mut Rng) -> Result<bool, Note> {
        let Chances { seed, made, numbers, from } = &mut self.chances;
        let call = if let Next::Call(event) = next { Some(event.show()) } else { None };
        let is_call = call.is_some();
        let what = call.unwrap_or_else(|| order.to_string());
        let like = made.entry(what.clone()).or_default();
        let row = if is_call { seed_for(*seed, &what, *like) } else { *order };
        let number = *from + numbers.len() as u64;
        let ids = *numbers.entry((what, *like)).or_insert(number) * IDS;
        *like += 1;
        self.m.chance_from(row, ids);
        let done = self.m.happens(rng, next, &mut self.run)?;
        if self.m.ids() > ids + IDS {
            let what = format!("one call took more than {IDS} fresh ids, where two runs are compared");
            return Err(Note::new("E-RUNTIME", what));
        }
        Ok(done)
    }
}

/// What the second run does where the first makes a choice, and behind the last.
#[derive(Clone, Copy, Debug, Default)]
struct Place {
    /// How many choices of its own it makes first.
    own: u32,
    /// It does not do what the first does.
    without: bool,
    /// It makes that call with another argument.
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

/// Two runs of up to `steps` choices and a few from where `m` stands, in a world of `seed`.
pub fn runs<P: Pairs>(
    m: P,
    rng: &mut Rng,
    law: usize,
    mut close: Option<Close<P>>,
    steps: u32,
    seed: u64,
) -> Result<Runs<P>, Note> {
    let chances = Chances { seed, made: BTreeMap::new(), numbers: BTreeMap::new(), from: m.ids() / IDS + 1 };
    let mut first = Side::at(m.clone(), law, chances);
    // Each with how many steps there were after it.
    let mut made: Vec<(Choice<P::Event>, usize)> = Vec::new();
    for _ in 0..steps {
        if first.run.steps().len() >= LONG {
            break;
        }
        let next = match first.m.chosen(rng, law, close.as_mut()) {
            Ok(Some(next)) => next,
            Ok(None) => break,
            Err(note) => {
                first.run.stopped = Some(note);
                break;
            }
        };
        let choice = Choice { next, order: rng.state() };
        match first.does(&choice, rng) {
            Some(true) => made.push((choice, first.run.steps().len())),
            Some(false) => {}
            None => break,
        }
    }
    let Side { run: first, chances, .. } = first;
    let mut second = Side::at(m, law, Chances { made: BTreeMap::new(), ..chances });
    let (mut ends, mut done) = (vec![(0, 0)], 0);
    'run: for (at, place) in places(rng, made.len()).into_iter().enumerate() {
        for _ in 0..place.own {
            let Some(next) = second.m.chosen(rng, law, None)? else { continue };
            if !turn(&mut second, &mut ends, done, Some(Choice { next, order: rng.next_u64() })) {
                break 'run;
            }
        }
        let Some((choice, steps)) = made.get(at) else { break };
        let choice = match place {
            Place { without: true, .. } => None,
            Place { changed: true, .. } => changed(&mut second, rng, choice)?,
            Place { .. } => Some(choice.clone()),
        };
        done = *steps;
        if !turn(&mut second, &mut ends, done, choice) {
            break;
        }
    }
    Ok(Runs { first, second: Some(second.run), ends })
}

/// What the second run does while the first comes to `done` steps, which is one place more where the law is asked about
/// both. False when it stops there.
fn turn<P: Pairs>(
    second: &mut Side<P>,
    ends: &mut Vec<(usize, usize)>,
    done: usize,
    choice: Option<Choice<P::Event>>,
) -> bool {
    let goes_on = choice.is_none_or(|choice| second.does(&choice, &mut Rng::new(choice.order)).is_some());
    ends.push((done, second.run.steps().len()));
    goes_on
}

/// The call with one of its arguments taken from another call of its rule, drawn where the second run is; `None` when it
/// has none, when there is no other call there, and when it is no call.
fn changed<P: Pairs>(
    second: &mut Side<P>,
    rng: &mut Rng,
    Choice { next, order }: &Choice<P::Event>,
) -> Result<Option<Choice<P::Event>>, Note> {
    let Next::Call(event) = next else { return Ok(None) };
    let (rule, args) = P::called(event);
    if args == 0 {
        return Ok(None);
    }
    let other = random_event(&mut second.m, rng, &P::laws()[second.law].mentions, &[rule], None)?;
    let other = other.map(|other| P::with_argument(event.clone(), other, rng.count(args as u64)));
    Ok(other.map(|event| Choice { next: Next::Call(event), order: *order }))
}
