//! Every value a world, a call or a constant holds, by the type it stands at: what a draw takes again.

use crate::rt::{Int, R};
use crate::machine::Machine;
use crate::rt::draw::Seen;
use crate::machine::{Event, World};
use crate::rt::float::Float;

/// The values of each type of which one may be drawn again.
#[derive(Clone, Debug, Default)]
pub struct Typed {
    /// `Float[rad](-1.0..=1.0)`
    pub float_with_unit_range: Vec<crate::units::FloatRad>,
    /// `Push`
    pub push: Vec<crate::units::FloatMKgPerS2>,
    /// `Float[m/s](-10.0..=10.0)`
    pub float_with_unit_range_2: Vec<crate::units::FloatMPerS>,
    /// `0..=50`
    pub range_0_50: Vec<Int>,
    /// `0..=25`
    pub range_0_25: Vec<Int>,
    /// `Float[m](2.0..=6.0)`
    pub float_with_unit_range_3: Vec<crate::units::FloatM>,
    /// `Lean`
    pub lean: Vec<crate::units::FloatRad>,
    /// `Speed`
    pub speed: Vec<crate::units::FloatMPerS>,
    /// `Climb`
    pub climb: Vec<crate::units::FloatMPerS>,
    /// `Float[m](-100.0..=20.0)`
    pub float_with_unit_range_4: Vec<crate::units::FloatM>,
    /// `Seed`
    pub seed: Vec<Int>,
    /// `Float[m](114.0..=118.0)`
    pub float_with_unit_range_5: Vec<crate::units::FloatM>,
    /// `Float[m](100.0..=300.0)`
    pub float_with_unit_range_6: Vec<crate::units::FloatM>,
    /// `Seen`
    pub seen: Vec<crate::drone::laws::Seen>,
    /// `Learned`
    pub learned: Vec<crate::drone::laws::Learned>,
    /// `Float[m/s](-8.0..=8.0)`
    pub float_with_unit_range_7: Vec<crate::units::FloatMPerS>,
    /// `Float[m/s](-4.0..=4.0)`
    pub float_with_unit_range_8: Vec<crate::units::FloatMPerS>,
    /// `0..=3`
    pub range_0_3: Vec<Int>,
    /// `1..=40`
    pub range_1_40: Vec<Int>,
    /// `Float[m*kg/s^2](0.0..=5.0)`
    pub float_with_unit_range_9: Vec<crate::units::FloatMKgPerS2>,
    /// `Float[rad](-0.35..=0.35)`
    pub float_with_unit_range_10: Vec<crate::units::FloatRad>,
    /// `Float[m/s](-6.0..=6.0)`
    pub float_with_unit_range_11: Vec<crate::units::FloatMPerS>,
    /// `Float[m/s](-3.0..=3.0)`
    pub float_with_unit_range_12: Vec<crate::units::FloatMPerS>,
    /// `1..=2147483646`
    pub range_1_2147483646: Vec<Int>,
    /// `Float[m](-50.0..=50.0)`
    pub float_with_unit_range_13: Vec<crate::units::FloatM>,
    /// `Float[m](0.0..=120.0)`
    pub float_with_unit_range_14: Vec<crate::units::FloatM>,
    /// `Float[rad](-3.0..=3.0)`
    pub float_with_unit_range_15: Vec<crate::units::FloatRad>,
    /// `Float[m/s](-20.0..=20.0)`
    pub float_with_unit_range_16: Vec<crate::units::FloatMPerS>,
    /// `Float[rad/s](-10.0..=10.0)`
    pub float_with_unit_range_17: Vec<crate::units::FloatRadPerS>,
    /// `Float[m/s^2](-5.0..=5.0)`
    pub float_with_unit_range_18: Vec<crate::units::FloatMPerS2>,
    /// Every `Float` with an end.
    pub floats: Vec<Float>,
}

