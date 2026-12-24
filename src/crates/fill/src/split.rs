//! A body that is put together from what is right for a part of the examples, or for a part of the value: `if` and
//! `match`, a record from its fields, a sum from its terms. Terms are never tried in pairs: which examples a term is
//! right for is a set, there are few different ones, and a condition is asked only where it parts them; what a field has
//! to be is known from what the record has to be, and what is left of a sum from the sum and one of its terms.

use crate::bank::{Bank, TermNo};
use crate::hash::Quick;
use crate::ops::{Math, TypeNo};
use crate::values::{No, STOPS};
use crate::weave::{Piece, Reads, weave};
use std::collections::{BTreeMap, HashMap};

/// Examples, a bit for each.
pub(crate) type Set = u64;

/// So many ways are kept for one set of examples: they are right for the same, and may differ elsewhere.
const WAYS: usize = 3;

/// So many of the whole are offered: a check may refuse the lightest ones, all of which are right in every example.
const OFFERED: usize = 48;

/// So many ways are taken for each side of an `if`.
const SIDES: usize = 2;

/// A branch in a branch in a branch is as deep as it goes.
const DEPTH: u8 = 3;

/// Of what looks at the weights of terms that may come: conditions and scrutinees.
const SCRUTINEE: u16 = 2;

/// Of a sum of three, two weigh no more than this.
const LIGHT: u16 = 1;

/// What a text shows weighs no more than this, and there are no more such terms.
const SHOWN: u16 = 3;
const SHOWS: usize = 400;

/// Looking whether so many sets are the right ones takes an evaluation step.
const A_STEP: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Plan {
    Term(TermNo),
    /// An operation of these: `Vec3(a, y: b, z: c)`, `a + b`.
    Make(u32, Vec<Plan>),
    /// `"{a} has {b}"`.
    Weave(Vec<Piece>),
    /// `if c then a else b`.
    If(TermNo, Box<Plan>, Box<Plan>),
    /// `c and a`, `c or b`: an `if` of which one side is `false` or `true`.
    And(TermNo, Box<Plan>),
    Or(TermNo, Box<Plan>),
    /// `match s { .. }`, an arm for each variant by its tag. One that no example has goes with the last.
    Match(TermNo, Vec<(u32, Plan)>),
}

/// How a plan is weighed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Weighed {
    pub(crate) weight: u16,
    pub(crate) plan: Plan,
}

/// Terms with their weights.
type Ways = Vec<(u16, TermNo)>;
/// The examples for which a condition is true, and those for which it is false.
type Sides = (Set, Set);

/// What is looked for: the hole's own value, or that of a part of it.
#[derive(Debug)]
struct Goal {
    ty: TypeNo,
    /// What it has to be in each example; [`STOPS`] where nobody says.
    wants: Vec<No>,
    says: Set,
    /// For each set of examples the lightest terms that are right for just those.
    right: BTreeMap<Set, Ways>,
    /// The terms up to this weight were looked at.
    looked: u16,
    /// How it is made of others, when that was asked.
    parts: Option<Vec<Part>>,
    /// Sums that are right wherever somebody says what is wanted, and up to which weight their terms were looked at.
    sums: Vec<Weighed>,
    summed: u16,
}

/// A record or a variant that is wanted in the examples `of`, by the goals of its fields.
#[derive(Clone, Debug)]
struct Part {
    op: u32,
    of: Set,
    fields: Vec<usize>,
}

/// What every term of a type gives in some of the examples, by that.
#[derive(Debug, Default)]
struct Gives {
    looked: u16,
    terms: HashMap<Vec<No>, (u16, TermNo), Quick>,
}

