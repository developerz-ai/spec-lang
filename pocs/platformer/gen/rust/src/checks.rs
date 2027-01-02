//! Every check of the program, as `spec-lang test` names and runs it.

use crate::rt::{self, Int, Opt, R};
use crate::machine::Machine;
use crate::rt::draw::Mentions;
use crate::rt::program::{Body, Check, Given, LawBody, LawDecl, TestDecl, What};
use crate::machine::{Draw, Trace};
use std::collections::BTreeSet;

/// `@given(hop.world.stage -> ..)` of `hop.world.past_the_first_ledge`.
fn given_35_0(m: &mut Machine) -> R<()> {
    let v = crate::hop::levels::meadow()?.to_owned();
    m.world.stage = v;
    Ok(())
}

/// `@given(hop.world.player -> ..)` of `hop.world.past_the_first_ledge`.
fn given_35_1(m: &mut Machine) -> R<()> {
    let v = crate::hop::model::Player::new(
        crate::hop::geom::Vec3::new(1090, 0, 0)?,
        None,
        Some(true),
        Some(6),
        None,
        None,
        None,
    )?;
    m.world.player = v;
    Ok(())
}

/// `@given(hop.world.stage -> ..)` of `hop.world.running_at_the_step`.
fn given_36_0(m: &mut Machine) -> R<()> {
    let v = crate::hop::levels::meadow()?.to_owned();
    m.world.stage = v;
    Ok(())
}

/// `@given(hop.world.player -> ..)` of `hop.world.running_at_the_step`.
fn given_36_1(m: &mut Machine) -> R<()> {
    let v = crate::hop::model::Player::new(
        crate::hop::geom::Vec3::new(2400, 0, 0)?,
        Some(crate::hop::geom::Vec3::new(16, 0, 0)?),
        Some(true),
        None,
        None,
        None,
        None,
    )?;
    m.world.player = v;
    Ok(())
}

/// `@given(hop.world.stage -> ..)` of `hop.world.under_a_low_ceiling`.
fn given_37_0(m: &mut Machine) -> R<()> {
    let v = crate::hop::model::Level::new(
        String::from("box"),
        crate::hop::geom::Vec3::new(0, 0, 0)?,
        vec![
            crate::hop::model::Solid {
                r#box: crate::hop::geom::Box_ {
                    lo: crate::hop::geom::Vec3::new(-512, -256, -512)?,
                    hi: crate::hop::geom::Vec3::new(512, 0, 512)?,
                },
                color: crate::hop::model::Rgb::new(0, 0, 0)?,
            },
            crate::hop::model::Solid {
                r#box: crate::hop::geom::Box_ {
                    lo: crate::hop::geom::Vec3::new(-512, 400, -512)?,
                    hi: crate::hop::geom::Vec3::new(512, 600, 512)?,
                },
                color: crate::hop::model::Rgb::new(0, 0, 0)?,
            },
        ],
        None,
        None,
        None,
        crate::hop::geom::Vec3::new(100000, 0, 0)?,
    )?;
    m.world.stage = v;
    Ok(())
}

/// `@given(hop.world.player -> ..)` of `hop.world.under_a_low_ceiling`.
fn given_37_1(m: &mut Machine) -> R<()> {
    let v = crate::hop::model::Player::new(
        crate::hop::geom::Vec3::new(0, 0, 0)?,
        None,
        Some(true),
        None,
        None,
        None,
        None,
    )?;
    m.world.player = v;
    Ok(())
}

/// `@given(hop.world.stage -> ..)` of `hop.world.riding_the_mover`.
fn given_38_0(m: &mut Machine) -> R<()> {
    let v = crate::hop::levels::ridge()?.to_owned();
    m.world.stage = v;
    Ok(())
}

/// `@given(hop.world.player -> ..)` of `hop.world.riding_the_mover`.
fn given_38_1(m: &mut Machine) -> R<()> {
    let v = crate::hop::model::Player::new(
        crate::hop::geom::Vec3::new(1600, 0, 0)?,
        None,
        Some(true),
        None,
        None,
        Some(Opt::Some(1)),
        None,
    )?;
    m.world.player = v;
    Ok(())
}

/// `@given(hop.world.stage -> ..)` of `hop.world.above_the_mover`.
fn given_39_0(m: &mut Machine) -> R<()> {
    let v = crate::hop::levels::ridge()?.to_owned();
    m.world.stage = v;
    Ok(())
}

/// `@given(hop.world.player -> ..)` of `hop.world.above_the_mover`.
fn given_39_1(m: &mut Machine) -> R<()> {
    let v = crate::hop::model::Player::new(
        crate::hop::geom::Vec3::new(1600, 200, 0)?,
        None,
        None,
        None,
        None,
        None,
        None,
    )?;
    m.world.player = v;
    Ok(())
}

/// `@given(hop.world.stage -> ..)` of `hop.world.at_the_third_gem`.
fn given_40_0(m: &mut Machine) -> R<()> {
    let v = crate::hop::levels::meadow()?.to_owned();
    m.world.stage = v;
    Ok(())
}

/// `@given(hop.world.player -> ..)` of `hop.world.at_the_third_gem`.
fn given_40_1(m: &mut Machine) -> R<()> {
    let v = crate::hop::model::Player::new(
        crate::hop::geom::Vec3::new(4608, 0, 0)?,
        None,
        Some(true),
        None,
        None,
        None,
        None,
    )?;
    m.world.player = v;
    Ok(())
}

/// `@given(hop.world.stage -> ..)` of `hop.world.at_the_third_gem_with_one_life`.
fn given_41_0(m: &mut Machine) -> R<()> {
    let v = crate::hop::levels::meadow()?.to_owned();
    m.world.stage = v;
    Ok(())
}

/// `@given(hop.world.lives -> ..)` of `hop.world.at_the_third_gem_with_one_life`.
fn given_41_1(m: &mut Machine) -> R<()> {
    let v = 1;
    rt::claim(crate::conform::range_0_3(&v)?, "the `@given` value of hop.world.lives")?;
    m.world.lives = v;
    Ok(())
}

/// `@given(hop.world.player -> ..)` of `hop.world.at_the_third_gem_with_one_life`.
fn given_41_2(m: &mut Machine) -> R<()> {
    let v = crate::hop::model::Player::new(
        crate::hop::geom::Vec3::new(4608, 0, 0)?,
        None,
        Some(true),
        None,
        None,
        None,
        None,
    )?;
    m.world.player = v;
    Ok(())
}

/// `@given(hop.world.stage -> ..)` of `hop.world.under_the_first_gem`.
fn given_42_0(m: &mut Machine) -> R<()> {
    let v = crate::hop::levels::meadow()?.to_owned();
    m.world.stage = v;
    Ok(())
}

/// `@given(hop.world.player -> ..)` of `hop.world.under_the_first_gem`.
fn given_42_1(m: &mut Machine) -> R<()> {
    let v = crate::hop::model::Player::new(
        crate::hop::geom::Vec3::new(2048, 0, 0)?,
        None,
        Some(true),
        None,
        None,
        None,
        None,
    )?;
    m.world.player = v;
    Ok(())
}

/// `@given(hop.world.stage -> ..)` of `hop.world.falling_on_the_crawler`.
fn given_43_0(m: &mut Machine) -> R<()> {
    let v = crate::hop::levels::meadow()?.to_owned();
    m.world.stage = v;
    Ok(())
}

/// `@given(hop.world.crawlers -> ..)` of `hop.world.falling_on_the_crawler`.
fn given_43_1(m: &mut Machine) -> R<()> {
    let v = rt::map_of(
        vec![
            (
                1,
                crate::hop::model::Crawler::new(
                    1,
                    crate::hop::geom::Vec3::new(3072, 256, 0)?,
                    2752,
                    3392,
                    1,
                    2,
                )?,
            ),
        ],
    );
    m.world.crawlers = v;
    Ok(())
}

/// `@given(hop.world.player -> ..)` of `hop.world.falling_on_the_crawler`.
fn given_43_2(m: &mut Machine) -> R<()> {
    let v = crate::hop::model::Player::new(
        crate::hop::geom::Vec3::new(3072, 400, 0)?,
        Some(crate::hop::geom::Vec3::new(0, -20, 0)?),
        None,
        None,
        None,
        None,
        None,
    )?;
    m.world.player = v;
    Ok(())
}

/// `@given(hop.world.stage -> ..)` of `hop.world.running_at_the_crawler`.
fn given_44_0(m: &mut Machine) -> R<()> {
    let v = crate::hop::levels::meadow()?.to_owned();
    m.world.stage = v;
    Ok(())
}

/// `@given(hop.world.crawlers -> ..)` of `hop.world.running_at_the_crawler`.
fn given_44_1(m: &mut Machine) -> R<()> {
    let v = rt::map_of(
        vec![
            (
                1,
                crate::hop::model::Crawler::new(
                    1,
                    crate::hop::geom::Vec3::new(3072, 256, 0)?,
                    2752,
                    3392,
                    1,
                    2,
                )?,
            ),
        ],
    );
    m.world.crawlers = v;
    Ok(())
}

/// `@given(hop.world.player -> ..)` of `hop.world.running_at_the_crawler`.
fn given_44_2(m: &mut Machine) -> R<()> {
    let v = crate::hop::model::Player::new(
        crate::hop::geom::Vec3::new(2900, 256, 0)?,
        Some(crate::hop::geom::Vec3::new(16, 0, 0)?),
        Some(true),
        None,
        None,
        None,
        None,
    )?;
    m.world.player = v;
    Ok(())
}

/// `@given(hop.world.stage -> ..)` of `hop.world.between_two_crawlers_at_the_flag`.
fn given_45_0(m: &mut Machine) -> R<()> {
    let v = crate::hop::levels::meadow()?.to_owned();
    m.world.stage = v;
    Ok(())
}

/// `@given(hop.world.crawlers -> ..)` of `hop.world.between_two_crawlers_at_the_flag`.
fn given_45_1(m: &mut Machine) -> R<()> {
    let v = rt::map_of(
        vec![
            (
                1,
                crate::hop::model::Crawler::new(
                    1,
                    crate::hop::geom::Vec3::new(5000, 0, 0)?,
                    4900,
                    5100,
                    1,
                    1,
                )?,
            ),
            (
                2,
                crate::hop::model::Crawler::new(
                    2,
                    crate::hop::geom::Vec3::new(5100, 0, 0)?,
                    4900,
                    5100,
                    1,
                    1,
                )?,
            ),
        ],
    );
    m.world.crawlers = v;
    Ok(())
}

/// `@given(hop.world.player -> ..)` of `hop.world.between_two_crawlers_at_the_flag`.
fn given_45_2(m: &mut Machine) -> R<()> {
    let v = crate::hop::model::Player::new(
        crate::hop::geom::Vec3::new(5050, 0, 0)?,
        None,
        Some(true),
        None,
        None,
        None,
        None,
    )?;
    m.world.player = v;
    Ok(())
}

/// `@given(hop.world.stage -> ..)` of `hop.world.falling_onto_the_line`.
fn given_46_0(m: &mut Machine) -> R<()> {
    let v = crate::hop::levels::meadow()?.to_owned();
    m.world.stage = v;
    Ok(())
}

