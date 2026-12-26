//! Module `hop.world`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Show};
use crate::machine::Machine;
use std::collections::{BTreeMap, BTreeSet};

/// everything the screen needs, read once per frame
///
/// Record `hop.world.View`, `hop/world.slg:211`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct View {
    pub stage: crate::hop::model::Level,
    pub ticks: Int,
    pub player: crate::hop::model::Player,
    pub taken: BTreeSet<Int>,
    pub crawlers: Vec<crate::hop::model::Crawler>,
    pub lives: Int,
    pub mode: crate::hop::model::Mode,
}

impl Show for View {
    fn show(&self) -> String {
        rt::show::record(
            "View",
            &[
                ("stage", self.stage.show()),
                ("ticks", self.ticks.show()),
                ("player", self.player.show()),
                ("taken", self.taken.show()),
                ("crawlers", self.crawlers.show()),
                ("lives", self.lives.show()),
                ("mode", self.mode.show()),
            ],
        )
    }
}

/// Fn `hop.world.far`, `hop/world.slg:157`.
pub fn far(at: &crate::hop::geom::Vec3) -> R<Int> {
    Ok(rt::int::abs(Int::from(at.x))?.max(rt::int::abs(Int::from(at.z))?))
}

/// Fn `hop.world.may_jump`, `hop/world.slg:164`.
pub fn may_jump(p: &crate::hop::model::Player) -> R<bool> {
    Ok(p.grounded || p.coyote > 0 || (matches!(&p.riding, Opt::Some(_))))
}

/// Fn `hop.world.on_beat`, `hop/world.slg:172`.
pub fn on_beat(
    c: &crate::hop::model::Crawler,
    home: &crate::hop::model::Crawler,
) -> R<bool> {
    let mut tmp1 = c.to_owned();
    let tmp2 = home.at.clone();
    tmp1.at = tmp2;
    let tmp3 = Int::from(home.dir);
    rt::claim(crate::conform::range_minus1_1(&tmp3)?, "field `dir`")?;
    tmp1.dir = rt::word::fit::<i64>(tmp3)?;
    Ok(
        (tmp1 == *home
            && {
                let mut tmp4 = c.at.clone();
                let tmp5 = Int::from(home.at.x);
                rt::claim(crate::conform::sub(&tmp5)?, "field `x`")?;
                tmp4.x = rt::word::fit::<i64>(tmp5)?;
                tmp4 == home.at
            }) && c.lo <= c.at.x && c.at.x <= c.hi,
    )
}

/// Fn `hop.world.mode_text`, `hop/world.slg:201`.
pub fn mode_text(m_: &crate::hop::model::Mode) -> R<String> {
    Ok(
        match m_ {
            crate::hop::model::Mode::Playing => String::from("playing"),
            crate::hop::model::Mode::Won => String::from("won"),
            crate::hop::model::Mode::Lost => String::from("lost"),
        },
    )
}

/// one line that sums up a run, printed after the last tick
///
/// Fn `hop.world.summary`, `hop/world.slg:207`.
pub fn summary(m: &mut Machine) -> R<String> {
    let tmp1 = m.world.ticks.show();
    let tmp2 = mode_text(&m.world.mode)?;
    let tmp3 = rt::int::count(m.world.taken.len()).show();
    let tmp4 = rt::int::count(m.world.stage.gems.len()).show();
    let tmp5 = m.world.lives.show();
    Ok(
        format!(
            "end {} {} gems {}/{} lives {} at {}",
            tmp1,
            tmp2,
            tmp3,
            tmp4,
            tmp5,
            crate::hop::geom::vec_text(&m.world.player.at)?,
        ),
    )
}

/// Fn `hop.world.view`, `hop/world.slg:222`.
pub fn view(m: &mut Machine) -> R<View> {
    let tmp1 = m.world.stage.clone();
    let tmp2 = m.world.ticks;
    let tmp3 = m.world.player.clone();
    let tmp4 = m.world.taken.clone();
    let tmp5 = m.world.crawlers.values().cloned().collect::<Vec<_>>();
    let tmp6 = m.world.lives;
    Ok(View {
        stage: tmp1,
        ticks: tmp2,
        player: tmp3,
        taken: tmp4,
        crawlers: tmp5,
        lives: tmp6,
        mode: m.world.mode.clone(),
    })
}

