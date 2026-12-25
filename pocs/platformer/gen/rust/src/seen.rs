//! Every value a world, a call or a constant holds, by the type it stands at: what a draw takes again.

use crate::rt::{Int, Opt, R};
use crate::machine::Machine;
use crate::rt::draw::Seen;
use crate::machine::{Event, World};
use std::collections::{BTreeMap, BTreeSet};

/// The values of each type of which one may be drawn again.
#[derive(Clone, Debug, Default)]
pub struct Typed {
    /// `Box`
    pub r#box: Vec<crate::hop::geom::Box_>,
    /// `Level`
    pub level: Vec<crate::hop::model::Level>,
    /// `Int`
    pub int: Vec<Int>,
    /// `Player`
    pub player: Vec<crate::hop::model::Player>,
    /// `0..=3`
    pub range_0_3: Vec<Int>,
    /// `LevelNo`
    pub level_no: Vec<Int>,
    /// `Text`
    pub text: Vec<String>,
    /// `Pad`
    pub pad: Vec<crate::hop::model::Pad>,
    /// `Vec3`
    pub vec3: Vec<crate::hop::geom::Vec3>,
    /// `0..=6`
    pub range_0_6: Vec<Int>,
    /// `0..=359`
    pub range_0_359: Vec<Int>,
    /// `Crawler`
    pub crawler: Vec<crate::hop::model::Crawler>,
    /// `1..=2`
    pub range_1_2: Vec<Int>,
    /// `Sub`
    pub sub: Vec<Int>,
    /// `Solid`
    pub solid: Vec<crate::hop::model::Solid>,
    /// `Mover`
    pub mover: Vec<crate::hop::model::Mover>,
    /// `Gem`
    pub gem: Vec<crate::hop::model::Gem>,
    /// `-1..=1`
    pub range_minus1_1: Vec<Int>,
    /// `1..=8`
    pub range_1_8: Vec<Int>,
    /// `-1048576..=1048576`
    pub range_minus1048576_1048576: Vec<Int>,
    /// `Rgb`
    pub rgb: Vec<crate::hop::model::Rgb>,
    /// `1..=1024`
    pub range_1_1024: Vec<Int>,
    /// `0..=255`
    pub range_0_255: Vec<Int>,
}

/// Every value a world holds.
pub fn world(world: &World, seen: &mut Seen<Typed>) {
    see_level(&world.stage, seen);
    see_int(&world.ticks, seen);
    see_player(&world.player, seen);
    see_set_int(&world.taken, seen);
    see_map_int_crawler(&world.crawlers, seen);
    see_range_0_3(&world.lives, seen);
}

/// Every value the arguments of a call hold.
pub fn event(event: &Event, seen: &mut Seen<Typed>) {
    match event {
        Event::Start { level: x0 } => {
            see_level_no(x0, seen);
        }
        Event::Lose { why: x0 } => {
            see_text(x0, seen);
        }
        Event::Step { pad: x0 } => {
            see_pad(x0, seen);
        }
        _ => {}
    }
}

/// Every value the constants of `hop.laws.the_stage_is_a_level` hold.
pub fn law_0(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::hop::levels::grass()?.to_owned();
    see_rgb(&c0, seen);
    let c1 = crate::hop::levels::stone()?.to_owned();
    see_rgb(&c1, seen);
    let c2 = crate::hop::levels::wood()?.to_owned();
    see_rgb(&c2, seen);
    let c3 = crate::hop::levels::meadow()?.to_owned();
    see_level(&c3, seen);
    let c4 = crate::hop::levels::ridge()?.to_owned();
    see_level(&c4, seen);
    let c5 = crate::hop::physics::body_half()?.to_owned();
    see_vec3(&c5, seen);
    let c6 = crate::hop::physics::crawler_half()?.to_owned();
    see_vec3(&c6, seen);
    let c7 = crate::hop::physics::GEM_HALF;
    see_int(&c7, seen);
    let c8 = crate::hop::physics::goal_half()?.to_owned();
    see_vec3(&c8, seen);
    let c9 = crate::hop::physics::RUN_SPEED;
    see_int(&c9, seen);
    let c10 = crate::hop::physics::DIAGONAL_SPEED;
    see_int(&c10, seen);
    let c11 = crate::hop::physics::GROUND_ACCEL;
    see_int(&c11, seen);
    let c12 = crate::hop::physics::AIR_ACCEL;
    see_int(&c12, seen);
    let c13 = crate::hop::physics::GRAVITY;
    see_int(&c13, seen);
    let c14 = crate::hop::physics::MAX_FALL;
    see_int(&c14, seen);
    let c15 = crate::hop::physics::JUMP_SPEED;
    see_int(&c15, seen);
    let c16 = crate::hop::physics::HOP_CUT;
    see_int(&c16, seen);
    let c17 = crate::hop::physics::COYOTE_TICKS;
    see_int(&c17, seen);
    let c18 = crate::hop::physics::STOMP_BOUNCE;
    see_int(&c18, seen);
    let c19 = crate::hop::physics::STOMP_LINE;
    see_int(&c19, seen);
    let c20 = crate::hop::physics::KILL_Y;
    see_int(&c20, seen);
    Ok(())
}

