//! What a value is in the next try of a task: the same, or not, or nobody can tell. It is the same only where that is known: what is
//! made of the arguments of the task, of constants, of a state that no rule writes. All else is told apart by what it hangs on.

use super::tries::Which;
use spec_lang_ir::{Name, RuleId, StateId, TypeId};
use spec_lang_syntax::Span;
use std::collections::BTreeMap;

/// Why a value may be another one in the next try, and where that is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Why {
    pub(super) what: What,
    pub(super) at: Span,
    /// It is another one, and does not only may be.
    pub(super) is_sure: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum What {
    /// Nobody follows it here.
    Unknown,
    /// The number of an item in a list that may be another one then.
    Place,
    /// A state that a rule writes, or that moves by itself.
    State(StateId),
    /// What somebody outside answers.
    Answer,
    /// `run.attempt`.
    Attempt,
    /// `run.due` of a task with a key: a start after a failure is due at another time.
    Due,
    /// Of a run that each try begins anew: this task has no key.
    Run(RuleId),
    Time,
    /// `random.token()`, `Id.fresh()`.
    Drawn,
}

impl Why {
    pub(super) fn may(what: What, at: Span) -> Why {
        Why { what, at, is_sure: false }
    }

    /// Of several reasons the one that is told.
    fn rank(self) -> (bool, u8) {
        let rank = match self.what {
            What::Unknown => 0,
            What::Place => 1,
            What::Answer => 2,
            What::State(_) => 3,
            What::Due => 4,
            What::Attempt => 5,
            What::Run(_) => 6,
            What::Time => 7,
            What::Drawn => 8,
        };
        (self.is_sure, rank)
    }
}

/// So many calls are remembered on whose answers something hangs.
const CALLS: usize = 64;

/// What a value hangs on.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Hangs {
    /// Why it may be another one in the next try. `None`: it is the same.
    pub(super) moves: Option<Why>,
    /// The calls outside, by where they stand, that it hangs on whether they were answered.
    pub(super) answered: Vec<Span>,
    /// It is another in each pass of a loop.
    pub(super) by_pass: bool,
    /// It is of one that was chosen out of what may give another in the next try, for this reason: an item, a place, a size.
    /// What names that one by itself does not move: it is the same in each call that is about it.
    pub(super) chosen: Option<Why>,
    /// It was read where a step of the task writes, this one or a later one: once that is done, the next try reads another.
    pub(super) own: Option<Why>,
    /// It is what was picked out of such, and only what is made of it goes on from there. A number by itself is an item, and
    /// a record is asked field by field, by where it was read.
    pub(super) pick: Option<Why>,
}

impl Hangs {
    pub(super) fn on(why: Why) -> Hangs {
        Hangs { moves: Some(why), ..Hangs::default() }
    }

    pub(super) fn add(&mut self, more: &Hangs) {
        self.moves = match (self.moves, more.moves) {
            (Some(a), Some(b)) => Some(if b.rank() > a.rank() { b } else { a }),
            (a, b) => a.or(b),
        };
        add(&mut self.answered, &more.answered);
        self.by_pass |= more.by_pass;
        self.chosen = self.chosen.or(more.chosen);
        self.own = self.own.or(more.own);
        self.pick = self.pick.or(more.pick);
    }

    /// Of what is reckoned with it.
    pub(super) fn reckoned(self) -> Hangs {
        Hangs { own: self.own.or(self.pick), pick: None, ..self }
    }

    pub(super) fn with(mut self, more: &Hangs) -> Hangs {
        self.add(more);
        self
    }

    /// Of something that is only asked about: what is another value may give the same answer, and an answer names nothing.
    pub(super) fn asked(&self) -> Hangs {
        let moves = self.moves.or(self.chosen).map(|why| Why { is_sure: false, ..why });
        Hangs { moves, chosen: None, pick: None, ..self.clone() }
    }