/// every level starts the same way: three lives, nothing taken, every crawler home
///
/// Rule `hop.world.start`, `hop/world.slg:26`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn start(m: &mut Machine, level: Int) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            rt::claim(
                crate::conform::level_no(&level)?,
                "argument `level` of hop.world.start",
            )?;
            let l: crate::hop::model::Level = crate::hop::levels::level(level)?;
            m.set_stage(l.clone());
            m.set_ticks(0);
            m.set_player(
                crate::hop::model::Player::new(
                    l.start.clone(),
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                )?,
            );
            m.set_taken(BTreeSet::<Int>::new());
            m.set_crawlers(BTreeMap::<Int, crate::hop::model::Crawler>::new());
            for c in &l.crawlers {
                m.set_crawlers_at(c.no, c.to_owned());
            }
            m.set_lives(3);
            m.set_mode(crate::hop::model::Mode::Playing);
            crate::machine::out_line(m, format!("0 level {}", l.name))?;
            Ok(())
        },
    )
}

/// a hit or a fall costs a life and sends the hero back to the start; the last one ends the game
///
/// Rule `hop.world.lose`, `hop/world.slg:44`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn lose(m: &mut Machine, why: &str) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            if m.world.mode != crate::hop::model::Mode::Playing {
                return Err(rt::fail("Over", vec![]));
            }
            let tmp1 = format!("{} {}", m.world.ticks.show(), why);
            crate::machine::out_line(m, tmp1)?;
            let tmp2 = m.world.lives - 1;
            rt::claim(crate::conform::range_0_3(&tmp2)?, "a write to hop.world.lives")?;
            m.set_lives(tmp2);
            m.set_player(
                crate::hop::model::Player::new(
                    m.world.stage.start.clone(),
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                )?,
            );
            if m.world.lives == 0 {
                m.set_mode(crate::hop::model::Mode::Lost);
                let tmp3 = format!("{} lost", m.world.ticks.show());
                crate::machine::out_line(m, tmp3)?;
            }
            Ok(())
        },
    )
}

