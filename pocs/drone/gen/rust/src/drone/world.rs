//! Module `drone.world`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Range, Show};
use crate::machine::Machine;
use crate::rt::float::Float;

/// Record `drone.world.World`, `drone/world.slg:12`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct World {
    pub body: crate::drone::body::Body,
    pub air: crate::drone::air::Air,
    pub ask: crate::drone::body::Motors,
    pub sample: Int,
    pub lost: Opt<Int>,
}

impl Show for World {
    fn show(&self) -> String {
        rt::show::record(
            "World",
            &[
                ("body", self.body.show()),
                ("air", self.air.show()),
                ("ask", self.ask.show()),
                ("sample", self.sample.show()),
                ("lost", self.lost.show()),
            ],
        )
    }
}

impl World {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(
        body: crate::drone::body::Body,
        air: Option<crate::drone::air::Air>,
        ask: Option<crate::drone::body::Motors>,
        sample: Option<Int>,
        lost: Option<Opt<Int>>,
    ) -> R<Self> {
        let air = match air {
            Some(x) => x,
            None => crate::drone::air::Air::new(None, None, None, None, None)?,
        };
        let ask = match ask {
            Some(x) => x,
            None => crate::drone::body::hover()?.to_owned(),
        };
        let sample = sample.unwrap_or_default();
        let lost = lost.unwrap_or_default();
        Ok(World {
            body,
            air,
            ask,
            sample,
            lost,
        })
    }
}

/// Fn `drone.world.seen`, `drone/world.slg:20`.
pub fn seen(w: &World) -> R<Opt<crate::drone::pilot::Reading>> {
    let b: crate::drone::body::Body = w.body.clone();
    let r: crate::drone::pilot::Reading = crate::drone::pilot::Reading {
        x: b.x,
        z: b.z,
        lean: b.lean,
        vx: b.vx,
        vz: b.vz,
        turn: b.turn,
    };
    Ok(if w.lost == Opt::Some(w.sample) { Opt::None } else { Opt::Some(r) })
}

/// the motors are asked, and the air goes on
///
/// Fn `drone.world.asked`, `drone/world.slg:26`.
pub fn asked(w: &World, ask: &crate::drone::body::Motors) -> R<World> {
    let mut tmp1 = w.to_owned();
    let tmp2 = ask.to_owned();
    tmp1.ask = tmp2;
    let tmp3 = crate::drone::air::blown(&w.air)?;
    tmp1.air = tmp3;
    let tmp4 = rt::int::add(w.sample, 1)?;
    tmp1.sample = tmp4;
    Ok(tmp1)
}

/// Fn `drone.world.sloped`, `drone/world.slg:30`.
pub fn sloped(w: &World) -> R<crate::drone::body::Slope> {
    crate::drone::body::slope(&w.body, &w.ask, Some(w.air.now.clone()), None)
}

/// Fn `drone.world.carried`, `drone/world.slg:32`.
pub fn carried(
    w: &World,
    d: &crate::drone::body::Slope,
    dt: crate::units::FloatS,
) -> R<World> {
    let mut tmp1 = w.to_owned();
    let tmp2 = crate::drone::body::along(&w.body, d, dt)?;
    tmp1.body = tmp2;
    Ok(tmp1)
}

/// the reading that is lost is the one named, and no other: a law about a lost reading says nothing when none is
///
/// Test `drone.world.one_reading_is_lost`, `drone/world.slg:35`.
pub fn one_reading_is_lost(_m: &mut Machine) -> R<()> {
    let mut w: World = World::new(
        crate::drone::body::Body::new(
            None,
            crate::units::FloatM(Float::new(10.0)),
            None,
            None,
            None,
            None,
            None,
        )?,
        None,
        None,
        None,
        Some(Opt::Some(2)),
    )?;
    let mut there: Vec<bool> = Vec::<bool>::new();
    for _ in (Range {
        lo: 0,
        hi: 4,
        inclusive: true,
    })
        .list()?
    {
        there.push(seen(&w)? != Opt::None);
        w = asked(&w, crate::drone::body::hover()?)?;
    }
    rt::assert(there == vec![true, true, false, true, true])?;
    Ok(())
}
