//! Module `sheet.number`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Range, Show};

/// products of two of them stay far inside 128 bits, so no arithmetic here can overflow
///
/// Type `sheet.number.Top`, `sheet/number.slg:4`.
/// Checked against `-1000000000000000000..=1000000000000000000` wherever a value of it is given.
pub type Top = Int;

/// Type `sheet.number.Under`, `sheet/number.slg:7`.
/// Checked against `1..=1000000000000000000` wherever a value of it is given.
pub type Under = Int;

/// Record `sheet.number.Number`, `sheet/number.slg:11`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Number {
    pub top: i64,
    pub under: i64,
}

impl Show for Number {
    fn show(&self) -> String {
        rt::show::record(
            "Number",
            &[
                ("top", Int::from(self.top).show()),
                ("under", Int::from(self.under).show()),
            ],
        )
    }
}

impl Number {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(top: Int, under: Option<Int>) -> R<Self> {
        rt::claim(crate::conform::top(&top)?, "field `top`")?;
        let under = under.unwrap_or(1);
        rt::claim(crate::conform::under(&under)?, "field `under`")?;
        Ok(Number {
            top: rt::word::fit::<i64>(top)?,
            under: rt::word::fit::<i64>(under)?,
        })
    }
}

/// below the line stands no zero, and a product of two that stand there is as large as it comes
///
/// Type `sheet.number.Below`, `sheet/number.slg:13`.
/// Checked against `Int where self >= 1` wherever a value of it is given.
pub type Below = Int;

/// what one can divide by; a sheet has an error of its own for the rest, so whoever divides asks first
///
/// Type `sheet.number.Divisor`, `sheet/number.slg:16`.
/// Checked against `Number where self.top != 0` wherever a value of it is given.
pub type Divisor = Number;

/// a number as somebody writes it, in eighteen digits at most: `1.50` is 150 with two places, and is written back as `1.50`
///
/// Record `sheet.number.Literal`, `sheet/number.slg:19`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Literal {
    pub digits: i64,
    pub places: i64,
}

impl Show for Literal {
    fn show(&self) -> String {
        rt::show::record(
            "Literal",
            &[
                ("digits", Int::from(self.digits).show()),
                ("places", Int::from(self.places).show()),
            ],
        )
    }
}

impl Literal {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(digits: Int, places: Option<Int>) -> R<Self> {
        rt::claim(
            crate::conform::range_minus999999999999999999_999999999999999999(&digits)?,
            "field `digits`",
        )?;
        let places = places.unwrap_or_default();
        rt::claim(crate::conform::range_0_18(&places)?, "field `places`")?;
        Ok(Literal {
            digits: rt::word::fit::<i64>(digits)?,
            places: rt::word::fit::<i64>(places)?,
        })
    }
}

/// Type `sheet.number.Unsigned`, `sheet/number.slg:22`.
/// Checked against `Literal where self.digits >= 0` wherever a value of it is given.
pub type Unsigned = Literal;

/// The claim `self >= 1`.
pub fn below_holds(self_: Int) -> R<bool> {
    Ok(self_ >= 1)
}

/// The claim `self.top != 0`.
pub fn divisor_holds(self_: &Number) -> R<bool> {
    Ok(self_.top != 0)
}

/// The claim `self.digits >= 0`.
pub fn unsigned_holds(self_: &Literal) -> R<bool> {
    Ok(self_.digits >= 0)
}

/// Constant `sheet.number.limit`, `sheet/number.slg:9`.
pub const LIMIT: Int = 1000000000000000000_i128;

/// Constant `sheet.number.zero`, `sheet/number.slg:24`.
pub fn zero() -> R<&'static Number> {
    static KEPT: std::sync::OnceLock<Number> = std::sync::OnceLock::new();
    rt::memo::once(&KEPT, || { Number::new(0, None) })
}

/// Constant `sheet.number.one`, `sheet/number.slg:25`.
pub fn one() -> R<&'static Number> {
    static KEPT: std::sync::OnceLock<Number> = std::sync::OnceLock::new();
    rt::memo::once(&KEPT, || { Number::new(1, None) })
}

