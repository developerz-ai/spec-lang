//! A generator per declared type a property, law or trace draws from: the engine's draws.

use crate::rt::{self, Int, Opt, R};
use crate::machine::Machine;
use crate::machine::Draw;
use std::collections::{BTreeMap, BTreeSet};

/// A value of `TaskNo`.
pub fn task_no(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.task_no)? {
            Some(v) => v,
            None => crate::draw::int_where2(m, draw)?,
        };
        if crate::conform::task_no(&v)? {
            draw.keep(|seen| {
                seen.of.task_no.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `TaskNo` found in 400 tries"))
}

/// A value of `Map[TaskNo, Task]`.
pub fn map_task_no_task(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<BTreeMap<Int, crate::todo::model::Task>> {
    for _ in 0..rt::draw::TRIES {
        let v = {
            let n = draw.open();
            let mut xs = BTreeMap::new();
            for _ in 0..n {
                let k = crate::draw::task_no(m, draw)?;
                let v = crate::draw::task(m, draw)?;
                xs.insert(k, v);
            }
            draw.close();
            xs
        };
        if crate::conform::map_task_no_task(&v)? {
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Map[TaskNo, Task]` found in 400 tries"))
}

/// A value of `Title`.
pub fn title(m: &mut Machine, draw: &mut Draw<'_>) -> R<String> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.title)? {
            Some(v) => v,
            None => crate::draw::text_where0(m, draw)?,
        };
        if crate::conform::title(&v)? {
            draw.keep(|seen| {
                seen.of.title.push(v.clone());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Title` found in 400 tries"))
}

/// A value of `Priority`.
pub fn priority(
    _m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::todo::model::Priority> {
    Ok(
        match draw.rng.below(3) {
            0 => crate::todo::model::Priority::Low,
            1 => crate::todo::model::Priority::Normal,
            _ => crate::todo::model::Priority::High,
        },
    )
}

/// A value of `Set[Tag]`.
pub fn set_tag(m: &mut Machine, draw: &mut Draw<'_>) -> R<BTreeSet<String>> {
    for _ in 0..rt::draw::TRIES {
        let v = {
            let n = draw.open();
            let mut xs = BTreeSet::new();
            for _ in 0..n {
                xs.insert(crate::draw::tag(m, draw)?);
            }
            draw.close();
            xs
        };
        if crate::conform::set_tag(&v)? {
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Set[Tag]` found in 400 tries"))
}

/// A value of `Bool`.
pub fn bool(_m: &mut Machine, draw: &mut Draw<'_>) -> R<bool> {
    Ok(draw.rng.chance(1, 2))
}

/// A value of `Option[Tag]`.
pub fn option_tag(m: &mut Machine, draw: &mut Draw<'_>) -> R<Opt<String>> {
    for _ in 0..rt::draw::TRIES {
        let v = {
            if draw.rng.chance(1, 3) {
                Opt::None
            } else {
                Opt::Some(crate::draw::tag(m, draw)?)
            }
        };
        if crate::conform::option_tag(&v)? {
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Option[Tag]` found in 400 tries"))
}

/// A value of `Int where self >= 1`.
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
    Err(rt::stop("E-GEN", "no value of `Int where self >= 1` found in 400 tries"))
}

/// A value of `Task`.
pub fn task(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::todo::model::Task> {
    let v = match draw.again(m, |of| &of.task)? {
        Some(mut v) => {
            match draw.other_field(5) {
                Some(0) => v.no = crate::draw::task_no(m, draw)?,
                Some(1) => v.title = crate::draw::title(m, draw)?,
                Some(2) => v.status = crate::draw::status(m, draw)?,
                Some(3) => v.priority = crate::draw::priority(m, draw)?,
                Some(4) => v.tags = crate::draw::set_tag(m, draw)?,
                _ => {}
            }
            v
        }
        None => {
            crate::todo::model::Task {
                no: crate::draw::task_no(m, draw)?,
                title: crate::draw::title(m, draw)?,
                status: crate::draw::status(m, draw)?,
                priority: crate::draw::priority(m, draw)?,
                tags: crate::draw::set_tag(m, draw)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.task.push(v.clone());
    });
    Ok(v)
}

/// A value of `Text where is_title(self)`.
pub fn text_where0(m: &mut Machine, draw: &mut Draw<'_>) -> R<String> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.text_where0)? {
            Some(v) => v,
            None => crate::draw::text(m, draw)?,
        };
        if crate::conform::text_where0(&v)? {
            draw.keep(|seen| {
                seen.of.text_where0.push(v.clone());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Text where is_title(self)` found in 400 tries"))
}

/// A value of `Tag`.
pub fn tag(m: &mut Machine, draw: &mut Draw<'_>) -> R<String> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.tag)? {
            Some(v) => v,
            None => crate::draw::text_where1(m, draw)?,
        };
        if crate::conform::tag(&v)? {
            draw.keep(|seen| {
                seen.of.tag.push(v.clone());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Tag` found in 400 tries"))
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

/// A value of `Status`.
pub fn status(_m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::todo::model::Status> {
    Ok(
        match draw.rng.below(2) {
            0 => crate::todo::model::Status::Open,
            _ => crate::todo::model::Status::Done,
        },
    )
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

/// A value of `Text where is_tag(self)`.
pub fn text_where1(m: &mut Machine, draw: &mut Draw<'_>) -> R<String> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.text_where1)? {
            Some(v) => v,
            None => crate::draw::text(m, draw)?,
        };
        if crate::conform::text_where1(&v)? {
            draw.keep(|seen| {
                seen.of.text_where1.push(v.clone());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Text where is_tag(self)` found in 400 tries"))
}
