//! What a check is when its runs ended differently: the one place that says so.
//!
//! | A run ended | Its check |
//! |---|---|
//! | refuted, on an error, or out of its budget | is failed, whatever the others did |
//! | at a `?hole`, or a parent that did not pass | is blocked, when no run failed |
//! | at a `foreign` body | is blocked, when no run ended worse: only this one is not red |
//!
//! Among runs that weigh the same the one with the lowest number speaks for the check, so refuted, an error and a spent
//! budget come in the order they are met. All three are red, and the search ends at the first: a loop that never ends
//! costs its budget once, not once a run.

/// How much a run that did not pass says of its check. The heavier is the greater.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Weight {
    /// Nobody has seen anything wrong here, and a backend can still look.
    Foreign,
    /// The program is not finished.
    Hole,
    /// The program is wrong.
    Failed,
}

impl Weight {
    /// By the code of the diagnostic the run ended with.
    pub fn of(code: &str) -> Weight {
        match code {
            "B-FOREIGN" => Weight::Foreign,
            "F-BLOCKED" => Weight::Hole,
            _ => Weight::Failed,
        }
    }
}
