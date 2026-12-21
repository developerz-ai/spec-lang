//! Whether a value is of a declared type: ranges and `where` claims, field by field.

use crate::rt::{Int, R};

/// Whether a value is of `Sub`.
pub fn sub(v: &Int) -> R<bool> {
    range_minus1048576_1048576(v)
}

/// Whether a value is of `LevelNo`.
pub fn level_no(v: &Int) -> R<bool> {
    range_1_2(v)
}

/// Whether a value is of `0..=255`.
pub fn range_0_255(v: &Int) -> R<bool> {
    Ok((0..=255).contains(v))
}

/// Whether a value is of `1..=1024`.
pub fn range_1_1024(v: &Int) -> R<bool> {
    Ok((1..=1024).contains(v))
}

/// Whether a value is of `-1..=1`.
pub fn range_minus1_1(v: &Int) -> R<bool> {
    Ok((-1..=1).contains(v))
}

/// Whether a value is of `1..=8`.
pub fn range_1_8(v: &Int) -> R<bool> {
    Ok((1..=8).contains(v))
}

/// Whether a value is of `0..=6`.
pub fn range_0_6(v: &Int) -> R<bool> {
    Ok((0..=6).contains(v))
}

/// Whether a value is of `0..=359`.
pub fn range_0_359(v: &Int) -> R<bool> {
    Ok((0..=359).contains(v))
}

/// Whether a value is of `1..=10000`.
pub fn range_1_10000(v: &Int) -> R<bool> {
    Ok((1..=10000).contains(v))
}

/// Whether a value is of `0..=3`.
pub fn range_0_3(v: &Int) -> R<bool> {
    Ok((0..=3).contains(v))
}

/// Whether a value is of `1..=2`.
pub fn range_1_2(v: &Int) -> R<bool> {
    Ok((1..=2).contains(v))
}

/// Whether a value is of `-1048576..=1048576`.
pub fn range_minus1048576_1048576(v: &Int) -> R<bool> {
    Ok((-1048576..=1048576).contains(v))
}
