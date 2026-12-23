//! Module `control`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Fun, R, Show};
use crate::machine::Machine;
use crate::rt::time::Time;

/// a time that passes
///
/// Type `control.Period`, `control/contract.slg:4`.
/// Checked against `Time where self > 0s` wherever a value of it is given.
pub type Period = Time;

/// a plant at one sample of its run
///
/// Record `control.Sample[drone.world.World]`, `control/contract.slg:7`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SampleWorld {
    pub at: Time,
    pub plant: crate::drone::world::World,
}

impl Show for SampleWorld {
    fn show(&self) -> String {
        rt::show::record(
            "Sample",
            &[("at", self.at.show()), ("plant", self.plant.show())],
        )
    }
}

/// The claim `self > 0s`.
pub fn period_holds(self_: Time) -> R<bool> {
    Ok(self_ > Time(0))
}

/// a plant under its controller, sample by sample from the start to `span`: what the controller says at one holds until the next
///
/// Fn `control.simulate[drone.world.World, drone.pilot.Memory, drone.body.Motors, drone.body.Slope]`, `control/contract.slg:10`.
pub fn simulate_world_memory_motors_slope(
    m: &mut Machine,
    plant: &crate::drone::world::World,
    memory: &crate::drone::pilot::Memory,
    control: &Fun<
        Machine,
        (crate::drone::world::World, crate::drone::pilot::Memory),
        (crate::drone::body::Motors, crate::drone::pilot::Memory),
    >,
    act: &Fun<
        Machine,
        (crate::drone::world::World, crate::drone::body::Motors),
        crate::drone::world::World,
    >,
    slope: &Fun<Machine, (crate::drone::world::World,), crate::drone::body::Slope>,
    along: &Fun<
        Machine,
        (crate::drone::world::World, crate::drone::body::Slope, crate::units::FloatS),
        crate::drone::world::World,
    >,
    every: Time,
    span: Time,
) -> R<Vec<SampleWorld>> {
    rt::claim(
        crate::conform::period(&every)?,
        "argument `every` of control.simulate[drone.world.World, drone.pilot.Memory, drone.body.Motors, drone.body.Slope]",
    )?;
    let mut now: crate::drone::world::World = plant.to_owned();
    let mut kept: crate::drone::pilot::Memory = memory.to_owned();
    let mut run: Vec<SampleWorld> = vec![
        SampleWorld {
            at: Time(0),
            plant: plant.to_owned(),
        },
    ];
    let mut at: Time = every;
    while at <= span {
        rt::budget::turn()?;
        let tmp1 = control.call(m, (now.clone(), kept.clone()))?;
        {
            let out = &tmp1.0;
            let next = &tmp1.1;
            {
                let tmp4 = act.call(m, (now.clone(), out.to_owned()))?;
                now = crate::science::rk4_world_slope(m, &tmp4, slope, along, every)?;
                kept = next.to_owned();
            }
        };
        run.push(SampleWorld {
            at,
            plant: now.clone(),
        });
        at = Time(rt::int::add(at.0, every.0)?);
    }
    Ok(run)
}
