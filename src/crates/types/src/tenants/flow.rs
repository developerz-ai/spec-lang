//! Whose rows a value is made of.

use super::term::{Fact, Facts, Moment, Term};
use super::{Group, say::Mend};
use crate::steps::Steps;
use spec_lang_ir::{StateId, TypeId};
use spec_lang_syntax::Span;
use std::collections::BTreeMap;
use std::rc::Rc;

/// Of whose rows.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Whose {
    /// Nobody knows: anybody's.
    Any,
    /// Of the rows of this one.
    One(Term),
    /// Of rows of those in this set.
    In(Term),
}

/// How a value came to be made of them, and what would leave the others out.
#[derive(Clone, Debug)]
pub(super) struct Why {
    /// The record they are rows of.
    pub(super) ty: TypeId,
    /// In [`Steps`].
    pub(super) path: Option<usize>,
    pub(super) mend: Option<Rc<Mend>>,
}

/// The condition a call stands under, among the parameters.
const UNDER: u32 = u64::BITS - 1;

/// All that a value is made of, or that decides whether something happens.
#[derive(Clone, Debug, Default)]
pub(super) struct Flow {
    rows: BTreeMap<(Group, Whose), Why>,
    /// The parameters of the declaration it is made of: whose their rows are, the caller knows.
    params: u64,
}

/// Whether two are alike but for how they came about.
impl PartialEq for Flow {
    fn eq(&self, other: &Flow) -> bool {
        self.params == other.params && self.rows.keys().eq(other.rows.keys())
    }
}

impl Flow {
    pub(super) fn of(group: Group, whose: Whose, why: Why) -> Flow {
        Flow { rows: BTreeMap::from([((group, whose), why)]), params: 0 }
    }

    /// The value of the parameter at `i`.
    pub(super) fn param(i: usize) -> Flow {
        // The last ones of a very long list are taken for one.
        let bit = u32::try_from(i).unwrap_or(u32::MAX).min(UNDER - 1);
        Flow { params: 1 << bit, ..Flow::default() }
    }

    /// The condition the call stands under.
    pub(super) fn under() -> Flow {
        Flow { params: 1 << UNDER, ..Flow::default() }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.rows.is_empty() && self.params == 0
    }

    pub(super) fn has_params(&self) -> bool {
        self.params != 0
    }

    pub(super) fn rows(&self) -> impl Iterator<Item = (Group, &Whose, &Why)> {
        self.rows.iter().map(|((group, whose), why)| (*group, whose, why))
    }

    /// The parameters alone.
    pub(super) fn params_only(&self) -> Flow {
        Flow { rows: BTreeMap::new(), params: self.params }
    }

    pub(super) fn rows_only(mut self) -> Flow {
        self.params = 0;
        self
    }

    pub(super) fn without_under(mut self) -> Flow {
        self.params &= !(1 << UNDER);
        self
    }

    pub(super) fn add(&mut self, more: Flow) {
        self.params |= more.params;
        for (rows, why) in more.rows {
            self.rows.entry(rows).or_insert(why);
        }
    }

    #[must_use]
    pub(super) fn join(mut self, more: Flow) -> Flow {
        self.add(more);
        self
    }

    /// The same rows, each of whoever `f` says; those it gives nothing for are left out.
    pub(super) fn each(self, mut f: impl FnMut(Group, Whose) -> Option<Whose>) -> Flow {
        let mut out = Flow { rows: BTreeMap::new(), params: self.params };
        for ((group, whose), why) in self.rows {
            if let Some(whose) = f(group, whose) {
                out.rows.entry((group, whose)).or_insert(why);
            }
        }
        out
    }

    /// The same, which came to where it is now by one step more.
    #[must_use]
    pub(super) fn step(mut self, steps: &mut Steps, at: Span, how: impl Fn() -> String) -> Flow {
        self.rows.values_mut().for_each(|why| why.path = Some(steps.add(why.path, at, &how)));
        self
    }

    /// What a body made of its parameters, where they are `args` and it is called under `under`.
    pub(super) fn called(self, args: &[Flow], under: &Flow) -> Flow {
        let of = self.params;
        let mut out = self.rows_only();
        for (i, arg) in args.iter().enumerate() {
            if of & Flow::param(i).params != 0 {
                out.add(arg.clone());
            }
        }
        if of & Flow::under().params != 0 {
            out.add(under.clone());
        }
        out
    }

    /// Which parameters, by their bit, `args` long; and whether the condition.
    pub(super) fn names(&self, args: usize) -> (Vec<usize>, bool) {
        let bits = (0..args).filter(|i| self.params & Flow::param(*i).params != 0).collect();
        (bits, self.params & Flow::under().params != 0)
    }
}

impl Facts {
    /// Whose `t` says it is: a caller's, by what they are known by, or else by the simplest name.
    pub(super) fn whose(&self, t: &Term) -> Whose {
        Whose::One(self.theirs(t).cloned().unwrap_or_else(|| self.name(t)))
    }