/// Every value the constants of `hop.laws.every_start_is_alike` hold.
pub fn law_1(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::hop::levels::grass()?.to_owned();
    see_rgb(&c0, seen);
    let c1 = crate::hop::levels::stone()?.to_owned();
    see_rgb(&c1, seen);
    let c2 = crate::hop::levels::wood()?.to_owned();
    see_rgb(&c2, seen);
    let c3 = crate::hop::levels::meadow()?.to_owned();
    see_level(&c3, seen);
    let c4 = crate::hop::levels::ridge()?.to_owned();
    see_level(&c4, seen);
    let c5 = crate::hop::physics::body_half()?.to_owned();
    see_vec3(&c5, seen);
    let c6 = crate::hop::physics::crawler_half()?.to_owned();
    see_vec3(&c6, seen);
    let c7 = crate::hop::physics::GEM_HALF;
    see_int(&c7, seen);
    let c8 = crate::hop::physics::goal_half()?.to_owned();
    see_vec3(&c8, seen);
    let c9 = crate::hop::physics::RUN_SPEED;
    see_int(&c9, seen);
    let c10 = crate::hop::physics::DIAGONAL_SPEED;
    see_int(&c10, seen);
    let c11 = crate::hop::physics::GROUND_ACCEL;
    see_int(&c11, seen);
    let c12 = crate::hop::physics::AIR_ACCEL;
    see_int(&c12, seen);
    let c13 = crate::hop::physics::GRAVITY;
    see_int(&c13, seen);
    let c14 = crate::hop::physics::MAX_FALL;
    see_int(&c14, seen);
    let c15 = crate::hop::physics::JUMP_SPEED;
    see_int(&c15, seen);
    let c16 = crate::hop::physics::HOP_CUT;
    see_int(&c16, seen);
    let c17 = crate::hop::physics::COYOTE_TICKS;
    see_int(&c17, seen);
    let c18 = crate::hop::physics::STOMP_BOUNCE;
    see_int(&c18, seen);
    let c19 = crate::hop::physics::STOMP_LINE;
    see_int(&c19, seen);
    let c20 = crate::hop::physics::KILL_Y;
    see_int(&c20, seen);
    Ok(())
}

/// Every value the constants of `hop.laws.taken_only_grows` hold.
pub fn law_2(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::hop::levels::grass()?.to_owned();
    see_rgb(&c0, seen);
    let c1 = crate::hop::levels::stone()?.to_owned();
    see_rgb(&c1, seen);
    let c2 = crate::hop::levels::wood()?.to_owned();
    see_rgb(&c2, seen);
    let c3 = crate::hop::levels::meadow()?.to_owned();
    see_level(&c3, seen);
    let c4 = crate::hop::levels::ridge()?.to_owned();
    see_level(&c4, seen);
    let c5 = crate::hop::physics::body_half()?.to_owned();
    see_vec3(&c5, seen);
    let c6 = crate::hop::physics::crawler_half()?.to_owned();
    see_vec3(&c6, seen);
    let c7 = crate::hop::physics::GEM_HALF;
    see_int(&c7, seen);
    let c8 = crate::hop::physics::goal_half()?.to_owned();
    see_vec3(&c8, seen);
    let c9 = crate::hop::physics::RUN_SPEED;
    see_int(&c9, seen);
    let c10 = crate::hop::physics::DIAGONAL_SPEED;
    see_int(&c10, seen);
    let c11 = crate::hop::physics::GROUND_ACCEL;
    see_int(&c11, seen);
    let c12 = crate::hop::physics::AIR_ACCEL;
    see_int(&c12, seen);
    let c13 = crate::hop::physics::GRAVITY;
    see_int(&c13, seen);
    let c14 = crate::hop::physics::MAX_FALL;
    see_int(&c14, seen);
    let c15 = crate::hop::physics::JUMP_SPEED;
    see_int(&c15, seen);
    let c16 = crate::hop::physics::HOP_CUT;
    see_int(&c16, seen);
    let c17 = crate::hop::physics::COYOTE_TICKS;
    see_int(&c17, seen);
    let c18 = crate::hop::physics::STOMP_BOUNCE;
    see_int(&c18, seen);
    let c19 = crate::hop::physics::STOMP_LINE;
    see_int(&c19, seen);
    let c20 = crate::hop::physics::KILL_Y;
    see_int(&c20, seen);
    Ok(())
}

