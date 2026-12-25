//! One branch of the tableau: what is known in it, and what is done with that, in a fixed order.

use super::arith::{Answer, From, Row, Sums};
use super::graph::{Graph, Name};
use super::write::{Closed, End, facts, write};
use super::{Case as Values, Part, Stop, Why};
use spec_lang_proof::{
    Bank, Branch, Budget, Cert, Closing, FactId, Fault, Op, Problem, Rule, Sort, SortId, Term, TermId,
};
use std::collections::{BTreeMap, BTreeSet};

/// How many made-up members may lead from one to the next.
const CHAIN: u32 = 3;
/// How many cases may stand inside each other.
const DEEP: u32 = 60;
/// How many members may be taken out of a collection, one after the other, to see whether others are left.
const TAKEN: u32 = 2;
/// How many values may stand in each other, of those that a case says something of.
const NESTED: u32 = 5;

pub(super) fn search(problem: &Problem, steps: u32, looks: &mut u64) -> Result<Cert, Stop> {
    // The kernel's branch stops by the looks too.
    let why = |f: Fault| if f == Fault::Budget { Why::Looks } else { f.into() };
    run(problem, steps, looks).unwrap_or_else(|f| Err(why(f).into()))
}

fn run(problem: &Problem, steps: u32, looks: &mut u64) -> Result<Result<Cert, Stop>, Fault> {
    let branch = Branch::new(problem, Budget { cells: u64::MAX, visits: *looks })?;
    let known = branch.bank.size();
    let first = u32::try_from(branch.facts().len()).map_err(|_| Fault::TooMany)?;
    let vars = branch.facts().iter().map(|&f| branch.bank.vars(f)).collect::<Result<Vec<_>, _>>()?;
    let fresh = u32::try_from(vars.into_iter().max().unwrap_or(0)).map_err(|_| Fault::TooMany)?;
    let mut state = State {
        graph: Graph::new(&branch.bank)?,
        names: Vec::new(),
        by_term: BTreeMap::new(),
        opened: BTreeSet::new(),
        read: BTreeSet::new(),
        foralls: Vec::new(),
        tried: BTreeSet::new(),
        weighed: BTreeSet::new(),
    };
    let facts = branch.facts().to_vec();
    let mut s =
        Search { branch, next: first, fresh, steps, looks, born: BTreeMap::new(), deep: 0, case: Values::new() };
    for (n, &f) in (0..first).zip(&facts) {
        s.learn(&mut state, f, n)?;
    }
    Ok(match s.close(state)? {
        Ok(proof) => Ok(write(proof, first, &s.branch.bank.terms_from(known), known)),
        Err(why) => Err(Stop { why, case: s.case }),
    })
}

struct Search<'a> {
    /// The kernel's own branch: a fact is what the kernel says the rule gives.
    branch: Branch,
    next: Name,
    fresh: u32,
    steps: u32,
    /// Terms that may still be looked at.
    looks: &'a mut u64,
    /// How many made-up members led to a made-up one, by its number.
    born: BTreeMap<u32, u32>,
    deep: u32,
    /// What the branch says that nothing was left to do in.
    case: Values,
}

/// A branch that nothing is left to do in, for whoever reads the values out of it.
struct Reads<'a> {
    st: &'a State,
    numbers: &'a BTreeMap<u32, i128>,
    /// The terms that read a part of a value, by its class.
    reads: BTreeMap<u32, Vec<TermId>>,
}

/// What is known in a branch.
#[derive(Clone)]
struct State {
    graph: Graph,
    /// The facts, in the kernel's order.
    names: Vec<Name>,
    by_term: BTreeMap<TermId, Name>,
    /// Terms that were looked into, by what they are true or false as.
    opened: BTreeSet<TermId>,
    /// Reads of a collection by the operation that made it, and other facts that need none.
    read: BTreeSet<TermId>,
    foralls: Vec<TermId>,
    /// Each `Forall` with the terms it was asked about.
    tried: BTreeSet<(TermId, TermId)>,
    /// Each sum with those it was compared with, and with the members that were taken out of it.
    weighed: BTreeSet<(TermId, TermId)>,
}

type Steps = Vec<(Rule, Name)>;
type Step<T> = Result<T, Fault>;

