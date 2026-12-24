//! A generator per declared type a property, law or trace draws from: the engine's draws.

use crate::rt::{self, Int, Opt, R};
use crate::machine::Machine;
use crate::machine::Draw;
use std::collections::{BTreeMap, BTreeSet};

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

/// A value of `Count`.
pub fn count(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.count)? {
            Some(v) => v,
            None => crate::draw::int_where5(m, draw)?,
        };
        if crate::conform::count(&v)? {
            draw.keep(|seen| {
                seen.of.count.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Count` found in 400 tries"))
}

/// A value of `List[Stroke]`.
pub fn list_stroke(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<Vec<crate::together::tests::page::Stroke>> {
    let v = {
        let n = draw.open();
        let mut xs = Vec::new();
        for _ in 0..n {
            xs.push(crate::draw::stroke(m, draw)?);
        }
        draw.close();
        xs
    };
    Ok(v)
}

/// A value of `Few`.
pub fn few(m: &mut Machine, draw: &mut Draw<'_>) -> R<String> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.few)? {
            Some(v) => v,
            None => crate::draw::text_where4(m, draw)?,
        };
        if crate::conform::few(&v)? {
            draw.keep(|seen| {
                seen.of.few.push(v.clone());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Few` found in 400 tries"))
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

/// A value of `Change`.
pub fn change(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::together::model::Change> {
    let v = match draw.again(m, |of| &of.change)? {
        Some(mut v) => {
            match draw.other_field(2) {
                Some(0) => v.name = crate::draw::name(m, draw)?,
                Some(1) => v.act = crate::draw::act(m, draw)?,
                _ => {}
            }
            v
        }
        None => {
            crate::together::model::Change {
                name: crate::draw::name(m, draw)?,
                act: crate::draw::act(m, draw)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.change.push(v.clone());
    });
    Ok(v)
}

/// A value of `Table`.
pub fn table(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::together::page::Table> {
    let v = match draw.again(m, |of| &of.table)? {
        Some(mut v) => {
            match draw.other_field(3) {
                Some(0) => v.left = crate::draw::pane(m, draw)?,
                Some(1) => v.right = crate::draw::pane(m, draw)?,
                Some(2) => v.apart = crate::draw::bool(m, draw)?,
                _ => {}
            }
            v
        }
        None => {
            crate::together::page::Table {
                left: crate::draw::pane(m, draw)?,
                right: crate::draw::pane(m, draw)?,
                apart: crate::draw::bool(m, draw)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.table.push(v.clone());
    });
    Ok(v)
}

/// A value of `Map[Seat, Desk]`.
pub fn map_seat_desk(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<BTreeMap<Int, crate::together::desk::Desk>> {
    for _ in 0..rt::draw::TRIES {
        let v = {
            let n = draw.open();
            let mut xs = BTreeMap::new();
            for _ in 0..n {
                let k = crate::draw::seat(m, draw)?;
                let v = crate::draw::desk(m, draw)?;
                xs.insert(k, v);
            }
            draw.close();
            xs
        };
        if crate::conform::map_seat_desk(&v)? {
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Map[Seat, Desk]` found in 400 tries"))
}

/// A value of `List[Change]`.
pub fn list_change(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<Vec<crate::together::model::Change>> {
    let v = {
        let n = draw.open();
        let mut xs = Vec::new();
        for _ in 0..n {
            xs.push(crate::draw::change(m, draw)?);
        }
        draw.close();
        xs
    };
    Ok(v)
}

/// A value of `Option[Desk]`.
pub fn option_desk(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<Opt<crate::together::desk::Desk>> {
    Ok(
        if draw.rng.chance(1, 3) {
            Opt::None
        } else {
            Opt::Some(crate::draw::desk(m, draw)?)
        },
    )
}

/// A value of `Seat`.
pub fn seat(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.seat)? {
            Some(v) => v,
            None => crate::draw::range_1_3(m, draw)?,
        };
        if crate::conform::seat(&v)? {
            draw.keep(|seen| {
                seen.of.seat.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Seat` found in 400 tries"))
}

/// A value of `Place`.
pub fn place(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.place)? {
            Some(v) => v,
            None => crate::draw::range_0_9(m, draw)?,
        };
        if crate::conform::place(&v)? {
            draw.keep(|seen| {
                seen.of.place.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Place` found in 400 tries"))
}

/// A value of `Cut`.
pub fn cut(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.cut)? {
            Some(v) => v,
            None => crate::draw::range_0_2(m, draw)?,
        };
        if crate::conform::cut(&v)? {
            draw.keep(|seen| {
                seen.of.cut.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Cut` found in 400 tries"))
}

/// A value of `Int where self >= 0`.
pub fn int_where5(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.int_where5)? {
            Some(v) => v,
            None => crate::draw::int(m, draw)?,
        };
        if crate::conform::int_where5(&v)? {
            draw.keep(|seen| {
                seen.of.int_where5.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Int where self >= 0` found in 400 tries"))
}

/// A value of `Stroke`.
pub fn stroke(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::together::tests::page::Stroke> {
    let v = match draw.again(m, |of| &of.stroke)? {
        Some(mut v) => {
            match draw.other_field(4) {
                Some(0) => v.side = rt::word::fit::<i64>(crate::draw::side(m, draw)?)?,
                Some(1) => v.at = rt::word::fit::<i64>(crate::draw::range_0_5(m, draw)?)?,
                Some(2) => v.add = crate::draw::few(m, draw)?,
                Some(3) => v.plug = crate::draw::bool(m, draw)?,
                _ => {}
            }
            v
        }
        None => {
            crate::together::tests::page::Stroke {
                side: rt::word::fit::<i64>(crate::draw::side(m, draw)?)?,
                at: rt::word::fit::<i64>(crate::draw::range_0_5(m, draw)?)?,
                add: crate::draw::few(m, draw)?,
                plug: crate::draw::bool(m, draw)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.stroke.push(v.clone());
    });
    Ok(v)
}

/// A value of `Text where self.size <= 2`.
pub fn text_where4(m: &mut Machine, draw: &mut Draw<'_>) -> R<String> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.text_where4)? {
            Some(v) => v,
            None => crate::draw::text(m, draw)?,
        };
        if crate::conform::text_where4(&v)? {
            draw.keep(|seen| {
                seen.of.text_where4.push(v.clone());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Text where self.size <= 2` found in 400 tries"))
}

/// A value of `Name`.
pub fn name(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::together::model::Name> {
    let v = match draw.again(m, |of| &of.name)? {
        Some(mut v) => {
            match draw.other_field(2) {
                Some(0) => v.by = crate::draw::site(m, draw)?,
                Some(1) => v.no = crate::draw::no(m, draw)?,
                _ => {}
            }
            v
        }
        None => {
            crate::together::model::Name {
                by: crate::draw::site(m, draw)?,
                no: crate::draw::no(m, draw)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.name.push(v.clone());
    });
    Ok(v)
}

/// A value of `Act`.
pub fn act(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::together::model::Act> {
    let v = match draw.again(m, |of| &of.act)? {
        Some(v) => v,
        None => {
            match draw.rng.below(3) {
                0 => {
                    crate::together::model::Act::Edit {
                        erased: crate::draw::list_key(m, draw)?,
                        typed: crate::draw::text(m, draw)?,
                        after: crate::draw::option_key(m, draw)?,
                        before: crate::draw::option_key(m, draw)?,
                    }
                }
                1 => {
                    crate::together::model::Act::Undo {
                        no: crate::draw::no(m, draw)?,
                    }
                }
                _ => {
                    crate::together::model::Act::Redo {
                        no: crate::draw::no(m, draw)?,
                    }
                }
            }
        }
    };
    draw.keep(|seen| {
        seen.of.act.push(v.clone());
    });
    Ok(v)
}

/// A value of `Pane`.
pub fn pane(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::together::page::Pane> {
    let v = match draw.again(m, |of| &of.pane)? {
        Some(mut v) => {
            match draw.other_field(3) {
                Some(0) => v.desk = crate::draw::desk(m, draw)?,
                Some(1) => v.caret = crate::draw::option_key(m, draw)?,
                Some(2) => v.coming = crate::draw::list_change(m, draw)?,
                _ => {}
            }
            v
        }
        None => {
            crate::together::page::Pane {
                desk: crate::draw::desk(m, draw)?,
                caret: crate::draw::option_key(m, draw)?,
                coming: crate::draw::list_change(m, draw)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.pane.push(v.clone());
    });
    Ok(v)
}

/// A value of `Bool`.
pub fn bool(_m: &mut Machine, draw: &mut Draw<'_>) -> R<bool> {
    Ok(draw.rng.chance(1, 2))
}

/// A value of `Desk`.
pub fn desk(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::together::desk::Desk> {
    let v = match draw.again(m, |of| &of.desk)? {
        Some(mut v) => {
            match draw.other_field(4) {
                Some(0) => v.site = crate::draw::site(m, draw)?,
                Some(1) => v.done = crate::draw::list_no(m, draw)?,
                Some(2) => v.undone = crate::draw::list_no(m, draw)?,
                Some(3) => v.text = crate::draw::shared(m, draw)?,
                _ => {}
            }
            v
        }
        None => {
            crate::together::desk::Desk {
                site: crate::draw::site(m, draw)?,
                done: crate::draw::list_no(m, draw)?,
                undone: crate::draw::list_no(m, draw)?,
                text: crate::draw::shared(m, draw)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.desk.push(v.clone());
    });
    Ok(v)
}

/// A value of `1..=3`.
pub fn range_1_3(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.range_1_3)? {
            Some(v) => v,
            None => draw.range(1, 3),
        };
        if crate::conform::range_1_3(&v)? {
            draw.keep(|seen| {
                seen.of.range_1_3.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `1..=3` found in 400 tries"))
}

/// A value of `0..=9`.
pub fn range_0_9(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.range_0_9)? {
            Some(v) => v,
            None => draw.range(0, 9),
        };
        if crate::conform::range_0_9(&v)? {
            draw.keep(|seen| {
                seen.of.range_0_9.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `0..=9` found in 400 tries"))
}

/// A value of `0..=2`.
pub fn range_0_2(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.range_0_2)? {
            Some(v) => v,
            None => draw.range(0, 2),
        };
        if crate::conform::range_0_2(&v)? {
            draw.keep(|seen| {
                seen.of.range_0_2.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `0..=2` found in 400 tries"))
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

/// A value of `Side`.
pub fn side(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.side)? {
            Some(v) => v,
            None => crate::draw::range_1_2(m, draw)?,
        };
        if crate::conform::side_2(&v)? {
            draw.keep(|seen| {
                seen.of.side.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Side` found in 400 tries"))
}

/// A value of `0..=5`.
pub fn range_0_5(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.range_0_5)? {
            Some(v) => v,
            None => draw.range(0, 5),
        };
        if crate::conform::range_0_5(&v)? {
            draw.keep(|seen| {
                seen.of.range_0_5.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `0..=5` found in 400 tries"))
}

/// A value of `Site`.
pub fn site(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.site)? {
            Some(v) => v,
            None => crate::draw::int_where0(m, draw)?,
        };
        if crate::conform::site(&v)? {
            draw.keep(|seen| {
                seen.of.site.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Site` found in 400 tries"))
}

/// A value of `No`.
pub fn no(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.no)? {
            Some(v) => v,
            None => crate::draw::int_where1(m, draw)?,
        };
        if crate::conform::no(&v)? {
            draw.keep(|seen| {
                seen.of.no.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `No` found in 400 tries"))
}

/// A value of `List[Key]`.
pub fn list_key(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<Vec<crate::together::model::Key>> {
    let v = {
        let n = draw.open();
        let mut xs = Vec::new();
        for _ in 0..n {
            xs.push(crate::draw::key(m, draw)?);
        }
        draw.close();
        xs
    };
    Ok(v)
}

/// A value of `Option[Key]`.
pub fn option_key(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<Opt<crate::together::model::Key>> {
    Ok(
        if draw.rng.chance(1, 3) {
            Opt::None
        } else {
            Opt::Some(crate::draw::key(m, draw)?)
        },
    )
}

/// A value of `List[No]`.
pub fn list_no(m: &mut Machine, draw: &mut Draw<'_>) -> R<Vec<Int>> {
    for _ in 0..rt::draw::TRIES {
        let v = {
            let n = draw.open();
            let mut xs = Vec::new();
            for _ in 0..n {
                xs.push(crate::draw::no(m, draw)?);
            }
            draw.close();
            xs
        };
        if crate::conform::list_no(&v)? {
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `List[No]` found in 400 tries"))
}

/// A value of `Shared`.
pub fn shared(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::together::shared::Shared> {
    let v = match draw.again(m, |of| &of.shared)? {
        Some(mut v) => {
            match draw.other_field(4) {
                Some(0) => v.line = crate::draw::list_cell(m, draw)?,
                Some(1) => v.taken_back = crate::draw::set_name(m, draw)?,
                Some(2) => v.heard = crate::draw::map_site_no(m, draw)?,
                Some(3) => v.waiting = crate::draw::set_change(m, draw)?,
                _ => {}
            }
            v
        }
        None => {
            crate::together::shared::Shared {
                line: crate::draw::list_cell(m, draw)?,
                taken_back: crate::draw::set_name(m, draw)?,
                heard: crate::draw::map_site_no(m, draw)?,
                waiting: crate::draw::set_change(m, draw)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.shared.push(v.clone());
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

/// A value of `Int where self >= 1`.
pub fn int_where0(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.int_where0)? {
            Some(v) => v,
            None => crate::draw::int(m, draw)?,
        };
        if crate::conform::int_where0(&v)? {
            draw.keep(|seen| {
                seen.of.int_where0.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Int where self >= 1` found in 400 tries"))
}

/// A value of `Int where self >= 1`.
pub fn int_where1(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.int_where1)? {
            Some(v) => v,
            None => crate::draw::int(m, draw)?,
        };
        if crate::conform::int_where1(&v)? {
            draw.keep(|seen| {
                seen.of.int_where1.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Int where self >= 1` found in 400 tries"))
}

/// A value of `Key`.
pub fn key(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::together::model::Key> {
    let v = match draw.again(m, |of| &of.key)? {
        Some(mut v) => {
            match draw.other_field(2) {
                Some(0) => v.of = crate::draw::name(m, draw)?,
                Some(1) => v.nth = crate::draw::int_where2(m, draw)?,
                _ => {}
            }
            v
        }
        None => {
            crate::together::model::Key {
                of: crate::draw::name(m, draw)?,
                nth: crate::draw::int_where2(m, draw)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.key.push(v.clone());
    });
    Ok(v)
}

/// A value of `List[Cell]`.
pub fn list_cell(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<Vec<crate::together::model::Cell>> {
    let v = {
        let n = draw.open();
        let mut xs = Vec::new();
        for _ in 0..n {
            xs.push(crate::draw::cell(m, draw)?);
        }
        draw.close();
        xs
    };
    Ok(v)
}

/// A value of `Set[Name]`.
pub fn set_name(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<BTreeSet<crate::together::model::Name>> {
    let v = {
        let n = draw.open();
        let mut xs = BTreeSet::new();
        for _ in 0..n {
            xs.insert(crate::draw::name(m, draw)?);
        }
        draw.close();
        xs
    };
    Ok(v)
}

/// A value of `Map[Site, No]`.
pub fn map_site_no(m: &mut Machine, draw: &mut Draw<'_>) -> R<BTreeMap<Int, Int>> {
    for _ in 0..rt::draw::TRIES {
        let v = {
            let n = draw.open();
            let mut xs = BTreeMap::new();
            for _ in 0..n {
                let k = crate::draw::site(m, draw)?;
                let v = crate::draw::no(m, draw)?;
                xs.insert(k, v);
            }
            draw.close();
            xs
        };
        if crate::conform::map_site_no(&v)? {
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Map[Site, No]` found in 400 tries"))
}

/// A value of `Set[Change]`.
pub fn set_change(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<BTreeSet<crate::together::model::Change>> {
    let v = {
        let n = draw.open();
        let mut xs = BTreeSet::new();
        for _ in 0..n {
            xs.insert(crate::draw::change(m, draw)?);
        }
        draw.close();
        xs
    };
    Ok(v)
}

/// A value of `Int where self >= 0`.
pub fn int_where2(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.int_where2)? {
            Some(v) => v,
            None => crate::draw::int(m, draw)?,
        };
        if crate::conform::int_where2(&v)? {
            draw.keep(|seen| {
                seen.of.int_where2.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Int where self >= 0` found in 400 tries"))
}

/// A value of `Cell`.
pub fn cell(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::together::model::Cell> {
    let v = match draw.again(m, |of| &of.cell)? {
        Some(mut v) => {
            match draw.other_field(5) {
                Some(0) => v.key = crate::draw::key(m, draw)?,
                Some(1) => v.char = crate::draw::text_where3(m, draw)?,
                Some(2) => v.after = crate::draw::option_key(m, draw)?,
                Some(3) => v.before = crate::draw::option_key(m, draw)?,
                Some(4) => v.erased_by = crate::draw::set_name(m, draw)?,
                _ => {}
            }
            v
        }
        None => {
            crate::together::model::Cell {
                key: crate::draw::key(m, draw)?,
                char: crate::draw::text_where3(m, draw)?,
                after: crate::draw::option_key(m, draw)?,
                before: crate::draw::option_key(m, draw)?,
                erased_by: crate::draw::set_name(m, draw)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.cell.push(v.clone());
    });
    Ok(v)
}

/// A value of `Text where self.size == 1`.
pub fn text_where3(m: &mut Machine, draw: &mut Draw<'_>) -> R<String> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.text_where3)? {
            Some(v) => v,
            None => crate::draw::text(m, draw)?,
        };
        if crate::conform::text_where3(&v)? {
            draw.keep(|seen| {
                seen.of.text_where3.push(v.clone());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Text where self.size == 1` found in 400 tries"))
}