    /// Whether this says no more than `known`.
    pub(super) fn is_in(&self, known: &Hangs) -> bool {
        (self.chosen.is_none() || known.chosen.is_some())
            && (self.moves.is_none() || known.moves.is_some())
            && self.answered.iter().all(|x| known.answered.contains(x))
    }
}

pub(super) fn add<T: PartialEq + Clone>(all: &mut Vec<T>, more: &[T]) {
    for x in more {
        if all.len() < CALLS && !all.contains(x) {
            all.push(x.clone());
        }
    }
}

/// What is written in the text, where that says what is asked.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Written {
    Text(String),
    Variant(TypeId, u32),
}

/// So much of a value is remembered, or a program that makes each of two of the one before has no end here: how many
/// parts it has, and how long a text is. Of more nothing is known.
const PARTS: usize = 64;
const TEXT: usize = 200;

#[derive(Clone, Debug, Default)]
pub(super) struct Val {
    /// All that is in it.
    pub(super) hangs: Hangs,
    pub(super) written: Option<Written>,
    pub(super) parts: Parts,
    /// Where the text has it.
    pub(super) at: Option<Span>,
    pub(super) found: Found,
    /// It is a state, or a field of one, and was not looked up by anything: an id there names whatever stands there now.
    pub(super) is_bare: bool,
    /// Where in the states it stands.
    pub(super) spot: Option<Spot>,
    /// Of some or all items of what stands there: where that is.
    pub(super) whole: Option<Spot>,
    /// Of a record that is what stands there but for these fields.
    pub(super) changed: Option<Vec<Name>>,
    /// The `let` whose name it was called by first, wherever it was given since.
    pub(super) of_let: Option<Span>,
    pub(super) there: There,
    /// Which one it is, where that is known.
    pub(super) is: Option<Which>,
}

/// Whether an entry is surely there: where a condition holds, `n in orders`, or something was found, `orders.get(n)`; and
/// where it does not hold or nothing was.
pub(super) type There = (bool, bool);

/// A state and the fields on the way into it, whichever entry of it that is: `[status]` of `orders[n].status`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Spot {
    pub(super) state: StateId,
    pub(super) fields: Vec<Name>,
    pub(super) of: Of,
    /// So many steps were behind when it was read.
    pub(super) behind: usize,
    /// Of the entry that was looked up: which one.
    pub(super) entry: Option<Which>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Of {
    /// Of the one that was looked up.
    One,
    /// Of an item, for the items are gone over: it is there or not, and does not become another.
    Item,
    /// Of all of them together.
    All,
}

/// Where the items of a list are from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Found {
    #[default]
    Made,
    /// They are what a map holds: a number there may be another at any time, and only an id says which one it is of.
    Values,
    /// Each is a pair of what a map is asked by and what it holds.
    Entries,
    /// They stand so in a state, or came so from outside.
    Items,
}

#[derive(Clone, Debug, Default)]
pub(super) enum Parts {
    #[default]
    Unknown,
    /// Of a record by the names of its fields, of a tuple and of a variant by `#0`.
    Fields(BTreeMap<String, Val>),
    Entries(Entries),
}

/// Of a `Map` from texts.
#[derive(Clone, Debug, Default)]
pub(super) struct Entries {
    pub(super) named: Vec<Entry>,
    /// There may be more than these.
    pub(super) is_open: bool,
}

#[derive(Clone, Debug)]
pub(super) struct Entry {
    pub(super) name: String,
    pub(super) val: Val,
    /// It is there in any case.
    pub(super) is_sure: bool,
}

impl Val {
    pub(super) fn of(hangs: Hangs) -> Val {
        Val { hangs, ..Val::default() }
    }

    pub(super) fn moving(why: Why) -> Val {
        Val::of(Hangs::on(why))
    }

    /// Whether it is a record out of `state`.
    pub(super) fn is_of(&self, state: StateId) -> bool {
        self.spot.as_ref().is_some_and(|x| x.state == state && x.fields.is_empty())
    }

