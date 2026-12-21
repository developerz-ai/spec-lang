//! How long a check took, for the reports. Never part of a result.

use std::time::{Duration, Instant};

/// A started measurement. `wasm32-unknown-unknown` has no clock and
/// `Instant::now` traps there: it reads zero.
#[derive(Clone, Copy, Debug)]
pub struct Stopwatch(Option<Instant>);

impl Stopwatch {
    pub fn start() -> Self {
        Stopwatch((!cfg!(all(target_family = "wasm", target_os = "unknown"))).then(Instant::now))
    }

    pub fn elapsed(self) -> Duration {
        self.0.map_or(Duration::ZERO, |t| t.elapsed())
    }
}
