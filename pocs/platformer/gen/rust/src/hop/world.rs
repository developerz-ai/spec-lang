//! Module `hop.world`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Show};
use crate::machine::Machine;
use std::collections::{BTreeMap, BTreeSet};

/// everything the screen needs, read once per frame
///
/// Record `hop.world.View`, `hop/world.slg:209`.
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

/// Fn `hop.world.far`, `hop/world.slg:155`.
pub fn far(at: crate::hop::geom::Vec3) -> R<Int> {
    Ok(rt::int::abs(at.x)?.max(rt::int::abs(at.z)?))
}

/// Fn `hop.world.may_jump`, `hop/world.slg:162`.
pub fn may_jump(p: crate::hop::model::Player) -> R<bool> {
    Ok((p.grounded || (p.coyote > 0)) || (matches!(&p.riding, Opt::Some(_))))
}

/// Fn `hop.world.on_beat`, `hop/world.slg:170`.
pub fn on_beat(
    c: crate::hop::model::Crawler,
    home: crate::hop::model::Crawler,
) -> R<bool> {
    let mut tmp1 = c.clone();
    let tmp2 = home.at.clone();
    tmp1.at = tmp2;
    let tmp3 = home.dir;
    rt::claim(crate::conform::range_minus1_1(&tmp3)?, "field `dir`")?;
    tmp1.dir = tmp3;
    Ok(
        ((tmp1 == home)
            && {
                let mut tmp4 = c.at.clone();
                let tmp5 = home.at.x;
                rt::claim(crate::conform::sub(&tmp5)?, "field `x`")?;
                tmp4.x = tmp5;
                tmp4 == home.at
            })
            && {
                let tmp6 = c.lo;
                {
                    let tmp7 = c.at.x;
                    tmp6 <= tmp7
                        && {
                            let tmp8 = c.hi;
                            tmp7 <= tmp8
                        }
                }
            },
    )
}

/// Fn `hop.world.mode_text`, `hop/world.slg:199`.
pub fn mode_text(m_: crate::hop::model::Mode) -> R<String> {
    Ok(
        match &m_ {
            crate::hop::model::Mode::Playing => String::from("playing"),
            crate::hop::model::Mode::Won => String::from("won"),
            crate::hop::model::Mode::Lost => String::from("lost"),
        },
    )
}

/// one line that sums up a run, printed after the last tick
///
/// Fn `hop.world.summary`, `hop/world.slg:205`.
pub fn summary(m: &mut Machine) -> R<String> {
    let tmp1 = m.world.ticks.show();
    let tmp2 = mode_text(m.world.mode.clone())?;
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
            crate::hop::geom::vec_text(m.world.player.at.clone())?,
        ),
    )
}