    /// The same, and another one in each pass of a loop, whichever part of it is looked at.
    pub(super) fn each_pass(mut self) -> Val {
        self.hangs.by_pass = true;
        if let Parts::Fields(held) = &mut self.parts {
            for x in held.values_mut() {
                *x = std::mem::take(x).each_pass();
            }
        }
        self
    }

    /// Its field `name`, further into the state that it stands in. Where nobody knows any more where it was read, what is
    /// taken from it is made of it.
    pub(super) fn its_field(&self, name: Name) -> Val {
        let mut out = self.field(name.as_str());
        if !matches!(&self.parts, Parts::Fields(held) if held.contains_key(name.as_str())) {
            let is_known = self.spot.is_some();
            out.hangs = if is_known { Hangs { pick: None, ..out.hangs } } else { out.hangs.reckoned() };
        }
        out.spot.iter_mut().for_each(|spot| spot.fields.push(name));
        out
    }

    /// Something that stands so in a state, or came so from outside.
    pub(super) fn found(hangs: Hangs) -> Val {
        Val { found: Found::Items, ..Val::of(hangs) }
    }

    pub(super) fn written(is: Written) -> Val {
        Val { written: Some(is), ..Val::default() }
    }

    /// Made of all of `vals`.
    pub(super) fn made<'v>(vals: impl IntoIterator<Item = &'v Val>) -> Val {
        let mut out = Val::default();
        vals.into_iter().for_each(|x| out.hangs.add(&x.hangs));
        out
    }

    pub(super) fn is_same(&self) -> bool {
        self.hangs.moves.is_none() && self.hangs.chosen.is_none()
    }

    /// The same, chosen for `why`.
    pub(super) fn chosen(mut self, why: Why) -> Val {
        self.hangs.chosen.get_or_insert(why);
        self
    }

    /// A part of it that nobody looked into.
    pub(super) fn part(&self) -> Val {
        let (spot, whole) = (self.spot.clone(), self.whole.clone());
        Val { found: self.found, is_bare: self.is_bare, spot, whole, ..Val::of(self.hangs.clone()) }
    }

    pub(super) fn field(&self, name: &str) -> Val {
        match &self.parts {
            Parts::Fields(fields) => fields.get(name).cloned().unwrap_or_else(|| self.part()),
            _ => self.part(),
        }
    }

    /// Its entry `name`, in any letters.
    pub(super) fn entry(&self, name: &str) -> Option<&Entry> {
        let Parts::Entries(entries) = &self.parts else { return None };
        entries.named.iter().find(|x| x.name.eq_ignore_ascii_case(name))
    }

    /// As much of it as is remembered.
    pub(super) fn kept(self) -> Val {
        let parts = if self.size() > PARTS { Parts::Unknown } else { self.parts };
        let is_short = |is: &Written| !matches!(is, Written::Text(text) if text.len() > TEXT);
        Val { parts, written: self.written.filter(is_short), ..self }
    }

    fn size(&self) -> usize {
        match &self.parts {
            Parts::Unknown => 1,
            Parts::Fields(fields) => 1 + fields.values().map(Val::size).sum::<usize>(),
            Parts::Entries(entries) => 1 + entries.named.iter().map(|x| x.val.size()).sum::<usize>(),
        }
    }

    /// One of `arms`, which `cond` decides.
    pub(super) fn either(cond: &Hangs, mut arms: Vec<Val>) -> Val {
        if arms.len() < 2 {
            return arms.pop().unwrap_or_default();
        }
        if arms.iter().all(|x| x.written.is_some() && x.written == arms[0].written) {
            return arms.swap_remove(0);
        }
        let entries = |x: &Val| if let Parts::Entries(e) = &x.parts { Some(e.clone()) } else { None };
        let maps: Option<Vec<Entries>> = arms.iter().map(entries).collect();
        let parts = maps.map_or(Parts::Unknown, |maps| Parts::Entries(Entries::either(cond, &maps)));
        let (made, is_sure) = (Val::made(&arms).hangs, |x: &Val| x.hangs.moves.is_some_and(|why| why.is_sure));
        let made = if arms.iter().all(is_sure) { made } else { Hangs { moves: made.asked().moves, ..made } };
        let found = arms.iter().map(|x| if x.is_same() { Found::Items } else { x.found }).min().unwrap_or_default();
        // `orders.get(id) else NEW`: what is taken from it is what stood there, or the same in each try.
        let read: Vec<_> = arms.iter().filter(|x| x.hangs != Hangs::default()).map(|x| x.spot.clone()).collect();
        let is_one = read.windows(2).all(|x| x[0] == x[1]);
        let of_any = |spot: Option<Spot>| spot.map(|x| Spot { entry: x.entry.filter(|_| is_one), ..x });
        let mut read = read.into_iter().map(of_any);
        let spot = read.next().flatten().filter(|spot| read.all(|x| x.as_ref() == Some(spot)));
        Val { parts, found, spot, ..Val::of(made.with(&cond.asked())) }
    }
}

