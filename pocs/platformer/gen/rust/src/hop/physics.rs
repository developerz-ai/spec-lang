//! Module `hop.physics`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Show};

/// Record `hop.physics.Axis`, `hop/physics.slg:44`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Axis {
    pub pos: Int,
    pub vel: Int,
}

impl Show for Axis {
    fn show(&self) -> String {
        rt::show::record("Axis", &[("pos", self.pos.show()), ("vel", self.vel.show())])
    }
}

/// Record `hop.physics.Fall`, `hop/physics.slg:45`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Fall {
    pub y: Int,
    pub vel: Int,
    pub grounded: bool,
    pub riding: Opt<Int>,
}

impl Show for Fall {
    fn show(&self) -> String {
        rt::show::record(
            "Fall",
            &[
                ("y", self.y.show()),
                ("vel", self.vel.show()),
                ("grounded", self.grounded.show()),
                ("riding", self.riding.show()),
            ],
        )
    }
}

/// Record `hop.physics.Placed`, `hop/physics.slg:46`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Placed {
    pub no: Int,
    pub r#box: crate::hop::geom::Box_,
}

impl Show for Placed {
    fn show(&self) -> String {
        rt::show::record("Placed", &[("no", self.no.show()), ("box", self.r#box.show())])
    }
}

/// half the width, the full height and half the depth of the hero: 0.5 m by 0.75 m by 0.5 m
///
/// Constant `hop.physics.body_half`, `hop/physics.slg:11`.
pub fn body_half() -> R<&'static crate::hop::geom::Vec3> {
    static KEPT: std::sync::OnceLock<crate::hop::geom::Vec3> = std::sync::OnceLock::new();
    rt::memo::once(&KEPT, || { crate::hop::geom::Vec3::new(64, 192, 64) })
}

/// Constant `hop.physics.crawler_half`, `hop/physics.slg:14`.
pub fn crawler_half() -> R<&'static crate::hop::geom::Vec3> {
    static KEPT: std::sync::OnceLock<crate::hop::geom::Vec3> = std::sync::OnceLock::new();
    rt::memo::once(&KEPT, || { crate::hop::geom::Vec3::new(96, 128, 96) })
}

/// Constant `hop.physics.gem_half`, `hop/physics.slg:15`.
pub const GEM_HALF: Int = 64;

/// Constant `hop.physics.goal_half`, `hop/physics.slg:16`.
pub fn goal_half() -> R<&'static crate::hop::geom::Vec3> {
    static KEPT: std::sync::OnceLock<crate::hop::geom::Vec3> = std::sync::OnceLock::new();
    rt::memo::once(&KEPT, || { crate::hop::geom::Vec3::new(64, 768, 64) })
}

/// 3.75 m/s flat out; about the same speed on a diagonal, so a diagonal is not a shortcut
///
/// Constant `hop.physics.run_speed`, `hop/physics.slg:18`.
pub const RUN_SPEED: Int = 16;

/// Constant `hop.physics.diagonal_speed`, `hop/physics.slg:21`.
pub const DIAGONAL_SPEED: Int = 11;

/// Constant `hop.physics.ground_accel`, `hop/physics.slg:22`.
pub const GROUND_ACCEL: Int = 2;

/// Constant `hop.physics.air_accel`, `hop/physics.slg:23`.
pub const AIR_ACCEL: Int = 1;

/// Constant `hop.physics.gravity`, `hop/physics.slg:24`.
pub const GRAVITY: Int = 2;

/// never more than 48 sub-metres in a tick, less than the thinnest solid, so nothing passes through a floor
///
/// Constant `hop.physics.max_fall`, `hop/physics.slg:26`.
pub const MAX_FALL: Int = 48;

/// Constant `hop.physics.jump_speed`, `hop/physics.slg:29`.
pub const JUMP_SPEED: Int = 40;

/// letting go of jump early cuts the rise: a short hop
///
/// Constant `hop.physics.hop_cut`, `hop/physics.slg:31`.
pub const HOP_CUT: Int = 16;

/// a jump still counts for a few ticks after running off an edge
///
/// Constant `hop.physics.coyote_ticks`, `hop/physics.slg:34`.
pub const COYOTE_TICKS: Int = 6;