/// `@given(hop.world.player -> ..)` of `hop.world.falling_onto_the_line`.
fn given_46_1(m: &mut Machine) -> R<()> {
    let v = crate::hop::model::Player::new(
        crate::hop::geom::Vec3::new(1280, -2002, 0)?,
        Some(crate::hop::geom::Vec3::new(0, -44, 0)?),
        None,
        None,
        None,
        None,
        None,
    )?;
    m.world.player = v;
    Ok(())
}

/// `@given(hop.world.stage -> ..)` of `hop.world.about_to_fall_out`.
fn given_47_0(m: &mut Machine) -> R<()> {
    let v = crate::hop::levels::meadow()?.to_owned();
    m.world.stage = v;
    Ok(())
}

/// `@given(hop.world.player -> ..)` of `hop.world.about_to_fall_out`.
fn given_47_1(m: &mut Machine) -> R<()> {
    let v = crate::hop::model::Player::new(
        crate::hop::geom::Vec3::new(1280, -2040, 0)?,
        Some(crate::hop::geom::Vec3::new(0, -48, 0)?),
        None,
        None,
        None,
        None,
        None,
    )?;
    m.world.player = v;
    Ok(())
}

/// `@given(hop.world.stage -> ..)` of `hop.world.about_to_fall_out_for_the_last_time`.
fn given_48_0(m: &mut Machine) -> R<()> {
    let v = crate::hop::levels::meadow()?.to_owned();
    m.world.stage = v;
    Ok(())
}

/// `@given(hop.world.lives -> ..)` of `hop.world.about_to_fall_out_for_the_last_time`.
fn given_48_1(m: &mut Machine) -> R<()> {
    let v = 1;
    rt::claim(crate::conform::range_0_3(&v)?, "the `@given` value of hop.world.lives")?;
    m.world.lives = v;
    Ok(())
}

/// `@given(hop.world.player -> ..)` of `hop.world.about_to_fall_out_for_the_last_time`.
fn given_48_2(m: &mut Machine) -> R<()> {
    let v = crate::hop::model::Player::new(
        crate::hop::geom::Vec3::new(1280, -2040, 0)?,
        Some(crate::hop::geom::Vec3::new(0, -48, 0)?),
        None,
        None,
        None,
        None,
        None,
    )?;
    m.world.player = v;
    Ok(())
}

/// `@given(hop.world.stage -> ..)` of `hop.world.beside_the_flag`.
fn given_49_0(m: &mut Machine) -> R<()> {
    let v = crate::hop::levels::meadow()?.to_owned();
    m.world.stage = v;
    Ok(())
}

/// `@given(hop.world.player -> ..)` of `hop.world.beside_the_flag`.
fn given_49_1(m: &mut Machine) -> R<()> {
    let v = crate::hop::model::Player::new(
        crate::hop::geom::Vec3::new(5000, 0, 0)?,
        None,
        Some(true),
        None,
        None,
        None,
        None,
    )?;
    m.world.player = v;
    Ok(())
}

/// `@given(hop.world.stage -> ..)` of `hop.world.about_to_fall_out_holding_a_gem`.
fn given_50_0(m: &mut Machine) -> R<()> {
    let v = crate::hop::levels::meadow()?.to_owned();
    m.world.stage = v;
    Ok(())
}

/// `@given(hop.world.taken -> ..)` of `hop.world.about_to_fall_out_holding_a_gem`.
fn given_50_1(m: &mut Machine) -> R<()> {
    let v = BTreeSet::from([1]);
    m.world.taken = v;
    Ok(())
}

/// `@given(hop.world.player -> ..)` of `hop.world.about_to_fall_out_holding_a_gem`.
fn given_50_2(m: &mut Machine) -> R<()> {
    let v = crate::hop::model::Player::new(
        crate::hop::geom::Vec3::new(1280, -2040, 0)?,
        Some(crate::hop::geom::Vec3::new(0, -48, 0)?),
        None,
        None,
        None,
        None,
        None,
    )?;
    m.world.player = v;
    Ok(())
}

/// `@given(hop.world.stage -> ..)` of `hop.world.rising_beside_the_crawler`.
fn given_51_0(m: &mut Machine) -> R<()> {
    let v = crate::hop::levels::meadow()?.to_owned();
    m.world.stage = v;
    Ok(())
}

/// `@given(hop.world.crawlers -> ..)` of `hop.world.rising_beside_the_crawler`.
fn given_51_1(m: &mut Machine) -> R<()> {
    let v = rt::map_of(
        vec![
            (
                1,
                crate::hop::model::Crawler::new(
                    1,
                    crate::hop::geom::Vec3::new(3072, 256, 0)?,
                    2752,
                    3392,
                    1,
                    2,
                )?,
            ),
        ],
    );
    m.world.crawlers = v;
    Ok(())
}

/// `@given(hop.world.player -> ..)` of `hop.world.rising_beside_the_crawler`.
fn given_51_2(m: &mut Machine) -> R<()> {
    let v = crate::hop::model::Player::new(
        crate::hop::geom::Vec3::new(2920, 330, 0)?,
        Some(crate::hop::geom::Vec3::new(0, 20, 0)?),
        None,
        None,
        None,
        None,
        None,
    )?;
    m.world.player = v;
    Ok(())
}

/// `@given(hop.world.stage -> ..)` of `hop.world.under_the_mover`.
fn given_52_0(m: &mut Machine) -> R<()> {
    let v = crate::hop::levels::ridge()?.to_owned();
    m.world.stage = v;
    Ok(())
}

/// `@given(hop.world.player -> ..)` of `hop.world.under_the_mover`.
fn given_52_1(m: &mut Machine) -> R<()> {
    let v = crate::hop::model::Player::new(
        crate::hop::geom::Vec3::new(1600, -200, 0)?,
        None,
        None,
        None,
        None,
        None,
        None,
    )?;
    m.world.player = v;
    Ok(())
}

/// `@given(hop.world.stage -> ..)` of `hop.world.falling_fast_onto_the_floor`.
fn given_53_0(m: &mut Machine) -> R<()> {
    let v = crate::hop::levels::meadow()?.to_owned();
    m.world.stage = v;
    Ok(())
}

/// `@given(hop.world.player -> ..)` of `hop.world.falling_fast_onto_the_floor`.
fn given_53_1(m: &mut Machine) -> R<()> {
    let v = crate::hop::model::Player::new(
        crate::hop::geom::Vec3::new(0, 400, 0)?,
        Some(crate::hop::geom::Vec3::new(0, -48, 0)?),
        None,
        None,
        None,
        None,
        None,
    )?;
    m.world.player = v;
    Ok(())
}

/// The parameters of `hop.laws.the_stage_is_a_level` besides its trace, drawn after it.
fn law_0(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::hop::laws::the_stage_is_a_level(
            m,
            t,
        )),
    )
}

/// The parameters of `hop.laws.every_start_is_alike` besides its trace, drawn after it.
fn law_1(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::hop::laws::every_start_is_alike(
            m,
            t,
        )),
    )
}

/// The parameters of `hop.laws.taken_only_grows` besides its trace, drawn after it.
fn law_2(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::hop::laws::taken_only_grows(
            m,
            t,
        )),
    )
}

/// The parameters of `hop.laws.lives_never_rise` besides its trace, drawn after it.
fn law_3(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::hop::laws::lives_never_rise(
            m,
            t,
        )),
    )
}

/// The parameters of `hop.laws.over_is_final` besides its trace, drawn after it.
fn law_4(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::hop::laws::over_is_final(
            m,
            t,
        )),
    )
}

/// The parameters of `hop.laws.one_tick_per_step` besides its trace, drawn after it.
fn law_5(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::hop::laws::one_tick_per_step(
            m,
            t,
        )),
    )
}

/// The parameters of `hop.world.a_fall_ends_near` besides its trace, drawn after it.
fn law_6(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::hop::world::a_fall_ends_near(
            m,
            t,
        )),
    )
}

/// The parameters of `hop.world.a_jump_starts_near` besides its trace, drawn after it.
fn law_7(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::hop::world::a_jump_starts_near(
            m,
            t,
        )),
    )
}

/// The parameters of `hop.world.crawlers_keep_their_beat` besides its trace, drawn after it.
fn law_8(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::hop::world::crawlers_keep_their_beat(
            m,
            t,
        )),
    )
}

/// The parameters of `hop.world.never_inside_a_solid` besides its trace, drawn after it.
fn law_9(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::hop::world::never_inside_a_solid(
            m,
            t,
        )),
    )
}

/// The parameters of `hop.world.speed_is_bounded` besides its trace, drawn after it.
fn law_10(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::hop::world::speed_is_bounded(
            m,
            t,
        )),
    )
}

/// The parameters of `hop.world.lost_means_no_lives` besides its trace, drawn after it.
fn law_11(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::hop::world::lost_means_no_lives(
            m,
            t,
        )),
    )
}

/// The parameters of `hop.world.taken_are_real_gems` besides its trace, drawn after it.
fn law_12(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::hop::world::taken_are_real_gems(
            m,
            t,
        )),
    )
}

/// `hop.geom.plus case[0]`.
fn case_0(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::hop::geom::plus(
            &crate::hop::geom::Vec3::new(1, 2, 3)?,
            &crate::hop::geom::Vec3::new(10, 20, 30)?,
        ),
    )?;
    rt::digest::reply(&got);
    let want: crate::hop::geom::Vec3 = crate::hop::geom::Vec3::new(11, 22, 33)?;
    rt::row_value(got, want)
}

/// `hop.geom.around_feet case[0]`.
fn case_1(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::hop::geom::around_feet(
            &crate::hop::geom::Vec3::new(0, 0, 0)?,
            &crate::hop::geom::Vec3::new(64, 192, 64)?,
        ),
    )?;
    rt::digest::reply(&got);
    let want: crate::hop::geom::Box_ = crate::hop::geom::Box_ {
        lo: crate::hop::geom::Vec3::new(-64, 0, -64)?,
        hi: crate::hop::geom::Vec3::new(64, 192, 64)?,
    };
    rt::row_value(got, want)
}

/// `hop.geom.around_centre case[0]`.
fn case_2(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::hop::geom::around_centre(&crate::hop::geom::Vec3::new(10, 20, 30)?, 2),
    )?;
    rt::digest::reply(&got);
    let want: crate::hop::geom::Box_ = crate::hop::geom::Box_ {
        lo: crate::hop::geom::Vec3::new(8, 18, 28)?,
        hi: crate::hop::geom::Vec3::new(12, 22, 32)?,
    };
    rt::row_value(got, want)
}

