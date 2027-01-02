//! What the steps of a trace hold in memory, and when it is too much. A law may ask of every world of its trace, so each
//! step keeps the one after it. Most of a world is the one before: what counts is what a step made anew, which follows
//! from the two worlds alone. So it is the same on every side, on any number of threads, and whatever is remembered.

mod share;

pub use share::{share, share_each, share_map, share_set};

use crate::list::{List, PART};
use crate::table::Table;
use crate::turns::go_on;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Debug;

/// Behind its last choice a trace is watched for as long as what comes there holds no more than so many times what one
/// choice may. It is for each thread, which has a trace of its own: eight took some 4.5 GB where all of them came to it.
const WATCHED: u64 = 2;

/// The most bytes that the steps hold which one choice in a trace sets off, unless whoever tests that asks for less ([`crate::Config::kept`]).
pub const MOST: u64 = 256 << 20;

// The prices, in bytes, by what the engine took in runs of one trace (README.md of the crate `lir`, "What its steps may
// hold"). Whoever makes a value smaller measures again.

/// What a step holds whatever it did: its call and its reply, the world itself, and what is under way in it.
const STEP: u64 = 8 << 10;
/// What it holds for each run of a task, and each call with a key, that was before it: the engine keeps them in sorted
/// parts, and a step writes to a few of these. Beyond so many the parts get more, and none gets larger.
const KNOWN: u64 = 208;
const MOST_KNOWN: u64 = 96;
/// What is allocated for itself: a text, a record.
const HEAD: u64 = 32;
/// A value in a list, in a record or in a variant.
const SLOT: u64 = 48;
/// An entry of a map and an item of a set, with their share of the tree.
const ENTRY: u64 = 184;
const ITEM: u64 = 96;

/// What is said of a law that is still open where nobody looked any longer, for what came after its trace holds too much
/// ([`Kept::is_watched_enough`]); `most` is what one choice may hold.
pub fn watched_enough(most: u64) -> [String; 2] {
    let all = most.saturating_mul(WATCHED) >> 20;
    [
        format!("what came after it holds more than {all} MB, so nobody looked any further, and something may still change"),
        "each thing that falls due keeps the world after it: ask for a shorter time, or write less to a large state each \
         time that a timer rings. Each thread keeps as much for a trace of its own: with `--jobs 4` there are four"
            .into(),
    ]
}

