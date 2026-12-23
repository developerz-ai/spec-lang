//! Module `drone.pilot`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Show};
use crate::machine::Machine;
use crate::rt::float::Float;
use crate::rt::time::Time;

/// Record `drone.pilot.Point`, `drone/pilot.slg:13`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Point {
    pub x: crate::units::FloatM,
    pub z: crate::units::FloatM,
}

impl Show for Point {
    fn show(&self) -> String {
        rt::show::record("Point", &[("x", self.x.show()), ("z", self.z.show())])
    }
}

/// what the sensors say, once a period
///
/// Record `drone.pilot.Reading`, `drone/pilot.slg:15`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Reading {
    pub x: crate::units::FloatM,
    pub z: crate::units::FloatM,
    pub lean: crate::units::FloatRad,
    pub vx: crate::units::FloatMPerS,
    pub vz: crate::units::FloatMPerS,
    pub turn: crate::units::FloatRadPerS,
}

impl Show for Reading {
    fn show(&self) -> String {
        rt::show::record(
            "Reading",
            &[
                ("x", self.x.show()),
                ("z", self.z.show()),
                ("lean", self.lean.show()),
                ("vx", self.vx.show()),
                ("vz", self.vz.show()),
                ("turn", self.turn.show()),
            ],
        )
    }
}

/// which point it flies to, what it last asked of the motors, and the steady push that the wind has taught it
///
/// Record `drone.pilot.Memory`, `drone/pilot.slg:25`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Memory {
    pub next: Int,
    pub ask: crate::drone::body::Motors,
    pub along: crate::units::FloatMPerS2,
    pub up: crate::units::FloatMPerS2,
}

impl Show for Memory {
    fn show(&self) -> String {
        rt::show::record(
            "Memory",
            &[
                ("next", self.next.show()),
                ("ask", self.ask.show()),
                ("along", self.along.show()),
                ("up", self.up.show()),
            ],
        )
    }
}

impl Memory {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(
        next: Option<Int>,
        ask: Option<crate::drone::body::Motors>,
        along: Option<crate::units::FloatMPerS2>,
        up: Option<crate::units::FloatMPerS2>,
    ) -> R<Self> {
        let next = next.unwrap_or_default();
        let ask = match ask {
            Some(x) => x,
            None => crate::drone::body::hover()?.to_owned(),
        };
        let along = match along {
            Some(x) => x,
            None => crate::units::FloatMPerS2(Float::new(0.0)),
        };
        let up = match up {
            Some(x) => x,
            None => crate::units::FloatMPerS2(Float::new(0.0)),
        };
        Ok(Memory { next, ask, along, up })
    }
}

/// no plan leads lower or higher than this, so that a gust has room before the ground and the ceiling
///
/// Constant `drone.pilot.LOWEST`, `drone/pilot.slg:33`.
pub const LOWEST: crate::units::FloatM = crate::units::FloatM(Float::new(2.0));

/// Constant `drone.pilot.HIGHEST`, `drone/pilot.slg:36`.
pub const HIGHEST: crate::units::FloatM = crate::units::FloatM(Float::new(118.0));

/// a point is reached when it is this near
///
/// Constant `drone.pilot.NEAR`, `drone/pilot.slg:38`.
pub const NEAR: crate::units::FloatM = crate::units::FloatM(Float::new(0.5));

/// Constant `drone.pilot.FAST`, `drone/pilot.slg:41`.
pub const FAST: crate::units::FloatMPerS = crate::units::FloatMPerS(Float::new(6.0));

/// Constant `drone.pilot.CLIMB`, `drone/pilot.slg:42`.
pub const CLIMB: crate::units::FloatMPerS = crate::units::FloatMPerS(Float::new(3.0));

/// it never means to lean more than this, some 20 degrees
///
/// Constant `drone.pilot.LEAN`, `drone/pilot.slg:44`.
pub const LEAN: crate::units::FloatRad = crate::units::FloatRad(Float::new(0.35));

