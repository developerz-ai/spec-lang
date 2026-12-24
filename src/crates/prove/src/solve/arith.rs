//! Integer facts together: a sum of them that is false, or numbers that meet them all.
//!
//! Equalities are used up first, each to take one unknown out of the others. What is left are upper bounds of sums,
//! each divided by what divides its factors, which is where whole numbers say more than fractions. Then the simplex
//! method in the form of Dutertre and de Moura, with Bland's rule, so it ends.

use super::ratio::Ratio;
use crate::term::gcd;
use std::cmp::Ordering;
use std::collections::BTreeMap;

/// `atoms + constant <= 0`, or `= 0`; the atoms by any numbers the caller likes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Row {
    pub atoms: BTreeMap<u32, i128>,
    pub constant: i128,
    pub equal: bool,
}

/// Where a row of [`Sums`] is from.
#[derive(Clone, Debug)]
pub enum From {
    /// The n-th of the caller's.
    Given(usize),
    /// `by` times this row is at least the sum of others, each by its number and a factor; whole numbers do the rest.
    Cut { of: Vec<(usize, i128)>, by: i128 },
}

#[derive(Debug)]
pub enum Answer {
    /// Rows, by number, with the factors under which they add up to more than 0.
    Never(Vec<(usize, i128)>),
    /// Numbers that meet every row.
    Numbers(BTreeMap<u32, i128>),
    /// Fractions do; this atom is between the number and the next.
    Between(u32, i128),
    /// A number past 128 bits, or too many steps.
    TooFar,
}

/// The rows there are: the caller's, then what was cut from them.
#[derive(Debug)]
pub struct Sums {
    pub rows: Vec<(Row, From)>,
    /// What may still be looked at.
    pub looks: u64,
}

/// A row that is worked on, as a sum of rows by number.
#[derive(Clone, Debug)]
struct Work {
    row: Row,
    of: BTreeMap<usize, i128>,
}

const PIVOTS: u32 = 400;

impl Row {
    fn plus(&mut self, other: &Row, by: i128) -> Option<()> {
        self.constant = self.constant.checked_add(other.constant.checked_mul(by)?)?;
        for (&a, &c) in &other.atoms {
            bump(&mut self.atoms, a, c.checked_mul(by)?)?;
        }
        Some(())
    }

    fn step(&self) -> i128 {
        self.atoms.values().fold(0, |g, &c| gcd(g, c))
    }
}

/// `None` when no look is left.
fn pay(looks: &mut u64, n: usize) -> Option<()> {
    *looks = looks.saturating_sub(n as u64);
    (*looks > 0).then_some(())
}

fn bump<K: Ord>(into: &mut BTreeMap<K, i128>, key: K, by: i128) -> Option<()> {
    let sum = into.remove(&key).unwrap_or(0).checked_add(by)?;
    if sum != 0 {
        into.insert(key, sum);
    }
    Some(())
}

impl Work {
    fn plus(&mut self, other: &Work, by: i128) -> Option<()> {
        self.row.plus(&other.row, by)?;
        for (&n, &c) in &other.of {
            bump(&mut self.of, n, c.checked_mul(by)?)?;
        }
        Some(())
    }
}

impl Sums {
    pub fn new(rows: Vec<Row>, looks: u64) -> Sums {
        Sums { rows: rows.into_iter().enumerate().map(|(n, r)| (r, From::Given(n))).collect(), looks }
    }

    pub fn solve(&mut self) -> Answer {
        self.try_solve().unwrap_or(Answer::TooFar)
    }

    fn never(work: &Work) -> Answer {
        Answer::Never(work.of.iter().map(|(&n, &c)| (n, c)).collect())
    }

