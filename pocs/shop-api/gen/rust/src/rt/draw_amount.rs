//! Draws of decimals and money: of so many digits after the point, in units of the last one, or a fraction that nobody has
//! rounded. `of` gives the amounts that were seen.

use super::draw::{Draw, Near, Of};
use super::exact::{self, Exact};
use super::program::Program;
use super::rounding::Rounding;
use super::{Int, R};

impl Near for Exact {
    fn less(self, by: Exact) -> Option<Exact> {
        exact::sub(self, by).ok()
    }

    fn more(self, by: Exact) -> Option<Exact> {
        exact::add(self, by).ok()
    }

    fn times(self, n: Int) -> Option<Exact> {
        exact::mul(self, exact::of(n, 0).ok()?).ok()
    }
}

/// None, a few, one near a known amount, one below zero, or one of any magnitude.
pub fn units<P: Program>(draw: &mut Draw<'_, P>, of: Of<P, Exact>, digits: u32) -> Int {
    match draw.rng.below(16) {
        0..2 => 0,
        2..9 => near_units(draw, of, digits).unwrap_or_else(|| few_units(draw, digits)),
        9..13 => few_units(draw, digits),
        13 => -few_units(draw, digits),
        _ => draw.magnitude(),
    }
}

/// One of `lo..=hi`.
pub fn between<P: Program>(draw: &mut Draw<'_, P>, of: Of<P, Exact>, digits: u32, lo: Int, hi: Int) -> Int {
    draw.range_near(lo, hi, |draw| near_units(draw, of, digits))
}

/// None, one of a few digits, one near a known amount, a small share, or one of any magnitude.
pub fn fraction<P: Program>(draw: &mut Draw<'_, P>, of: Of<P, Exact>) -> R<Exact> {
    match draw.rng.below(16) {
        0..2 => Ok(exact::ZERO),
        2..9 => {
            let near = exact::of(1, 2).ok().and_then(|cent| near(draw, of, cent));
            near.map_or_else(|| few(draw), Ok)
        }
        9..12 => few(draw),
        12 => exact::neg(few(draw)?),
        13..15 => exact::ratio(draw.rng.between(-20, 20), draw.rng.between(1, 12)),
        _ => {
            let n = draw.magnitude();
            tens(draw, n)
        }
    }
}

/// What the program writes with a point, then its whole numbers: any of them may be an amount.
fn near<P: Program>(draw: &mut Draw<'_, P>, of: Of<P, Exact>, step: Exact) -> Option<Exact> {
    let fractions = draw.mentions.fractions.iter().map(|(n, d)| exact::ratio(*n, *d));
    let mentioned: Vec<Exact> =
        fractions.chain(draw.mentions.ints.iter().map(|n| exact::of(*n, 0))).flatten().collect();
    draw.near(&mentioned, of, step)
}

/// Near a known amount, cut downwards.
fn near_units<P: Program>(draw: &mut Draw<'_, P>, of: Of<P, Exact>, digits: u32) -> Option<Int> {
    let last = exact::of(1, digits).ok()?;
    exact::round(near(draw, of, last)?, digits, Rounding::Floor).ok()
}

/// One to a hundred of the last digit, or of a whole.
fn few_units<P: Program>(draw: &mut Draw<'_, P>, digits: u32) -> Int {
    let n = draw.rng.between(1, 100);
    if draw.rng.chance(1, 2) { n * 10i128.pow(digits.min(30)) } else { n }
}

/// One to a hundred, with up to three digits after the point.
fn few<P: Program>(draw: &mut Draw<'_, P>) -> R<Exact> {
    let n = draw.rng.between(1, 100);
    tens(draw, n)
}

/// `n` with up to three of its digits after the point.
fn tens<P: Program>(draw: &mut Draw<'_, P>, n: Int) -> R<Exact> {
    exact::of(n, [0, 1, 2, 3][draw.rng.count(4)])
}
