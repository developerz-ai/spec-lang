//! Module `drone.log`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Fun, Int, Opt, R, Range, Show};
use crate::machine::Machine;
use crate::rt::float::Float;
use crate::rt::rounding::Rounding;
use crate::rt::time::Time;

/// ten lines a second
///
/// Constant `drone.log.EACH`, `drone/log.slg:15`.
pub const EACH: Int = 5;

/// Fn `drone.log.flown`, `drone/log.slg:32`.
pub fn flown(
    m: &mut Machine,
    points: &[crate::drone::pilot::Point],
    seed: &Opt<Int>,
) -> R<Vec<crate::control::SampleWorld>> {
    let from: crate::drone::pilot::Point = crate::drone::pilot::aim(points, 0)?;
    let start: crate::drone::world::World = crate::drone::world::World::new(
        crate::drone::body::Body::new(
            Some(from.x),
            from.z,
            None,
            None,
            None,
            None,
            None,
        )?,
        Some(
            crate::drone::air::Air::new(Some(seed.to_owned()), None, None, None, None)?,
        ),
        None,
        None,
        None,
    )?;
    crate::drone::flight::flight(m, &start, points, enough(points)?)
}

/// Fn `drone.log.line`, `drone/log.slg:38`.
pub fn line(s: &crate::control::SampleWorld) -> R<String> {
    let b: crate::drone::body::Body = s.plant.body.clone();
    let w: crate::drone::body::Wind = s.plant.air.now.clone();
    let moves: String = format!(
        "{} {} {} {} {}",
        (b.x.0 / (Float::new(1.0))).show(),
        (b.z.0 / (Float::new(1.0))).show(),
        (b.lean.0 / (Float::new(1.0))).show(),
        (b.push.front.0 / (Float::new(1.0))).show(),
        (b.push.rear.0 / (Float::new(1.0))).show(),
    );
    Ok(
        format!(
            "{} {} {} {}",
            Float::ratio(s.at.0, 1000000000).show(),
            moves,
            (w.along.0 / (Float::new(1.0))).show(),
            (w.up.0 / (Float::new(1.0))).show(),
        ),
    )
}

/// whole seconds for each way at a good half of the highest speeds, and four more
///
/// Fn `drone.log.enough`, `drone/log.slg:45`.
pub fn enough(points: &[crate::drone::pilot::Point]) -> R<Time> {
    let mut seconds: Int = 0;
    for n in (Range {
        lo: 1,
        hi: rt::int::count(points.len()),
        inclusive: false,
    })
        .list()?
    {
        let a: crate::drone::pilot::Point = crate::drone::pilot::aim(points, n - 1)?;
        let b: crate::drone::pilot::Point = crate::drone::pilot::aim(points, n)?;
        let long: Float = (((b.x.0 - a.x.0).abs()) / (Float::new(3.5)))
            + (((b.z.0 - a.z.0).abs()) / (Float::new(2.0)));
        seconds = rt::int::add(
            rt::int::add(seconds, 4)?,
            rt::handled(long.round(Rounding::Ceil))?.unwrap_or_default(),
        )?;
    }
    Ok(Time(rt::int::mul(seconds, 1000000000)?))
}

/// how many points it came near to, in their order
///
/// Fn `drone.log.passed`, `drone/log.slg:57`.
pub fn passed(
    run: &[crate::control::SampleWorld],
    points: &[crate::drone::pilot::Point],
) -> R<Int> {
    let mut next: Int = 0;
    for s in run {
        let p: crate::drone::pilot::Point = crate::drone::pilot::aim(points, next)?;
        let dx: crate::units::FloatM = crate::units::FloatM(s.plant.body.x.0 - p.x.0);
        let dz: crate::units::FloatM = crate::units::FloatM(s.plant.body.z.0 - p.z.0);
        if next < rt::int::count(points.len())
            && crate::units::FloatM2((dx.0 * dx.0) + (dz.0 * dz.0))
                <= crate::units::FloatM2(
                    crate::drone::pilot::NEAR.0 * crate::drone::pilot::NEAR.0,
                )
        {
            next += 1;
        }
    }
    Ok(next)
}