    fn try_solve(&mut self) -> Option<Answer> {
        let given = self.rows.iter().enumerate();
        let mut work: Vec<Work> =
            given.map(|(n, (row, _))| Work { row: row.clone(), of: BTreeMap::from([(n, 1)]) }).collect();
        // Each with the atom it says the value of, for the numbers at the end.
        let mut solved: Vec<(u32, Row)> = Vec::new();
        loop {
            pay(&mut self.looks, work.len())?;
            let mut next = None;
            for (i, w) in work.iter_mut().enumerate() {
                let row = &w.row;
                if !row.equal {
                    continue;
                }
                let step = row.step();
                if step == 0 {
                    if row.constant != 0 {
                        // `constant = 0`, taken the way that makes it above 0.
                        if row.constant < 0 {
                            for c in w.of.values_mut() {
                                *c = c.checked_neg()?;
                            }
                        }
                        return Some(Sums::never(w));
                    }
                    next = Some((i, None));
                    break;
                }
                if row.constant % step != 0 {
                    return self.no_whole(w, step);
                }
                if step > 1 {
                    let row = Row {
                        atoms: row.atoms.iter().map(|(&a, &c)| (a, c / step)).collect(),
                        constant: row.constant / step,
                        equal: true,
                    };
                    *w = self.cut(w, step, row);
                }
                if let Some((&atom, &c)) = w.row.atoms.iter().find(|(_, c)| matches!(c, 1 | -1)) {
                    next = Some((i, Some((atom, c))));
                    break;
                }
            }
            let Some((i, by)) = next else { break };
            let used = work.remove(i);
            if let Some((atom, c)) = by {
                for w in &mut work {
                    if let Some(&d) = w.row.atoms.get(&atom) {
                        pay(&mut self.looks, used.row.atoms.len() + used.of.len())?;
                        w.plus(&used, d.checked_mul(-c)?)?;
                    }
                }
                // `c * atom + rest = 0`, and `c` is its own inverse.
                let mut rest = Row::default();
                rest.plus(&used.row, -c)?;
                rest.atoms.remove(&atom);
                solved.push((atom, rest));
            }
        }
        // An equality without a factor of 1 is two bounds.
        let mut bounds: Vec<Work> = Vec::new();
        for mut w in work {
            let equal = std::mem::replace(&mut w.row.equal, false);
            if equal {
                let mut other = Work { row: Row::default(), of: BTreeMap::new() };
                other.plus(&w, -1)?;
                bounds.push(other);
            }
            bounds.push(w);
        }
        let mut kept: BTreeMap<Vec<(u32, i128)>, Work> = BTreeMap::new();
        for w in bounds {
            let step = w.row.step();
            if step == 0 {
                if w.row.constant > 0 {
                    return Some(Sums::never(&w));
                }
                continue;
            }
            let w = if step == 1 {
                w
            } else {
                // `step * s + constant <= 0`, so `s <= floor(-constant / step)`.
                let row = Row {
                    atoms: w.row.atoms.iter().map(|(&a, &c)| (a, c / step)).collect(),
                    constant: w.row.constant.checked_neg()?.div_euclid(step).checked_neg()?,
                    equal: false,
                };
                self.cut(&w, step, row)
            };
            // Of two bounds of one sum the lower is enough.
            let key: Vec<(u32, i128)> = w.row.atoms.iter().map(|(&a, &c)| (a, c)).collect();
            match kept.get(&key) {
                Some(old) if old.row.constant >= w.row.constant => {}
                _ => _ = kept.insert(key, w),
            }
        }
        let bounds: Vec<Work> = kept.into_values().collect();
        match simplex(&bounds, &mut self.looks)? {
            Simplex::Never(factors) => {
                let mut sum = Work { row: Row::default(), of: BTreeMap::new() };
                for (i, c) in factors {
                    sum.plus(&bounds[i], c)?;
                }
                Some(Sums::never(&sum))
            }
            Simplex::Point(point) => {
                if let Some((&a, v)) = point.iter().find(|(_, v)| v.den != 1) {
                    return Some(Answer::Between(a, v.floor()));
                }
                let mut numbers: BTreeMap<u32, i128> = point.into_iter().map(|(a, v)| (a, v.num)).collect();
                for (atom, rest) in solved.into_iter().rev() {
                    let mut v = rest.constant;
                    for (a, c) in rest.atoms {
                        v = v.checked_add(numbers.entry(a).or_default().checked_mul(c)?)?;
                    }
                    numbers.insert(atom, v);
                }
                Some(Answer::Numbers(numbers))
            }
        }
    }

    /// `row`, of which `by` times is at least `work`.
    fn cut(&mut self, work: &Work, by: i128, row: Row) -> Work {
        self.rows.push((row.clone(), From::Cut { of: work.of.iter().map(|(&n, &c)| (n, c)).collect(), by }));
        Work { row, of: BTreeMap::from([(self.rows.len() - 1, 1)]) }
    }

