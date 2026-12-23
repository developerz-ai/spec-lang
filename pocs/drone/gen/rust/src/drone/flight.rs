//! Module `drone.flight`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Fun, Int, Opt, R};
use crate::machine::Machine;
use crate::rt::float::Float;
use crate::rt::time::Time;

/// Constant `drone.flight.ELSEWHERE`, `drone/flight.slg:28`.
pub fn elsewhere() -> R<
    &'static Vec<(Int, crate::units::FloatM, crate::units::FloatM)>,
> {
    static KEPT: std::sync::OnceLock<
        Vec<(Int, crate::units::FloatM, crate::units::FloatM)>,
    > = std::sync::OnceLock::new();
    rt::memo::once(
        &KEPT,
        || {
            Ok(
                vec![
                    (
                        3,
                        crate::units::FloatM(Float::new(5.689925840515186)),
                        crate::units::FloatM(Float::new(9.978937041598757)),
                    ),
                    (
                        6,
                        crate::units::FloatM(Float::new(20.03286101475721)),
                        crate::units::FloatM(Float::new(10.139270531892704)),
                    ),
                    (
                        9,
                        crate::units::FloatM(Float::new(20.118400000693295)),
                        crate::units::FloatM(Float::new(18.57986604985434)),
                    ),
                    (
                        12,
                        crate::units::FloatM(Float::new(17.73955255907609)),
                        crate::units::FloatM(Float::new(14.642383959712374)),
                    ),
                    (
                        18,
                        crate::units::FloatM(-(Float::new(0.3019333393538033))),
                        crate::units::FloatM(Float::new(11.981987238512113)),
                    ),
                ],
            )
        },
    )
}

/// Fn `drone.flight.flight`, `drone/flight.slg:14`.
pub fn flight(
    m: &mut Machine,
    from: &crate::drone::world::World,
    plan: &[crate::drone::pilot::Point],
    span: Time,
) -> R<Vec<crate::control::SampleWorld>> {
    crate::control::simulate_world_memory_motors_slope(
        m,
        from,
        &crate::drone::pilot::Memory::new(None, None, None, None)?,
        &{
            let plan = plan.to_owned();
            Fun::new(move |
                _m: &mut crate::machine::Machine,
                (w, m_): (crate::drone::world::World, crate::drone::pilot::Memory),
            | -> R<(crate::drone::body::Motors, crate::drone::pilot::Memory)> {
                crate::drone::pilot::pilot(
                    &plan,
                    &crate::drone::world::seen(&w)?,
                    Some(m_),
                )
            })
        },
        &Fun::new(move |
            _m: &mut crate::machine::Machine,
            (w, ask): (crate::drone::world::World, crate::drone::body::Motors),
        | -> R<crate::drone::world::World> { crate::drone::world::asked(&w, &ask) }),
        &Fun::new(move |
            _m: &mut crate::machine::Machine,
            (w,): (crate::drone::world::World,),
        | -> R<crate::drone::body::Slope> { crate::drone::world::sloped(&w) }),
        &Fun::new(move |
            _m: &mut crate::machine::Machine,
            (
                w,
                d,
                dt,
            ): (
                crate::drone::world::World,
                crate::drone::body::Slope,
                crate::units::FloatS,
            ),
        | -> R<crate::drone::world::World> { crate::drone::world::carried(&w, &d, dt) }),
        crate::drone::pilot::PILOT_PERIOD,
        span,
    )
}

/// Test `drone.flight.as_another_program_flies_it`, `drone/flight.slg:36`.
pub fn as_another_program_flies_it(m: &mut Machine) -> R<()> {
    let plan: Vec<crate::drone::pilot::Point> = vec![
        crate::drone::pilot::Point {
            x: crate::units::FloatM(Float::new(0.0)),
            z: crate::units::FloatM(Float::new(10.0)),
        },
        crate::drone::pilot::Point {
            x: crate::units::FloatM(Float::new(20.0)),
            z: crate::units::FloatM(Float::new(10.0)),
        },
        crate::drone::pilot::Point {
            x: crate::units::FloatM(Float::new(20.0)),
            z: crate::units::FloatM(Float::new(20.0)),
        },
        crate::drone::pilot::Point {
            x: crate::units::FloatM(Float::new(0.0)),
            z: crate::units::FloatM(Float::new(12.0)),
        },
    ];
    let run: Vec<crate::control::SampleWorld> = flight(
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
            Some(
                crate::drone::air::Air::new(Some(Opt::Some(7)), None, None, None, None)?,
            ),
            None,
            None,
            None,
        )?,
        &plan,
        Time(18000000000_i128),
    )?;
    for &there in elsewhere()? {
        {
            let second = &there.0;
            let x = &there.1;
            let z = &there.2;
            {
                let here: crate::drone::body::Body = rt::list::at(&run, 50 * *second)?
                    .plant
                    .body
                    .clone();
                rt::assert(
                    (crate::units::FloatM(
                        x.0 - (Float::new(1.1e-5)),
                    )..=crate::units::FloatM(x.0 + (Float::new(1.1e-5))))
                        .contains(&here.x)
                        && (crate::units::FloatM(
                            z.0 - (Float::new(1.1e-5)),
                        )..=crate::units::FloatM(z.0 + (Float::new(1.1e-5))))
                            .contains(&here.z),
                )?;
            }
        };
    }
    Ok(())
}
