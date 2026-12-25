//! Every check of the program, as `spec-lang test` names and runs it.

use crate::rt::{self, R};
use crate::machine::Machine;
use crate::rt::draw::Mentions;
use crate::rt::program::{Body, Check, Claim, LawDecl, TestDecl, What};
use crate::machine::Draw;
use crate::rt::float::Float;
use crate::rt::time::Time;

/// `drone.air.swing case[0]`.
fn case_0(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::drone::air::swing(1))?;
    rt::digest::reply(&got);
    let want: Float = -Float::new(0.9999999990686774);
    rt::row_value(got, want)
}

/// `drone.air.swing case[1]`.
fn case_1(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::drone::air::swing(2147483646))?;
    rt::digest::reply(&got);
    let want: Float = Float::new(0.9999999990686774);
    rt::row_value(got, want)
}

/// The parameters of `drone.body.a_parabola`.
fn law_0(m: &mut Machine, draw: &mut Draw<'_>) -> R<Claim<Machine>> {
    let a0 = crate::draw::float_with_unit_range(m, draw)?;
    rt::digest::value("lean", &a0);
    let a1 = crate::draw::push(m, draw)?;
    rt::digest::value("push", &a1);
    let a2 = crate::draw::float_with_unit_range_2(m, draw)?;
    rt::digest::value("vx", &a2);
    let a3 = crate::draw::float_with_unit_range_2(m, draw)?;
    rt::digest::value("vz", &a3);
    let a4 = crate::draw::range_0_50(m, draw)?;
    rt::digest::value("n", &a4);
    Ok(
        Box::new(move |m: &mut Machine| crate::drone::body::a_parabola(
            m,
            a0,
            a1,
            a2,
            a3,
            a4,
        )),
    )
}

/// The parameters of `drone.body.a_steady_twist`.
fn law_1(m: &mut Machine, draw: &mut Draw<'_>) -> R<Claim<Machine>> {
    let a0 = crate::draw::push(m, draw)?;
    rt::digest::value("front", &a0);
    let a1 = crate::draw::push(m, draw)?;
    rt::digest::value("rear", &a1);
    let a2 = crate::draw::range_0_25(m, draw)?;
    rt::digest::value("n", &a2);
    Ok(
        Box::new(move |m: &mut Machine| crate::drone::body::a_steady_twist(
            m,
            a0,
            a1,
            a2,
        )),
    )
}

/// `drone.body.falls_against_the_air case[0]`: the row's values.
fn case_5(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = Time(500000000);
    let a1 = crate::units::FloatMPerS(-(Float::new(4.445628280762495)));
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::drone::body::falls_against_the_air(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: () = ();
            rt::row_value(got, want)
        }),
    )
}

/// `drone.body.falls_against_the_air case[1]`: the row's values.
fn case_6(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = Time(1000000000);
    let a1 = crate::units::FloatMPerS(-(Float::new(8.085400870975946)));
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::drone::body::falls_against_the_air(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: () = ();
            rt::row_value(got, want)
        }),
    )
}

/// `drone.body.falls_against_the_air case[2]`: the row's values.
fn case_7(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = Time(3000000000_i128);
    let a1 = crate::units::FloatMPerS(-(Float::new(17.138211952853247)));
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::drone::body::falls_against_the_air(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: () = ();
            rt::row_value(got, want)
        }),
    )
}

/// The parameters of `drone.laws.never_below_the_ground`.
fn law_2(m: &mut Machine, draw: &mut Draw<'_>) -> R<Claim<Machine>> {
    let a0 = crate::draw::float_with_unit_range_3(m, draw)?;
    rt::digest::value("z", &a0);
    let a1 = crate::draw::lean(m, draw)?;
    rt::digest::value("lean", &a1);
    let a2 = crate::draw::speed(m, draw)?;
    rt::digest::value("vx", &a2);
    let a3 = crate::draw::climb(m, draw)?;
    rt::digest::value("vz", &a3);
    let a4 = crate::draw::float_with_unit_range_4(m, draw)?;
    rt::digest::value("goal", &a4);
    let a5 = crate::draw::seed(m, draw)?;
    rt::digest::value("seed", &a5);
    Ok(
        Box::new(move |m: &mut Machine| crate::drone::laws::never_below_the_ground(
            m,
            a0,
            a1,
            a2,
            a3,
            a4,
            a5,
        )),
    )
}

