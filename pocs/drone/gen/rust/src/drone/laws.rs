//! Module `drone.laws`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Show};
use crate::machine::Machine;
use crate::rt::float::Float;
use crate::rt::interval::Interval;
use crate::rt::time::Time;

/// Type `drone.laws.Lean`, `drone/laws.slg:20`.
/// Checked against `Float[rad](-0.35..=0.35)` wherever a value of it is given.
pub type Lean = crate::units::FloatRad;

/// Type `drone.laws.Speed`, `drone/laws.slg:21`.
/// Checked against `Float[m/s](-6.0..=6.0)` wherever a value of it is given.
pub type Speed = crate::units::FloatMPerS;

/// Type `drone.laws.Climb`, `drone/laws.slg:22`.
/// Checked against `Float[m/s](-3.0..=3.0)` wherever a value of it is given.
pub type Climb = crate::units::FloatMPerS;

/// Record `drone.laws.Seen`, `drone/laws.slg:56`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Seen {
    pub x: crate::units::FloatM,
    pub z: crate::units::FloatM,
    pub lean: crate::units::FloatRad,
    pub vx: crate::units::FloatMPerS,
    pub vz: crate::units::FloatMPerS,
    pub turn: crate::units::FloatRadPerS,
}

impl Show for Seen {
    fn show(&self) -> String {
        rt::show::record(
            "Seen",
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

impl Seen {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(
        x: crate::units::FloatM,
        z: crate::units::FloatM,
        lean: crate::units::FloatRad,
        vx: crate::units::FloatMPerS,
        vz: crate::units::FloatMPerS,
        turn: crate::units::FloatRadPerS,
    ) -> R<Self> {
        rt::claim(crate::conform::float_with_unit_range_3(&x)?, "field `x`")?;
        rt::claim(crate::conform::float_with_unit_range_4(&z)?, "field `z`")?;
        rt::claim(crate::conform::float_with_unit_range_5(&lean)?, "field `lean`")?;
        rt::claim(crate::conform::float_with_unit_range_6(&vx)?, "field `vx`")?;
        rt::claim(crate::conform::float_with_unit_range_6(&vz)?, "field `vz`")?;
        rt::claim(crate::conform::float_with_unit_range_7(&turn)?, "field `turn`")?;
        Ok(Seen { x, z, lean, vx, vz, turn })
    }
}

/// Record `drone.laws.Learned`, `drone/laws.slg:65`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Learned {
    pub front: crate::units::FloatMKgPerS2,
    pub rear: crate::units::FloatMKgPerS2,
    pub along: crate::units::FloatMPerS2,
    pub up: crate::units::FloatMPerS2,
}

impl Show for Learned {
    fn show(&self) -> String {
        rt::show::record(
            "Learned",
            &[
                ("front", self.front.show()),
                ("rear", self.rear.show()),
                ("along", self.along.show()),
                ("up", self.up.show()),
            ],
        )
    }
}

impl Learned {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(
        front: crate::units::FloatMKgPerS2,
        rear: crate::units::FloatMKgPerS2,
        along: crate::units::FloatMPerS2,
        up: crate::units::FloatMPerS2,
    ) -> R<Self> {
        rt::claim(crate::conform::push(&front)?, "field `front`")?;
        rt::claim(crate::conform::push(&rear)?, "field `rear`")?;
        rt::claim(crate::conform::float_with_unit_range_8(&along)?, "field `along`")?;
        rt::claim(crate::conform::float_with_unit_range_8(&up)?, "field `up`")?;
        Ok(Learned { front, rear, along, up })
    }
}

/// Constant `drone.laws.CEILING`, `drone/laws.slg:18`.
pub const CEILING: crate::units::FloatM = crate::units::FloatM(Float::new(120.0));

/// Fn `drone.laws.midway`, `drone/laws.slg:24`.
pub fn midway(
    z: crate::units::FloatM,
    lean: crate::units::FloatRad,
    vx: crate::units::FloatMPerS,
    vz: crate::units::FloatMPerS,
    seed: Int,
) -> R<crate::drone::world::World> {
    rt::claim(crate::conform::lean(&lean)?, "argument `lean` of drone.laws.midway")?;
    rt::claim(crate::conform::speed(&vx)?, "argument `vx` of drone.laws.midway")?;
    rt::claim(crate::conform::climb(&vz)?, "argument `vz` of drone.laws.midway")?;
    crate::drone::world::World::new(
        crate::drone::body::Body::new(
            None,
            z,
            Some(lean),
            Some(vx),
            Some(vz),
            None,
            None,
        )?,
        Some(
            crate::drone::air::Air::new(Some(Opt::Some(seed)), None, None, None, None)?,
        ),
        None,
        None,
        None,
    )
}

/// Fn `drone.laws.asked`, `drone/laws.slg:67`.
pub fn asked(
    s: &Seen,
    l: &Learned,
) -> R<(crate::drone::body::Motors, crate::drone::pilot::Memory)> {
    crate::drone::pilot::pilot(
        &[
            crate::drone::pilot::Point {
                x: crate::units::FloatM(Float::new(0.0)),
                z: crate::units::FloatM(Float::new(10.0)),
            },
        ],
        &Opt::Some(crate::drone::pilot::Reading {
            x: s.x,
            z: s.z,
            lean: s.lean,
            vx: s.vx,
            vz: s.vz,
            turn: s.turn,
        }),
        Some(memory(l)?),
    )
}

/// Fn `drone.laws.memory`, `drone/laws.slg:73`.
pub fn memory(l: &Learned) -> R<crate::drone::pilot::Memory> {
    crate::drone::pilot::Memory::new(
        None,
        Some(crate::drone::body::Motors::new(l.front, l.rear)?),
        Some(l.along),
        Some(l.up),
    )
}

/// Fn `drone.laws.apart`, `drone/laws.slg:144`.
pub fn apart(
    both: &(crate::control::SampleWorld, crate::control::SampleWorld),
) -> R<crate::units::FloatM> {
    Ok({
        let one = &both.0;
        let other = &both.1;
        {
            let a: crate::drone::body::Body = one.plant.body.clone();
            let b: crate::drone::body::Body = other.plant.body.clone();
            crate::units::FloatM(
                (((a.x.0 - b.x.0) * (a.x.0 - b.x.0))
                    + ((a.z.0 - b.z.0) * (a.z.0 - b.z.0)))
                    .sqrt(),
            )
        }
    })
}

/// a motor that gives little is at no limit yet, so what the wind teaches there counts
///
/// Test `drone.laws.it_learns_while_a_motor_has_room`, `drone/laws.slg:89`.
pub fn it_learns_while_a_motor_has_room(_m: &mut Machine) -> R<()> {
    let above: Seen = Seen::new(
        crate::units::FloatM(Float::new(0.0)),
        crate::units::FloatM(Float::new(14.0)),
        crate::units::FloatRad(Float::new(0.0)),
        crate::units::FloatMPerS(Float::new(0.0)),
        crate::units::FloatMPerS(Float::new(0.0)),
        crate::units::FloatRadPerS(Float::new(0.0)),
    )?;
    let tmp1 = asked(
        &above,
        &Learned::new(
            crate::units::FloatMKgPerS2(Float::new(1.0)),
            crate::units::FloatMKgPerS2(Float::new(1.0)),
            crate::units::FloatMPerS2(Float::new(0.0)),
            crate::units::FloatMPerS2(Float::new(0.0)),
        )?,
    )?;
    {
        let ask = &tmp1.0;
        let next = &tmp1.1;
        {
            rt::assert(
                *ask
                    == crate::drone::body::Motors::new(
                        crate::units::FloatMKgPerS2(Float::new(0.25)),
                        crate::units::FloatMKgPerS2(Float::new(0.25)),
                    )?,
            )?;
            rt::assert(next.up < crate::units::FloatMPerS2(Float::new(0.0)))?;
        }
    };
    Ok(())
}

/// from rest to a height 2 m off: within 10 cm of it after a second and a half, and never past it by more than a twentieth
///
/// Test `drone.laws.reaches_a_new_height`, `drone/laws.slg:108`.
pub fn reaches_a_new_height(m: &mut Machine, by: crate::units::FloatM) -> R<()> {
    rt::digest::value("by", &by);
    let run: Vec<crate::control::SampleWorld> = crate::drone::flight::flight(
        m,
        &crate::drone::world::World::new(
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
            None,
        )?,
        &[
            crate::drone::pilot::Point {
                x: crate::units::FloatM(Float::new(0.0)),
                z: crate::units::FloatM((Float::new(10.0)) + by.0),
            },
        ],
        Time(3000000000_i128),
    )?;
    rt::assert(
        rt::list::all(
            &run,
            |it: &crate::control::SampleWorld| -> R<bool> {
                Ok(
                    it.at < Time(1500000000)
                        || {
                            let tmp_x1: crate::units::FloatM = crate::units::FloatM(
                                (Float::new(10.0)) + by.0,
                            );
                            Interval {
                                lo: crate::units::FloatM(tmp_x1.0 - (Float::new(0.1))),
                                hi: crate::units::FloatM(tmp_x1.0 + (Float::new(0.1))),
                                inclusive: true,
                            }
                        }
                            .has(&it.plant.body.z),
                )
            },
        )?,
    )?;
    rt::assert(
        rt::list::all(
            &run,
            |it: &crate::control::SampleWorld| -> R<bool> {
                Ok(
                    ((it.plant.body.z.0 - (Float::new(10.0))) / by.0)
                        <= Float::new(1.05e0),
                )
            },
        )?,
    )?;
    Ok(())
}

/// a steady wind is learned: after eight seconds in the strongest it stands within 15 cm of its place again
///
/// Test `drone.laws.holds_its_place`, `drone/laws.slg:116`.
pub fn holds_its_place(
    m: &mut Machine,
    along: crate::units::FloatMPerS,
    up: crate::units::FloatMPerS,
) -> R<()> {
    rt::digest::value("along", &along);
    rt::digest::value("up", &up);
    let wind: crate::drone::body::Wind = crate::drone::body::Wind::new(
        Some(along),
        Some(up),
    )?;
    let from: crate::drone::world::World = crate::drone::world::World::new(
        crate::drone::body::Body::new(
            None,
            crate::units::FloatM(Float::new(10.0)),
            None,
            None,
            None,
            None,
            None,
        )?,
        Some(
            crate::drone::air::Air::new(
                None,
                Some(wind.clone()),
                None,
                Some(wind.clone()),
                Some(wind.clone()),
            )?,
        ),
        None,
        None,
        None,
    )?;
    let end: crate::drone::body::Body = rt::list::last(
            &crate::drone::flight::flight(
                m,
                &from,
                &[
                    crate::drone::pilot::Point {
                        x: crate::units::FloatM(Float::new(0.0)),
                        z: crate::units::FloatM(Float::new(10.0)),
                    },
                ],
                Time(8000000000_i128),
            )?,
        )?
        .to_owned()
        .plant
        .body;
    rt::assert(
        (crate::units::FloatM(
            (Float::new(0.0)) - (Float::new(0.15)),
        )..=crate::units::FloatM((Float::new(0.0)) + (Float::new(0.15))))
            .contains(&end.x)
            && (crate::units::FloatM(
                (Float::new(10.0)) - (Float::new(0.05)),
            )..=crate::units::FloatM((Float::new(10.0)) + (Float::new(0.05))))
                .contains(&end.z),
    )?;
    Ok(())
}

/// whatever the plan says, and however it comes to be so low
///
/// Law `drone.laws.never_below_the_ground`, `drone/laws.slg:27`.
pub fn never_below_the_ground(
    m: &mut Machine,
    z: crate::units::FloatM,
    lean: crate::units::FloatRad,
    vx: crate::units::FloatMPerS,
    vz: crate::units::FloatMPerS,
    goal: crate::units::FloatM,
    seed: Int,
) -> R<bool> {
    rt::list::all(
        &crate::drone::flight::flight(
            m,
            &midway(z, lean, vx, vz, seed)?,
            &[
                crate::drone::pilot::Point {
                    x: crate::units::FloatM(Float::new(5.0)),
                    z: goal,
                },
            ],
            Time(1500000000),
        )?,
        |it: &crate::control::SampleWorld| -> R<bool> {
            Ok(it.plant.body.z > crate::units::FloatM(Float::new(0.0)))
        },
    )
}

/// Law `drone.laws.never_above_the_ceiling`, `drone/laws.slg:42`.
pub fn never_above_the_ceiling(
    m: &mut Machine,
    z: crate::units::FloatM,
    lean: crate::units::FloatRad,
    vx: crate::units::FloatMPerS,
    vz: crate::units::FloatMPerS,
    goal: crate::units::FloatM,
    seed: Int,
) -> R<bool> {
    rt::list::all(
        &crate::drone::flight::flight(
            m,
            &midway(z, lean, vx, vz, seed)?,
            &[
                crate::drone::pilot::Point {
                    x: crate::units::FloatM(Float::new(5.0)),
                    z: goal,
                },
            ],
            Time(1500000000),
        )?,
        |it: &crate::control::SampleWorld| -> R<bool> { Ok(it.plant.body.z < CEILING) },
    )
}

/// nobody asks a motor for more than it has, or to push backwards, even where the machine should never be
///
/// Law `drone.laws.within_what_the_motors_give`, `drone/laws.slg:76`.
pub fn within_what_the_motors_give(_m: &mut Machine, s: Seen, l: Learned) -> R<bool> {
    let tmp1 = asked(&s, &l)?;
    Ok({
        let ask = &tmp1.0;
        crate::units::FloatMKgPerS2(Float::new(0.0)) <= ask.front
            && ask.front <= crate::drone::body::MOST
            && crate::units::FloatMKgPerS2(Float::new(0.0)) <= ask.rear
            && ask.rear <= crate::drone::body::MOST
    })
}

/// what cannot be had is not wished for harder each time: nothing builds up while a motor is at its limit
///
/// Law `drone.laws.nothing_builds_up`, `drone/laws.slg:81`.
pub fn nothing_builds_up(_m: &mut Machine, s: Seen, l: Learned) -> R<bool> {
    let tmp1 = asked(&s, &l)?;
    Ok({
        let ask = &tmp1.0;
        let next = &tmp1.1;
        {
            let at_a_limit: bool = rt::list::any(
                &[ask.front, ask.rear],
                |&it: &crate::units::FloatMKgPerS2| -> R<bool> {
                    Ok(
                        it == crate::units::FloatMKgPerS2(Float::new(0.0))
                            || it == crate::drone::body::MOST,
                    )
                },
            )?;
            !at_a_limit || (next.along == l.along && next.up == l.up)
        }
    })
}

/// a second of the strongest gust, and two seconds later it is back: 10 cm in height, half a metre along
///
/// Law `drone.laws.back_after_a_gust`, `drone/laws.slg:100`.
pub fn back_after_a_gust(
    m: &mut Machine,
    along: crate::units::FloatMPerS,
    up: crate::units::FloatMPerS,
) -> R<bool> {
    {
        let gust: crate::drone::body::Wind = crate::drone::body::Wind::new(
            Some(along),
            Some(up),
        )?;
        let from: crate::drone::world::World = crate::drone::world::World::new(
            crate::drone::body::Body::new(
                None,
                crate::units::FloatM(Float::new(10.0)),
                None,
                None,
                None,
                None,
                None,
            )?,
            Some(
                crate::drone::air::Air::new(
                    None,
                    None,
                    Some(50),
                    Some(gust.clone()),
                    Some(gust.clone()),
                )?,
            ),
            None,
            None,
            None,
        )?;
        rt::list::all(
            &crate::drone::flight::flight(
                m,
                &from,
                &[
                    crate::drone::pilot::Point {
                        x: crate::units::FloatM(Float::new(0.0)),
                        z: crate::units::FloatM(Float::new(10.0)),
                    },
                ],
                Time(3300000000_i128),
            )?,
            |s: &crate::control::SampleWorld| -> R<bool> {
                Ok(
                    s.at < Time(3000000000_i128)
                        || ((crate::units::FloatM(
                            (Float::new(10.0)) - (Float::new(0.1)),
                        )..=crate::units::FloatM((Float::new(10.0)) + (Float::new(0.1))))
                            .contains(&s.plant.body.z)
                            && (crate::units::FloatM(
                                (Float::new(0.0)) - (Float::new(0.5)),
                            )..=crate::units::FloatM(
                                (Float::new(0.0)) + (Float::new(0.5)),
                            ))
                                .contains(&s.plant.body.x)),
                )
            },
        )
    }
}

/// without a reading the motors go on as asked, and the pilot is the same as before: the next period knows nothing of it
///
/// Law `drone.laws.a_lost_reading_is_over_with_its_period`, `drone/laws.slg:129`.
pub fn a_lost_reading_is_over_with_its_period(
    _m: &mut Machine,
    l: Learned,
    next: Int,
) -> R<bool> {
    Ok({
        let mut tmp1 = memory(&l)?;
        let tmp2 = next;
        tmp1.next = tmp2;
        let m_: crate::drone::pilot::Memory = tmp1;
        crate::drone::pilot::pilot(
            &[
                crate::drone::pilot::Point {
                    x: crate::units::FloatM(Float::new(0.0)),
                    z: crate::units::FloatM(Float::new(10.0)),
                },
            ],
            &Opt::None,
            Some(m_.clone()),
        )? == (m_.ask.clone(), m_.clone())
    })
}

/// one lost reading, but for the very first, moves the path by less than 5 cm in a second of any wind
///
/// Law `drone.laws.a_lost_reading_is_no_matter`, `drone/laws.slg:135`.
pub fn a_lost_reading_is_no_matter(
    m: &mut Machine,
    lean: crate::units::FloatRad,
    vx: crate::units::FloatMPerS,
    vz: crate::units::FloatMPerS,
    seed: Int,
    when: Int,
) -> R<bool> {
    Ok({
        let from: crate::drone::world::World = midway(
            crate::units::FloatM(Float::new(50.0)),
            lean,
            vx,
            vz,
            seed,
        )?;
        let plan: Vec<crate::drone::pilot::Point> = vec![
            crate::drone::pilot::Point {
                x: crate::units::FloatM(Float::new(5.0)),
                z: crate::units::FloatM(Float::new(52.0)),
            },
        ];
        let whole: Vec<crate::control::SampleWorld> = crate::drone::flight::flight(
            m,
            &from,
            &plan,
            Time(1000000000),
        )?;
        let mut tmp1 = from.clone();
        let tmp2 = Opt::Some(when);
        tmp1.lost = tmp2;
        let blind: Vec<crate::control::SampleWorld> = crate::drone::flight::flight(
            m,
            &tmp1,
            &plan,
            Time(1000000000),
        )?;
        rt::handled(
                rt::catch(|| rt::list::all(
                    &rt::list::zip(&whole, &blind)?,
                    |
                        both: &(crate::control::SampleWorld, crate::control::SampleWorld),
                    | -> R<bool> {
                        Ok(apart(both)? < crate::units::FloatM(Float::new(0.05)))
                    },
                )),
            )?
            .unwrap_or_default()
    })
}
