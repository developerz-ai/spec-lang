//! From the tree of a pattern to the smallest table for it.

use super::parse::{Node, Set, normal};
use super::{Automaton, MOST_STATES, PatternError};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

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
    Done,
}

/// The pattern as places a text may be at, several at a time.
#[derive(Default)]
struct Places {
    states: Vec<State>,
    sets: Vec<Set>,
}

/// More than [`MOST_STATES`].
struct TooMany;

pub(super) fn build(pattern: &str, node: &Node) -> Result<Automaton, PatternError> {
    whole(node).map_err(|TooMany| too_many(pattern, node))
}

fn whole(node: &Node) -> Result<Automaton, TooMany> {
    let mut places = Places::default();
    let done = places.add(State::Done)?;
    let start = places.before(node, done)?;
    let (classes, of_set) = Classes::of(&places.sets);
    Ok(smallest(&classes, &places.table(start, classes.count, &of_set)?))
}

/// Which repetition takes the states: the first without which, said once, the pattern compiles, and how often it may
/// stand. Where none alone does it, the whole pattern.
fn too_many(pattern: &str, node: &Node) -> PatternError {
    let mut counted = Vec::new();
    repetitions(node, &mut counted);
    for (at, most) in counted {
        let fits = |n: u32| whole(&at_most(node, &at, n)).is_ok();
        if !fits(1) {
            continue;
        }
        // `fits(lo)` and not `fits(hi)`.
        let (mut lo, mut hi) = (1, most);
        while lo + 1 < hi {
            let half = lo.midpoint(hi);
            if fits(half) { lo = half } else { hi = half }
        }
        let it = pattern.get(at.clone()).unwrap_or(pattern);
        let what = format!("a pattern of more than {MOST_STATES} states: `{it}` takes them, and `{{{lo}}}` would fit");
        let note = "where what stands before it can end at many places, each of them is counted from at once";
        return PatternError::new(at, what).note(note);
    }
    PatternError::new(0..pattern.len(), format!("a pattern of more than {MOST_STATES} states"))
}

/// Where a part is said to stand a number of times, and the greatest number in it; what is around another first.
fn repetitions(node: &Node, out: &mut Vec<(Range<usize>, u32)>) {
    match node {
        Node::One(_) => {}
        Node::All(items) | Node::Any(items) => items.iter().for_each(|x| repetitions(x, out)),
        Node::Repeat { of, min, max, at } => {
            let most = max.unwrap_or(0).max(*min);
            if most > 1 {
                out.push((at.clone(), most));
            }
            repetitions(of, out);
        }
    }
}

/// The tree in which what stands at `at` is repeated `n` times where it was more.
fn at_most(node: &Node, at: &Range<usize>, n: u32) -> Node {
    let all = |items: &[Node]| items.iter().map(|x| at_most(x, at, n)).collect();
    match node {
        Node::One(set) => Node::One(set.clone()),
        Node::All(items) => Node::All(all(items)),
        Node::Any(ways) => Node::Any(all(ways)),
        Node::Repeat { of, min, max, at: here } => {
            let (min, max) = if here == at { ((*min).min(n), max.map(|max| max.min(n))) } else { (*min, *max) };
            Node::Repeat { of: Box::new(at_most(of, at, n)), min, max, at: here.clone() }
        }
    }
}

/// Some of the places, one bit for each.
type Bits = Vec<u64>;

impl Places {
    fn add(&mut self, s: State) -> Result<usize, TooMany> {
        if self.states.len() >= MOST_STATES {
            return Err(TooMany);
        }
        self.states.push(s);
        Ok(self.states.len() - 1)
    }

