//! Values that are a number or a text under a name of their own (`10min`, `19.90USD`, `200u8`, an `Id`, a `Url`): the
//! C++ type of each, how one is written, and how to reach what is inside and give it its name again.

use super::Code;
use super::expr::int_literal;
use crate::names::string_literal;
use spec_lang_ir::dim_text;
use spec_lang_ir::num::{Dim, F64, Word};
use spec_lang_lir::LTy;

/// The C++ type of a machine word.
pub fn word(w: Word) -> &'static str {
    match w {
        Word::U8 => "std::uint8_t",
        Word::U16 => "std::uint16_t",
        Word::U32 => "std::uint32_t",
        Word::U64 => "std::uint64_t",
        Word::I8 => "std::int8_t",
        Word::I16 => "std::int16_t",
        Word::I32 => "std::int32_t",
        Word::I64 => "std::int64_t",
    }
}

/// The word that the literal arguments of `int.wrap` name.
pub fn word_of(bits: i128, signed: bool) -> Option<Word> {
    Word::named(&format!("{}{bits}", if signed { 'i' } else { 'u' }))
}

/// A unit as a template argument: `"m/s^2"`.
pub fn unit(d: &Dim) -> String {
    string_literal(&dim_text(d))
}

/// Whether the type is another one under a name.
pub fn is_named(ty: &LTy) -> bool {
    matches!(
        ty,
        LTy::Time | LTy::Decimal { .. } | LTy::Word(_) | LTy::Id(_) | LTy::Date | LTy::Url | LTy::Token | LTy::Qty(..)
    )
}

/// Whether the C++ type has `+` and `-` of its own, which mean what they mean on the numbers inside. A word has none:
/// `+` on two of them is exact in the language.
pub fn adds(ty: &LTy) -> bool {
    match ty {
        LTy::Qty(of, _) => adds(of),
        LTy::Int | LTy::Time | LTy::Decimal { .. } | LTy::Exact | LTy::Float => true,
        _ => false,
    }
}

/// The number or the text inside: `price.number.n`, `wait.n`, `link.text`.
pub fn inside(code: &Code, ty: &LTy) -> Code {
    let member = |name: &str| Code::atom(format!("{}.{name}", code.at(16)));
    match ty {
        LTy::Time | LTy::Decimal { .. } | LTy::Id(_) | LTy::Date => member("n"),
        LTy::Url | LTy::Token => member("text"),
        LTy::Word(_) => Code::atom(format!("rt::Int{{{}}}", code.at(2))),
        LTy::Qty(of, _) => inside(&member("number"), of),
        _ => code.clone(),
    }
}

/// A number or a text under the name `ty`. A number that is no such word stops E-CLAIM.
pub fn named(code: Code, ty: &LTy) -> Code {
    let braced = |name: &str| Code::atom(format!("rt::{name}{{{}}}", code.at(2)));
    match ty {
        LTy::Time => braced("Time"),
        LTy::Decimal { scale } => braced(&format!("Decimal<{scale}>")),
        LTy::Id(_) => braced("Id"),
        LTy::Date => braced("Date"),
        LTy::Url => braced("Url"),
        LTy::Token => braced("Token"),
        LTy::Word(w) => Code::atom(format!("rt::to_word<{}>({})", word(*w), code.at(2))),
        LTy::Qty(of, dim) => quantity(&named(code, of), dim),
        _ => code,
    }
}

/// A number with a unit.
pub fn quantity(number: &Code, dim: &Dim) -> Code {
    Code::atom(format!("rt::quantity<{}>({})", unit(dim), number.at(2)))
}