    /// `step * s + constant = 0` where `step` does not divide the constant: `s` lies below one whole number and above it.
    fn no_whole(&mut self, work: &Work, step: i128) -> Option<Answer> {
        let mut sum = Work { row: Row::default(), of: BTreeMap::new() };
        for sign in [1, -1] {
            let mut side = Work { row: Row::default(), of: BTreeMap::new() };
            side.plus(work, sign)?;
            let row = Row {
                atoms: side.row.atoms.iter().map(|(&a, &c)| (a, c / step)).collect(),
                constant: side.row.constant.checked_neg()?.div_euclid(step).checked_neg()?,
                equal: false,
            };
            let side = self.cut(&side, step, row);
            sum.plus(&side, 1)?;
        }
        Some(Sums::never(&sum))
    }
}

enum Simplex {
    Never(Vec<(usize, i128)>),
    Point(BTreeMap<u32, Ratio>),
}

/// Whether some fractions meet every bound. Unknowns `0..n` are the atoms, which have no bounds; behind them stands one
/// for the sum of each row, which has an upper one.
fn simplex(rows: &[Work], looks: &mut u64) -> Option<Simplex> {
    let mut atoms: Vec<u32> = rows.iter().flat_map(|w| w.row.atoms.keys().copied()).collect();
    atoms.sort_unstable();
    atoms.dedup();
    let n = atoms.len();
    let at = |a: u32| atoms.binary_search(&a).unwrap_or(0);
    let most: Vec<Ratio> = rows.iter().map(|w| w.row.constant.checked_neg().map(Ratio::int)).collect::<Option<_>>()?;
    let mut value = vec![Ratio::ZERO; n + rows.len()];
    // Each basic unknown as a sum of the others.
    let mut basic: BTreeMap<usize, BTreeMap<usize, Ratio>> = BTreeMap::new();
    for (i, w) in rows.iter().enumerate() {
        basic.insert(n + i, w.row.atoms.iter().map(|(&a, &c)| (at(a), Ratio::int(c))).collect());
    }
    for _ in 0..PIVOTS {
        pay(looks, basic.len())?;
        let mut broken = None;
        for &b in basic.keys() {
            if b >= n && value[b].cmp(most[b - n])? == Ordering::Greater {
                broken = Some(b);
                break;
            }
        }
        let Some(b) = broken else {
            return Some(Simplex::Point(atoms.iter().enumerate().map(|(i, &a)| (a, value[i])).collect()));
        };
        // It has to go down: by one whose factor is above 0 going down, or by one below 0 going up.
        let mut by = None;
        for (&x, c) in &basic[&b] {
            if c.num > 0 || x < n || value[x].cmp(most[x - n])? == Ordering::Less {
                by = Some((x, *c));
                break;
            }
        }
        let Some((x, c)) = by else {
            let mut factors = vec![(b - n, Ratio::ONE)];
            for (&x, c) in &basic[&b] {
                factors.push((x - n, c.neg()?));
            }
            let mut whole = 1i128;
            for (_, c) in &factors {
                whole = (whole / gcd(whole, c.den).max(1)).checked_mul(c.den)?;
            }
            let factors = factors.into_iter().map(|(i, c)| Some((i, c.num.checked_mul(whole / c.den)?)));
            return factors.collect::<Option<_>>().map(Simplex::Never);
        };
        // `b` goes to its bound, `x` by as much as that takes, and they change places.
        let theta = most[b - n].add(value[b].neg()?)?.mul(c.inverse()?)?;
        value[b] = most[b - n];
        value[x] = value[x].add(theta)?;
        for (&other, sum) in &basic {
            if let (true, Some(d)) = (other != b, sum.get(&x)) {
                value[other] = value[other].add(d.mul(theta)?)?;
            }
        }
        let mut sum = basic.remove(&b)?;
        sum.remove(&x);
        let inverse = c.inverse()?;
        let less = inverse.neg()?;
        for d in sum.values_mut() {
            *d = d.mul(less)?;
        }
        sum.insert(b, inverse);
        for other in basic.values_mut() {
            let Some(d) = other.remove(&x) else { continue };
            pay(looks, sum.len())?;
            for (&y, &e) in &sum {
                let new = other.get(&y).copied().unwrap_or(Ratio::ZERO).add(d.mul(e)?)?;
                if new.num == 0 {
                    other.remove(&y)
                } else {
                    other.insert(y, new)
                };
            }
        }
        basic.insert(x, sum);
    }
    None
}
