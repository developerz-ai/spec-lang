//! From the tree of a pattern to the smallest table for it.

use super::parse::{Node, Set, normal};
use super::{Automaton, MOST_STATES, PatternError};
use std::collections::{BTreeMap, BTreeSet};

/// One place in the pattern.
enum State {
    /// Goes on over one code point of the set, by its number.
    One {
        set: usize,
        to: usize,
    },
    /// Goes on without one.
    Free {
        to: Vec<usize>,
    },
    /// Goes on where the text starts.
    AtStart {
        to: usize,
    },
    /// Goes on where it ends.
    AtEnd {
        to: usize,
    },
    Done,
}

/// The pattern as places a text may be at, several at a time.
#[derive(Default)]
struct Places {
    states: Vec<State>,
    sets: Vec<Set>,
}

fn too_many() -> PatternError {
    PatternError { at: 0, what: format!("a pattern that needs more than {MOST_STATES} states") }
}

pub(super) fn build(node: &Node) -> Result<Automaton, PatternError> {
    let mut places = Places::default();
    let done = places.add(State::Done)?;
    let start = places.before(node, done)?;
    let classes = Classes::of(&places.sets);
    Ok(smallest(&classes, &places.table(start, &classes)?))
}

impl Places {
    fn add(&mut self, s: State) -> Result<usize, PatternError> {
        if self.states.len() >= MOST_STATES {
            return Err(too_many());
        }
        self.states.push(s);
        Ok(self.states.len() - 1)
    }

    /// The place from which `node` leads to `to`.
    fn before(&mut self, node: &Node, to: usize) -> Result<usize, PatternError> {
        match node {
            Node::One(set) => {
                let set = match self.sets.iter().position(|s| s == set) {
                    Some(i) => i,
                    None => {
                        self.sets.push(set.clone());
                        self.sets.len() - 1
                    }
                };
                self.add(State::One { set, to })
            }
            Node::Start => self.add(State::AtStart { to }),
            Node::End => self.add(State::AtEnd { to }),
            Node::All(items) => items.iter().rev().try_fold(to, |to, item| self.before(item, to)),
            Node::Any(ways) => {
                let ways = ways.iter().map(|w| self.before(w, to)).collect::<Result<_, _>>()?;
                self.add(State::Free { to: ways })
            }
            Node::Repeat { of, min, max } => {
                let mut from = match max {
                    // Around again, or on.
                    None => {
                        let around = self.add(State::Free { to: vec![to] })?;
                        let first = self.before(of, around)?;
                        if let Some(State::Free { to }) = self.states.get_mut(around) {
                            to.push(first);
                        }
                        around
                    }
                    Some(max) => {
                        let mut from = to;
                        for _ in *min..*max {
                            let one_more = self.before(of, from)?;
                            from = self.add(State::Free { to: vec![one_more, to] })?;
                        }
                        from
                    }
                };
                for _ in 0..*min {
                    from = self.before(of, from)?;
                }
                Ok(from)
            }
        }
    }

    /// Every place that can be reached from these without a character, ascending; of those that wait only.
    fn reach(&self, from: impl IntoIterator<Item = usize>, at_start: bool, at_end: bool) -> Vec<usize> {
        let mut todo: Vec<usize> = from.into_iter().collect();
        let mut seen = vec![false; self.states.len()];
        while let Some(i) = todo.pop() {
            if std::mem::replace(&mut seen[i], true) {
                continue;
            }
            match &self.states[i] {
                State::Free { to } => todo.extend(to),
                State::AtStart { to } if at_start => todo.push(*to),
                State::AtEnd { to } if at_end => todo.push(*to),
                State::AtStart { .. } | State::AtEnd { .. } | State::One { .. } | State::Done => {}
            }
        }
        let waits = |i: &usize| seen[*i] && !matches!(self.states[*i], State::Free { .. } | State::AtStart { .. });
        (0..self.states.len()).filter(waits).collect()
    }