/// A value as a function sees it that makes something of it, without where that is written. It has each field, for `r.key` is
/// made of that one alone, and a text as it is, for that may say which entry is taken.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Known {
    /// Whether it may be another, is chosen, is moved on by a step of the task, is picked, and is another in each pass.
    hangs: [bool; 5],
    written: Option<Written>,
    found: Found,
    is_bare: bool,
    there: There,
    spot: Option<Spot>,
    whole: Option<Spot>,
    /// Each part with its name, and whether it is there in any case.
    parts: Vec<(String, bool, Known)>,
    is_open: bool,
}

impl Known {
    pub(super) fn of(x: &Val) -> Known {
        let of_any = |x: &Option<Spot>| x.clone().map(|spot| Spot { entry: None, ..spot });
        let Hangs { moves, chosen, own, pick, by_pass, .. } = &x.hangs;
        let (parts, is_open) = match &x.parts {
            Parts::Unknown => (Vec::new(), true),
            Parts::Fields(held) => (held.iter().map(|(name, x)| (name.clone(), true, Known::of(x))).collect(), false),
            Parts::Entries(held) => {
                let one = |x: &Entry| (x.name.clone(), x.is_sure, Known::of(&x.val));
                (held.named.iter().map(one).collect(), held.is_open)
            }
        };
        Known {
            hangs: [moves.is_some(), chosen.is_some(), own.is_some(), pick.is_some(), *by_pass],
            written: x.written.clone(),
            found: x.found,
            is_bare: x.is_bare,
            there: x.there,
            spot: of_any(&x.spot),
            whole: of_any(&x.whole),
            parts,
            is_open,
        }
    }
}

impl Entries {
    pub(super) fn put(&mut self, name: String, val: Val) {
        self.named.retain(|x| x.name != name);
        self.named.push(Entry { name, val, is_sure: true });
    }

    fn either(cond: &Hangs, maps: &[Entries]) -> Entries {
        let mut out = Entries { named: Vec::new(), is_open: maps.iter().any(|m| m.is_open) };
        for x in maps.iter().flat_map(|m| &m.named) {
            if out.named.iter().any(|known| known.name == x.name) {
                continue;
            }
            let held: Vec<&Entry> = maps.iter().filter_map(|m| m.named.iter().find(|y| y.name == x.name)).collect();
            let is_sure = held.len() == maps.len() && held.iter().all(|y| y.is_sure);
            let val = Val::either(cond, held.into_iter().map(|y| y.val.clone()).collect());
            let val = Val { at: val.at.or(x.val.at), ..val };
            out.named.push(Entry { name: x.name.clone(), val, is_sure });
        }
        out
    }
}
