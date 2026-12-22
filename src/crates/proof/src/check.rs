//! The branch a proof is on, and the loop that replays a certificate.

use crate::budget::Budget;
use crate::cert::{Cert, Closing, FactId, Problem, Rule, Step, Used};
use crate::closure::Closure;
use crate::fault::{Fault, Rejected};
use crate::linear::{Linear, plus, times};
use crate::term::{Bank, Op, Term, TermId};
use std::cmp::Ordering;

/// The facts of one branch. A solver may keep one too, and so get the facts
/// and the numbers the checker will get.
#[derive(Clone, Debug)]
pub struct Branch {
    /// Terms may be added at any time: a term is no fact.
    pub bank: Bank,
    facts: Vec<TermId>,
    /// Above every variable in `facts`.
    vars: u64,
    /// How many hypotheses there are; the fact of that number is the negated goal.
    hyps: usize,
    /// What may still be looked at: see [`Budget::visits`].
    visits: u64,
    used: Used,
}

/// A state of a [`Branch`] to come back to.
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    facts: usize,
    vars: u64,
}

impl Branch {
    /// The hypotheses and the negated goal. Refused if a data sort has no value.
    pub fn new(problem: &Problem, budget: Budget) -> Result<Branch, Fault> {
        let mut bank = problem.bank.clone();
        bank.all_inhabited()?;
        let not_goal = bank.not(problem.goal)?;
        bank.cells = budget.cells;
        let hyps = problem.hyps.len();
        let mut branch =
            Branch { bank, facts: Vec::new(), vars: 0, hyps, visits: budget.visits, used: Used::default() };
        for &fact in problem.hyps.iter().chain([&not_goal]) {
            branch.assume(fact)?;
        }
        Ok(branch)
    }

    /// The facts, by [`FactId`].
    pub fn facts(&self) -> &[TermId] {
        &self.facts
    }

    /// Adds a fact. It is on the caller to have a reason: the checker's are a rule, a split and a cut.
    pub fn assume(&mut self, fact: TermId) -> Result<FactId, Fault> {
        if self.bank.sort_of(fact)? != Bank::BOOL {
            return Err(Fault::IllSorted);
        }
        self.bank.closed(fact)?;
        let id = u32::try_from(self.facts.len()).map_err(|_| Fault::TooMany)?;
        self.vars = self.vars.max(self.bank.vars(fact)?);
        self.facts.push(fact);
        Ok(FactId(id))
    }

    /// Adds the fact a rule gives.
    pub fn apply(&mut self, rule: &Rule) -> Result<FactId, Fault> {
        let fact = self.conclude(rule)?;
        self.assume(fact)
    }

    /// The true `Or` of whose parts a [`Step::Split`] assumes one per branch.
    pub fn split(&mut self, or: FactId) -> Result<TermId, Fault> {
        let fact = self.named(or)?;
        if self.bank.term(fact)?.op == Op::Or { Ok(fact) } else { Err(Fault::Needs("an `Or` fact")) }
    }

    /// The same for a [`Step::Cut`]: a term is true, or its `Not` is.
    pub fn cut(&mut self, on: TermId) -> Result<TermId, Fault> {
        let not = self.bank.not(on)?;
        self.bank.or(&[on, not])
    }

    /// `Ok` when no interpretation makes the branch's facts true, for this reason.
    pub fn close(&mut self, why: &Closing) -> Result<(), Fault> {
        let closed = match why {
            Closing::Congruence(uses) => self.classes(uses, &[])?.conflict(),
            Closing::Arith(uses) => {
                let (sum, _) = self.combine(uses)?;
                sum.atoms.is_empty() && sum.constant > 0 // `sum <= 0` is false
            }
        };
        if closed { Ok(()) } else { Err(Fault::DoesNotFollow) }
    }

    pub fn mark(&self) -> Mark {
        Mark { facts: self.facts.len(), vars: self.vars }
    }

    /// Forgets every fact since the mark. What was used stays used.
    pub fn back_to(&mut self, mark: Mark) {
        self.facts.truncate(mark.facts);
        self.vars = mark.vars;
    }

    /// Goes on with the next part of the last split that has one. `false`: none has, and every branch is closed.
    fn next(&mut self, open: &mut Vec<(Mark, TermId, usize)>) -> Result<bool, Fault> {
        while let Some((mark, or, next)) = open.last_mut() {
            if let Some(&part) = self.bank.term(*or)?.args.get(*next) {
                *next += 1;
                self.back_to(*mark);
                self.assume(part)?;
                return Ok(true);
            }
            open.pop();
        }
        Ok(false)
    }

    /// The term of a fact. Every rule reads facts here, so `used` misses none.
    pub(crate) fn named(&mut self, id: FactId) -> Result<TermId, Fault> {
        let at = id.0 as usize;
        let &term = self.facts.get(at).ok_or(Fault::NoFact(id))?;
        match at.cmp(&self.hyps) {
            Ordering::Less => _ = self.used.hyps.insert(id.0),
            Ordering::Equal => self.used.goal = true,
            Ordering::Greater => {}
        }
        Ok(term)
    }

