//! A generator per declared type a property, law or trace draws from: the engine's draws.

use crate::rt::{self, Int, Opt, R};
use crate::machine::Machine;
use crate::machine::Draw;
use std::collections::{BTreeMap, BTreeSet};

/// A value of `Box`.
pub fn r#box(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::hop::geom::Box_> {
    let v = match draw.again(m, |of| &of.r#box)? {
        Some(mut v) => {
            match draw.other_field(2) {
                Some(0) => v.lo = crate::draw::vec3(m, draw)?,
                Some(1) => v.hi = crate::draw::vec3(m, draw)?,
                _ => {}
            }
            v
        }
        None => {
            crate::hop::geom::Box_ {
                lo: crate::draw::vec3(m, draw)?,
                hi: crate::draw::vec3(m, draw)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.r#box.push(v.clone());
    });
    Ok(v)
}

/// A value of `Level`.
pub fn level(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::hop::model::Level> {
    let v = match draw.again(m, |of| &of.level)? {
        Some(mut v) => {
            match draw.other_field(7) {
                Some(0) => v.name = crate::draw::text(m, draw)?,
                Some(1) => v.start = crate::draw::vec3(m, draw)?,
                Some(2) => v.solids = crate::draw::list_solid(m, draw)?,
                Some(3) => v.movers = crate::draw::list_mover(m, draw)?,
                Some(4) => v.gems = crate::draw::list_gem(m, draw)?,
                Some(5) => v.crawlers = crate::draw::list_crawler(m, draw)?,
                Some(6) => v.goal = crate::draw::vec3(m, draw)?,
                _ => {}
            }
            v
        }
        None => {
            crate::hop::model::Level {
                name: crate::draw::text(m, draw)?,
                start: crate::draw::vec3(m, draw)?,
                solids: crate::draw::list_solid(m, draw)?,
                movers: crate::draw::list_mover(m, draw)?,
                gems: crate::draw::list_gem(m, draw)?,
                crawlers: crate::draw::list_crawler(m, draw)?,
                goal: crate::draw::vec3(m, draw)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.level.push(v.clone());
    });
    Ok(v)
}

/// A value of `Int`.
pub fn int(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    let v = match draw.again(m, |of| &of.int)? {
        Some(v) => v,
        None => draw.int(),
    };
    draw.keep(|seen| {
        seen.of.int.push(v);
        seen.ints.push(v);
    });
    Ok(v)
}

/// A value of `Player`.
pub fn player(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::hop::model::Player> {
    let v = match draw.again(m, |of| &of.player)? {
        Some(mut v) => {
            match draw.other_field(7) {
                Some(0) => v.at = crate::draw::vec3(m, draw)?,
                Some(1) => v.vel = crate::draw::vec3(m, draw)?,
                Some(2) => v.grounded = crate::draw::bool(m, draw)?,
                Some(3) => {
                    v.coyote = rt::word::fit::<i64>(crate::draw::range_0_6(m, draw)?)?;
                }
                Some(4) => v.jump_held = crate::draw::bool(m, draw)?,
                Some(5) => v.riding = crate::draw::option_int(m, draw)?,
                Some(6) => {
                    v.yaw = rt::word::fit::<i64>(crate::draw::range_0_359(m, draw)?)?;
                }
                _ => {}
            }
            v
        }
        None => {
            crate::hop::model::Player {
                at: crate::draw::vec3(m, draw)?,
                vel: crate::draw::vec3(m, draw)?,
                grounded: crate::draw::bool(m, draw)?,
                coyote: rt::word::fit::<i64>(crate::draw::range_0_6(m, draw)?)?,
                jump_held: crate::draw::bool(m, draw)?,
                riding: crate::draw::option_int(m, draw)?,
                yaw: rt::word::fit::<i64>(crate::draw::range_0_359(m, draw)?)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.player.push(v.clone());
    });
    Ok(v)
}

/// A value of `Set[Int]`.
pub fn set_int(m: &mut Machine, draw: &mut Draw<'_>) -> R<BTreeSet<Int>> {
    let v = {
        let n = draw.open();
        let mut xs = BTreeSet::new();
        for _ in 0..n {
            xs.insert(crate::draw::int(m, draw)?);
        }
        draw.close();
        xs
    };
    Ok(v)
}

/// A value of `Map[Int, Crawler]`.
pub fn map_int_crawler(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<BTreeMap<Int, crate::hop::model::Crawler>> {
    let v = {
        let n = draw.open();
        let mut xs = BTreeMap::new();
        for _ in 0..n {
            let k = crate::draw::int(m, draw)?;
            let v = crate::draw::crawler(m, draw)?;
            xs.insert(k, v);
        }
        draw.close();
        xs
    };
    Ok(v)
}

/// A value of `0..=3`.
pub fn range_0_3(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.range_0_3)? {
            Some(v) => v,
            None => draw.range(0, 3),
        };
        if crate::conform::range_0_3(&v)? {
            draw.keep(|seen| {
                seen.of.range_0_3.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `0..=3` found in 400 tries"))
}

/// A value of `Mode`.
pub fn mode(_m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::hop::model::Mode> {
    Ok(
        match draw.rng.below(3) {
            0 => crate::hop::model::Mode::Playing,
            1 => crate::hop::model::Mode::Won,
            _ => crate::hop::model::Mode::Lost,
        },
    )
}

/// A value of `LevelNo`.
pub fn level_no(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.level_no)? {
            Some(v) => v,
            None => crate::draw::range_1_2(m, draw)?,
        };
        if crate::conform::level_no(&v)? {
            draw.keep(|seen| {
                seen.of.level_no.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `LevelNo` found in 400 tries"))
}

/// A value of `Text`.
pub fn text(m: &mut Machine, draw: &mut Draw<'_>) -> R<String> {
    let v = match draw.again(m, |of| &of.text)? {
        Some(v) => v,
        None => draw.text(),
    };
    draw.keep(|seen| {
        seen.of.text.push(v.clone());
        seen.texts.push(v.clone());
    });
    Ok(v)
}

/// A value of `Pad`.
pub fn pad(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::hop::model::Pad> {
    let v = match draw.again(m, |of| &of.pad)? {
        Some(mut v) => {
            match draw.other_field(5) {
                Some(0) => v.left = crate::draw::bool(m, draw)?,
                Some(1) => v.right = crate::draw::bool(m, draw)?,
                Some(2) => v.forward = crate::draw::bool(m, draw)?,
                Some(3) => v.back = crate::draw::bool(m, draw)?,
                Some(4) => v.jump = crate::draw::bool(m, draw)?,
                _ => {}
            }
            v
        }
        None => {
            crate::hop::model::Pad {
                left: crate::draw::bool(m, draw)?,
                right: crate::draw::bool(m, draw)?,
                forward: crate::draw::bool(m, draw)?,
                back: crate::draw::bool(m, draw)?,
                jump: crate::draw::bool(m, draw)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.pad.push(v.clone());
    });
    Ok(v)
}

/// A value of `Vec3`.
pub fn vec3(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::hop::geom::Vec3> {
    let v = match draw.again(m, |of| &of.vec3)? {
        Some(mut v) => {
            match draw.other_field(3) {
                Some(0) => v.x = rt::word::fit::<i64>(crate::draw::sub(m, draw)?)?,
                Some(1) => v.y = rt::word::fit::<i64>(crate::draw::sub(m, draw)?)?,
                Some(2) => v.z = rt::word::fit::<i64>(crate::draw::sub(m, draw)?)?,
                _ => {}
            }
            v
        }
        None => {
            crate::hop::geom::Vec3 {
                x: rt::word::fit::<i64>(crate::draw::sub(m, draw)?)?,
                y: rt::word::fit::<i64>(crate::draw::sub(m, draw)?)?,
                z: rt::word::fit::<i64>(crate::draw::sub(m, draw)?)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.vec3.push(v.clone());
    });
    Ok(v)
}

/// A value of `List[Solid]`.
pub fn list_solid(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<Vec<crate::hop::model::Solid>> {
    let v = {
        let n = draw.open();
        let mut xs = Vec::new();
        for _ in 0..n {
            xs.push(crate::draw::solid(m, draw)?);
        }
        draw.close();
        xs
    };
    Ok(v)
}

/// A value of `List[Mover]`.
pub fn list_mover(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<Vec<crate::hop::model::Mover>> {
    let v = {
        let n = draw.open();
        let mut xs = Vec::new();
        for _ in 0..n {
            xs.push(crate::draw::mover(m, draw)?);
        }
        draw.close();
        xs
    };
    Ok(v)
}

/// A value of `List[Gem]`.
pub fn list_gem(m: &mut Machine, draw: &mut Draw<'_>) -> R<Vec<crate::hop::model::Gem>> {
    let v = {
        let n = draw.open();
        let mut xs = Vec::new();
        for _ in 0..n {
            xs.push(crate::draw::gem(m, draw)?);
        }
        draw.close();
        xs
    };
    Ok(v)
}

/// A value of `List[Crawler]`.
pub fn list_crawler(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<Vec<crate::hop::model::Crawler>> {
    let v = {
        let n = draw.open();
        let mut xs = Vec::new();
        for _ in 0..n {
            xs.push(crate::draw::crawler(m, draw)?);
        }
        draw.close();
        xs
    };
    Ok(v)
}

/// A value of `Bool`.
pub fn bool(_m: &mut Machine, draw: &mut Draw<'_>) -> R<bool> {
    Ok(draw.rng.chance(1, 2))
}

/// A value of `0..=6`.
pub fn range_0_6(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.range_0_6)? {
            Some(v) => v,
            None => draw.range(0, 6),
        };
        if crate::conform::range_0_6(&v)? {
            draw.keep(|seen| {
                seen.of.range_0_6.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `0..=6` found in 400 tries"))
}

/// A value of `Option[Int]`.
pub fn option_int(m: &mut Machine, draw: &mut Draw<'_>) -> R<Opt<Int>> {
    Ok(
        if draw.rng.chance(1, 3) {
            Opt::None
        } else {
            Opt::Some(crate::draw::int(m, draw)?)
        },
    )
}

/// A value of `0..=359`.
pub fn range_0_359(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.range_0_359)? {
            Some(v) => v,
            None => draw.range(0, 359),
        };
        if crate::conform::range_0_359(&v)? {
            draw.keep(|seen| {
                seen.of.range_0_359.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `0..=359` found in 400 tries"))
}

/// A value of `Crawler`.
pub fn crawler(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::hop::model::Crawler> {
    let v = match draw.again(m, |of| &of.crawler)? {
        Some(mut v) => {
            match draw.other_field(6) {
                Some(0) => v.no = crate::draw::int(m, draw)?,
                Some(1) => v.at = crate::draw::vec3(m, draw)?,
                Some(2) => v.lo = rt::word::fit::<i64>(crate::draw::sub(m, draw)?)?,
                Some(3) => v.hi = rt::word::fit::<i64>(crate::draw::sub(m, draw)?)?,
                Some(4) => {
                    v.dir = rt::word::fit::<i64>(crate::draw::range_minus1_1(m, draw)?)?;
                }
                Some(5) => {
                    v.speed = rt::word::fit::<i64>(crate::draw::range_1_8(m, draw)?)?;
                }
                _ => {}
            }
            v
        }
        None => {
            crate::hop::model::Crawler {
                no: crate::draw::int(m, draw)?,
                at: crate::draw::vec3(m, draw)?,
                lo: rt::word::fit::<i64>(crate::draw::sub(m, draw)?)?,
                hi: rt::word::fit::<i64>(crate::draw::sub(m, draw)?)?,
                dir: rt::word::fit::<i64>(crate::draw::range_minus1_1(m, draw)?)?,
                speed: rt::word::fit::<i64>(crate::draw::range_1_8(m, draw)?)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.crawler.push(v.clone());
    });
    Ok(v)
}

/// A value of `1..=2`.
pub fn range_1_2(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.range_1_2)? {
            Some(v) => v,
            None => draw.range(1, 2),
        };
        if crate::conform::range_1_2(&v)? {
            draw.keep(|seen| {
                seen.of.range_1_2.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `1..=2` found in 400 tries"))
}

/// A value of `Sub`.
pub fn sub(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.sub)? {
            Some(v) => v,
            None => crate::draw::range_minus1048576_1048576(m, draw)?,
        };
        if crate::conform::sub(&v)? {
            draw.keep(|seen| {
                seen.of.sub.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Sub` found in 400 tries"))
}

/// A value of `Solid`.
pub fn solid(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::hop::model::Solid> {
    let v = match draw.again(m, |of| &of.solid)? {
        Some(mut v) => {
            match draw.other_field(2) {
                Some(0) => v.r#box = crate::draw::r#box(m, draw)?,
                Some(1) => v.color = crate::draw::rgb(m, draw)?,
                _ => {}
            }
            v
        }
        None => {
            crate::hop::model::Solid {
                r#box: crate::draw::r#box(m, draw)?,
                color: crate::draw::rgb(m, draw)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.solid.push(v.clone());
    });
    Ok(v)
}

/// A value of `Mover`.
pub fn mover(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::hop::model::Mover> {
    let v = match draw.again(m, |of| &of.mover)? {
        Some(mut v) => {
            match draw.other_field(5) {
                Some(0) => v.no = crate::draw::int(m, draw)?,
                Some(1) => v.home = crate::draw::r#box(m, draw)?,
                Some(2) => v.step = crate::draw::vec3(m, draw)?,
                Some(3) => {
                    v.span = rt::word::fit::<i64>(crate::draw::range_1_1024(m, draw)?)?;
                }
                Some(4) => v.color = crate::draw::rgb(m, draw)?,
                _ => {}
            }
            v
        }
        None => {
            crate::hop::model::Mover {
                no: crate::draw::int(m, draw)?,
                home: crate::draw::r#box(m, draw)?,
                step: crate::draw::vec3(m, draw)?,
                span: rt::word::fit::<i64>(crate::draw::range_1_1024(m, draw)?)?,
                color: crate::draw::rgb(m, draw)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.mover.push(v.clone());
    });
    Ok(v)
}

/// A value of `Gem`.
pub fn gem(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::hop::model::Gem> {
    let v = match draw.again(m, |of| &of.gem)? {
        Some(mut v) => {
            match draw.other_field(2) {
                Some(0) => v.no = crate::draw::int(m, draw)?,
                Some(1) => v.at = crate::draw::vec3(m, draw)?,
                _ => {}
            }
            v
        }
        None => {
            crate::hop::model::Gem {
                no: crate::draw::int(m, draw)?,
                at: crate::draw::vec3(m, draw)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.gem.push(v.clone());
    });
    Ok(v)
}

/// A value of `-1..=1`.
pub fn range_minus1_1(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.range_minus1_1)? {
            Some(v) => v,
            None => draw.range(-1, 1),
        };
        if crate::conform::range_minus1_1(&v)? {
            draw.keep(|seen| {
                seen.of.range_minus1_1.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `-1..=1` found in 400 tries"))
}

/// A value of `1..=8`.
pub fn range_1_8(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.range_1_8)? {
            Some(v) => v,
            None => draw.range(1, 8),
        };
        if crate::conform::range_1_8(&v)? {
            draw.keep(|seen| {
                seen.of.range_1_8.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `1..=8` found in 400 tries"))
}

/// A value of `-1048576..=1048576`.
pub fn range_minus1048576_1048576(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.range_minus1048576_1048576)? {
            Some(v) => v,
            None => draw.range(-1048576, 1048576),
        };
        if crate::conform::range_minus1048576_1048576(&v)? {
            draw.keep(|seen| {
                seen.of.range_minus1048576_1048576.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `-1048576..=1048576` found in 400 tries"))
}

/// A value of `Rgb`.
pub fn rgb(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::hop::model::Rgb> {
    let v = match draw.again(m, |of| &of.rgb)? {
        Some(mut v) => {
            match draw.other_field(3) {
                Some(0) => {
                    v.r = rt::word::fit::<i64>(crate::draw::range_0_255(m, draw)?)?;
                }
                Some(1) => {
                    v.g = rt::word::fit::<i64>(crate::draw::range_0_255(m, draw)?)?;
                }
                Some(2) => {
                    v.b = rt::word::fit::<i64>(crate::draw::range_0_255(m, draw)?)?;
                }
                _ => {}
            }
            v
        }
        None => {
            crate::hop::model::Rgb {
                r: rt::word::fit::<i64>(crate::draw::range_0_255(m, draw)?)?,
                g: rt::word::fit::<i64>(crate::draw::range_0_255(m, draw)?)?,
                b: rt::word::fit::<i64>(crate::draw::range_0_255(m, draw)?)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.rgb.push(v.clone());
    });
    Ok(v)
}

/// A value of `1..=1024`.
pub fn range_1_1024(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.range_1_1024)? {
            Some(v) => v,
            None => draw.range(1, 1024),
        };
        if crate::conform::range_1_1024(&v)? {
            draw.keep(|seen| {
                seen.of.range_1_1024.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `1..=1024` found in 400 tries"))
}

/// A value of `0..=255`.
pub fn range_0_255(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.range_0_255)? {
            Some(v) => v,
            None => draw.range(0, 255),
        };
        if crate::conform::range_0_255(&v)? {
            draw.keep(|seen| {
                seen.of.range_0_255.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `0..=255` found in 400 tries"))
}
