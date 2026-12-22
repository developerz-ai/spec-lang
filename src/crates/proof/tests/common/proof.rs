//! Writes certificates. The caller gives the steps that need an idea (which
//! instance, which rule about a sum); [`Proof::finish`] does the rest by
//! trying what applies. Nothing here is trusted: the kernel refuses what is wrong.

use super::{PLENTY, Terms};
use spec_lang_proof::{Bank, Branch, Cert, Closing, Closure, FactId, Op, Problem, Rule, Step, TermId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Proof {
    pub branch: Branch,
    /// Each with the number of branches it opens.
    steps: Vec<(Step, usize)>,
    /// How many terms there were at the start: the certificate lists those after them.
    known: usize,
    /// How many facts there were at the start.
    first: usize,
    fresh: u32,
}

impl Terms for Proof {
    fn bank(&mut self) -> &mut Bank {
        &mut self.branch.bank
    }
}

impl Proof {
    pub fn of(problem: &Problem) -> Proof {
        let branch = Branch::new(problem, PLENTY).unwrap();
        Proof { known: branch.bank.size(), first: branch.facts().len(), branch, steps: Vec::new(), fresh: 1000 }
    }

    /// The certificate of a proof whose branches are all closed, without the facts no later step names.
    pub fn cert(self) -> Cert {
        let first = self.first;
        let named = names(&self.steps, first);
        let mut needed: BTreeSet<usize> = named
            .iter()
            .zip(&self.steps)
            .filter(|(_, (step, _))| !adds(step))
            .flat_map(|(ids, _)| ids.clone())
            .collect();
        // A step's fact has the number `first + step`, and a step names earlier facts only.
        for (n, (step, _)) in self.steps.iter().enumerate().rev() {
            if adds(step) && needed.contains(&(first + n)) {
                needed.extend(&named[n]);
            }
        }
        let kept: Vec<usize> =
            (0..self.steps.len()).filter(|&n| !adds(&self.steps[n].0) || needed.contains(&(first + n))).collect();
        let mut steps: Vec<(Step, usize)> = kept.iter().map(|&n| self.steps[n].clone()).collect();
        // Give the kept steps the positions their facts have now.
        let mut facts: Vec<usize> = (0..first).collect();
        let mut open = Vec::new();
        for (&n, (step, branches)) in kept.iter().zip(&mut steps) {
            for (id, fact) in fact_ids(step).into_iter().zip(&named[n]) {
                *id = FactId(facts.iter().position(|f| f == fact).unwrap() as u32);
            }
            advance(&mut facts, &mut open, step, *branches, first + n);
        }
        let mut steps: Vec<Step> = steps.into_iter().map(|(step, _)| step).collect();
        // And only the terms the steps name, with those they are made of, numbered without the gaps.
        let made = self.branch.bank.terms_from(self.known);
        let mut named: BTreeSet<TermId> = steps.iter_mut().flat_map(term_ids).map(|t| *t).collect();
        let mut terms = Vec::new();
        for (n, term) in made.iter().enumerate().rev() {
            if named.contains(&TermId((self.known + n) as u32)) {
                named.extend(&term.args);
                terms.push(term.clone());
            }
        }
        terms.reverse();
        named.retain(|t| t.0 as usize >= self.known);
        let number: BTreeMap<TermId, usize> = named.into_iter().zip(self.known..).collect();
        let renumber = |t: &mut TermId| *t = number.get(t).map_or(*t, |&n| TermId(n as u32));
        terms.iter_mut().flat_map(|term| &mut term.args).for_each(renumber);
        steps.iter_mut().flat_map(term_ids).for_each(renumber);
        Cert { terms, steps }
    }

    /// The number of a variable no step has made up.
    pub fn fresh(&mut self) -> u32 {
        self.fresh += 1;
        self.fresh
    }

    pub fn apply(&mut self, rule: Rule) -> FactId {
        self.attempt(rule.clone()).unwrap_or_else(|| panic!("{rule:?} does not apply\n{}", self.show()))
    }

    fn attempt(&mut self, rule: Rule) -> Option<FactId> {
        let id = self.branch.apply(&rule).ok()?;
        self.steps.push((Step::Rule(rule), 0));
        Some(id)
    }

    pub fn instance(&mut self, forall: FactId, at: TermId) -> FactId {
        self.apply(Rule::Instance { forall, at })
    }

    /// The facts of a `Has`, `Get` or `Agg` term by the operation that made its collection.
    pub fn read(&mut self, of: TermId) -> FactId {
        self.apply(Rule::Read { of })
    }

    /// The fact at a position from the end: 1 is the last.
    pub fn last(&self, back: u32) -> FactId {
        FactId(self.branch.facts().len() as u32 - back)
    }

    pub fn term(&self, fact: FactId) -> TermId {
        self.branch.facts()[fact.0 as usize]
    }

    /// Adds the body of an `Exists` fact, and gives the variable made up for it.
    pub fn witness(&mut self, exists: FactId) -> (FactId, TermId) {
        let Op::Exists(sort) = self.branch.bank.term(self.term(exists)).unwrap().op else { panic!("no `Exists`") };
        let fresh = self.fresh();
        let fact = self.apply(Rule::Witness { exists, fresh });
        (fact, self.var(fresh, sort))
    }

    /// One branch per case; `each` must close the branch it is given.
    pub fn split(&mut self, or: FactId, mut each: impl FnMut(&mut Proof, FactId)) {
        let cases = self.branch.split(or).unwrap();
        self.branches(Step::Split(or), cases, &mut each);
    }

    pub fn cut(&mut self, on: TermId, mut each: impl FnMut(&mut Proof, FactId)) {
        let cases = self.branch.cut(on).unwrap();
        self.branches(Step::Cut(on), cases, &mut each);
    }

    /// `cases` is the `Or` whose parts the step assumes.
    fn branches(&mut self, step: Step, cases: TermId, each: &mut dyn FnMut(&mut Proof, FactId)) {
        let cases = self.branch.bank.term(cases).unwrap().args.clone();
        self.steps.push((step, cases.len()));
        let mark = self.branch.mark();
        for case in cases {
            let fact = self.branch.assume(case).unwrap();
            each(self, fact);
            self.branch.back_to(mark);
        }
    }

    /// After a cut on an `Exists`: some value, with what `forall` says of it, or none, so not `at` either.
    pub fn member_or_none(&mut self, case: FactId, exists: TermId, forall: FactId, at: TermId) {
        if self.term(case) == exists {
            let (_, some) = self.witness(case);
            self.instance(forall, some);
        } else {
            let none = self.apply(Rule::Negate { not: case });
            self.instance(none, at);
        }
    }

    /// The made-up member at which `SumLe` says one side weighs more, if that is the case this fact is.
    pub fn weighed_at(&self, case: FactId) -> Option<TermId> {
        let bank = &self.branch.bank;
        let [less, more] = bank.term(self.term(case)).unwrap().args[..] else { return None };
        let weighs = |t: TermId| {
            (bank.term(t).unwrap().op == Op::Ite).then(|| bank.term(bank.term(t).unwrap().args[0]).unwrap().args[1])
        };
        weighs(more).or_else(|| weighs(less))
    }

    pub fn show(&self) -> String {
        let facts = self.branch.facts().iter().enumerate();
        facts.map(|(n, &f)| format!("{n:3}  {}\n", print(&self.branch.bank, f))).collect()
    }

    /// Closes the branch, or panics with its facts.
    pub fn finish(&mut self) {
        if let Err(stuck) = self.search(BTreeSet::new(), &mut 400) {
            panic!("stuck at\n{stuck}");
        }
    }

    /// Closes the branch by taking facts apart, equality, sums of facts and
    /// case splits, in that order. After an error the steps are of no use.
    pub fn search(&mut self, mut opened: BTreeSet<FactId>, fuel: &mut u32) -> Result<(), String> {
        loop {
            *fuel = fuel.checked_sub(1).ok_or_else(|| self.show())?;
            if self.close_by_equality() {
                return Ok(());
            }
            if self.open_facts(&mut opened) {
                continue;
            }
            if self.settle_relations() {
                continue;
            }
            if self.close_by_sums() {
                return Ok(());
            }
            let mut stuck = Ok(());
            let mut each = |p: &mut Proof, _| {
                if stuck.is_ok() {
                    stuck = p.search(opened.clone(), fuel);
                }
            };
            if let Some(or) = self.undecided_or() {
                self.split(or, &mut each);
            } else if let Some(on) = self.undecided_condition() {
                self.cut(on, &mut each);
            } else {
                return Err(self.show());
            }
            return stuck;
        }
    }

    fn all(&self) -> Vec<FactId> {
        (0..self.branch.facts().len() as u32).map(FactId).collect()
    }

    fn close(&mut self, why: Closing) -> bool {
        let closed = self.branch.close(&why).is_ok();
        if closed {
            self.steps.push((Step::Close(why), 0));
        }
        closed
    }

    /// By congruence, on as few facts as it takes.
    fn close_by_equality(&mut self) -> bool {
        let closes = self.classes().conflict();
        if closes {
            let uses = self.fewest(|branch, uses| branch.classes(uses, &[]).unwrap().conflict());
            self.close(Closing::Congruence(uses));
        }
        closes
    }

    /// Facts that are enough, and are not when a stretch of them is left out: long stretches first.
    fn fewest(&mut self, enough: impl Fn(&mut Branch, &[FactId]) -> bool) -> Vec<FactId> {
        let mut uses = self.all();
        let mut size = uses.len().div_ceil(2);
        loop {
            let mut at = 0;
            while at < uses.len() {
                let end = uses.len().min(at + size);
                let fewer = [&uses[..at], &uses[end..]].concat();
                if enough(&mut self.branch, &fewer) {
                    uses = fewer;
                } else {
                    at = end;
                }
            }
            if size == 1 {
                return uses;
            }
            size = size.div_ceil(2);
        }
    }

    /// What all facts make equal.
    fn classes(&mut self) -> Closure<'_> {
        let uses = self.all();
        self.branch.classes(&uses, &[]).unwrap()
    }

    /// Adds what all facts make true by equality.
    fn settle(&mut self, all: Vec<TermId>) -> bool {
        let known: BTreeSet<TermId> = self.branch.facts().iter().copied().collect();
        let unknown: BTreeSet<TermId> = all.into_iter().filter(|t| !known.contains(t)).collect();
        for &gives in &unknown {
            let uses = self.fewest(|branch, uses| branch.classes(uses, &[gives]).unwrap().same(gives, Bank::TRUE));
            self.apply(Rule::Congruence { uses, gives });
        }
        !unknown.is_empty()
    }

    /// Takes apart the `And`s and `Not`s not in `opened`.
    fn open_facts(&mut self, opened: &mut BTreeSet<FactId>) -> bool {
        let before = self.branch.facts().len();
        for fact in self.all() {
            if !opened.insert(fact) {
                continue;
            }
            let term = self.branch.bank.term(self.term(fact)).unwrap().clone();
            match term.op {
                Op::And => {
                    for at in 0..term.args.len() as u32 {
                        self.apply(Rule::Conjunct { and: fact, at });
                    }
                }
                Op::Not => _ = self.attempt(Rule::Negate { not: fact }),
                Op::Is(_) => _ = self.apply(Rule::Shape { is: fact }),
                _ => {}
            }
        }
        self.branch.facts().len() > before
    }

    /// Adds each integer relation, and each `Is`, that stands inside a fact and that equality has settled.
    fn settle_relations(&mut self) -> bool {
        let mut known = Vec::new();
        let mut false_ones = Vec::new();
        let terms = subterms(&self.branch.bank, self.branch.facts());
        let mut classes = self.classes();
        let bank = classes.bank();
        for t in terms {
            let term = bank.term(t).unwrap();
            let order = term.op == Op::Le || term.op == Op::Eq && bank.sort_of(term.args[0]).unwrap() == Bank::INT;
            if (order || matches!(term.op, Op::Is(_))) && classes.same(t, Bank::TRUE) {
                known.push(t);
            } else if order && classes.same(t, Bank::FALSE) {
                false_ones.push(t);
            }
        }
        known.extend(false_ones.into_iter().map(|t| self.not(t)));
        self.settle(known)
    }

    /// An `Or` fact of which equality has not settled a part to be true.
    fn undecided_or(&mut self) -> Option<FactId> {
        let facts = self.branch.facts().to_vec();
        let mut classes = self.classes();
        let mut undecided = |&f: &TermId| {
            let term = classes.bank().term(f).unwrap();
            term.op == Op::Or && !term.args.iter().any(|&part| classes.same(part, Bank::TRUE))
        };
        facts.iter().position(&mut undecided).map(|n| FactId(n as u32))
    }

    /// A condition of an `Ite`, or a side of an equality of truths, that equality has not settled.
    fn undecided_condition(&mut self) -> Option<TermId> {
        let terms = subterms(&self.branch.bank, self.branch.facts());
        let mut classes = self.classes();
        let bank = classes.bank();
        let conditions = terms.into_iter().flat_map(|t| {
            let term = bank.term(t).unwrap();
            match term.op {
                Op::Ite => vec![term.args[0]],
                Op::Eq if bank.sort_of(term.args[0]).unwrap() == Bank::BOOL => term.args.clone(),
                _ => Vec::new(),
            }
        });
        conditions.into_iter().find(|&c| !classes.same(c, Bank::TRUE) && !classes.same(c, Bank::FALSE))
    }

    /// By a sum of the integer facts, after equality has said which integer terms are the same.
    fn close_by_sums(&mut self) -> bool {
        loop {
            let rows = self.rows();
            if let Some(uses) = contradiction(rows.clone()) {
                return self.close(Closing::Arith(uses));
            }
            let atoms: BTreeSet<TermId> = rows.iter().flat_map(|row| row.atoms.keys().copied()).collect();
            let mut pairs = Vec::new();
            for &a in &atoms {
                pairs.extend(atoms.range(..a).map(|&b| (a, b)));
                pairs.extend(self.worth(a).into_iter().map(|b| (a, b)));
            }
            let mut classes = self.classes();
            pairs.retain(|&(a, b)| classes.same(a, b));
            let mut found = Vec::new();
            for (a, b) in pairs {
                if !self.linked(a, b) {
                    found.push(self.eq(a, b));
                }
            }
            if !self.settle(found) {
                return false;
            }
        }
    }

    /// Whether `Eq` facts lead from one term to the other already.
    fn linked(&self, a: TermId, b: TermId) -> bool {
        let equal: Vec<&[TermId]> = self
            .branch
            .facts()
            .iter()
            .map(|&f| self.branch.bank.term(f).unwrap())
            .filter(|t| t.op == Op::Eq)
            .map(|t| t.args.as_slice())
            .collect();
        let mut reached = BTreeSet::from([a]);
        loop {
            let before = reached.len();
            for pair in &equal {
                if pair.iter().any(|t| reached.contains(t)) {
                    reached.extend(pair.iter().copied());
                }
            }
            if reached.len() == before {
                return reached.contains(&b);
            }
        }
    }

    /// Terms this one may be equal to by its operator: the sides of an `Ite`, the fields built for a `Sel`.
    fn worth(&self, t: TermId) -> Vec<TermId> {
        let bank = &self.branch.bank;
        let term = bank.term(t).unwrap();
        match term.op {
            Op::Ite => term.args[1..].to_vec(),
            Op::Sel(con, n) => {
                let built = subterms(bank, self.branch.facts()).into_iter().map(|t| bank.term(t).unwrap());
                built.filter(|t| t.op == Op::Con(con)).map(|t| t.args[n as usize]).collect()
            }
            _ => Vec::new(),
        }
    }

    fn rows(&self) -> Vec<Row> {
        let bank = &self.branch.bank;
        let mut rows = Vec::new();
        for (n, &fact) in self.branch.facts().iter().enumerate() {
            let term = bank.term(fact).unwrap();
            let signs: &[i128] = match term.op {
                Op::Le => &[1],
                Op::Eq if bank.sort_of(term.args[0]).unwrap() == Bank::INT => &[1, -1],
                _ => continue,
            };
            for &by in signs {
                let mut row =
                    Row { atoms: BTreeMap::new(), constant: 0, uses: BTreeMap::from([(FactId(n as u32), by)]) };
                row.add(bank, term.args[0], by);
                row.add(bank, term.args[1], -by);
                rows.push(row);
            }
        }
        rows
    }
}

