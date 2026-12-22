//! Module `together.place`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Range};

/// a character that is not in the line has no place in it, and whoever asks has to wait for it
///
/// Fn `together.place.index`, `together/place.slg:11`.
pub fn index(
    line: &[crate::together::model::Cell],
    key: &crate::together::model::Key,
) -> R<Int> {
    Ok(
        match rt::handled(
            rt::list::position(
                line,
                |it: &crate::together::model::Cell| -> R<bool> { Ok(it.key == *key) },
            ),
        )? {
            Some(Opt::Some(x)) => x,
            _ => return Err(rt::fail("NotThere", vec![])),
        },
    )
}

/// what a character was typed after; the line begins one before its first character
///
/// Fn `together.place.left_of`, `together/place.slg:14`.
pub fn left_of(
    line: &[crate::together::model::Cell],
    c: &crate::together::model::Cell,
) -> R<Int> {
    Ok(
        match &c.after {
            Opt::Some(tmp1) => {
                let key = (*tmp1).clone();
                index(line, &key)?
            }
            Opt::None => -1,
        },
    )
}

/// what a character was typed before; the line ends one behind its last character
///
/// Fn `together.place.right_of`, `together/place.slg:20`.
pub fn right_of(
    line: &[crate::together::model::Cell],
    c: &crate::together::model::Cell,
) -> R<Int> {
    Ok(
        match &c.before {
            Opt::Some(tmp1) => {
                let key = (*tmp1).clone();
                index(line, &key)?
            }
            Opt::None => rt::int::count(line.len()),
        },
    )
}

/// the first of the characters it was typed between that it must not stand behind; the paper proves that this keeps apart what two people typed at one place, whichever way they typed it
///
/// Fn `together.place.place`, `together/place.slg:26`.
pub fn place(
    line: &[crate::together::model::Cell],
    c: &crate::together::model::Cell,
) -> R<Int> {
    let left: Int = left_of(line, c)?;
    let right: Int = right_of(line, c)?;
    let mut at: Int = rt::int::add(left, 1)?;
    let mut certain: bool = true;
    for i in (Range {
        lo: rt::int::add(left, 1)?,
        hi: right,
        inclusive: false,
    })
        .list()?
    {
        let other: crate::together::model::Cell = rt::list::at(line, i)?.to_owned();
        let its_left: Int = left_of(line, &other)?;
        let its_right: Int = right_of(line, &other)?;
        if its_left < left {
            return Ok(at);
        }
        if its_left == left {
            if (its_right == right) && (c.key.of.by < other.key.of.by) {
                return Ok(at);
            }
            certain = its_right >= right;
        }
        if certain {
            at = rt::int::add(i, 1)?;
        }
    }
    Ok(at)
}