/// The terms that matter for a split, as far as they were looked at.
#[derive(Debug, Default)]
pub(crate) struct Split {
    /// The first is the hole's own.
    goals: Vec<Goal>,
    /// For each way of parting them the lightest conditions: where it is true, and where false.
    conditions: BTreeMap<Sides, Ways>,
    /// The terms that are always true and always false.
    constants: [Option<TermNo>; 2],
    /// The terms of a sum type, and which examples have which variant.
    sums: Vec<(u16, TermNo, BTreeMap<u32, Set>)>,
    gives: BTreeMap<(TypeNo, Set), Gives>,
    /// Texts from the values they show, by goal and examples, and up to which weight those were looked at.
    woven: BTreeMap<(usize, Set), (u16, Option<Weighed>)>,
    known: BTreeMap<(usize, Set, u8), Vec<Weighed>>,
    pub(crate) spent: u64,
    /// No more than this is spent now.
    most: u64,
    /// What is asked now: right in these examples, with so many branches in each other.
    whole: Set,
    deepest: u8,
}

impl Goal {
    fn new(ty: TypeNo, wants: Vec<No>) -> Goal {
        let says = (0..).zip(&wants).filter(|(_, n)| **n != STOPS).fold(0, |set, (e, _): (u32, _)| set | 1 << e);
        let (right, sums) = (BTreeMap::new(), Vec::new());
        Goal { ty, wants, says, right, looked: 0, parts: None, sums, summed: 0 }
    }

    /// `t` is right for the examples `set`.
    fn is_right_for(&mut self, set: Set, weight: u16, t: TermNo) {
        let ways = self.right.entry(set).or_default();
        if set != 0 && ways.len() < WAYS {
            ways.push((weight, t));
        }
    }
}

impl Split {
    /// `wants` is what the hole has to give, where it is known and no failure.
    pub(crate) fn new(ty: TypeNo, wants: Vec<No>) -> Split {
        Split { goals: vec![Goal::new(ty, wants)], ..Split::default() }
    }

    /// `t` is right for the examples `set`: whoever knows what the hole has to give says so.
    pub(crate) fn is_right_for(&mut self, set: Set, weight: u16, t: TermNo) {
        self.goals[0].is_right_for(set, weight, t);
    }

    /// The conditions and the sums among the terms that weigh `weight`. The first `asked` examples count.
    pub(crate) fn learn(&mut self, bank: &Bank<'_, '_, '_>, bool: Option<TypeNo>, weight: u16, asked: usize) {
        for t in bool.map_or(&[][..], |bool| bank.weighing(bool, weight)) {
            let (mut yes, mut no): (Set, Set) = (0, 0);
            for (e, v) in bank.row(*t).iter().take(asked).enumerate() {
                match bank.bool(*v) {
                    Some(true) => yes |= 1 << e,
                    Some(false) => no |= 1 << e,
                    None => {}
                }
            }
            if yes != 0 && no != 0 {
                let ways = self.conditions.entry((yes, no)).or_default();
                if ways.len() < WAYS {
                    ways.push((weight, *t));
                }
            } else if !bank.term(*t).reads {
                self.constants[usize::from(yes == 0)] = Some(*t);
            }
        }
        if weight > SCRUTINEE {
            return;
        }
        for (n, term) in bank.terms.iter().enumerate().filter(|(_, term)| term.weight == weight && term.reads) {
            let Ok(t) = TermNo::try_from(n) else { return };
            let all: Option<Vec<u32>> = bank.row(t).iter().take(asked).map(|v| bank.tag(*v)).collect();
            let mut tags: BTreeMap<u32, Set> = BTreeMap::new();
            for (e, tag) in all.unwrap_or_default().into_iter().enumerate() {
                *tags.entry(tag).or_default() |= 1 << e;
            }
            if tags.len() > 1 {
                self.sums.push((term.weight, t, tags));
            }
        }
    }

    /// What is right for all of `set`, the lightest first, and is no single term. It takes at most `most` steps.
    pub(crate) fn solve(&mut self, bank: &mut Bank<'_, '_, '_>, set: Set, most: u64) -> Vec<Weighed> {
        self.known.clear();
        self.most = self.spent + most;
        self.whole = set;
        for depth in 0..=DEPTH {
            self.deepest = depth;
            let mut found = self.ways(bank, 0, set, depth);
            found.retain(|w| !matches!(w.plan, Plan::Term(_)));
            if !found.is_empty() {
                return found;
            }
        }
        Vec::new()
    }

