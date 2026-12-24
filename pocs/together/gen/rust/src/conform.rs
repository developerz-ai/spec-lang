//! Whether a value is of a declared type: ranges and `where` claims, field by field.

use crate::rt::{self, Int, R};
use std::collections::BTreeMap;

/// Whether a value is of `Site`.
pub fn site(v: &Int) -> R<bool> {
    int_where0(v)
}

/// Whether a value is of `List[No]`.
pub fn list_no(v: &[Int]) -> R<bool> {
    for x in v {
        if !no(x)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Whether a value is of `No`.
pub fn no(v: &Int) -> R<bool> {
    int_where1(v)
}

/// Whether a value is of `Count`.
pub fn count(v: &Int) -> R<bool> {
    int_where5(v)
}

/// Whether a value is of `Seat`.
pub fn seat(v: &Int) -> R<bool> {
    range_1_3(v)
}

/// Whether a value is of `Int where self >= 0`.
pub fn int_where2(v: &Int) -> R<bool> {
    rt::holds(crate::together::model::claim2(*v))
}

/// Whether a value is of `Text where self.size == 1`.
pub fn text_where3(v: &str) -> R<bool> {
    rt::holds(crate::together::model::claim3(v))
}

/// Whether a value is of `Side`.
pub fn side(v: &Int) -> R<bool> {
    range_1_2(v)
}

/// Whether a value is of `Place`.
pub fn place(v: &Int) -> R<bool> {
    range_0_9(v)
}

/// Whether a value is of `Cut`.
pub fn cut(v: &Int) -> R<bool> {
    range_0_2(v)
}

/// Whether a value is of `Few`.
pub fn few(v: &str) -> R<bool> {
    text_where4(v)
}

/// Whether a value is of `Map[Site, No]`.
pub fn map_site_no(v: &BTreeMap<Int, Int>) -> R<bool> {
    for x in v.keys() {
        if !site(x)? {
            return Ok(false);
        }
    }
    for x in v.values() {
        if !no(x)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Whether a value is of `Map[Site, Person]`.
pub fn map_site_person(v: &BTreeMap<Int, crate::together::story::Person>) -> R<bool> {
    for x in v.keys() {
        if !site(x)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Whether a value is of `Side`.
pub fn side_2(v: &Int) -> R<bool> {
    range_1_2(v)
}

/// Whether a value is of `0..=5`.
pub fn range_0_5(v: &Int) -> R<bool> {
    Ok((0..=5).contains(v))
}

/// Whether a value is of `0..=3`.
pub fn range_0_3(v: &Int) -> R<bool> {
    Ok((0..=3).contains(v))
}

/// Whether a value is of `Map[Seat, Desk]`.
pub fn map_seat_desk(v: &BTreeMap<Int, crate::together::desk::Desk>) -> R<bool> {
    for x in v.keys() {
        if !seat(x)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Whether a value is of `Int where self >= 0`.
pub fn int_where5(v: &Int) -> R<bool> {
    rt::holds(crate::together::shared::count_holds(*v))
}

/// Whether a value is of `Text where self.size <= 2`.
pub fn text_where4(v: &str) -> R<bool> {
    rt::holds(crate::together::room::few_holds(v))
}

/// Whether a value is of `1..=3`.
pub fn range_1_3(v: &Int) -> R<bool> {
    Ok((1..=3).contains(v))
}

/// Whether a value is of `0..=9`.
pub fn range_0_9(v: &Int) -> R<bool> {
    Ok((0..=9).contains(v))
}

/// Whether a value is of `0..=2`.
pub fn range_0_2(v: &Int) -> R<bool> {
    Ok((0..=2).contains(v))
}

/// Whether a value is of `1..=2`.
pub fn range_1_2(v: &Int) -> R<bool> {
    Ok((1..=2).contains(v))
}

/// Whether a value is of `Int where self >= 1`.
pub fn int_where0(v: &Int) -> R<bool> {
    rt::holds(crate::together::model::site_holds(*v))
}

/// Whether a value is of `Int where self >= 1`.
pub fn int_where1(v: &Int) -> R<bool> {
    rt::holds(crate::together::model::no_holds(*v))
}
