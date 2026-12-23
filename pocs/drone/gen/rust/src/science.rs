//! Module `science`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Fun, Int, R};
use crate::machine::Machine;
use crate::rt::float::Float;
use crate::rt::rounding::Rounding;
use crate::rt::time::Time;

/// a time that passes, or below zero one that is gone back
///
/// Type `science.Step`, `science/contract.slg:4`.
/// Checked against `Time where self != 0s` wherever a value of it is given.
pub type Step = Time;

/// The claim `self != 0s`.
pub fn step_holds(self_: Time) -> R<bool> {
    Ok(self_ != Time(0))
}

/// Constant `science.QUARTER`, `science/contract.slg:45`.
pub const QUARTER: Float = Float::new(std::f64::consts::FRAC_PI_2);

/// Constant `science.HIGH`, `science/contract.slg:46`.
pub const HIGH: Float = Float::new(1.5707963267341256);

/// Constant `science.MIDDLE`, `science/contract.slg:47`.
pub const MIDDLE: Float = Float::new(6.077100506303966e-11);

/// Constant `science.LOW`, `science/contract.slg:48`.
pub const LOW: Float = Float::new(2.0222662487959506e-21);

/// Constant `science.SINE`, `science/contract.slg:66`.
pub fn sine() -> R<&'static Vec<Float>> {
    static KEPT: std::sync::OnceLock<Vec<Float>> = std::sync::OnceLock::new();
    rt::memo::once(
        &KEPT,
        || {
            Ok(
                vec![
                    Float::new(272.0),
                    Float::new(210.0),
                    Float::new(156.0),
                    Float::new(110.0),
                    Float::new(72.0),
                    Float::new(42.0),
                    Float::new(20.0),
                    Float::new(6.0),
                ],
            )
        },
    )
}

/// Constant `science.COSINE`, `science/contract.slg:67`.
pub fn cosine() -> R<&'static Vec<Float>> {
    static KEPT: std::sync::OnceLock<Vec<Float>> = std::sync::OnceLock::new();
    rt::memo::once(
        &KEPT,
        || {
            Ok(
                vec![
                    Float::new(240.0),
                    Float::new(182.0),
                    Float::new(132.0),
                    Float::new(90.0),
                    Float::new(56.0),
                    Float::new(30.0),
                    Float::new(12.0),
                    Float::new(2.0),
                ],
            )
        },
    )
}

/// Fn `science.seconds`, `science/contract.slg:37`.
pub fn seconds(t: Time) -> R<crate::units::FloatS> {
    Ok(crate::units::FloatS((Float::new(1.0)) * Float::ratio(t.0, 1000000000)))
}

/// the same bits in every language, which their own sines are not
///
/// Fn `science.sin`, `science/contract.slg:39`.
pub fn sin(x: crate::units::FloatRad) -> R<Float> {
    wave(x.0 / (Float::new(1.0)), 0)
}

/// Fn `science.cos`, `science/contract.slg:42`.
pub fn cos(x: crate::units::FloatRad) -> R<Float> {
    wave(x.0 / (Float::new(1.0)), 1)
}

/// the sine of `x`, so many quarters of a turn further on
///
/// Fn `science.wave`, `science/contract.slg:50`.
pub fn wave(x: Float, ahead: Int) -> R<Float> {
    let quarters: Int = rt::handled((x / QUARTER).round(Rounding::HalfEven))?
        .unwrap_or_default();
    let n: Float = Float::ratio(quarters, 1);
    let left: Float = (((x - (n * HIGH)) - (n * MIDDLE)) - (n * LOW))
        + (Float::new(0.0) * x);
    let z: Float = left * left;
    let tmp1 = rt::int::modulo(rt::int::add(quarters, ahead)?, 4)?;
    Ok(
        if tmp1 == 0 {
            left - (left * missing(z, sine()?)?)
        } else if tmp1 == 1 {
            Float::new(1.0) - missing(z, cosine()?)?
        } else if tmp1 == 2 {
            (left * missing(z, sine()?)?) - left
        } else {
            missing(z, cosine()?)? - Float::new(1.0)
        },
    )
}

/// what the terms behind the first take away from it, as a share of it
///
/// Fn `science.missing`, `science/contract.slg:69`.
pub fn missing(z: Float, of: &[Float]) -> R<Float> {
    rt::list::fold(
        of,
        Float::new(0.0),
        |rest: Float, &n: &Float| -> R<Float> { Ok((z / n) * (Float::new(1.0) - rest)) },
    )
}