/// Every value a world holds.
pub fn world(_world: &World, _seen: &mut Seen<Typed>) {}
/// Every value the arguments of a call hold.
pub fn event(_event: &Event, _seen: &mut Seen<Typed>) {}
/// Every value the constants of `drone.body.a_parabola` hold.
pub fn law_0(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::drone::body::GRAVITY;
    see_float_with_unit(&c0, seen);
    let c1 = crate::drone::body::MASS;
    see_float_with_unit_2(&c1, seen);
    let c2 = crate::drone::body::ARM;
    see_float_with_unit_3(&c2, seen);
    let c3 = crate::drone::body::INERTIA;
    see_float_with_unit_4(&c3, seen);
    let c5 = crate::drone::body::DRAG;
    see_float_with_unit_5(&c5, seen);
    let c6 = crate::drone::body::hover()?.to_owned();
    see_motors(&c6, seen);
    let c7 = crate::science::QUARTER;
    see_float(&c7, seen);
    let c8 = crate::science::HIGH;
    see_float(&c8, seen);
    let c9 = crate::science::MIDDLE;
    see_float(&c9, seen);
    let c10 = crate::science::LOW;
    see_float(&c10, seen);
    let c11 = crate::science::sine()?.to_owned();
    see_list_float(&c11, seen);
    let c12 = crate::science::cosine()?.to_owned();
    see_list_float(&c12, seen);
    Ok(())
}

/// Every value the constants of `drone.body.a_steady_twist` hold.
pub fn law_1(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::drone::body::GRAVITY;
    see_float_with_unit(&c0, seen);
    let c1 = crate::drone::body::MASS;
    see_float_with_unit_2(&c1, seen);
    let c2 = crate::drone::body::ARM;
    see_float_with_unit_3(&c2, seen);
    let c3 = crate::drone::body::INERTIA;
    see_float_with_unit_4(&c3, seen);
    let c5 = crate::drone::body::DRAG;
    see_float_with_unit_5(&c5, seen);
    let c6 = crate::drone::body::hover()?.to_owned();
    see_motors(&c6, seen);
    let c7 = crate::science::QUARTER;
    see_float(&c7, seen);
    let c8 = crate::science::HIGH;
    see_float(&c8, seen);
    let c9 = crate::science::MIDDLE;
    see_float(&c9, seen);
    let c10 = crate::science::LOW;
    see_float(&c10, seen);
    let c11 = crate::science::sine()?.to_owned();
    see_list_float(&c11, seen);
    let c12 = crate::science::cosine()?.to_owned();
    see_list_float(&c12, seen);
    Ok(())
}

/// Every value the constants of `drone.laws.never_below_the_ground` hold.
pub fn law_2(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::drone::air::SECOND;
    see_int(&c0, seen);
    let c1 = crate::drone::air::SHARE;
    see_float(&c1, seen);
    let c2 = crate::drone::body::GRAVITY;
    see_float_with_unit(&c2, seen);
    let c3 = crate::drone::body::MASS;
    see_float_with_unit_2(&c3, seen);
    let c4 = crate::drone::body::ARM;
    see_float_with_unit_3(&c4, seen);
    let c5 = crate::drone::body::INERTIA;
    see_float_with_unit_4(&c5, seen);
    let c7 = crate::drone::body::DRAG;
    see_float_with_unit_5(&c7, seen);
    let c8 = crate::drone::body::MOST;
    see_float_with_unit_6(&c8, seen);
    let c9 = crate::drone::body::hover()?.to_owned();
    see_motors(&c9, seen);
    let c10 = crate::drone::pilot::LOWEST;
    see_float_with_unit_3(&c10, seen);
    let c11 = crate::drone::pilot::HIGHEST;
    see_float_with_unit_3(&c11, seen);
    let c12 = crate::drone::pilot::NEAR;
    see_float_with_unit_3(&c12, seen);
    let c13 = crate::drone::pilot::FAST;
    see_float_with_unit_7(&c13, seen);
    let c14 = crate::drone::pilot::CLIMB;
    see_float_with_unit_7(&c14, seen);
    let c15 = crate::drone::pilot::LEAN;
    see_float_with_unit_8(&c15, seen);
    let c17 = crate::science::QUARTER;
    see_float(&c17, seen);
    let c18 = crate::science::HIGH;
    see_float(&c18, seen);
    let c19 = crate::science::MIDDLE;
    see_float(&c19, seen);
    let c20 = crate::science::LOW;
    see_float(&c20, seen);
    let c21 = crate::science::sine()?.to_owned();
    see_list_float(&c21, seen);
    let c22 = crate::science::cosine()?.to_owned();
    see_list_float(&c22, seen);
    Ok(())
}