/// The parameters of `drone.laws.never_above_the_ceiling`.
fn law_3(m: &mut Machine, draw: &mut Draw<'_>) -> R<Claim<Machine>> {
    let a0 = crate::draw::float_with_unit_range_5(m, draw)?;
    rt::digest::value("z", &a0);
    let a1 = crate::draw::lean(m, draw)?;
    rt::digest::value("lean", &a1);
    let a2 = crate::draw::speed(m, draw)?;
    rt::digest::value("vx", &a2);
    let a3 = crate::draw::climb(m, draw)?;
    rt::digest::value("vz", &a3);
    let a4 = crate::draw::float_with_unit_range_6(m, draw)?;
    rt::digest::value("goal", &a4);
    let a5 = crate::draw::seed(m, draw)?;
    rt::digest::value("seed", &a5);
    Ok(
        Box::new(move |m: &mut Machine| crate::drone::laws::never_above_the_ceiling(
            m,
            a0,
            a1,
            a2,
            a3,
            a4,
            a5,
        )),
    )
}

/// The parameters of `drone.laws.within_what_the_motors_give`.
fn law_4(m: &mut Machine, draw: &mut Draw<'_>) -> R<Claim<Machine>> {
    let a0 = crate::draw::seen(m, draw)?;
    rt::digest::value("s", &a0);
    let a1 = crate::draw::learned(m, draw)?;
    rt::digest::value("l", &a1);
    Ok(
        Box::new(move |m: &mut Machine| crate::drone::laws::within_what_the_motors_give(
            m,
            a0,
            a1,
        )),
    )
}

/// The parameters of `drone.laws.nothing_builds_up`.
fn law_5(m: &mut Machine, draw: &mut Draw<'_>) -> R<Claim<Machine>> {
    let a0 = crate::draw::seen(m, draw)?;
    rt::digest::value("s", &a0);
    let a1 = crate::draw::learned(m, draw)?;
    rt::digest::value("l", &a1);
    Ok(Box::new(move |m: &mut Machine| crate::drone::laws::nothing_builds_up(m, a0, a1)))
}

/// The parameters of `drone.laws.back_after_a_gust`.
fn law_6(m: &mut Machine, draw: &mut Draw<'_>) -> R<Claim<Machine>> {
    let a0 = crate::draw::float_with_unit_range_7(m, draw)?;
    rt::digest::value("along", &a0);
    let a1 = crate::draw::float_with_unit_range_8(m, draw)?;
    rt::digest::value("up", &a1);
    Ok(Box::new(move |m: &mut Machine| crate::drone::laws::back_after_a_gust(m, a0, a1)))
}

/// `drone.laws.reaches_a_new_height case[0]`: the row's values.
fn case_15(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = crate::units::FloatM(Float::new(2.0));
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::drone::laws::reaches_a_new_height(m, a0))?;
            rt::digest::row(m, &got);
            let want: () = ();
            rt::row_value(got, want)
        }),
    )
}

/// `drone.laws.reaches_a_new_height case[1]`: the row's values.
fn case_16(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = crate::units::FloatM(-(Float::new(2.0)));
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::drone::laws::reaches_a_new_height(m, a0))?;
            rt::digest::row(m, &got);
            let want: () = ();
            rt::row_value(got, want)
        }),
    )
}

/// `drone.laws.holds_its_place case[0]`: the row's values.
fn case_17(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = crate::units::FloatMPerS(Float::new(6.0));
    let a1 = crate::units::FloatMPerS(Float::new(2.0));
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::drone::laws::holds_its_place(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: () = ();
            rt::row_value(got, want)
        }),
    )
}

/// `drone.laws.holds_its_place case[1]`: the row's values.
fn case_18(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = crate::units::FloatMPerS(Float::new(6.0));
    let a1 = crate::units::FloatMPerS(-(Float::new(2.0)));
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::drone::laws::holds_its_place(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: () = ();
            rt::row_value(got, want)
        }),
    )
}

/// `drone.laws.holds_its_place case[2]`: the row's values.
fn case_19(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = crate::units::FloatMPerS(-(Float::new(6.0)));
    let a1 = crate::units::FloatMPerS(Float::new(0.0));
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::drone::laws::holds_its_place(m, a0, a1))?;
            rt::digest::row(m, &got);
            let want: () = ();
            rt::row_value(got, want)
        }),
    )
}