/// the states of a run: the first, then one after each whole `step` in `span`; `method` makes one step
///
/// Fn `science.solve[drone.body.Body]`, `science/contract.slg:7`.
pub fn solve_body(
    m: &mut Machine,
    from: &crate::drone::body::Body,
    method: &Fun<Machine, (crate::drone::body::Body, Time), crate::drone::body::Body>,
    step: Time,
    span: Time,
) -> R<Vec<crate::drone::body::Body>> {
    rt::claim(
        crate::conform::step(&step)?,
        "argument `step` of science.solve[drone.body.Body]",
    )?;
    let mut now: crate::drone::body::Body = from.to_owned();
    let mut run: Vec<crate::drone::body::Body> = vec![from.to_owned()];
    let mut gone: Time = Time(rt::int::abs(step.0)?);
    while gone <= span {
        rt::budget::turn()?;
        now = method.call(m, (now, step))?;
        run.push(now.clone());
        gone = Time(rt::int::add(gone.0, rt::int::abs(step.0)?)?);
    }
    Ok(run)
}

/// one step of `dt`, by the classical method of Runge and Kutta: a slope at the start, two half way, one at the end
///
/// Fn `science.rk4[drone.body.Body, drone.body.Slope]`, `science/contract.slg:20`.
pub fn rk4_body_slope(
    m: &mut Machine,
    s: &crate::drone::body::Body,
    slope: &Fun<Machine, (crate::drone::body::Body,), crate::drone::body::Slope>,
    along: &Fun<
        Machine,
        (crate::drone::body::Body, crate::drone::body::Slope, crate::units::FloatS),
        crate::drone::body::Body,
    >,
    dt: Time,
) -> R<crate::drone::body::Body> {
    let _nested = rt::budget::nested()?;
    let whole: crate::units::FloatS = seconds(dt)?;
    let first: crate::drone::body::Slope = slope.call(m, (s.to_owned(),))?;
    let tmp1 = along
        .call(
            m,
            (
                s.to_owned(),
                first.clone(),
                crate::units::FloatS(whole.0 / Float::new(2.0)),
            ),
        )?;
    let half: crate::drone::body::Slope = slope.call(m, (tmp1,))?;
    let tmp2 = along
        .call(
            m,
            (s.to_owned(), half.clone(), crate::units::FloatS(whole.0 / Float::new(2.0))),
        )?;
    let again: crate::drone::body::Slope = slope.call(m, (tmp2,))?;
    let tmp3 = along.call(m, (s.to_owned(), again.clone(), whole))?;
    let last: crate::drone::body::Slope = slope.call(m, (tmp3,))?;
    let tmp4 = along
        .call(
            m,
            (s.to_owned(), first, crate::units::FloatS(whole.0 / Float::new(6.0))),
        )?;
    let most: crate::drone::body::Body = along
        .call(m, (tmp4, half, crate::units::FloatS(whole.0 / Float::new(3.0))))?;
    let tmp5 = along
        .call(m, (most, again, crate::units::FloatS(whole.0 / Float::new(3.0))))?;
    along.call(m, (tmp5, last, crate::units::FloatS(whole.0 / Float::new(6.0))))
}

/// one step of `dt`, by the classical method of Runge and Kutta: a slope at the start, two half way, one at the end
///
/// Fn `science.rk4[drone.world.World, drone.body.Slope]`, `science/contract.slg:20`.
pub fn rk4_world_slope(
    m: &mut Machine,
    s: &crate::drone::world::World,
    slope: &Fun<Machine, (crate::drone::world::World,), crate::drone::body::Slope>,
    along: &Fun<
        Machine,
        (crate::drone::world::World, crate::drone::body::Slope, crate::units::FloatS),
        crate::drone::world::World,
    >,
    dt: Time,
) -> R<crate::drone::world::World> {
    let whole: crate::units::FloatS = seconds(dt)?;
    let first: crate::drone::body::Slope = slope.call(m, (s.to_owned(),))?;
    let tmp1 = along
        .call(
            m,
            (
                s.to_owned(),
                first.clone(),
                crate::units::FloatS(whole.0 / Float::new(2.0)),
            ),
        )?;
    let half: crate::drone::body::Slope = slope.call(m, (tmp1,))?;
    let tmp2 = along
        .call(
            m,
            (s.to_owned(), half.clone(), crate::units::FloatS(whole.0 / Float::new(2.0))),
        )?;
    let again: crate::drone::body::Slope = slope.call(m, (tmp2,))?;
    let tmp3 = along.call(m, (s.to_owned(), again.clone(), whole))?;
    let last: crate::drone::body::Slope = slope.call(m, (tmp3,))?;
    let tmp4 = along
        .call(
            m,
            (s.to_owned(), first, crate::units::FloatS(whole.0 / Float::new(6.0))),
        )?;
    let most: crate::drone::world::World = along
        .call(m, (tmp4, half, crate::units::FloatS(whole.0 / Float::new(3.0))))?;
    let tmp5 = along
        .call(m, (most, again, crate::units::FloatS(whole.0 / Float::new(3.0))))?;
    along.call(m, (tmp5, last, crate::units::FloatS(whole.0 / Float::new(6.0))))
}
