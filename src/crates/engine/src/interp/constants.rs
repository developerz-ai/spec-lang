//! Constants: each is evaluated once for all interpreters of a program ([`Shared`]).
//!
//! Nobody can tell. A constant names no state and has no effect, so it is the same value wherever it is read. What
//! evaluating it took, in steps and in depth, is spent by every fork that reads it for the first time: a run comes to
//! the end of its budget where it would if it evaluated the constant itself. One that fails is evaluated in every run
//! that reads it, and so is each one for whoever is told of every step. Who watches the premises of a test or a law
//! misses nothing: no constant runs what is written there.

use super::{Interp, Shared};
use crate::error::Halted;
use crate::eval::Env;
use crate::value::Value;
use spec_lang_ir::ConstId;
use std::cell::RefCell;
use std::rc::Rc;

/// A constant that was evaluated.
#[derive(Clone, Debug)]
pub(super) struct Constant {
    pub(super) value: Value,
    /// The evaluation steps of its own expression, and how many of them were in each other. Those of the constants it
    /// reads are apart.
    pub(super) steps: u64,
    pub(super) depth: u32,
    pub(super) reads: Vec<Inner>,
}

/// A constant that another one reads, where it does so first.
#[derive(Clone, Copy, Debug)]
pub(super) struct Inner {
    id: ConstId,
    /// How many evaluations of the other one are around it.
    depth: u32,
}

/// The constants as far as they were read, by [`ConstId`].
#[derive(Clone, Debug)]
pub(super) struct Constants {
    made: Rc<RefCell<Vec<Option<Constant>>>>,
    /// Which of them this interpreter has read.
    pub(super) read: Vec<bool>,
    pub(super) shared: Shared,
    /// The one that is evaluated now.
    making: Option<Making>,
    /// The steps that reading them for the first time has taken.
    pub(super) paid: u64,
    /// In the order in which they were read for the first time, but for those that this one began with.
    news: Vec<ConstId>,
    /// Those that were read while so many calls listen ([`super::recall`]).
    pub(super) heard: Vec<ConstId>,
    pub(super) listens: u32,
}

/// How far a run has read constants.
#[derive(Clone, Copy, Debug)]
pub(super) struct Read {
    news: usize,
    paid: u64,
    heard: usize,
}

#[derive(Clone, Debug)]
struct Making {
    /// The depth that was left where it began, and the least since.
    from: u32,
    deepest: u32,
    reads: Vec<Inner>,
    /// The steps of the constants that were read for the first time.
    theirs: u64,
}

impl Constants {
    pub(super) fn none_of(all: usize, shared: Shared) -> Constants {
        let made = Rc::new(RefCell::new(vec![None; all]));
        Constants {
            made,
            read: vec![false; all],
            shared,
            making: None,
            paid: 0,
            news: Vec::new(),
            heard: Vec::new(),
            listens: 0,
        }
    }

    fn is_new(&mut self, c: ConstId) {
        if !std::mem::replace(&mut self.read[c.index()], true) {
            self.news.push(c);
        }
    }

    /// Whether one is evaluated now.
    pub(super) fn is_making(&self) -> bool {
        self.making.is_some()
    }

    /// An evaluation begins with so much depth left.
    pub(super) fn goes_to(&mut self, depth_left: u32) {
        if let Some(making) = &mut self.making {
            making.deepest = making.deepest.min(depth_left);
        }
    }

    /// What another interpreter has made of `c`, if this one and its forks have not.
    fn hear(&self, c: ConstId) {
        if let Some(slot @ None) = self.made.borrow_mut().get_mut(c.index()) {
            *slot = self.shared.constant(c);
        }
    }

    fn value(&self, c: ConstId) -> Option<Value> {
        self.hear(c);
        Some(self.made.borrow().get(c.index())?.as_ref()?.value.clone())
    }

    /// The constants that reading `c` reads for the first time, itself first, with the steps and the depth that
    /// evaluating them takes. `None` where one of them is not known.
    fn taken(&self, c: ConstId) -> Option<(Vec<ConstId>, u64, u32)> {
        let (mut new, mut steps, mut depth) = (Vec::new(), 0, 0);
        let mut open = vec![Inner { id: c, depth: 0 }];
        while let Some(at) = open.pop() {
            if self.read.get(at.id.index()) == Some(&true) || new.contains(&at.id) {
                continue;
            }
            self.hear(at.id);
            let made = self.made.borrow();
            let constant = made.get(at.id.index())?.as_ref()?;
            new.push(at.id);
            steps += constant.steps;
            depth = depth.max(at.depth + constant.depth);
            // The first it reads is taken next.
            open.extend(constant.reads.iter().rev().map(|x| Inner { depth: at.depth + x.depth, ..*x }));
        }
        Some((new, steps, depth))
    }
}

