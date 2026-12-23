//! A generator per declared type a property, law or trace draws from: the engine's draws.

use crate::rt::{self, Int, R};
use crate::machine::Machine;
use crate::machine::Draw;
use crate::rt::float::Float;

/// A value of `Float[rad](-1.0..=1.0)`.
pub fn float_with_unit_range(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::units::FloatRad> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.float_with_unit_range)? {
            Some(v) => v,
            None => {
                crate::units::FloatRad(
                    rt::draw_float::between(
                        draw,
                        |seen| &seen.of.floats,
                        Float::new(-1.0),
                        Float::new(1.0),
                    ),
                )
            }
        };
        if crate::conform::float_with_unit_range_9(&v)? {
            draw.keep(|seen| {
                seen.of.float_with_unit_range.push(v);
                seen.of.floats.extend(v.0.finite());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Float[rad](-1.0..=1.0)` found in 400 tries"))
}

/// A value of `Push`.
pub fn push(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::units::FloatMKgPerS2> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.push)? {
            Some(v) => v,
            None => crate::draw::float_with_unit_range_9(m, draw)?,
        };
        if crate::conform::push(&v)? {
            draw.keep(|seen| {
                seen.of.push.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Push` found in 400 tries"))
}

/// A value of `Float[m/s](-10.0..=10.0)`.
pub fn float_with_unit_range_2(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::units::FloatMPerS> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.float_with_unit_range_2)? {
            Some(v) => v,
            None => {
                crate::units::FloatMPerS(
                    rt::draw_float::between(
                        draw,
                        |seen| &seen.of.floats,
                        Float::new(-10.0),
                        Float::new(10.0),
                    ),
                )
            }
        };
        if crate::conform::float_with_unit_range_10(&v)? {
            draw.keep(|seen| {
                seen.of.float_with_unit_range_2.push(v);
                seen.of.floats.extend(v.0.finite());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Float[m/s](-10.0..=10.0)` found in 400 tries"))
}

/// A value of `0..=50`.
pub fn range_0_50(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.range_0_50)? {
            Some(v) => v,
            None => draw.range(0, 50),
        };
        if crate::conform::range_0_50(&v)? {
            draw.keep(|seen| {
                seen.of.range_0_50.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `0..=50` found in 400 tries"))
}

/// A value of `0..=25`.
pub fn range_0_25(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.range_0_25)? {
            Some(v) => v,
            None => draw.range(0, 25),
        };
        if crate::conform::range_0_25(&v)? {
            draw.keep(|seen| {
                seen.of.range_0_25.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `0..=25` found in 400 tries"))
}

/// A value of `Float[m](2.0..=6.0)`.
pub fn float_with_unit_range_3(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::units::FloatM> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.float_with_unit_range_3)? {
            Some(v) => v,
            None => {
                crate::units::FloatM(
                    rt::draw_float::between(
                        draw,
                        |seen| &seen.of.floats,
                        Float::new(2.0),
                        Float::new(6.0),
                    ),
                )
            }
        };
        if crate::conform::float_with_unit_range_11(&v)? {
            draw.keep(|seen| {
                seen.of.float_with_unit_range_3.push(v);
                seen.of.floats.extend(v.0.finite());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Float[m](2.0..=6.0)` found in 400 tries"))
}

/// A value of `Lean`.
pub fn lean(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::units::FloatRad> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.lean)? {
            Some(v) => v,
            None => crate::draw::float_with_unit_range_10(m, draw)?,
        };
        if crate::conform::lean(&v)? {
            draw.keep(|seen| {
                seen.of.lean.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Lean` found in 400 tries"))
}

/// A value of `Speed`.
pub fn speed(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::units::FloatMPerS> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.speed)? {
            Some(v) => v,
            None => crate::draw::float_with_unit_range_11(m, draw)?,
        };
        if crate::conform::speed(&v)? {
            draw.keep(|seen| {
                seen.of.speed.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Speed` found in 400 tries"))
}

/// A value of `Climb`.
pub fn climb(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::units::FloatMPerS> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.climb)? {
            Some(v) => v,
            None => crate::draw::float_with_unit_range_12(m, draw)?,
        };
        if crate::conform::climb(&v)? {
            draw.keep(|seen| {
                seen.of.climb.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Climb` found in 400 tries"))
}

/// A value of `Float[m](-100.0..=20.0)`.
pub fn float_with_unit_range_4(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::units::FloatM> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.float_with_unit_range_4)? {
            Some(v) => v,
            None => {
                crate::units::FloatM(
                    rt::draw_float::between(
                        draw,
                        |seen| &seen.of.floats,
                        Float::new(-100.0),
                        Float::new(20.0),
                    ),
                )
            }
        };
        if crate::conform::float_with_unit_range_12(&v)? {
            draw.keep(|seen| {
                seen.of.float_with_unit_range_4.push(v);
                seen.of.floats.extend(v.0.finite());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Float[m](-100.0..=20.0)` found in 400 tries"))
}

/// A value of `Seed`.
pub fn seed(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.seed)? {
            Some(v) => v,
            None => crate::draw::range_1_2147483646(m, draw)?,
        };
        if crate::conform::seed(&v)? {
            draw.keep(|seen| {
                seen.of.seed.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Seed` found in 400 tries"))
}

/// A value of `Float[m](114.0..=118.0)`.
pub fn float_with_unit_range_5(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::units::FloatM> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.float_with_unit_range_5)? {
            Some(v) => v,
            None => {
                crate::units::FloatM(
                    rt::draw_float::between(
                        draw,
                        |seen| &seen.of.floats,
                        Float::new(114.0),
                        Float::new(118.0),
                    ),
                )
            }
        };
        if crate::conform::float_with_unit_range_13(&v)? {
            draw.keep(|seen| {
                seen.of.float_with_unit_range_5.push(v);
                seen.of.floats.extend(v.0.finite());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Float[m](114.0..=118.0)` found in 400 tries"))
}

/// A value of `Float[m](100.0..=300.0)`.
pub fn float_with_unit_range_6(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::units::FloatM> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.float_with_unit_range_6)? {
            Some(v) => v,
            None => {
                crate::units::FloatM(
                    rt::draw_float::between(
                        draw,
                        |seen| &seen.of.floats,
                        Float::new(100.0),
                        Float::new(300.0),
                    ),
                )
            }
        };
        if crate::conform::float_with_unit_range_14(&v)? {
            draw.keep(|seen| {
                seen.of.float_with_unit_range_6.push(v);
                seen.of.floats.extend(v.0.finite());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Float[m](100.0..=300.0)` found in 400 tries"))
}

/// A value of `Seen`.
pub fn seen(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::drone::laws::Seen> {
    let v = match draw.again(m, |of| &of.seen)? {
        Some(mut v) => {
            match draw.other_field(6) {
                Some(0) => v.x = crate::draw::float_with_unit_range_13(m, draw)?,
                Some(1) => v.z = crate::draw::float_with_unit_range_14(m, draw)?,
                Some(2) => v.lean = crate::draw::float_with_unit_range_15(m, draw)?,
                Some(3) => v.vx = crate::draw::float_with_unit_range_16(m, draw)?,
                Some(4) => v.vz = crate::draw::float_with_unit_range_16(m, draw)?,
                Some(5) => v.turn = crate::draw::float_with_unit_range_17(m, draw)?,
                _ => {}
            }
            v
        }
        None => {
            crate::drone::laws::Seen {
                x: crate::draw::float_with_unit_range_13(m, draw)?,
                z: crate::draw::float_with_unit_range_14(m, draw)?,
                lean: crate::draw::float_with_unit_range_15(m, draw)?,
                vx: crate::draw::float_with_unit_range_16(m, draw)?,
                vz: crate::draw::float_with_unit_range_16(m, draw)?,
                turn: crate::draw::float_with_unit_range_17(m, draw)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.seen.push(v.clone());
    });
    Ok(v)
}

/// A value of `Learned`.
pub fn learned(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::drone::laws::Learned> {
    let v = match draw.again(m, |of| &of.learned)? {
        Some(mut v) => {
            match draw.other_field(4) {
                Some(0) => v.front = crate::draw::push(m, draw)?,
                Some(1) => v.rear = crate::draw::push(m, draw)?,
                Some(2) => v.along = crate::draw::float_with_unit_range_18(m, draw)?,
                Some(3) => v.up = crate::draw::float_with_unit_range_18(m, draw)?,
                _ => {}
            }
            v
        }
        None => {
            crate::drone::laws::Learned {
                front: crate::draw::push(m, draw)?,
                rear: crate::draw::push(m, draw)?,
                along: crate::draw::float_with_unit_range_18(m, draw)?,
                up: crate::draw::float_with_unit_range_18(m, draw)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.learned.push(v.clone());
    });
    Ok(v)
}

/// A value of `Float[m/s](-8.0..=8.0)`.
pub fn float_with_unit_range_7(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::units::FloatMPerS> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.float_with_unit_range_7)? {
            Some(v) => v,
            None => {
                crate::units::FloatMPerS(
                    rt::draw_float::between(
                        draw,
                        |seen| &seen.of.floats,
                        Float::new(-8.0),
                        Float::new(8.0),
                    ),
                )
            }
        };
        if crate::conform::float_with_unit_range(&v)? {
            draw.keep(|seen| {
                seen.of.float_with_unit_range_7.push(v);
                seen.of.floats.extend(v.0.finite());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Float[m/s](-8.0..=8.0)` found in 400 tries"))
}

/// A value of `Float[m/s](-4.0..=4.0)`.
pub fn float_with_unit_range_8(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::units::FloatMPerS> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.float_with_unit_range_8)? {
            Some(v) => v,
            None => {
                crate::units::FloatMPerS(
                    rt::draw_float::between(
                        draw,
                        |seen| &seen.of.floats,
                        Float::new(-4.0),
                        Float::new(4.0),
                    ),
                )
            }
        };
        if crate::conform::float_with_unit_range_2(&v)? {
            draw.keep(|seen| {
                seen.of.float_with_unit_range_8.push(v);
                seen.of.floats.extend(v.0.finite());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Float[m/s](-4.0..=4.0)` found in 400 tries"))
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

/// A value of `1..=40`.
pub fn range_1_40(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.range_1_40)? {
            Some(v) => v,
            None => draw.range(1, 40),
        };
        if crate::conform::range_1_40(&v)? {
            draw.keep(|seen| {
                seen.of.range_1_40.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `1..=40` found in 400 tries"))
}

/// A value of `Float[m*kg/s^2](0.0..=5.0)`.
pub fn float_with_unit_range_9(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::units::FloatMKgPerS2> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.float_with_unit_range_9)? {
            Some(v) => v,
            None => {
                crate::units::FloatMKgPerS2(
                    rt::draw_float::between(
                        draw,
                        |seen| &seen.of.floats,
                        Float::new(0.0),
                        Float::new(5.0),
                    ),
                )
            }
        };
        if crate::conform::float_with_unit_range_15(&v)? {
            draw.keep(|seen| {
                seen.of.float_with_unit_range_9.push(v);
                seen.of.floats.extend(v.0.finite());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Float[m*kg/s^2](0.0..=5.0)` found in 400 tries"))
}

/// A value of `Float[rad](-0.35..=0.35)`.
pub fn float_with_unit_range_10(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::units::FloatRad> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.float_with_unit_range_10)? {
            Some(v) => v,
            None => {
                crate::units::FloatRad(
                    rt::draw_float::between(
                        draw,
                        |seen| &seen.of.floats,
                        Float::new(-0.35),
                        Float::new(0.35),
                    ),
                )
            }
        };
        if crate::conform::float_with_unit_range_16(&v)? {
            draw.keep(|seen| {
                seen.of.float_with_unit_range_10.push(v);
                seen.of.floats.extend(v.0.finite());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Float[rad](-0.35..=0.35)` found in 400 tries"))
}

/// A value of `Float[m/s](-6.0..=6.0)`.
pub fn float_with_unit_range_11(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::units::FloatMPerS> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.float_with_unit_range_11)? {
            Some(v) => v,
            None => {
                crate::units::FloatMPerS(
                    rt::draw_float::between(
                        draw,
                        |seen| &seen.of.floats,
                        Float::new(-6.0),
                        Float::new(6.0),
                    ),
                )
            }
        };
        if crate::conform::float_with_unit_range_17(&v)? {
            draw.keep(|seen| {
                seen.of.float_with_unit_range_11.push(v);
                seen.of.floats.extend(v.0.finite());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Float[m/s](-6.0..=6.0)` found in 400 tries"))
}

/// A value of `Float[m/s](-3.0..=3.0)`.
pub fn float_with_unit_range_12(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::units::FloatMPerS> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.float_with_unit_range_12)? {
            Some(v) => v,
            None => {
                crate::units::FloatMPerS(
                    rt::draw_float::between(
                        draw,
                        |seen| &seen.of.floats,
                        Float::new(-3.0),
                        Float::new(3.0),
                    ),
                )
            }
        };
        if crate::conform::float_with_unit_range_18(&v)? {
            draw.keep(|seen| {
                seen.of.float_with_unit_range_12.push(v);
                seen.of.floats.extend(v.0.finite());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Float[m/s](-3.0..=3.0)` found in 400 tries"))
}

/// A value of `1..=2147483646`.
pub fn range_1_2147483646(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.range_1_2147483646)? {
            Some(v) => v,
            None => draw.range(1, 2147483646),
        };
        if crate::conform::range_1_2147483646(&v)? {
            draw.keep(|seen| {
                seen.of.range_1_2147483646.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `1..=2147483646` found in 400 tries"))
}

/// A value of `Float[m](-50.0..=50.0)`.
pub fn float_with_unit_range_13(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::units::FloatM> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.float_with_unit_range_13)? {
            Some(v) => v,
            None => {
                crate::units::FloatM(
                    rt::draw_float::between(
                        draw,
                        |seen| &seen.of.floats,
                        Float::new(-50.0),
                        Float::new(50.0),
                    ),
                )
            }
        };
        if crate::conform::float_with_unit_range_3(&v)? {
            draw.keep(|seen| {
                seen.of.float_with_unit_range_13.push(v);
                seen.of.floats.extend(v.0.finite());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Float[m](-50.0..=50.0)` found in 400 tries"))
}

/// A value of `Float[m](0.0..=120.0)`.
pub fn float_with_unit_range_14(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::units::FloatM> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.float_with_unit_range_14)? {
            Some(v) => v,
            None => {
                crate::units::FloatM(
                    rt::draw_float::between(
                        draw,
                        |seen| &seen.of.floats,
                        Float::new(0.0),
                        Float::new(120.0),
                    ),
                )
            }
        };
        if crate::conform::float_with_unit_range_4(&v)? {
            draw.keep(|seen| {
                seen.of.float_with_unit_range_14.push(v);
                seen.of.floats.extend(v.0.finite());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Float[m](0.0..=120.0)` found in 400 tries"))
}

/// A value of `Float[rad](-3.0..=3.0)`.
pub fn float_with_unit_range_15(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::units::FloatRad> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.float_with_unit_range_15)? {
            Some(v) => v,
            None => {
                crate::units::FloatRad(
                    rt::draw_float::between(
                        draw,
                        |seen| &seen.of.floats,
                        Float::new(-3.0),
                        Float::new(3.0),
                    ),
                )
            }
        };
        if crate::conform::float_with_unit_range_5(&v)? {
            draw.keep(|seen| {
                seen.of.float_with_unit_range_15.push(v);
                seen.of.floats.extend(v.0.finite());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Float[rad](-3.0..=3.0)` found in 400 tries"))
}

/// A value of `Float[m/s](-20.0..=20.0)`.
pub fn float_with_unit_range_16(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::units::FloatMPerS> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.float_with_unit_range_16)? {
            Some(v) => v,
            None => {
                crate::units::FloatMPerS(
                    rt::draw_float::between(
                        draw,
                        |seen| &seen.of.floats,
                        Float::new(-20.0),
                        Float::new(20.0),
                    ),
                )
            }
        };
        if crate::conform::float_with_unit_range_6(&v)? {
            draw.keep(|seen| {
                seen.of.float_with_unit_range_16.push(v);
                seen.of.floats.extend(v.0.finite());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Float[m/s](-20.0..=20.0)` found in 400 tries"))
}

/// A value of `Float[rad/s](-10.0..=10.0)`.
pub fn float_with_unit_range_17(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::units::FloatRadPerS> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.float_with_unit_range_17)? {
            Some(v) => v,
            None => {
                crate::units::FloatRadPerS(
                    rt::draw_float::between(
                        draw,
                        |seen| &seen.of.floats,
                        Float::new(-10.0),
                        Float::new(10.0),
                    ),
                )
            }
        };
        if crate::conform::float_with_unit_range_7(&v)? {
            draw.keep(|seen| {
                seen.of.float_with_unit_range_17.push(v);
                seen.of.floats.extend(v.0.finite());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Float[rad/s](-10.0..=10.0)` found in 400 tries"))
}

/// A value of `Float[m/s^2](-5.0..=5.0)`.
pub fn float_with_unit_range_18(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::units::FloatMPerS2> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.float_with_unit_range_18)? {
            Some(v) => v,
            None => {
                crate::units::FloatMPerS2(
                    rt::draw_float::between(
                        draw,
                        |seen| &seen.of.floats,
                        Float::new(-5.0),
                        Float::new(5.0),
                    ),
                )
            }
        };
        if crate::conform::float_with_unit_range_8(&v)? {
            draw.keep(|seen| {
                seen.of.float_with_unit_range_18.push(v);
                seen.of.floats.extend(v.0.finite());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Float[m/s^2](-5.0..=5.0)` found in 400 tries"))
}
