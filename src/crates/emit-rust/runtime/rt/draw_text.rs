//! Draws of texts that a pattern leaves: a walk along its table that takes only what can still end, so no draw is thrown
//! away.

use super::draw::{Draw, MIX};
use super::pattern::Automaton;
use super::program::Program;
use super::rng::Rng;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

/// What the patterns and the size of a type leave of all texts.
#[derive(Debug)]
pub struct Texts {
    pub table: &'static Automaton,
    /// The size of the shortest.
    pub least: u64,
    /// No text has a greater size. `None`: there is always a longer one.
    pub most: Option<u64>,
}

impl Texts {
    fn takes(&self, text: &str) -> bool {
        let size = text.chars().count() as u64;
        self.least <= size && self.most.is_none_or(|most| size <= most) && self.table.matches(text)
    }
}

/// One that is known, or a walk.
pub fn any<P: Program>(draw: &mut Draw<'_, P>, texts: &'static Texts) -> String {
    if let Some(known) = draw.known_text(|t| texts.takes(t)) {
        return known;
    }
    let top = 1000.max(texts.least);
    let top = texts.most.map_or(top, |most| most.min(top));
    let size = match draw.rng.below(8) {
        0 => texts.least,
        1 if texts.most.is_some() => top,
        _ => match draw.size(top) {
            n if n < texts.least => (texts.least + n).min(top),
            n => n,
        },
    };
    walk_of(texts).text(draw.rng, size)
}

/// Of one [`Texts`] what every walk needs.
#[derive(Debug)]
struct Walk {
    texts: &'static Texts,
    classes: Vec<Class>,
    /// By how many characters are left, whether a text can end after exactly as many, by state. All behind the last row
    /// are like it.
    ends: RefCell<Vec<Vec<bool>>>,
}

/// The characters of a class.
#[derive(Debug, Default)]
struct Class {
    ranges: Vec<(u32, u32)>,
    plain: Vec<char>,
    mix: Vec<char>,
}

thread_local! {
    /// The walks so far, by where their texts are.
    static WALKS: RefCell<BTreeMap<usize, Rc<Walk>>> = const { RefCell::new(BTreeMap::new()) };
}

fn walk_of(texts: &'static Texts) -> Rc<Walk> {
    let at = std::ptr::from_ref(texts) as usize;
    WALKS.with_borrow_mut(|walks| walks.entry(at).or_insert_with(|| Rc::new(Walk::new(texts))).clone())
}

impl Walk {
    fn new(texts: &'static Texts) -> Walk {
        let table = texts.table;
        let mut classes: Vec<Class> = table.next[0].iter().map(|_| Class::default()).collect();
        for (first, last, class) in table.classes {
            classes[usize::from(*class)].ranges.push((*first, *last));
        }
        for c in ' '..='~' {
            if let Some(class) = table.class(c.into()) {
                classes[class].plain.push(c);
            }
        }
        for c in MIX {
            if let Some(class) = table.class((*c).into()) {
                classes[class].mix.push(*c);
            }
        }
        Walk { texts, classes, ends: RefCell::new(vec![table.accept.to_vec()]) }
    }

    /// A text of `size` characters, or of the next smaller size that there is.
    fn text(&self, rng: &mut Rng, size: u64) -> String {
        self.know(size);
        let ends = self.ends.borrow();
        let can_end = |left: u64, state: u16| {
            let row = usize::try_from(left).map_or(ends.len(), |left| left.min(ends.len() - 1));
            ends[row][usize::from(state)]
        };
        let size = (self.texts.least..=size).rev().find(|n| can_end(*n, 0)).unwrap_or(self.texts.least);
        let plain = rng.chance(1, 2);
        let (mut state, mut text) = (0, String::new());
        for left in (0..size).rev() {
            let row = self.texts.table.next[usize::from(state)];
            let ways: Vec<usize> = (0..row.len()).filter(|class| can_end(left, row[*class])).collect();
            let class = rng.pick(&ways).copied().unwrap_or(0);
            text.push(self.classes[class].character(rng, plain));
            state = row[class];
        }
        text
    }

    /// Works out where a text can end after up to `size` characters.
    fn know(&self, size: u64) {
        let mut ends = self.ends.borrow_mut();
        while (ends.len() as u64) <= size {
            let last = &ends[ends.len() - 1];
            let row = self.texts.table.next.iter().map(|row| row.iter().any(|to| last[usize::from(*to)])).collect();
            if row == *last {
                return;
            }
            ends.push(row);
        }
    }
}

impl Class {
    fn character(&self, rng: &mut Rng, plain: bool) -> char {
        let way = if plain { 3 } else { rng.below(4) };
        let some = match way {
            2 => &self.mix[..],
            3 => &self.plain[..],
            _ => &[],
        };
        if let Some(c) = rng.pick(some) {
            return *c;
        }
        let (first, last) = rng.pick(&self.ranges).copied().unwrap_or_default();
        let c = match way {
            0 if rng.chance(1, 2) => first,
            0 => last,
            _ => first + u32::try_from(rng.below(u64::from(last - first) + 1)).unwrap_or(0),
        };
        char::from_u32(c).unwrap_or_default()
    }
}