/// hovers at the first point, flies through the others in their order, and says ten times a second where it is
///
/// Rule `drone.log.fly`, `drone/log.slg:18`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn fly(m: &mut Machine, points: &str, wind: Option<Opt<Int>>) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            let wind = wind.unwrap_or_default();
            rt::claim(
                crate::conform::option_seed(&wind)?,
                "argument `wind` of drone.log.fly",
            )?;
            let way: Vec<crate::drone::pilot::Point> = crate::drone::plan::read(points)?;
            let run: Vec<crate::control::SampleWorld> = flown(m, &way, &wind)?;
            crate::machine::out_line(
                m,
                String::from(
                    "# seconds, metres along and up, lean in radians, newtons of the front and rear motor, wind along and up in m/s",
                ),
            )?;
            for n in (Range {
                lo: 0,
                hi: rt::int::count(run.len()),
                inclusive: false,
            })
                .list()?
            {
                if rt::int::modulo(n, EACH)? == 0 {
                    crate::machine::out_line(m, line(rt::list::at(&run, n)?)?)?;
                }
            }
            crate::machine::out_line(
                m,
                format!(
                    "# {} of {} points",
                    passed(&run, &way)?.show(),
                    rt::int::count(way.len()).show(),
                ),
            )?;
            Ok(())
        },
    )
}

/// Test `drone.log.what_a_flight_says`, `drone/log.slg:69`.
pub fn what_a_flight_says(m: &mut Machine) -> R<()> {
    fly(m, "0,10 5,10", None)?;
    let lines: Vec<String> = rt::text::split(&crate::machine::out_text(m)?, "\n")?;
    rt::assert(
        rt::int::count(lines.len()) == 64
            && rt::list::at(&lines, 0)?.starts_with("# seconds"),
    )?;
    rt::assert(rt::list::at(&lines, 1)? == "0.0 0.0 10.0 0.0 2.4525 2.4525 0.0 0.0")?;
    rt::assert(
        rt::list::at(&lines, 61)?.starts_with("6.0 4.875019178083")
            && rt::list::at(&lines, 62)? == "# 2 of 2 points",
    )?;
    let tmp1 = rt::settle(fly(m, "nowhere", None))?;
    rt::expect_fail(tmp1, "NoPlan", vec![])?;
    Ok(())
}

/// Test `drone.log.how_long_it_flies`, `drone/log.slg:78`.
pub fn how_long_it_flies(_m: &mut Machine) -> R<()> {
    let far: Vec<crate::drone::pilot::Point> = vec![
        crate::drone::pilot::Point {
            x: crate::units::FloatM(Float::new(0.0)),
            z: crate::units::FloatM(Float::new(10.0)),
        },
        crate::drone::pilot::Point {
            x: crate::units::FloatM(-(Float::new(7.0))),
            z: crate::units::FloatM(Float::new(12.0)),
        },
        crate::drone::pilot::Point {
            x: crate::units::FloatM(-(Float::new(3.5))),
            z: crate::units::FloatM(Float::new(11.0)),
        },
    ];
    rt::assert(enough(&far)? == Time(13000000000_i128))?;
    rt::assert(
        enough(
            &[
                crate::drone::pilot::Point {
                    x: crate::units::FloatM(Float::new(0.0)),
                    z: crate::units::FloatM(Float::new(10.0)),
                },
                crate::drone::pilot::Point {
                    x: crate::units::FloatM(Float::new(3.5)),
                    z: crate::units::FloatM(Float::new(30.0)),
                },
            ],
        )? == Time(15000000000_i128),
    )?;
    Ok(())
}