/// Fn `hop.world.view`, `hop/world.slg:220`.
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
            for c in l.crawlers.clone() {
                let tmp1 = c.clone();
                m.set_crawlers_at(c.no, tmp1);
            }
            rt::claim(crate::conform::range_0_3(&3)?, "a write to hop.world.lives")?;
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
pub fn lose(m: &mut Machine, why: String) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            if !(m.world.mode == crate::hop::model::Mode::Playing) {
                return Err(rt::fail("Over", Vec::new()));
            }
            let tmp1 = format!("{} {}", m.world.ticks.show(), why);
            crate::machine::out_line(m, tmp1)?;
            let tmp2 = rt::int::sub(m.world.lives, 1)?;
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
pub fn step(m: &mut Machine, pad: crate::hop::model::Pad) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            if !(m.world.mode == crate::hop::model::Mode::Playing) {
                return Err(rt::fail("Over", Vec::new()));
            }
            let t: Int = rt::int::add(m.world.ticks, 1)?;
            m.set_ticks(t);
            let was: crate::hop::model::Player = m.world.player.clone();
            let tops: Vec<crate::hop::physics::Placed> = rt::list::map(
                &m.world.stage.movers,
                |m_: crate::hop::model::Mover| -> R<crate::hop::physics::Placed> {
                    Ok(crate::hop::physics::Placed {
                        no: m_.no,
                        r#box: crate::hop::physics::mover_box(m_.clone(), t)?,
                    })
                },
            )?;
            let mut at: crate::hop::geom::Vec3 = was.at.clone();
            if matches!(&was.riding, Opt::Some(_)) {
                let ridden: Vec<crate::hop::model::Mover> = rt::list::filter(
                    &m.world.stage.movers,
                    |m_: crate::hop::model::Mover| -> R<bool> {
                        Ok(was.riding == Opt::Some(m_.no))
                    },
                )?;
                for m_ in ridden.clone() {
                    at = crate::hop::geom::plus(
                        at.clone(),
                        crate::hop::physics::mover_shift(m_.clone(), t)?,
                    )?;
                }
            }
            let target: crate::hop::geom::Vec3 = crate::hop::physics::walk_target(
                pad.clone(),
            )?;
            let accel: Int = if was.grounded {
                crate::hop::physics::GROUND_ACCEL
            } else {
                crate::hop::physics::AIR_ACCEL
            };
            let mut vy: Int = was.vel.y;
            let mut coyote: Int = was.coyote;
            if (pad.jump && (!was.jump_held)) && (was.grounded || (was.coyote > 0)) {
                vy = crate::hop::physics::JUMP_SPEED;
                coyote = 0;
                crate::machine::out_line(m, format!("{} jump", t.show()))?;
            } else {
                if (!pad.jump) && (vy > crate::hop::physics::HOP_CUT) {
                    vy = crate::hop::physics::HOP_CUT;
                }
            }
            vy = rt::int::sub(vy, crate::hop::physics::GRAVITY)?
                .max(rt::int::sub(0, crate::hop::physics::MAX_FALL)?);
            let tmp1 = at.clone();
            let tmp2 = crate::hop::geom::approach(was.vel.x, target.x, accel)?;
            let sx: crate::hop::physics::Axis = crate::hop::physics::slide_x(
                tmp1,
                tmp2,
                m.world.stage.solids.clone(),
            )?;
            let mut tmp3 = at.clone();
            let tmp4 = sx.pos;
            rt::claim(crate::conform::sub(&tmp4)?, "field `x`")?;
            tmp3.x = tmp4;
            at = tmp3;
            let tmp5 = at.clone();
            let tmp6 = crate::hop::geom::approach(was.vel.z, target.z, accel)?;
            let sz: crate::hop::physics::Axis = crate::hop::physics::slide_z(
                tmp5,
                tmp6,
                m.world.stage.solids.clone(),
            )?;
            let mut tmp7 = at.clone();
            let tmp8 = sz.pos;
            rt::claim(crate::conform::sub(&tmp8)?, "field `z`")?;
            tmp7.z = tmp8;
            at = tmp7;
            let tmp9 = at.clone();
            let f: crate::hop::physics::Fall = crate::hop::physics::fall(
                tmp9,
                vy,
                m.world.stage.solids.clone(),
                tops.clone(),
            )?;
            let mut tmp10 = at.clone();
            let tmp11 = f.y;
            rt::claim(crate::conform::sub(&tmp11)?, "field `y`")?;
            tmp10.y = tmp11;
            at = tmp10;
            if f.grounded && (!was.grounded) {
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
                    Some(f.riding.clone()),
                    Some(crate::hop::physics::facing(pad.clone(), was.yaw)?),
                )?,
            );
            for c in m.world.crawlers.values().cloned().collect::<Vec<_>>() {
                let tmp12 = crate::hop::physics::patrol(c.clone())?;
                m.set_crawlers_at(c.no, tmp12);
            }
            for g in m.world.stage.gems.clone() {
                if (!m.world.taken.contains(&g.no))
                    && crate::hop::geom::touches(
                        crate::hop::physics::body(at.clone())?,
                        crate::hop::geom::around_centre(
                            g.at.clone(),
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
                        crate::hop::physics::body(at.clone())?,
                        crate::hop::physics::crawler_box(c.clone())?,
                    )?
                {
                    if crate::hop::physics::stomps(at.y, vy, c.clone())? {
                        m.remove_crawlers(c.no);
                        let tmp15 = m.world.player.clone();
                        let mut tmp13 = m.world.player.vel.clone();
                        let tmp14 = crate::hop::physics::STOMP_BOUNCE;
                        rt::claim(crate::conform::sub(&tmp14)?, "field `y`")?;
                        tmp13.y = tmp14;
                        let mut tmp16 = tmp15;
                        let tmp17 = tmp13;
                        tmp16.vel = tmp17;
                        let tmp18 = false;
                        tmp16.grounded = tmp18;
                        let tmp19 = Opt::None;
                        tmp16.riding = tmp19;
                        m.set_player(tmp16);
                        crate::machine::out_line(
                            m,
                            format!("{} stomp {}", t.show(), c.no.show()),
                        )?;
                    } else {
                        lose(m, String::from("hit"))?;
                        alive = false;
                    }
                }
            }
            if alive && (at.y < crate::hop::physics::kill_y()?) {
                lose(m, String::from("fall"))?;
                alive = false;
            }
            let goal: crate::hop::geom::Box_ = crate::hop::geom::around_feet(
                m.world.stage.goal.clone(),
                crate::hop::physics::goal_half()?,
            )?;
            if alive
                && crate::hop::geom::touches(
                    crate::hop::physics::body(at.clone())?,
                    goal.clone(),
                )?
            {
                m.set_mode(crate::hop::model::Mode::Won);
                crate::machine::out_line(m, format!("{} won", t.show()))?;
            }
            Ok(())
        },
    )
}