/// Every value the constants of `hop.laws.lives_never_rise` hold.
pub fn law_3(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::hop::levels::grass()?.to_owned();
    see_rgb(&c0, seen);
    let c1 = crate::hop::levels::stone()?.to_owned();
    see_rgb(&c1, seen);
    let c2 = crate::hop::levels::wood()?.to_owned();
    see_rgb(&c2, seen);
    let c3 = crate::hop::levels::meadow()?.to_owned();
    see_level(&c3, seen);
    let c4 = crate::hop::levels::ridge()?.to_owned();
    see_level(&c4, seen);
    let c5 = crate::hop::physics::body_half()?.to_owned();
    see_vec3(&c5, seen);
    let c6 = crate::hop::physics::crawler_half()?.to_owned();
    see_vec3(&c6, seen);
    let c7 = crate::hop::physics::GEM_HALF;
    see_int(&c7, seen);
    let c8 = crate::hop::physics::goal_half()?.to_owned();
    see_vec3(&c8, seen);
    let c9 = crate::hop::physics::RUN_SPEED;
    see_int(&c9, seen);
    let c10 = crate::hop::physics::DIAGONAL_SPEED;
    see_int(&c10, seen);
    let c11 = crate::hop::physics::GROUND_ACCEL;
    see_int(&c11, seen);
    let c12 = crate::hop::physics::AIR_ACCEL;
    see_int(&c12, seen);
    let c13 = crate::hop::physics::GRAVITY;
    see_int(&c13, seen);
    let c14 = crate::hop::physics::MAX_FALL;
    see_int(&c14, seen);
    let c15 = crate::hop::physics::JUMP_SPEED;
    see_int(&c15, seen);
    let c16 = crate::hop::physics::HOP_CUT;
    see_int(&c16, seen);
    let c17 = crate::hop::physics::COYOTE_TICKS;
    see_int(&c17, seen);
    let c18 = crate::hop::physics::STOMP_BOUNCE;
    see_int(&c18, seen);
    let c19 = crate::hop::physics::STOMP_LINE;
    see_int(&c19, seen);
    let c20 = crate::hop::physics::KILL_Y;
    see_int(&c20, seen);
    Ok(())
}

/// Every value the constants of `hop.laws.over_is_final` hold.
pub fn law_4(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::hop::levels::grass()?.to_owned();
    see_rgb(&c0, seen);
    let c1 = crate::hop::levels::stone()?.to_owned();
    see_rgb(&c1, seen);
    let c2 = crate::hop::levels::wood()?.to_owned();
    see_rgb(&c2, seen);
    let c3 = crate::hop::levels::meadow()?.to_owned();
    see_level(&c3, seen);
    let c4 = crate::hop::levels::ridge()?.to_owned();
    see_level(&c4, seen);
    let c5 = crate::hop::physics::body_half()?.to_owned();
    see_vec3(&c5, seen);
    let c6 = crate::hop::physics::crawler_half()?.to_owned();
    see_vec3(&c6, seen);
    let c7 = crate::hop::physics::GEM_HALF;
    see_int(&c7, seen);
    let c8 = crate::hop::physics::goal_half()?.to_owned();
    see_vec3(&c8, seen);
    let c9 = crate::hop::physics::RUN_SPEED;
    see_int(&c9, seen);
    let c10 = crate::hop::physics::DIAGONAL_SPEED;
    see_int(&c10, seen);
    let c11 = crate::hop::physics::GROUND_ACCEL;
    see_int(&c11, seen);
    let c12 = crate::hop::physics::AIR_ACCEL;
    see_int(&c12, seen);
    let c13 = crate::hop::physics::GRAVITY;
    see_int(&c13, seen);
    let c14 = crate::hop::physics::MAX_FALL;
    see_int(&c14, seen);
    let c15 = crate::hop::physics::JUMP_SPEED;
    see_int(&c15, seen);
    let c16 = crate::hop::physics::HOP_CUT;
    see_int(&c16, seen);
    let c17 = crate::hop::physics::COYOTE_TICKS;
    see_int(&c17, seen);
    let c18 = crate::hop::physics::STOMP_BOUNCE;
    see_int(&c18, seen);
    let c19 = crate::hop::physics::STOMP_LINE;
    see_int(&c19, seen);
    let c20 = crate::hop::physics::KILL_Y;
    see_int(&c20, seen);
    Ok(())
}

/// Every value the constants of `hop.laws.one_tick_per_step` hold.
pub fn law_5(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::hop::levels::grass()?.to_owned();
    see_rgb(&c0, seen);
    let c1 = crate::hop::levels::stone()?.to_owned();
    see_rgb(&c1, seen);
    let c2 = crate::hop::levels::wood()?.to_owned();
    see_rgb(&c2, seen);
    let c3 = crate::hop::levels::meadow()?.to_owned();
    see_level(&c3, seen);
    let c4 = crate::hop::levels::ridge()?.to_owned();
    see_level(&c4, seen);
    let c5 = crate::hop::physics::body_half()?.to_owned();
    see_vec3(&c5, seen);
    let c6 = crate::hop::physics::crawler_half()?.to_owned();
    see_vec3(&c6, seen);
    let c7 = crate::hop::physics::GEM_HALF;
    see_int(&c7, seen);
    let c8 = crate::hop::physics::goal_half()?.to_owned();
    see_vec3(&c8, seen);
    let c9 = crate::hop::physics::RUN_SPEED;
    see_int(&c9, seen);
    let c10 = crate::hop::physics::DIAGONAL_SPEED;
    see_int(&c10, seen);
    let c11 = crate::hop::physics::GROUND_ACCEL;
    see_int(&c11, seen);
    let c12 = crate::hop::physics::AIR_ACCEL;
    see_int(&c12, seen);
    let c13 = crate::hop::physics::GRAVITY;
    see_int(&c13, seen);
    let c14 = crate::hop::physics::MAX_FALL;
    see_int(&c14, seen);
    let c15 = crate::hop::physics::JUMP_SPEED;
    see_int(&c15, seen);
    let c16 = crate::hop::physics::HOP_CUT;
    see_int(&c16, seen);
    let c17 = crate::hop::physics::COYOTE_TICKS;
    see_int(&c17, seen);
    let c18 = crate::hop::physics::STOMP_BOUNCE;
    see_int(&c18, seen);
    let c19 = crate::hop::physics::STOMP_LINE;
    see_int(&c19, seen);
    let c20 = crate::hop::physics::KILL_Y;
    see_int(&c20, seen);
    Ok(())
}

