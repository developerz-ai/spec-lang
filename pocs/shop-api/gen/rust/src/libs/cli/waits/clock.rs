//! The time of an app in which something waits.

use crate::rt::Int;
use crate::rt::date::Date;
use crate::rt::time::Time;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

const MS: Int = 1_000_000;
const DAY_MS: Int = 86_400_000;

/// Where the time since 1970-01-01 00:00 UTC comes from, in whole milliseconds.
#[derive(Debug)]
pub enum Clock {
    System,
    /// A clock that a test of the app sets: a file with the milliseconds since 1970, read at each look.
    Pretended(PathBuf),
}

impl Clock {
    /// The time, or why there is none.
    pub fn now(&self) -> Result<Time, String> {
        let ms = match self {
            Clock::System => match SystemTime::now().duration_since(UNIX_EPOCH) {
                Ok(since) => Int::try_from(since.as_millis()).unwrap_or(Int::MAX / MS),
                Err(before) => -Int::try_from(before.duration().as_millis()).unwrap_or(0),
            },
            Clock::Pretended(path) => {
                let text = fs::read_to_string(path).map_err(|e| format!("clock {}: {e}", path.display()))?;
                let digits = text.trim();
                let is_ms = (1..=18).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit());
                let ms = digits.parse().ok().filter(|_| is_ms);
                ms.ok_or_else(|| format!("clock {}: not a number of milliseconds", path.display()))?
            }
        };
        Ok(Time(ms * MS))
    }
}

/// `2025-12-23T00:00:01.000Z`.
pub fn moment(at: Time) -> String {
    let ms = at.0.div_euclid(MS);
    let (day, ms) = (Date(ms.div_euclid(DAY_MS)), ms.rem_euclid(DAY_MS));
    let (s, ms) = (ms / 1000, ms % 1000);
    format!("{}T{:02}:{:02}:{:02}.{ms:03}Z", day.text(), s / 3600, s / 60 % 60, s % 60)
}

/// The milliseconds until then, none of them cut off.
pub fn ms_until(now: Time, then: Time) -> u64 {
    u64::try_from((then.0 - now.0 + MS - 1).div_euclid(MS)).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::{Time, moment, ms_until};

    #[test]
    fn a_moment_is_said_in_utc_with_its_milliseconds() {
        assert_eq!(moment(Time(0)), "1970-01-01T00:00:00.000Z");
        assert_eq!(moment(Time(1_766_534_399_999_999_999)), "2025-12-23T23:59:59.999Z");
    }

    #[test]
    fn a_wait_ends_no_sooner_than_what_it_waits_for() {
        assert_eq!(ms_until(Time(0), Time(1)), 1);
        assert_eq!(ms_until(Time(0), Time(2_000_000)), 2);
        assert_eq!(ms_until(Time(5), Time(0)), 0);
    }
}