/// one tick of play: carry, steer, jump, fall, then everything the hero touches
///
/// Rule `hop.world.step`, `hop/world.slg:56`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn step(m: &mut Machine, pad: &crate::hop::model::Pad) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            if m.world.mode != crate::hop::model::Mode::Playing {
                return Err(rt::fail("Over", vec![]));
            }
            let t: Int = rt::int::add(m.world.ticks, 1)?;
            m.set_ticks(t);
            let was: crate::hop::model::Player = m.world.player.clone();
            let tops: Vec<crate::hop::physics::Placed> = rt::list::map(
                &m.world.stage.movers,
                |m_: &crate::hop::model::Mover| -> R<crate::hop::physics::Placed> {
                    Ok(crate::hop::physics::Placed {
                        no: m_.no,
                        r#box: crate::hop::physics::mover_box(m_, t)?,
                    })
                },
            )?;
            let mut at: crate::hop::geom::Vec3 = was.at.clone();
            if matches!(&was.riding, Opt::Some(_)) {
                let ridden: Vec<crate::hop::model::Mover> = rt::list::filter(
                    &m.world.stage.movers,
                    |m_: &crate::hop::model::Mover| -> R<bool> {
                        Ok(was.riding == Opt::Some(m_.no))
                    },
                )?;
                for m_ in &ridden {
                    at = crate::hop::geom::plus(
                        &at,
                        &crate::hop::physics::mover_shift(m_, t)?,
                    )?;
                }
            }
            let target: crate::hop::geom::Vec3 = crate::hop::physics::walk_target(pad)?;
            let accel: Int = if was.grounded {
                crate::hop::physics::GROUND_ACCEL
            } else {
                crate::hop::physics::AIR_ACCEL
            };
            let mut vy: Int = Int::from(was.vel.y);
            let mut coyote: Int = Int::from(was.coyote);
            if pad.jump && !was.jump_held && (was.grounded || was.coyote > 0) {
                vy = crate::hop::physics::JUMP_SPEED;
                coyote = 0;
                crate::machine::out_line(m, format!("{} jump", t.show()))?;
            } else if !pad.jump && vy > crate::hop::physics::HOP_CUT {
                vy = crate::hop::physics::HOP_CUT;
            }
            vy = rt::int::sub(vy, crate::hop::physics::GRAVITY)?
                .max(0 - crate::hop::physics::MAX_FALL);
            let sx: crate::hop::physics::Axis = crate::hop::physics::slide_x(
                &at,
                crate::hop::geom::approach(
                    Int::from(was.vel.x),
                    Int::from(target.x),
                    accel,
                )?,
                &m.world.stage.solids,
            )?;
            let mut tmp1 = at;
            let tmp2 = sx.pos;
            rt::claim(crate::conform::sub(&tmp2)?, "field `x`")?;
            tmp1.x = rt::word::fit::<i64>(tmp2)?;
            at = tmp1;
            let sz: crate::hop::physics::Axis = crate::hop::physics::slide_z(
                &at,
                crate::hop::geom::approach(
                    Int::from(was.vel.z),
                    Int::from(target.z),
                    accel,
                )?,
                &m.world.stage.solids,
            )?;
            let mut tmp3 = at;
            let tmp4 = sz.pos;
            rt::claim(crate::conform::sub(&tmp4)?, "field `z`")?;
            tmp3.z = rt::word::fit::<i64>(tmp4)?;
            at = tmp3;
            let f: crate::hop::physics::Fall = crate::hop::physics::fall(
                &at,
                vy,
                &m.world.stage.solids,
                &tops,
            )?;
            let mut tmp5 = at;
            let tmp6 = f.y;
            rt::claim(crate::conform::sub(&tmp6)?, "field `y`")?;
            tmp5.y = rt::word::fit::<i64>(tmp6)?;
            at = tmp5;
            if f.grounded && !was.grounded {
                crate::machine::out_line(m, format!("{} land", t.show()))?;
            }
            m.set_player(
                crate::hop::model::Player::new(
                    at.clone(),
                    Some(crate::hop::geom::Vec3::new(sx.vel, f.vel, sz.vel)?),
                    Some(f.grounded),
                    Some(
                        if f.grounded {
                            crate::hop::physics::COYOTE_TICKS
                        } else {
                            rt::int::sub(coyote, 1)?.max(0)
                        },
                    ),
                    Some(pad.jump),
                    Some(f.riding),
                    Some(crate::hop::physics::facing(pad, Int::from(was.yaw))?),
                )?,
            );
            for c in m.world.crawlers.values().cloned().collect::<Vec<_>>() {
                m.set_crawlers_at(c.no, crate::hop::physics::patrol(&c)?);
            }
            let hero: crate::hop::geom::Box_ = crate::hop::physics::body(&at)?;
            let mut tmp7 = 0;
            while let Some(g) = m.world.stage.gems.get(tmp7).cloned() {
                tmp7 += 1;
                if !m.world.taken.contains(&g.no)
                    && crate::hop::geom::touches(
                        &hero,
                        &crate::hop::geom::around_centre(
                            &g.at,
                            crate::hop::physics::GEM_HALF,
                        )?,
                    )?
                {
                    m.insert_taken(g.no);
                    crate::machine::out_line(
                        m,
                        format!("{} gem {}", t.show(), g.no.show()),
                    )?;
                }
            }
            let mut alive: bool = true;
            for c in m.world.crawlers.values().cloned().collect::<Vec<_>>() {
                if alive
                    && crate::hop::geom::touches(
                        &hero,
                        &crate::hop::physics::crawler_box(&c)?,
                    )?
                {
                    if crate::hop::physics::stomps(Int::from(at.y), vy, &c)? {
                        m.remove_crawlers(c.no);
                        let tmp10 = m.world.player.clone();
                        let mut tmp8 = m.world.player.vel.clone();
                        let tmp9 = crate::hop::physics::STOMP_BOUNCE;
                        rt::claim(crate::conform::sub(&tmp9)?, "field `y`")?;
                        tmp8.y = rt::word::fit::<i64>(tmp9)?;
                        let mut tmp11 = tmp10;
                        let tmp12 = tmp8;
                        tmp11.vel = tmp12;
                        let tmp13 = false;
                        tmp11.grounded = tmp13;
                        let tmp14 = Opt::None;
                        tmp11.riding = tmp14;
                        m.set_player(tmp11);
                        crate::machine::out_line(
                            m,
                            format!("{} stomp {}", t.show(), c.no.show()),
                        )?;
                    } else {
                        lose(m, "hit")?;
                        alive = false;
                    }
                }
            }
            if alive && Int::from(at.y) < crate::hop::physics::KILL_Y {
                lose(m, "fall")?;
                alive = false;
            }
            let goal: crate::hop::geom::Box_ = crate::hop::geom::around_feet(
                &m.world.stage.goal,
                crate::hop::physics::goal_half()?,
            )?;
            if alive && crate::hop::geom::touches(&hero, &goal)? {
                m.set_mode(crate::hop::model::Mode::Won);
                crate::machine::out_line(m, format!("{} won", t.show()))?;
            }
            Ok(())
        },
    )
}