/// Constant `sheet.number.hundred`, `sheet/number.slg:26`.
pub fn hundred() -> R<&'static Number> {
    static KEPT: std::sync::OnceLock<Number> = std::sync::OnceLock::new();
    rt::memo::once(&KEPT, || { Number::new(100, None) })
}

/// how many decimals a person is shown
///
/// Constant `sheet.number.decimals_shown`, `sheet/number.slg:28`.
pub const DECIMALS_SHOWN: Int = 10;

/// division bit by bit, as by hand: the engine runs `a.div(b, floor)` and no printer has it yet; `a >= 0`, `b >= 1`
///
/// Fn `sheet.number.quotient`, `sheet/number.slg:31`.
pub fn quotient(a: Int, b: Int) -> R<Int> {
    let mut part: Int = b;
    let mut bit: Int = 1;
    while part <= rt::int::sub(a, part)? {
        rt::budget::turn()?;
        part = rt::int::add(part, part)?;
        bit = rt::int::add(bit, bit)?;
    }
    let mut rest: Int = a;
    let mut found: Int = 0;
    while bit > 0 {
        rt::budget::turn()?;
        if part <= rest {
            rest = rt::int::sub(rest, part)?;
            found = rt::int::add(found, bit)?;
        }
        part = rt::int::shr(part, 1)?;
        bit = rt::int::shr(bit, 1)?;
    }
    Ok(found)
}

/// Fn `sheet.number.common`, `sheet/number.slg:61`.
pub fn common(a: Int, b: Int) -> R<Int> {
    let mut x: Int = a;
    let mut y: Int = b;
    while y != 0 {
        rt::budget::turn()?;
        let rest: Int = rt::int::modulo(x, y)?;
        x = y;
        y = rest;
    }
    Ok(x)
}

/// lowest terms, and the sign above the line: equal numbers are then the same value
///
/// Fn `sheet.number.ratio`, `sheet/number.slg:73`.
pub fn ratio(top: Int, under: Int) -> R<Opt<Number>> {
    rt::claim(crate::conform::below(&under)?, "argument `under` of sheet.number.ratio")?;
    let shared: Int = common(rt::int::abs(top)?, under)?;
    let above: Int = if shared == 1 {
        rt::int::abs(top)?
    } else {
        quotient(rt::int::abs(top)?, shared)?
    };
    let below: Int = if shared == 1 { under } else { quotient(under, shared)? };
    if above > LIMIT || below > LIMIT {
        return Ok(Opt::None);
    }
    Ok(
        Opt::Some(
            Number::new(if top < 0 { rt::int::neg(above)? } else { above }, Some(below))?,
        ),
    )
}

/// Fn `sheet.number.add`, `sheet/number.slg:92`.
pub fn add(a: &Number, b: &Number) -> R<Opt<Number>> {
    ratio(
        (Int::from(a.top) * Int::from(b.under))
            + (Int::from(b.top) * Int::from(a.under)),
        Int::from(a.under) * Int::from(b.under),
    )
}

/// Fn `sheet.number.opposite`, `sheet/number.slg:96`.
pub fn opposite(a: &Number) -> R<Number> {
    let mut tmp1 = a.to_owned();
    let tmp2 = -Int::from(a.top);
    rt::claim(crate::conform::top(&tmp2)?, "field `top`")?;
    tmp1.top = rt::word::fit::<i64>(tmp2)?;
    Ok(tmp1)
}

/// Fn `sheet.number.subtract`, `sheet/number.slg:98`.
pub fn subtract(a: &Number, b: &Number) -> R<Opt<Number>> {
    add(a, &opposite(b)?)
}

/// Fn `sheet.number.multiply`, `sheet/number.slg:101`.
pub fn multiply(a: &Number, b: &Number) -> R<Opt<Number>> {
    ratio(Int::from(a.top) * Int::from(b.top), Int::from(a.under) * Int::from(b.under))
}

