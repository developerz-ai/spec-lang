//! Whether a value is of a declared type: ranges and `where` claims, field by field.

use crate::rt::{self, Int, Opt, R};

/// Whether a value is of `RowNo`.
pub fn row_no(v: &Int) -> R<bool> {
    range_1_10000(v)
}

/// Whether a value is of `ColNo`.
pub fn col_no(v: &Int) -> R<bool> {
    range_1_702(v)
}

/// Whether a value is of `Option[ColNo]`.
pub fn option_col_no(v: &Opt<Int>) -> R<bool> {
    if let Opt::Some(x) = v && !col_no(x)? {
        return Ok(false);
    }
    Ok(true)
}

/// Whether a value is of `Option[RowNo]`.
pub fn option_row_no(v: &Opt<Int>) -> R<bool> {
    if let Opt::Some(x) = v && !row_no(x)? {
        return Ok(false);
    }
    Ok(true)
}

/// Whether a value is of `Unsigned`.
pub fn unsigned(v: &crate::sheet::number::Literal) -> R<bool> {
    literal_where5(v)
}

/// Whether a value is of `Area`.
pub fn area(v: &crate::sheet::formula::Corners) -> R<bool> {
    corners_where2(v)
}

/// Whether a value is of `Stranger`.
pub fn stranger(v: &str) -> R<bool> {
    text_where1(v)
}

/// Whether a value is of `Name`.
pub fn name(v: &str) -> R<bool> {
    text_where0(v)
}

/// Whether a value is of `Top`.
pub fn top(v: &Int) -> R<bool> {
    range_minus1000000000000000000_1000000000000000000(v)
}

/// Whether a value is of `Under`.
pub fn under(v: &Int) -> R<bool> {
    range_1_1000000000000000000(v)
}

/// Whether a value is of `-999999999999999999..=999999999999999999`.
pub fn range_minus999999999999999999_999999999999999999(v: &Int) -> R<bool> {
    Ok((-999999999999999999_i128..=999999999999999999_i128).contains(v))
}

/// Whether a value is of `0..=18`.
pub fn range_0_18(v: &Int) -> R<bool> {
    Ok((0..=18).contains(v))
}

/// Whether a value is of `Below`.
pub fn below(v: &Int) -> R<bool> {
    int_where3(v)
}

/// Whether a value is of `Divisor`.
pub fn divisor(v: &crate::sheet::number::Number) -> R<bool> {
    number_where4(v)
}

/// Whether a value is of `Option[Unsigned]`.
pub fn option_unsigned(v: &Opt<crate::sheet::number::Literal>) -> R<bool> {
    if let Opt::Some(x) = v && !unsigned(x)? {
        return Ok(false);
    }
    Ok(true)
}

/// Whether a value is of `List[0..<24]`.
pub fn list_range_0_24_open(v: &[Int]) -> R<bool> {
    for x in v {
        if !range_0_24_open(x)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Whether a value is of `1..=4`.
pub fn range_1_4(v: &Int) -> R<bool> {
    Ok((1..=4).contains(v))
}

/// Whether a value is of `1..=3`.
pub fn range_1_3(v: &Int) -> R<bool> {
    Ok((1..=3).contains(v))
}

/// Whether a value is of `-2..=2`.
pub fn range_minus2_2(v: &Int) -> R<bool> {
    Ok((-2..=2).contains(v))
}

/// Whether a value is of `0..<3`.
pub fn range_0_3_open(v: &Int) -> R<bool> {
    Ok((0..3).contains(v))
}

/// Whether a value is of `1..=5`.
pub fn range_1_5(v: &Int) -> R<bool> {
    Ok((1..=5).contains(v))
}

/// Whether a value is of `List[Row]`.
pub fn list_row(v: &[Vec<String>]) -> R<bool> {
    for x in v {
        if !row(x)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Whether a value is of `List[Unsigned]`.
pub fn list_unsigned(v: &[crate::sheet::number::Literal]) -> R<bool> {
    for x in v {
        if !unsigned(x)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Whether a value is of `0..<24`.
pub fn range_0_24_open(v: &Int) -> R<bool> {
    Ok((0..24).contains(v))
}

/// Whether a value is of `Row`.
pub fn row(v: &[String]) -> R<bool> {
    list_text_where6(v)
}

/// Whether a value is of `1..=10000`.
pub fn range_1_10000(v: &Int) -> R<bool> {
    Ok((1..=10000).contains(v))
}

/// Whether a value is of `1..=702`.
pub fn range_1_702(v: &Int) -> R<bool> {
    Ok((1..=702).contains(v))
}

/// Whether a value is of `Literal where self.digits >= 0`.
pub fn literal_where5(v: &crate::sheet::number::Literal) -> R<bool> {
    rt::holds(crate::sheet::number::unsigned_holds(v))
}

/// Whether a value is of `Corners where in_order(self)`.
pub fn corners_where2(v: &crate::sheet::formula::Corners) -> R<bool> {
    rt::holds(crate::sheet::formula::area_holds(v))
}

/// Whether a value is of `Text where is_stranger(self)`.
pub fn text_where1(v: &str) -> R<bool> {
    rt::holds(crate::sheet::formula::stranger_holds(v))
}

/// Whether a value is of `Text where is_name(self)`.
pub fn text_where0(v: &str) -> R<bool> {
    rt::holds(crate::sheet::formula::name_holds(v))
}

/// Whether a value is of `List[Text] where self.size >= 1`.
pub fn list_text_where6(v: &[String]) -> R<bool> {
    rt::holds(crate::sheet::tests::tables::row_holds(v))
}

/// Whether a value is of `-1000000000000000000..=1000000000000000000`.
pub fn range_minus1000000000000000000_1000000000000000000(v: &Int) -> R<bool> {
    Ok((-1000000000000000000_i128..=1000000000000000000_i128).contains(v))
}

/// Whether a value is of `1..=1000000000000000000`.
pub fn range_1_1000000000000000000(v: &Int) -> R<bool> {
    Ok((1..=1000000000000000000_i128).contains(v))
}

/// Whether a value is of `Int where self >= 1`.
pub fn int_where3(v: &Int) -> R<bool> {
    rt::holds(crate::sheet::number::below_holds(*v))
}

/// Whether a value is of `Number where self.top != 0`.
pub fn number_where4(v: &crate::sheet::number::Number) -> R<bool> {
    rt::holds(crate::sheet::number::divisor_holds(v))
}