/// a body just past the first ledge of the meadow, still within its coyote ticks
///
/// Test `hop.world.past_the_first_ledge`, `hop/world.slg:234`.
pub fn past_the_first_ledge(_m: &mut Machine) -> R<()> {
    Ok(())
}

/// running at the stone step of the meadow
///
/// Test `hop.world.running_at_the_step`, `hop/world.slg:238`.
pub fn running_at_the_step(_m: &mut Machine) -> R<()> {
    Ok(())
}

/// a one-metre room whose ceiling is lower than a jump
///
/// Test `hop.world.under_a_low_ceiling`, `hop/world.slg:245`.
pub fn under_a_low_ceiling(_m: &mut Machine) -> R<()> {
    Ok(())
}

/// Test `hop.world.riding_the_mover`, `hop/world.slg:266`.
pub fn riding_the_mover(_m: &mut Machine) -> R<()> {
    Ok(())
}

/// Test `hop.world.above_the_mover`, `hop/world.slg:272`.
pub fn above_the_mover(_m: &mut Machine) -> R<()> {
    Ok(())
}

/// Test `hop.world.at_the_third_gem`, `hop/world.slg:275`.
pub fn at_the_third_gem(_m: &mut Machine) -> R<()> {
    Ok(())
}

/// Test `hop.world.at_the_third_gem_with_one_life`, `hop/world.slg:278`.
pub fn at_the_third_gem_with_one_life(_m: &mut Machine) -> R<()> {
    Ok(())
}

/// Test `hop.world.under_the_first_gem`, `hop/world.slg:285`.
pub fn under_the_first_gem(_m: &mut Machine) -> R<()> {
    Ok(())
}

/// Test `hop.world.falling_on_the_crawler`, `hop/world.slg:288`.
pub fn falling_on_the_crawler(_m: &mut Machine) -> R<()> {
    Ok(())
}

/// Test `hop.world.running_at_the_crawler`, `hop/world.slg:296`.
pub fn running_at_the_crawler(_m: &mut Machine) -> R<()> {
    Ok(())
}

/// Test `hop.world.between_two_crawlers_at_the_flag`, `hop/world.slg:304`.
pub fn between_two_crawlers_at_the_flag(_m: &mut Machine) -> R<()> {
    Ok(())
}

/// Test `hop.world.falling_onto_the_line`, `hop/world.slg:314`.
pub fn falling_onto_the_line(_m: &mut Machine) -> R<()> {
    Ok(())
}

/// Test `hop.world.about_to_fall_out`, `hop/world.slg:320`.
pub fn about_to_fall_out(_m: &mut Machine) -> R<()> {
    Ok(())
}

/// Test `hop.world.about_to_fall_out_for_the_last_time`, `hop/world.slg:326`.
pub fn about_to_fall_out_for_the_last_time(_m: &mut Machine) -> R<()> {
    Ok(())
}

/// Test `hop.world.beside_the_flag`, `hop/world.slg:333`.
pub fn beside_the_flag(_m: &mut Machine) -> R<()> {
    Ok(())
}

/// a gem already taken, then a fall
///
/// Test `hop.world.about_to_fall_out_holding_a_gem`, `hop/world.slg:336`.
pub fn about_to_fall_out_holding_a_gem(_m: &mut Machine) -> R<()> {
    Ok(())
}

/// rising beside a crawler, feet above its middle
///
/// Test `hop.world.rising_beside_the_crawler`, `hop/world.slg:344`.
pub fn rising_beside_the_crawler(_m: &mut Machine) -> R<()> {
    Ok(())
}

/// under the mover, inside its thickness, falling
///
/// Test `hop.world.under_the_mover`, `hop/world.slg:353`.
pub fn under_the_mover(_m: &mut Machine) -> R<()> {
    Ok(())
}

/// falling as fast as anything falls, onto the first floor
///
/// Test `hop.world.falling_fast_onto_the_floor`, `hop/world.slg:357`.
pub fn falling_fast_onto_the_floor(_m: &mut Machine) -> R<()> {
    Ok(())
}