/// Every value the constants of `drone.laws.never_above_the_ceiling` hold.
pub fn law_3(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::drone::air::SECOND;
    see_int(&c0, seen);
    let c1 = crate::drone::air::SHARE;
    see_float(&c1, seen);
    let c2 = crate::drone::body::GRAVITY;
    see_float_with_unit(&c2, seen);
    let c3 = crate::drone::body::MASS;
    see_float_with_unit_2(&c3, seen);
    let c4 = crate::drone::body::ARM;
    see_float_with_unit_3(&c4, seen);
    let c5 = crate::drone::body::INERTIA;
    see_float_with_unit_4(&c5, seen);
    let c7 = crate::drone::body::DRAG;
    see_float_with_unit_5(&c7, seen);
    let c8 = crate::drone::body::MOST;
    see_float_with_unit_6(&c8, seen);
    let c9 = crate::drone::body::hover()?.to_owned();
    see_motors(&c9, seen);
    let c10 = crate::drone::laws::CEILING;
    see_float_with_unit_3(&c10, seen);
    let c11 = crate::drone::pilot::LOWEST;
    see_float_with_unit_3(&c11, seen);
    let c12 = crate::drone::pilot::HIGHEST;
    see_float_with_unit_3(&c12, seen);
    let c13 = crate::drone::pilot::NEAR;
    see_float_with_unit_3(&c13, seen);
    let c14 = crate::drone::pilot::FAST;
    see_float_with_unit_7(&c14, seen);
    let c15 = crate::drone::pilot::CLIMB;
    see_float_with_unit_7(&c15, seen);
    let c16 = crate::drone::pilot::LEAN;
    see_float_with_unit_8(&c16, seen);
    let c18 = crate::science::QUARTER;
    see_float(&c18, seen);
    let c19 = crate::science::HIGH;
    see_float(&c19, seen);
    let c20 = crate::science::MIDDLE;
    see_float(&c20, seen);
    let c21 = crate::science::LOW;
    see_float(&c21, seen);
    let c22 = crate::science::sine()?.to_owned();
    see_list_float(&c22, seen);
    let c23 = crate::science::cosine()?.to_owned();
    see_list_float(&c23, seen);
    Ok(())
}

/// Every value the constants of `drone.laws.within_what_the_motors_give` hold.
pub fn law_4(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::drone::body::GRAVITY;
    see_float_with_unit(&c0, seen);
    let c1 = crate::drone::body::MASS;
    see_float_with_unit_2(&c1, seen);
    let c2 = crate::drone::body::ARM;
    see_float_with_unit_3(&c2, seen);
    let c3 = crate::drone::body::INERTIA;
    see_float_with_unit_4(&c3, seen);
    let c4 = crate::drone::body::MOST;
    see_float_with_unit_6(&c4, seen);
    let c5 = crate::drone::body::hover()?.to_owned();
    see_motors(&c5, seen);
    let c6 = crate::drone::pilot::LOWEST;
    see_float_with_unit_3(&c6, seen);
    let c7 = crate::drone::pilot::HIGHEST;
    see_float_with_unit_3(&c7, seen);
    let c8 = crate::drone::pilot::NEAR;
    see_float_with_unit_3(&c8, seen);
    let c9 = crate::drone::pilot::FAST;
    see_float_with_unit_7(&c9, seen);
    let c10 = crate::drone::pilot::CLIMB;
    see_float_with_unit_7(&c10, seen);
    let c11 = crate::drone::pilot::LEAN;
    see_float_with_unit_8(&c11, seen);
    let c13 = crate::science::QUARTER;
    see_float(&c13, seen);
    let c14 = crate::science::HIGH;
    see_float(&c14, seen);
    let c15 = crate::science::MIDDLE;
    see_float(&c15, seen);
    let c16 = crate::science::LOW;
    see_float(&c16, seen);
    let c17 = crate::science::sine()?.to_owned();
    see_list_float(&c17, seen);
    let c18 = crate::science::cosine()?.to_owned();
    see_list_float(&c18, seen);
    Ok(())
}