    fn ways(&mut self, bank: &mut Bank<'_, '_, '_>, goal: usize, set: Set, depth: u8) -> Vec<Weighed> {
        if let Some(known) = self.known.get(&(goal, set, depth)) {
            return known.clone();
        }
        self.look(bank, goal);
        let mut found: Vec<Weighed> = Vec::new();
        for (right, ways) in &self.goals[goal].right {
            if right & set == set {
                found.extend(ways.iter().map(|(weight, t)| Weighed { weight: *weight, plan: Plan::Term(*t) }));
            }
        }
        self.spent += (self.goals[goal].right.len() / A_STEP + 1) as u64;
        lightest(&mut found, 2 * WAYS);
        self.made(bank, goal, set, depth, &mut found);
        by_heart_last(bank, &mut found);
        // One example is no reason to look at it twice.
        if depth > 0 && set.count_ones() > 1 {
            self.parted(bank, goal, set, depth, &mut found);
        }
        let is_whole = goal == 0 && depth == self.deepest && set == self.whole;
        lightest(&mut found, if is_whole { OFFERED } else { 2 * WAYS });
        self.known.insert((goal, set, depth), found.clone());
        found
    }

    /// The new terms of the type of a part. Those of the hole itself were looked at by whoever made them.
    fn look(&mut self, bank: &Bank<'_, '_, '_>, goal: usize) {
        let (is_own, g) = (goal == 0, &mut self.goals[goal]);
        while !is_own && g.looked < bank.made() {
            g.looked += 1;
            for t in bank.weighing(g.ty, g.looked) {
                let row = bank.row(*t).iter().zip(&g.wants).enumerate();
                let set = row.filter(|(_, (n, want))| n == want && **n != STOPS).fold(0, |set, (e, _)| set | 1 << e);
                g.is_right_for(set, g.looked, *t);
            }
            self.spent += (bank.weighing(g.ty, g.looked).len() / A_STEP + 1) as u64;
        }
    }

    /// A record from its fields, and a sum from its terms.
    fn made(&mut self, bank: &mut Bank<'_, '_, '_>, goal: usize, set: Set, depth: u8, found: &mut Vec<Weighed>) {
        if self.goals[goal].says & set != set || self.spent >= self.most {
            return;
        }
        for part in self.parts(bank, goal).into_iter().filter(|part| part.of & set == set) {
            let mut fields = Vec::new();
            for field in &part.fields {
                let ways = self.ways(bank, *field, set, depth);
                let Some(way) = ways.into_iter().next() else { break };
                fields.push(way);
            }
            if fields.len() == part.fields.len() {
                let weight = 1 + fields.iter().map(|w| w.weight).sum::<u16>();
                found.push(Weighed { weight, plan: Plan::Make(part.op, fields.into_iter().map(|w| w.plan).collect()) });
            }
        }
        found.extend(self.woven(bank, goal, set));
        if self.goals[goal].says == set {
            self.sum(bank, goal);
            found.extend(self.goals[goal].sums.iter().cloned());
        }
    }