/// The parameters of `drone.laws.a_lost_reading_is_over_with_its_period`.
fn law_7(m: &mut Machine, draw: &mut Draw<'_>) -> R<Claim<Machine>> {
    let a0 = crate::draw::learned(m, draw)?;
    rt::digest::value("l", &a0);
    let a1 = crate::draw::range_0_3(m, draw)?;
    rt::digest::value("next", &a1);
    Ok(
        Box::new(move |m: &mut Machine| crate::drone::laws::a_lost_reading_is_over_with_its_period(
            m,
            a0,
            a1,
        )),
    )
}

/// The parameters of `drone.laws.a_lost_reading_is_no_matter`.
fn law_8(m: &mut Machine, draw: &mut Draw<'_>) -> R<Claim<Machine>> {
    let a0 = crate::draw::lean(m, draw)?;
    rt::digest::value("lean", &a0);
    let a1 = crate::draw::speed(m, draw)?;
    rt::digest::value("vx", &a1);
    let a2 = crate::draw::climb(m, draw)?;
    rt::digest::value("vz", &a2);
    let a3 = crate::draw::seed(m, draw)?;
    rt::digest::value("seed", &a3);
    let a4 = crate::draw::range_1_40(m, draw)?;
    rt::digest::value("when", &a4);
    Ok(
        Box::new(move |m: &mut Machine| crate::drone::laws::a_lost_reading_is_no_matter(
            m,
            a0,
            a1,
            a2,
            a3,
            a4,
        )),
    )
}

/// `drone.pilot.aim case[0]`.
fn case_25(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::drone::pilot::aim(
            &[
                crate::drone::pilot::Point {
                    x: crate::units::FloatM(Float::new(5.0)),
                    z: crate::units::FloatM(Float::new(10.0)),
                },
            ],
            0,
        ),
    )?;
    rt::digest::reply(&got);
    let want: crate::drone::pilot::Point = crate::drone::pilot::Point {
        x: crate::units::FloatM(Float::new(5.0)),
        z: crate::units::FloatM(Float::new(10.0)),
    };
    rt::row_value(got, want)
}

/// `drone.pilot.aim case[1]`.
fn case_26(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::drone::pilot::aim(
            &[
                crate::drone::pilot::Point {
                    x: crate::units::FloatM(Float::new(5.0)),
                    z: crate::units::FloatM(Float::new(1.9)),
                },
            ],
            0,
        ),
    )?;
    rt::digest::reply(&got);
    let want: crate::drone::pilot::Point = crate::drone::pilot::Point {
        x: crate::units::FloatM(Float::new(5.0)),
        z: crate::units::FloatM(Float::new(2.0)),
    };
    rt::row_value(got, want)
}

/// `drone.pilot.aim case[2]`.
fn case_27(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::drone::pilot::aim(
            &[
                crate::drone::pilot::Point {
                    x: crate::units::FloatM(Float::new(5.0)),
                    z: crate::units::FloatM(Float::new(119.0)),
                },
            ],
            0,
        ),
    )?;
    rt::digest::reply(&got);
    let want: crate::drone::pilot::Point = crate::drone::pilot::Point {
        x: crate::units::FloatM(Float::new(5.0)),
        z: crate::units::FloatM(Float::new(118.0)),
    };
    rt::row_value(got, want)
}

/// `drone.pilot.aim case[3]`.
fn case_28(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::drone::pilot::aim(&Vec::<crate::drone::pilot::Point>::new(), 0),
    )?;
    rt::digest::reply(&got);
    let want: crate::drone::pilot::Point = crate::drone::pilot::Point {
        x: crate::units::FloatM(Float::new(0.0)),
        z: crate::units::FloatM(Float::new(2.0)),
    };
    rt::row_value(got, want)
}

