//! What is at hand of the queue and of the runs is just what a walk over them finds, after the commits of every program of
//! the corpus: of the first thousand each, and then one in two hundred; fewer while there is much to go through.
#![allow(clippy::panic, clippy::unwrap_used)]

use super::machine::Machine;
use super::run_all;
use super::value::Value;
use crate::facts::drawn::{corpus, runs};
use crate::program::Index;
use spec_lang_ir::StateId;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Where the program is that is asked about, 0 for none: other tests run programs at the same time, and what those commit
/// counts for nothing.
static ASKED: AtomicUsize = AtomicUsize::new(0);
/// How many commits that program has made, and how often there was something to compare in any.
static COMMITS: AtomicUsize = AtomicUsize::new(0);
static COMPARED: AtomicUsize = AtomicUsize::new(0);
/// Each of so many commits of a program is asked, then one in `SELDOM`: some make a hundred thousand.
const EACH: usize = 1_000;
const SELDOM: usize = 200;
/// Of what so many entries hold, each commit is asked; of twice as many every second.
const MANY: usize = 10;

impl Machine<'_> {
    /// `Kernel.index` makes the indices again; those that every write kept are the same.
    pub(super) fn index_holds(&self) {
        if ASKED.load(Ordering::Relaxed) != std::ptr::from_ref(self.lir).addr() {
            return;
        }
        let Some(index) = self.kernel().and_then(|k| k.index.as_ref()) else { return };
        let before = COMMITS.fetch_add(1, Ordering::Relaxed);
        let held: usize = self.kernel().map_or(0, |k| {
            let runs = k.runs.iter().map(|t| t.runs);
            runs.chain([k.queue]).map(|s| self.world[s.index()].size_of_copy()).sum()
        });
        let every = if before < EACH { 1 } else { SELDOM }.max(held / MANY);
        if !before.is_multiple_of(every) {
            return;
        }
        let mut again = self.fork();
        assert!(again.joined(index.again, Vec::new()).is_ok(), "the indices are not made again");
        for s in &index.states {
            let [kept, made] = [self, &again].map(|m| m.by_place(index, *s));
            assert_eq!(kept, made, "{}: as the writes kept it, and as the table says", self.lir.state(*s).info.name);
            COMPARED.fetch_add(usize::from(made.size_of_copy() > 0), Ordering::Relaxed);
        }
    }

    /// An index, with the numbers of what waits in the queue as places in it: they need not begin at 0.
    fn by_place(&self, index: &Index, s: StateId) -> Value<'_> {
        let own = &self.world[s.index()];
        let (Some(_), [arrivals, lanes, ..]) = (index.came, index.states.as_slice()) else { return own.clone() };
        let Value::List(arrived) = &self.world[arrivals.index()] else { return own.clone() };
        let places = |numbers: &Value<'_>| {
            let Value::List(numbers) = numbers else { panic!("a list of numbers") };
            numbers.iter().map(|n| arrived.binary_search(n).unwrap()).collect::<Vec<_>>()
        };
        let place = |n: usize| Value::Int(n as i128);
        let list = |of: Vec<usize>| Value::List(Rc::new(of.into_iter().map(place).collect()));
        match own {
            Value::List(_) if s == *arrivals => list(places(own)),
            Value::Map(all) if s == *lanes => {
                Value::Map(all.iter().map(|(lane, numbers)| (lane.clone(), list(places(numbers)))).collect())
            }
            _ => own.clone(),
        }
    }
}

#[test]
fn an_index_has_what_the_table_says() {
    let mut programs = 0;
    for (_, lir) in corpus() {
        if lir.kernel.as_ref().is_some_and(|k| k.index.is_some()) {
            COMMITS.store(0, Ordering::Relaxed);
            ASKED.store(std::ptr::from_ref(&lir).addr(), Ordering::Relaxed);
            run_all(&lir, runs());
            ASKED.store(0, Ordering::Relaxed);
            programs += 1;
        }
    }
    let compared = COMPARED.load(Ordering::Relaxed);
    println!("{programs} programs, {compared} indices that had something");
    assert!(programs > 10 && compared > 1_000, "{programs} programs, {compared} indices that had something");
}