impl Search<'_> {
    fn bank(&self) -> &Bank {
        &self.branch.bank
    }

    /// Every term of these facts is looked at, by the kernel.
    fn look_under(&mut self, st: &State, uses: &[FactId], gives: TermId) -> Step<()> {
        let mut seen = BTreeSet::new();
        let mut work = vec![gives];
        for f in uses {
            work.push(self.fact(st, f.0)?);
        }
        while let Some(t) = work.pop() {
            if seen.insert(t) {
                work.extend(&self.bank().term(t)?.args);
            }
        }
        self.look(seen.len());
        Ok(())
    }

    /// So many terms are looked at.
    fn look(&mut self, n: usize) {
        *self.looks = self.looks.saturating_sub(n as u64);
    }

    fn term(&self, t: TermId) -> Step<Term> {
        self.branch.bank.term(t).cloned()
    }

    /// Takes a fact that the kernel's branch has as its last.
    fn learn(&mut self, st: &mut State, fact: TermId, name: Name) -> Step<()> {
        st.names.push(name);
        st.by_term.entry(fact).or_insert(name);
        st.graph.assume(&self.branch.bank, fact, name)
    }

    /// Adds what a rule gives. The rule names facts by their names.
    fn apply(&mut self, st: &mut State, steps: &mut Steps, rule: Rule) -> Step<Name> {
        self.steps = self.steps.saturating_sub(1);
        if let Rule::Congruence { uses, gives } = &rule {
            self.look_under(st, uses, *gives)?;
        }
        let mut placed = rule.clone();
        for f in facts(&mut placed) {
            let place = st.names.binary_search(&f.0).map_err(|_| Fault::NoFact(*f))?;
            f.0 = u32::try_from(place).map_err(|_| Fault::TooMany)?;
        }
        self.branch.apply(&placed)?;
        let fact = *self.branch.facts().last().ok_or(Fault::NoFact(FactId(0)))?;
        let name = self.next;
        self.next += 1;
        steps.push((rule, name));
        self.learn(st, fact, name)?;
        Ok(name)
    }

    fn fact(&self, st: &State, name: Name) -> Step<TermId> {
        let place = st.names.binary_search(&name).map_err(|_| Fault::NoFact(FactId(name)))?;
        self.branch.facts().get(place).copied().ok_or(Fault::NoFact(FactId(name)))
    }

    /// The name of the fact that `t` is true, which equality has settled.
    fn known(&mut self, st: &mut State, steps: &mut Steps, t: TermId) -> Step<Name> {
        if let Some(&name) = st.by_term.get(&t) {
            return Ok(name);
        }
        st.graph.add(&self.branch.bank, t)?;
        let uses: Vec<FactId> = st.graph.why(t, Bank::TRUE).into_iter().map(FactId).collect();
        match self.apply(st, steps, Rule::Congruence { uses, gives: t }) {
            Err(Fault::DoesNotFollow) => {
                // The kernel works over the terms of the facts it is given, so all of them are never too few.
                let uses = st.names.iter().copied().map(FactId).collect();
                self.apply(st, steps, Rule::Congruence { uses, gives: t })
            }
            r => r,
        }
    }

    fn fresh(&mut self, from: u32) -> u32 {
        self.fresh += 1;
        self.born.insert(self.fresh, from + 1);
        self.fresh
    }

    /// The longest chain of made-up members a term speaks of.
    fn chain(&self, t: TermId) -> Step<u32> {
        let mut most = 0;
        let mut seen = BTreeSet::new();
        let mut work = vec![t];
        while let Some(t) = work.pop() {
            if self.bank().vars(t)? == 0 || !seen.insert(t) {
                continue;
            }
            let term = self.bank().term(t)?;
            if let Op::Var(n, _) = term.op {
                most = most.max(self.born.get(&n).copied().unwrap_or(0));
            }
            work.extend(&term.args);
        }
        Ok(most)
    }

    // ---- the branch

    /// Closes the branch, or says why not.
    fn close(&mut self, mut st: State) -> Step<Result<Closed, Why>> {
        let mut steps: Steps = Vec::new();
        loop {
            if self.steps == 0 {
                return Ok(Err(Why::Steps));
            }
            // Each round goes over all of them, and a split copies them.
            self.look(st.graph.terms().len());
            if *self.looks == 0 {
                return Ok(Err(Why::Looks));
            }
            self.steps -= 1;
            if st.graph.conflict() {
                let uses = st.graph.why_conflict().into_iter().map(FactId).collect();
                return Ok(Ok(Closed::new(steps, End::Close(Closing::Congruence(uses)))));
            }
            let before = st.names.len();
            self.open(&mut st, &mut steps)?;
            if st.graph.conflict() || st.names.len() > before {
                continue;
            }
            let sums = self.sums(&mut st, &mut steps)?;
            let between = match sums {
                Known::Never(why) => return Ok(Ok(Closed::new(steps, End::Close(why)))),
                Known::Numbers(numbers) => Ok(numbers),
                Known::Between(t, n) => Err((t, n)),
                Known::TooFar => Ok(BTreeMap::new()),
            };
            if st.names.len() > before {
                continue;
            }
            self.instances(&mut st, &mut steps)?;
            if st.names.len() > before {
                continue;
            }
            let Some(case) = self.cases(&mut st, &mut steps, &between)? else {
                self.case = self.said(&st, &between)?;
                return Ok(Err(Why::Stuck));
            };
            if st.names.len() > before {
                continue;
            }
            return self.split(st, steps, case);
        }
    }

    fn split(&mut self, st: State, mut steps: Steps, case: Case) -> Step<Result<Closed, Why>> {
        self.deep += 1;
        if self.deep > DEEP {
            self.deep -= 1;
            return Ok(Err(Why::Steps));
        }
        let parts = match case {
            Case::Or(name) => self.term(self.fact(&st, name)?)?.args,
            Case::Cut(on) => vec![on, self.branch.bank.not(on)?],
        };
        let mark = self.branch.mark();
        let mut kids: Vec<(Name, Closed)> = Vec::new();
        for part in parts {
            let mut inner = st.clone();
            self.branch.assume(part)?;
            let name = self.next;
            self.next += 1;
            self.learn(&mut inner, part, name)?;
            let kid = self.close(inner)?;
            self.branch.back_to(mark);
            match kid {
                Err(why) => {
                    self.deep -= 1;
                    return Ok(Err(why));
                }
                // The case does not matter: this closes the branch it was split from.
                Ok(kid) if !kid.needs.contains(&name) => {
                    self.deep -= 1;
                    steps.extend(kid.steps);
                    return Ok(Ok(Closed::new(steps, kid.end)));
                }
                Ok(kid) => kids.push((name, kid)),
            }
        }
        self.deep -= 1;
        let end = match case {
            Case::Or(name) => End::Split(name, kids),
            Case::Cut(on) => End::Cut(on, kids),
        };
        Ok(Ok(Closed::new(steps, end)))
    }

    // ---- what a statement says of its parts

    fn open(&mut self, st: &mut State, steps: &mut Steps) -> Step<()> {
        let mut at = 0;
        while at < st.graph.terms().len() {
            let t = st.graph.terms()[at];
            at += 1;
            if st.graph.conflict() || self.steps == 0 {
                return Ok(());
            }
            let term = self.term(t)?;
            match term.op {
                Op::Forall(_) | Op::Exists(_) => {
                    let Some(truth) = st.graph.truth(t) else { continue };
                    if !st.opened.insert(t) {
                        continue;
                    }
                    if truth {
                        self.quantified(st, steps, t)?;
                    } else {
                        let not = self.branch.bank.not(t)?;
                        let not = self.known(st, steps, not)?;
                        let turned = self.apply(st, steps, Rule::Negate { not: FactId(not) })?;
                        let turned = self.fact(st, turned)?;
                        st.opened.insert(turned);
                        self.quantified(st, steps, turned)?;
                    }
                }
                Op::Is(_) => {
                    let of = term.args[0];
                    let Some(truth) = st.graph.truth(t).filter(|_| st.graph.built(of).is_none()) else { continue };
                    if truth && st.opened.insert(t) {
                        // A value that was built so is that constructor on its own fields.
                        let is = self.known(st, steps, t)?;
                        self.apply(st, steps, Rule::Shape { is: FactId(is) })?;
                    } else if !truth && !st.read.contains(&of) && self.is_nearly_none(st, of)? {
                        st.read.insert(of);
                        self.apply(st, steps, Rule::Exhaust { of })?;
                    }
                }
                Op::Mod(_) => {
                    if st.opened.insert(t) {
                        let fresh = self.fresh(self.chain(t)?);
                        self.apply(st, steps, Rule::Modulo { of: t, fresh })?;
                    }
                }
                Op::Eq => {
                    if st.graph.truth(t) != Some(false) {
                        continue;
                    }
                    let [left, right] = term.args[..] else { continue };
                    let sort = self.bank().sort_of(left)?;
                    if matches!(self.bank().sort_at(sort)?, Sort::Map(..)) && st.opened.insert(t) {
                        let fresh = self.fresh(self.chain(t)?);
                        self.apply(st, steps, Rule::Differ { left, right, fresh })?;
                    }
                }
                Op::Has | Op::Get | Op::Agg => {
                    for made in st.graph.equals(term.args[0]) {
                        let op = &self.bank().term(made)?.op;
                        let read = match term.op {
                            Op::Has | Op::Agg => {
                                matches!(op, Op::Empty(_) | Op::Store | Op::Remove | Op::Push | Op::Concat)
                            }
                            _ => matches!(op, Op::Store | Op::Remove),
                        };
                        if !read {
                            continue;
                        }
                        let of = self.branch.bank.add(term.op.clone(), &[made, term.args[1]])?;
                        if st.read.insert(of) {
                            self.apply(st, steps, Rule::Read { of })?;
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Whether at most one constructor is left that a value may be built with.
    fn is_nearly_none(&mut self, st: &mut State, of: TermId) -> Step<bool> {
        let cons = self.bank().cons_of(self.bank().sort_of(of)?)?.to_vec();
        let mut left = cons.len();
        for con in cons {
            let is = self.branch.bank.add(Op::Is(con), &[of])?;
            st.graph.add(&self.branch.bank, is)?;
            left -= usize::from(st.graph.truth(is) == Some(false));
        }
        Ok(left <= 1)
    }

    /// A true `Forall` is kept for its instances, a true `Exists` has a member.
    fn quantified(&mut self, st: &mut State, steps: &mut Steps, t: TermId) -> Step<()> {
        if matches!(self.term(t)?.op, Op::Forall(_)) {
            st.foralls.push(t);
            return Ok(());
        }
        let from = self.chain(t)?;
        if from >= CHAIN {
            return Ok(());
        }
        let exists = self.known(st, steps, t)?;
        let fresh = self.fresh(from);
        self.apply(st, steps, Rule::Witness { exists: FactId(exists), fresh })?;
        Ok(())
    }

    // ---- integers

    /// Every integer fact, over one name for each class of equal terms.
    fn sums(&mut self, st: &mut State, steps: &mut Steps) -> Step<Known> {
        // The terms whose sums say something, each with the one its class is called by.
        let mut said: Vec<Said> = Vec::new();
        let mut called: BTreeMap<u32, TermId> = BTreeMap::new();
        for &t in st.graph.terms() {
            let term = self.bank().term(t)?;
            match term.op {
                Op::Le => {
                    if let Some(truth) = st.graph.truth(t) {
                        said.push(Said::Le(t, truth));
                    }
                }
                Op::Add | Op::Scale(_) | Op::Int(_) => {
                    if let Some(class) = st.graph.class(t) {
                        said.push(Said::Is(t, class));
                    }
                }
                _ if self.bank().sort_of(t)? == Bank::INT => {
                    if let Some(class) = st.graph.class(t) {
                        called.entry(class).or_insert(t);
                    }
                }
                _ => {}
            }
        }
        // A class of sums only is called by its first.
        let mut rows = Vec::new();
        let mut from = Vec::new();
        for s in said {
            let row = match s {
                Said::Le(t, truth) => {
                    let [a, b] = self.bank().term(t)?.args[..] else { continue };
                    // `a <= b`, or `b + 1 <= a`.
                    let (less, more, by) = if truth { (a, b, 0) } else { (b, a, 1) };
                    let mut row = Row { constant: by, ..Row::default() };
                    let fine =
                        self.count(st, &mut row, less, 1)?.is_some() && self.count(st, &mut row, more, -1)?.is_some();
                    if !fine {
                        continue;
                    }
                    row
                }
                Said::Is(t, class) => {
                    let Some(&name) = called.get(&class) else {
                        called.insert(class, t);
                        continue;
                    };
                    let mut row = Row { equal: true, ..Row::default() };
                    let fine =
                        self.count(st, &mut row, t, 1)?.is_some() && self.count(st, &mut row, name, -1)?.is_some();
                    if !fine {
                        continue;
                    }
                    row
                }
            };
            if row.atoms.is_empty() && (row.constant == 0 || !row.equal && row.constant < 0) {
                continue;
            }
            rows.push(row);
            from.push(s);
        }
        let mut sums = Sums::new(rows, *self.looks);
        self.steps = self.steps.saturating_sub(1);
        let answer = sums.solve();
        *self.looks = sums.looks;
        match answer {
            Answer::Never(factors) => {
                let mut lines = Lines { sums: &sums, from: &from, called: &called, cuts: BTreeMap::new() };
                let uses = self.uses(st, steps, &mut lines, &factors)?;
                Ok(Known::Never(Closing::Arith(uses)))
            }
            Answer::Numbers(numbers) => Ok(Known::Numbers(numbers)),
            Answer::Between(class, n) => Ok(match called.get(&class) {
                Some(&t) => Known::Between(t, n),
                None => Known::TooFar,
            }),
            Answer::TooFar => Ok(Known::TooFar),
        }
    }

    /// Adds `by * t` to a row. `None` past 128 bits.
    fn count(&self, st: &State, row: &mut Row, t: TermId, by: i128) -> Step<Option<()>> {
        let mut work = vec![(t, by)];
        while let Some((t, by)) = work.pop() {
            let term = self.bank().term(t)?;
            let fine = match term.op {
                Op::Int(n) => n.checked_mul(by).and_then(|n| row.constant.checked_add(n)).map(|n| row.constant = n),
                Op::Add => {
                    work.extend(term.args.iter().map(|&a| (a, by)));
                    Some(())
                }
                Op::Scale(n) => n.checked_mul(by).map(|by| work.push((term.args[0], by))),
                _ => {
                    // An atom, by its class; one whose class is a sum is met as that sum by a row of its own.
                    let Some(class) = st.graph.class(t) else { return Ok(None) };
                    let sum = row.atoms.remove(&class).unwrap_or(0).checked_add(by);
                    sum.map(|sum| {
                        if sum != 0 {
                            row.atoms.insert(class, sum);
                        }
                    })
                }
            };
            if fine.is_none() {
                return Ok(None);
            }
        }
        Ok(Some(()))
    }

    /// The kernel's facts for a sum of rows, with the equalities that make its terms cancel.
    fn uses(
        &mut self,
        st: &mut State,
        steps: &mut Steps,
        lines: &mut Lines<'_>,
        factors: &[(usize, i128)],
    ) -> Step<Vec<(FactId, i128)>> {
        let mut uses: BTreeMap<Name, i128> = BTreeMap::new();
        let mut left: BTreeMap<TermId, i128> = BTreeMap::new();
        for &(n, by) in factors {
            let name = self.line(st, steps, lines, n)?;
            let fact = self.term(self.fact(st, name)?)?;
            let [a, b] = fact.args[..] else { return Err(Fault::DoesNotFollow) };
            // A row of an equality may stand in the kernel's fact the other way round, never of a `Le`.
            *uses.entry(name).or_default() += by;
            self.atoms(&mut left, a, by)?;
            self.atoms(&mut left, b, by.checked_neg().ok_or(Fault::Overflow)?)?;
        }
        // What is left cancels within each class: each term is exchanged for the first of its class.
        let mut first: BTreeMap<u32, TermId> = BTreeMap::new();
        left.retain(|_, c| *c != 0);
        for (t, c) in left {
            let class = st.graph.class(t).ok_or(Fault::DoesNotFollow)?;
            let name = *first.entry(class).or_insert(t);
            if name == t {
                continue;
            }
            let same = self.branch.bank.eq(t, name)?;
            let same = self.known(st, steps, same)?;
            *uses.entry(same).or_default() -= c;
        }
        Ok(uses.into_iter().filter(|(_, c)| *c != 0).map(|(n, c)| (FactId(n), c)).collect())
    }

    /// The atoms of a sum as the kernel counts them.
    fn atoms(&self, into: &mut BTreeMap<TermId, i128>, t: TermId, by: i128) -> Step<()> {
        let mut work = vec![(t, by)];
        while let Some((t, by)) = work.pop() {
            let term = self.bank().term(t)?;
            match term.op {
                Op::Int(_) => {}
                Op::Add => work.extend(term.args.iter().map(|&a| (a, by))),
                Op::Scale(n) => work.push((term.args[0], n.checked_mul(by).ok_or(Fault::Overflow)?)),
                _ => {
                    let sum = into.entry(t).or_default();
                    *sum = sum.checked_add(by).ok_or(Fault::Overflow)?;
                }
            }
        }
        Ok(())
    }

    /// The fact that is a row: `left - right` of it is the row's sum.
    fn line(&mut self, st: &mut State, steps: &mut Steps, lines: &mut Lines<'_>, n: usize) -> Step<Name> {
        if let Some(&name) = lines.cuts.get(&n) {
            return Ok(name);
        }
        let sums = lines.sums;
        let name = match &sums.rows[n] {
            (_, From::Given(i)) => match lines.from[*i] {
                Said::Le(t, true) => self.known(st, steps, t)?,
                Said::Le(t, false) => {
                    let not = self.branch.bank.not(t)?;
                    let not = self.known(st, steps, not)?;
                    self.apply(st, steps, Rule::Negate { not: FactId(not) })?
                }
                Said::Is(t, class) => {
                    let same = self.branch.bank.eq(t, lines.called[&class])?;
                    self.known(st, steps, same)?
                }
            },
            (row, From::Cut { of, by }) => {
                let uses = self.uses(st, steps, lines, of)?;
                // Over the terms the classes are called by, as whatever is left in `uses` is.
                let mut parts = Vec::new();
                for (class, &c) in &row.atoms {
                    let t = *lines.called.get(class).ok_or(Fault::DoesNotFollow)?;
                    parts.push(if c == 1 { t } else { self.branch.bank.scale(c, t)? });
                }
                let left = self.branch.bank.sum(&parts)?;
                let right = self.branch.bank.int(row.constant.checked_neg().ok_or(Fault::Overflow)?)?;
                let gives =
                    if row.equal { self.branch.bank.eq(left, right)? } else { self.branch.bank.le(left, right)? };
                self.bring(st, steps, uses, *by, gives, &row.atoms, lines.called)?
            }
        };
        lines.cuts.insert(n, name);
        Ok(name)
    }

    /// Adds a cut: `gives`, whose terms are called by the names of their classes, from facts that may call them otherwise.
    #[allow(clippy::too_many_arguments)]
    fn bring(
        &mut self,
        st: &mut State,
        steps: &mut Steps,
        uses: Vec<(FactId, i128)>,
        by: i128,
        gives: TermId,
        atoms: &BTreeMap<u32, i128>,
        called: &BTreeMap<u32, TermId>,
    ) -> Step<Name> {
        // What the facts say, class by class, under the first name `uses` found: exchange it for the wanted one.
        let mut said: BTreeMap<TermId, i128> = BTreeMap::new();
        for (f, c) in &uses {
            let fact = self.term(self.fact(st, f.0)?)?;
            let [a, b] = fact.args[..] else { return Err(Fault::DoesNotFollow) };
            self.atoms(&mut said, a, *c)?;
            self.atoms(&mut said, b, c.checked_neg().ok_or(Fault::Overflow)?)?;
        }
        let mut uses: BTreeMap<Name, i128> = uses.into_iter().map(|(f, c)| (f.0, c)).collect();
        for (t, c) in said.into_iter().filter(|(_, c)| *c != 0) {
            let class = st.graph.class(t).ok_or(Fault::DoesNotFollow)?;
            let Some(&name) = called.get(&class).filter(|_| atoms.contains_key(&class)) else { continue };
            if name != t {
                let same = self.branch.bank.eq(t, name)?;
                let same = self.known(st, steps, same)?;
                *uses.entry(same).or_default() -= c;
            }
        }
        let uses = uses.into_iter().filter(|(_, c)| *c != 0).map(|(n, c)| (FactId(n), c)).collect();
        self.apply(st, steps, Rule::Linear { uses, by, gives })
    }

    // ---- instances

    fn instances(&mut self, st: &mut State, steps: &mut Steps) -> Step<()> {
        for forall in st.foralls.clone() {
            let term = self.term(forall)?;
            let (Op::Forall(sort), &[body]) = (term.op, &term.args[..]) else { continue };
            for at in self.candidates(st, body, sort)? {
                if self.steps == 0 || *self.looks == 0 {
                    return Ok(());
                }
                let seen = |st: &State, at| {
                    st.tried.range((forall, TermId(0))..=(forall, TermId(u32::MAX))).any(|(_, x)| st.graph.same(*x, at))
                };
                if seen(st, at) || self.chain(at)? > CHAIN {
                    continue;
                }
                st.tried.insert((forall, at));
                let fact = self.known(st, steps, forall)?;
                self.apply(st, steps, Rule::Instance { forall: FactId(fact), at })?;
                if st.graph.conflict() {
                    return Ok(());
                }
            }
        }
        Ok(())
    }

    /// Terms at which the body says something about a term there is: those that stand where its variable does.
    fn candidates(&mut self, st: &State, body: TermId, sort: SortId) -> Step<Vec<TermId>> {
        let mut triggers = Vec::new();
        let mut sums = Vec::new();
        let mut equal = Vec::new();
        let mut seen = BTreeSet::new();
        let mut work = vec![(body, 0)];
        while let Some((t, depth)) = work.pop() {
            if !seen.insert((t, depth)) {
                continue;
            }
            let term = self.bank().term(t)?;
            let own =
                |a: &TermId| matches!(self.bank().term(*a), Ok(x) if matches!(x.op, Op::Bound(n, _) if n == depth));
            match term.op {
                Op::Has | Op::Get if own(&term.args[1]) => triggers.push((term.op.clone(), term.args.clone())),
                Op::App(..) if term.args.iter().any(own) => triggers.push((term.op.clone(), term.args.clone())),
                // What is counted, or added up, for each value of the variable.
                Op::Agg => sums.push((term.args[1], depth + self.binds(term)?)),
                Op::Eq => {
                    let [a, b] = term.args[..] else { continue };
                    for (x, y) in [(a, b), (b, a)] {
                        if own(&x) && st.graph.class(y).is_some() {
                            equal.push(y);
                        }
                    }
                }
                _ => {}
            }
            let binds = self.binds(term)?;
            for (i, &a) in term.args.iter().enumerate() {
                work.push((a, if i + 1 == term.args.len() { depth + binds } else { depth }));
            }
        }
        self.look(seen.len() + (triggers.len() + sums.len()) * st.graph.terms().len());
        let mut out = equal;
        let mut summed = false;
        for &t in st.graph.terms() {
            let term = self.bank().term(t)?;
            if term.op == Op::Agg {
                for &(weight, depth) in &sums {
                    let mut at = None;
                    if self.is_at(st, weight, depth, term.args[1], &mut at)?
                        && let Some(at) = at
                    {
                        out.push(at);
                        summed = true;
                    }
                }
            }
            for (op, args) in &triggers {
                // A read of a collection says that the key is of interest, whether it asks for the key or the value.
                let fits = match (&term.op, op) {
                    (Op::Has | Op::Get, Op::Has | Op::Get) => true,
                    (Op::App(f, s), Op::App(g, r)) => f == g && s == r && term.args.len() == args.len(),
                    _ => false,
                };
                if !fits {
                    continue;
                }
                let mut at = None;
                let mut fine = true;
                for (&x, &y) in term.args.iter().zip(args) {
                    if matches!(self.bank().term(y)?.op, Op::Bound(..)) {
                        at = at.or(Some(x));
                    } else if st.graph.class(y).is_some() {
                        fine &= st.graph.same(x, y);
                    }
                }
                if let (true, Some(at)) = (fine, at)
                    && self.bank().sort_of(at)? == sort
                {
                    out.push(at);
                }
            }
        }
        if triggers.is_empty() && !summed && out.is_empty() {
            // Nothing says where to look: the first few terms of the sort.
            for &t in st.graph.terms() {
                if self.bank().sort_of(t)? == sort && out.len() < 8 {
                    out.push(t);
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        Ok(out)
    }

    /// Whether `t` is `body` with some term for its variable, `at`. The variable is bound `depth` binders out.
    fn is_at(&self, st: &State, body: TermId, depth: u32, t: TermId, at: &mut Option<TermId>) -> Step<bool> {
        let (x, y) = (self.bank().term(body)?, self.bank().term(t)?);
        if matches!(x.op, Op::Bound(n, _) if n == depth) {
            let fits = self.is_closed(t)? && at.is_none_or(|at| st.graph.same(at, t));
            if fits {
                *at = at.or(Some(t));
            }
            return Ok(fits);
        }
        if body == t || st.graph.same(body, t) {
            return Ok(true);
        }
        if x.op != y.op || x.args.len() != y.args.len() {
            return Ok(false);
        }
        let binds = self.binds(x)?;
        for others in turned(x, &y.args) {
            let (mut found, mut all) = (*at, true);
            for (i, (&a, &b)) in x.args.iter().zip(&others).enumerate() {
                let depth = if i + 1 == x.args.len() { depth + binds } else { depth };
                all = all && self.is_at(st, a, depth, b, &mut found)?;
            }
            if all {
                *at = found;
                return Ok(true);
            }
        }
        Ok(false)
    }

    // ---- cases

    /// What to split on, once nothing else is left.
    fn cases(
        &mut self,
        st: &mut State,
        steps: &mut Steps,
        numbers: &Result<BTreeMap<u32, i128>, (TermId, i128)>,
    ) -> Step<Option<Case>> {
        let mut or: Option<(usize, TermId, bool)> = None;
        let mut on = None;
        let mut apart = None;
        let mut whole = None;
        for &t in st.graph.terms() {
            let term = self.bank().term(t)?;
            let truth = st.graph.truth(t);
            match (&term.op, truth) {
                (Op::Or, Some(true)) | (Op::And, Some(false)) => {
                    let zero = term.op == Op::Or;
                    // It was turned into an `Or`, which stands for it.
                    if !zero && st.opened.contains(&t) {
                        continue;
                    }
                    if term.args.iter().any(|&a| st.graph.truth(a) == Some(zero)) {
                        continue;
                    }
                    let open = term.args.iter().filter(|&&a| st.graph.truth(a).is_none()).count();
                    if or.is_none_or(|(least, ..)| open < least) {
                        or = Some((open, t, zero));
                    }
                }
                (Op::Ite, _) if on.is_none() && st.graph.truth(term.args[0]).is_none() => on = Some(term.args[0]),
                (Op::Eq, Some(false)) => {
                    let (a, b) = (term.args[0], term.args[1]);
                    let sort = self.bank().sort_of(a)?;
                    if sort == Bank::INT {
                        if apart.is_none() && !st.opened.contains(&t) && self.may_be_equal(st, numbers, a, b)? {
                            apart = Some(t);
                        }
                    } else if sort == Bank::BOOL {
                        on = on.or([a, b].into_iter().find(|&x| st.graph.truth(x).is_none()));
                    } else if let (Some(x), Some(y)) = (st.graph.built(a), st.graph.built(b)) {
                        // Built alike and not equal: some field differs.
                        let (x, y) = (self.bank().term(x)?, self.bank().term(y)?);
                        let alike = if x.op == y.op { &x.args[..] } else { &[] };
                        let differs = alike.iter().zip(&y.args).find(|(p, q)| !st.graph.same(**p, **q));
                        if let (Some((&p, &q)), None) = (differs, whole) {
                            whole = Some((p, q));
                        }
                    }
                }
                (Op::Eq, None) => {
                    let a = term.args[0];
                    if self.bank().sort_of(a)? == Bank::BOOL {
                        on = on.or(term.args.iter().copied().find(|&x| st.graph.truth(x).is_none()));
                    }
                }
                _ => {}
            }
        }
        if let Some(t) = self.settled(st)? {
            // One of the two sides ends at once.
            return Ok(Some(Case::Cut(t)));
        }
        if let Some((_, t, true)) = or {
            return Ok(Some(Case::Or(self.known(st, steps, t)?)));
        }
        if let Some((_, t, false)) = or {
            let not = self.branch.bank.not(t)?;
            let not = self.known(st, steps, not)?;
            st.opened.insert(t);
            // It is an `Or` fact then, and the next to be split.
            let turned = self.apply(st, steps, Rule::Negate { not: FactId(not) })?;
            return Ok(Some(Case::Or(turned)));
        }
        if let Some(t) = apart {
            st.opened.insert(t);
            let not = self.branch.bank.not(t)?;
            let not = self.known(st, steps, not)?;
            let turned = self.apply(st, steps, Rule::Negate { not: FactId(not) })?;
            return Ok(Some(Case::Or(turned)));
        }
        if let Some(on) = on {
            return Ok(Some(Case::Cut(on)));
        }
        if let Some((p, q)) = whole {
            let same = self.branch.bank.eq(p, q)?;
            if st.graph.truth(same).is_none() {
                return Ok(Some(Case::Cut(same)));
            }
        }
        if let Some(t) = self.unshaped(st)?
            && st.read.insert(t)
        {
            self.apply(st, steps, Rule::Exhaust { of: t })?;
            return Ok(Some(Case::Cut(Bank::TRUE)));
        }
        if let Err((t, n)) = numbers {
            let n = self.branch.bank.int(*n)?;
            return Ok(Some(Case::Cut(self.branch.bank.le(*t, n)?)));
        }
        if let Some((a, b)) = self.meeting(st, numbers)? {
            return Ok(Some(Case::Cut(self.branch.bank.eq(a, b)?)));
        }
        if let Ok(numbers) = numbers
            && self.weigh(st, steps, numbers)?
        {
            return Ok(Some(Case::Cut(Bank::TRUE)));
        }
        Ok(None)
    }

    // ---- sums

    /// One more fact about a sum, where the numbers found ask for a member that nobody has named: of two sums over one
    /// collection the one that is more has a member that weighs more, one above 0 has a member above 0, and one that is
    /// still above 0 without the members that are known has another.
    fn weigh(&mut self, st: &mut State, steps: &mut Steps, numbers: &BTreeMap<u32, i128>) -> Step<bool> {
        let mut sums: Vec<(TermId, TermId, TermId, i128)> = Vec::new();
        for &t in st.graph.terms() {
            let term = self.bank().term(t)?;
            if let (Op::Agg, &[over, weight]) = (&term.op, &term.args[..])
                && let Some(worth) = self.worth(st, numbers, t)?
            {
                sums.push((t, over, weight, worth));
            }
        }
        self.look(sums.len() * sums.len());
        for &(a, over, weight, more) in &sums {
            for &(b, other, than, less) in &sums {
                if more > less
                    && over == other
                    && weight != than
                    && self.alike(weight, than)?
                    && self.outweighs(st, steps, a, b)?
                {
                    return Ok(true);
                }
            }
        }
        for &(sum, over, weight, worth) in &sums {
            let sort = self.bank().sort_of(over)?;
            if worth == 0 || !matches!(self.bank().sort_at(sort)?, Sort::Map(..)) {
                continue;
            }
            let empty = self.branch.bank.add(Op::Empty(sort), &[])?;
            let nothing = self.branch.bank.add(Op::Agg, &[empty, weight])?;
            let (left, right) = if worth > 0 { (sum, nothing) } else { (nothing, sum) };
            if self.outweighs(st, steps, left, right)? {
                return Ok(true);
            }
            if worth < 0 || self.taken(over)? >= TAKEN {
                continue;
            }
            for member in self.members(st, over)? {
                if st.weighed.insert((sum, member)) {
                    let rest = self.branch.bank.add(Op::Remove, &[over, member])?;
                    let of = self.branch.bank.add(Op::Agg, &[rest, weight])?;
                    self.apply(st, steps, Rule::Read { of })?;
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    /// States that `left` is at most `right`, or that some member weighs more in it. Once for the two.
    fn outweighs(&mut self, st: &mut State, steps: &mut Steps, left: TermId, right: TermId) -> Step<bool> {
        let from = self.chain(left)?.max(self.chain(right)?);
        if from >= CHAIN || !st.weighed.insert((left, right)) {
            return Ok(false);
        }
        for of in [left, right] {
            let over = self.term(of)?.args[0];
            if matches!(self.bank().term(over)?.op, Op::Empty(_)) && st.read.insert(of) {
                self.apply(st, steps, Rule::Read { of })?;
            }
        }
        let fresh = self.fresh(from);
        self.apply(st, steps, Rule::SumLe { left, right, fresh })?;
        Ok(true)
    }

    /// Whether two weights are one but for the terms in them that no binder reaches, and for the field that is read.
    fn alike(&self, a: TermId, b: TermId) -> Step<bool> {
        let of_one_sort = self.bank().sort_of(a)? == self.bank().sort_of(b)?;
        if a == b || of_one_sort && self.is_closed(a)? && self.is_closed(b)? {
            return Ok(true);
        }
        let (x, y) = (self.bank().term(a)?, self.bank().term(b)?);
        // What came to an account and what went from it are two fields of one entry.
        let field = matches!((&x.op, &y.op), (Op::Sel(a, _), Op::Sel(b, _)) if a == b);
        if x.op != y.op && !field || x.args.len() != y.args.len() {
            return Ok(false);
        }
        for others in turned(x, &y.args) {
            let mut all = true;
            for (&a, &b) in x.args.iter().zip(&others) {
                all = all && self.alike(a, b)?;
            }
            if all {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Whether no variable in the term is bound outside of it.
    fn is_closed(&self, t: TermId) -> Step<bool> {
        let mut seen = BTreeSet::new();
        let mut work = vec![(t, 0)];
        while let Some((t, depth)) = work.pop() {
            if !seen.insert((t, depth)) {
                continue;
            }
            let term = self.bank().term(t)?;
            if matches!(term.op, Op::Bound(n, _) if n >= depth) {
                return Ok(false);
            }
            let binds = self.binds(term)?;
            for (i, &a) in term.args.iter().enumerate() {
                work.push((a, if i + 1 == term.args.len() { depth + binds } else { depth }));
            }
        }
        Ok(true)
    }

    /// How many variables a term binds in its last part.
    fn binds(&self, term: &Term) -> Step<u32> {
        Ok(match (&term.op, term.args.first()) {
            (Op::Forall(_) | Op::Exists(_), _) => 1,
            (Op::Agg, Some(&over)) => {
                if matches!(self.bank().sort_at(self.bank().sort_of(over)?)?, Sort::Map(..)) {
                    2
                } else {
                    1
                }
            }
            _ => 0,
        })
    }

    /// How many members were taken out of what is left here.
    fn taken(&self, mut over: TermId) -> Step<u32> {
        let mut n = 0;
        while let Term { op: Op::Remove, args } = self.bank().term(over)? {
            (over, n) = (args[0], n + 1);
        }
        Ok(n)
    }

    /// What is known to be in a collection, one name for each class.
    fn members(&self, st: &State, over: TermId) -> Step<Vec<TermId>> {
        let mut out: Vec<TermId> = Vec::new();
        for &t in st.graph.terms() {
            let term = self.bank().term(t)?;
            if term.op == Op::Has
                && st.graph.truth(t) == Some(true)
                && st.graph.same(term.args[0], over)
                && !out.iter().any(|&x| st.graph.same(x, term.args[1]))
            {
                out.push(term.args[1]);
            }
        }
        Ok(out)
    }

    /// A comparison that the ends of its atoms decide, each taken alone.
    fn settled(&self, st: &State) -> Step<Option<TermId>> {
        let mut open = Vec::new();
        let mut ends: BTreeMap<u32, (Option<i128>, Option<i128>)> = BTreeMap::new();
        for &t in st.graph.terms() {
            let term = self.bank().term(t)?;
            let (Op::Le, &[a, b]) = (&term.op, &term.args[..]) else { continue };
            let truth = st.graph.truth(t);
            let (less, more, by) = if truth == Some(false) { (b, a, 1) } else { (a, b, 0) };
            let mut row = Row { constant: by, ..Row::default() };
            if self.count(st, &mut row, less, 1)?.is_none() || self.count(st, &mut row, more, -1)?.is_none() {
                continue;
            }
            if truth.is_none() {
                open.push((t, row));
            } else if let (Some((&class, &c)), 1) = (row.atoms.first_key_value(), row.atoms.len()) {
                // `c * x + constant <= 0`.
                let (lo, hi) = ends.entry(class).or_default();
                let Some(end) = row.constant.checked_neg() else { continue };
                if c > 0 {
                    let end = end.div_euclid(c);
                    *hi = Some(hi.map_or(end, |h| h.min(end)));
                } else {
                    // At least `constant / -c`, and the next whole number up from there.
                    let up = c.checked_neg().and_then(|c| end.checked_div_euclid(c)?.checked_neg());
                    let Some(end) = up else { continue };
                    *lo = Some(lo.map_or(end, |l| l.max(end)));
                }
            }
        }
        let decided = |row: &Row| {
            let (mut least, mut most) = (Some(row.constant), Some(row.constant));
            for (class, &c) in &row.atoms {
                let (lo, hi) = ends.get(class).copied().unwrap_or_default();
                let (lo, hi) = if c > 0 { (lo, hi) } else { (hi, lo) };
                least = least.and_then(|s| s.checked_add(lo?.checked_mul(c)?));
                most = most.and_then(|s| s.checked_add(hi?.checked_mul(c)?));
            }
            most.is_some_and(|m| m <= 0) || least.is_some_and(|l| l > 0)
        };
        Ok(open.into_iter().find(|(_, row)| decided(row)).map(|(t, _)| t))
    }

    /// Whether the numbers found leave two integers equal, though they must not be. Not known: they may be.
    fn may_be_equal(
        &self,
        st: &State,
        numbers: &Result<BTreeMap<u32, i128>, (TermId, i128)>,
        a: TermId,
        b: TermId,
    ) -> Step<bool> {
        let Ok(numbers) = numbers else { return Ok(true) };
        Ok(match (self.worth(st, numbers, a)?, self.worth(st, numbers, b)?) {
            (Some(x), Some(y)) => x == y,
            _ => true,
        })
    }

    /// What the branch says of the variables, with the numbers found for the classes.
    fn said(&self, st: &State, between: &Result<BTreeMap<u32, i128>, (TermId, i128)>) -> Step<Values> {
        let mut out = Values::new();
        let Ok(numbers) = between else { return Ok(out) };
        let mut reads: BTreeMap<u32, Vec<TermId>> = BTreeMap::new();
        for &t in st.graph.terms() {
            let term = self.bank().term(t)?;
            if matches!(term.op, Op::Sel(..) | Op::Has | Op::Get)
                && let Some(class) = st.graph.class(term.args[0])
            {
                reads.entry(class).or_default().push(t);
            }
        }
        let of = Reads { st, numbers, reads };
        for &t in st.graph.terms() {
            if let Op::Var(n, _) = self.bank().term(t)?.op
                && let Some(part) = self.part(&of, t, NESTED)?
            {
                out.insert(n, part);
            }
        }
        Ok(out)
    }

    /// What is said of one value: what it is equal to, and what is read of it.
    fn part(&self, of: &Reads<'_>, t: TermId, deep: u32) -> Step<Option<Part>> {
        let st = of.st;
        let sort = self.bank().sort_of(t)?;
        let Some(deep) = deep.checked_sub(1) else { return Ok(None) };
        if sort == Bank::BOOL {
            return Ok(st.graph.truth(t).map(Part::Bool));
        }
        if sort == Bank::INT {
            return Ok(self.worth(st, of.numbers, t)?.map(Part::Int));
        }
        let reads = st.graph.class(t).and_then(|class| of.reads.get(&class)).map_or(&[][..], Vec::as_slice);
        let read = |t: TermId| self.bank().term(t);
        Ok(match self.bank().sort_at(sort)? {
            Sort::Bool | Sort::Int => None,
            Sort::Opaque(_) => {
                let mut named = st.graph.equals(t).into_iter().filter_map(|x| read(x).ok());
                named.find_map(|x| if let Op::Lit(n, _) = x.op { Some(Part::Lit(n)) } else { None })
            }
            Sort::Data(_) => {
                if let Some(built) = st.graph.built(t)
                    && let Term { op: Op::Con(con), args } = read(built)?
                {
                    let fields = args.iter().map(|&x| self.part(of, x, deep)).collect::<Result<_, _>>()?;
                    return Ok(Some(Part::Data(*con, fields)));
                }
                // One that nobody took apart: a record is built in one way.
                let &[con] = self.bank().cons_of(sort)? else { return Ok(None) };
                let mut fields = vec![None; self.bank().fields_of(con)?.len()];
                for &r in reads {
                    if let Op::Sel(_, i) = read(r)?.op
                        && let Some(field) = fields.get_mut(i as usize)
                    {
                        *field = self.part(of, r, deep)?;
                    }
                }
                Some(Part::Data(con, fields))
            }
            Sort::Map(..) => {
                let mut keys = Vec::new();
                for &r in reads {
                    let Term { op: Op::Has, args } = read(r)? else { continue };
                    let (Some(there), Some(key)) = (st.graph.truth(r), self.part(of, args[1], deep)?) else { continue };
                    let mut value = None;
                    for &r in reads.iter().filter(|_| there) {
                        if let Term { op: Op::Get, args: at } = read(r)?
                            && st.graph.same(at[1], args[1])
                        {
                            value = self.part(of, r, deep)?;
                        }
                    }
                    keys.push((key, there.then_some(value)));
                }
                Some(Part::Map(keys))
            }
            Sort::Seq(_) => {
                let mut members = Vec::new();
                for &r in reads {
                    if let Term { op: Op::Has, args } = read(r)?
                        && st.graph.truth(r) == Some(true)
                    {
                        members.extend(self.part(of, args[1], deep)?);
                    }
                }
                Some(Part::Seq(members))
            }
        })
    }

    /// What a term is worth under the numbers found for the classes.
    fn worth(&self, st: &State, numbers: &BTreeMap<u32, i128>, t: TermId) -> Step<Option<i128>> {
        let mut row = Row::default();
        if self.count(st, &mut row, t, 1)?.is_none() {
            return Ok(None);
        }
        let mut sum = Some(row.constant);
        for (class, c) in &row.atoms {
            let n = numbers.get(class).copied().unwrap_or(0);
            sum = sum.and_then(|s| s.checked_add(n.checked_mul(*c)?));
        }
        Ok(sum)
    }

    /// A value whose constructor is asked for and not known, or a record that is compared with one that is built.
    fn unshaped(&self, st: &State) -> Step<Option<TermId>> {
        for &t in st.graph.terms() {
            let term = self.bank().term(t)?;
            let of = match term.op {
                Op::Is(_) if st.graph.truth(t).is_none() => vec![term.args[0]],
                Op::Eq if st.graph.truth(t) != Some(true) => {
                    let (a, b) = (term.args[0], term.args[1]);
                    match (st.graph.built(a), st.graph.built(b)) {
                        (Some(_), None) => vec![b],
                        (None, Some(_)) => vec![a],
                        _ => continue,
                    }
                }
                _ => continue,
            };
            for x in of {
                let sort = self.bank().sort_of(x)?;
                if matches!(self.bank().sort_at(sort)?, Sort::Data(_))
                    && st.graph.built(x).is_none()
                    && !st.read.contains(&x)
                {
                    return Ok(Some(x));
                }
            }
        }
        Ok(None)
    }

    /// Two integers under one operator that the numbers make equal and nothing has compared: were they equal, so would
    /// the terms they stand in be.
    fn meeting(
        &self,
        st: &State,
        numbers: &Result<BTreeMap<u32, i128>, (TermId, i128)>,
    ) -> Step<Option<(TermId, TermId)>> {
        let Ok(numbers) = numbers else { return Ok(None) };
        let mut by_op: BTreeMap<(Op, u32), Vec<TermId>> = BTreeMap::new();
        for &t in st.graph.terms() {
            let term = self.bank().term(t)?;
            if !matches!(term.op, Op::App(..) | Op::Has | Op::Get | Op::Con(_)) {
                continue;
            }
            for (i, &a) in (0..).zip(&term.args) {
                if self.bank().sort_of(a)? == Bank::INT {
                    by_op.entry((term.op.clone(), i)).or_default().push(a);
                }
            }
        }
        for mut args in by_op.into_values() {
            args.sort_unstable();
            args.dedup();
            for (i, &a) in args.iter().enumerate() {
                for &b in &args[i + 1..] {
                    if st.graph.same(a, b) || self.compared(st, a, b)? {
                        continue;
                    }
                    if let (Some(x), Some(y)) = (self.worth(st, numbers, a)?, self.worth(st, numbers, b)?)
                        && x == y
                    {
                        return Ok(Some((a, b)));
                    }
                }
            }
        }
        Ok(None)
    }

    /// Whether some equality of the two is settled as false.
    fn compared(&self, st: &State, a: TermId, b: TermId) -> Step<bool> {
        for &t in st.graph.terms() {
            let term = self.bank().term(t)?;
            if term.op == Op::Eq && st.graph.truth(t) == Some(false) {
                let (x, y) = (term.args[0], term.args[1]);
                if st.graph.same(x, a) && st.graph.same(y, b) || st.graph.same(x, b) && st.graph.same(y, a) {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }
}

/// What the integers of a branch come to.
enum Known {
    Never(Closing),
    Numbers(BTreeMap<u32, i128>),
    Between(TermId, i128),
    TooFar,
}

/// Where a row is from.
#[derive(Clone, Copy)]
enum Said {
    /// A comparison, and whether it holds.
    Le(TermId, bool),
    /// A sum is what its class is called by.
    Is(TermId, u32),
}

struct Lines<'a> {
    sums: &'a Sums,
    from: &'a [Said],
    called: &'a BTreeMap<u32, TermId>,
    /// The rows that are facts by now.
    cuts: BTreeMap<usize, Name>,
}

#[derive(Clone, Copy)]
enum Case {
    Or(Name),
    Cut(TermId),
}

/// The arguments of a term like `x`, in each order that says the same: of an equation both.
fn turned(x: &Term, args: &[TermId]) -> Vec<Vec<TermId>> {
    match args {
        &[a, b] if x.op == Op::Eq => vec![vec![a, b], vec![b, a]],
        _ => vec![args.to_vec()],
    }
}
