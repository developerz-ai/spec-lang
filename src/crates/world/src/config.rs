//! How much the test engine samples, and whether it keeps what it saw. The defaults are fixed and printed in
//! every report; they are choices, not measured optima.

use crate::kept;

/// Counts and the base seed of one run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    /// Base seed; each check derives its own from it and its name.
    pub seed: u64,
    /// Runs per property test.
    pub runs: u32,
    /// Traces per law.
    pub traces: u32,
    /// Steps per trace.
    pub steps: u32,
    /// At most this many random calls build each trace's start world.
    pub prefix: u32,
    /// Every trace starts where calls have led, none from a drawn world.
    pub reached_only: bool,
    /// Say whether a check is green and no more: what breaks it is as it was drawn, not made smaller for a reader.
    pub verdict_only: bool,
    /// Worker threads for the runs of one law or property. Results never
    /// depend on it: runs are merged by number, not by thread.
    pub jobs: usize,
    /// So often a body goes through its tree before it is made into closures; what ends as it did before is looked up
    /// from the start. `None`: everything is run, every time and by the tree. Results never depend on it: a check that
    /// they do not sets it.
    pub closures_after: Option<u32>,
    /// How many bytes the steps of one trace may hold: [`kept::MOST`], or less in a test of what happens then.
    pub kept: u64,
    /// Give each passing check the digest of what it saw ([`crate::digest`]); without it nothing is kept.
    pub digests: bool,
}

impl Default for Config {
    fn default() -> Self {
        let jobs = std::thread::available_parallelism().map_or(1, usize::from);
        Config {
            seed: 0,
            runs: 100,
            traces: 200,
            steps: 40,
            prefix: 10,
            reached_only: false,
            verdict_only: false,
            jobs,
            closures_after: Some(12),
            kept: kept::MOST,
            digests: false,
        }
    }
}
