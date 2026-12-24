//! The search for a certificate. **Not trusted**: what it finds is checked by the kernel, and what it does not find is
//! `unknown`.
//!
//! A tableau, one branch at a time and always in one order: equalities first (`graph.rs`), then what a true or a false
//! statement says of its parts, sums of integer facts (`arith.rs`), each `Forall` at the terms that stand where its
//! variable does, and a split when nothing else is left. A branch whose contradiction does not lean on the case it is in
//! closes the split it came from, so a case that does not matter costs once. Every action is a counted step.
//!
//! | File | Holds |
//! |---|---|
//! | `graph.rs` | classes of equal terms, and why two are equal |
//! | `arith.rs` `ratio.rs` | integer facts together |
//! | `search.rs` | the branch, and what is done next |
//! | `write.rs` | a proof as a certificate: only what it leans on, by the kernel's numbers |
//! | `slice.rs` | a problem by itself: the goal, and the facts around it |

mod arith;
mod graph;
mod ratio;
mod search;
mod slice;
mod write;

use spec_lang_proof::{Budget, Cert, Fault, Problem, Used, check};
use std::collections::BTreeMap;

pub use slice::Asked;

/// What became of a question.
#[derive(Clone, Debug)]
pub enum Found {
    /// The kernel accepted a certificate.
    Proved {
        /// Whether it leans on the negated goal. If not, what is known contradicts itself: no run comes here.
        goal: bool,
        /// The facts it leans on, by their numbers in [`Asked::known`].
        known: Vec<usize>,
        /// Its size, in steps.
        steps: usize,
    },
    Open(Stop),
}

/// Where the search ended without an answer.
#[derive(Clone, Debug)]
pub struct Stop {
    pub why: Why,
    /// Of a case that nothing known rules out, the variables that are integers, each by its number with a value. It may be
    /// one that no run comes to: what the case says of maps, of products and of what has no terms is not looked at.
    pub case: Case,
}

/// Integer variables with a value.
pub type Case = BTreeMap<u32, i128>;

impl From<Why> for Stop {
    fn from(why: Why) -> Stop {
        Stop { why, case: Case::new() }
    }
}

/// Why there is no answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    /// Nothing is left to do: what is known does not decide it.
    Stuck,
    /// The steps ran out.
    Steps,
    /// What the declaration may look at ran out.
    Looks,
    /// The certificate is larger than the kernel reads: it was neither accepted nor found wrong.
    Large,
    /// The kernel did not take a step, or what the search found: a defect of the search.
    Refused(Fault),
}

impl From<Fault> for Why {
    fn from(f: Fault) -> Why {
        if f == Fault::Budget { Why::Large } else { Why::Refused(f) }
    }
}

/// Looks for a proof, with the facts nearest to the goal first. `steps` is for the last round, that has all of them; each
/// before it has half of what the next one has. Every term that is looked at is taken from `looks`: a step costs as many
/// as its branch knows of.
pub fn solve(asked: &Asked<'_>, steps: u32, looks: &mut u64) -> Found {
    let mut stop = Stop::from(Why::Stuck);
    let mut before = 0;
    let rounds = asked.rounds(looks);
    let last = rounds.len() - 1;
    for (n, round) in rounds.into_iter().enumerate() {
        // A round that adds no fact finds nothing new.
        if round.len() == before && before > 0 {
            continue;
        }
        before = round.len();
        let (problem, known) = match asked.problem(&round) {
            Ok(made) => made,
            Err(f) => return Found::Open(Why::from(f).into()),
        };
        *looks = looks.saturating_sub(problem.bank.size() as u64);
        if *looks == 0 {
            return Found::Open(Why::Looks.into());
        }
        match search::search(&problem, (steps >> (last - n)).max(1), looks) {
            Ok(cert) => match accepted(&problem, &cert) {
                Ok(used) => {
                    let known = used.hyps.iter().filter_map(|&h| known.get(h as usize).copied()).collect();
                    return Found::Proved { goal: used.goal, known, steps: cert.steps.len() };
                }
                Err(f) => stop = Why::from(f).into(),
            },
            Err(later) => {
                if !matches!(stop.why, Why::Refused(_)) {
                    stop = later;
                }
                if *looks == 0 {
                    break;
                }
            }
        }
    }
    Found::Open(stop)
}

/// The only place that says "proved".
fn accepted(problem: &Problem, cert: &Cert) -> Result<Used, Fault> {
    check(problem, cert, Budget::default()).map_err(|r| r.fault)
}
