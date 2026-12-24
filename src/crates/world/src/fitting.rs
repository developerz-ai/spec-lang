//! The texts that a claim's patterns and a size leave, and draws of them: a walk along the table that takes only what can
//! still end, so no draw is thrown away.

use crate::automaton::Automaton;
use crate::draw::{LONGEST, MIX, count};
use crate::rng::Rng;
use std::cell::RefCell;

/// What of a text a type claims with patterns and a size, as far as a table says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fitting {
    pub table: Automaton,
    /// The size of the shortest text there is.
    pub least: u64,
    /// No text has a greater size: that of the longest one the table takes, or what the type says. `None`: neither ends.
    pub most: Option<u64>,
}

impl Fitting {
    /// The texts of the table with a size from `lo` to `hi`. `None`: there are none.
    pub fn new(table: Automaton, lo: u64, hi: Option<u64>) -> Option<Fitting> {
        let ways = Ways::of(&table);
        let least = ways.least(lo).filter(|least| hi.is_none_or(|hi| *least <= hi))?;
        let most = match (ways.longest(), hi) {
            (Some(longest), Some(hi)) => Some(longest.min(hi)),
            (longest, hi) => longest.or(hi),
        };
        Some(Fitting { table, least, most })
    }

    /// Whether `text` is one of them.
    pub fn takes(&self, text: &str) -> bool {
        let size = text.chars().count() as u64;
        self.least <= size && self.most.is_none_or(|most| size <= most) && self.table.matches(text)
    }
}

/// The states of a table and the steps between them.
struct Ways<'a> {
    table: &'a Automaton,
    /// Whether a text can still end, by state.
    live: Vec<bool>,
}

impl<'a> Ways<'a> {
    fn of(table: &'a Automaton) -> Self {
        let mut from = vec![Vec::new(); table.next.len()];
        for (state, row) in table.next.iter().enumerate() {
            row.iter().for_each(|to| from[usize::from(*to)].push(state));
        }
        let mut live = table.accept.clone();
        let mut todo: Vec<usize> = (0..live.len()).filter(|s| live[*s]).collect();
        while let Some(state) = todo.pop() {
            for before in &from[state] {
                if !std::mem::replace(&mut live[*before], true) {
                    todo.push(*before);
                }
            }
        }
        Ways { table, live }
    }

    /// Where one more character leads from these states.
    fn on(&self, at: &[bool]) -> Vec<bool> {
        let mut to = vec![false; at.len()];
        for (_, row) in at.iter().zip(&self.table.next).filter(|(is, _)| **is) {
            row.iter().map(|to| usize::from(*to)).filter(|t| self.live[*t]).for_each(|t| to[t] = true);
        }
        to
    }

    /// The size of the shortest text that has `lo` characters or more.
    fn least(&self, lo: u64) -> Option<u64> {
        let mut at: Vec<bool> = (0..self.live.len()).map(|s| s == 0 && self.live[s]).collect();
        // The states a size leads to come round again: from there on whole rounds are left out.
        let (mut size, mut mark, mut marked, mut next_mark) = (0, at.clone(), 0, 1);
        while size < lo {
            at = self.on(&at);
            size += 1;
            if at == mark {
                size += (lo - size) / (size - marked) * (size - marked);
            } else if size == next_mark {
                (mark, marked, next_mark) = (at.clone(), size, size * 2);
            }
        }
        // As many steps as there are states lead to an end, if any do.
        for more in 0..=self.live.len() as u64 {
            if at.iter().zip(&self.table.accept).any(|(at, ends)| *at && *ends) {
                return Some(size + more);
            }
            at = self.on(&at);
        }
        None
    }