/// a body just past the first ledge of the meadow, still within its coyote ticks
///
/// Test `hop.world.past_the_first_ledge`, `hop/world.slg:232`.
pub fn past_the_first_ledge(_m: &mut Machine) -> R<()> {
    Ok(())
}

/// running at the stone step of the meadow
///
/// Test `hop.world.running_at_the_step`, `hop/world.slg:236`.
pub fn running_at_the_step(_m: &mut Machine) -> R<()> {
    Ok(())
}

/// a one-metre room whose ceiling is lower than a jump
///
/// Test `hop.world.under_a_low_ceiling`, `hop/world.slg:243`.
pub fn under_a_low_ceiling(_m: &mut Machine) -> R<()> {
    Ok(())
}

/// Test `hop.world.riding_the_mover`, `hop/world.slg:264`.
pub fn riding_the_mover(_m: &mut Machine) -> R<()> {
    Ok(())
}

/// Test `hop.world.above_the_mover`, `hop/world.slg:270`.
pub fn above_the_mover(_m: &mut Machine) -> R<()> {
    Ok(())
}

/// Test `hop.world.at_the_third_gem`, `hop/world.slg:273`.
pub fn at_the_third_gem(_m: &mut Machine) -> R<()> {
    Ok(())
}

/// Test `hop.world.falling_on_the_crawler`, `hop/world.slg:276`.
pub fn falling_on_the_crawler(_m: &mut Machine) -> R<()> {
    Ok(())
}

/// Test `hop.world.running_at_the_crawler`, `hop/world.slg:284`.
pub fn running_at_the_crawler(_m: &mut Machine) -> R<()> {
    Ok(())
}

/// Test `hop.world.about_to_fall_out`, `hop/world.slg:292`.
pub fn about_to_fall_out(_m: &mut Machine) -> R<()> {
    Ok(())
}

/// Test `hop.world.about_to_fall_out_for_the_last_time`, `hop/world.slg:298`.
pub fn about_to_fall_out_for_the_last_time(_m: &mut Machine) -> R<()> {
    Ok(())
}

/// Test `hop.world.beside_the_flag`, `hop/world.slg:305`.
pub fn beside_the_flag(_m: &mut Machine) -> R<()> {
    Ok(())
}

/// a gem already taken, then a fall
///
/// Test `hop.world.about_to_fall_out_holding_a_gem`, `hop/world.slg:308`.
pub fn about_to_fall_out_holding_a_gem(_m: &mut Machine) -> R<()> {
    Ok(())
}

/// rising beside a crawler, feet above its middle
///
/// Test `hop.world.rising_beside_the_crawler`, `hop/world.slg:316`.
pub fn rising_beside_the_crawler(_m: &mut Machine) -> R<()> {
    Ok(())
}

/// under the mover, inside its thickness, falling
///
/// Test `hop.world.under_the_mover`, `hop/world.slg:325`.
pub fn under_the_mover(_m: &mut Machine) -> R<()> {
    Ok(())
}

/// falling as fast as anything falls, onto the first floor
///
/// Test `hop.world.falling_fast_onto_the_floor`, `hop/world.slg:329`.
pub fn falling_fast_onto_the_floor(_m: &mut Machine) -> R<()> {
    Ok(())
}