/// Every value the constants of `drone.laws.nothing_builds_up` hold.
pub fn law_5(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::drone::body::GRAVITY;
    see_float_with_unit(&c0, seen);
    let c1 = crate::drone::body::MASS;
    see_float_with_unit_2(&c1, seen);
    let c2 = crate::drone::body::ARM;
    see_float_with_unit_3(&c2, seen);
    let c3 = crate::drone::body::INERTIA;
    see_float_with_unit_4(&c3, seen);
    let c4 = crate::drone::body::MOST;
    see_float_with_unit_6(&c4, seen);
    let c5 = crate::drone::body::hover()?.to_owned();
    see_motors(&c5, seen);
    let c6 = crate::drone::pilot::LOWEST;
    see_float_with_unit_3(&c6, seen);
    let c7 = crate::drone::pilot::HIGHEST;
    see_float_with_unit_3(&c7, seen);
    let c8 = crate::drone::pilot::NEAR;
    see_float_with_unit_3(&c8, seen);
    let c9 = crate::drone::pilot::FAST;
    see_float_with_unit_7(&c9, seen);
    let c10 = crate::drone::pilot::CLIMB;
    see_float_with_unit_7(&c10, seen);
    let c11 = crate::drone::pilot::LEAN;
    see_float_with_unit_8(&c11, seen);
    let c13 = crate::science::QUARTER;
    see_float(&c13, seen);
    let c14 = crate::science::HIGH;
    see_float(&c14, seen);
    let c15 = crate::science::MIDDLE;
    see_float(&c15, seen);
    let c16 = crate::science::LOW;
    see_float(&c16, seen);
    let c17 = crate::science::sine()?.to_owned();
    see_list_float(&c17, seen);
    let c18 = crate::science::cosine()?.to_owned();
    see_list_float(&c18, seen);
    Ok(())
}

/// Every value the constants of `drone.laws.back_after_a_gust` hold.
pub fn law_6(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::drone::air::SECOND;
    see_int(&c0, seen);
    let c1 = crate::drone::air::SHARE;
    see_float(&c1, seen);
    let c2 = crate::drone::body::GRAVITY;
    see_float_with_unit(&c2, seen);
    let c3 = crate::drone::body::MASS;
    see_float_with_unit_2(&c3, seen);
    let c4 = crate::drone::body::ARM;
    see_float_with_unit_3(&c4, seen);
    let c5 = crate::drone::body::INERTIA;
    see_float_with_unit_4(&c5, seen);
    let c7 = crate::drone::body::DRAG;
    see_float_with_unit_5(&c7, seen);
    let c8 = crate::drone::body::MOST;
    see_float_with_unit_6(&c8, seen);
    let c9 = crate::drone::body::hover()?.to_owned();
    see_motors(&c9, seen);
    let c10 = crate::drone::pilot::LOWEST;
    see_float_with_unit_3(&c10, seen);
    let c11 = crate::drone::pilot::HIGHEST;
    see_float_with_unit_3(&c11, seen);
    let c12 = crate::drone::pilot::NEAR;
    see_float_with_unit_3(&c12, seen);
    let c13 = crate::drone::pilot::FAST;
    see_float_with_unit_7(&c13, seen);
    let c14 = crate::drone::pilot::CLIMB;
    see_float_with_unit_7(&c14, seen);
    let c15 = crate::drone::pilot::LEAN;
    see_float_with_unit_8(&c15, seen);
    let c17 = crate::science::QUARTER;
    see_float(&c17, seen);
    let c18 = crate::science::HIGH;
    see_float(&c18, seen);
    let c19 = crate::science::MIDDLE;
    see_float(&c19, seen);
    let c20 = crate::science::LOW;
    see_float(&c20, seen);
    let c21 = crate::science::sine()?.to_owned();
    see_list_float(&c21, seen);
    let c22 = crate::science::cosine()?.to_owned();
    see_list_float(&c22, seen);
    Ok(())
}