/// Fn `sheet.number.divide`, `sheet/number.slg:105`.
pub fn divide(a: &Number, b: &Number) -> R<Opt<Number>> {
    rt::claim(crate::conform::divisor(b)?, "argument `b` of sheet.number.divide")?;
    Ok(
        if b.top < 0 {
            ratio(
                (-Int::from(a.top)) * Int::from(b.under),
                Int::from(a.under) * (-Int::from(b.top)),
            )?
        } else {
            ratio(
                Int::from(a.top) * Int::from(b.under),
                Int::from(a.under) * Int::from(b.top),
            )?
        },
    )
}

/// Fn `sheet.number.percent`, `sheet/number.slg:110`.
pub fn percent(a: &Number) -> R<Opt<Number>> {
    divide(a, hundred()?)
}

/// Fn `sheet.number.less`, `sheet/number.slg:113`.
pub fn less(a: &Number, b: &Number) -> R<bool> {
    Ok((Int::from(a.top) * Int::from(b.under)) < (Int::from(b.top) * Int::from(a.under)))
}

/// a power by multiplying: past 0, 1 and -1 every step at least doubles a side, so it soon does not fit
///
/// Fn `sheet.number.raise`, `sheet/number.slg:115`.
pub fn raise(a: &Number, times: Int) -> R<Opt<Number>> {
    if rt::int::abs(Int::from(a.top))? <= 1 && a.under == 1 {
        return Ok(
            Opt::Some(
                if times == 0
                    || (*a == Number::new(-1, None)? && rt::int::modulo(times, 2)? == 0)
                {
                    one()?.to_owned()
                } else {
                    a.to_owned()
                },
            ),
        );
    }
    let mut found: Opt<Number> = Opt::Some(one()?.to_owned());
    for _i in (Range {
        lo: 1,
        hi: times.min(64),
        inclusive: true,
    })
        .list()?
    {
        let so_far: Number = match found {
            Opt::Some(x) => x,
            Opt::None => zero()?.to_owned(),
        };
        found = multiply(&so_far, a)?;
        if found == Opt::None {
            return Ok(Opt::None);
        }
    }
    Ok(found)
}

/// to so many decimals, a half away from zero; fewer than none counts tens and hundreds
///
/// Fn `sheet.number.round`, `sheet/number.slg:140`.
pub fn round(a: &Number, places: Int) -> R<Opt<Number>> {
    let up: Int = rt::int::pow(10, places.max(0))?;
    let down: Int = rt::int::pow(10, rt::int::neg(places)?.max(0))?;
    let whole: Int = rt::int::mul(
        rounded(
            rt::int::mul(rt::int::abs(Int::from(a.top))?, up)?,
            rt::int::mul(Int::from(a.under), down)?,
        )?,
        down,
    )?;
    ratio(if a.top < 0 { rt::int::neg(whole)? } else { whole }, up)
}

/// the nearest whole number to `a / b`, a half going up; `a >= 0`, `b >= 1`
///
/// Fn `sheet.number.rounded`, `sheet/number.slg:155`.
pub fn rounded(a: Int, b: Int) -> R<Int> {
    quotient(rt::int::add(rt::int::mul(2, a)?, b)?, rt::int::mul(2, b)?)
}

/// Fn `sheet.number.written`, `sheet/number.slg:158`.
pub fn written(digits: Int, places: Int) -> R<String> {
    if places == 0 {
        return Ok(digits.show());
    }
    let unit: Int = rt::int::pow(10, places)?;
    let size: Int = rt::int::abs(digits)?;
    let sign: String = if digits < 0 { String::from("-") } else { String::from("") };
    let decimals: String = rt::text::drop(
        &rt::int::add(unit, rt::int::modulo(size, unit)?)?.show(),
        1,
    );
    Ok(format!("{}{}.{}", sign, quotient(size, unit)?.show(), decimals))
}

/// Fn `sheet.number.spelled`, `sheet/number.slg:173`.
pub fn spelled(a: &Literal) -> R<String> {
    written(Int::from(a.digits), Int::from(a.places))
}

/// Fn `sheet.number.worth`, `sheet/number.slg:176`.
pub fn worth(a: &Literal) -> R<Number> {
    Ok(
        match rt::handled(
            rt::catch(|| ratio(
                Int::from(a.digits),
                rt::int::pow(10, Int::from(a.places))?,
            )),
        )? {
            Some(Opt::Some(x)) => x,
            _ => zero()?.to_owned(),
        },
    )
}