/// `hop.geom.overlaps case[0]`.
fn case_3(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::hop::geom::overlaps(
            &(crate::hop::geom::Box_ {
                lo: crate::hop::geom::Vec3::new(0, 0, 0)?,
                hi: crate::hop::geom::Vec3::new(2, 2, 2)?,
            }),
            &(crate::hop::geom::Box_ {
                lo: crate::hop::geom::Vec3::new(1, 1, 1)?,
                hi: crate::hop::geom::Vec3::new(3, 3, 3)?,
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: bool = true;
    rt::row_value(got, want)
}

/// `hop.geom.overlaps case[1]`.
fn case_4(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::hop::geom::overlaps(
            &(crate::hop::geom::Box_ {
                lo: crate::hop::geom::Vec3::new(0, 0, 0)?,
                hi: crate::hop::geom::Vec3::new(2, 2, 2)?,
            }),
            &(crate::hop::geom::Box_ {
                lo: crate::hop::geom::Vec3::new(2, 0, 0)?,
                hi: crate::hop::geom::Vec3::new(4, 2, 2)?,
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: bool = false;
    rt::row_value(got, want)
}

/// `hop.geom.touches case[0]`.
fn case_5(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::hop::geom::touches(
            &(crate::hop::geom::Box_ {
                lo: crate::hop::geom::Vec3::new(0, 0, 0)?,
                hi: crate::hop::geom::Vec3::new(2, 2, 2)?,
            }),
            &(crate::hop::geom::Box_ {
                lo: crate::hop::geom::Vec3::new(2, 0, 0)?,
                hi: crate::hop::geom::Vec3::new(4, 2, 2)?,
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: bool = true;
    rt::row_value(got, want)
}

/// `hop.geom.touches case[1]`.
fn case_6(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::hop::geom::touches(
            &(crate::hop::geom::Box_ {
                lo: crate::hop::geom::Vec3::new(0, 0, 0)?,
                hi: crate::hop::geom::Vec3::new(2, 2, 2)?,
            }),
            &(crate::hop::geom::Box_ {
                lo: crate::hop::geom::Vec3::new(3, 0, 0)?,
                hi: crate::hop::geom::Vec3::new(4, 2, 2)?,
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: bool = false;
    rt::row_value(got, want)
}

/// `hop.geom.triangle case[0]`.
fn case_7(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::hop::geom::triangle(0, 4))?;
    rt::digest::reply(&got);
    let want: Int = 0;
    rt::row_value(got, want)
}

/// `hop.geom.triangle case[1]`.
fn case_8(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::hop::geom::triangle(3, 4))?;
    rt::digest::reply(&got);
    let want: Int = 3;
    rt::row_value(got, want)
}

/// `hop.geom.triangle case[2]`.
fn case_9(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::hop::geom::triangle(4, 4))?;
    rt::digest::reply(&got);
    let want: Int = 4;
    rt::row_value(got, want)
}

/// `hop.geom.triangle case[3]`.
fn case_10(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::hop::geom::triangle(5, 4))?;
    rt::digest::reply(&got);
    let want: Int = 3;
    rt::row_value(got, want)
}

/// `hop.geom.triangle case[4]`.
fn case_11(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::hop::geom::triangle(8, 4))?;
    rt::digest::reply(&got);
    let want: Int = 0;
    rt::row_value(got, want)
}

/// `hop.geom.triangle case[5]`.
fn case_12(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::hop::geom::triangle(9, 4))?;
    rt::digest::reply(&got);
    let want: Int = 1;
    rt::row_value(got, want)
}

/// `hop.geom.approach case[0]`.
fn case_13(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::hop::geom::approach(0, 3, 2))?;
    rt::digest::reply(&got);
    let want: Int = 2;
    rt::row_value(got, want)
}

/// `hop.geom.approach case[1]`.
fn case_14(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::hop::geom::approach(5, 3, 2))?;
    rt::digest::reply(&got);
    let want: Int = 3;
    rt::row_value(got, want)
}

/// `hop.geom.approach case[2]`.
fn case_15(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::hop::geom::approach(5, 0, 2))?;
    rt::digest::reply(&got);
    let want: Int = 3;
    rt::row_value(got, want)
}

/// `hop.geom.approach case[3]`.
fn case_16(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::hop::geom::approach(-5, 0, 1))?;
    rt::digest::reply(&got);
    let want: Int = -4;
    rt::row_value(got, want)
}

/// `hop.geom.vec_text case[0]`.
fn case_17(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::hop::geom::vec_text(&crate::hop::geom::Vec3::new(1, -2, 3)?),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("1,-2,3");
    rt::row_value(got, want)
}

/// `hop.levels.q case[0]`.
fn case_24(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::hop::levels::q(4))?;
    rt::digest::reply(&got);
    let want: Int = 256;
    rt::row_value(got, want)
}

/// `hop.levels.q case[1]`.
fn case_25(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::hop::levels::q(-2))?;
    rt::digest::reply(&got);
    let want: Int = -128;
    rt::row_value(got, want)
}

/// `hop.physics.walk_target case[0]`.
fn case_26(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::hop::physics::walk_target(
            &crate::hop::model::Pad::new(None, None, None, None, None)?,
        ),
    )?;
    rt::digest::reply(&got);
    let want: crate::hop::geom::Vec3 = crate::hop::geom::Vec3::new(0, 0, 0)?;
    rt::row_value(got, want)
}

/// `hop.physics.walk_target case[1]`.
fn case_27(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::hop::physics::walk_target(
            &crate::hop::model::Pad::new(None, Some(true), None, None, None)?,
        ),
    )?;
    rt::digest::reply(&got);
    let want: crate::hop::geom::Vec3 = crate::hop::geom::Vec3::new(16, 0, 0)?;
    rt::row_value(got, want)
}

/// `hop.physics.walk_target case[2]`.
fn case_28(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::hop::physics::walk_target(
            &crate::hop::model::Pad::new(None, None, Some(true), None, None)?,
        ),
    )?;
    rt::digest::reply(&got);
    let want: crate::hop::geom::Vec3 = crate::hop::geom::Vec3::new(0, 0, -16)?;
    rt::row_value(got, want)
}

/// `hop.physics.walk_target case[3]`.
fn case_29(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::hop::physics::walk_target(
            &crate::hop::model::Pad::new(Some(true), None, Some(true), None, None)?,
        ),
    )?;
    rt::digest::reply(&got);
    let want: crate::hop::geom::Vec3 = crate::hop::geom::Vec3::new(-11, 0, -11)?;
    rt::row_value(got, want)
}

/// `hop.physics.walk_target case[4]`.
fn case_30(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::hop::physics::walk_target(
            &crate::hop::model::Pad::new(None, Some(true), None, Some(true), None)?,
        ),
    )?;
    rt::digest::reply(&got);
    let want: crate::hop::geom::Vec3 = crate::hop::geom::Vec3::new(11, 0, 11)?;
    rt::row_value(got, want)
}

/// `hop.physics.walk_target case[5]`.
fn case_31(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::hop::physics::walk_target(
            &crate::hop::model::Pad::new(Some(true), Some(true), None, None, None)?,
        ),
    )?;
    rt::digest::reply(&got);
    let want: crate::hop::geom::Vec3 = crate::hop::geom::Vec3::new(0, 0, 0)?;
    rt::row_value(got, want)
}

/// `hop.physics.facing case[0]`.
fn case_32(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::hop::physics::facing(
            &crate::hop::model::Pad::new(None, None, None, None, None)?,
            90,
        ),
    )?;
    rt::digest::reply(&got);
    let want: Int = 90;
    rt::row_value(got, want)
}

/// `hop.physics.facing case[1]`.
fn case_33(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::hop::physics::facing(
            &crate::hop::model::Pad::new(None, Some(true), None, None, None)?,
            90,
        ),
    )?;
    rt::digest::reply(&got);
    let want: Int = 0;
    rt::row_value(got, want)
}

/// `hop.physics.facing case[2]`.
fn case_34(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::hop::physics::facing(
            &crate::hop::model::Pad::new(None, None, Some(true), None, None)?,
            0,
        ),
    )?;
    rt::digest::reply(&got);
    let want: Int = 90;
    rt::row_value(got, want)
}

/// `hop.physics.facing case[3]`.
fn case_35(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::hop::physics::facing(
            &crate::hop::model::Pad::new(Some(true), None, None, Some(true), None)?,
            0,
        ),
    )?;
    rt::digest::reply(&got);
    let want: Int = 225;
    rt::row_value(got, want)
}

/// `hop.physics.facing case[4]`.
fn case_36(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::hop::physics::facing(
            &crate::hop::model::Pad::new(Some(true), None, Some(true), None, None)?,
            0,
        ),
    )?;
    rt::digest::reply(&got);
    let want: Int = 135;
    rt::row_value(got, want)
}

/// `hop.physics.facing case[5]`.
fn case_37(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::hop::physics::facing(
            &crate::hop::model::Pad::new(None, Some(true), Some(true), None, None)?,
            0,
        ),
    )?;
    rt::digest::reply(&got);
    let want: Int = 45;
    rt::row_value(got, want)
}

/// `hop.physics.facing case[6]`.
fn case_38(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::hop::physics::facing(
            &crate::hop::model::Pad::new(None, Some(true), None, Some(true), None)?,
            0,
        ),
    )?;
    rt::digest::reply(&got);
    let want: Int = 315;
    rt::row_value(got, want)
}

/// `hop.physics.facing case[7]`.
fn case_39(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::hop::physics::facing(
            &crate::hop::model::Pad::new(Some(true), None, None, None, None)?,
            0,
        ),
    )?;
    rt::digest::reply(&got);
    let want: Int = 180;
    rt::row_value(got, want)
}

/// `hop.physics.facing case[8]`.
fn case_40(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::hop::physics::facing(
            &crate::hop::model::Pad::new(None, None, None, Some(true), None)?,
            0,
        ),
    )?;
    rt::digest::reply(&got);
    let want: Int = 270;
    rt::row_value(got, want)
}

/// `hop.physics.patrol case[0]`.
fn case_41(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::hop::physics::patrol(
            &crate::hop::model::Crawler::new(
                1,
                crate::hop::geom::Vec3::new(0, 0, 0)?,
                -10,
                10,
                1,
                4,
            )?,
        ),
    )?;
    rt::digest::reply(&got);
    let want: crate::hop::model::Crawler = crate::hop::model::Crawler::new(
        1,
        crate::hop::geom::Vec3::new(4, 0, 0)?,
        -10,
        10,
        1,
        4,
    )?;
    rt::row_value(got, want)
}

/// `hop.physics.patrol case[1]`.
fn case_42(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::hop::physics::patrol(
            &crate::hop::model::Crawler::new(
                1,
                crate::hop::geom::Vec3::new(8, 0, 0)?,
                -10,
                10,
                1,
                4,
            )?,
        ),
    )?;
    rt::digest::reply(&got);
    let want: crate::hop::model::Crawler = crate::hop::model::Crawler::new(
        1,
        crate::hop::geom::Vec3::new(10, 0, 0)?,
        -10,
        10,
        -1,
        4,
    )?;
    rt::row_value(got, want)
}

/// `hop.physics.stomps case[0]`.
fn case_43(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::hop::physics::stomps(
            164,
            -1,
            &crate::hop::model::Crawler::new(
                1,
                crate::hop::geom::Vec3::new(0, 100, 0)?,
                0,
                0,
                1,
                1,
            )?,
        ),
    )?;
    rt::digest::reply(&got);
    let want: bool = true;
    rt::row_value(got, want)
}

/// `hop.physics.stomps case[1]`.
fn case_44(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::hop::physics::stomps(
            163,
            -1,
            &crate::hop::model::Crawler::new(
                1,
                crate::hop::geom::Vec3::new(0, 100, 0)?,
                0,
                0,
                1,
                1,
            )?,
        ),
    )?;
    rt::digest::reply(&got);
    let want: bool = false;
    rt::row_value(got, want)
}

/// `hop.physics.stomps case[2]`.
fn case_45(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::hop::physics::stomps(
            164,
            0,
            &crate::hop::model::Crawler::new(
                1,
                crate::hop::geom::Vec3::new(0, 100, 0)?,
                0,
                0,
                1,
                1,
            )?,
        ),
    )?;
    rt::digest::reply(&got);
    let want: bool = false;
    rt::row_value(got, want)
}