/// What a value holds beside the place that it stands in.
#[derive(Debug)]
pub enum Form<'v, V> {
    /// Nothing.
    Small,
    Bytes(&'v [u8]),
    /// The parts of a record, a tuple or a variant, and which variant.
    Parts(u32, &'v [V]),
    List(&'v dyn Items<V>),
    Set(&'v BTreeSet<V>),
    Map(&'v dyn Entries<V>),
}

/// The items of a list, so many of them at a time as a write to it copies.
pub trait Items<V>: Debug {
    fn count(&self) -> usize;
    /// The `n`-th part; every one but the last is full.
    fn part(&self, n: usize) -> &[V];
}

impl<V: Debug> Items<V> for List<V> {
    fn count(&self) -> usize {
        self.len()
    }

    fn part(&self, n: usize) -> &[V] {
        List::part(self, n)
    }
}

impl<V: Debug> Items<V> for Vec<V> {
    fn count(&self) -> usize {
        self.len()
    }

    fn part(&self, n: usize) -> &[V] {
        let from = (n * PART).min(self.len());
        &self[from..(from + PART).min(self.len())]
    }
}

/// The entries of a map, by their keys.
pub trait Entries<V>: Debug {
    fn count(&self) -> usize;
    fn each(&self) -> Box<dyn Iterator<Item = (&V, &V)> + '_>;
    /// Two that are at one place in memory are one map.
    fn address(&self) -> usize;
}

impl<V: Debug> Entries<V> for BTreeMap<V, V> {
    fn count(&self) -> usize {
        self.len()
    }

    fn each(&self) -> Box<dyn Iterator<Item = (&V, &V)> + '_> {
        Box::new(self.iter())
    }

    fn address(&self) -> usize {
        std::ptr::from_ref(self).addr()
    }
}

impl<V: Debug> Entries<V> for Table<V, V> {
    fn count(&self) -> usize {
        self.len()
    }

    fn each(&self) -> Box<dyn Iterator<Item = (&V, &V)> + '_> {
        Box::new(self.iter())
    }

    fn address(&self) -> usize {
        Table::address(self)
    }
}

/// A value of the engine, or of the evaluator.
pub trait Holds: Ord + Clone {
    fn form(&self) -> Form<'_, Self>;
    /// Puts what `before` has in the place of each part of it that is equal to one there ([`share`]), and says whether all of
    /// it is. Asked of what is made of others alone: a record, a list, a set or a map.
    fn share(&mut self, before: &Self) -> bool;
}

/// What made a step: a call, a delivery, the end of a run, or time.
pub trait Made<V>: Clone {
    /// The rule, or whatever stands for one.
    type By: Ord;
    fn by(&self) -> Self::By;
    fn args(&self) -> &[V];
}

/// The steps since a call from outside, or since something fell due.
#[derive(Clone, Debug)]
struct Since<E, B> {
    first: E,
    /// By whom, ascending: how many each has made, and the first of them. Nearly always it is one.
    by: Vec<(B, usize, E)>,
}

/// What the steps of one trace hold since the last choice. `V`: its values, `E`: what makes its steps, `B`: by whom.
#[derive(Clone, Debug)]
pub struct Kept<V, E, B> {
    /// The most that those which one choice sets off may hold.
    most: u64,
    /// The states of the last world that is kept.
    last: Vec<V>,
    /// The runs of tasks and the calls with a key so far.
    known: u64,
    /// The bytes of all steps since the last choice, and those of the last step.
    all: u64,
    step: u64,
    /// The bytes of the steps before the last choice, since somebody last asked ([`Kept::only_watches`]).
    past: u64,
    /// What the copies of each state come to, since the last choice.
    of: Vec<u64>,
    since: Option<Since<E, B>>,
    /// What was called from outside, or fell due, since the last step; and what before that.
    begins: Option<E>,
    earlier: Option<E>,
    /// What `since` was before the last step began another.
    before: Option<Option<Since<E, B>>>,
}

impl<V, E, B> Default for Kept<V, E, B> {
    fn default() -> Self {
        let (last, of) = (Vec::new(), Vec::new());
        Kept {
            most: MOST,
            last,
            known: 0,
            all: 0,
            step: 0,
            past: 0,
            of,
            since: None,
            begins: None,
            earlier: None,
            before: None,
        }
    }
}

impl<V: Holds, E: Made<V>> Kept<V, E, E::By> {
    /// Of a trace that starts in a world of these states, and whose steps may hold `most` bytes.
    pub fn from(states: Vec<V>, most: u64) -> Self {
        Kept { most, of: vec![0; states.len()], last: states, ..Kept::default() }
    }

    /// What led here is no part of the trace, which starts in a world of these states.
    pub fn anew(&mut self, states: Vec<V>) {
        *self = Kept::from(states, self.most);
    }

    /// Somebody chooses what happens next: a call, a delivery, or that time passes. What is counted is what that sets
    /// off, for the choices themselves are bounded ([`crate::choice::LONG`]).
    pub fn chooses(&mut self) {
        self.past += self.all;
        (self.all, self.step) = (0, 0);
        self.of.fill(0);
    }

    /// Nobody chooses any more: what comes from here on is only watched.
    pub fn only_watches(&mut self) {
        self.chooses();
        self.past = 0;
    }

    /// Whether what was watched holds so much that nobody looks any longer. It is no mistake of the program: the law is
    /// asked of what there is.
    pub fn is_watched_enough(&self) -> bool {
        self.past + self.all > self.most.saturating_mul(WATCHED)
    }

    /// What happens next is a call from outside, or falls due.
    pub fn begins(&mut self, first: E) {
        self.earlier = self.begins.replace(first);
    }

    /// What was said to begin did not: its caller may not make that call.
    pub fn begins_not(&mut self) {
        self.begins = self.earlier.take();
    }

    /// One more step, which left these states. `is_known`: it was a run of a task or a call with a key, which the world
    /// remembers. What is equal to what stood in its place, a whole state or a text in one of its records, is what was there
    /// again: a second copy would be one that nobody counts.
    pub fn step<'v>(&mut self, made: &E, reply: &V, is_known: bool, states: impl Iterator<Item = &'v mut V>)
    where
        V: 'v,
    {
        // One more than they may hold is too much already.
        let most = self.most.saturating_add(1);
        let mut room = most;
        let given = made.args().iter().chain([reply]).map(|v| counted(v, &mut room)).sum::<u64>();
        self.step = STEP + self.known.min(MOST_KNOWN) * KNOWN + given;
        for ((last, of), now) in self.last.iter_mut().zip(&mut self.of).zip(states) {
            if is_there(last, now) {
                continue;
            }
            let mut look = Look { has_twice: false, room: most };
            if let Some(bytes) = anew(last, now, &mut look) {
                *of += bytes;
                self.step += bytes;
                if look.has_twice {
                    now.share(last);
                }
                last.clone_from(now);
            } else {
                now.clone_from(last);
            }
        }
        self.known += u64::from(is_known);
        self.all += self.step;
        let begins = self.begins.take();
        self.before = begins.is_some().then(|| self.since.take());
        let first = || Since { first: begins.unwrap_or_else(|| made.clone()), by: Vec::with_capacity(1) };
        let (all, by) = (&mut self.since.get_or_insert_with(first).by, made.by());
        match all.binary_search_by(|(of, ..)| of.cmp(&by)) {
            Ok(at) => all[at].1 += 1,
            Err(at) => all.insert(at, (by, 1, made.clone())),
        }
    }

    /// Whether the steps that one choice set off hold more than they may.
    pub fn is_too_much(&self) -> bool {
        self.all > self.most
    }

    /// The last step is not kept: it was something that fell due, and changed nothing.
    pub fn drops_last(&mut self) {
        self.begins_not();
        self.all -= std::mem::take(&mut self.step);
        if let Some(before) = self.before.take() {
            self.since = before;
        }
    }

    /// What is said when the steps hold too much. `call`: a step as it is written; `state`: the name of one.
    pub fn too_much(&self, call: impl Fn(&E) -> String, state: impl Fn(usize) -> String) -> TooMuch<&E> {
        let steps = self.since.iter().flat_map(|since| &since.by).map(|(_, n, _)| n).sum::<usize>();
        let is_chain = steps > CHAIN;
        let mut says = String::new();
        if let Some(since) = &self.since {
            let first = call(&since.first);
            // Who rang once, or began it, does not keep it going.
            let going = since.by.iter().filter(|(_, n, _)| n * 10 >= steps);
            let going = going.map(|(.., e)| call(e).split('(').next().unwrap_or_default().to_string());
            says = match is_chain {
                true => format!("{}: {steps} steps follow `{first}`, and ", go_on(&going.collect())),
                false => format!("after `{first}` there is one step too many: "),
            };
        }
        // All of it, for one turn of the clock can ring several timers, and what follows the last is a part of that.
        says += &format!("what one call or turn of the clock causes holds more than {} MB", self.most >> 20);
        let grown = self.grown();
        if let Some((n, v)) = grown {
            says += &format!(", most of it what was written to `{}`, now {}", state(n), holds(v));
        }
        let helps = match (is_chain, grown) {
            (true, _) => "end the chain by a condition, or bound the number that it begins with",
            (false, Some(_)) => "take out of the state what is over, or bound what one call puts in",
            (false, None) => "bound what the calls and their replies hold",
        };
        // Of several that made as many the first.
        let by = self.since.iter().flat_map(|since| &since.by).rev().max_by_key(|(_, n, _)| *n).map(|(.., e)| e);
        TooMuch { says, helps, by }
    }

    /// The number of the state whose copies are at least half of it all, and what it is now.
    fn grown(&self) -> Option<(usize, &V)> {
        let (n, bytes) = self.of.iter().enumerate().max_by_key(|(n, bytes)| (**bytes, Reverse(*n)))?;
        self.last.get(n).filter(|_| bytes * 2 >= self.all).map(|v| (n, v))
    }
}

/// Steps that hold too much.
#[derive(Debug)]
pub struct TooMuch<E> {
    /// Who goes on, and what grows.
    pub says: String,
    pub helps: &'static str,
    /// Whoever made the most of the steps that are too many.
    pub by: Option<E>,
}

/// From so many steps on that follow one call, it is these that are too many.
const CHAIN: usize = 100;

/// Whether it is the very value of before, as nearly every state is after a step. `false` may be an equal one.
fn is_there<V: Holds>(before: &V, now: &V) -> bool {
    match (before.form(), now.form()) {
        (Form::Small, Form::Small) => before == now,
        (Form::Bytes(a), Form::Bytes(b)) => is_one(a, b),
        (Form::Parts(t, a), Form::Parts(u, b)) => t == u && is_one(a, b),
        (Form::List(a), Form::List(b)) => {
            a.count() == b.count() && parts(a).zip(parts(b)).all(|(a, b)| std::ptr::eq(a, b))
        }
        (Form::Set(a), Form::Set(b)) => std::ptr::eq(a, b),
        (Form::Map(a), Form::Map(b)) => a.address() == b.address(),
        _ => false,
    }
}

/// Whether both are one in memory, or both empty: that holds nothing.
fn is_one<T>(a: &[T], b: &[T]) -> bool {
    std::ptr::eq(a, b) || a.is_empty() && b.is_empty()
}

/// What comes up while two values are held beside each other.
struct Look {
    /// Some of both is equal, and lies in two places in memory.
    has_twice: bool,
    /// So many bytes of what is new are counted still ([`counted`]).
    room: u64,
}

/// Whether both are equal.
fn is_equal<V: Holds>(before: &V, now: &V, look: &mut Look) -> bool {
    if is_there(before, now) {
        return true;
    }
    let is_equal = before == now;
    look.has_twice |= is_equal;
    is_equal
}

/// The bytes that `now` holds and `before`, in whose place it stands, did not; `None`: it is the same value. An address
/// is looked at only to end the comparison early, and for `has_twice`: some of `now` costs nothing, for it is equal to what
/// was there, and lies elsewhere.
fn anew<V: Holds>(before: &V, now: &V, look: &mut Look) -> Option<u64> {
    match (before.form(), now.form()) {
        (Form::Small, Form::Small) => (before != now).then_some(0),
        (Form::Bytes(a), Form::Bytes(b)) => {
            if is_one(a, b) {
                return None;
            }
            let is_new = a != b;
            look.has_twice |= !is_new;
            is_new.then(|| text(b))
        }
        (Form::Parts(t, a), Form::Parts(u, b)) if a.len() == b.len() => {
            if t == u && is_one(a, b) {
                return None;
            }
            let parts = anew_each(a, b, look);
            let is_new = t != u || parts.is_some();
            look.has_twice |= !is_new;
            is_new.then(|| parts.unwrap_or(0) + record(b.len()))
        }
        (Form::List(a), Form::List(b)) => anew_list(a, b, look),
        (Form::Set(a), Form::Set(b)) => {
            if std::ptr::eq(a, b) {
                return None;
            }
            if a == b {
                look.has_twice = true;
                return None;
            }
            let holds_more = b.first().is_some_and(|x| !matches!(x.form(), Form::Small));
            look.has_twice |= holds_more && b.iter().any(|x| a.get(x).is_some_and(|was| !is_there(was, x)));
            Some(b.difference(a).map(|x| counted(x, &mut look.room)).sum::<u64>() + b.len() as u64 * ITEM)
        }
        (Form::Map(a), Form::Map(b)) => anew_map(a, b, look),
        _ => Some(counted(now, &mut look.room)),
    }
}

/// The bytes that are new in as many values, each beside the one before it; `None`: they are the same. Every step comes
/// here for each record that it made, so it is a loop and no chain of iterators.
fn anew_each<V: Holds>(before: &[V], now: &[V], look: &mut Look) -> Option<u64> {
    let mut bytes = None;
    for (i, now) in now.iter().enumerate() {
        if let Some(new) = anew(&before[i], now, look) {
            bytes = Some(bytes.unwrap_or(0) + new);
        }
    }
    bytes
}

/// A map is copied whole at a write, in the engine; the evaluator counts it so too.
fn anew_map<V: Holds>(a: &dyn Entries<V>, b: &dyn Entries<V>, look: &mut Look) -> Option<u64> {
    if a.address() == b.address() {
        return None;
    }
    let (mut bytes, mut is_new) = (0, a.count() != b.count());
    let mut old = a.each().peekable();
    for (k, v) in b.each() {
        while old.next_if(|(j, _)| *j < k).is_some() {
            is_new = true;
        }
        let part = match old.next_if(|(j, _)| is_equal(*j, k, look)) {
            Some((_, was)) => anew(was, v, look),
            None => Some(counted(k, &mut look.room) + counted(v, &mut look.room)),
        };
        is_new |= part.is_some();
        bytes += part.unwrap_or(0);
    }
    is_new.then(|| bytes + b.count() as u64 * ENTRY)
}

fn at<V>(of: &dyn Items<V>, i: usize) -> Option<&V> {
    of.part(i / PART).get(i % PART)
}

/// The parts of a list, in their order.
fn parts<V>(of: &dyn Items<V>) -> impl Iterator<Item = &[V]> {
    (0..of.count().div_ceil(PART)).map(|n| of.part(n))
}

/// A write to an item copies its part. What is put in or taken out in the middle moves all that stands behind it. Nobody
/// looks into a part that both share, so this costs no more than the write did.
fn anew_list<V: Holds>(a: &dyn Items<V>, b: &dyn Items<V>, look: &mut Look) -> Option<u64> {
    let len = b.count();
    let (bytes, copied) = if a.count() == len {
        let (mut bytes, mut copied) = (0, 0);
        for (a, b) in parts(a).zip(parts(b)).filter(|(a, b)| !std::ptr::eq(*a, *b)) {
            if let Some(new) = anew_each(a, b, look) {
                copied += b.len();
                bytes += new;
            } else {
                look.has_twice = true;
            }
        }
        if copied == 0 {
            return None;
        }
        (bytes, copied)
    } else {
        moved(a, b, look)
    };
    Some(bytes + slots(copied) + (len / PART) as u64 * 8)
}

/// The bytes that are new in `b`, which is longer or shorter than `a`, and how many of its items are copied.
fn moved<V: Holds>(a: &dyn Items<V>, b: &dyn Items<V>, look: &mut Look) -> (u64, usize) {
    let (was, len) = (a.count(), b.count());
    let most = was.min(len);
    let mut shared = 0;
    for (a, b) in parts(a).zip(parts(b)) {
        if !std::ptr::eq(a, b) {
            if a != b {
                break;
            }
            look.has_twice = true;
        }
        shared += PART;
    }
    let mut alike = |i: usize, j: usize| match (at(a, i), at(b, j)) {
        (Some(was), Some(now)) => is_equal(was, now, look),
        _ => false,
    };
    let same = shared.min(most);
    let same = same + (same..most).take_while(|i| alike(*i, *i)).count();
    let behind = (1..=most - same).take_while(|n| alike(was - n, len - n)).count();
    let old = |i: usize| if i + behind < was { at(a, i) } else { None };
    let new = (same..len - behind).filter_map(|i| Some((old(i), at(b, i)?)));
    let bytes = new.filter_map(|(old, now)| match old {
        Some(old) => anew(old, now, look),
        None => Some(counted(now, &mut look.room)),
    });
    (bytes.sum(), len - same / PART * PART)
}

/// The bytes that a value holds, as far as a trace may hold any.
pub fn size<V: Holds>(v: &V) -> u64 {
    counted(v, &mut MOST.saturating_add(1))
}

/// The bytes that a value holds, all of it where there is `room` for them, which is less by them then. Else at least as many
/// as there was room for: one that points at one part twice, and that one at another twice, takes little and has no end that
/// anybody comes to.
fn counted<V: Holds>(v: &V, room: &mut u64) -> u64 {
    if *room == 0 {
        return 0;
    }
    let mut own = |bytes: u64| {
        *room = room.saturating_sub(bytes);
        bytes
    };
    match v.form() {
        Form::Small => 0,
        Form::Bytes(b) => own(text(b)),
        Form::Parts(_, of) => own(record(of.len())) + of.iter().map(|x| counted(x, room)).sum::<u64>(),
        Form::List(xs) => own(slots(xs.count())) + parts(xs).flatten().map(|x| counted(x, room)).sum::<u64>(),
        Form::Set(xs) => own(xs.len() as u64 * ITEM) + xs.iter().map(|x| counted(x, room)).sum::<u64>(),
        Form::Map(m) => {
            own(m.count() as u64 * ENTRY) + m.each().map(|(k, v)| counted(k, room) + counted(v, room)).sum::<u64>()
        }
    }
}

fn slots(n: usize) -> u64 {
    n as u64 * SLOT
}

fn text(of: &[u8]) -> u64 {
    HEAD + of.len() as u64
}

/// The parts of a record, or of a variant that has some, without what they hold.
fn record(parts: usize) -> u64 {
    if parts == 0 { 0 } else { HEAD + slots(parts) }
}

/// What a state holds, for whoever reads that it grows.
fn holds<V: Holds>(v: &V) -> String {
    match v.form() {
        Form::List(xs) => format!("{} items", xs.count()),
        Form::Set(xs) => format!("{} items", xs.len()),
        Form::Map(m) => format!("{} entries", m.count()),
        Form::Bytes(b) => format!("{} bytes", b.len()),
        Form::Small | Form::Parts(..) => format!("{} KB", size(v).div_ceil(1024)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
    enum Val {
        Int(i64),
        Text(String),
        Record(Vec<Val>),
        List(Vec<Val>),
        Set(BTreeSet<Val>),
        Map(BTreeMap<Val, Val>),
    }
    use Val::{Int, Map, Record, Set, Text};

    impl Holds for Val {
        fn form(&self) -> Form<'_, Self> {
            match self {
                Int(_) => Form::Small,
                Text(t) => Form::Bytes(t.as_bytes()),
                Record(of) => Form::Parts(0, of),
                Val::List(xs) => Form::List(xs),
                Set(xs) => Form::Set(xs),
                Map(m) => Form::Map(m),
            }
        }

        /// Its copies share nothing.
        fn share(&mut self, before: &Self) -> bool {
            self == before
        }
    }

    #[derive(Clone, Debug)]
    struct Call(&'static str, Vec<Val>);

    impl Made<Val> for Call {
        type By = &'static str;

        fn by(&self) -> &'static str {
            self.0
        }

        fn args(&self) -> &[Val] {
            &self.1
        }
    }

    fn ints(n: i64) -> Vec<Val> {
        (0..n).map(Int).collect()
    }

    fn map(n: i64) -> BTreeMap<Val, Val> {
        ints(n).into_iter().map(|k| (k.clone(), k)).collect()
    }

    /// The bytes of a step after which a state that was `before` is `now`.
    fn price(before: &Val, now: &Val) -> u64 {
        let mut kept = Kept::from(vec![before.clone()], MOST);
        kept.step(&Call("m.a", Vec::new()), &Int(0), false, [&mut now.clone()].into_iter());
        kept.all - STEP
    }

    #[test]
    fn a_step_costs_what_its_writes_copy() {
        let with = |xs: Vec<Val>, i: usize, x: Val| {
            let mut xs = xs;
            xs[i] = x;
            Val::List(xs)
        };
        let long = || Val::List(ints(1_000));
        assert_eq!(price(&Int(1), &Int(2)), 0);
        assert_eq!(price(&long(), &long()), 0, "nothing was written");
        assert_eq!(price(&Text("ab".into()), &Text("abc".into())), HEAD + 3);
        // One item: its part. One more at the end: the last part. One less in front: every part.
        assert_eq!(price(&long(), &with(ints(1_000), 500, Int(0))), 128 * SLOT + 7 * 8);
        assert_eq!(price(&long(), &Val::List(ints(1_001))), (1_001 - 896) * SLOT + 7 * 8);
        assert_eq!(price(&long(), &Val::List(ints(1_000).split_off(1))), 999 * SLOT + 7 * 8);
        // A text that is new in it, beside those that were there.
        let texts = |n: i64| Val::List((0..n).map(|n| Text(format!("{n:03}"))).collect());
        assert_eq!(price(&texts(10), &texts(11)), 11 * SLOT + HEAD + 3);
        // A map and a set are copied whole.
        assert_eq!(price(&Map(map(1_000)), &Map(map(1_001))), 1_001 * ENTRY);
        let set = |n| Set(ints(n).into_iter().collect());
        assert_eq!(price(&set(1_000), &set(999)), 999 * ITEM);
        // What lies beside it in a record is not.
        let record = |n| Record(vec![Int(n), Map(map(1_000))]);
        assert_eq!(price(&record(1), &record(2)), HEAD + 2 * SLOT);
        assert_eq!(
            price(&Record(vec![long(), Int(1)]), &Record(vec![Val::List(ints(1_001)), Int(1)])),
            105 * SLOT + 7 * 8 + HEAD + 2 * SLOT
        );
    }

    /// A state that is written with what it holds is the one before, and no copy of it is kept.
    #[test]
    fn a_write_that_changes_nothing_leaves_no_copy() {
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
        struct Shared(Rc<Vec<Shared>>);
        impl Holds for Shared {
            fn form(&self) -> Form<'_, Self> {
                Form::Parts(0, &self.0)
            }

            fn share(&mut self, before: &Self) -> bool {
                share_each(&before.0, Rc::make_mut(&mut self.0).as_mut_slice())
            }
        }
        #[derive(Clone, Debug)]
        struct Nothing;
        impl Made<Shared> for Nothing {
            type By = ();
            fn by(&self) {}
            fn args(&self) -> &[Shared] {
                &[]
            }
        }
        let new = || Shared(vec![Shared(vec![].into())].into());
        let (first, mut again) = (new(), new());
        let mut kept = Kept::from(vec![first.clone()], MOST);
        kept.step(&Nothing, &new(), false, [&mut again].into_iter());
        assert!(Rc::ptr_eq(&first.0, &again.0));
    }

    /// Steps of `calls`, the first from outside, until it is too much, and what is said then.
    fn ends(calls: &[Call], states: impl Fn(i64) -> Val) -> (i64, String, &'static str) {
        let mut kept = Kept::from(vec![Int(0), states(0)], MOST);
        for n in 1.. {
            let at = usize::try_from(n - 1).unwrap_or(0);
            let call = calls.get(at).or(calls.last()).cloned().unwrap_or(Call("m.none", Vec::new()));
            if calls.len() == 1 || n == 1 {
                kept.begins(call.clone());
            }
            kept.step(&call, &Int(0), false, [&mut Int(0), &mut states(n)].into_iter());
            if kept.is_too_much() {
                let much = kept.too_much(|c| format!("{}({})", c.0, c.1.len()), |n| format!("m.s{n}"));
                assert_eq!(much.by.map(|c| c.0), calls.last().map(|c| c.0));
                return (n, much.says, much.helps);
            }
        }
        unreachable!("a trace without an end holds too much at last")
    }

    #[test]
    fn it_says_who_goes_on_and_what_grows() {
        let most = i64::try_from(MOST / STEP).unwrap_or(0);
        let chain = [Call("m.begin", vec![Int(9)]), Call("m.more", Vec::new())];
        let (n, says, helps) = ends(&chain, Int);
        assert_eq!(n, most + 1);
        let what = |n| {
            let all = "what one call or turn of the clock causes holds more than 256 MB";
            format!("`m.more` starts again and again: {n} steps follow `m.begin(1)`, and {all}")
        };
        assert_eq!(says, what(n));
        assert_eq!(helps, "end the chain by a condition, or bound the number that it begins with");
        let (n, says, _) = ends(&chain, |n| Text("x".repeat(100 * usize::try_from(n).unwrap_or(0))));
        assert_eq!(says, format!("{}, most of it what was written to `m.s1`, now {} bytes", what(n), n * 100));
        let (n, says, helps) =
            ends(&[Call("m.put", Vec::new())], |n| Text("x".repeat(1_000_000 + usize::try_from(n).unwrap_or(0))));
        let what = "after `m.put(0)` there is one step too many: what one call or turn of the clock causes holds more than 256 MB";
        assert_eq!(says, format!("{what}, most of it what was written to `m.s1`, now {} bytes", 1_000_000 + n));
        assert_eq!(helps, "take out of the state what is over, or bound what one call puts in");
    }

    /// A timer that finds nothing to do between two steps of a chain is no beginning of another.
    #[test]
    fn what_changed_nothing_is_forgotten() {
        let mut kept: Kept<Val, Call, &'static str> = Kept::from(vec![Int(0)], MOST);
        let call = |name| Call(name, Vec::new());
        let step = |kept: &mut Kept<Val, Call, &'static str>, name, n| {
            kept.step(&call(name), &Int(0), false, [&mut Int(n)].into_iter())
        };
        kept.begins(call("m.begin"));
        step(&mut kept, "m.more", 1);
        let before = kept.all;
        kept.begins(call("m.idle"));
        step(&mut kept, "m.idle", 1);
        kept.drops_last();
        step(&mut kept, "m.others", 2);
        assert_eq!(kept.all, 2 * before);
        let since =
            kept.since.map(|since| (since.first.0, since.by.into_iter().map(|(by, ..)| by).collect::<Vec<_>>()));
        assert_eq!(since, Some(("m.begin", vec!["m.more", "m.others"])));
    }

    /// The runs and the calls with a key that came before cost each step after them, up to a number of them.
    #[test]
    fn what_the_world_remembers_costs_each_step() {
        let mut kept: Kept<Val, Call, &'static str> = Kept::from(vec![Int(0)], MOST);
        let mut step = |is_known| {
            let before = kept.all;
            kept.step(&Call("m.a", Vec::new()), &Int(0), is_known, [&mut Int(0)].into_iter());
            kept.all - before - STEP
        };
        assert_eq!([step(false), step(true), step(true), step(false)], [0, 0, KNOWN, 2 * KNOWN]);
        assert_eq!((0..200).map(|_| step(true)).last(), Some(MOST_KNOWN * KNOWN));
    }

    thread_local! {
        /// How often two values were compared.
        static LOOKS: Cell<u64> = const { Cell::new(0) };
    }

    #[derive(Clone, Debug)]
    enum Seen {
        Num(i64),
        List(List<Seen>),
    }

    impl Holds for Seen {
        fn form(&self) -> Form<'_, Self> {
            match self {
                Seen::Num(_) => Form::Small,
                Seen::List(xs) => Form::List(xs),
            }
        }

        fn share(&mut self, before: &Self) -> bool {
            match (self, before) {
                (Seen::List(now), Seen::List(was)) => now.share(was, share),
                _ => false,
            }
        }
    }

    impl Ord for Seen {
        fn cmp(&self, other: &Self) -> std::cmp::Ordering {
            LOOKS.set(LOOKS.get() + 1);
            match (self, other) {
                (Seen::Num(a), Seen::Num(b)) => a.cmp(b),
                _ => unreachable!("no list is compared as a whole"),
            }
        }
    }

    impl PartialOrd for Seen {
        fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
            Some(self.cmp(other))
        }
    }

    impl PartialEq for Seen {
        fn eq(&self, other: &Self) -> bool {
            self.cmp(other).is_eq()
        }
    }

    impl Eq for Seen {}

    impl Made<Seen> for () {
        type By = ();

        fn by(&self) {}

        fn args(&self) -> &[Seen] {
            &[]
        }
    }

    /// The comparisons, and the bytes, of a trace that writes `n` times to a list. `is_shared`: a write leaves the parts
    /// that it does not write to as they are, or makes all of them anew.
    fn looks(n: i64, is_shared: bool, write: impl Fn(&mut List<Seen>, i64)) -> (u64, u64) {
        LOOKS.set(0);
        let mut list: List<Seen> = (0..n).map(Seen::Num).collect();
        let mut kept = Kept::from(vec![Seen::List(list.clone())], MOST);
        for i in 0..n {
            write(&mut list, i);
            if !is_shared {
                list = List::from(list.iter().cloned().collect::<Vec<_>>());
            }
            kept.step(&(), &Seen::Num(0), false, [&mut Seen::List(list.clone())].into_iter());
        }
        (LOOKS.get(), kept.all)
    }

    fn push(list: &mut List<Seen>, i: i64) {
        list.push(Seen::Num(i));
    }

    fn put(list: &mut List<Seen>, i: i64) {
        *list.get_mut(usize::try_from(i).unwrap()).unwrap() = Seen::Num(-1);
    }

    /// Twice the steps on a list of twice the length: twice the comparisons, not four times as many.
    #[test]
    fn a_part_that_two_worlds_share_is_not_looked_into() {
        for write in [push, put] {
            let [(once, _), (twice, _)] = [1_280, 2_560].map(|n| looks(n, true, write));
            assert!(once > 1_280 && twice <= 2 * once + 2 * 128, "{once}, then {twice}");
        }
    }

    /// What is remembered may be the very value that is there, or an equal one: the number does not hang on it.
    #[test]
    fn what_is_shared_changes_no_number() {
        for write in [push, put] {
            assert_eq!(looks(1_280, true, write).1, looks(1_280, false, write).1);
        }
    }
}