    /// The size of the longest text; `None` where there is always a longer one.
    fn longest(&self) -> Option<u64> {
        let steps = |state: usize| self.table.next[state].iter().map(|to| usize::from(*to)).filter(|to| self.live[*to]);
        // How many characters may follow, once every state behind is known; a state that is met again on the way there
        // is in a circle.
        let mut behind: Vec<Option<u64>> = vec![None; self.live.len()];
        let mut open = vec![false; self.live.len()];
        let mut todo = vec![(0, false)];
        while let Some((state, done)) = todo.pop() {
            if done {
                behind[state] = Some(steps(state).filter_map(|to| behind[to]).map(|n| n + 1).max().unwrap_or(0));
                open[state] = false;
            } else if behind[state].is_none() {
                if std::mem::replace(&mut open[state], true) {
                    return None;
                }
                todo.push((state, true));
                todo.extend(steps(state).map(|to| (to, false)));
            }
        }
        behind[0]
    }
}

/// Draws from one [`Fitting`]: what one draw worked out serves the next.
#[derive(Debug)]
pub struct Walk {
    fitting: Fitting,
    classes: Vec<Class>,
    /// By how many characters are left, whether a text can end after exactly as many, by state. Where two rows would be
    /// equal, so are all behind them, and the last one stands for them.
    ends: RefCell<Vec<Vec<bool>>>,
}

/// The characters of a class.
#[derive(Debug, Default)]
struct Class {
    ranges: Vec<(u32, u32)>,
    ascii: Vec<char>,
    mix: Vec<char>,
}

impl Walk {
    pub fn new(fitting: Fitting) -> Self {
        let table = &fitting.table;
        let mut classes: Vec<Class> = Vec::new();
        classes.resize_with(table.next.first().map_or(0, Vec::len), Class::default);
        for (first, last, class) in &table.classes {
            classes[usize::from(*class)].ranges.push((*first, *last));
        }
        let within =
            |some: &[char], class: usize| some.iter().copied().filter(|c| table.class(*c) == Some(class)).collect();
        let ascii: Vec<char> = (' '..='~').collect();
        for (i, class) in classes.iter_mut().enumerate() {
            (class.ascii, class.mix) = (within(&ascii, i), within(MIX, i));
        }
        let ends = RefCell::new(vec![table.accept.clone()]);
        Walk { fitting, classes, ends }
    }

    /// Whether `text` is one that may be drawn.
    pub fn takes(&self, text: &str) -> bool {
        self.fitting.takes(text)
    }

    /// A text of a size that is drawn like that of a list, or the shortest there is, or the longest: the size, then
    /// whether the characters are plain ones, then one after the other, each a way that can still end and a character
    /// that leads there.
    pub fn text(&self, rng: &mut Rng, ints: &[i128]) -> String {
        let Fitting { table, least, most } = &self.fitting;
        let cap = LONGEST.max(*least);
        let longest = most.map_or(cap, |most| most.min(cap));
        let size = match rng.below(8) {
            0 => *least,
            1 if most.is_some() => longest,
            _ => match count(rng, ints, longest) {
                n if n < *least => (least + n).min(longest),
                n => n,
            },
        };
        self.know(size);
        let ends = self.ends.borrow();
        let can_end = |left: u64, state: usize| {
            let row = usize::try_from(left).unwrap_or(usize::MAX).min(ends.len() - 1);
            ends[row][state]
        };
        let size = (*least..=size).rev().find(|n| can_end(*n, 0)).unwrap_or(*least);
        let plain = rng.chance(1, 2);
        let (mut state, mut text) = (0, String::new());
        for left in (0..size).rev() {
            let row = &table.next[state];
            let ways: Vec<usize> = (0..row.len()).filter(|class| can_end(left, usize::from(row[*class]))).collect();
            let class = rng.pick(&ways).copied().unwrap_or(0);
            text.push(self.classes[class].character(rng, plain));
            state = usize::from(row[class]);
        }
        text
    }

