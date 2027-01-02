//! The mistakes of one body. The first does not end it: an answer for each costs whoever writes a run for each. What is
//! wrong stands in the body as [`Expr::wrong`], and nothing more is said of what follows from it.
//!
//! [`Expr::wrong`]: crate::Expr::wrong

use super::Lowerer;
use super::cx::R;
use crate::error::IrError;
use crate::names::NameTarget;
use crate::program::Program;
use spec_lang_syntax::Span;
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Told {
    pub(super) errors: Vec<IrError>,
    /// The texts that mean nothing for them.
    lost: Vec<Span>,
}

impl Told {
    /// Whether `e` follows from what is told already: it stands at the same place, or is of a name that is unknown because
    /// the text that would have made it is wrong, or that was told to be. Where an edit mends it, each place of it is told.
    pub(super) fn is_known(&self, p: &Program, e: &IrError) -> bool {
        let Some(at) = e.span else { return false };
        if self.errors.iter().filter_map(|x| x.span).any(|x| x.meets(at)) {
            return true;
        }
        if e.code != "E-NAME-UNKNOWN" {
            return false;
        }
        let name = p.snippet(at);
        let is_word = |text: &str| text.split(|c: char| !c.is_alphanumeric() && c != '_').any(|word| word == name);
        let is_mended = |x: &IrError| !x.edits.is_empty() && x.span.is_some_and(|at| p.snippet(at) == name);
        self.lost.iter().any(|at| is_word(p.snippet(*at))) && !self.errors.iter().any(is_mended)
    }
}

impl Lowerer {
    /// What `got` gives. In a body, where it is wrong: that is told, and `other` stands for it. `lost` is the text that
    /// means nothing then.
    pub(crate) fn or<T>(&mut self, got: R<T>, lost: Option<Span>, other: impl FnOnce() -> T) -> R<T> {
        let Some(told) = &mut self.told else { return got };
        got.or_else(|e| {
            if !told.is_known(&self.prog, &e) {
                told.errors.push(e);
            }
            told.lost.extend(lost);
            Ok(other())
        })
    }

    /// `got`, or nothing where it is wrong: a part of a declaration beside which the others stand.
    pub(crate) fn part<T: Default>(&mut self, got: R<T>) -> R<T> {
        self.or(got, None, T::default)
    }

    /// Nobody knows what these texts mean, for something beside them is told to be wrong.
    pub(crate) fn lose(&mut self, texts: impl Iterator<Item = Span>) {
        if let Some(told) = &mut self.told {
            told.lost.extend(texts);
        }
    }

    /// Takes out what may follow from a note that is wrong: what a declaration has by its notes, `forget.most`, others
    /// use.
    pub(super) fn leave_what_notes_bring(&mut self) {
        let is_of_a_note = |e: &&IrError| e.is_of_a_note();
        let wrong: BTreeSet<String> = self.errors.iter().filter(is_of_a_note).filter_map(|e| e.decl.clone()).collect();
        if wrong.is_empty() {
            return;
        }
        let recorded = self.names.borrow();
        let names = recorded.values().filter_map(|n| match n.to {
            NameTarget::Decl(d) if wrong.contains(&self.qualified_name(d)) => Some(n.span),
            _ => None,
        });
        let at: Vec<Span> = names.collect();
        drop(recorded);
        // `weigh.again`, or what stands behind the dot.
        let is_of = |at: &Span, x: Span| {
            let is_behind = at.file == x.file && at.hi + 1 == x.lo;
            at.meets(x) || is_behind && self.prog.snippet(Span { lo: at.hi, hi: x.lo, ..x }) == "."
        };
        let is_brought = |e: &IrError| {
            ["E-NAME-KIND", "E-NAME-UNKNOWN", "E-NOTE-DUP"].contains(&e.code)
                && e.span.is_some_and(|x| at.iter().any(|at| is_of(at, x)))
        };
        self.errors.retain(|e| !is_brought(e));
    }

    /// How many mistakes of this body are told, for [`Self::worded`].
    pub(crate) fn told(&self) -> usize {
        self.told.as_ref().map_or(0, |told| told.errors.len())
    }

    /// `got`, where each mistake that was told since there were `from` is said as `by` says it.
    pub(crate) fn worded<T>(&mut self, from: usize, got: R<T>, by: impl Fn(&Self, IrError) -> IrError) -> R<T> {
        let here = self.told.as_mut().map(|told| told.errors.split_off(from)).unwrap_or_default();
        let here: Vec<IrError> = here.into_iter().map(|e| by(self, e)).collect();
        if let Some(told) = &mut self.told {
            told.errors.extend(here);
        }
        got.map_err(|e| by(self, e))
    }

    /// `f`, of whose errors `at` says where in the declaration they are.
    pub(crate) fn placed<T>(&mut self, at: impl Fn(IrError) -> IrError, f: impl FnOnce(&mut Self) -> R<T>) -> R<T> {
        let from = self.told();
        let got = f(self);
        self.worded(from, got, |_, e| at(e))
    }
}