/// `hop.render.asset_name case[0]`.
fn case_46(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::hop::render::asset_name(&crate::hop::render::Asset::PipMesh),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("pip");
    rt::row_value(got, want)
}

/// `hop.render.asset_name case[1]`.
fn case_47(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::hop::render::asset_name(&crate::hop::render::Asset::CrawlerMesh),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("crawler");
    rt::row_value(got, want)
}

/// `hop.render.asset_name case[2]`.
fn case_48(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::hop::render::asset_name(&crate::hop::render::Asset::GemMesh),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("gem");
    rt::row_value(got, want)
}

/// `hop.render.asset_name case[3]`.
fn case_49(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::hop::render::asset_name(&crate::hop::render::Asset::FlagMesh),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("flag");
    rt::row_value(got, want)
}

/// `hop.render.bob case[0]`.
fn case_50(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::hop::render::bob(0))?;
    rt::digest::reply(&got);
    let want: Int = -32;
    rt::row_value(got, want)
}

/// `hop.render.bob case[1]`.
fn case_51(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::hop::render::bob(16))?;
    rt::digest::reply(&got);
    let want: Int = 0;
    rt::row_value(got, want)
}

/// `hop.render.bob case[2]`.
fn case_52(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::hop::render::bob(32))?;
    rt::digest::reply(&got);
    let want: Int = 32;
    rt::row_value(got, want)
}

/// `hop.render.bob case[3]`.
fn case_53(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::hop::render::bob(48))?;
    rt::digest::reply(&got);
    let want: Int = 0;
    rt::row_value(got, want)
}

/// `hop.render.draw_text case[0]`.
fn case_54(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::hop::render::draw_text(
            &(crate::hop::render::Draw::Cube {
                r#box: crate::hop::geom::Box_ {
                    lo: crate::hop::geom::Vec3::new(0, 0, 0)?,
                    hi: crate::hop::geom::Vec3::new(64, 64, 64)?,
                },
                color: crate::hop::model::Rgb::new(1, 2, 3)?,
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("cube 0,0,0 64,64,64 1,2,3");
    rt::row_value(got, want)
}

/// `hop.render.draw_text case[1]`.
fn case_55(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::hop::render::draw_text(
            &crate::hop::render::Draw::new_mesh(
                crate::hop::render::Asset::PipMesh,
                crate::hop::geom::Vec3::new(1, 2, 3)?,
                90,
            )?,
        ),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("mesh pip 1,2,3 90");
    rt::row_value(got, want)
}

/// `hop.tests.axes.a_wall_stops_a_run case[0]`: the row's values.
fn case_57(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = 24;
    let a1 = 16;
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::hop::tests::axes::a_wall_stops_a_run(m, a0, a1),
            )?;
            rt::digest::row(m, &got);
            let want: crate::hop::physics::Axis = crate::hop::physics::Axis {
                pos: 26,
                vel: 0,
            };
            rt::row_value(got, want)
        }),
    )
}

/// `hop.tests.axes.a_wall_stops_a_run case[1]`: the row's values.
fn case_58(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = 26;
    let a1 = 1;
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::hop::tests::axes::a_wall_stops_a_run(m, a0, a1),
            )?;
            rt::digest::row(m, &got);
            let want: crate::hop::physics::Axis = crate::hop::physics::Axis {
                pos: 26,
                vel: 0,
            };
            rt::row_value(got, want)
        }),
    )
}

/// `hop.tests.axes.a_wall_stops_a_run case[2]`: the row's values.
fn case_59(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = -24;
    let a1 = -16;
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::hop::tests::axes::a_wall_stops_a_run(m, a0, a1),
            )?;
            rt::digest::row(m, &got);
            let want: crate::hop::physics::Axis = crate::hop::physics::Axis {
                pos: -26,
                vel: 0,
            };
            rt::row_value(got, want)
        }),
    )
}

/// `hop.tests.axes.a_wall_stops_a_run case[3]`: the row's values.
fn case_60(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = 0;
    let a1 = 16;
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::hop::tests::axes::a_wall_stops_a_run(m, a0, a1),
            )?;
            rt::digest::row(m, &got);
            let want: crate::hop::physics::Axis = crate::hop::physics::Axis {
                pos: 16,
                vel: 16,
            };
            rt::row_value(got, want)
        }),
    )
}

/// `hop.tests.axes.a_wall_stops_a_run case[4]`: the row's values.
fn case_61(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = 0;
    let a1 = 1;
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::hop::tests::axes::a_wall_stops_a_run(m, a0, a1),
            )?;
            rt::digest::row(m, &got);
            let want: crate::hop::physics::Axis = crate::hop::physics::Axis {
                pos: 1,
                vel: 1,
            };
            rt::row_value(got, want)
        }),
    )
}

/// `hop.tests.axes.a_wall_stops_a_run case[5]`: the row's values.
fn case_62(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = 7;
    let a1 = 0;
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::hop::tests::axes::a_wall_stops_a_run(m, a0, a1),
            )?;
            rt::digest::row(m, &got);
            let want: crate::hop::physics::Axis = crate::hop::physics::Axis {
                pos: 7,
                vel: 0,
            };
            rt::row_value(got, want)
        }),
    )
}

/// `hop.tests.axes.floors_and_ceilings case[0]`: the row's values.
fn case_63(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = 20;
    let a1 = -48;
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::hop::tests::axes::floors_and_ceilings(m, a0, a1),
            )?;
            rt::digest::row(m, &got);
            let want: crate::hop::physics::Fall = crate::hop::physics::Fall {
                y: 10,
                vel: 0,
                grounded: true,
                riding: Opt::None,
            };
            rt::row_value(got, want)
        }),
    )
}

/// `hop.tests.axes.floors_and_ceilings case[1]`: the row's values.
fn case_64(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = 10;
    let a1 = -1;
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::hop::tests::axes::floors_and_ceilings(m, a0, a1),
            )?;
            rt::digest::row(m, &got);
            let want: crate::hop::physics::Fall = crate::hop::physics::Fall {
                y: 10,
                vel: 0,
                grounded: true,
                riding: Opt::None,
            };
            rt::row_value(got, want)
        }),
    )
}

/// `hop.tests.axes.floors_and_ceilings case[2]`: the row's values.
fn case_65(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = 100;
    let a1 = 20;
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::hop::tests::axes::floors_and_ceilings(m, a0, a1),
            )?;
            rt::digest::row(m, &got);
            let want: crate::hop::physics::Fall = crate::hop::physics::Fall {
                y: 108,
                vel: 0,
                grounded: false,
                riding: Opt::None,
            };
            rt::row_value(got, want)
        }),
    )
}

/// `hop.tests.axes.floors_and_ceilings case[3]`: the row's values.
fn case_66(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = 108;
    let a1 = 1;
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::hop::tests::axes::floors_and_ceilings(m, a0, a1),
            )?;
            rt::digest::row(m, &got);
            let want: crate::hop::physics::Fall = crate::hop::physics::Fall {
                y: 108,
                vel: 0,
                grounded: false,
                riding: Opt::None,
            };
            rt::row_value(got, want)
        }),
    )
}

/// `hop.tests.axes.floors_and_ceilings case[4]`: the row's values.
fn case_67(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = 50;
    let a1 = -2;
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::hop::tests::axes::floors_and_ceilings(m, a0, a1),
            )?;
            rt::digest::row(m, &got);
            let want: crate::hop::physics::Fall = crate::hop::physics::Fall {
                y: 48,
                vel: -2,
                grounded: false,
                riding: Opt::None,
            };
            rt::row_value(got, want)
        }),
    )
}

/// `hop.tests.axes.platforms_catch_from_above case[0]`: the row's values.
fn case_68(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = 20;
    let a1 = -48;
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::hop::tests::axes::platforms_catch_from_above(m, a0, a1),
            )?;
            rt::digest::row(m, &got);
            let want: crate::hop::physics::Fall = crate::hop::physics::Fall {
                y: 10,
                vel: 0,
                grounded: true,
                riding: Opt::Some(1),
            };
            rt::row_value(got, want)
        }),
    )
}

/// `hop.tests.axes.platforms_catch_from_above case[1]`: the row's values.
fn case_69(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = 10;
    let a1 = -1;
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::hop::tests::axes::platforms_catch_from_above(m, a0, a1),
            )?;
            rt::digest::row(m, &got);
            let want: crate::hop::physics::Fall = crate::hop::physics::Fall {
                y: 10,
                vel: 0,
                grounded: true,
                riding: Opt::Some(1),
            };
            rt::row_value(got, want)
        }),
    )
}

/// `hop.tests.axes.platforms_catch_from_above case[2]`: the row's values.
fn case_70(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = 9;
    let a1 = -1;
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::hop::tests::axes::platforms_catch_from_above(m, a0, a1),
            )?;
            rt::digest::row(m, &got);
            let want: crate::hop::physics::Fall = crate::hop::physics::Fall {
                y: 8,
                vel: -1,
                grounded: false,
                riding: Opt::None,
            };
            rt::row_value(got, want)
        }),
    )
}

/// `hop.tests.axes.platforms_catch_from_above case[3]`: the row's values.
fn case_71(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = 11;
    let a1 = -1;
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::hop::tests::axes::platforms_catch_from_above(m, a0, a1),
            )?;
            rt::digest::row(m, &got);
            let want: crate::hop::physics::Fall = crate::hop::physics::Fall {
                y: 10,
                vel: -1,
                grounded: false,
                riding: Opt::None,
            };
            rt::row_value(got, want)
        }),
    )
}

/// Arguments of `hop.tests.edge.touch_matches_raylib` drawn from its parameters' types.
fn draw_72(m: &mut Machine, draw: &mut Draw<'_>) -> R<Body<Machine>> {
    let a0 = crate::draw::r#box(m, draw)?;
    let a1 = crate::draw::r#box(m, draw)?;
    Ok(
        Box::new(move |m: &mut Machine| crate::hop::tests::edge::touch_matches_raylib(
            m,
            a0,
            a1,
        )),
    )
}

/// `hop.tests.moves.a_jump_counts_for_so_long case[0]`: the row's values.
fn case_80(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = 5;
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::hop::tests::moves::a_jump_counts_for_so_long(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: Int = 38;
            rt::row_value(got, want)
        }),
    )
}

/// `hop.tests.moves.a_jump_counts_for_so_long case[1]`: the row's values.
fn case_81(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = 6;
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::hop::tests::moves::a_jump_counts_for_so_long(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: Int = -14;
            rt::row_value(got, want)
        }),
    )
}

/// `hop.tests.runs.pad_of case[0]`.
fn case_89(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::hop::tests::runs::pad_of("-"))?;
    rt::digest::reply(&got);
    let want: crate::hop::model::Pad = crate::hop::model::Pad::new(
        None,
        None,
        None,
        None,
        None,
    )?;
    rt::row_value(got, want)
}

/// `hop.tests.runs.pad_of case[1]`.
fn case_90(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::hop::tests::runs::pad_of("RJ"))?;
    rt::digest::reply(&got);
    let want: crate::hop::model::Pad = crate::hop::model::Pad::new(
        None,
        Some(true),
        None,
        None,
        Some(true),
    )?;
    rt::row_value(got, want)
}