fn adds(step: &Step) -> bool {
    matches!(step, Step::Rule(_))
}

/// The facts each step names, each by one number that is its own: the root's
/// by position, a rule's `first + step`, a case `first + step` of its split, by turns.
fn names(steps: &[(Step, usize)], first: usize) -> Vec<Vec<usize>> {
    let mut facts: Vec<usize> = (0..first).collect();
    let mut open = Vec::new();
    let mut all = Vec::new();
    for (n, (step, branches)) in steps.iter().enumerate() {
        all.push(fact_ids(&mut step.clone()).into_iter().map(|id| facts[id.0 as usize]).collect());
        advance(&mut facts, &mut open, step, *branches, first + n);
    }
    all
}

/// The facts after a step, as the checker keeps them.
fn advance(facts: &mut Vec<usize>, open: &mut Vec<(usize, usize)>, step: &Step, branches: usize, number: usize) {
    if adds(step) {
        return facts.push(number);
    }
    open.extend(vec![(facts.len(), number); branches]);
    if let Some((length, case)) = open.pop() {
        facts.truncate(length);
        facts.push(case);
    }
}

/// Every place in a step that names a term.
pub fn term_ids(step: &mut Step) -> Vec<&mut TermId> {
    match step {
        Step::Cut(t) => vec![t],
        Step::Rule(rule) => match rule {
            Rule::Congruence { gives: t, .. }
            | Rule::Linear { gives: t, .. }
            | Rule::Instance { at: t, .. }
            | Rule::Exhaust { of: t }
            | Rule::Modulo { of: t, .. }
            | Rule::Read { of: t } => vec![t],
            Rule::Differ { left, right, .. } | Rule::SumLe { left, right, .. } => vec![left, right],
            Rule::SumMember { sum, member, .. } => vec![sum, member],
            Rule::Conjunct { .. } | Rule::Negate { .. } | Rule::Witness { .. } | Rule::Shape { .. } => Vec::new(),
        },
        Step::Split(_) | Step::Close(_) => Vec::new(),
    }
}