/// `drone.pilot.is_near case[0]`.
fn case_29(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::drone::pilot::is_near(
            &(crate::drone::pilot::Reading {
                x: crate::units::FloatM(Float::new(3.5)),
                z: crate::units::FloatM(Float::new(10.0)),
                lean: crate::units::FloatRad(Float::new(0.0)),
                vx: crate::units::FloatMPerS(Float::new(0.0)),
                vz: crate::units::FloatMPerS(Float::new(0.0)),
                turn: crate::units::FloatRadPerS(Float::new(0.0)),
            }),
            &(crate::drone::pilot::Point {
                x: crate::units::FloatM(Float::new(3.0)),
                z: crate::units::FloatM(Float::new(10.0)),
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: bool = true;
    rt::row_value(got, want)
}

/// `drone.pilot.is_near case[1]`.
fn case_30(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::drone::pilot::is_near(
            &(crate::drone::pilot::Reading {
                x: crate::units::FloatM(Float::new(3.0)),
                z: crate::units::FloatM(Float::new(9.4)),
                lean: crate::units::FloatRad(Float::new(0.0)),
                vx: crate::units::FloatMPerS(Float::new(0.0)),
                vz: crate::units::FloatMPerS(Float::new(0.0)),
                turn: crate::units::FloatRadPerS(Float::new(0.0)),
            }),
            &(crate::drone::pilot::Point {
                x: crate::units::FloatM(Float::new(3.0)),
                z: crate::units::FloatM(Float::new(10.0)),
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: bool = false;
    rt::row_value(got, want)
}

/// `drone.plan.read case[0]`.
fn case_31(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::drone::plan::read("0,10 20,10"))?;
    rt::digest::reply(&got);
    let want: Vec<crate::drone::pilot::Point> = vec![
        crate::drone::pilot::Point {
            x: crate::units::FloatM(Float::new(0.0)),
            z: crate::units::FloatM(Float::new(10.0)),
        },
        crate::drone::pilot::Point {
            x: crate::units::FloatM(Float::new(20.0)),
            z: crate::units::FloatM(Float::new(10.0)),
        },
    ];
    rt::row_value(got, want)
}

/// `drone.plan.read case[1]`.
fn case_32(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::drone::plan::read(" 0,10   -2.5,0.25 "))?;
    rt::digest::reply(&got);
    let want: Vec<crate::drone::pilot::Point> = vec![
        crate::drone::pilot::Point {
            x: crate::units::FloatM(Float::new(0.0)),
            z: crate::units::FloatM(Float::new(10.0)),
        },
        crate::drone::pilot::Point {
            x: crate::units::FloatM(-(Float::new(2.5))),
            z: crate::units::FloatM(Float::new(0.25)),
        },
    ];
    rt::row_value(got, want)
}

/// `drone.plan.read case[2]`.
fn case_33(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::drone::plan::read("0,10"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NoPlan", vec![])
}

/// `drone.plan.read case[3]`.
fn case_34(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::drone::plan::read(""))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NoPlan", vec![])
}

/// `drone.plan.read case[4]`.
fn case_35(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::drone::plan::read("0,10 20"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NoPlan", vec![])
}

/// `drone.plan.read case[5]`.
fn case_36(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::drone::plan::read("0,10 20,10,5"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NoPlan", vec![])
}

/// `drone.plan.read case[6]`.
fn case_37(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::drone::plan::read("0,10 x,10"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NoPlan", vec![])
}

/// `drone.plan.read case[7]`.
fn case_38(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::drone::plan::read("0,10 1.,10"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NoPlan", vec![])
}

/// `drone.plan.read case[8]`.
fn case_39(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::drone::plan::read("0,10 1.2.3,10"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NoPlan", vec![])
}

/// `drone.plan.read case[9]`.
fn case_40(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::drone::plan::read("0,10 1.2345,10"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NoPlan", vec![])
}

/// `drone.plan.read case[10]`.
fn case_41(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::drone::plan::read("0,10 --1,10"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NoPlan", vec![])
}

/// `drone.plan.read case[11]`.
fn case_42(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::drone::plan::read("0,10 1000,10"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NoPlan", vec![])
}

/// Every test, by number.
pub static TESTS: &[TestDecl<Machine>] = &[
    TestDecl {
        name: "drone.air.as_published",
        has_params: false,
        given: &[],
        run: crate::drone::air::as_published,
    },
    TestDecl {
        name: "drone.body.falls_against_the_air",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "drone.flight.as_another_program_flies_it",
        has_params: false,
        given: &[],
        run: crate::drone::flight::as_another_program_flies_it,
    },
    TestDecl {
        name: "drone.laws.it_learns_while_a_motor_has_room",
        has_params: false,
        given: &[],
        run: crate::drone::laws::it_learns_while_a_motor_has_room,
    },
    TestDecl {
        name: "drone.laws.reaches_a_new_height",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "drone.laws.holds_its_place",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "drone.log.what_a_flight_says",
        has_params: false,
        given: &[],
        run: crate::drone::log::what_a_flight_says,
    },
    TestDecl {
        name: "drone.log.how_long_it_flies",
        has_params: false,
        given: &[],
        run: crate::drone::log::how_long_it_flies,
    },
    TestDecl {
        name: "drone.log.counts_points_in_their_order",
        has_params: false,
        given: &[],
        run: crate::drone::log::counts_points_in_their_order,
    },
    TestDecl {
        name: "drone.plan.the_most_points",
        has_params: false,
        given: &[],
        run: crate::drone::plan::the_most_points,
    },
    TestDecl {
        name: "drone.world.one_reading_is_lost",
        has_params: false,
        given: &[],
        run: crate::drone::world::one_reading_is_lost,
    },
];

/// Every law over traces, by number.
pub static LAWS: &[LawDecl<Machine>] = &[];

/// Every check, in the order `spec-lang test` runs them.
pub static CHECKS: &[Check<Machine>] = &[
    Check {
        name: "drone.air.swing case[0]",
        what: What::Case(case_0),
    },
    Check {
        name: "drone.air.swing case[1]",
        what: What::Case(case_1),
    },
    Check {
        name: "drone.air.as_published",
        what: What::Test(0),
    },
    Check {
        name: "drone.body.a_parabola",
        what: What::Claim {
            law: "drone.body.a_parabola",
            has_params: true,
            mentions: Mentions {
                ints: &[
                    0, 1, 2, 3, 4, 6, 12, 20, 30, 42, 50, 56, 72, 90, 110, 132, 156, 182,
                    210, 240, 272,
                ],
                times: &[0, 20000000, 40000000, 1000000000],
                fractions: &[
                    (-10, 1),
                    (-8, 1),
                    (-4, 1),
                    (-1, 1),
                    (0, 1),
                    (10111331243979753_i128, 5000000000000000000000000000000000000_i128),
                    (3038550253151983_i128, 50000000000000000000000000_i128),
                    (1, 1000000000),
                    (1, 250),
                    (3, 25),
                    (1, 5),
                    (1, 2),
                    (1, 1),
                    (1963495408417657_i128, 1250000000000000_i128),
                    (7853981633974483_i128, 5000000000000000_i128),
                    (981, 400),
                    (4, 1),
                    (5, 1),
                    (8, 1),
                    (981, 100),
                    (10, 1),
                    (50, 1),
                ],
                consts: crate::seen::law_0,
                ..Mentions::NONE
            },
            draw: law_0,
        },
    },
    Check {
        name: "drone.body.a_steady_twist",
        what: What::Claim {
            law: "drone.body.a_steady_twist",
            has_params: true,
            mentions: Mentions {
                ints: &[
                    0, 1, 2, 3, 4, 6, 12, 20, 25, 30, 42, 56, 72, 90, 110, 132, 156, 182,
                    210, 240, 272,
                ],
                times: &[0, 20000000, 40000000, 1000000000],
                fractions: &[
                    (-8, 1),
                    (-4, 1),
                    (0, 1),
                    (10111331243979753_i128, 5000000000000000000000000000000000000_i128),
                    (3038550253151983_i128, 50000000000000000000000000_i128),
                    (1, 1000000000),
                    (1, 250),
                    (3, 25),
                    (1, 5),
                    (1, 2),
                    (1, 1),
                    (1963495408417657_i128, 1250000000000000_i128),
                    (7853981633974483_i128, 5000000000000000_i128),
                    (981, 400),
                    (4, 1),
                    (5, 1),
                    (8, 1),
                    (981, 100),
                    (50, 1),
                ],
                consts: crate::seen::law_1,
                ..Mentions::NONE
            },
            draw: law_1,
        },
    },
    Check {
        name: "drone.body.falls_against_the_air case[0]",
        what: What::TestCase {
            test: 1,
            args: case_5,
        },
    },
    Check {
        name: "drone.body.falls_against_the_air case[1]",
        what: What::TestCase {
            test: 1,
            args: case_6,
        },
    },
    Check {
        name: "drone.body.falls_against_the_air case[2]",
        what: What::TestCase {
            test: 1,
            args: case_7,
        },
    },
    Check {
        name: "drone.flight.as_another_program_flies_it",
        what: What::Test(2),
    },
    Check {
        name: "drone.laws.never_below_the_ground",
        what: What::Claim {
            law: "drone.laws.never_below_the_ground",
            has_params: true,
            mentions: Mentions {
                ints: &[
                    0, 1, 2, 3, 4, 6, 12, 20, 30, 42, 50, 56, 72, 90, 110, 132, 156, 182,
                    210, 240, 272, 16807, 2147483646, 2147483647,
                ],
                times: &[0, 20000000, 40000000, 1000000000, 1500000000],
                fractions: &[
                    (-100, 1),
                    (-8, 1),
                    (-6, 1),
                    (-4, 1),
                    (-3, 1),
                    (-7, 20),
                    (0, 1),
                    (10111331243979753_i128, 5000000000000000000000000000000000000_i128),
                    (3038550253151983_i128, 50000000000000000000000000_i128),
                    (1, 250),
                    (1, 10),
                    (3, 25),
                    (1, 5),
                    (7, 20),
                    (1, 2),
                    (3, 5),
                    (1, 1),
                    (1963495408417657_i128, 1250000000000000_i128),
                    (7853981633974483_i128, 5000000000000000_i128),
                    (8, 5),
                    (9, 5),
                    (2, 1),
                    (981, 400),
                    (3, 1),
                    (16, 5),
                    (4, 1),
                    (5, 1),
                    (6, 1),
                    (8, 1),
                    (981, 100),
                    (14, 1),
                    (20, 1),
                    (80, 1),
                    (118, 1),
                ],
                consts: crate::seen::law_2,
                ..Mentions::NONE
            },
            draw: law_2,
        },
    },
    Check {
        name: "drone.laws.never_above_the_ceiling",
        what: What::Claim {
            law: "drone.laws.never_above_the_ceiling",
            has_params: true,
            mentions: Mentions {
                ints: &[
                    0, 1, 2, 3, 4, 6, 12, 20, 30, 42, 50, 56, 72, 90, 110, 132, 156, 182,
                    210, 240, 272, 16807, 2147483646, 2147483647,
                ],
                times: &[0, 20000000, 40000000, 1000000000, 1500000000],
                fractions: &[
                    (-8, 1),
                    (-6, 1),
                    (-4, 1),
                    (-3, 1),
                    (-7, 20),
                    (0, 1),
                    (10111331243979753_i128, 5000000000000000000000000000000000000_i128),
                    (3038550253151983_i128, 50000000000000000000000000_i128),
                    (1, 250),
                    (1, 10),
                    (3, 25),
                    (1, 5),
                    (7, 20),
                    (1, 2),
                    (3, 5),
                    (1, 1),
                    (1963495408417657_i128, 1250000000000000_i128),
                    (7853981633974483_i128, 5000000000000000_i128),
                    (8, 5),
                    (9, 5),
                    (2, 1),
                    (981, 400),
                    (3, 1),
                    (16, 5),
                    (4, 1),
                    (5, 1),
                    (6, 1),
                    (8, 1),
                    (981, 100),
                    (14, 1),
                    (80, 1),
                    (100, 1),
                    (114, 1),
                    (118, 1),
                    (120, 1),
                    (300, 1),
                ],
                consts: crate::seen::law_3,
                ..Mentions::NONE
            },
            draw: law_3,
        },
    },
    Check {
        name: "drone.laws.within_what_the_motors_give",
        what: What::Claim {
            law: "drone.laws.within_what_the_motors_give",
            has_params: true,
            mentions: Mentions {
                ints: &[
                    0, 1, 2, 4, 6, 12, 20, 30, 42, 56, 72, 90, 110, 132, 156, 182, 210,
                    240, 272,
                ],
                times: &[20000000],
                fractions: &[
                    (-50, 1),
                    (-20, 1),
                    (-10, 1),
                    (-5, 1),
                    (-3, 1),
                    (0, 1),
                    (10111331243979753_i128, 5000000000000000000000000000000000000_i128),
                    (3038550253151983_i128, 50000000000000000000000000_i128),
                    (1, 250),
                    (3, 25),
                    (7, 20),
                    (1, 2),
                    (3, 5),
                    (1, 1),
                    (1963495408417657_i128, 1250000000000000_i128),
                    (7853981633974483_i128, 5000000000000000_i128),
                    (8, 5),
                    (9, 5),
                    (2, 1),
                    (981, 400),
                    (3, 1),
                    (16, 5),
                    (5, 1),
                    (6, 1),
                    (981, 100),
                    (10, 1),
                    (14, 1),
                    (20, 1),
                    (50, 1),
                    (80, 1),
                    (118, 1),
                    (120, 1),
                ],
                consts: crate::seen::law_4,
                ..Mentions::NONE
            },
            draw: law_4,
        },
    },
    Check {
        name: "drone.laws.nothing_builds_up",
        what: What::Claim {
            law: "drone.laws.nothing_builds_up",
            has_params: true,
            mentions: Mentions {
                ints: &[
                    0, 1, 2, 4, 6, 12, 20, 30, 42, 56, 72, 90, 110, 132, 156, 182, 210,
                    240, 272,
                ],
                times: &[20000000],
                fractions: &[
                    (-50, 1),
                    (-20, 1),
                    (-10, 1),
                    (-5, 1),
                    (-3, 1),
                    (0, 1),
                    (10111331243979753_i128, 5000000000000000000000000000000000000_i128),
                    (3038550253151983_i128, 50000000000000000000000000_i128),
                    (1, 250),
                    (3, 25),
                    (7, 20),
                    (1, 2),
                    (3, 5),
                    (1, 1),
                    (1963495408417657_i128, 1250000000000000_i128),
                    (7853981633974483_i128, 5000000000000000_i128),
                    (8, 5),
                    (9, 5),
                    (2, 1),
                    (981, 400),
                    (3, 1),
                    (16, 5),
                    (5, 1),
                    (6, 1),
                    (981, 100),
                    (10, 1),
                    (14, 1),
                    (20, 1),
                    (50, 1),
                    (80, 1),
                    (118, 1),
                    (120, 1),
                ],
                consts: crate::seen::law_5,
                ..Mentions::NONE
            },
            draw: law_5,
        },
    },
    Check {
        name: "drone.laws.it_learns_while_a_motor_has_room",
        what: What::Test(3),
    },
    Check {
        name: "drone.laws.back_after_a_gust",
        what: What::Claim {
            law: "drone.laws.back_after_a_gust",
            has_params: true,
            mentions: Mentions {
                ints: &[
                    0, 1, 2, 3, 4, 6, 12, 20, 30, 42, 50, 56, 72, 90, 110, 132, 156, 182,
                    210, 240, 272, 16807, 2147483646, 2147483647,
                ],
                times: &[
                    0, 20000000, 40000000, 1000000000, 3000000000_i128, 3300000000_i128,
                ],
                fractions: &[
                    (-8, 1),
                    (-4, 1),
                    (0, 1),
                    (10111331243979753_i128, 5000000000000000000000000000000000000_i128),
                    (3038550253151983_i128, 50000000000000000000000000_i128),
                    (1, 250),
                    (1, 10),
                    (3, 25),
                    (1, 5),
                    (7, 20),
                    (1, 2),
                    (3, 5),
                    (1, 1),
                    (1963495408417657_i128, 1250000000000000_i128),
                    (7853981633974483_i128, 5000000000000000_i128),
                    (8, 5),
                    (9, 5),
                    (2, 1),
                    (981, 400),
                    (3, 1),
                    (16, 5),
                    (4, 1),
                    (5, 1),
                    (6, 1),
                    (8, 1),
                    (981, 100),
                    (10, 1),
                    (14, 1),
                    (80, 1),
                    (118, 1),
                ],
                consts: crate::seen::law_6,
                ..Mentions::NONE
            },
            draw: law_6,
        },
    },
    Check {
        name: "drone.laws.reaches_a_new_height case[0]",
        what: What::TestCase {
            test: 4,
            args: case_15,
        },
    },
    Check {
        name: "drone.laws.reaches_a_new_height case[1]",
        what: What::TestCase {
            test: 4,
            args: case_16,
        },
    },
    Check {
        name: "drone.laws.holds_its_place case[0]",
        what: What::TestCase {
            test: 5,
            args: case_17,
        },
    },
    Check {
        name: "drone.laws.holds_its_place case[1]",
        what: What::TestCase {
            test: 5,
            args: case_18,
        },
    },
    Check {
        name: "drone.laws.holds_its_place case[2]",
        what: What::TestCase {
            test: 5,
            args: case_19,
        },
    },
    Check {
        name: "drone.laws.a_lost_reading_is_over_with_its_period",
        what: What::Claim {
            law: "drone.laws.a_lost_reading_is_over_with_its_period",
            has_params: true,
            mentions: Mentions {
                ints: &[
                    0, 1, 2, 3, 4, 6, 12, 20, 30, 42, 56, 72, 90, 110, 132, 156, 182,
                    210, 240, 272,
                ],
                times: &[20000000],
                fractions: &[
                    (-5, 1),
                    (0, 1),
                    (10111331243979753_i128, 5000000000000000000000000000000000000_i128),
                    (3038550253151983_i128, 50000000000000000000000000_i128),
                    (1, 250),
                    (3, 25),
                    (7, 20),
                    (1, 2),
                    (3, 5),
                    (1, 1),
                    (1963495408417657_i128, 1250000000000000_i128),
                    (7853981633974483_i128, 5000000000000000_i128),
                    (8, 5),
                    (9, 5),
                    (2, 1),
                    (981, 400),
                    (3, 1),
                    (16, 5),
                    (5, 1),
                    (6, 1),
                    (981, 100),
                    (10, 1),
                    (14, 1),
                    (80, 1),
                    (118, 1),
                ],
                consts: crate::seen::law_7,
                ..Mentions::NONE
            },
            draw: law_7,
        },
    },
    Check {
        name: "drone.laws.a_lost_reading_is_no_matter",
        what: What::Claim {
            law: "drone.laws.a_lost_reading_is_no_matter",
            has_params: true,
            mentions: Mentions {
                ints: &[
                    0, 1, 2, 3, 4, 6, 12, 20, 30, 40, 42, 50, 56, 72, 90, 110, 132, 156,
                    182, 210, 240, 272, 16807, 2147483646, 2147483647,
                ],
                times: &[0, 20000000, 40000000, 1000000000],
                fractions: &[
                    (-8, 1),
                    (-6, 1),
                    (-4, 1),
                    (-3, 1),
                    (-7, 20),
                    (0, 1),
                    (10111331243979753_i128, 5000000000000000000000000000000000000_i128),
                    (3038550253151983_i128, 50000000000000000000000000_i128),
                    (1, 250),
                    (1, 20),
                    (1, 10),
                    (3, 25),
                    (1, 5),
                    (7, 20),
                    (1, 2),
                    (3, 5),
                    (1, 1),
                    (1963495408417657_i128, 1250000000000000_i128),
                    (7853981633974483_i128, 5000000000000000_i128),
                    (8, 5),
                    (9, 5),
                    (2, 1),
                    (981, 400),
                    (3, 1),
                    (16, 5),
                    (4, 1),
                    (5, 1),
                    (6, 1),
                    (8, 1),
                    (981, 100),
                    (14, 1),
                    (50, 1),
                    (52, 1),
                    (80, 1),
                    (118, 1),
                ],
                consts: crate::seen::law_8,
                ..Mentions::NONE
            },
            draw: law_8,
        },
    },
    Check {
        name: "drone.log.what_a_flight_says",
        what: What::Test(6),
    },
    Check {
        name: "drone.log.how_long_it_flies",
        what: What::Test(7),
    },
    Check {
        name: "drone.log.counts_points_in_their_order",
        what: What::Test(8),
    },
    Check {
        name: "drone.pilot.aim case[0]",
        what: What::Case(case_25),
    },
    Check {
        name: "drone.pilot.aim case[1]",
        what: What::Case(case_26),
    },
    Check {
        name: "drone.pilot.aim case[2]",
        what: What::Case(case_27),
    },
    Check {
        name: "drone.pilot.aim case[3]",
        what: What::Case(case_28),
    },
    Check {
        name: "drone.pilot.is_near case[0]",
        what: What::Case(case_29),
    },
    Check {
        name: "drone.pilot.is_near case[1]",
        what: What::Case(case_30),
    },
    Check {
        name: "drone.plan.read case[0]",
        what: What::Case(case_31),
    },
    Check {
        name: "drone.plan.read case[1]",
        what: What::Case(case_32),
    },
    Check {
        name: "drone.plan.read case[2]",
        what: What::Case(case_33),
    },
    Check {
        name: "drone.plan.read case[3]",
        what: What::Case(case_34),
    },
    Check {
        name: "drone.plan.read case[4]",
        what: What::Case(case_35),
    },
    Check {
        name: "drone.plan.read case[5]",
        what: What::Case(case_36),
    },
    Check {
        name: "drone.plan.read case[6]",
        what: What::Case(case_37),
    },
    Check {
        name: "drone.plan.read case[7]",
        what: What::Case(case_38),
    },
    Check {
        name: "drone.plan.read case[8]",
        what: What::Case(case_39),
    },
    Check {
        name: "drone.plan.read case[9]",
        what: What::Case(case_40),
    },
    Check {
        name: "drone.plan.read case[10]",
        what: What::Case(case_41),
    },
    Check {
        name: "drone.plan.read case[11]",
        what: What::Case(case_42),
    },
    Check {
        name: "drone.plan.the_most_points",
        what: What::Test(9),
    },
    Check {
        name: "drone.world.one_reading_is_lost",
        what: What::Test(10),
    },
];