    fn ends(&self, at: &[usize], at_start: bool) -> bool {
        self.reach(at.iter().copied(), at_start, true).iter().any(|i| matches!(self.states[*i], State::Done))
    }

    /// The sets of places a text can lead to, as a table. The start is a set of its own: only there `^` holds.
    fn table(&self, start: usize, classes: &Classes) -> Result<Table, PatternError> {
        let first = self.reach([start], true, false);
        let mut table = Table { next: Vec::new(), accept: vec![self.ends(&[start], true)] };
        let mut known: BTreeMap<Vec<usize>, usize> = BTreeMap::new();
        let mut todo = vec![first];
        let mut done = 0;
        while let Some(at) = todo.get(done).cloned() {
            done += 1;
            let mut row = Vec::with_capacity(classes.count);
            for class in 0..classes.count {
                let to = at.iter().filter_map(|i| match &self.states[*i] {
                    State::One { set, to } if classes.of_set[*set].contains(&class) => Some(*to),
                    _ => None,
                });
                let to = self.reach(to, false, false);
                let next = match known.get(&to) {
                    Some(n) => *n,
                    None => {
                        if todo.len() >= MOST_STATES {
                            return Err(too_many());
                        }
                        table.accept.push(self.ends(&to, false));
                        todo.push(to.clone());
                        known.insert(to, todo.len() - 1);
                        todo.len() - 1
                    }
                };
                row.push(next);
            }
            table.next.push(row);
        }
        Ok(table)
    }
}

/// The code points, joined where no set of the pattern tells them apart.
struct Classes {
    /// `(first, last, class)`, ascending.
    ranges: Vec<(u32, u32, usize)>,
    count: usize,
    /// The classes each set is made of.
    of_set: Vec<BTreeSet<usize>>,
}

impl Classes {
    fn of(sets: &[Set]) -> Classes {
        // Where some set starts or has ended, another class may start.
        let cuts: BTreeSet<u32> = sets.iter().flatten().flat_map(|(lo, hi)| [*lo, hi + 1]).collect();
        let cuts: Vec<u32> = cuts.into_iter().collect();
        let mut classes = Classes { ranges: Vec::new(), count: 0, of_set: vec![BTreeSet::new(); sets.len()] };
        let mut known: BTreeMap<Vec<usize>, usize> = BTreeMap::new();
        for cut in cuts.windows(2) {
            let (lo, hi) = (cut[0], cut[1] - 1);
            let holds = |set: &Set| {
                let i = set.partition_point(|(_, last)| *last < lo);
                set.get(i).is_some_and(|(first, _)| *first <= lo)
            };
            let within: Vec<usize> = (0..sets.len()).filter(|i| holds(&sets[*i])).collect();
            if within.is_empty() {
                continue;
            }
            let class = *known.entry(within.clone()).or_insert(classes.count);
            classes.count = classes.count.max(class + 1);
            within.into_iter().for_each(|set| _ = classes.of_set[set].insert(class));
            classes.ranges.push((lo, hi, class));
        }
        classes
    }
}

struct Table {
    next: Vec<Vec<usize>>,
    accept: Vec<bool>,
}