/// every tick in the air costs more height than it gives way, so a fall ends below the kill line near the level
///
/// Law `hop.world.a_fall_ends_near`, `hop/world.slg:157`.
pub fn a_fall_ends_near(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: crate::machine::World| -> R<bool> {
            Ok(
                (w.player.at.y >= crate::hop::physics::kill_y()?)
                    && (rt::int::add(
                        rt::int::add(
                            rt::int::mul(3, far(w.player.at.clone())?)?,
                            w.player.at.y,
                        )?,
                        rt::int::mul(45, w.player.vel.y)?,
                    )? <= 24576),
            )
        },
    )
}

/// whoever may jump stood on a level at most a few ticks ago: 6464 is its farthest edge and half a hero
///
/// Law `hop.world.a_jump_starts_near`, `hop/world.slg:164`.
pub fn a_jump_starts_near(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: crate::machine::World| -> R<bool> {
            Ok(
                !may_jump(w.player.clone())?
                    || ((far(w.player.at.clone())?
                        <= rt::int::add(
                            6464,
                            rt::int::mul(
                                24,
                                rt::int::sub(
                                    crate::hop::physics::COYOTE_TICKS,
                                    w.player.coyote,
                                )?,
                            )?,
                        )?)
                        && (w.player.at.y
                            <= rt::int::add(
                                512,
                                rt::int::mul(
                                    48,
                                    rt::int::sub(
                                        crate::hop::physics::COYOTE_TICKS,
                                        w.player.coyote,
                                    )?,
                                )?,
                            )?)),
            )
        },
    )
}

/// a crawler is one of the level's and never leaves its beat
///
/// Law `hop.world.crawlers_keep_their_beat`, `hop/world.slg:175`.
pub fn crawlers_keep_their_beat(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: crate::machine::World| -> R<bool> {
            rt::list::all(
                &w.crawlers.keys().cloned().collect::<Vec<_>>(),
                |n: Int| -> R<bool> {
                    rt::list::any(
                        &w.stage.crawlers,
                        |home: crate::hop::model::Crawler| -> R<bool> {
                            Ok(
                                (home.no == n)
                                    && on_beat(
                                        rt::list::map_at(&w.crawlers, &n)?,
                                        home.clone(),
                                    )?,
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
/// Law `hop.world.never_inside_a_solid`, `hop/world.slg:180`.
pub fn never_inside_a_solid(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: crate::machine::World| -> R<bool> {
            rt::list::all(
                &w.stage.solids,
                |s: crate::hop::model::Solid| -> R<bool> {
                    Ok(
                        !crate::hop::geom::overlaps(
                            crate::hop::physics::body(w.player.at.clone())?,
                            s.r#box.clone(),
                        )?,
                    )
                },
            )
        },
    )
}

/// speeds stay in bounds, so a body never passes through a solid in one tick
///
/// Law `hop.world.speed_is_bounded`, `hop/world.slg:185`.
pub fn speed_is_bounded(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: crate::machine::World| -> R<bool> {
            Ok(
                ((rt::int::abs(w.player.vel.x)? <= crate::hop::physics::RUN_SPEED)
                    && (rt::int::abs(w.player.vel.z)? <= crate::hop::physics::RUN_SPEED))
                    && {
                        let tmp1 = rt::int::sub(0, crate::hop::physics::MAX_FALL)?;
                        {
                            let tmp2 = w.player.vel.y;
                            tmp1 <= tmp2
                                && {
                                    let tmp3 = crate::hop::physics::JUMP_SPEED;
                                    tmp2 <= tmp3
                                }
                        }
                    },
            )
        },
    )
}

/// no lives left is exactly a lost game
///
/// Law `hop.world.lost_means_no_lives`, `hop/world.slg:191`.
pub fn lost_means_no_lives(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: crate::machine::World| -> R<bool> {
            Ok((w.lives == 0) == (w.mode == crate::hop::model::Mode::Lost))
        },
    )
}

/// a taken gem is one the level has
///
/// Law `hop.world.taken_are_real_gems`, `hop/world.slg:195`.
pub fn taken_are_real_gems(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: crate::machine::World| -> R<bool> {
            rt::list::all(
                &w.taken.iter().cloned().collect::<Vec<_>>(),
                |n: Int| -> R<bool> {
                    rt::list::any(
                        &w.stage.gems,
                        |it: crate::hop::model::Gem| -> R<bool> { Ok(it.no == n) },
                    )
                },
            )
        },
    )
}