/// Constant `drone.pilot.Pilot.period`, `drone/pilot.slg:47`.
pub const PILOT_PERIOD: Time = Time(20000000);

/// a lost reading leaves the motors and the memory as they were: the next one finds the pilot as if nothing had been
///
/// Fn `drone.pilot.Pilot`, `drone/pilot.slg:47`.
pub fn pilot(
    plan: &[Point],
    seen: &Opt<Reading>,
    m_: Option<Memory>,
) -> R<(crate::drone::body::Motors, Memory)> {
    let m_ = match m_ {
        Some(x) => x,
        None => Memory::new(None, None, None, None)?,
    };
    Ok(
        match seen {
            Opt::None => (m_.ask.clone(), m_),
            Opt::Some(r) => {
                let next: Int = if rt::int::add(m_.next, 1)? < rt::int::count(plan.len())
                    && is_near(r, &aim(plan, m_.next)?)?
                {
                    rt::int::add(m_.next, 1)?
                } else {
                    m_.next
                };
                let tmp4 = aim(plan, next)?;
                let mut tmp2 = m_;
                let tmp3 = next;
                tmp2.next = tmp3;
                steer(r, &tmp4, &tmp2)?
            }
        },
    )
}

/// the point of the plan, no lower and no higher than it may fly
///
/// Fn `drone.pilot.aim`, `drone/pilot.slg:61`.
pub fn aim(plan: &[Point], n: Int) -> R<Point> {
    let p: Point = match rt::list::get(plan, n) {
        Opt::Some(x) => x,
        Opt::None => {
            Point {
                x: crate::units::FloatM(Float::new(0.0)),
                z: LOWEST,
            }
        }
    };
    let mut tmp1 = p.clone();
    let tmp2 = crate::units::FloatM(rt::clamp(p.z.0, LOWEST.0, HIGHEST.0)?);
    tmp1.z = tmp2;
    Ok(tmp1)
}

/// Fn `drone.pilot.is_near`, `drone/pilot.slg:67`.
pub fn is_near(r: &Reading, p: &Point) -> R<bool> {
    let dx: crate::units::FloatM = crate::units::FloatM(p.x.0 - r.x.0);
    let dz: crate::units::FloatM = crate::units::FloatM(p.z.0 - r.z.0);
    Ok(
        crate::units::FloatM2((dx.0 * dx.0) + (dz.0 * dz.0))
            <= crate::units::FloatM2(NEAR.0 * NEAR.0),
    )
}