/// A literal of `Int` or of a type stored as one.
pub fn number(n: i128, ty: &LTy) -> Code {
    // The least number of all is no literal with a sign before it.
    if n == i128::MIN && *ty != LTy::Int {
        return named(int_literal(n), ty);
    }
    match ty {
        LTy::Time => time(n),
        LTy::Decimal { scale } => signed(n, decimal(n.unsigned_abs(), *scale)),
        LTy::Word(w) => word_literal(n, *w),
        LTy::Date => date(n),
        LTy::Id(_) => named(int_literal(n), ty),
        LTy::Regex => Code::atom(format!("rt::Regex{{{}}}", crate::patterns::name(n))),
        LTy::Qty(of, dim) => quantity(&number(n, of), dim),
        _ => int_literal(n),
    }
}

fn signed(n: i128, size: String) -> Code {
    if n < 0 { Code::new(format!("-{size}"), 15) } else { Code::atom(size) }
}

/// `10_min`: in the longest unit that divides it, as `show` writes it.
fn time(n: i128) -> Code {
    const UNITS: [(&str, i128); 6] = [
        ("d", 86_400_000_000_000),
        ("h", 3_600_000_000_000),
        ("min", 60_000_000_000),
        ("s", 1_000_000_000),
        ("ms", 1_000_000),
        ("us", 1_000),
    ];
    if n == 0 {
        return Code::atom("0_s");
    }
    let (unit, size) = UNITS.into_iter().find(|(_, size)| n % size == 0).unwrap_or(("ns", 1));
    signed(n, format!("{}_{unit}", (n / size).unsigned_abs()))
}

/// `19.90_dec`: the digits after the point are the scale of its type.
fn decimal(size: u128, scale: u32) -> String {
    let after = scale as usize;
    let mut digits = format!("{size:0>width$}", width = after + 1);
    if after > 0 {
        digits.insert(digits.len() - after, '.');
    }
    digits + "_dec"
}

fn word_literal(n: i128, w: Word) -> Code {
    let ty = word(w);
    Code::atom(match n {
        _ if n == i128::from(i64::MIN) => format!("std::numeric_limits<{ty}>::min()"),
        _ if n > i128::from(i32::MAX) && !w.signed() => format!("{ty}{{{n}U}}"),
        _ => format!("{ty}{{{n}}}"),
    })
}

/// `rt::date(2026, 11, 24)` for the years a date is written with, else the number of the day.
fn date(days: i128) -> Code {
    // From 0001-01-01 to 9999-12-31.
    if !(-719_162..=2_932_896).contains(&days) {
        return named(int_literal(days), &LTy::Date);
    }
    // Years that begin in March end with the leap day; 400 of them have 146,097 days, and one began on 0000-03-01.
    let days = days + 719_468;
    let (era, of_era) = (days.div_euclid(146_097), days.rem_euclid(146_097));
    let year = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let from_march = (5 * of_year + 2) / 153;
    let day = of_year - (153 * from_march + 2) / 5 + 1;
    let month = if from_march < 10 { from_march + 3 } else { from_march - 9 };
    Code::atom(format!("rt::date({}, {month}, {day})", era * 400 + year + i128::from(month <= 2)))
}

/// A literal of `Float`: the fewest digits that read back as it.
pub fn float(x: F64) -> Code {
    let x = x.get();
    let value = if x.is_nan() {
        "std::numeric_limits<double>::quiet_NaN()".into()
    } else if x.is_infinite() {
        format!("{}std::numeric_limits<double>::infinity()", if x < 0.0 { "-" } else { "" })
    } else {
        format!("{x:?}")
    };
    Code::atom(format!("rt::Float{{{value}}}"))
}

/// A literal of `Bytes`: as text where it is some, else byte by byte.
pub fn bytes(data: &[u8]) -> Code {
    let readable = |b: &u8| matches!(b, b' '..=b'~' | b'\n' | b'\t');
    Code::atom(match std::str::from_utf8(data) {
        Ok("") => "rt::Bytes{}".into(),
        Ok(text) if data.iter().all(readable) => format!("rt::to_bytes({}s)", string_literal(text)),
        _ => format!("rt::Bytes{{{{{}}}}}", data.iter().map(|b| format!("{b:#04x}")).collect::<Vec<_>>().join(", ")),
    })
}
