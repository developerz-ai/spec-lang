//! What several patterns say of one text together, as one table.

use super::build::{Classes, Table, smallest};
use super::parse::others;
use super::{Automaton, MOST_STATES};
use std::collections::{BTreeMap, BTreeSet};

impl Automaton {
    /// The texts for which `takes` is true of whether each of the patterns takes them. `None`: it needs more than
    /// [`MOST_STATES`].
    pub fn joined(of: &[&Automaton], takes: impl Fn(&[bool]) -> bool) -> Option<Automaton> {
        let (classes, sample) = cuts(of);
        // Where each of the patterns is; `None`: it takes no text any more.
        let first: Vec<Option<usize>> = vec![Some(0); of.len()];
        let accept = |at: &[Option<usize>]| {
            let each: Vec<bool> = at.iter().zip(of).map(|(at, a)| at.is_some_and(|state| a.ends(state))).collect();
            takes(&each)
        };
        let mut table = Table { next: Vec::new(), accept: vec![accept(&first)] };
        let mut known = BTreeMap::from([(first.clone(), 0)]);
        let mut todo = vec![first];
        while let Some(at) = todo.get(table.next.len()).cloned() {
            let mut row = Vec::with_capacity(classes.count);
            for c in &sample {
                let to: Vec<Option<usize>> = at.iter().zip(of).map(|(at, a)| a.step((*at)?, *c)).collect();
                let next = match known.get(&to) {
                    Some(n) => *n,
                    None if todo.len() >= MOST_STATES => return None,
                    None => {
                        table.accept.push(accept(&to));
                        todo.push(to.clone());
                        known.insert(to, todo.len() - 1);
                        todo.len() - 1
                    }
                };
                row.push(next);
            }
            table.next.push(row);
        }
        Some(smallest(&classes, &table))
    }
}

/// Every character, joined where none of the patterns tells them apart, and one of each class.
fn cuts(of: &[&Automaton]) -> (Classes, Vec<char>) {
    let every = others(Vec::new());
    let edges = of.iter().flat_map(|a| &a.classes).flat_map(|(first, last, _)| [*first, last + 1]);
    let edges: BTreeSet<u32> = edges.chain(every.iter().map(|(first, _)| *first)).collect();
    let (mut ranges, mut known, mut sample) = (Vec::new(), BTreeMap::new(), Vec::new());
    for (first, last) in every {
        let mut from = first;
        for to in edges.range(first + 1..=last).map(|edge| edge - 1).chain([last]) {
            if let Some(c) = char::from_u32(from) {
                let class = *known.entry(of.iter().map(|a| a.class(c)).collect::<Vec<_>>()).or_insert_with(|| {
                    sample.push(c);
                    sample.len() - 1
                });
                ranges.push((from, to, class));
            }
            from = to + 1;
        }
    }
    (Classes { ranges, count: sample.len() }, sample)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_patterns_say_together_is_the_table_of_one_pattern() {
        let re = |p: &str| Automaton::compile(p).unwrap();
        let both = |a: &str, b: &str| Automaton::joined(&[&re(a), &re(b)], |t| t[0] && t[1]);
        let but = |a: &str, b: &str| Automaton::joined(&[&re(a), &re(b)], |t| t[0] && !t[1]);
        assert_eq!(both("[a-m]+", "[g-z]*"), Some(re("[g-m]+")));
        assert_eq!(both("a+", "b+"), Some(re("[^\\u{0}-\\u{10FFFF}]")));
        assert_eq!(but("[a-z-]+", "-.*|.*-"), Some(re("[a-z]([a-z-]*[a-z])?")));
        assert_eq!(but(".*", "a|b"), Some(re("|[^ab\\n]|..+")));
        assert_eq!(Automaton::joined(&[&re("a")], |t| !t[0]).map(|a| a.matches("\u{1F600}\n")), Some(true));
        // Counting to 101 and to 103 at once takes their product.
        assert_eq!(both("(a{101})*", "(a{103})*"), None);
    }
}