impl Interp<'_> {
    /// The value of a constant.
    pub fn constant(&mut self, c: ConstId) -> Halted<Value> {
        let depth_left = self.depth_left;
        if self.constants.listens > 0 {
            self.constants.heard.push(c);
        }
        if let Some(making) = &mut self.constants.making
            && making.reads.iter().all(|x| x.id != c)
        {
            making.reads.push(Inner { id: c, depth: making.from - depth_left });
        }
        if self.constants.read[c.index()]
            && let Some(value) = self.constants.value(c)
        {
            return Ok(value);
        }
        let before = self.steps_left();
        let value = match self.constants.taken(c) {
            Some((new, steps, depth))
                if !self.watch.as_ref().is_some_and(|w| w.is_told_all()) && self.spend(steps, depth) =>
            {
                new.iter().for_each(|c| self.constants.is_new(*c));
                self.constants.value(c)
            }
            _ => None,
        };
        let value = value.map_or_else(|| self.make(c), Ok)?;
        self.constants.is_new(c);
        let took = before - self.steps_left();
        match &mut self.constants.making {
            Some(making) => making.theirs += took,
            None => self.constants.paid += took,
        }
        Ok(value)
    }

    /// Evaluates `c`, and keeps it when it is a value.
    fn make(&mut self, c: ConstId) -> Halted<Value> {
        let from = self.depth_left;
        let around = self.constants.making.replace(Making { from, deepest: from, reads: Vec::new(), theirs: 0 });
        let steps = self.steps_left();
        let value = self.eval(&mut Env::default(), &self.prog.constant(c).value);
        let made = std::mem::replace(&mut self.constants.making, around);
        let value = value?;
        if let Some(Making { deepest, reads, theirs, .. }) = made {
            let (steps, depth) = (steps - self.steps_left() - theirs, from - deepest);
            let constant = Constant { value: value.clone(), steps, depth, reads };
            self.constants.shared.tell(c, &constant);
            self.constants.made.borrow_mut()[c.index()] = Some(constant);
        }
        Ok(value)
    }

    /// Whether `c` has been read, and nobody asks who reads it.
    pub(super) fn is_read(&self, c: ConstId) -> bool {
        self.constants.read[c.index()] && self.constants.listens == 0 && !self.constants.is_making()
    }

    pub(super) fn read_so_far(&self) -> Read {
        Read { news: self.constants.news.len(), paid: self.constants.paid, heard: self.constants.heard.len() }
    }

    /// As if nothing had been read since.
    pub(super) fn unread(&mut self, since: &Read) {
        for c in self.constants.news.drain(since.news..) {
            self.constants.read[c.index()] = false;
        }
        self.constants.paid = since.paid;
        self.constants.heard.truncate(since.heard);
    }

    /// Spend so many steps, as if they were done here, so deep; `false`, and nothing is spent, where they would not come
    /// to their end.
    fn spend(&mut self, steps: u64, depth: u32) -> bool {
        depth <= self.depth_left && self.fuel.spend(steps)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value::Value;
    use spec_lang_ir::load_sources;
    use spec_lang_types::Checked;

    const PROGRAM: &str = "
        const low: Int = [1, 2, 3].sum();
        const both: Int = low + high + low;
        const high: Int = (0..<50).map(it * low).sum();
        const bad: Int = [1][low];
        const asks: Bool = low > 100 implies high > 1;
    ";

    fn program() -> Checked {
        let loaded = load_sources(vec![("m".into(), "m.slg".into(), PROGRAM.into())]);
        Checked::typed(loaded.unwrap_or_else(|f| panic!("{}", f.render()))).unwrap()
    }

    fn named(p: &Checked, name: &str) -> ConstId {
        let at = p.prog.consts.iter().position(|c| c.info.name == name).unwrap();
        ConstId(u32::try_from(at).unwrap())
    }

    /// Reads these constants, and says what each gave and how many steps were left after it.
    fn reads(it: &mut Interp<'_>, p: &Checked, names: &[&str]) -> Vec<(Option<Value>, u64)> {
        names.iter().map(|n| (it.constant(named(p, n)).ok(), it.steps_left())).collect()
    }

    /// Whatever was read before by another fork, and in whatever order.
    #[test]
    fn a_fork_spends_what_it_would_alone() {
        let p = program();
        let names = ["low", "both", "high", "bad", "asks"];
        for first in names {
            for second in names {
                for third in names {
                    let alone = reads(&mut Interp::new(&p).unwrap().fork(), &p, &[second, third]);
                    let base = Interp::new(&p).unwrap();
                    reads(&mut base.fork(), &p, &[first]);
                    assert_eq!(reads(&mut base.fork(), &p, &[second, third]), alone, "{first}, {second}, {third}");
                }
            }
        }
    }

    /// At every budget that ends inside, and at every depth.
    #[test]
    fn a_run_ends_where_it_would_alone() {
        let p = program();
        let base = Interp::new(&p).unwrap();
        let full = base.steps_left();
        let took = full - reads(&mut base.fork(), &p, &["both"])[0].1;
        for left in 0..=took + 1 {
            let mut it = base.fork();
            it.fuel.left.set(left);
            assert_eq!(it.constant(named(&p, "both")).is_ok(), left >= took, "{left} of {took} steps");
        }
        for depth in 0..12 {
            let at = |base: &Interp<'_>| {
                let mut it = base.fork();
                it.depth_left = depth;
                it.constant(named(&p, "both")).is_ok()
            };
            assert_eq!(at(&base), at(&Interp::new(&p).unwrap()), "{depth} deep");
        }
    }
}