/// Every value the constants of `hop.world.a_fall_ends_near` hold.
pub fn law_6(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::hop::levels::grass()?.to_owned();
    see_rgb(&c0, seen);
    let c1 = crate::hop::levels::stone()?.to_owned();
    see_rgb(&c1, seen);
    let c2 = crate::hop::levels::wood()?.to_owned();
    see_rgb(&c2, seen);
    let c3 = crate::hop::levels::meadow()?.to_owned();
    see_level(&c3, seen);
    let c4 = crate::hop::levels::ridge()?.to_owned();
    see_level(&c4, seen);
    let c5 = crate::hop::physics::body_half()?.to_owned();
    see_vec3(&c5, seen);
    let c6 = crate::hop::physics::crawler_half()?.to_owned();
    see_vec3(&c6, seen);
    let c7 = crate::hop::physics::GEM_HALF;
    see_int(&c7, seen);
    let c8 = crate::hop::physics::goal_half()?.to_owned();
    see_vec3(&c8, seen);
    let c9 = crate::hop::physics::RUN_SPEED;
    see_int(&c9, seen);
    let c10 = crate::hop::physics::DIAGONAL_SPEED;
    see_int(&c10, seen);
    let c11 = crate::hop::physics::GROUND_ACCEL;
    see_int(&c11, seen);
    let c12 = crate::hop::physics::AIR_ACCEL;
    see_int(&c12, seen);
    let c13 = crate::hop::physics::GRAVITY;
    see_int(&c13, seen);
    let c14 = crate::hop::physics::MAX_FALL;
    see_int(&c14, seen);
    let c15 = crate::hop::physics::JUMP_SPEED;
    see_int(&c15, seen);
    let c16 = crate::hop::physics::HOP_CUT;
    see_int(&c16, seen);
    let c17 = crate::hop::physics::COYOTE_TICKS;
    see_int(&c17, seen);
    let c18 = crate::hop::physics::STOMP_BOUNCE;
    see_int(&c18, seen);
    let c19 = crate::hop::physics::STOMP_LINE;
    see_int(&c19, seen);
    let c20 = crate::hop::physics::KILL_Y;
    see_int(&c20, seen);
    Ok(())
}

/// Every value the constants of `hop.world.a_jump_starts_near` hold.
pub fn law_7(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::hop::levels::grass()?.to_owned();
    see_rgb(&c0, seen);
    let c1 = crate::hop::levels::stone()?.to_owned();
    see_rgb(&c1, seen);
    let c2 = crate::hop::levels::wood()?.to_owned();
    see_rgb(&c2, seen);
    let c3 = crate::hop::levels::meadow()?.to_owned();
    see_level(&c3, seen);
    let c4 = crate::hop::levels::ridge()?.to_owned();
    see_level(&c4, seen);
    let c5 = crate::hop::physics::body_half()?.to_owned();
    see_vec3(&c5, seen);
    let c6 = crate::hop::physics::crawler_half()?.to_owned();
    see_vec3(&c6, seen);
    let c7 = crate::hop::physics::GEM_HALF;
    see_int(&c7, seen);
    let c8 = crate::hop::physics::goal_half()?.to_owned();
    see_vec3(&c8, seen);
    let c9 = crate::hop::physics::RUN_SPEED;
    see_int(&c9, seen);
    let c10 = crate::hop::physics::DIAGONAL_SPEED;
    see_int(&c10, seen);
    let c11 = crate::hop::physics::GROUND_ACCEL;
    see_int(&c11, seen);
    let c12 = crate::hop::physics::AIR_ACCEL;
    see_int(&c12, seen);
    let c13 = crate::hop::physics::GRAVITY;
    see_int(&c13, seen);
    let c14 = crate::hop::physics::MAX_FALL;
    see_int(&c14, seen);
    let c15 = crate::hop::physics::JUMP_SPEED;
    see_int(&c15, seen);
    let c16 = crate::hop::physics::HOP_CUT;
    see_int(&c16, seen);
    let c17 = crate::hop::physics::COYOTE_TICKS;
    see_int(&c17, seen);
    let c18 = crate::hop::physics::STOMP_BOUNCE;
    see_int(&c18, seen);
    let c19 = crate::hop::physics::STOMP_LINE;
    see_int(&c19, seen);
    let c20 = crate::hop::physics::KILL_Y;
    see_int(&c20, seen);
    Ok(())
}

