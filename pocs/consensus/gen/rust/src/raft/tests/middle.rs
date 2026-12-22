//! Module `raft.tests.middle`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, R, Show};
use crate::machine::Machine;

/// Record `raft.tests.middle.Step`, `raft/tests/middle.slg:11`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Step {
    pub what: crate::raft::cluster::Move,
    pub arrivals: Vec<Int>,
}

impl Show for Step {
    fn show(&self) -> String {
        rt::show::record(
            "Step",
            &[("what", self.what.show()), ("arrivals", self.arrivals.show())],
        )
    }
}

impl Step {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(what: crate::raft::cluster::Move, arrivals: Vec<Int>) -> R<Self> {
        rt::claim(crate::conform::list_pick(&arrivals)?, "field `arrivals`")?;
        Ok(Step { what, arrivals })
    }
}

/// Fn `raft.tests.middle.moves`, `raft/tests/middle.slg:13`.
pub fn moves(steps: Vec<Vec<Step>>) -> R<Vec<crate::raft::cluster::Move>> {
    rt::list::flat_map(
        &steps,
        |some: Vec<Step>| -> R<Vec<crate::raft::cluster::Move>> {
            rt::list::flat_map(
                &some,
                |s: Step| -> R<Vec<crate::raft::cluster::Move>> {
                    Ok(
                        rt::list::concat(
                            &[s.what.clone()],
                            &rt::list::map(
                                &s.arrivals,
                                |n: Int| -> R<crate::raft::cluster::Move> {
                                    crate::raft::cluster::Move::new_deliver(n, false)
                                },
                            )?,
                        ),
                    )
                },
            )
        },
    )
}

/// figure 3, asked after every move
///
/// Fn `raft.tests.middle.holds`, `raft/tests/middle.slg:16`.
pub fn holds(from: crate::raft::cluster::World, steps: Vec<Vec<Step>>) -> R<bool> {
    let mut now: crate::raft::cluster::World = from.clone();
    for r#move in moves(steps.clone())? {
        let next: crate::raft::cluster::World = crate::raft::cluster::after(
            now.clone(),
            r#move.clone(),
        )?;
        if !(crate::raft::laws::leaders_only_append(now.clone(), next.clone())?
            && crate::raft::laws::agreed(next.clone())?)
        {
            return Ok(false);
        }
        now = next.clone();
    }
    Ok(true)
}

/// Test `raft.tests.middle.figure_3_from_the_middle_of_figure_8`, `raft/tests/middle.slg:27`.
pub fn figure_3_from_the_middle_of_figure_8(
    _m: &mut Machine,
    steps: Vec<Vec<Step>>,
) -> R<()> {
    rt::digest::value("steps", &steps);
    rt::assert(holds(crate::raft::tests::histories::figure_8_c()?, steps.clone())?)?;
    Ok(())
}

/// S2 tries to remove S1, S3 hears whatever it says, and S1 stands for election again
///
/// Test `raft.tests.middle.figure_3_from_two_leaders_apart`, `raft/tests/middle.slg:31`.
pub fn figure_3_from_two_leaders_apart(
    _m: &mut Machine,
    steps: Vec<Vec<Step>>,
) -> R<()> {
    rt::digest::value("steps", &steps);
    let tried: crate::raft::cluster::World = crate::raft::cluster::after(
        crate::raft::tests::histories::two_leaders_apart()?,
        crate::raft::cluster::Move::new_change(2, 1)?,
    )?;
    let back: crate::raft::cluster::World = crate::raft::cluster::after(
        crate::raft::tests::histories::talk(tried.clone(), 2, 3)?,
        crate::raft::cluster::Move::new_time_out(1)?,
    )?;
    rt::assert(holds(back.clone(), steps.clone())?)?;
    Ok(())
}