    /// A text from the values that it shows.
    fn woven(&mut self, bank: &Bank<'_, '_, '_>, goal: usize, set: Set) -> Option<Weighed> {
        let upto = bank.made().min(SHOWN);
        if let Some((_, known)) = self.woven.get(&(goal, set)).filter(|(looked, _)| *looked >= upto) {
            return known.clone();
        }
        let at: Vec<usize> = (0..self.goals[goal].wants.len()).filter(|e| set & (1 << e) != 0).collect();
        let texts: Option<Vec<String>> = at.iter().map(|e| bank.text_of(self.goals[goal].wants[*e])).collect();
        let texts = texts?;
        let mut shown: Vec<Reads> = Vec::new();
        for (n, term) in (0..).zip(&bank.terms) {
            if term.weight > upto || shown.len() >= SHOWS {
                break;
            }
            let reads = || at.iter().map(|e| bank.shown(bank.row(n)[*e])).collect::<Option<Vec<String>>>();
            // The whole text itself is a term of its own.
            if let Some(reads) = Some(term).filter(|t| t.reads).and_then(|_| reads())
                && reads != texts
                && shown.iter().all(|known| known.texts != reads)
            {
                shown.push(Reads { term: n, weight: term.weight, texts: reads });
            }
        }
        let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
        let (found, looked) = weave(&texts, &shown);
        self.spent += (looked * (shown.len() / A_STEP + 1)) as u64;
        let found = found.map(|(weight, pieces)| Weighed { weight, plan: Plan::Weave(pieces) });
        self.woven.insert((goal, set), (upto, found.clone()));
        found
    }

    fn parts(&mut self, bank: &mut Bank<'_, '_, '_>, goal: usize) -> Vec<Part> {
        if let Some(parts) = &self.goals[goal].parts {
            return parts.clone();
        }
        let (ty, wants) = (self.goals[goal].ty, self.goals[goal].wants.clone());
        let mut parts = Vec::new();
        for (op, takes) in bank.makers(ty) {
            let mut fields: Vec<Vec<No>> = vec![vec![STOPS; wants.len()]; takes.len()];
            let mut of: Set = 0;
            for (e, want) in wants.iter().enumerate() {
                let Some(held) = bank.held(op, *want, e) else { continue };
                of |= 1 << e;
                fields.iter_mut().zip(held).for_each(|(field, n)| field[e] = n);
            }
            if of != 0 {
                let fields = takes.into_iter().zip(fields).map(|(ty, wants)| self.goal(ty, wants)).collect();
                parts.push(Part { op, of, fields });
            }
        }
        self.goals[goal].parts = Some(parts.clone());
        parts
    }

    fn goal(&mut self, ty: TypeNo, wants: Vec<No>) -> usize {
        // The hole's own is judged by whoever has it, and is no part of itself.
        let same = self.goals.iter().skip(1).position(|g| g.ty == ty && g.wants == wants);
        same.map_or_else(
            || {
                self.goals.push(Goal::new(ty, wants));
                self.goals.len() - 1
            },
            |at| at + 1,
        )
    }

    /// Sums and products of two terms, and of three where two of them are light: what is left when one is taken away is
    /// looked up.
    fn sum(&mut self, bank: &mut Bank<'_, '_, '_>, goal: usize) {
        let (ty, says) = (self.goals[goal].ty, self.goals[goal].says);
        let math = bank.math(ty);
        if math.is_empty() || self.goals[goal].summed >= bank.made() {
            return;
        }
        let at: Vec<usize> = (0..self.goals[goal].wants.len()).filter(|e| says & (1 << e) != 0).collect();
        let gives = self.gives.entry((ty, says)).or_default();
        while gives.looked < bank.made() {
            gives.looked += 1;
            for t in bank.weighing(ty, gives.looked) {
                let row = bank.row(*t);
                gives.terms.entry(at.iter().map(|e| row[*e]).collect()).or_insert((gives.looked, *t));
            }
        }
        let wants: Vec<No> = at.iter().map(|e| self.goals[goal].wants[*e]).collect();
        let mut found = std::mem::take(&mut self.goals[goal].sums);
        let gives = &self.gives[&(ty, says)];
        let before = bank.spent;
        let over = |bank: &Bank<'_, '_, '_>, spent: u64| spent + (bank.spent - before) >= self.most;
        for weight in self.goals[goal].summed + 1..=bank.made() {
            for t in bank.weighing(ty, weight).to_vec() {
                if over(bank, self.spent) {
                    break;
                }
                let row: Vec<No> = at.iter().map(|e| bank.row(t)[*e]).collect();
                for (left, make) in left_of(bank, &math, &wants, &row, &at) {
                    if let Some((other, x)) = gives.terms.get(&left) {
                        let plan = make.of(Plan::Term(t), Plan::Term(*x));
                        found.push(Weighed { weight: 1 + weight + other, plan });
                    }
                }
            }
        }
        // The heavy one may have come only now, so all pairs of light ones are asked again.
        let light: Vec<TermNo> = (1..=LIGHT).flat_map(|w| bank.weighing(ty, w).to_vec()).collect();
        let row_of = |bank: &Bank<'_, '_, '_>, t: TermNo| -> Vec<No> { at.iter().map(|e| bank.row(t)[*e]).collect() };
        for a in &light {
            let row = row_of(bank, *a);
            for (left, outer) in left_of(bank, &math, &wants, &row, &at) {
                for b in &light {
                    if over(bank, self.spent) {
                        break;
                    }
                    let row = row_of(bank, *b);
                    for (rest, inner) in left_of(bank, &math, &left, &row, &at) {
                        if let Some((weight, x)) = gives.terms.get(&rest) {
                            let plan = outer.of(Plan::Term(*a), inner.of(Plan::Term(*b), Plan::Term(*x)));
                            found.push(Weighed { weight: 2 + 2 * LIGHT + weight, plan });
                        }
                    }
                }
            }
        }
        self.spent += std::mem::replace(&mut bank.spent, before) - before;
        lightest(&mut found, 2 * WAYS);
        self.goals[goal].sums = found;
        self.goals[goal].summed = bank.made();
    }