/// Every value the constants of `hop.world.crawlers_keep_their_beat` hold.
pub fn law_8(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::hop::levels::grass()?.to_owned();
    see_rgb(&c0, seen);
    let c1 = crate::hop::levels::stone()?.to_owned();
    see_rgb(&c1, seen);
    let c2 = crate::hop::levels::wood()?.to_owned();
    see_rgb(&c2, seen);
    let c3 = crate::hop::levels::meadow()?.to_owned();
    see_level(&c3, seen);
    let c4 = crate::hop::levels::ridge()?.to_owned();
    see_level(&c4, seen);
    let c5 = crate::hop::physics::body_half()?.to_owned();
    see_vec3(&c5, seen);
    let c6 = crate::hop::physics::crawler_half()?.to_owned();
    see_vec3(&c6, seen);
    let c7 = crate::hop::physics::GEM_HALF;
    see_int(&c7, seen);
    let c8 = crate::hop::physics::goal_half()?.to_owned();
    see_vec3(&c8, seen);
    let c9 = crate::hop::physics::RUN_SPEED;
    see_int(&c9, seen);
    let c10 = crate::hop::physics::DIAGONAL_SPEED;
    see_int(&c10, seen);
    let c11 = crate::hop::physics::GROUND_ACCEL;
    see_int(&c11, seen);
    let c12 = crate::hop::physics::AIR_ACCEL;
    see_int(&c12, seen);
    let c13 = crate::hop::physics::GRAVITY;
    see_int(&c13, seen);
    let c14 = crate::hop::physics::MAX_FALL;
    see_int(&c14, seen);
    let c15 = crate::hop::physics::JUMP_SPEED;
    see_int(&c15, seen);
    let c16 = crate::hop::physics::HOP_CUT;
    see_int(&c16, seen);
    let c17 = crate::hop::physics::COYOTE_TICKS;
    see_int(&c17, seen);
    let c18 = crate::hop::physics::STOMP_BOUNCE;
    see_int(&c18, seen);
    let c19 = crate::hop::physics::STOMP_LINE;
    see_int(&c19, seen);
    let c20 = crate::hop::physics::KILL_Y;
    see_int(&c20, seen);
    Ok(())
}

/// Every value the constants of `hop.world.never_inside_a_solid` hold.
pub fn law_9(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::hop::levels::grass()?.to_owned();
    see_rgb(&c0, seen);
    let c1 = crate::hop::levels::stone()?.to_owned();
    see_rgb(&c1, seen);
    let c2 = crate::hop::levels::wood()?.to_owned();
    see_rgb(&c2, seen);
    let c3 = crate::hop::levels::meadow()?.to_owned();
    see_level(&c3, seen);
    let c4 = crate::hop::levels::ridge()?.to_owned();
    see_level(&c4, seen);
    let c5 = crate::hop::physics::body_half()?.to_owned();
    see_vec3(&c5, seen);
    let c6 = crate::hop::physics::crawler_half()?.to_owned();
    see_vec3(&c6, seen);
    let c7 = crate::hop::physics::GEM_HALF;
    see_int(&c7, seen);
    let c8 = crate::hop::physics::goal_half()?.to_owned();
    see_vec3(&c8, seen);
    let c9 = crate::hop::physics::RUN_SPEED;
    see_int(&c9, seen);
    let c10 = crate::hop::physics::DIAGONAL_SPEED;
    see_int(&c10, seen);
    let c11 = crate::hop::physics::GROUND_ACCEL;
    see_int(&c11, seen);
    let c12 = crate::hop::physics::AIR_ACCEL;
    see_int(&c12, seen);
    let c13 = crate::hop::physics::GRAVITY;
    see_int(&c13, seen);
    let c14 = crate::hop::physics::MAX_FALL;
    see_int(&c14, seen);
    let c15 = crate::hop::physics::JUMP_SPEED;
    see_int(&c15, seen);
    let c16 = crate::hop::physics::HOP_CUT;
    see_int(&c16, seen);
    let c17 = crate::hop::physics::COYOTE_TICKS;
    see_int(&c17, seen);
    let c18 = crate::hop::physics::STOMP_BOUNCE;
    see_int(&c18, seen);
    let c19 = crate::hop::physics::STOMP_LINE;
    see_int(&c19, seen);
    let c20 = crate::hop::physics::KILL_Y;
    see_int(&c20, seen);
    Ok(())
}

/// Every value the constants of `hop.world.speed_is_bounded` hold.
pub fn law_10(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::hop::levels::grass()?.to_owned();
    see_rgb(&c0, seen);
    let c1 = crate::hop::levels::stone()?.to_owned();
    see_rgb(&c1, seen);
    let c2 = crate::hop::levels::wood()?.to_owned();
    see_rgb(&c2, seen);
    let c3 = crate::hop::levels::meadow()?.to_owned();
    see_level(&c3, seen);
    let c4 = crate::hop::levels::ridge()?.to_owned();
    see_level(&c4, seen);
    let c5 = crate::hop::physics::body_half()?.to_owned();
    see_vec3(&c5, seen);
    let c6 = crate::hop::physics::crawler_half()?.to_owned();
    see_vec3(&c6, seen);
    let c7 = crate::hop::physics::GEM_HALF;
    see_int(&c7, seen);
    let c8 = crate::hop::physics::goal_half()?.to_owned();
    see_vec3(&c8, seen);
    let c9 = crate::hop::physics::RUN_SPEED;
    see_int(&c9, seen);
    let c10 = crate::hop::physics::DIAGONAL_SPEED;
    see_int(&c10, seen);
    let c11 = crate::hop::physics::GROUND_ACCEL;
    see_int(&c11, seen);
    let c12 = crate::hop::physics::AIR_ACCEL;
    see_int(&c12, seen);
    let c13 = crate::hop::physics::GRAVITY;
    see_int(&c13, seen);
    let c14 = crate::hop::physics::MAX_FALL;
    see_int(&c14, seen);
    let c15 = crate::hop::physics::JUMP_SPEED;
    see_int(&c15, seen);
    let c16 = crate::hop::physics::HOP_CUT;
    see_int(&c16, seen);
    let c17 = crate::hop::physics::COYOTE_TICKS;
    see_int(&c17, seen);
    let c18 = crate::hop::physics::STOMP_BOUNCE;
    see_int(&c18, seen);
    let c19 = crate::hop::physics::STOMP_LINE;
    see_int(&c19, seen);
    let c20 = crate::hop::physics::KILL_Y;
    see_int(&c20, seen);
    Ok(())
}