/// `hop.tests.runs.pad_of case[2]`.
fn case_91(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::hop::tests::runs::pad_of("LFB"))?;
    rt::digest::reply(&got);
    let want: crate::hop::model::Pad = crate::hop::model::Pad::new(
        Some(true),
        None,
        Some(true),
        Some(true),
        None,
    )?;
    rt::row_value(got, want)
}

/// Every test, by number.
pub static TESTS: &[TestDecl<Machine>] = &[
    TestDecl {
        name: "hop.tests.axes.boxes_meet_on_every_axis",
        has_params: false,
        given: &[],
        run: crate::hop::tests::axes::boxes_meet_on_every_axis,
    },
    TestDecl {
        name: "hop.tests.axes.a_wall_stops_a_run",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "hop.tests.axes.floors_and_ceilings",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "hop.tests.axes.platforms_catch_from_above",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "hop.tests.edge.touch_matches_raylib",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "hop.tests.moves.standing_still_stays_put",
        has_params: false,
        given: &[],
        run: crate::hop::tests::moves::standing_still_stays_put,
    },
    TestDecl {
        name: "hop.tests.moves.running_reaches_full_speed",
        has_params: false,
        given: &[],
        run: crate::hop::tests::moves::running_reaches_full_speed,
    },
    TestDecl {
        name: "hop.tests.moves.running_away_from_the_camera",
        has_params: false,
        given: &[],
        run: crate::hop::tests::moves::running_away_from_the_camera,
    },
    TestDecl {
        name: "hop.tests.moves.a_held_jump_peaks_at_380",
        has_params: false,
        given: &[],
        run: crate::hop::tests::moves::a_held_jump_peaks_at_380,
    },
    TestDecl {
        name: "hop.tests.moves.a_short_hop_peaks_at_94",
        has_params: false,
        given: &[],
        run: crate::hop::tests::moves::a_short_hop_peaks_at_94,
    },
    TestDecl {
        name: "hop.tests.moves.a_jump_needs_a_fresh_press",
        has_params: false,
        given: &[],
        run: crate::hop::tests::moves::a_jump_needs_a_fresh_press,
    },
    TestDecl {
        name: "hop.tests.moves.a_jump_just_after_the_edge_still_counts",
        has_params: false,
        given: &[Given::Test(35)],
        run: crate::hop::tests::moves::a_jump_just_after_the_edge_still_counts,
    },
    TestDecl {
        name: "hop.tests.moves.a_jump_counts_for_so_long",
        has_params: true,
        given: &[Given::Test(35)],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "hop.tests.moves.one_edge_one_jump",
        has_params: false,
        given: &[Given::Test(35)],
        run: crate::hop::tests::moves::one_edge_one_jump,
    },
    TestDecl {
        name: "hop.tests.moves.a_wall_stops_the_body_flush",
        has_params: false,
        given: &[Given::Test(36)],
        run: crate::hop::tests::moves::a_wall_stops_the_body_flush,
    },
    TestDecl {
        name: "hop.tests.moves.a_ceiling_stops_a_jump",
        has_params: false,
        given: &[Given::Test(37)],
        run: crate::hop::tests::moves::a_ceiling_stops_a_jump,
    },
    TestDecl {
        name: "hop.tests.moves.a_rider_moves_with_the_mover",
        has_params: false,
        given: &[Given::Test(38)],
        run: crate::hop::tests::moves::a_rider_moves_with_the_mover,
    },
    TestDecl {
        name: "hop.tests.moves.a_mover_catches_a_falling_body",
        has_params: false,
        given: &[Given::Test(39)],
        run: crate::hop::tests::moves::a_mover_catches_a_falling_body,
    },
    TestDecl {
        name: "hop.tests.moves.a_mover_never_catches_from_below",
        has_params: false,
        given: &[Given::Test(52)],
        run: crate::hop::tests::moves::a_mover_never_catches_from_below,
    },
    TestDecl {
        name: "hop.tests.moves.a_fast_fall_lands",
        has_params: false,
        given: &[Given::Test(53)],
        run: crate::hop::tests::moves::a_fast_fall_lands,
    },
    TestDecl {
        name: "hop.tests.runs.the_meadow_can_be_won",
        has_params: false,
        given: &[],
        run: crate::hop::tests::runs::the_meadow_can_be_won,
    },
    TestDecl {
        name: "hop.tests.runs.the_ridge_can_be_won",
        has_params: false,
        given: &[],
        run: crate::hop::tests::runs::the_ridge_can_be_won,
    },
    TestDecl {
        name: "hop.tests.touches.a_gem_is_taken_once",
        has_params: false,
        given: &[Given::Test(40)],
        run: crate::hop::tests::touches::a_gem_is_taken_once,
    },
    TestDecl {
        name: "hop.tests.touches.a_gem_gives_no_life",
        has_params: false,
        given: &[Given::Test(41)],
        run: crate::hop::tests::touches::a_gem_gives_no_life,
    },
    TestDecl {
        name: "hop.tests.touches.a_gem_is_not_taken_from_below",
        has_params: false,
        given: &[Given::Test(42)],
        run: crate::hop::tests::touches::a_gem_is_not_taken_from_below,
    },
    TestDecl {
        name: "hop.tests.touches.a_fall_keeps_the_gems",
        has_params: false,
        given: &[Given::Test(50)],
        run: crate::hop::tests::touches::a_fall_keeps_the_gems,
    },
    TestDecl {
        name: "hop.tests.touches.rising_into_a_crawler_hurts",
        has_params: false,
        given: &[Given::Test(51)],
        run: crate::hop::tests::touches::rising_into_a_crawler_hurts,
    },
    TestDecl {
        name: "hop.tests.touches.a_stomp_removes_the_crawler",
        has_params: false,
        given: &[Given::Test(43)],
        run: crate::hop::tests::touches::a_stomp_removes_the_crawler,
    },
    TestDecl {
        name: "hop.tests.touches.a_crawler_hurts_from_the_side",
        has_params: false,
        given: &[Given::Test(44)],
        run: crate::hop::tests::touches::a_crawler_hurts_from_the_side,
    },
    TestDecl {
        name: "hop.tests.touches.one_tick_costs_one_life",
        has_params: false,
        given: &[Given::Test(45)],
        run: crate::hop::tests::touches::one_tick_costs_one_life,
    },
    TestDecl {
        name: "hop.tests.touches.the_line_itself_is_no_fall",
        has_params: false,
        given: &[Given::Test(46)],
        run: crate::hop::tests::touches::the_line_itself_is_no_fall,
    },
    TestDecl {
        name: "hop.tests.touches.falling_out_costs_a_life",
        has_params: false,
        given: &[Given::Test(47)],
        run: crate::hop::tests::touches::falling_out_costs_a_life,
    },
    TestDecl {
        name: "hop.tests.touches.the_last_life_ends_the_game",
        has_params: false,
        given: &[Given::Test(48)],
        run: crate::hop::tests::touches::the_last_life_ends_the_game,
    },
    TestDecl {
        name: "hop.tests.touches.reaching_the_flag_wins",
        has_params: false,
        given: &[Given::Test(49)],
        run: crate::hop::tests::touches::reaching_the_flag_wins,
    },
    TestDecl {
        name: "hop.tests.touches.starting_again_resets_everything",
        has_params: false,
        given: &[],
        run: crate::hop::tests::touches::starting_again_resets_everything,
    },
    TestDecl {
        name: "hop.world.past_the_first_ledge",
        has_params: false,
        given: &[Given::State(given_35_0), Given::State(given_35_1)],
        run: crate::hop::world::past_the_first_ledge,
    },
    TestDecl {
        name: "hop.world.running_at_the_step",
        has_params: false,
        given: &[Given::State(given_36_0), Given::State(given_36_1)],
        run: crate::hop::world::running_at_the_step,
    },
    TestDecl {
        name: "hop.world.under_a_low_ceiling",
        has_params: false,
        given: &[Given::State(given_37_0), Given::State(given_37_1)],
        run: crate::hop::world::under_a_low_ceiling,
    },
    TestDecl {
        name: "hop.world.riding_the_mover",
        has_params: false,
        given: &[Given::State(given_38_0), Given::State(given_38_1)],
        run: crate::hop::world::riding_the_mover,
    },
    TestDecl {
        name: "hop.world.above_the_mover",
        has_params: false,
        given: &[Given::State(given_39_0), Given::State(given_39_1)],
        run: crate::hop::world::above_the_mover,
    },
    TestDecl {
        name: "hop.world.at_the_third_gem",
        has_params: false,
        given: &[Given::State(given_40_0), Given::State(given_40_1)],
        run: crate::hop::world::at_the_third_gem,
    },
    TestDecl {
        name: "hop.world.at_the_third_gem_with_one_life",
        has_params: false,
        given: &[
            Given::State(given_41_0),
            Given::State(given_41_1),
            Given::State(given_41_2),
        ],
        run: crate::hop::world::at_the_third_gem_with_one_life,
    },
    TestDecl {
        name: "hop.world.under_the_first_gem",
        has_params: false,
        given: &[Given::State(given_42_0), Given::State(given_42_1)],
        run: crate::hop::world::under_the_first_gem,
    },
    TestDecl {
        name: "hop.world.falling_on_the_crawler",
        has_params: false,
        given: &[
            Given::State(given_43_0),
            Given::State(given_43_1),
            Given::State(given_43_2),
        ],
        run: crate::hop::world::falling_on_the_crawler,
    },
    TestDecl {
        name: "hop.world.running_at_the_crawler",
        has_params: false,
        given: &[
            Given::State(given_44_0),
            Given::State(given_44_1),
            Given::State(given_44_2),
        ],
        run: crate::hop::world::running_at_the_crawler,
    },
    TestDecl {
        name: "hop.world.between_two_crawlers_at_the_flag",
        has_params: false,
        given: &[
            Given::State(given_45_0),
            Given::State(given_45_1),
            Given::State(given_45_2),
        ],
        run: crate::hop::world::between_two_crawlers_at_the_flag,
    },
    TestDecl {
        name: "hop.world.falling_onto_the_line",
        has_params: false,
        given: &[Given::State(given_46_0), Given::State(given_46_1)],
        run: crate::hop::world::falling_onto_the_line,
    },
    TestDecl {
        name: "hop.world.about_to_fall_out",
        has_params: false,
        given: &[Given::State(given_47_0), Given::State(given_47_1)],
        run: crate::hop::world::about_to_fall_out,
    },
    TestDecl {
        name: "hop.world.about_to_fall_out_for_the_last_time",
        has_params: false,
        given: &[
            Given::State(given_48_0),
            Given::State(given_48_1),
            Given::State(given_48_2),
        ],
        run: crate::hop::world::about_to_fall_out_for_the_last_time,
    },
    TestDecl {
        name: "hop.world.beside_the_flag",
        has_params: false,
        given: &[Given::State(given_49_0), Given::State(given_49_1)],
        run: crate::hop::world::beside_the_flag,
    },
    TestDecl {
        name: "hop.world.about_to_fall_out_holding_a_gem",
        has_params: false,
        given: &[
            Given::State(given_50_0),
            Given::State(given_50_1),
            Given::State(given_50_2),
        ],
        run: crate::hop::world::about_to_fall_out_holding_a_gem,
    },
    TestDecl {
        name: "hop.world.rising_beside_the_crawler",
        has_params: false,
        given: &[
            Given::State(given_51_0),
            Given::State(given_51_1),
            Given::State(given_51_2),
        ],
        run: crate::hop::world::rising_beside_the_crawler,
    },
    TestDecl {
        name: "hop.world.under_the_mover",
        has_params: false,
        given: &[Given::State(given_52_0), Given::State(given_52_1)],
        run: crate::hop::world::under_the_mover,
    },
    TestDecl {
        name: "hop.world.falling_fast_onto_the_floor",
        has_params: false,
        given: &[Given::State(given_53_0), Given::State(given_53_1)],
        run: crate::hop::world::falling_fast_onto_the_floor,
    },
];