    /// `if`, `and`, `or` and `match`.
    fn parted(&mut self, bank: &mut Bank<'_, '_, '_>, goal: usize, set: Set, depth: u8, found: &mut Vec<Weighed>) {
        let parting: Vec<(Sides, Ways)> = self
            .conditions
            .iter()
            .filter(|((yes, no), _)| (yes | no) & set == set && yes & set != 0 && no & set != 0)
            .map(|(sides, ways)| (*sides, ways.clone()))
            .collect();
        self.spent += (self.conditions.len() / A_STEP + 1) as u64;
        for ((yes, no), conditions) in parting {
            if self.spent >= self.most {
                return;
            }
            let then = self.ways(bank, goal, yes & set, depth - 1);
            if then.is_empty() {
                continue;
            }
            let els = self.ways(bank, goal, no & set, depth - 1);
            for (weight, c) in conditions {
                for a in then.iter().take(SIDES) {
                    for b in els.iter().take(SIDES) {
                        let plan = joined(c, a.plan.clone(), b.plan.clone(), self.constants);
                        found.push(Weighed { weight: 1 + weight + a.weight + b.weight, plan });
                    }
                }
            }
            if found.len() > 4 * OFFERED {
                lightest(found, OFFERED);
            }
        }
        for (weight, s, tags) in self.sums.clone() {
            let there: Vec<(u32, Set)> =
                tags.iter().map(|(tag, of)| (*tag, of & set)).filter(|(_, of)| *of != 0).collect();
            if there.len() < 2 {
                continue;
            }
            let arms: Option<Vec<(u32, Weighed)>> =
                there.into_iter().map(|(tag, of)| Some((tag, self.arm(bank, goal, s, of, depth - 1)?))).collect();
            if let Some(arms) = arms {
                let weight = 1 + weight + arms.iter().map(|(_, a)| a.weight).sum::<u16>();
                let arms = arms.into_iter().map(|(tag, a)| (tag, a.plan)).collect();
                found.push(Weighed { weight, plan: Plan::Match(s, arms) });
            }
        }
    }

    /// What is right for the examples of one variant. What the variant holds has a name there, so it weighs less.
    fn arm(&mut self, bank: &mut Bank<'_, '_, '_>, goal: usize, s: TermNo, set: Set, depth: u8) -> Option<Weighed> {
        let mut ways = self.ways(bank, goal, set, depth);
        for w in &mut ways {
            if let Plan::Term(t) = &w.plan {
                bank.walk(*t, &mut |x| w.weight -= u16::from(bank.field_of(x, s).is_some()));
            }
        }
        ways.into_iter().min_by_key(|w| w.weight)
    }
}

