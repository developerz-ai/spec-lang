//! Whether a value is of a declared type: ranges and `where` claims, field by field.

use crate::rt::{self, Int, Opt, R};
use crate::rt::float::Float;
use crate::rt::time::Time;

/// Whether a value is of `Period`.
pub fn period(v: &Time) -> R<bool> {
    time_where1(v)
}

/// Whether a value is of `Option[Seed]`.
pub fn option_seed(v: &Opt<Int>) -> R<bool> {
    if let Opt::Some(x) = v && !seed(x)? {
        return Ok(false);
    }
    Ok(true)
}

/// Whether a value is of `0..=50`.
pub fn range_0_50(v: &Int) -> R<bool> {
    Ok((0..=50).contains(v))
}

/// Whether a value is of `Seed`.
pub fn seed(v: &Int) -> R<bool> {
    range_1_2147483646(v)
}

/// Whether a value is of `Push`.
pub fn push(v: &crate::units::FloatMKgPerS2) -> R<bool> {
    float_with_unit_range_15(v)
}

/// Whether a value is of `Float[m/s](-8.0..=8.0)`.
pub fn float_with_unit_range(v: &crate::units::FloatMPerS) -> R<bool> {
    Ok(
        (crate::units::FloatMPerS(
            Float::new(-8.0),
        )..=crate::units::FloatMPerS(Float::new(8.0)))
            .contains(v),
    )
}

/// Whether a value is of `Float[m/s](-4.0..=4.0)`.
pub fn float_with_unit_range_2(v: &crate::units::FloatMPerS) -> R<bool> {
    Ok(
        (crate::units::FloatMPerS(
            Float::new(-4.0),
        )..=crate::units::FloatMPerS(Float::new(4.0)))
            .contains(v),
    )
}

/// Whether a value is of `Float[m](-50.0..=50.0)`.
pub fn float_with_unit_range_3(v: &crate::units::FloatM) -> R<bool> {
    Ok(
        (crate::units::FloatM(
            Float::new(-50.0),
        )..=crate::units::FloatM(Float::new(50.0)))
            .contains(v),
    )
}

/// Whether a value is of `Float[m](0.0..=120.0)`.
pub fn float_with_unit_range_4(v: &crate::units::FloatM) -> R<bool> {
    Ok(
        (crate::units::FloatM(Float::new(0.0))..=crate::units::FloatM(Float::new(120.0)))
            .contains(v),
    )
}

/// Whether a value is of `Float[rad](-3.0..=3.0)`.
pub fn float_with_unit_range_5(v: &crate::units::FloatRad) -> R<bool> {
    Ok(
        (crate::units::FloatRad(
            Float::new(-3.0),
        )..=crate::units::FloatRad(Float::new(3.0)))
            .contains(v),
    )
}

/// Whether a value is of `Float[m/s](-20.0..=20.0)`.
pub fn float_with_unit_range_6(v: &crate::units::FloatMPerS) -> R<bool> {
    Ok(
        (crate::units::FloatMPerS(
            Float::new(-20.0),
        )..=crate::units::FloatMPerS(Float::new(20.0)))
            .contains(v),
    )
}

/// Whether a value is of `Float[rad/s](-10.0..=10.0)`.
pub fn float_with_unit_range_7(v: &crate::units::FloatRadPerS) -> R<bool> {
    Ok(
        (crate::units::FloatRadPerS(
            Float::new(-10.0),
        )..=crate::units::FloatRadPerS(Float::new(10.0)))
            .contains(v),
    )
}

/// Whether a value is of `Float[m/s^2](-5.0..=5.0)`.
pub fn float_with_unit_range_8(v: &crate::units::FloatMPerS2) -> R<bool> {
    Ok(
        (crate::units::FloatMPerS2(
            Float::new(-5.0),
        )..=crate::units::FloatMPerS2(Float::new(5.0)))
            .contains(v),
    )
}

/// Whether a value is of `Lean`.
pub fn lean(v: &crate::units::FloatRad) -> R<bool> {
    float_with_unit_range_16(v)
}

/// Whether a value is of `Speed`.
pub fn speed(v: &crate::units::FloatMPerS) -> R<bool> {
    float_with_unit_range_17(v)
}

/// Whether a value is of `Climb`.
pub fn climb(v: &crate::units::FloatMPerS) -> R<bool> {
    float_with_unit_range_18(v)
}

/// Whether a value is of `Step`.
pub fn step(v: &Time) -> R<bool> {
    time_where0(v)
}