/// Fn `drone.pilot.steer`, `drone/pilot.slg:73`.
pub fn steer(
    r: &Reading,
    to: &Point,
    m_: &Memory,
) -> R<(crate::drone::body::Motors, Memory)> {
    let dt: Time = PILOT_PERIOD;
    let off_x: crate::units::FloatMPerS = crate::units::FloatMPerS(
        (rt::clamp((to.x.0 - r.x.0) * (Float::new(1.0)), -FAST.0, FAST.0)?) - r.vx.0,
    );
    let off_z: crate::units::FloatMPerS = crate::units::FloatMPerS(
        (rt::clamp((to.z.0 - r.z.0) * (Float::new(1.6)), -CLIMB.0, CLIMB.0)?) - r.vz.0,
    );
    let wish: crate::units::FloatRad = crate::units::FloatRad(
        (((off_x.0 * (Float::new(1.8))) + m_.along.0) / crate::drone::body::GRAVITY.0)
            * (Float::new(1.0)),
    );
    let lean: crate::units::FloatRad = crate::units::FloatRad(
        rt::clamp(wish.0, -LEAN.0, LEAN.0)?,
    );
    let lift: crate::units::FloatMKgPerS2 = crate::units::FloatMKgPerS2(
        rt::clamp(
            (((crate::drone::body::GRAVITY.0 + (off_z.0 * (Float::new(3.2)))) + m_.up.0)
                * crate::drone::body::MASS.0) / crate::science::cos(r.lean)?,
            Float::new(0.5),
            Float::new(2.0) * crate::drone::body::MOST.0,
        )?,
    );
    let twist: crate::units::FloatMKgPerS2 = crate::units::FloatMKgPerS2(
        (((((lean.0 - r.lean.0) * (Float::new(80.0))) - (r.turn.0 * (Float::new(14.0))))
            * crate::drone::body::INERTIA.0) / crate::drone::body::ARM.0)
            / (Float::new(1.0)),
    );
    let front: crate::units::FloatMKgPerS2 = crate::units::FloatMKgPerS2(
        (lift.0 - twist.0) / Float::new(2.0),
    );
    let rear: crate::units::FloatMKgPerS2 = crate::units::FloatMKgPerS2(
        (lift.0 + twist.0) / Float::new(2.0),
    );
    let ask: crate::drone::body::Motors = crate::drone::body::Motors::new(
        crate::units::FloatMKgPerS2(
            rt::clamp(front.0, Float::new(0.0), crate::drone::body::MOST.0)?,
        ),
        crate::units::FloatMKgPerS2(
            rt::clamp(rear.0, Float::new(0.0), crate::drone::body::MOST.0)?,
        ),
    )?;
    let free: bool = crate::units::FloatMKgPerS2(Float::new(0.0)) < front
        && front < crate::drone::body::MOST
        && crate::units::FloatMKgPerS2(Float::new(0.0)) < rear
        && rear < crate::drone::body::MOST && lean == wish;
    let along: crate::units::FloatMPerS2 = if free {
        crate::units::FloatMPerS2(
            m_.along.0
                + ((off_x.0 * (Float::new(0.6))) * (Float::ratio(dt.0, 1000000000))),
        )
    } else {
        m_.along
    };
    let up: crate::units::FloatMPerS2 = if free {
        crate::units::FloatMPerS2(
            m_.up.0 + ((off_z.0 * (Float::new(1.6))) * (Float::ratio(dt.0, 1000000000))),
        )
    } else {
        m_.up
    };
    let tmp5 = ask.clone();
    let mut tmp1 = m_.to_owned();
    let tmp2 = ask;
    tmp1.ask = tmp2;
    let tmp3 = along;
    tmp1.along = tmp3;
    let tmp4 = up;
    tmp1.up = tmp4;
    Ok((tmp5, tmp1))
}

/// Rule `drone.pilot.Pilot.keep_m`, `drone/pilot.slg:47`.
///
/// One atomic step: nothing can end it after its first write.
pub fn pilot_keep_m_ends(m: &mut Machine, next: &Memory) -> R<()> {
    m.set_pilot_kept_m(next.to_owned());
    Ok(())
}

/// Rule `drone.pilot.Pilot.done`, `drone/pilot.slg:47`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn pilot_done_ends(
    m: &mut Machine,
    answer: &(crate::drone::body::Motors, Memory),
) -> R<(crate::drone::body::Motors, Memory)> {
    rt::undo::atomic(
        m,
        |m| {
            Ok({
                let next = &answer.1;
                {
                    let _kept: Vec<()> = vec![pilot_keep_m_ends(m, next)?];
                    answer.to_owned()
                }
            })
        },
    )
}

/// one sample, as a platform asks for it once a period: what it remembers is kept until the next
///
/// Rule `drone.pilot.Pilot.sample`, `drone/pilot.slg:47`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn pilot_sample_ends(
    m: &mut Machine,
    plan: &[Point],
    seen: &Opt<Reading>,
) -> R<(crate::drone::body::Motors, Memory)> {
    rt::undo::atomic(
        m,
        |m| {
            let tmp1 = pilot(plan, seen, Some(m.world.pilot_kept_m.clone()))?;
            pilot_done_ends(m, &tmp1)
        },
    )
}