/// Where the known term stands in an operation of two, and which operation it is.
#[derive(Clone, Copy, Debug)]
struct Makes {
    op: u32,
    is_first: bool,
}

impl Makes {
    fn of(self, known: Plan, left: Plan) -> Plan {
        Plan::Make(self.op, if self.is_first { vec![known, left] } else { vec![left, known] })
    }
}

/// What the other term has to give, so that it and one that gives `row` make `wants`: for each operation that has an
/// answer in every example.
fn left_of(
    bank: &mut Bank<'_, '_, '_>,
    math: &BTreeMap<Math, u32>,
    wants: &[No],
    row: &[No],
    at: &[usize],
) -> Vec<(Vec<No>, Makes)> {
    let mut out = Vec::new();
    let each = |bank: &mut Bank<'_, '_, '_>, f: &mut dyn FnMut(&mut Bank<'_, '_, '_>, No, No, usize) -> No| {
        let mut left = Vec::with_capacity(wants.len());
        for ((want, has), e) in wants.iter().zip(row).zip(at) {
            let n = if *has == STOPS || *want == STOPS { STOPS } else { f(bank, *want, *has, *e) };
            if n == STOPS || bank.fails(n) {
                return None;
            }
            left.push(n);
        }
        Some(left)
    };
    let (plus, minus, times) = (math.get(&Math::Plus), math.get(&Math::Minus), math.get(&Math::Times));
    if let (Some(plus), Some(minus)) = (plus, minus) {
        // known + left, left - known, known - left
        let less = each(bank, &mut |bank, want, has, e| bank.gives(*minus, &[want, has], e));
        out.extend(less.map(|left| (left, Makes { op: *plus, is_first: true })));
        let more = each(bank, &mut |bank, want, has, e| bank.gives(*plus, &[want, has], e));
        out.extend(more.map(|left| (left, Makes { op: *minus, is_first: false })));
        let from = each(bank, &mut |bank, want, has, e| bank.gives(*minus, &[has, want], e));
        out.extend(from.map(|left| (left, Makes { op: *minus, is_first: true })));
    }
    if let Some(times) = times {
        let part = each(bank, &mut |bank, want, has, _| bank.divided(want, has));
        out.extend(part.map(|left| (left, Makes { op: *times, is_first: true })));
    }
    out
}

/// `if c then a else b`, without a side that is only `true` or `false`.
fn joined(c: TermNo, a: Plan, b: Plan, [yes, no]: [Option<TermNo>; 2]) -> Plan {
    let is = |plan: &Plan, t: Option<TermNo>| matches!((plan, t), (Plan::Term(x), Some(t)) if *x == t);
    if is(&b, no) {
        Plan::And(c, Box::new(a))
    } else if is(&a, yes) {
        Plan::Or(c, Box::new(b))
    } else {
        Plan::If(c, Box::new(a), Box::new(b))
    }
}

/// Where a text can be woven from the values it shows, the same text learnt by heart comes behind it.
fn by_heart_last(bank: &Bank<'_, '_, '_>, found: &mut [Weighed]) {
    let woven = found.iter().filter(|w| matches!(w.plan, Plan::Weave(_))).map(|w| w.weight).min();
    let Some(woven) = woven else { return };
    for w in found {
        if let Plan::Term(t) = w.plan
            && bank.term(t).special
            && !bank.term(t).reads
        {
            w.weight = w.weight.max(woven + 1);
        }
    }
}

fn lightest(found: &mut Vec<Weighed>, most: usize) {
    found.sort_by_key(|w| w.weight);
    let mut kept: Vec<Weighed> = Vec::new();
    for w in found.drain(..) {
        if kept.len() < most && kept.iter().all(|k| k.plan != w.plan) {
            kept.push(w);
        }
    }
    *found = kept;
}