/// Every value the constants of `hop.world.lost_means_no_lives` hold.
pub fn law_11(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::hop::levels::grass()?.to_owned();
    see_rgb(&c0, seen);
    let c1 = crate::hop::levels::stone()?.to_owned();
    see_rgb(&c1, seen);
    let c2 = crate::hop::levels::wood()?.to_owned();
    see_rgb(&c2, seen);
    let c3 = crate::hop::levels::meadow()?.to_owned();
    see_level(&c3, seen);
    let c4 = crate::hop::levels::ridge()?.to_owned();
    see_level(&c4, seen);
    let c5 = crate::hop::physics::body_half()?.to_owned();
    see_vec3(&c5, seen);
    let c6 = crate::hop::physics::crawler_half()?.to_owned();
    see_vec3(&c6, seen);
    let c7 = crate::hop::physics::GEM_HALF;
    see_int(&c7, seen);
    let c8 = crate::hop::physics::goal_half()?.to_owned();
    see_vec3(&c8, seen);
    let c9 = crate::hop::physics::RUN_SPEED;
    see_int(&c9, seen);
    let c10 = crate::hop::physics::DIAGONAL_SPEED;
    see_int(&c10, seen);
    let c11 = crate::hop::physics::GROUND_ACCEL;
    see_int(&c11, seen);
    let c12 = crate::hop::physics::AIR_ACCEL;
    see_int(&c12, seen);
    let c13 = crate::hop::physics::GRAVITY;
    see_int(&c13, seen);
    let c14 = crate::hop::physics::MAX_FALL;
    see_int(&c14, seen);
    let c15 = crate::hop::physics::JUMP_SPEED;
    see_int(&c15, seen);
    let c16 = crate::hop::physics::HOP_CUT;
    see_int(&c16, seen);
    let c17 = crate::hop::physics::COYOTE_TICKS;
    see_int(&c17, seen);
    let c18 = crate::hop::physics::STOMP_BOUNCE;
    see_int(&c18, seen);
    let c19 = crate::hop::physics::STOMP_LINE;
    see_int(&c19, seen);
    let c20 = crate::hop::physics::KILL_Y;
    see_int(&c20, seen);
    Ok(())
}

/// Every value the constants of `hop.world.taken_are_real_gems` hold.
pub fn law_12(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::hop::levels::grass()?.to_owned();
    see_rgb(&c0, seen);
    let c1 = crate::hop::levels::stone()?.to_owned();
    see_rgb(&c1, seen);
    let c2 = crate::hop::levels::wood()?.to_owned();
    see_rgb(&c2, seen);
    let c3 = crate::hop::levels::meadow()?.to_owned();
    see_level(&c3, seen);
    let c4 = crate::hop::levels::ridge()?.to_owned();
    see_level(&c4, seen);
    let c5 = crate::hop::physics::body_half()?.to_owned();
    see_vec3(&c5, seen);
    let c6 = crate::hop::physics::crawler_half()?.to_owned();
    see_vec3(&c6, seen);
    let c7 = crate::hop::physics::GEM_HALF;
    see_int(&c7, seen);
    let c8 = crate::hop::physics::goal_half()?.to_owned();
    see_vec3(&c8, seen);
    let c9 = crate::hop::physics::RUN_SPEED;
    see_int(&c9, seen);
    let c10 = crate::hop::physics::DIAGONAL_SPEED;
    see_int(&c10, seen);
    let c11 = crate::hop::physics::GROUND_ACCEL;
    see_int(&c11, seen);
    let c12 = crate::hop::physics::AIR_ACCEL;
    see_int(&c12, seen);
    let c13 = crate::hop::physics::GRAVITY;
    see_int(&c13, seen);
    let c14 = crate::hop::physics::MAX_FALL;
    see_int(&c14, seen);
    let c15 = crate::hop::physics::JUMP_SPEED;
    see_int(&c15, seen);
    let c16 = crate::hop::physics::HOP_CUT;
    see_int(&c16, seen);
    let c17 = crate::hop::physics::COYOTE_TICKS;
    see_int(&c17, seen);
    let c18 = crate::hop::physics::STOMP_BOUNCE;
    see_int(&c18, seen);
    let c19 = crate::hop::physics::STOMP_LINE;
    see_int(&c19, seen);
    let c20 = crate::hop::physics::KILL_Y;
    see_int(&c20, seen);
    Ok(())
}