/// Every place in a step that names a fact.
pub fn fact_ids(step: &mut Step) -> Vec<&mut FactId> {
    match step {
        Step::Cut(_) => Vec::new(),
        Step::Split(id) => vec![id],
        Step::Close(Closing::Congruence(ids)) => ids.iter_mut().collect(),
        Step::Close(Closing::Arith(uses)) => uses.iter_mut().map(|(id, _)| id).collect(),
        Step::Rule(rule) => match rule {
            Rule::Conjunct { and: id, .. }
            | Rule::Negate { not: id }
            | Rule::Instance { forall: id, .. }
            | Rule::Witness { exists: id, .. }
            | Rule::Shape { is: id } => vec![id],
            Rule::Congruence { uses, .. } => uses.iter_mut().collect(),
            Rule::Linear { uses, .. } => uses.iter_mut().map(|(id, _)| id).collect(),
            Rule::Exhaust { .. }
            | Rule::Modulo { .. }
            | Rule::Read { .. }
            | Rule::Differ { .. }
            | Rule::SumLe { .. }
            | Rule::SumMember { .. } => Vec::new(),
        },
    }
}

/// `atoms + constant <= 0`, as the sum of facts with these factors.
#[derive(Clone)]
struct Row {
    atoms: BTreeMap<TermId, i128>,
    constant: i128,
    uses: BTreeMap<FactId, i128>,
}

