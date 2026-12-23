//! Draws of dates, in days from 1970-01-01. `of` gives those that were seen.

use super::Int;
use super::date::{Date, FIRST, LAST};
use super::draw::{Draw, Of};
use super::program::Program;

/// One near a known date, a day of these years, the end of a February, of a year or of a month, or any.
pub fn any<P: Program>(draw: &mut Draw<'_, P>, of: Of<P, Int>) -> Int {
    match draw.rng.below(16) {
        0..7 => near(draw, of).unwrap_or_else(|| of_these_years(draw)),
        7..11 => of_these_years(draw),
        11..13 => Date::on(draw.rng.between(1890, 2110), 3, 1).0 - Int::from(draw.rng.below(3)),
        13 => Date::on(draw.rng.between(1890, 2110), 1, 1).0 - Int::from(draw.rng.below(2)),
        14 => {
            let year = draw.rng.between(2020, 2031);
            Date::on(year, draw.rng.between(1, 12), 1).0 - Int::from(draw.rng.below(2))
        }
        _ => draw.rng.between(FIRST, LAST),
    }
}

fn of_these_years<P: Program>(draw: &mut Draw<'_, P>) -> Int {
    draw.rng.between(Date::on(2020, 1, 1).0, Date::on(2031, 12, 31).0)
}

/// A known date, the day before or after it, or one some days away.
fn near<P: Program>(draw: &mut Draw<'_, P>, of: Of<P, Int>) -> Option<Int> {
    let day = draw.known(draw.mentions.dates, of)?;
    let day = match draw.rng.below(8) {
        0 => day - draw.rng.between(2, 400),
        1 => day + draw.rng.between(2, 400),
        2..5 => day,
        5 => day - 1,
        _ => day + 1,
    };
    (FIRST..=LAST).contains(&day).then_some(day)
}