    /// `flow` where `more` holds too. What is a condition hangs on nobody else's rows when it is one thing for all of them:
    /// `row.owner == by` is false for every row that is not `by`'s, so it is made of the rows of `by`. With `by in orgs_of(by)`
    /// beside it, it is made of the rows that `by` may have.
    pub(super) fn narrowed(&self, flow: Flow, more: &[Fact]) -> Flow {
        if more.is_empty() {
            return flow;
        }
        let known = self.with(more);
        flow.each(|group, whose| {
            Some(match &whose {
                Whose::One(t) if let Some(set) = known.set_of_theirs(group, t) => Whose::In(set.clone()),
                Whose::One(t) => match known.whose(t) {
                    same if same == self.whose(t) => match (known.sets_with(t).pop(), self.sets_with(t).is_empty()) {
                        (Some(set), true) => Whose::In(set),
                        _ => whose,
                    },
                    other => other,
                },
                Whose::Any | Whose::In(_) => whose,
            })
        })
    }

    /// `flow` where nothing from `since` on has a name any more.
    pub(super) fn closed(&self, flow: Flow, since: Moment) -> Flow {
        flow.each(|_, whose| Some(self.outside(whose, since)))
    }

    pub(super) fn outside(&self, whose: Whose, since: Moment) -> Whose {
        let named = |t: &Term| {
            let name = self.name(t);
            if name.is_since(since) { None } else { Some(name) }
        };
        match &whose {
            Whose::Any => whose,
            Whose::One(t) if !t.is_since(since) => whose,
            Whose::In(t) if !t.is_since(since) => whose,
            Whose::One(t) => match self.whose(t) {
                Whose::One(t) if t.is_since(since) => {
                    self.sets_with(&t).into_iter().find(|s| !s.is_since(since)).map_or(Whose::Any, Whose::In)
                }
                named => named,
            },
            Whose::In(t) => named(t).map_or(Whose::Any, Whose::In),
        }
    }
}

/// What the items of a collection are of a state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Items {
    Rows,
    Keys,
    Entries,
}

/// A collection of rows, of their keys or of both.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Each {
    pub(super) items: Items,
    /// The type of the rows.
    pub(super) ty: TypeId,
    /// The state they are from: its last write then, and when it was read.
    pub(super) from: Option<(StateId, Moment, Moment)>,
    /// What holds of every one, where it is [`Term::Item`].
    pub(super) known: Vec<Fact>,
}

/// Rows that are there each for itself: whether one is hangs on nothing in any other.
#[derive(Clone, Debug)]
pub(super) struct Apart {
    pub(super) group: Group,
    pub(super) whose: Whose,
    pub(super) why: Why,
}

impl PartialEq for Apart {
    fn eq(&self, other: &Apart) -> bool {
        (self.group, &self.whose) == (other.group, &other.whose)
    }
}

/// What holds when a `Bool` is true, and what when it is false.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Truths {
    pub(super) yes: Vec<Fact>,
    pub(super) no: Vec<Fact>,
}

/// What is known of a value.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Val {
    /// What it is made of, beside `apart`.
    pub(super) flow: Flow,
    pub(super) apart: Option<Apart>,
    pub(super) each: Option<Rc<Each>>,
    pub(super) term: Option<Term>,
    /// When it was read: a field of it is what stood there then.
    pub(super) at: Moment,
    /// The fields that are known of a record, by their index.
    pub(super) fields: BTreeMap<u32, Term>,
    /// What is in an `Option`, and what holds where it is not `none`.
    pub(super) inside: Option<Rc<Val>>,
    pub(super) there: Rc<Vec<Fact>>,
    pub(super) truths: Rc<Truths>,
}

impl Val {
    pub(super) fn of(flow: Flow) -> Val {
        Val { flow, ..Val::default() }
    }

    /// All that it is made of.
    pub(super) fn all(&self) -> Flow {
        let mut out = self.flow.clone();
        if let Some(rows) = &self.apart {
            out.add(Flow::of(rows.group, rows.whose.clone(), rows.why.clone()));
        }
        out
    }

    /// The same, made of `more` too.
    pub(super) fn with(mut self, more: Flow) -> Val {
        self.flow.add(more);
        self
    }

    /// What it may be where it is one of two: what is known of both, made of all.
    pub(super) fn or(mut self, other: Val) -> Val {
        if self.apart != other.apart {
            self.flow = self.all().join(other.all());
            self.apart = None;
        } else {
            self.flow.add(other.flow);
        }
        if self.each != other.each {
            self.each = None;
        }
        if self.term != other.term || self.at != other.at {
            self.term = None;
        }
        self.fields.retain(|i, t| other.fields.get(i) == Some(t));
        if self.inside != other.inside || self.there != other.there {
            (self.inside, self.there) = (None, Rc::default());
        }
        if self.truths != other.truths {
            self.truths = Rc::default();
        }
        self
    }
}