/// Every value the constants of `hop.tests.axes.a_wall_stops_a_run` hold.
pub fn test_1(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::hop::physics::body_half()?.to_owned();
    see_vec3(&c0, seen);
    let c1 = crate::hop::tests::axes::grey()?.to_owned();
    see_rgb(&c1, seen);
    Ok(())
}

/// Every value the constants of `hop.tests.axes.floors_and_ceilings` hold.
pub fn test_2(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::hop::physics::body_half()?.to_owned();
    see_vec3(&c0, seen);
    let c1 = crate::hop::tests::axes::grey()?.to_owned();
    see_rgb(&c1, seen);
    Ok(())
}

/// Every value the constants of `hop.tests.axes.platforms_catch_from_above` hold.
pub fn test_3(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::hop::physics::body_half()?.to_owned();
    see_vec3(&c0, seen);
    Ok(())
}

/// Every value the constants of `hop.tests.moves.a_jump_counts_for_so_long` hold.
pub fn test_12(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::hop::levels::grass()?.to_owned();
    see_rgb(&c0, seen);
    let c1 = crate::hop::levels::stone()?.to_owned();
    see_rgb(&c1, seen);
    let c2 = crate::hop::levels::meadow()?.to_owned();
    see_level(&c2, seen);
    let c3 = crate::hop::physics::body_half()?.to_owned();
    see_vec3(&c3, seen);
    let c4 = crate::hop::physics::crawler_half()?.to_owned();
    see_vec3(&c4, seen);
    let c5 = crate::hop::physics::GEM_HALF;
    see_int(&c5, seen);
    let c6 = crate::hop::physics::goal_half()?.to_owned();
    see_vec3(&c6, seen);
    let c7 = crate::hop::physics::RUN_SPEED;
    see_int(&c7, seen);
    let c8 = crate::hop::physics::DIAGONAL_SPEED;
    see_int(&c8, seen);
    let c9 = crate::hop::physics::GROUND_ACCEL;
    see_int(&c9, seen);
    let c10 = crate::hop::physics::AIR_ACCEL;
    see_int(&c10, seen);
    let c11 = crate::hop::physics::GRAVITY;
    see_int(&c11, seen);
    let c12 = crate::hop::physics::MAX_FALL;
    see_int(&c12, seen);
    let c13 = crate::hop::physics::JUMP_SPEED;
    see_int(&c13, seen);
    let c14 = crate::hop::physics::HOP_CUT;
    see_int(&c14, seen);
    let c15 = crate::hop::physics::COYOTE_TICKS;
    see_int(&c15, seen);
    let c16 = crate::hop::physics::STOMP_BOUNCE;
    see_int(&c16, seen);
    let c17 = crate::hop::physics::STOMP_LINE;
    see_int(&c17, seen);
    let c18 = crate::hop::physics::KILL_Y;
    see_int(&c18, seen);
    let c19 = crate::hop::tests::moves::jump()?.to_owned();
    see_pad(&c19, seen);
    let c20 = crate::hop::tests::moves::rest()?.to_owned();
    see_pad(&c20, seen);
    Ok(())
}

/// A value of `Level`, and what it holds.
fn see_level(v: &crate::hop::model::Level, seen: &mut Seen<Typed>) {
    seen.of.level.push(v.to_owned());
    see_text(&v.name, seen);
    see_vec3(&v.start, seen);
    see_list_solid(&v.solids, seen);
    see_list_mover(&v.movers, seen);
    see_list_gem(&v.gems, seen);
    see_list_crawler(&v.crawlers, seen);
    see_vec3(&v.goal, seen);
}

/// A value of `Int`, and what it holds.
fn see_int(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.int.push(*v);
    seen.ints.push(*v);
}

/// A value of `Player`, and what it holds.
fn see_player(v: &crate::hop::model::Player, seen: &mut Seen<Typed>) {
    seen.of.player.push(v.to_owned());
    see_vec3(&v.at, seen);
    see_vec3(&v.vel, seen);
    see_range_0_6(&Int::from(v.coyote), seen);
    see_option_int(&v.riding, seen);
    see_range_0_359(&Int::from(v.yaw), seen);
}

/// A value of `Set[Int]`, and what it holds.
fn see_set_int(v: &BTreeSet<Int>, seen: &mut Seen<Typed>) {
    for x in v {
        see_int(x, seen);
    }
}

/// A value of `Map[Int, Crawler]`, and what it holds.
fn see_map_int_crawler(
    v: &BTreeMap<Int, crate::hop::model::Crawler>,
    seen: &mut Seen<Typed>,
) {
    for (k, x) in v {
        see_int(k, seen);
        see_crawler(x, seen);
    }
}

/// A value of `0..=3`, and what it holds.
fn see_range_0_3(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.range_0_3.push(*v);
    seen.ints.push(*v);
}

/// A value of `LevelNo`, and what it holds.
fn see_level_no(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.level_no.push(*v);
    see_range_1_2(v, seen);
}

/// A value of `Text`, and what it holds.
fn see_text(v: &str, seen: &mut Seen<Typed>) {
    seen.of.text.push(v.to_owned());
    seen.texts.push(v.to_owned());
}