/// Every law over traces, by number.
pub static LAWS: &[LawDecl<Machine>] = &[
    LawDecl {
        name: "hop.laws.the_stage_is_a_level",
        given: &[],
        traced: &[10],
        start: &[10, 12],
        whole_decides: true,
        ahead: false,
        starts_under: &[0, 6, 7, 8, 9, 10, 11, 12],
        binds_stored: true,
        has_params: false,
        compares: None,
        planned: None,
        things: &[],
        mentions: Mentions {
            ints: &[
                -1048576,
                -2048,
                -8,
                -6,
                -4,
                -2,
                -1,
                0,
                1,
                2,
                3,
                4,
                5,
                6,
                8,
                9,
                10,
                11,
                16,
                20,
                24,
                32,
                34,
                40,
                43,
                45,
                48,
                52,
                53,
                56,
                60,
                62,
                64,
                68,
                72,
                74,
                76,
                80,
                82,
                84,
                88,
                90,
                94,
                96,
                98,
                100,
                128,
                135,
                150,
                160,
                170,
                180,
                192,
                210,
                225,
                255,
                270,
                315,
                359,
                768,
                1024,
                2048,
                1048576,
            ],
            texts: &[
                " ",
                " gem ",
                " jump",
                " land",
                " lost",
                " stomp ",
                " won",
                "0 level ",
                "fall",
                "hit",
                "meadow",
                "ridge",
            ],
            consts: crate::seen::law_0,
            ..Mentions::NONE
        },
        draw: law_0,
    },
    LawDecl {
        name: "hop.laws.every_start_is_alike",
        given: &[],
        traced: &[10],
        start: &[10, 12],
        whole_decides: false,
        ahead: false,
        starts_under: &[0, 6, 7, 8, 9, 10, 11, 12],
        binds_stored: false,
        has_params: false,
        compares: None,
        planned: None,
        things: &[],
        mentions: Mentions {
            ints: &[
                -1048576,
                -2048,
                -8,
                -6,
                -4,
                -2,
                -1,
                0,
                1,
                2,
                3,
                4,
                5,
                6,
                8,
                9,
                10,
                11,
                16,
                20,
                24,
                32,
                34,
                40,
                43,
                45,
                48,
                52,
                53,
                56,
                60,
                62,
                64,
                68,
                72,
                74,
                76,
                80,
                82,
                84,
                88,
                90,
                94,
                96,
                98,
                100,
                128,
                135,
                150,
                160,
                170,
                180,
                192,
                210,
                225,
                255,
                270,
                315,
                359,
                768,
                1024,
                2048,
                1048576,
            ],
            texts: &[
                " ",
                " gem ",
                " jump",
                " land",
                " lost",
                " stomp ",
                " won",
                "0 level ",
                "fall",
                "hit",
                "meadow",
                "ridge",
            ],
            consts: crate::seen::law_1,
            ..Mentions::NONE
        },
        draw: law_1,
    },
    LawDecl {
        name: "hop.laws.taken_only_grows",
        given: &[],
        traced: &[12],
        start: &[10, 12],
        whole_decides: true,
        ahead: false,
        starts_under: &[0, 6, 7, 8, 9, 10, 11, 12],
        binds_stored: false,
        has_params: false,
        compares: None,
        planned: None,
        things: &[],
        mentions: Mentions {
            ints: &[
                -1048576,
                -2048,
                -8,
                -6,
                -4,
                -2,
                -1,
                0,
                1,
                2,
                3,
                4,
                5,
                6,
                8,
                9,
                10,
                11,
                16,
                20,
                24,
                32,
                34,
                40,
                43,
                45,
                48,
                52,
                53,
                56,
                60,
                62,
                64,
                68,
                72,
                74,
                76,
                80,
                82,
                84,
                88,
                90,
                94,
                96,
                98,
                100,
                128,
                135,
                150,
                160,
                170,
                180,
                192,
                210,
                225,
                255,
                270,
                315,
                359,
                768,
                1024,
                2048,
                1048576,
            ],
            texts: &[
                " ",
                " gem ",
                " jump",
                " land",
                " lost",
                " stomp ",
                " won",
                "0 level ",
                "fall",
                "hit",
                "meadow",
                "ridge",
            ],
            consts: crate::seen::law_2,
            ..Mentions::NONE
        },
        draw: law_2,
    },
    LawDecl {
        name: "hop.laws.lives_never_rise",
        given: &[],
        traced: &[12],
        start: &[10, 12],
        whole_decides: true,
        ahead: false,
        starts_under: &[0, 6, 7, 8, 9, 10, 11, 12],
        binds_stored: false,
        has_params: false,
        compares: None,
        planned: None,
        things: &[],
        mentions: Mentions {
            ints: &[
                -1048576,
                -2048,
                -8,
                -6,
                -4,
                -2,
                -1,
                0,
                1,
                2,
                3,
                4,
                5,
                6,
                8,
                9,
                10,
                11,
                16,
                20,
                24,
                32,
                34,
                40,
                43,
                45,
                48,
                52,
                53,
                56,
                60,
                62,
                64,
                68,
                72,
                74,
                76,
                80,
                82,
                84,
                88,
                90,
                94,
                96,
                98,
                100,
                128,
                135,
                150,
                160,
                170,
                180,
                192,
                210,
                225,
                255,
                270,
                315,
                359,
                768,
                1024,
                2048,
                1048576,
            ],
            texts: &[
                " ",
                " gem ",
                " jump",
                " land",
                " lost",
                " stomp ",
                " won",
                "0 level ",
                "fall",
                "hit",
                "meadow",
                "ridge",
            ],
            consts: crate::seen::law_3,
            ..Mentions::NONE
        },
        draw: law_3,
    },
    LawDecl {
        name: "hop.laws.over_is_final",
        given: &[],
        traced: &[12],
        start: &[10, 12],
        whole_decides: true,
        ahead: false,
        starts_under: &[0, 6, 7, 8, 9, 10, 11, 12],
        binds_stored: false,
        has_params: false,
        compares: None,
        planned: None,
        things: &[],
        mentions: Mentions {
            ints: &[
                -1048576,
                -2048,
                -8,
                -6,
                -4,
                -2,
                -1,
                0,
                1,
                2,
                3,
                4,
                5,
                6,
                8,
                9,
                10,
                11,
                16,
                20,
                24,
                32,
                34,
                40,
                43,
                45,
                48,
                52,
                53,
                56,
                60,
                62,
                64,
                68,
                72,
                74,
                76,
                80,
                82,
                84,
                88,
                90,
                94,
                96,
                98,
                100,
                128,
                135,
                150,
                160,
                170,
                180,
                192,
                210,
                225,
                255,
                270,
                315,
                359,
                768,
                1024,
                2048,
                1048576,
            ],
            texts: &[
                " ",
                " gem ",
                " jump",
                " land",
                " lost",
                " stomp ",
                " won",
                "0 level ",
                "fall",
                "hit",
                "meadow",
                "ridge",
            ],
            consts: crate::seen::law_4,
            ..Mentions::NONE
        },
        draw: law_4,
    },
    LawDecl {
        name: "hop.laws.one_tick_per_step",
        given: &[],
        traced: &[12],
        start: &[10, 12],
        whole_decides: true,
        ahead: false,
        starts_under: &[0, 6, 7, 8, 9, 10, 11, 12],
        binds_stored: false,
        has_params: false,
        compares: None,
        planned: None,
        things: &[],
        mentions: Mentions {
            ints: &[
                -1048576,
                -2048,
                -8,
                -6,
                -4,
                -2,
                -1,
                0,
                1,
                2,
                3,
                4,
                5,
                6,
                8,
                9,
                10,
                11,
                16,
                20,
                24,
                32,
                34,
                40,
                43,
                45,
                48,
                52,
                53,
                56,
                60,
                62,
                64,
                68,
                72,
                74,
                76,
                80,
                82,
                84,
                88,
                90,
                94,
                96,
                98,
                100,
                128,
                135,
                150,
                160,
                170,
                180,
                192,
                210,
                225,
                255,
                270,
                315,
                359,
                768,
                1024,
                2048,
                1048576,
            ],
            texts: &[
                " ",
                " gem ",
                " jump",
                " land",
                " lost",
                " stomp ",
                " won",
                "0 level ",
                "fall",
                "hit",
                "meadow",
                "ridge",
            ],
            consts: crate::seen::law_5,
            ..Mentions::NONE
        },
        draw: law_5,
    },
    LawDecl {
        name: "hop.world.a_fall_ends_near",
        given: &[],
        traced: &[10, 12, 11],
        start: &[10, 11, 12],
        whole_decides: true,
        ahead: false,
        starts_under: &[0, 6, 7, 8, 9, 10, 11, 12],
        binds_stored: true,
        has_params: false,
        compares: None,
        planned: None,
        things: &[],
        mentions: Mentions {
            ints: &[
                -1048576,
                -2048,
                -8,
                -6,
                -4,
                -2,
                -1,
                0,
                1,
                2,
                3,
                4,
                5,
                6,
                8,
                9,
                10,
                11,
                16,
                20,
                24,
                32,
                34,
                40,
                43,
                45,
                48,
                52,
                53,
                56,
                60,
                62,
                64,
                68,
                72,
                74,
                76,
                80,
                82,
                84,
                88,
                90,
                94,
                96,
                98,
                100,
                128,
                135,
                150,
                160,
                170,
                180,
                192,
                210,
                225,
                255,
                270,
                315,
                359,
                768,
                1024,
                2048,
                24576,
                1048576,
            ],
            texts: &[
                " ",
                " gem ",
                " jump",
                " land",
                " lost",
                " stomp ",
                " won",
                "0 level ",
                "fall",
                "hit",
                "meadow",
                "ridge",
            ],
            consts: crate::seen::law_6,
            ..Mentions::NONE
        },
        draw: law_6,
    },
    LawDecl {
        name: "hop.world.a_jump_starts_near",
        given: &[],
        traced: &[10, 12, 11],
        start: &[10, 11, 12],
        whole_decides: true,
        ahead: false,
        starts_under: &[0, 6, 7, 8, 9, 10, 11, 12],
        binds_stored: true,
        has_params: false,
        compares: None,
        planned: None,
        things: &[],
        mentions: Mentions {
            ints: &[
                -1048576,
                -2048,
                -8,
                -6,
                -4,
                -2,
                -1,
                0,
                1,
                2,
                3,
                4,
                5,
                6,
                8,
                9,
                10,
                11,
                16,
                20,
                24,
                32,
                34,
                40,
                43,
                45,
                48,
                52,
                53,
                56,
                60,
                62,
                64,
                68,
                72,
                74,
                76,
                80,
                82,
                84,
                88,
                90,
                94,
                96,
                98,
                100,
                128,
                135,
                150,
                160,
                170,
                180,
                192,
                210,
                225,
                255,
                270,
                315,
                359,
                512,
                768,
                1024,
                2048,
                6464,
                1048576,
            ],
            texts: &[
                " ",
                " gem ",
                " jump",
                " land",
                " lost",
                " stomp ",
                " won",
                "0 level ",
                "fall",
                "hit",
                "meadow",
                "ridge",
            ],
            consts: crate::seen::law_7,
            ..Mentions::NONE
        },
        draw: law_7,
    },
    LawDecl {
        name: "hop.world.crawlers_keep_their_beat",
        given: &[],
        traced: &[10, 12],
        start: &[10, 12],
        whole_decides: true,
        ahead: false,
        starts_under: &[0, 6, 7, 8, 9, 10, 11, 12],
        binds_stored: true,
        has_params: false,
        compares: None,
        planned: None,
        things: &[],
        mentions: Mentions {
            ints: &[
                -1048576,
                -2048,
                -8,
                -6,
                -4,
                -2,
                -1,
                0,
                1,
                2,
                3,
                4,
                5,
                6,
                8,
                9,
                10,
                11,
                16,
                20,
                24,
                32,
                34,
                40,
                43,
                45,
                48,
                52,
                53,
                56,
                60,
                62,
                64,
                68,
                72,
                74,
                76,
                80,
                82,
                84,
                88,
                90,
                94,
                96,
                98,
                100,
                128,
                135,
                150,
                160,
                170,
                180,
                192,
                210,
                225,
                255,
                270,
                315,
                359,
                768,
                1024,
                2048,
                1048576,
            ],
            texts: &[
                " ",
                " gem ",
                " jump",
                " land",
                " lost",
                " stomp ",
                " won",
                "0 level ",
                "fall",
                "hit",
                "meadow",
                "ridge",
            ],
            consts: crate::seen::law_8,
            ..Mentions::NONE
        },
        draw: law_8,
    },
    LawDecl {
        name: "hop.world.never_inside_a_solid",
        given: &[],
        traced: &[10, 12, 11],
        start: &[10, 11, 12],
        whole_decides: true,
        ahead: false,
        starts_under: &[0, 6, 7, 8, 9, 10, 11, 12],
        binds_stored: true,
        has_params: false,
        compares: None,
        planned: None,
        things: &[],
        mentions: Mentions {
            ints: &[
                -1048576,
                -2048,
                -8,
                -6,
                -4,
                -2,
                -1,
                0,
                1,
                2,
                3,
                4,
                5,
                6,
                8,
                9,
                10,
                11,
                16,
                20,
                24,
                32,
                34,
                40,
                43,
                45,
                48,
                52,
                53,
                56,
                60,
                62,
                64,
                68,
                72,
                74,
                76,
                80,
                82,
                84,
                88,
                90,
                94,
                96,
                98,
                100,
                128,
                135,
                150,
                160,
                170,
                180,
                192,
                210,
                225,
                255,
                270,
                315,
                359,
                768,
                1024,
                2048,
                1048576,
            ],
            texts: &[
                " ",
                " gem ",
                " jump",
                " land",
                " lost",
                " stomp ",
                " won",
                "0 level ",
                "fall",
                "hit",
                "meadow",
                "ridge",
            ],
            consts: crate::seen::law_9,
            ..Mentions::NONE
        },
        draw: law_9,
    },
    LawDecl {
        name: "hop.world.speed_is_bounded",
        given: &[],
        traced: &[10, 12, 11],
        start: &[10, 11, 12],
        whole_decides: true,
        ahead: false,
        starts_under: &[0, 6, 7, 8, 9, 10, 11, 12],
        binds_stored: true,
        has_params: false,
        compares: None,
        planned: None,
        things: &[],
        mentions: Mentions {
            ints: &[
                -1048576,
                -2048,
                -8,
                -6,
                -4,
                -2,
                -1,
                0,
                1,
                2,
                3,
                4,
                5,
                6,
                8,
                9,
                10,
                11,
                16,
                20,
                24,
                32,
                34,
                40,
                43,
                45,
                48,
                52,
                53,
                56,
                60,
                62,
                64,
                68,
                72,
                74,
                76,
                80,
                82,
                84,
                88,
                90,
                94,
                96,
                98,
                100,
                128,
                135,
                150,
                160,
                170,
                180,
                192,
                210,
                225,
                255,
                270,
                315,
                359,
                768,
                1024,
                2048,
                1048576,
            ],
            texts: &[
                " ",
                " gem ",
                " jump",
                " land",
                " lost",
                " stomp ",
                " won",
                "0 level ",
                "fall",
                "hit",
                "meadow",
                "ridge",
            ],
            consts: crate::seen::law_10,
            ..Mentions::NONE
        },
        draw: law_10,
    },
    LawDecl {
        name: "hop.world.lost_means_no_lives",
        given: &[],
        traced: &[10, 12, 11],
        start: &[10, 11, 12],
        whole_decides: true,
        ahead: false,
        starts_under: &[0, 6, 7, 8, 9, 10, 11, 12],
        binds_stored: true,
        has_params: false,
        compares: None,
        planned: None,
        things: &[],
        mentions: Mentions {
            ints: &[
                -1048576,
                -2048,
                -8,
                -6,
                -4,
                -2,
                -1,
                0,
                1,
                2,
                3,
                4,
                5,
                6,
                8,
                9,
                10,
                11,
                16,
                20,
                24,
                32,
                34,
                40,
                43,
                45,
                48,
                52,
                53,
                56,
                60,
                62,
                64,
                68,
                72,
                74,
                76,
                80,
                82,
                84,
                88,
                90,
                94,
                96,
                98,
                100,
                128,
                135,
                150,
                160,
                170,
                180,
                192,
                210,
                225,
                255,
                270,
                315,
                359,
                768,
                1024,
                2048,
                1048576,
            ],
            texts: &[
                " ",
                " gem ",
                " jump",
                " land",
                " lost",
                " stomp ",
                " won",
                "0 level ",
                "fall",
                "hit",
                "meadow",
                "ridge",
            ],
            consts: crate::seen::law_11,
            ..Mentions::NONE
        },
        draw: law_11,
    },
    LawDecl {
        name: "hop.world.taken_are_real_gems",
        given: &[],
        traced: &[10, 12],
        start: &[10, 12],
        whole_decides: true,
        ahead: false,
        starts_under: &[0, 6, 7, 8, 9, 10, 11, 12],
        binds_stored: true,
        has_params: false,
        compares: None,
        planned: None,
        things: &[],
        mentions: Mentions {
            ints: &[
                -1048576,
                -2048,
                -8,
                -6,
                -4,
                -2,
                -1,
                0,
                1,
                2,
                3,
                4,
                5,
                6,
                8,
                9,
                10,
                11,
                16,
                20,
                24,
                32,
                34,
                40,
                43,
                45,
                48,
                52,
                53,
                56,
                60,
                62,
                64,
                68,
                72,
                74,
                76,
                80,
                82,
                84,
                88,
                90,
                94,
                96,
                98,
                100,
                128,
                135,
                150,
                160,
                170,
                180,
                192,
                210,
                225,
                255,
                270,
                315,
                359,
                768,
                1024,
                2048,
                1048576,
            ],
            texts: &[
                " ",
                " gem ",
                " jump",
                " land",
                " lost",
                " stomp ",
                " won",
                "0 level ",
                "fall",
                "hit",
                "meadow",
                "ridge",
            ],
            consts: crate::seen::law_12,
            ..Mentions::NONE
        },
        draw: law_12,
    },
];