/// a point counts when those before it have been reached, and only near it
///
/// Test `drone.log.counts_points_in_their_order`, `drone/log.slg:84`.
pub fn counts_points_in_their_order(m: &mut Machine) -> R<()> {
    let at: Fun<
        Machine,
        (crate::units::FloatM, crate::units::FloatM),
        crate::control::SampleWorld,
    > = Fun::new(move |
        _m: &mut crate::machine::Machine,
        (x, z): (crate::units::FloatM, crate::units::FloatM),
    | -> R<crate::control::SampleWorld> {
        Ok(crate::control::SampleWorld {
            at: Time(0),
            plant: crate::drone::world::World::new(
                crate::drone::body::Body::new(Some(x), z, None, None, None, None, None)?,
                None,
                None,
                None,
                None,
            )?,
        })
    });
    let points: Vec<crate::drone::pilot::Point> = vec![
        crate::drone::pilot::Point {
            x: crate::units::FloatM(Float::new(3.0)),
            z: crate::units::FloatM(Float::new(10.0)),
        },
        crate::drone::pilot::Point {
            x: crate::units::FloatM(Float::new(5.0)),
            z: crate::units::FloatM(Float::new(10.0)),
        },
        crate::drone::pilot::Point {
            x: crate::units::FloatM(Float::new(5.0)),
            z: crate::units::FloatM(Float::new(12.0)),
        },
    ];
    let tmp1 = at
        .call(
            m,
            (
                crate::units::FloatM(Float::new(5.0)),
                crate::units::FloatM(Float::new(12.0)),
            ),
        )?;
    let tmp2 = at
        .call(
            m,
            (
                crate::units::FloatM(Float::new(3.6)),
                crate::units::FloatM(Float::new(10.0)),
            ),
        )?;
    rt::assert(
        passed(
            &[
                tmp1,
                tmp2,
                at
                    .call(
                        m,
                        (
                            crate::units::FloatM(Float::new(3.0)),
                            crate::units::FloatM(Float::new(10.6)),
                        ),
                    )?,
            ],
            &points,
        )? == 0,
    )?;
    let tmp3 = at
        .call(
            m,
            (
                crate::units::FloatM(Float::new(3.2)),
                crate::units::FloatM(Float::new(10.2)),
            ),
        )?;
    let tmp4 = at
        .call(
            m,
            (
                crate::units::FloatM(Float::new(5.0)),
                crate::units::FloatM(Float::new(12.0)),
            ),
        )?;
    rt::assert(
        passed(
            &[
                tmp3,
                tmp4,
                at
                    .call(
                        m,
                        (
                            crate::units::FloatM(Float::new(5.0)),
                            crate::units::FloatM(Float::new(9.6)),
                        ),
                    )?,
            ],
            &points,
        )? == 2,
    )?;
    let tmp5 = at
        .call(
            m,
            (
                crate::units::FloatM(Float::new(3.5)),
                crate::units::FloatM(Float::new(10.0)),
            ),
        )?;
    let tmp6 = at
        .call(
            m,
            (
                crate::units::FloatM(Float::new(5.0)),
                crate::units::FloatM(Float::new(10.0)),
            ),
        )?;
    let tmp7 = at
        .call(
            m,
            (
                crate::units::FloatM(Float::new(5.0)),
                crate::units::FloatM(Float::new(12.0)),
            ),
        )?;
    rt::assert(
        passed(
            &[
                tmp5,
                tmp6,
                tmp7,
                at
                    .call(
                        m,
                        (
                            crate::units::FloatM(Float::new(5.0)),
                            crate::units::FloatM(Float::new(12.0)),
                        ),
                    )?,
            ],
            &points,
        )? == 3,
    )?;
    let tmp8 = at
        .call(
            m,
            (
                crate::units::FloatM(Float::new(3.0)),
                crate::units::FloatM(Float::new(10.0)),
            ),
        )?;
    let tmp9 = at
        .call(
            m,
            (
                crate::units::FloatM(Float::new(5.0)),
                crate::units::FloatM(Float::new(10.0)),
            ),
        )?;
    let tmp10 = at
        .call(
            m,
            (
                crate::units::FloatM(Float::new(5.0)),
                crate::units::FloatM(Float::new(12.0)),
            ),
        )?;
    rt::assert(
        passed(
            &[
                tmp8,
                tmp9,
                tmp10,
                at
                    .call(
                        m,
                        (
                            crate::units::FloatM(Float::new(0.0)),
                            crate::units::FloatM(Float::new(2.0)),
                        ),
                    )?,
            ],
            &points,
        )? == 3,
    )?;
    Ok(())
}