/// Every value the constants of `drone.laws.a_lost_reading_is_over_with_its_period` hold.
pub fn law_7(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::drone::body::GRAVITY;
    see_float_with_unit(&c0, seen);
    let c1 = crate::drone::body::MASS;
    see_float_with_unit_2(&c1, seen);
    let c2 = crate::drone::body::ARM;
    see_float_with_unit_3(&c2, seen);
    let c3 = crate::drone::body::INERTIA;
    see_float_with_unit_4(&c3, seen);
    let c4 = crate::drone::body::MOST;
    see_float_with_unit_6(&c4, seen);
    let c5 = crate::drone::body::hover()?.to_owned();
    see_motors(&c5, seen);
    let c6 = crate::drone::pilot::LOWEST;
    see_float_with_unit_3(&c6, seen);
    let c7 = crate::drone::pilot::HIGHEST;
    see_float_with_unit_3(&c7, seen);
    let c8 = crate::drone::pilot::NEAR;
    see_float_with_unit_3(&c8, seen);
    let c9 = crate::drone::pilot::FAST;
    see_float_with_unit_7(&c9, seen);
    let c10 = crate::drone::pilot::CLIMB;
    see_float_with_unit_7(&c10, seen);
    let c11 = crate::drone::pilot::LEAN;
    see_float_with_unit_8(&c11, seen);
    let c13 = crate::science::QUARTER;
    see_float(&c13, seen);
    let c14 = crate::science::HIGH;
    see_float(&c14, seen);
    let c15 = crate::science::MIDDLE;
    see_float(&c15, seen);
    let c16 = crate::science::LOW;
    see_float(&c16, seen);
    let c17 = crate::science::sine()?.to_owned();
    see_list_float(&c17, seen);
    let c18 = crate::science::cosine()?.to_owned();
    see_list_float(&c18, seen);
    Ok(())
}

/// Every value the constants of `drone.laws.a_lost_reading_is_no_matter` hold.
pub fn law_8(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::drone::air::SECOND;
    see_int(&c0, seen);
    let c1 = crate::drone::air::SHARE;
    see_float(&c1, seen);
    let c2 = crate::drone::body::GRAVITY;
    see_float_with_unit(&c2, seen);
    let c3 = crate::drone::body::MASS;
    see_float_with_unit_2(&c3, seen);
    let c4 = crate::drone::body::ARM;
    see_float_with_unit_3(&c4, seen);
    let c5 = crate::drone::body::INERTIA;
    see_float_with_unit_4(&c5, seen);
    let c7 = crate::drone::body::DRAG;
    see_float_with_unit_5(&c7, seen);
    let c8 = crate::drone::body::MOST;
    see_float_with_unit_6(&c8, seen);
    let c9 = crate::drone::body::hover()?.to_owned();
    see_motors(&c9, seen);
    let c10 = crate::drone::pilot::LOWEST;
    see_float_with_unit_3(&c10, seen);
    let c11 = crate::drone::pilot::HIGHEST;
    see_float_with_unit_3(&c11, seen);
    let c12 = crate::drone::pilot::NEAR;
    see_float_with_unit_3(&c12, seen);
    let c13 = crate::drone::pilot::FAST;
    see_float_with_unit_7(&c13, seen);
    let c14 = crate::drone::pilot::CLIMB;
    see_float_with_unit_7(&c14, seen);
    let c15 = crate::drone::pilot::LEAN;
    see_float_with_unit_8(&c15, seen);
    let c17 = crate::science::QUARTER;
    see_float(&c17, seen);
    let c18 = crate::science::HIGH;
    see_float(&c18, seen);
    let c19 = crate::science::MIDDLE;
    see_float(&c19, seen);
    let c20 = crate::science::LOW;
    see_float(&c20, seen);
    let c21 = crate::science::sine()?.to_owned();
    see_list_float(&c21, seen);
    let c22 = crate::science::cosine()?.to_owned();
    see_list_float(&c22, seen);
    Ok(())
}