/// Whether a value is of `Float[rad](-1.0..=1.0)`.
pub fn float_with_unit_range_9(v: &crate::units::FloatRad) -> R<bool> {
    Ok(
        (crate::units::FloatRad(
            Float::new(-1.0),
        )..=crate::units::FloatRad(Float::new(1.0)))
            .contains(v),
    )
}

/// Whether a value is of `Float[m/s](-10.0..=10.0)`.
pub fn float_with_unit_range_10(v: &crate::units::FloatMPerS) -> R<bool> {
    Ok(
        (crate::units::FloatMPerS(
            Float::new(-10.0),
        )..=crate::units::FloatMPerS(Float::new(10.0)))
            .contains(v),
    )
}

/// Whether a value is of `0..=25`.
pub fn range_0_25(v: &Int) -> R<bool> {
    Ok((0..=25).contains(v))
}

/// Whether a value is of `Float[m](2.0..=6.0)`.
pub fn float_with_unit_range_11(v: &crate::units::FloatM) -> R<bool> {
    Ok(
        (crate::units::FloatM(Float::new(2.0))..=crate::units::FloatM(Float::new(6.0)))
            .contains(v),
    )
}

/// Whether a value is of `Float[m](-100.0..=20.0)`.
pub fn float_with_unit_range_12(v: &crate::units::FloatM) -> R<bool> {
    Ok(
        (crate::units::FloatM(
            Float::new(-100.0),
        )..=crate::units::FloatM(Float::new(20.0)))
            .contains(v),
    )
}

/// Whether a value is of `Float[m](114.0..=118.0)`.
pub fn float_with_unit_range_13(v: &crate::units::FloatM) -> R<bool> {
    Ok(
        (crate::units::FloatM(
            Float::new(114.0),
        )..=crate::units::FloatM(Float::new(118.0)))
            .contains(v),
    )
}

/// Whether a value is of `Float[m](100.0..=300.0)`.
pub fn float_with_unit_range_14(v: &crate::units::FloatM) -> R<bool> {
    Ok(
        (crate::units::FloatM(
            Float::new(100.0),
        )..=crate::units::FloatM(Float::new(300.0)))
            .contains(v),
    )
}

/// Whether a value is of `0..=3`.
pub fn range_0_3(v: &Int) -> R<bool> {
    Ok((0..=3).contains(v))
}

/// Whether a value is of `1..=40`.
pub fn range_1_40(v: &Int) -> R<bool> {
    Ok((1..=40).contains(v))
}

/// Whether a value is of `Float[m*kg/s^2](0.0..=5.0)`.
pub fn float_with_unit_range_15(v: &crate::units::FloatMKgPerS2) -> R<bool> {
    Ok(
        (crate::units::FloatMKgPerS2(
            Float::new(0.0),
        )..=crate::units::FloatMKgPerS2(Float::new(5.0)))
            .contains(v),
    )
}

/// Whether a value is of `Float[rad](-0.35..=0.35)`.
pub fn float_with_unit_range_16(v: &crate::units::FloatRad) -> R<bool> {
    Ok(
        (crate::units::FloatRad(
            Float::new(-0.35),
        )..=crate::units::FloatRad(Float::new(0.35)))
            .contains(v),
    )
}

/// Whether a value is of `Float[m/s](-6.0..=6.0)`.
pub fn float_with_unit_range_17(v: &crate::units::FloatMPerS) -> R<bool> {
    Ok(
        (crate::units::FloatMPerS(
            Float::new(-6.0),
        )..=crate::units::FloatMPerS(Float::new(6.0)))
            .contains(v),
    )
}

/// Whether a value is of `Float[m/s](-3.0..=3.0)`.
pub fn float_with_unit_range_18(v: &crate::units::FloatMPerS) -> R<bool> {
    Ok(
        (crate::units::FloatMPerS(
            Float::new(-3.0),
        )..=crate::units::FloatMPerS(Float::new(3.0)))
            .contains(v),
    )
}

/// Whether a value is of `1..=2147483646`.
pub fn range_1_2147483646(v: &Int) -> R<bool> {
    Ok((1..=2147483646).contains(v))
}

/// Whether a value is of `Time where self > 0s`.
pub fn time_where1(v: &Time) -> R<bool> {
    rt::holds(crate::control::period_holds(*v))
}

/// Whether a value is of `Time where self != 0s`.
pub fn time_where0(v: &Time) -> R<bool> {
    rt::holds(crate::science::step_holds(*v))
}
