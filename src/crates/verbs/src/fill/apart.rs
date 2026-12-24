//! Where two bodies that pass differ, the program says too little: the smallest input on which they do is a question,
//! with a check for each answer.

use super::Standing;
use crate::diff::{Parted, parting};
use crate::edit::Request;
use crate::pin::{NotTold, Pin, Pinned, Teller, only, said};
use crate::story::Line;
use crate::{Loaded, Project};
use spec_lang_cache::Store;
use spec_lang_ir::{DeclRef, Program};
use spec_lang_testing::Config;
use spec_lang_types::Checked;
use std::collections::BTreeSet;

/// So many questions are asked together. What is answered leaves fewer bodies, and so other questions.
const QUESTIONS: usize = 3;

/// What does the declaration do with this?
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    /// The `fn` or the rule that is asked.
    pub decl: String,
    /// Given, where and when.
    pub lines: Vec<Line>,
    pub choices: Vec<Choice>,
}

/// One answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub then: String,
    /// The bodies that give it, by their place among those that are offered.
    pub bodies: Vec<usize>,
    /// The row or the test that says it, for `edit`.
    pub check: Request,
}

impl Question {
    fn hear(&mut self, choices: Vec<Choice>) {
        for choice in choices {
            match self.choices.iter_mut().find(|known| known.then == choice.then) {
                Some(known) => {
                    known.bodies.extend(choice.bodies);
                    known.bodies.sort_unstable();
                    known.bodies.dedup();
                }
                None => self.choices.push(choice),
            }
        }
    }
}

/// Who asks bodies what they do.
pub(super) struct Asker<'a> {
    pub(super) project: &'a Project,
    pub(super) p: &'a Program,
    /// What holds the hole, and through which rules somebody comes to it.
    pub(super) asked: Vec<DeclRef>,
    pub(super) config: Config,
    pub(super) store: &'a Store,
}

/// A question to two bodies, and what each of them answers.
struct Asked {
    pair: [usize; 2],
    pins: [Pinned; 2],
    decl: String,
}

impl Asker<'_> {
    /// Whether nothing was found on which two programs, each with a body at the hole, do not do the same.
    pub(super) fn are_alike(&self, one: &Loaded<Checked>, other: &Loaded<Checked>) -> bool {
        matches!(parting(one, other, &self.asked, self.config), Parted::Alike)
    }

    /// Where the bodies differ.
    pub(super) fn questions(&self, all: &[Standing]) -> Vec<Question> {
        let pairs = (0..all.len()).flat_map(|k| (k + 1..all.len()).map(move |i| [k, i]));
        let found: Vec<Asked> = pairs.filter_map(|pair| self.ask(all, pair)).collect();
        let mut questions: Vec<Question> = Vec::new();
        let mut names = BTreeSet::new();
        let mut open: BTreeSet<[usize; 2]> = found.iter().map(|q| q.pair).collect();
        for q in &found {
            if questions.len() >= QUESTIONS || !open.contains(&q.pair) {
                continue;
            }
            let Some(question) = self.told(all, q, &mut open, &mut names) else { continue };
            // The same input again has a third answer.
            match questions.iter_mut().find(|known| known.decl == question.decl && known.lines == question.lines) {
                Some(known) => known.hear(question.choices),
                None => questions.push(question),
            }
        }
        questions
    }

    /// An input on which two of them differ. `None` too when no test could say it.
    fn ask(&self, all: &[Standing], pair: [usize; 2]) -> Option<Asked> {
        let [one, other] = pair.map(|i| &all[i].there);
        let Parted::At(both) = parting(one, other, &self.asked, self.config) else { return None };
        // Every declaration of the one is in the other, under the same number and with the same types.
        let pins = both.each_ref().map(|answer| Pin::of(&one.program, answer));
        if pins.iter().any(Pin::hides) {
            return None;
        }
        let decl = self.p.qualified(self.p.info(both[0].call.to));
        Some(Asked { pair, pins: [pins[0].write()?, pins[1].write()?], decl })
    }

    /// The question, and who of all the bodies gives which of the two answers. `None` when a check for one of them
    /// does not hold where it should.
    fn told(
        &self,
        all: &[Standing],
        q: &Asked,
        open: &mut BTreeSet<[usize; 2]>,
        names: &mut BTreeSet<String>,
    ) -> Option<Question> {
        let teller = Teller { project: self.project, program: self.p, config: self.config, store: self.store };
        let story = |i: usize, pin: &Pinned| teller.told(&all[i].overlay, pin);
        let [a, b] = [story(q.pair[0], &q.pins[0]).ok()?, story(q.pair[1], &q.pins[1]).ok()?];
        let gives = |i: usize, own: usize, pin: &Pinned| i == own || story(i, pin).is_ok();
        let is_red = |i: usize, pin: &Pinned| matches!(story(i, pin), Err(NotTold::Red));
        if !is_red(q.pair[0], &q.pins[1]) || !is_red(q.pair[1], &q.pins[0]) {
            return None;
        }
        let sides = [0, 1].map(|n| (0..all.len()).filter(|i| gives(*i, q.pair[n], &q.pins[n])).collect::<Vec<_>>());
        for x in &sides[0] {
            for y in &sides[1] {
                open.remove(&[*x.min(y), *x.max(y)]);
            }
        }
        let choices = [(&a.then, 0), (&b.then, 1)].map(|(then, n)| {
            let name = teller.free(q.pins[n].name(), names);
            names.insert(name.clone());
            Choice { then: said(then), bodies: sides[n].clone(), check: only(q.pins[n].edit(&name)) }
        });
        Some(Question { decl: q.decl.clone(), lines: a.lines, choices: choices.into() })
    }
}
