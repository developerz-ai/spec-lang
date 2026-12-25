//! Whether a value is of a declared type: ranges and `where` claims, field by field.

use crate::rt::{self, Int, Opt, R};
use std::collections::BTreeMap;
use crate::rt::id::Id;

/// Whether a value is of `Option[Secret]`.
pub fn option_secret(v: &Opt<String>) -> R<bool> {
    if let Opt::Some(x) = v && !secret(x)? {
        return Ok(false);
    }
    Ok(true)
}

/// Whether a value is of `Status`.
pub fn status(v: &Int) -> R<bool> {
    range_100_599(v)
}

/// Whether a value is of `Secret`.
pub fn secret(v: &str) -> R<bool> {
    text_where2(v)
}

/// Whether a value is of `Sku`.
pub fn sku(v: &str) -> R<bool> {
    text_of_1_to_20(v)
}

/// Whether a value is of `Text[1..=80]`.
pub fn text_of_1_to_80(v: &str) -> R<bool> {
    Ok((1..=80).contains(&v.chars().count()))
}

/// Whether a value is of `Money[EUR] where self > 0EUR`.
pub fn decimal_2_with_unit_where0(v: &crate::units::Eur) -> R<bool> {
    rt::holds(crate::shop::claim0(*v))
}

/// Whether a value is of `Int where self >= 0`.
pub fn int_where1(v: &Int) -> R<bool> {
    rt::holds(crate::shop::claim1(*v))
}

/// Whether a value is of `1..=99`.
pub fn range_1_99(v: &Int) -> R<bool> {
    Ok((1..=99).contains(v))
}

/// Whether a value is of `Option[Text[1..=200]]`.
pub fn option_text_of_1_to_200(v: &Opt<String>) -> R<bool> {
    if let Opt::Some(x) = v && !text_of_1_to_200(x)? {
        return Ok(false);
    }
    Ok(true)
}

/// Whether a value is of `Money[EUR] where self >= 0EUR`.
pub fn decimal_2_with_unit_where4(v: &crate::units::Eur) -> R<bool> {
    rt::holds(crate::shop::claim4(*v))
}

/// Whether a value is of `Money[EUR] where self >= 0EUR`.
pub fn decimal_2_with_unit_where3(v: &crate::units::Eur) -> R<bool> {
    rt::holds(crate::shop::claim3(*v))
}

/// Whether a value is of `Money[EUR] where self > 0EUR`.
pub fn decimal_2_with_unit_where5(v: &crate::units::Eur) -> R<bool> {
    rt::holds(crate::shop::claim5(*v))
}

/// Whether a value is of `1..=1000`.
pub fn range_1_1000(v: &Int) -> R<bool> {
    Ok((1..=1000).contains(v))
}

/// Whether a value is of `List[Line] where 1 <= self.size <= 10`.
pub fn list_line_where6(v: &[crate::shop::Line]) -> R<bool> {
    rt::holds(crate::shop::claim6(v))
}

/// Whether a value is of `Map[Sku, Good]`.
pub fn map_sku_good(v: &BTreeMap<String, crate::shop::Good>) -> R<bool> {
    for x in v.keys() {
        if !sku(x)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Whether a value is of `Map[Id[User], Money[EUR] where self >= 0EUR]`.
pub fn map_id_user_decimal_2_with_unit_where3(
    v: &BTreeMap<Id, crate::units::Eur>,
) -> R<bool> {
    for x in v.values() {
        if !decimal_2_with_unit_where3(x)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Whether a value is of `Text[1..=200]`.
pub fn text_of_1_to_200(v: &str) -> R<bool> {
    Ok((1..=200).contains(&v.chars().count()))
}

/// Whether a value is of `Text[1..=20]`.
pub fn text_of_1_to_20(v: &str) -> R<bool> {
    Ok((1..=20).contains(&v.chars().count()))
}

/// Whether a value is of `100..=599`.
pub fn range_100_599(v: &Int) -> R<bool> {
    Ok((100..=599).contains(v))
}

/// Whether a value is of `Text where self.matches(SECRET)`.
pub fn text_where2(v: &str) -> R<bool> {
    rt::holds(crate::http::secret_holds(v))
}