impl Row {
    fn add(&mut self, bank: &Bank, t: TermId, by: i128) {
        let term = bank.term(t).unwrap();
        match term.op {
            Op::Int(n) => self.constant += n * by,
            Op::Add => term.args.iter().for_each(|&a| self.add(bank, a, by)),
            Op::Scale(n) => self.add(bank, term.args[0], n * by),
            _ => bump(&mut self.atoms, t, by),
        }
    }
}

fn bump<K: Ord>(into: &mut BTreeMap<K, i128>, key: K, by: i128) {
    let sum = into.remove(&key).unwrap_or(0) + by;
    if sum != 0 {
        into.insert(key, sum);
    }
}

/// Factors under which the rows add up to a positive constant, by Fourier and Motzkin's elimination.
fn contradiction(mut rows: Vec<Row>) -> Option<Vec<(FactId, i128)>> {
    loop {
        if let Some(row) = rows.iter().find(|row| row.atoms.is_empty() && row.constant > 0) {
            return Some(row.uses.iter().map(|(&id, &by)| (id, by)).collect());
        }
        let atoms: BTreeSet<TermId> = rows.iter().flat_map(|row| row.atoms.keys().copied()).collect();
        let count =
            |a: &TermId, sign: i128| rows.iter().filter(|r| r.atoms.get(a).is_some_and(|c| c * sign > 0)).count();
        let next = atoms.into_iter().min_by_key(|a| count(a, 1) * count(a, -1))?;
        let (with, mut rest): (Vec<Row>, Vec<Row>) = rows.into_iter().partition(|row| row.atoms.contains_key(&next));
        let (above, below): (Vec<Row>, Vec<Row>) = with.into_iter().partition(|row| row.atoms[&next] > 0);
        for a in &above {
            for b in &below {
                let (p, q) = (-b.atoms[&next], a.atoms[&next]);
                let mut sum =
                    Row { atoms: BTreeMap::new(), constant: a.constant * p + b.constant * q, uses: BTreeMap::new() };
                for (row, by) in [(a, p), (b, q)] {
                    row.atoms.iter().for_each(|(&t, &c)| bump(&mut sum.atoms, t, c * by));
                    row.uses.iter().for_each(|(&f, &c)| bump(&mut sum.uses, f, c * by));
                }
                rest.push(sum);
            }
        }
        if rest.len() > 2000 {
            return None;
        }
        rows = rest;
    }
}

/// The closed subterms, without entering a binder.
pub fn subterms(bank: &Bank, of: &[TermId]) -> BTreeSet<TermId> {
    let mut seen = BTreeSet::new();
    let mut work = of.to_vec();
    while let Some(t) = work.pop() {
        if seen.insert(t) {
            let term = bank.term(t).unwrap();
            match term.op {
                Op::Forall(_) | Op::Exists(_) => {}
                Op::Agg => work.push(term.args[0]),
                _ => work.extend(&term.args),
            }
        }
    }
    seen
}

/// A term as text, for a failing test.
pub fn print(bank: &Bank, t: TermId) -> String {
    let term = bank.term(t).unwrap();
    let head = match &term.op {
        Op::Int(n) => return n.to_string(),
        Op::Var(n, _) => return format!("x{n}"),
        Op::Bound(n, _) => return format!("^{n}"),
        Op::Lit(n, _) => return format!("'{n}"),
        op => format!("{op:?}").replace("ConId", "").replace("SortId", ""),
    };
    let args: Vec<String> = term.args.iter().map(|&a| print(bank, a)).collect();
    if args.is_empty() { head } else { format!("{head}[{}]", args.join(", ")) }
}