/// as a person reads it: whole, or with at most ten decimals and none that say nothing
///
/// Fn `sheet.number.text`, `sheet/number.slg:178`.
pub fn text(a: &Number) -> R<String> {
    if a.under == 1 {
        return Ok(Int::from(a.top).show());
    }
    let mut digits: Int = rounded(
        rt::int::abs(Int::from(a.top))? * rt::int::pow(10, DECIMALS_SHOWN)?,
        Int::from(a.under),
    )?;
    let mut places: Int = DECIMALS_SHOWN;
    while places > 0 && rt::int::modulo(digits, 10)? == 0 {
        rt::budget::turn()?;
        digits = quotient(digits, 10)?;
        places -= 1;
    }
    written(if a.top < 0 { rt::int::neg(digits)? } else { digits }, places)
}

/// digits, with a point somewhere if there is one; zeros in front count for nothing
///
/// Fn `sheet.number.unsigned`, `sheet/number.slg:198`.
pub fn unsigned(typed: &str) -> R<Opt<Literal>> {
    let result: Opt<Literal> = 'b1: {
        let parts: Vec<String> = rt::text::split(typed, ".")?;
        let codes: Vec<u8> = rt::bytes::words(&rt::bytes::of_text(&parts.join("")));
        if rt::int::count(parts.len()) > 2 || rt::int::count(codes.len()) == 0
            || (!rt::list::all(
                &codes,
                |&it: &u8| -> R<bool> { Ok((48_u8..=57_u8).contains(&it)) },
            )?)
        {
            break 'b1 Opt::None;
        }
        let places: Int = if rt::int::count(parts.len()) == 2 {
            rt::text::size(rt::list::at(&parts, 1)?)
        } else {
            0
        };
        let zeros: Int = match rt::list::position(
            &codes,
            |&it: &u8| -> R<bool> { Ok(it != 48_u8) },
        )? {
            Opt::Some(x) => x,
            Opt::None => rt::int::count(codes.len()),
        };
        if (rt::int::count(codes.len()) - zeros) > 18 || places > 18 {
            break 'b1 Opt::None;
        }
        Opt::Some(
            Literal::new(
                rt::list::fold(
                    &codes,
                    0,
                    |sum: Int, &code: &u8| -> R<Int> {
                        rt::int::sub(
                            rt::int::add(rt::int::mul(sum, 10)?, Int::from(code))?,
                            48,
                        )
                    },
                )?,
                Some(places),
            )?,
        )
    };
    rt::claim(
        crate::conform::option_unsigned(&result)?,
        "the result of sheet.number.unsigned",
    )?;
    Ok(result)
}

/// a number typed into a cell or found in a text: a sign before it, a percent sign behind it
///
/// Fn `sheet.number.read`, `sheet/number.slg:224`.
pub fn read(typed: &str) -> R<Opt<Literal>> {
    let bare: String = rt::text::trim(typed);
    let signed: bool = bare.starts_with("-") || bare.starts_with("+");
    let rest: String = if signed { rt::text::drop(&bare, 1) } else { bare.clone() };
    let hundredths: bool = rt::text::size(&rest) > 0
        && rt::text::drop(&rest, rt::text::size(&rest) - 1) == "%";
    let size: Int = if hundredths {
        rt::text::size(&rest) - 1
    } else {
        rt::text::size(&rest)
    };
    let tmp1 = unsigned(&rt::text::take(&rest, size))?;
    Ok(
        match &tmp1 {
            Opt::None => Opt::None,
            Opt::Some(it_is) => {
                let digits: Int = if bare.starts_with("-") {
                    -Int::from(it_is.digits)
                } else {
                    Int::from(it_is.digits)
                };
                let places: Int = if hundredths {
                    Int::from(it_is.places) + 2
                } else {
                    Int::from(it_is.places)
                };
                if places > 18 {
                    Opt::None
                } else {
                    Opt::Some(Literal::new(digits, Some(places))?)
                }
            }
        },
    )
}
