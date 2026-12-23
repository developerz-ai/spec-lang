//! Draws of `Float`s. `of` gives the finite ones that were seen.

use super::draw::{Draw, Of};
use super::float::{Float, two_to};
use super::program::Program;

/// What has rules of its own, and the first whole number whose neighbour is none.
const ODD: [f64; 6] = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 5e-324, f64::MAX, 9_007_199_254_740_992.0];

/// None, one of [`ODD`], a whole number, one near a known one, one with a few digits, halves, or one of any magnitude.
pub fn any<P: Program>(draw: &mut Draw<'_, P>, of: Of<P, Float>) -> Float {
    Float::new(match draw.rng.below(16) {
        0 => 0.0,
        1 => draw.rng.pick(&ODD).copied().unwrap_or(0.0),
        2..4 => draw.rng.between(-10, 10) as f64,
        4..9 => near(draw, of).unwrap_or_else(|| part(draw)),
        9..13 => part(draw),
        13 => {
            let n = draw.rng.between(-1000, 1000) as f64;
            n / (1u64 << draw.rng.below(11)) as f64
        }
        _ => {
            let digits = draw.rng.between(1 << 52, (1 << 53) - 1) as f64;
            let size = digits * two_to(i64::try_from(draw.rng.between(-80, 20)).unwrap_or(0));
            if draw.rng.chance(1, 2) { -size } else { size }
        }
    })
}

/// One of `lo..=hi`: an end, the one beside it, one near a known one, or one of 1001 inside.
pub fn between<P: Program>(draw: &mut Draw<'_, P>, of: Of<P, Float>, lo: Float, hi: Float) -> Float {
    let (lo, hi) = (lo.get(), hi.get());
    let x = match draw.rng.below(16) {
        0..3 => draw.rng.pick(&[lo, hi, lo.next_up(), hi.next_down()]).copied(),
        3..7 => near(draw, of),
        _ => Some(inside(draw, lo, hi)),
    };
    Float::new(x.filter(|x| lo <= *x && *x <= hi).unwrap_or_else(|| inside(draw, lo, hi)))
}

fn inside<P: Program>(draw: &mut Draw<'_, P>, lo: f64, hi: f64) -> f64 {
    let share = draw.rng.between(0, 1000) as f64 / 1000.0;
    (lo + (hi - lo) * share).min(hi)
}

/// With up to three digits after the point.
fn part<P: Program>(draw: &mut Draw<'_, P>) -> f64 {
    let n = draw.rng.between(-1000, 1000) as f64;
    n / [1.0, 10.0, 100.0, 1000.0][draw.rng.count(4)]
}

/// A known one, the next on either side of it, one above it, a multiple, a distance.
fn near<P: Program>(draw: &mut Draw<'_, P>, of: Of<P, Float>) -> Option<f64> {
    let fractions = draw.mentions.fractions.iter().map(|(n, d)| Float::ratio(*n, *d));
    let mentioned: Vec<Float> = fractions.chain(draw.mentions.ints.iter().map(|n| Float::ratio(*n, 1))).collect();
    let x = draw.known(&mentioned, of)?.get();
    Some(match draw.rng.below(8) {
        0 => x - draw.known(&mentioned, of)?.get(),
        1 => x * draw.rng.between(2, 50) as f64,
        2..5 => x,
        5 => x.next_down(),
        6 => x.next_up(),
        _ => x + 1.0,
    })
}