    /// Works out where a text can end after up to `size` characters.
    fn know(&self, size: u64) {
        let mut ends = self.ends.borrow_mut();
        while (ends.len() as u64) <= size {
            let last = &ends[ends.len() - 1];
            let row: Vec<bool> =
                self.fitting.table.next.iter().map(|row| row.iter().any(|to| last[usize::from(*to)])).collect();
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
            3 => &self.ascii[..],
            2 => &self.mix[..],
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

#[cfg(test)]
mod tests {
    use super::*;

    fn fitting(pattern: &str, lo: u64, hi: Option<u64>) -> Option<Fitting> {
        Fitting::new(Automaton::compile(pattern).unwrap(), lo, hi)
    }

    #[test]
    fn the_sizes_of_the_texts_are_known_before_one_is_drawn() {
        for (pattern, lo, hi, sizes) in [
            ("[a-z]+", 0, None, Some((1, None))),
            ("", 0, None, Some((0, Some(0)))),
            ("", 1, None, None),
            (r"\d{4}-\d{2}", 0, None, Some((7, Some(7)))),
            ("(ab|c){2,3}", 0, None, Some((2, Some(6)))),
            ("(ab|c){2,3}", 3, Some(5), Some((3, Some(5)))),
            ("(ab)*", 3, Some(3), None),
            ("(ab)*", 3, Some(4), Some((4, Some(4)))),
            ("(ab)*|x{5}", 5, Some(5), Some((5, Some(5)))),
            ("(a{7})*(b{5})*", 1_000_001, None, Some((1_000_001, None))),
            ("(a{7})*", 1_000_000, Some(1_000_005), None),
            ("(a{7})*", 1_000_000, Some(1_000_006), Some((1_000_006, Some(1_000_006)))),
            ("[^\\u{0}-\\u{10FFFF}]", 0, None, None),
            ("a[^\\u{0}-\\u{10FFFF}]|b", 0, None, Some((1, Some(1)))),
        ] {
            let found = fitting(pattern, lo, hi).map(|f| (f.least, f.most));
            assert_eq!(found, sizes, "{pattern}, {lo} to {hi:?}");
        }
    }

    /// What is drawn is one of the texts, every time, and between them the draws come to every size, every way and both
    /// ends of every range.
    #[test]
    fn every_draw_fits() {
        for (pattern, lo, hi, some) in [
            ("[a-z0-9-]+", 0, None, &["-", "z", "0", "a"][..]),
            ("[^@ ]+@[^@ ]+", 3, Some(254), &["@"]),
            ("(ab)*|x{5}", 5, Some(6), &["xxxxx", "ababab"]),
            (r"\d{4}-(0[1-9]|1[0-2])", 0, None, &["-10", "-12", "-01", "-09"]),
            ("(true|false|null)?", 0, None, &["true", "false", "null", ""]),
            (".|\n", 0, None, &["\0", "\u{10FFFF}", "\u{D7FF}", "\u{E000}", "\n", " ", "~", "\u{301}"]),
            ("(a{600}){2}b*", 0, None, &["a"]),
        ] {
            let walk = Walk::new(fitting(pattern, lo, hi).unwrap());
            let mut rng = Rng::new(7);
            let drawn: Vec<String> = (0..4000).map(|_| walk.text(&mut rng, &[17])).collect();
            assert!(drawn.iter().all(|t| walk.takes(t)), "{pattern}");
            for t in some {
                assert!(drawn.iter().any(|d| d.contains(t)), "{pattern}: {t:?}");
            }
        }
    }

    /// Half of the texts of a loop have at most three characters, as of `Text`, and one of eight is as long as may be.
    #[test]
    fn most_texts_are_short() {
        let sizes = |hi| {
            let walk = Walk::new(fitting("[a-z]*", 0, hi).unwrap());
            let mut rng = Rng::new(3);
            let mut sizes: Vec<usize> = (0..4000).map(|_| walk.text(&mut rng, &[]).len()).collect();
            sizes.sort_unstable();
            sizes
        };
        let (any, some) = (sizes(None), sizes(Some(200)));
        assert!(any[2000] <= 3 && any[3999] <= 40, "{} {}", any[2000], any[3999]);
        assert!(some[3400] < 200 && some[3600] == 200, "{} {}", some[3400], some[3600]);
    }
}