/// A value of `Pad`, and what it holds.
fn see_pad(v: &crate::hop::model::Pad, seen: &mut Seen<Typed>) {
    seen.of.pad.push(v.to_owned());
}

/// A value of `Rgb`, and what it holds.
fn see_rgb(v: &crate::hop::model::Rgb, seen: &mut Seen<Typed>) {
    seen.of.rgb.push(v.to_owned());
    see_range_0_255(&Int::from(v.r), seen);
    see_range_0_255(&Int::from(v.g), seen);
    see_range_0_255(&Int::from(v.b), seen);
}

/// A value of `Vec3`, and what it holds.
fn see_vec3(v: &crate::hop::geom::Vec3, seen: &mut Seen<Typed>) {
    seen.of.vec3.push(v.to_owned());
    see_sub(&Int::from(v.x), seen);
    see_sub(&Int::from(v.y), seen);
    see_sub(&Int::from(v.z), seen);
}

/// A value of `List[Solid]`, and what it holds.
fn see_list_solid(v: &[crate::hop::model::Solid], seen: &mut Seen<Typed>) {
    for x in v {
        see_solid(x, seen);
    }
}

/// A value of `List[Mover]`, and what it holds.
fn see_list_mover(v: &[crate::hop::model::Mover], seen: &mut Seen<Typed>) {
    for x in v {
        see_mover(x, seen);
    }
}

/// A value of `List[Gem]`, and what it holds.
fn see_list_gem(v: &[crate::hop::model::Gem], seen: &mut Seen<Typed>) {
    for x in v {
        see_gem(x, seen);
    }
}

/// A value of `List[Crawler]`, and what it holds.
fn see_list_crawler(v: &[crate::hop::model::Crawler], seen: &mut Seen<Typed>) {
    for x in v {
        see_crawler(x, seen);
    }
}

/// A value of `0..=6`, and what it holds.
fn see_range_0_6(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.range_0_6.push(*v);
    seen.ints.push(*v);
}

/// A value of `Option[Int]`, and what it holds.
fn see_option_int(v: &Opt<Int>, seen: &mut Seen<Typed>) {
    if let Opt::Some(x) = v {
        see_int(x, seen);
    }
}

/// A value of `0..=359`, and what it holds.
fn see_range_0_359(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.range_0_359.push(*v);
    seen.ints.push(*v);
}

/// A value of `Crawler`, and what it holds.
fn see_crawler(v: &crate::hop::model::Crawler, seen: &mut Seen<Typed>) {
    seen.of.crawler.push(v.to_owned());
    see_int(&v.no, seen);
    see_vec3(&v.at, seen);
    see_sub(&Int::from(v.lo), seen);
    see_sub(&Int::from(v.hi), seen);
    see_range_minus1_1(&Int::from(v.dir), seen);
    see_range_1_8(&Int::from(v.speed), seen);
}

/// A value of `1..=2`, and what it holds.
fn see_range_1_2(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.range_1_2.push(*v);
    seen.ints.push(*v);
}

/// A value of `0..=255`, and what it holds.
fn see_range_0_255(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.range_0_255.push(*v);
    seen.ints.push(*v);
}

/// A value of `Sub`, and what it holds.
fn see_sub(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.sub.push(*v);
    see_range_minus1048576_1048576(v, seen);
}

/// A value of `Solid`, and what it holds.
fn see_solid(v: &crate::hop::model::Solid, seen: &mut Seen<Typed>) {
    seen.of.solid.push(v.to_owned());
    see_box(&v.r#box, seen);
    see_rgb(&v.color, seen);
}

/// A value of `Mover`, and what it holds.
fn see_mover(v: &crate::hop::model::Mover, seen: &mut Seen<Typed>) {
    seen.of.mover.push(v.to_owned());
    see_int(&v.no, seen);
    see_box(&v.home, seen);
    see_vec3(&v.step, seen);
    see_range_1_1024(&Int::from(v.span), seen);
    see_rgb(&v.color, seen);
}

/// A value of `Gem`, and what it holds.
fn see_gem(v: &crate::hop::model::Gem, seen: &mut Seen<Typed>) {
    seen.of.gem.push(v.to_owned());
    see_int(&v.no, seen);
    see_vec3(&v.at, seen);
}

/// A value of `-1..=1`, and what it holds.
fn see_range_minus1_1(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.range_minus1_1.push(*v);
    seen.ints.push(*v);
}

/// A value of `1..=8`, and what it holds.
fn see_range_1_8(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.range_1_8.push(*v);
    seen.ints.push(*v);
}

/// A value of `-1048576..=1048576`, and what it holds.
fn see_range_minus1048576_1048576(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.range_minus1048576_1048576.push(*v);
    seen.ints.push(*v);
}

/// A value of `Box`, and what it holds.
fn see_box(v: &crate::hop::geom::Box_, seen: &mut Seen<Typed>) {
    seen.of.r#box.push(v.to_owned());
    see_vec3(&v.lo, seen);
    see_vec3(&v.hi, seen);
}

/// A value of `1..=1024`, and what it holds.
fn see_range_1_1024(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.range_1_1024.push(*v);
    seen.ints.push(*v);
}