/// every tick in the air costs more height than it gives way, so a fall ends below the kill line near the level
///
/// Law `hop.world.a_fall_ends_near`, `hop/world.slg:159`.
pub fn a_fall_ends_near(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: &crate::machine::Moment| -> R<bool> {
            Ok(
                Int::from(w.player.at.y) >= crate::hop::physics::KILL_Y
                    && rt::int::add(
                        rt::int::add(
                            rt::int::mul(3, far(&w.player.at)?)?,
                            Int::from(w.player.at.y),
                        )?,
                        45 * Int::from(w.player.vel.y),
                    )? <= 24576,
            )
        },
    )
}

/// whoever may jump stood on a level at most a few ticks ago: 6464 is its farthest edge and half a hero
///
/// Law `hop.world.a_jump_starts_near`, `hop/world.slg:166`.
pub fn a_jump_starts_near(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: &crate::machine::Moment| -> R<bool> {
            Ok(
                !may_jump(&w.player)?
                    || (far(&w.player.at)?
                        <= (6464
                            + (24
                                * (crate::hop::physics::COYOTE_TICKS
                                    - Int::from(w.player.coyote))))
                        && Int::from(w.player.at.y)
                            <= (512
                                + (48
                                    * (crate::hop::physics::COYOTE_TICKS
                                        - Int::from(w.player.coyote))))),
            )
        },
    )
}

/// a crawler is one of the level's and never leaves its beat
///
/// Law `hop.world.crawlers_keep_their_beat`, `hop/world.slg:177`.
pub fn crawlers_keep_their_beat(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: &crate::machine::Moment| -> R<bool> {
            rt::list::all(
                &w.crawlers.keys().cloned().collect::<Vec<_>>(),
                |&n: &Int| -> R<bool> {
                    rt::list::any(
                        &w.stage.crawlers,
                        |home: &crate::hop::model::Crawler| -> R<bool> {
                            Ok(
                                home.no == n
                                    && on_beat(rt::list::map_at(&w.crawlers, &n)?, home)?,
                            )
                        },
                    )
                },
            )
        },
    )
}

/// the hero is never inside a solid
///
/// Law `hop.world.never_inside_a_solid`, `hop/world.slg:182`.
pub fn never_inside_a_solid(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: &crate::machine::Moment| -> R<bool> {
            rt::list::all(
                &w.stage.solids,
                |s: &crate::hop::model::Solid| -> R<bool> {
                    Ok(
                        !crate::hop::geom::overlaps(
                            &crate::hop::physics::body(&w.player.at)?,
                            &s.r#box,
                        )?,
                    )
                },
            )
        },
    )
}

/// speeds stay in bounds, so a body never passes through a solid in one tick
///
/// Law `hop.world.speed_is_bounded`, `hop/world.slg:187`.
pub fn speed_is_bounded(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: &crate::machine::Moment| -> R<bool> {
            Ok(
                rt::int::abs(Int::from(w.player.vel.x))?
                    <= crate::hop::physics::RUN_SPEED
                    && rt::int::abs(Int::from(w.player.vel.z))?
                        <= crate::hop::physics::RUN_SPEED
                    && (0 - crate::hop::physics::MAX_FALL) <= Int::from(w.player.vel.y)
                    && Int::from(w.player.vel.y) <= crate::hop::physics::JUMP_SPEED,
            )
        },
    )
}

/// no lives left is exactly a lost game
///
/// Law `hop.world.lost_means_no_lives`, `hop/world.slg:193`.
pub fn lost_means_no_lives(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: &crate::machine::Moment| -> R<bool> {
            Ok((w.lives == 0) == (w.mode == crate::hop::model::Mode::Lost))
        },
    )
}

/// a taken gem is one the level has
///
/// Law `hop.world.taken_are_real_gems`, `hop/world.slg:197`.
pub fn taken_are_real_gems(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: &crate::machine::Moment| -> R<bool> {
            rt::list::all(
                &w.taken.iter().cloned().collect::<Vec<_>>(),
                |&n: &Int| -> R<bool> {
                    rt::list::any(
                        &w.stage.gems,
                        |it: &crate::hop::model::Gem| -> R<bool> { Ok(it.no == n) },
                    )
                },
            )
        },
    )
}