    /// The operator and arguments of a fact.
    pub(crate) fn fact(&mut self, id: FactId) -> Result<Term, Fault> {
        let term = self.named(id)?;
        self.bank.term(term).cloned()
    }

    /// What these facts make equal, among their terms and those of `about`.
    pub fn classes(&mut self, uses: &[FactId], about: &[TermId]) -> Result<Closure<'_>, Fault> {
        let facts = uses.iter().map(|&id| self.named(id)).collect::<Result<Vec<_>, _>>()?;
        Closure::of(&self.bank, &facts, about, &mut self.visits)
    }

    /// Whether the variable is above every one in the facts and in `terms`,
    /// so that giving it a value changes the truth of none of them.
    pub(crate) fn fresh(&self, var: u32, terms: &[TermId]) -> Result<(), Fault> {
        let mut vars = self.vars;
        for &t in terms {
            vars = vars.max(self.bank.vars(t)?);
        }
        if u64::from(var) >= vars { Ok(()) } else { Err(Fault::NotFresh(var)) }
    }

    /// The facts as `left - right`, each times its factor, summed: at most 0,
    /// and exactly 0 (the second result) when all are equalities.
    pub(crate) fn combine(&mut self, uses: &[(FactId, i128)]) -> Result<(Linear, bool), Fault> {
        let mut sum = Linear::default();
        let mut exact = true;
        for &(id, by) in uses {
            let term = self.fact(id)?;
            match (&term.op, term.args.as_slice()) {
                // `left - right <= 0` keeps its direction under a factor that is not negative.
                (Op::Le, &[a, b]) if by >= 0 => {
                    exact = false;
                    sum.add_difference(&self.bank, [a, b], by, &mut self.visits)?;
                }
                // `left - right = 0` under any factor.
                (Op::Eq, &[a, b]) if self.bank.sort_of(a)? == Bank::INT => {
                    sum.add_difference(&self.bank, [a, b], by, &mut self.visits)?;
                }
                _ => return Err(Fault::Needs("`Le` facts with factors from 0 up, or integer `Eq` facts")),
            }
        }
        Ok((sum, exact))
    }

    /// Whether the term is a [`Rule::Linear`] conclusion.
    ///
    /// `sum <= 0`, and `by * (a - b) = sum + slack`. With `slack < by` that
    /// makes `a - b` less than 1, and it is an integer: `a <= b`. With
    /// `sum = 0` and no slack, `a = b`.
    pub(crate) fn follows(&mut self, uses: &[(FactId, i128)], by: i128, gives: TermId) -> Result<(), Fault> {
        if by < 1 {
            return Err(Fault::Needs("a divisor above 0"));
        }
        let (sum, exact) = self.combine(uses)?;
        let term = self.bank.term(gives)?;
        let &[a, b] = term.args.as_slice() else { return Err(Fault::Needs("a `Le` or an integer `Eq`")) };
        let mut wanted = Linear::default();
        wanted.add_difference(&self.bank, [a, b], by, &mut self.visits)?;
        let slack = plus(wanted.constant, times(sum.constant, -1)?)?;
        let shown = match term.op {
            Op::Le => slack < by,
            Op::Eq => slack == 0 && exact,
            _ => false,
        };
        if shown && wanted.atoms == sum.atoms { Ok(()) } else { Err(Fault::DoesNotFollow) }
    }
}

/// Replays a certificate. `Ok` means that the goal is true whenever the hypotheses are, `Err` nothing about it
/// (see the crate's head).
pub fn check(problem: &Problem, cert: &Cert, budget: Budget) -> Result<Used, Rejected> {
    let before = |fault| Rejected { step: None, fault };
    let mut branch = Branch::new(problem, budget).map_err(before)?;
    import(&mut branch.bank, &cert.terms).map_err(before)?;
    // The splits around this branch: the state each leaves from, its `Or`, and the part that comes next.
    let mut open: Vec<(Mark, TermId, usize)> = Vec::new();
    let mut done = false;
    for (n, step) in cert.steps.iter().enumerate() {
        let at = |fault| Rejected { step: Some(n), fault };
        if done {
            return Err(at(Fault::Trailing));
        }
        match step {
            Step::Rule(rule) => {
                branch.apply(rule).map_err(at)?;
                continue;
            }
            Step::Split(or) => open.push((branch.mark(), branch.split(*or).map_err(at)?, 0)),
            Step::Cut(on) => open.push((branch.mark(), branch.cut(*on).map_err(at)?, 0)),
            Step::Close(why) => branch.close(why).map_err(at)?,
        }
        done = !branch.next(&mut open).map_err(at)?;
    }
    if done { Ok(branch.used) } else { Err(before(Fault::Unfinished)) }
}

/// Adds the certificate's terms, each at the number the steps call it by.
fn import(bank: &mut Bank, terms: &[Term]) -> Result<(), Fault> {
    for term in terms {
        let expected = bank.size();
        let id = bank.add(term.op.clone(), &term.args)?;
        if id.0 as usize != expected {
            return Err(Fault::Repeated(id));
        }
    }
    Ok(())
}