/// Every check, in the order `spec-lang test` runs them.
pub static CHECKS: &[Check<Machine>] = &[
    Check {
        name: "hop.geom.plus case[0]",
        what: What::Case(case_0),
    },
    Check {
        name: "hop.geom.around_feet case[0]",
        what: What::Case(case_1),
    },
    Check {
        name: "hop.geom.around_centre case[0]",
        what: What::Case(case_2),
    },
    Check {
        name: "hop.geom.overlaps case[0]",
        what: What::Case(case_3),
    },
    Check {
        name: "hop.geom.overlaps case[1]",
        what: What::Case(case_4),
    },
    Check {
        name: "hop.geom.touches case[0]",
        what: What::Case(case_5),
    },
    Check {
        name: "hop.geom.touches case[1]",
        what: What::Case(case_6),
    },
    Check {
        name: "hop.geom.triangle case[0]",
        what: What::Case(case_7),
    },
    Check {
        name: "hop.geom.triangle case[1]",
        what: What::Case(case_8),
    },
    Check {
        name: "hop.geom.triangle case[2]",
        what: What::Case(case_9),
    },
    Check {
        name: "hop.geom.triangle case[3]",
        what: What::Case(case_10),
    },
    Check {
        name: "hop.geom.triangle case[4]",
        what: What::Case(case_11),
    },
    Check {
        name: "hop.geom.triangle case[5]",
        what: What::Case(case_12),
    },
    Check {
        name: "hop.geom.approach case[0]",
        what: What::Case(case_13),
    },
    Check {
        name: "hop.geom.approach case[1]",
        what: What::Case(case_14),
    },
    Check {
        name: "hop.geom.approach case[2]",
        what: What::Case(case_15),
    },
    Check {
        name: "hop.geom.approach case[3]",
        what: What::Case(case_16),
    },
    Check {
        name: "hop.geom.vec_text case[0]",
        what: What::Case(case_17),
    },
    Check {
        name: "hop.laws.the_stage_is_a_level",
        what: What::Law(0),
    },
    Check {
        name: "hop.laws.every_start_is_alike",
        what: What::Law(1),
    },
    Check {
        name: "hop.laws.taken_only_grows",
        what: What::Law(2),
    },
    Check {
        name: "hop.laws.lives_never_rise",
        what: What::Law(3),
    },
    Check {
        name: "hop.laws.over_is_final",
        what: What::Law(4),
    },
    Check {
        name: "hop.laws.one_tick_per_step",
        what: What::Law(5),
    },
    Check {
        name: "hop.levels.q case[0]",
        what: What::Case(case_24),
    },
    Check {
        name: "hop.levels.q case[1]",
        what: What::Case(case_25),
    },
    Check {
        name: "hop.physics.walk_target case[0]",
        what: What::Case(case_26),
    },
    Check {
        name: "hop.physics.walk_target case[1]",
        what: What::Case(case_27),
    },
    Check {
        name: "hop.physics.walk_target case[2]",
        what: What::Case(case_28),
    },
    Check {
        name: "hop.physics.walk_target case[3]",
        what: What::Case(case_29),
    },
    Check {
        name: "hop.physics.walk_target case[4]",
        what: What::Case(case_30),
    },
    Check {
        name: "hop.physics.walk_target case[5]",
        what: What::Case(case_31),
    },
    Check {
        name: "hop.physics.facing case[0]",
        what: What::Case(case_32),
    },
    Check {
        name: "hop.physics.facing case[1]",
        what: What::Case(case_33),
    },
    Check {
        name: "hop.physics.facing case[2]",
        what: What::Case(case_34),
    },
    Check {
        name: "hop.physics.facing case[3]",
        what: What::Case(case_35),
    },
    Check {
        name: "hop.physics.facing case[4]",
        what: What::Case(case_36),
    },
    Check {
        name: "hop.physics.facing case[5]",
        what: What::Case(case_37),
    },
    Check {
        name: "hop.physics.facing case[6]",
        what: What::Case(case_38),
    },
    Check {
        name: "hop.physics.facing case[7]",
        what: What::Case(case_39),
    },
    Check {
        name: "hop.physics.facing case[8]",
        what: What::Case(case_40),
    },
    Check {
        name: "hop.physics.patrol case[0]",
        what: What::Case(case_41),
    },
    Check {
        name: "hop.physics.patrol case[1]",
        what: What::Case(case_42),
    },
    Check {
        name: "hop.physics.stomps case[0]",
        what: What::Case(case_43),
    },
    Check {
        name: "hop.physics.stomps case[1]",
        what: What::Case(case_44),
    },
    Check {
        name: "hop.physics.stomps case[2]",
        what: What::Case(case_45),
    },
    Check {
        name: "hop.render.asset_name case[0]",
        what: What::Case(case_46),
    },
    Check {
        name: "hop.render.asset_name case[1]",
        what: What::Case(case_47),
    },
    Check {
        name: "hop.render.asset_name case[2]",
        what: What::Case(case_48),
    },
    Check {
        name: "hop.render.asset_name case[3]",
        what: What::Case(case_49),
    },
    Check {
        name: "hop.render.bob case[0]",
        what: What::Case(case_50),
    },
    Check {
        name: "hop.render.bob case[1]",
        what: What::Case(case_51),
    },
    Check {
        name: "hop.render.bob case[2]",
        what: What::Case(case_52),
    },
    Check {
        name: "hop.render.bob case[3]",
        what: What::Case(case_53),
    },
    Check {
        name: "hop.render.draw_text case[0]",
        what: What::Case(case_54),
    },
    Check {
        name: "hop.render.draw_text case[1]",
        what: What::Case(case_55),
    },
    Check {
        name: "hop.tests.axes.boxes_meet_on_every_axis",
        what: What::Test(0),
    },
    Check {
        name: "hop.tests.axes.a_wall_stops_a_run case[0]",
        what: What::TestCase {
            test: 1,
            args: case_57,
        },
    },
    Check {
        name: "hop.tests.axes.a_wall_stops_a_run case[1]",
        what: What::TestCase {
            test: 1,
            args: case_58,
        },
    },
    Check {
        name: "hop.tests.axes.a_wall_stops_a_run case[2]",
        what: What::TestCase {
            test: 1,
            args: case_59,
        },
    },
    Check {
        name: "hop.tests.axes.a_wall_stops_a_run case[3]",
        what: What::TestCase {
            test: 1,
            args: case_60,
        },
    },
    Check {
        name: "hop.tests.axes.a_wall_stops_a_run case[4]",
        what: What::TestCase {
            test: 1,
            args: case_61,
        },
    },
    Check {
        name: "hop.tests.axes.a_wall_stops_a_run case[5]",
        what: What::TestCase {
            test: 1,
            args: case_62,
        },
    },
    Check {
        name: "hop.tests.axes.floors_and_ceilings case[0]",
        what: What::TestCase {
            test: 2,
            args: case_63,
        },
    },
    Check {
        name: "hop.tests.axes.floors_and_ceilings case[1]",
        what: What::TestCase {
            test: 2,
            args: case_64,
        },
    },
    Check {
        name: "hop.tests.axes.floors_and_ceilings case[2]",
        what: What::TestCase {
            test: 2,
            args: case_65,
        },
    },
    Check {
        name: "hop.tests.axes.floors_and_ceilings case[3]",
        what: What::TestCase {
            test: 2,
            args: case_66,
        },
    },
    Check {
        name: "hop.tests.axes.floors_and_ceilings case[4]",
        what: What::TestCase {
            test: 2,
            args: case_67,
        },
    },
    Check {
        name: "hop.tests.axes.platforms_catch_from_above case[0]",
        what: What::TestCase {
            test: 3,
            args: case_68,
        },
    },
    Check {
        name: "hop.tests.axes.platforms_catch_from_above case[1]",
        what: What::TestCase {
            test: 3,
            args: case_69,
        },
    },
    Check {
        name: "hop.tests.axes.platforms_catch_from_above case[2]",
        what: What::TestCase {
            test: 3,
            args: case_70,
        },
    },
    Check {
        name: "hop.tests.axes.platforms_catch_from_above case[3]",
        what: What::TestCase {
            test: 3,
            args: case_71,
        },
    },
    Check {
        name: "hop.tests.edge.touch_matches_raylib",
        what: What::Property {
            test: 4,
            mentions: Mentions {
                ints: &[-1048576, 1048576],
                ..Mentions::NONE
            },
            draw: draw_72,
        },
    },
    Check {
        name: "hop.tests.moves.standing_still_stays_put",
        what: What::Test(5),
    },
    Check {
        name: "hop.tests.moves.running_reaches_full_speed",
        what: What::Test(6),
    },
    Check {
        name: "hop.tests.moves.running_away_from_the_camera",
        what: What::Test(7),
    },
    Check {
        name: "hop.tests.moves.a_held_jump_peaks_at_380",
        what: What::Test(8),
    },
    Check {
        name: "hop.tests.moves.a_short_hop_peaks_at_94",
        what: What::Test(9),
    },
    Check {
        name: "hop.tests.moves.a_jump_needs_a_fresh_press",
        what: What::Test(10),
    },
    Check {
        name: "hop.tests.moves.a_jump_just_after_the_edge_still_counts",
        what: What::Test(11),
    },
    Check {
        name: "hop.tests.moves.a_jump_counts_for_so_long case[0]",
        what: What::TestCase {
            test: 12,
            args: case_80,
        },
    },
    Check {
        name: "hop.tests.moves.a_jump_counts_for_so_long case[1]",
        what: What::TestCase {
            test: 12,
            args: case_81,
        },
    },
    Check {
        name: "hop.tests.moves.one_edge_one_jump",
        what: What::Test(13),
    },
    Check {
        name: "hop.tests.moves.a_wall_stops_the_body_flush",
        what: What::Test(14),
    },
    Check {
        name: "hop.tests.moves.a_ceiling_stops_a_jump",
        what: What::Test(15),
    },
    Check {
        name: "hop.tests.moves.a_rider_moves_with_the_mover",
        what: What::Test(16),
    },
    Check {
        name: "hop.tests.moves.a_mover_catches_a_falling_body",
        what: What::Test(17),
    },
    Check {
        name: "hop.tests.moves.a_mover_never_catches_from_below",
        what: What::Test(18),
    },
    Check {
        name: "hop.tests.moves.a_fast_fall_lands",
        what: What::Test(19),
    },
    Check {
        name: "hop.tests.runs.pad_of case[0]",
        what: What::Case(case_89),
    },
    Check {
        name: "hop.tests.runs.pad_of case[1]",
        what: What::Case(case_90),
    },
    Check {
        name: "hop.tests.runs.pad_of case[2]",
        what: What::Case(case_91),
    },
    Check {
        name: "hop.tests.runs.the_meadow_can_be_won",
        what: What::Test(20),
    },
    Check {
        name: "hop.tests.runs.the_ridge_can_be_won",
        what: What::Test(21),
    },
    Check {
        name: "hop.tests.touches.a_gem_is_taken_once",
        what: What::Test(22),
    },
    Check {
        name: "hop.tests.touches.a_gem_gives_no_life",
        what: What::Test(23),
    },
    Check {
        name: "hop.tests.touches.a_gem_is_not_taken_from_below",
        what: What::Test(24),
    },
    Check {
        name: "hop.tests.touches.a_fall_keeps_the_gems",
        what: What::Test(25),
    },
    Check {
        name: "hop.tests.touches.rising_into_a_crawler_hurts",
        what: What::Test(26),
    },
    Check {
        name: "hop.tests.touches.a_stomp_removes_the_crawler",
        what: What::Test(27),
    },
    Check {
        name: "hop.tests.touches.a_crawler_hurts_from_the_side",
        what: What::Test(28),
    },
    Check {
        name: "hop.tests.touches.one_tick_costs_one_life",
        what: What::Test(29),
    },
    Check {
        name: "hop.tests.touches.the_line_itself_is_no_fall",
        what: What::Test(30),
    },
    Check {
        name: "hop.tests.touches.falling_out_costs_a_life",
        what: What::Test(31),
    },
    Check {
        name: "hop.tests.touches.the_last_life_ends_the_game",
        what: What::Test(32),
    },
    Check {
        name: "hop.tests.touches.reaching_the_flag_wins",
        what: What::Test(33),
    },
    Check {
        name: "hop.tests.touches.starting_again_resets_everything",
        what: What::Test(34),
    },
    Check {
        name: "hop.world.a_fall_ends_near",
        what: What::Law(6),
    },
    Check {
        name: "hop.world.a_jump_starts_near",
        what: What::Law(7),
    },
    Check {
        name: "hop.world.crawlers_keep_their_beat",
        what: What::Law(8),
    },
    Check {
        name: "hop.world.never_inside_a_solid",
        what: What::Law(9),
    },
    Check {
        name: "hop.world.speed_is_bounded",
        what: What::Law(10),
    },
    Check {
        name: "hop.world.lost_means_no_lives",
        what: What::Law(11),
    },
    Check {
        name: "hop.world.taken_are_real_gems",
        what: What::Law(12),
    },
    Check {
        name: "hop.world.past_the_first_ledge",
        what: What::Test(35),
    },
    Check {
        name: "hop.world.running_at_the_step",
        what: What::Test(36),
    },
    Check {
        name: "hop.world.under_a_low_ceiling",
        what: What::Test(37),
    },
    Check {
        name: "hop.world.riding_the_mover",
        what: What::Test(38),
    },
    Check {
        name: "hop.world.above_the_mover",
        what: What::Test(39),
    },
    Check {
        name: "hop.world.at_the_third_gem",
        what: What::Test(40),
    },
    Check {
        name: "hop.world.at_the_third_gem_with_one_life",
        what: What::Test(41),
    },
    Check {
        name: "hop.world.under_the_first_gem",
        what: What::Test(42),
    },
    Check {
        name: "hop.world.falling_on_the_crawler",
        what: What::Test(43),
    },
    Check {
        name: "hop.world.running_at_the_crawler",
        what: What::Test(44),
    },
    Check {
        name: "hop.world.between_two_crawlers_at_the_flag",
        what: What::Test(45),
    },
    Check {
        name: "hop.world.falling_onto_the_line",
        what: What::Test(46),
    },
    Check {
        name: "hop.world.about_to_fall_out",
        what: What::Test(47),
    },
    Check {
        name: "hop.world.about_to_fall_out_for_the_last_time",
        what: What::Test(48),
    },
    Check {
        name: "hop.world.beside_the_flag",
        what: What::Test(49),
    },
    Check {
        name: "hop.world.about_to_fall_out_holding_a_gem",
        what: What::Test(50),
    },
    Check {
        name: "hop.world.rising_beside_the_crawler",
        what: What::Test(51),
    },
    Check {
        name: "hop.world.under_the_mover",
        what: What::Test(52),
    },
    Check {
        name: "hop.world.falling_fast_onto_the_floor",
        what: What::Test(53),
    },
];