/// Constant `hop.physics.stomp_bounce`, `hop/physics.slg:37`.
pub const STOMP_BOUNCE: Int = 24;

/// a stomp lands on the upper half of a crawler
///
/// Constant `hop.physics.stomp_line`, `hop/physics.slg:39`.
pub const STOMP_LINE: Int = 64;

/// Constant `hop.physics.kill_y`, `hop/physics.slg:42`.
pub const KILL_Y: Int = -2048;

/// Fn `hop.physics.body`, `hop/physics.slg:48`.
pub fn body(at: &crate::hop::geom::Vec3) -> R<crate::hop::geom::Box_> {
    crate::hop::geom::around_feet(at, body_half()?)
}

/// Fn `hop.physics.crawler_box`, `hop/physics.slg:50`.
pub fn crawler_box(c: &crate::hop::model::Crawler) -> R<crate::hop::geom::Box_> {
    crate::hop::geom::around_feet(&c.at, crawler_half()?)
}

/// Fn `hop.physics.mover_box`, `hop/physics.slg:52`.
pub fn mover_box(m_: &crate::hop::model::Mover, t: Int) -> R<crate::hop::geom::Box_> {
    crate::hop::geom::shifted(
        &m_.home,
        &crate::hop::geom::scaled(
            &m_.step,
            crate::hop::geom::triangle(t, Int::from(m_.span))?,
        )?,
    )
}

/// a rider moves exactly as far as its mover did this tick
///
/// Fn `hop.physics.mover_shift`, `hop/physics.slg:56`.
pub fn mover_shift(m_: &crate::hop::model::Mover, t: Int) -> R<crate::hop::geom::Vec3> {
    crate::hop::geom::minus(
        &mover_box(m_, t)?.lo,
        &mover_box(m_, rt::int::sub(t, 1)?)?.lo,
    )
}

/// Fn `hop.physics.axis`, `hop/physics.slg:61`.
pub fn axis(neg: bool, pos: bool) -> R<Int> {
    Ok((if pos { 1 } else { 0 }) - (if neg { 1 } else { 0 }))
}

/// x runs right, z runs toward the camera, so forward is minus z
///
/// Fn `hop.physics.walk_target`, `hop/physics.slg:63`.
pub fn walk_target(pad: &crate::hop::model::Pad) -> R<crate::hop::geom::Vec3> {
    let dx: Int = axis(pad.left, pad.right)?;
    let dz: Int = axis(pad.forward, pad.back)?;
    let speed: Int = if dx != 0 && dz != 0 { DIAGONAL_SPEED } else { RUN_SPEED };
    crate::hop::geom::Vec3::new(rt::int::mul(dx, speed)?, 0, rt::int::mul(dz, speed)?)
}

/// the hero faces where the pad points, and keeps facing there when it lets go
///
/// Fn `hop.physics.facing`, `hop/physics.slg:77`.
pub fn facing(pad: &crate::hop::model::Pad, was: Int) -> R<Int> {
    let dx: Int = axis(pad.left, pad.right)?;
    let dz: Int = axis(pad.forward, pad.back)?;
    if dx == 1 {
        return Ok(if dz == -1 { 45 } else { if dz == 1 { 315 } else { 0 } });
    }
    if dx == -1 {
        return Ok(if dz == -1 { 135 } else { if dz == 1 { 225 } else { 180 } });
    }
    Ok(if dz == -1 { 90 } else { if dz == 1 { 270 } else { was } })
}

