//! Module `hop.tests.runs`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, R, Range, Show};
use crate::machine::Machine;
use std::collections::BTreeSet;

/// Record `hop.tests.runs.Hold`, `hop/tests/runs.slg:8`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Hold {
    pub ticks: i64,
    pub keys: String,
}

impl Show for Hold {
    fn show(&self) -> String {
        rt::show::record(
            "Hold",
            &[("ticks", Int::from(self.ticks).show()), ("keys", self.keys.show())],
        )
    }
}

impl Hold {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(ticks: Int, keys: String) -> R<Self> {
        rt::claim(crate::conform::range_1_10000(&ticks)?, "field `ticks`")?;
        Ok(Hold {
            ticks: rt::word::fit::<i64>(ticks)?,
            keys,
        })
    }
}

/// run right, with four held jumps: the gap, the first gem, the step past the crawler, the gap with the second gem
///
/// Constant `hop.tests.runs.meadow_win`, `hop/tests/runs.slg:24`.
pub fn meadow_win() -> R<&'static Vec<Hold>> {
    static KEPT: std::sync::OnceLock<Vec<Hold>> = std::sync::OnceLock::new();
    rt::memo::once(
        &KEPT,
        || {
            Ok(
                vec![
                    Hold::new(75, String::from("R"))?,
                    Hold::new(20, String::from("RJ"))?,
                    Hold::new(41, String::from("R"))?,
                    Hold::new(20, String::from("RJ"))?,
                    Hold::new(35, String::from("R"))?,
                    Hold::new(20, String::from("RJ"))?,
                    Hold::new(23, String::from("R"))?,
                    Hold::new(20, String::from("RJ"))?,
                    Hold::new(62, String::from("R"))?,
                ],
            )
        },
    )
}

/// found by a search over pad scripts: wait for the mover, ride it, hop the gem, then the high ground
///
/// Constant `hop.tests.runs.ridge_win`, `hop/tests/runs.slg:31`.
pub fn ridge_win() -> R<&'static Vec<Hold>> {
    static KEPT: std::sync::OnceLock<Vec<Hold>> = std::sync::OnceLock::new();
    rt::memo::once(
        &KEPT,
        || {
            Ok(
                vec![
                    Hold::new(24, String::from("R"))?,
                    Hold::new(8, String::from("-"))?,
                    Hold::new(8, String::from("R"))?,
                    Hold::new(16, String::from("RJ"))?,
                    Hold::new(16, String::from("R"))?,
                    Hold::new(8, String::from("-"))?,
                    Hold::new(8, String::from("L"))?,
                    Hold::new(8, String::from("R"))?,
                    Hold::new(8, String::from("L"))?,
                    Hold::new(8, String::from("R"))?,
                    Hold::new(8, String::from("L"))?,
                    Hold::new(8, String::from("R"))?,
                    Hold::new(8, String::from("L"))?,
                    Hold::new(8, String::from("R"))?,
                    Hold::new(8, String::from("L"))?,
                    Hold::new(8, String::from("R"))?,
                    Hold::new(16, String::from("RJ"))?,
                    Hold::new(24, String::from("R"))?,
                    Hold::new(16, String::from("RJ"))?,
                    Hold::new(8, String::from("-"))?,
                    Hold::new(8, String::from("R"))?,
                    Hold::new(16, String::from("-"))?,
                    Hold::new(16, String::from("J"))?,
                    Hold::new(8, String::from("-"))?,
                    Hold::new(16, String::from("R"))?,
                    Hold::new(8, String::from("J"))?,
                    Hold::new(8, String::from("L"))?,
                    Hold::new(24, String::from("R"))?,
                    Hold::new(16, String::from("RJ"))?,
                    Hold::new(32, String::from("R"))?,
                    Hold::new(8, String::from("RJ"))?,
                    Hold::new(8, String::from("J"))?,
                    Hold::new(8, String::from("R"))?,
                    Hold::new(8, String::from("-"))?,
                    Hold::new(16, String::from("RJ"))?,
                    Hold::new(32, String::from("R"))?,
                    Hold::new(16, String::from("RJ"))?,
                    Hold::new(16, String::from("R"))?,
                    Hold::new(8, String::from("-"))?,
                    Hold::new(32, String::from("R"))?,
                    Hold::new(16, String::from("RJ"))?,
                    Hold::new(8, String::from("R"))?,
                ],
            )
        },
    )
}

/// one letter per Pad field, as the game vocabulary reads a script: L R F B J, or - for none
///
/// Fn `hop.tests.runs.pad_of`, `hop/tests/runs.slg:10`.
pub fn pad_of(keys: &str) -> R<crate::hop::model::Pad> {
    crate::hop::model::Pad::new(
        Some(keys.contains("L")),
        Some(keys.contains("R")),
        Some(keys.contains("F")),
        Some(keys.contains("B")),
        Some(keys.contains("J")),
    )
}

/// the meadow is winnable, with every gem, without losing a life
///
/// Test `hop.tests.runs.the_meadow_can_be_won`, `hop/tests/runs.slg:46`.
pub fn the_meadow_can_be_won(m: &mut Machine) -> R<()> {
    crate::hop::world::start(m, 1)?;
    for h in meadow_win()? {
        for _i in (Range {
            lo: 1,
            hi: Int::from(h.ticks),
            inclusive: true,
        })
            .list()?
        {
            crate::hop::world::step(m, &pad_of(&h.keys)?)?;
        }
    }
    rt::assert(m.world.mode == crate::hop::model::Mode::Won)?;
    rt::assert(m.world.taken == BTreeSet::from([1, 2, 3]))?;
    rt::assert(
        crate::hop::world::summary(m)? == "end 316 won gems 3/3 lives 3 at 4992,0,0",
    )?;
    Ok(())
}

/// the ridge is winnable too
///
/// Test `hop.tests.runs.the_ridge_can_be_won`, `hop/tests/runs.slg:57`.
pub fn the_ridge_can_be_won(m: &mut Machine) -> R<()> {
    crate::hop::world::start(m, 2)?;
    for h in ridge_win()? {
        for _i in (Range {
            lo: 1,
            hi: Int::from(h.ticks),
            inclusive: true,
        })
            .list()?
        {
            if m.world.mode == crate::hop::model::Mode::Playing {
                crate::hop::world::step(m, &pad_of(&h.keys)?)?;
            }
        }
    }
    rt::assert(m.world.mode == crate::hop::model::Mode::Won)?;
    rt::assert(m.world.taken == BTreeSet::from([1, 2, 3]))?;
    rt::assert(
        crate::hop::world::summary(m)? == "end 549 won gems 3/3 lives 3 at 6018,698,0",
    )?;
    Ok(())
}