/// Every value the constants of `drone.body.falls_against_the_air` hold.
pub fn test_1(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::drone::body::GRAVITY;
    see_float_with_unit(&c0, seen);
    let c1 = crate::drone::body::MASS;
    see_float_with_unit_2(&c1, seen);
    let c2 = crate::drone::body::ARM;
    see_float_with_unit_3(&c2, seen);
    let c3 = crate::drone::body::INERTIA;
    see_float_with_unit_4(&c3, seen);
    let c5 = crate::drone::body::DRAG;
    see_float_with_unit_5(&c5, seen);
    let c6 = crate::drone::body::hover()?.to_owned();
    see_motors(&c6, seen);
    let c7 = crate::science::QUARTER;
    see_float(&c7, seen);
    let c8 = crate::science::HIGH;
    see_float(&c8, seen);
    let c9 = crate::science::MIDDLE;
    see_float(&c9, seen);
    let c10 = crate::science::LOW;
    see_float(&c10, seen);
    let c11 = crate::science::sine()?.to_owned();
    see_list_float(&c11, seen);
    let c12 = crate::science::cosine()?.to_owned();
    see_list_float(&c12, seen);
    Ok(())
}

/// Every value the constants of `drone.laws.reaches_a_new_height` hold.
pub fn test_4(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::drone::air::SECOND;
    see_int(&c0, seen);
    let c1 = crate::drone::air::SHARE;
    see_float(&c1, seen);
    let c2 = crate::drone::body::GRAVITY;
    see_float_with_unit(&c2, seen);
    let c3 = crate::drone::body::MASS;
    see_float_with_unit_2(&c3, seen);
    let c4 = crate::drone::body::ARM;
    see_float_with_unit_3(&c4, seen);
    let c5 = crate::drone::body::INERTIA;
    see_float_with_unit_4(&c5, seen);
    let c7 = crate::drone::body::DRAG;
    see_float_with_unit_5(&c7, seen);
    let c8 = crate::drone::body::MOST;
    see_float_with_unit_6(&c8, seen);
    let c9 = crate::drone::body::hover()?.to_owned();
    see_motors(&c9, seen);
    let c10 = crate::drone::pilot::LOWEST;
    see_float_with_unit_3(&c10, seen);
    let c11 = crate::drone::pilot::HIGHEST;
    see_float_with_unit_3(&c11, seen);
    let c12 = crate::drone::pilot::NEAR;
    see_float_with_unit_3(&c12, seen);
    let c13 = crate::drone::pilot::FAST;
    see_float_with_unit_7(&c13, seen);
    let c14 = crate::drone::pilot::CLIMB;
    see_float_with_unit_7(&c14, seen);
    let c15 = crate::drone::pilot::LEAN;
    see_float_with_unit_8(&c15, seen);
    let c17 = crate::science::QUARTER;
    see_float(&c17, seen);
    let c18 = crate::science::HIGH;
    see_float(&c18, seen);
    let c19 = crate::science::MIDDLE;
    see_float(&c19, seen);
    let c20 = crate::science::LOW;
    see_float(&c20, seen);
    let c21 = crate::science::sine()?.to_owned();
    see_list_float(&c21, seen);
    let c22 = crate::science::cosine()?.to_owned();
    see_list_float(&c22, seen);
    Ok(())
}

/// Every value the constants of `drone.laws.holds_its_place` hold.
pub fn test_5(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::drone::air::SECOND;
    see_int(&c0, seen);
    let c1 = crate::drone::air::SHARE;
    see_float(&c1, seen);
    let c2 = crate::drone::body::GRAVITY;
    see_float_with_unit(&c2, seen);
    let c3 = crate::drone::body::MASS;
    see_float_with_unit_2(&c3, seen);
    let c4 = crate::drone::body::ARM;
    see_float_with_unit_3(&c4, seen);
    let c5 = crate::drone::body::INERTIA;
    see_float_with_unit_4(&c5, seen);
    let c7 = crate::drone::body::DRAG;
    see_float_with_unit_5(&c7, seen);
    let c8 = crate::drone::body::MOST;
    see_float_with_unit_6(&c8, seen);
    let c9 = crate::drone::body::hover()?.to_owned();
    see_motors(&c9, seen);
    let c10 = crate::drone::pilot::LOWEST;
    see_float_with_unit_3(&c10, seen);
    let c11 = crate::drone::pilot::HIGHEST;
    see_float_with_unit_3(&c11, seen);
    let c12 = crate::drone::pilot::NEAR;
    see_float_with_unit_3(&c12, seen);
    let c13 = crate::drone::pilot::FAST;
    see_float_with_unit_7(&c13, seen);
    let c14 = crate::drone::pilot::CLIMB;
    see_float_with_unit_7(&c14, seen);
    let c15 = crate::drone::pilot::LEAN;
    see_float_with_unit_8(&c15, seen);
    let c17 = crate::science::QUARTER;
    see_float(&c17, seen);
    let c18 = crate::science::HIGH;
    see_float(&c18, seen);
    let c19 = crate::science::MIDDLE;
    see_float(&c19, seen);
    let c20 = crate::science::LOW;
    see_float(&c20, seen);
    let c21 = crate::science::sine()?.to_owned();
    see_list_float(&c21, seen);
    let c22 = crate::science::cosine()?.to_owned();
    see_list_float(&c22, seen);
    Ok(())
}