    /// The place from which `node` leads to `to`.
    fn before(&mut self, node: &Node, to: usize) -> Result<usize, TooMany> {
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
            Node::All(items) => items.iter().rev().try_fold(to, |to, item| self.before(item, to)),
            Node::Any(ways) => {
                let ways = ways.iter().map(|w| self.before(w, to)).collect::<Result<_, _>>()?;
                self.add(State::Free { to: ways })
            }
            Node::Repeat { of, min, max, .. } => {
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

    /// Every place that can be reached from these without a character.
    fn reach(&self, mut todo: Vec<usize>) -> Bits {
        let mut seen = vec![0; self.states.len().div_ceil(64)];
        while let Some(i) = todo.pop() {
            let bit = 1 << (i % 64);
            if seen[i / 64] & bit != 0 {
                continue;
            }
            seen[i / 64] |= bit;
            if let State::Free { to } = &self.states[i] {
                todo.extend(to);
            }
        }
        seen
    }

    /// The sets of places a text can lead to, as a table.
    fn table(&self, start: usize, classes: usize, of_set: &[BTreeSet<usize>]) -> Result<Table, TooMany> {
        // Places that wait for nothing tell no two sets apart.
        let mut waits = vec![0; self.states.len().div_ceil(64)];
        for (i, _) in self.states.iter().enumerate().filter(|(_, s)| !matches!(s, State::Free { .. })) {
            waits[i / 64] |= 1 << (i % 64);
        }
        let reach = |from: Vec<usize>| -> Bits { self.reach(from).iter().zip(&waits).map(|(a, b)| a & b).collect() };
        // The first place is the one where a text is done.
        let done = |at: &Bits| at.first().is_some_and(|word| word & 1 != 0);
        let first = reach(vec![start]);
        let mut table = Table { next: Vec::new(), accept: vec![done(&first)] };
        let mut known: BTreeMap<Bits, usize> = BTreeMap::from([(first.clone(), 0)]);
        let mut todo = vec![first];
        while let Some(at) = todo.get(table.next.len()) {
            let mut to = vec![Vec::new(); classes];
            for i in bits(at) {
                if let State::One { set, to: next } = &self.states[i] {
                    of_set[*set].iter().for_each(|class| to[*class].push(*next));
                }
            }
            let mut row = Vec::with_capacity(classes);
            for to in to {
                let to = reach(to);
                let next = match known.get(&to) {
                    Some(n) => *n,
                    None if todo.len() >= MOST_STATES => return Err(TooMany),
                    None => {
                        table.accept.push(done(&to));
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

fn bits(some: &[u64]) -> impl Iterator<Item = usize> {
    some.iter().enumerate().flat_map(|(i, word)| {
        let mut word = *word;
        std::iter::from_fn(move || {
            let bit = (word != 0).then(|| word.trailing_zeros() as usize)?;
            word &= word - 1;
            Some(i * 64 + bit)
        })
    })
}

/// The code points, joined where no set of the pattern tells them apart.
pub(super) struct Classes {
    /// `(first, last, class)`, ascending.
    pub(super) ranges: Vec<(u32, u32, usize)>,
    pub(super) count: usize,
}

impl Classes {
    /// Those of these sets, and which of them each set is made of.
    fn of(sets: &[Set]) -> (Classes, Vec<BTreeSet<usize>>) {
        // Where some set starts or has ended, another class may start.
        let cuts: BTreeSet<u32> = sets.iter().flatten().flat_map(|(lo, hi)| [*lo, hi + 1]).collect();
        let cuts: Vec<u32> = cuts.into_iter().collect();
        let mut classes = Classes { ranges: Vec::new(), count: 0 };
        let mut of_set = vec![BTreeSet::new(); sets.len()];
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
            within.into_iter().for_each(|set| _ = of_set[set].insert(class));
            classes.ranges.push((lo, hi, class));
        }
        (classes, of_set)
    }
}

pub(super) struct Table {
    pub(super) next: Vec<Vec<usize>>,
    pub(super) accept: Vec<bool>,
}

/// The table with equal states joined, then equal classes, both numbered by where they are first met.
pub(super) fn smallest(classes: &Classes, table: &Table) -> Automaton {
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