/// The table with equal states joined, then equal classes, both numbered by where they are first met.
fn smallest(classes: &Classes, table: &Table) -> Automaton {
    let group = groups(table);
    // From there no text is taken any more, so a class that always leads there is as good as none.
    let dead =
        (0..group.len()).find(|s| !table.accept[*s] && table.next[*s].iter().all(|to| to == s)).map(|s| group[s]);
    // Two classes that lead to the same place from everywhere are one.
    let mut columns: BTreeMap<Vec<usize>, usize> = BTreeMap::new();
    let mut kept = Vec::new();
    let joined: Vec<Option<usize>> = (0..classes.count)
        .map(|class| {
            let column: Vec<usize> = table.next.iter().map(|row| group[row[class]]).collect();
            if column.iter().all(|to| Some(*to) == dead) {
                return None;
            }
            Some(*columns.entry(column).or_insert_with(|| {
                kept.push(class);
                kept.len() - 1
            }))
        })
        .collect();
    // One state of each group stands for it.
    let mut member = vec![0; group.len()];
    (0..group.len()).for_each(|s| member[group[s]] = s);
    let mut numbers = Numbers::default();
    numbers.of(group[0]);
    let (mut next, mut accept) = (Vec::new(), Vec::new());
    while let Some(g) = numbers.met.get(next.len()).copied() {
        let row = &table.next[member[g]];
        next.push(kept.iter().map(|class| small(numbers.of(group[row[*class]]))).collect());
        accept.push(table.accept[member[g]]);
    }
    Automaton { classes: ranges(classes, &joined), next, accept }
}

/// The ranges of the joined classes, joined where they touch.
fn ranges(classes: &Classes, joined: &[Option<usize>]) -> Vec<(u32, u32, u16)> {
    let mut by_class: BTreeMap<usize, Set> = BTreeMap::new();
    for (lo, hi, class) in &classes.ranges {
        if let Some(class) = joined[*class] {
            by_class.entry(class).or_default().push((*lo, *hi));
        }
    }
    let mut out: Vec<(u32, u32, u16)> = by_class
        .into_iter()
        .flat_map(|(class, set)| normal(set).into_iter().map(move |(lo, hi)| (lo, hi, small(class))))
        .collect();
    out.sort_unstable();
    out
}

/// [`MOST_STATES`] is below what a `u16` holds, and there are fewer classes than states of the pattern.
fn small(n: usize) -> u16 {
    u16::try_from(n).unwrap_or(u16::MAX)
}

/// Numbers in the order things are first asked for.
#[derive(Default)]
struct Numbers {
    met: Vec<usize>,
    of: BTreeMap<usize, usize>,
}

impl Numbers {
    fn of(&mut self, x: usize) -> usize {
        *self.of.entry(x).or_insert_with(|| {
            self.met.push(x);
            self.met.len() - 1
        })
    }
}

/// The group of each state: two are in one when no text tells them apart (Hopcroft). It starts with those that accept
/// and those that do not, and splits a group where a class leads only some of it into another.
fn groups(table: &Table) -> Vec<usize> {
    let n = table.next.len();
    let count = table.next.first().map_or(0, Vec::len);
    let mut into: Vec<Vec<Vec<usize>>> = vec![vec![Vec::new(); n]; count];
    for (s, row) in table.next.iter().enumerate() {
        row.iter().enumerate().for_each(|(class, to)| into[class][*to].push(s));
    }
    let (yes, no): (Vec<usize>, Vec<usize>) = (0..n).partition(|s| table.accept[*s]);
    let mut members: Vec<Vec<usize>> = [yes, no].into_iter().filter(|g| !g.is_empty()).collect();
    let mut group = vec![0; n];
    members.iter().enumerate().for_each(|(g, states)| states.iter().for_each(|s| group[*s] = g));
    let mut waiting: BTreeSet<usize> = (0..members.len()).collect();
    while let Some(by) = waiting.pop_first() {
        let by = members[by].clone();
        for into in &into {
            let mut hit: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
            by.iter().flat_map(|to| &into[*to]).for_each(|s| hit.entry(group[*s]).or_default().push(*s));
            for (g, states) in hit {
                if states.len() == members[g].len() {
                    continue;
                }
                let new = members.len();
                states.iter().for_each(|s| group[*s] = new);
                members[g].retain(|s| group[*s] == g);
                members.push(states);
                // What split by the whole group is done; what is left to do is done by the smaller part.
                if waiting.contains(&g) || members[new].len() <= members[g].len() {
                    waiting.insert(new);
                } else {
                    waiting.insert(g);
                }
            }
        }
    }
    group
}