/// A value of `Float[m/s^2]`, and what it holds.
fn see_float_with_unit(v: &crate::units::FloatMPerS2, seen: &mut Seen<Typed>) {
    seen.of.floats.extend(v.0.finite());
}

/// A value of `Float[kg]`, and what it holds.
fn see_float_with_unit_2(v: &crate::units::FloatKg, seen: &mut Seen<Typed>) {
    seen.of.floats.extend(v.0.finite());
}

/// A value of `Float[m]`, and what it holds.
fn see_float_with_unit_3(v: &crate::units::FloatM, seen: &mut Seen<Typed>) {
    seen.of.floats.extend(v.0.finite());
}

/// A value of `Float[m^2*kg]`, and what it holds.
fn see_float_with_unit_4(v: &crate::units::FloatM2Kg, seen: &mut Seen<Typed>) {
    seen.of.floats.extend(v.0.finite());
}

/// A value of `Float[kg/s]`, and what it holds.
fn see_float_with_unit_5(v: &crate::units::FloatKgPerS, seen: &mut Seen<Typed>) {
    seen.of.floats.extend(v.0.finite());
}

/// A value of `Motors`, and what it holds.
fn see_motors(v: &crate::drone::body::Motors, seen: &mut Seen<Typed>) {
    see_push(&v.front, seen);
    see_push(&v.rear, seen);
}

/// A value of `Float`, and what it holds.
fn see_float(v: &Float, seen: &mut Seen<Typed>) {
    seen.of.floats.extend(v.finite());
}

/// A value of `List[Float]`, and what it holds.
fn see_list_float(v: &[Float], seen: &mut Seen<Typed>) {
    for x in v {
        see_float(x, seen);
    }
}

/// A value of `Int`, and what it holds.
fn see_int(v: &Int, seen: &mut Seen<Typed>) {
    seen.ints.push(*v);
}

/// A value of `Float[m*kg/s^2]`, and what it holds.
fn see_float_with_unit_6(v: &crate::units::FloatMKgPerS2, seen: &mut Seen<Typed>) {
    seen.of.floats.extend(v.0.finite());
}

/// A value of `Float[m/s]`, and what it holds.
fn see_float_with_unit_7(v: &crate::units::FloatMPerS, seen: &mut Seen<Typed>) {
    seen.of.floats.extend(v.0.finite());
}

/// A value of `Float[rad]`, and what it holds.
fn see_float_with_unit_8(v: &crate::units::FloatRad, seen: &mut Seen<Typed>) {
    seen.of.floats.extend(v.0.finite());
}

/// A value of `Push`, and what it holds.
fn see_push(v: &crate::units::FloatMKgPerS2, seen: &mut Seen<Typed>) {
    seen.of.push.push(*v);
    see_float_with_unit_range(v, seen);
}

/// A value of `Float[m*kg/s^2](0.0..=5.0)`, and what it holds.
fn see_float_with_unit_range(v: &crate::units::FloatMKgPerS2, seen: &mut Seen<Typed>) {
    seen.of.float_with_unit_range_9.push(*v);
    seen.of.floats.extend(v.0.finite());
}