/// move on one axis, then stop flush against the first solid in the way
///
/// Fn `hop.physics.slide_x`, `hop/physics.slg:92`.
pub fn slide_x(
    at: &crate::hop::geom::Vec3,
    v: Int,
    solids: &[crate::hop::model::Solid],
) -> R<Axis> {
    if v == 0 {
        return Ok(Axis {
            pos: Int::from(at.x),
            vel: 0,
        });
    }
    let mut tmp1 = at.to_owned();
    let tmp2 = rt::int::add(Int::from(at.x), v)?;
    rt::claim(crate::conform::sub(&tmp2)?, "field `x`")?;
    tmp1.x = rt::word::fit::<i64>(tmp2)?;
    let next: crate::hop::geom::Box_ = body(&tmp1)?;
    let hits: Vec<&crate::hop::model::Solid> = rt::list::those(
        solids,
        |s: &crate::hop::model::Solid| -> R<bool> {
            crate::hop::geom::overlaps(&next, &s.r#box)
        },
    )?;
    if rt::int::count(hits.len()) == 0 {
        return Ok(Axis {
            pos: rt::int::add(Int::from(at.x), v)?,
            vel: v,
        });
    }
    if v > 0 {
        return Ok(Axis {
            pos: rt::list::least_of(
                &hits,
                |it: &crate::hop::model::Solid| -> R<Int> {
                    Ok(Int::from(it.r#box.lo.x))
                },
            )? - Int::from(body_half()?.x),
            vel: 0,
        });
    }
    Ok(Axis {
        pos: rt::list::greatest_of(
            &hits,
            |it: &crate::hop::model::Solid| -> R<Int> { Ok(Int::from(it.r#box.hi.x)) },
        )? + Int::from(body_half()?.x),
        vel: 0,
    })
}

/// Fn `hop.physics.slide_z`, `hop/physics.slg:102`.
pub fn slide_z(
    at: &crate::hop::geom::Vec3,
    v: Int,
    solids: &[crate::hop::model::Solid],
) -> R<Axis> {
    if v == 0 {
        return Ok(Axis {
            pos: Int::from(at.z),
            vel: 0,
        });
    }
    let mut tmp1 = at.to_owned();
    let tmp2 = rt::int::add(Int::from(at.z), v)?;
    rt::claim(crate::conform::sub(&tmp2)?, "field `z`")?;
    tmp1.z = rt::word::fit::<i64>(tmp2)?;
    let next: crate::hop::geom::Box_ = body(&tmp1)?;
    let hits: Vec<&crate::hop::model::Solid> = rt::list::those(
        solids,
        |s: &crate::hop::model::Solid| -> R<bool> {
            crate::hop::geom::overlaps(&next, &s.r#box)
        },
    )?;
    if rt::int::count(hits.len()) == 0 {
        return Ok(Axis {
            pos: rt::int::add(Int::from(at.z), v)?,
            vel: v,
        });
    }
    if v > 0 {
        return Ok(Axis {
            pos: rt::list::least_of(
                &hits,
                |it: &crate::hop::model::Solid| -> R<Int> {
                    Ok(Int::from(it.r#box.lo.z))
                },
            )? - Int::from(body_half()?.z),
            vel: 0,
        });
    }
    Ok(Axis {
        pos: rt::list::greatest_of(
            &hits,
            |it: &crate::hop::model::Solid| -> R<Int> { Ok(Int::from(it.r#box.hi.z)) },
        )? + Int::from(body_half()?.z),
        vel: 0,
    })
}

/// solids stop the body both ways; a mover's top only catches feet that were above it
///
/// Fn `hop.physics.fall`, `hop/physics.slg:111`.
pub fn fall(
    at: &crate::hop::geom::Vec3,
    v: Int,
    solids: &[crate::hop::model::Solid],
    tops: &[Placed],
) -> R<Fall> {
    let mut tmp1 = at.to_owned();
    let tmp2 = rt::int::add(Int::from(at.y), v)?;
    rt::claim(crate::conform::sub(&tmp2)?, "field `y`")?;
    tmp1.y = rt::word::fit::<i64>(tmp2)?;
    let next: crate::hop::geom::Box_ = body(&tmp1)?;
    let hits: Vec<&crate::hop::model::Solid> = rt::list::those(
        solids,
        |s: &crate::hop::model::Solid| -> R<bool> {
            crate::hop::geom::overlaps(&next, &s.r#box)
        },
    )?;
    if rt::int::count(hits.len()) > 0 && v > 0 {
        return Ok(Fall {
            y: rt::list::least_of(
                &hits,
                |it: &crate::hop::model::Solid| -> R<Int> {
                    Ok(Int::from(it.r#box.lo.y))
                },
            )? - Int::from(body_half()?.y),
            vel: 0,
            grounded: false,
            riding: Opt::None,
        });
    }
    if rt::int::count(hits.len()) > 0 {
        return Ok(Fall {
            y: rt::list::greatest_of(
                &hits,
                |it: &crate::hop::model::Solid| -> R<Int> {
                    Ok(Int::from(it.r#box.hi.y))
                },
            )?,
            vel: 0,
            grounded: true,
            riding: Opt::None,
        });
    }
    let catching: Vec<&Placed> = rt::list::those(
        tops,
        |p: &Placed| -> R<bool> {
            Ok(
                v < 0 && crate::hop::geom::over(&body(at)?, &p.r#box)?
                    && at.y >= p.r#box.hi.y
                    && rt::int::add(Int::from(at.y), v)? < Int::from(p.r#box.hi.y),
            )
        },
    )?;
    if rt::int::count(catching.len()) == 0 {
        return Ok(Fall {
            y: rt::int::add(Int::from(at.y), v)?,
            vel: v,
            grounded: false,
            riding: Opt::None,
        });
    }
    let top: Int = rt::list::greatest_of(
        &catching,
        |it: &Placed| -> R<Int> { Ok(Int::from(it.r#box.hi.y)) },
    )?;
    Ok(Fall {
        y: top,
        vel: 0,
        grounded: true,
        riding: Opt::Some(
            rt::list::least_of(
                &rt::list::those(
                    &catching,
                    |it: &Placed| -> R<bool> { Ok(Int::from(it.r#box.hi.y) == top) },
                )?,
                |it: &Placed| -> R<Int> { Ok(it.no) },
            )?,
        ),
    })
}

/// a crawler walks to the end of its beat and turns
///
/// Fn `hop.physics.patrol`, `hop/physics.slg:135`.
pub fn patrol(c: &crate::hop::model::Crawler) -> R<crate::hop::model::Crawler> {
    let x: Int = Int::from(c.at.x) + (Int::from(c.dir) * Int::from(c.speed));
    if x >= Int::from(c.hi) {
        let tmp3 = c.to_owned();
        let mut tmp1 = c.at.clone();
        let tmp2 = Int::from(c.hi);
        rt::claim(crate::conform::sub(&tmp2)?, "field `x`")?;
        tmp1.x = rt::word::fit::<i64>(tmp2)?;
        let mut tmp4 = tmp3;
        let tmp5 = tmp1;
        tmp4.at = tmp5;
        let tmp6 = -1;
        rt::claim(crate::conform::range_minus1_1(&tmp6)?, "field `dir`")?;
        tmp4.dir = rt::word::fit::<i64>(tmp6)?;
        return Ok(tmp4);
    }
    if x <= Int::from(c.lo) {
        let tmp9 = c.to_owned();
        let mut tmp7 = c.at.clone();
        let tmp8 = Int::from(c.lo);
        rt::claim(crate::conform::sub(&tmp8)?, "field `x`")?;
        tmp7.x = rt::word::fit::<i64>(tmp8)?;
        let mut tmp10 = tmp9;
        let tmp11 = tmp7;
        tmp10.at = tmp11;
        let tmp12 = 1;
        rt::claim(crate::conform::range_minus1_1(&tmp12)?, "field `dir`")?;
        tmp10.dir = rt::word::fit::<i64>(tmp12)?;
        return Ok(tmp10);
    }
    let tmp15 = c.to_owned();
    let mut tmp13 = c.at.clone();
    let tmp14 = x;
    rt::claim(crate::conform::sub(&tmp14)?, "field `x`")?;
    tmp13.x = rt::word::fit::<i64>(tmp14)?;
    let mut tmp16 = tmp15;
    let tmp17 = tmp13;
    tmp16.at = tmp17;
    Ok(tmp16)
}

/// from above and falling, on the upper half: a stomp; any other touch hurts
///
/// Fn `hop.physics.stomps`, `hop/physics.slg:149`.
pub fn stomps(feet: Int, vy: Int, c: &crate::hop::model::Crawler) -> R<bool> {
    Ok(vy < 0 && feet >= (Int::from(c.at.y) + STOMP_LINE))
}
