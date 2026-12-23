//! Draws of lengths of time, in nanoseconds. `of` gives those that were seen.

use super::Int;
use super::draw::{Draw, Of};
use super::program::Program;

/// The units a length of time is written with, in nanoseconds.
const UNITS: [Int; 7] = [1, 1_000, 1_000_000, 1_000_000_000, 60_000_000_000, 3_600_000_000_000, 86_400_000_000_000];

/// None, a few of one unit, one near a known one, one before the beginning, or one of any magnitude.
pub fn any<P: Program>(draw: &mut Draw<'_, P>, of: Of<P, Int>) -> Int {
    match draw.rng.below(16) {
        0..2 => 0,
        2..9 => near(draw, of).unwrap_or_else(|| few(draw)),
        9..14 => few(draw),
        14 => -few(draw),
        _ => draw.magnitude(),
    }
}

/// One of `lo..=hi`.
pub fn between<P: Program>(draw: &mut Draw<'_, P>, of: Of<P, Int>, lo: Int, hi: Int) -> Int {
    draw.range_near(lo, hi, |draw| near(draw, of))
}

fn near<P: Program>(draw: &mut Draw<'_, P>, of: Of<P, Int>) -> Option<Int> {
    draw.near(draw.mentions.times, of, 1)
}

/// One to sixty of one unit.
fn few<P: Program>(draw: &mut Draw<'_, P>) -> Int {
    let unit = draw.rng.pick(&UNITS).copied().unwrap_or(1);
    unit * draw.rng.between(1, 60)
}
