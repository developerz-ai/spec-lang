use super::*;
use spec_lang_syntax::{FileId, parse_expr};
use std::collections::BTreeSet;

fn num(text: &str) -> Num {
    Num::parse(text).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

fn ratio(a: i128, b: i128) -> Ratio {
    Ratio::new(a, b).unwrap()
}

/// The unit between the brackets of `1[text]`, where `u` and `m2` are generic parameters.
fn unit(text: &str) -> Result<UnitLit, NumError> {
    let e = parse_expr(FileId(0), text, 0, text.len()).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    let params = ["u", "m2", "K"];
    unit_expr(&e, &|name| params.iter().position(|p| *p == name).map(|i| DimAtom::Param(i as u32)))
}

fn dim(powers: &[(Base, i32)]) -> Dim {
    Dim::product(powers.iter().map(|(base, n)| (DimAtom::Base(*base), *n))).unwrap()
}

#[test]
fn a_literal_is_kept_as_written() {
    let plain = |mant, scale| Ok(Num { mant, scale, suffix: Suffix::None });
    let table = [
        ("0", plain(0, 0)),
        ("007", plain(7, 0)),
        ("1_000__0_", plain(10_000, 0)),
        ("0xFf_0", plain(0xff0, 0)),
        ("19.99", plain(1999, 2)),
        ("5.0", plain(50, 1)),
        ("1e3", plain(1, -3)),
        ("1.5e-7", plain(15, 8)),
        ("1.5e1", plain(15, 0)),
        ("1e300", plain(1, -300)),
        ("170141183460469231731687303715884105727", plain(i128::MAX, 0)),
        ("0x7fffffffffffffffffffffffffffffff", plain(i128::MAX, 0)),
        ("170141183460469231731687303715884105728", Err(NumError::TooLarge)),
        ("0x80000000000000000000000000000000", Err(NumError::TooLarge)),
        ("1.70141183460469231731687303715884105728", Err(NumError::TooLarge)),
        ("1e99999999999", Err(NumError::TooLarge)),
        ("1e-99999999999", Err(NumError::TooLarge)),
        ("1e-99999999999999999999999", Err(NumError::TooLarge)),
    ];
    for (text, want) in table {
        assert_eq!(Num::parse(text), want, "{text}");
    }
    let others = [
        "", "x", "-1", "+1", " 1", "1 ", "1.", "1.m", ".5", "1.5.2", "1.5_0", "0x_", "0x1g", "1%%", "1°", "1 m",
        "1m/s", "1m²",
    ];
    for text in others {
        assert_eq!(Num::parse(text), Err(NumError::Malformed), "{text}");
    }
}

/// Every literal the card and the documents write.
#[test]
fn a_suffix_scales_or_names_a_unit() {
    let second = 1_000_000_000;
    let table = [
        ("10ms", Ok(10_000_000), ratio(10_000_000, 1)),
        ("20ms", Ok(20_000_000), ratio(20_000_000, 1)),
        ("7d", Ok(7 * 86_400 * second), ratio(7 * 86_400 * second, 1)),
        ("1.5h", Ok(5_400 * second), ratio(5_400 * second, 1)),
        ("5µs", Ok(5_000), ratio(5_000, 1)),
        ("5μs", Ok(5_000), ratio(5_000, 1)),
        ("0.5ns", Err(ArithError::Inexact), ratio(1, 2)),
        ("4KiB", Ok(4096), ratio(4096, 1)),
        ("16B", Ok(16), ratio(16, 1)),
        ("3GiB", Ok(3 << 30), ratio(3 << 30, 1)),
        ("1.5KiB", Err(ArithError::Inexact), ratio(1536, 1)),
        ("50%", Err(ArithError::Inexact), ratio(1, 2)),
        ("100%", Err(ArithError::Inexact), Ratio::ONE),
        ("19.99USD", Err(ArithError::Inexact), ratio(1999, 100)),
        ("5u64", Ok(5), ratio(5, 1)),
        ("60Hz", Ok(60), ratio(60, 1)),
        ("5m", Ok(5), ratio(5, 1)),
        ("5km", Ok(5_000), ratio(5_000, 1)),
        ("1.5km", Err(ArithError::Inexact), ratio(1_500, 1)),
        ("0.1m", Err(ArithError::Inexact), ratio(1, 10)),
        ("1mm", Err(ArithError::Inexact), ratio(1, 1000)),
        ("5g", Err(ArithError::Inexact), ratio(1, 200)),
        ("5kg", Ok(5), ratio(5, 1)),
        ("80°C", Err(ArithError::Inexact), ratio(35_315, 100)),
        ("1e3", Ok(1000), ratio(1000, 1)),
        ("5.0", Err(ArithError::Inexact), ratio(5, 1)),
    ];
    for (text, whole, value) in table {
        assert_eq!((num(text).whole(), num(text).ratio()), (whole, Ok(value)), "{text}");
    }
    assert_eq!(num("60Hz").suffix, Suffix::Unit(unit("1/s").unwrap()));
    let Suffix::Unit(celsius) = num("80°C").suffix else { panic!("a unit") };
    assert_eq!((celsius.whole(), celsius.dim), (false, dim(&[(Base::K, 1)])));
    assert_eq!(num("5u64").suffix, Suffix::Word(Word::U64));
    let Suffix::Money(usd) = num("19.99USD").suffix else { panic!("money") };
    assert_eq!((usd.code(), num("19.99USD").ratio().unwrap().exactly(usd.digits())), ("USD", Ok(1999)));
    assert_eq!(num("19.999USD").ratio().unwrap().exactly(usd.digits()), Err(ArithError::Inexact));
}

/// `1e40` with a millionth in one is a whole number of 34 digits, though `10^40` is past 128 bits.
#[test]
fn a_value_that_fits_is_found_at_any_exponent() {
    let mut rng = Rng(20);
    let suffixes = ["", "%", "us", "d", "GiB", "g", "Tm", "pF", "°C"].map(|s| num(&format!("1{s}")).suffix);
    let mut fits = 0;
    for _ in 0..3_000 {
        let suffix = suffixes[rng.below(9) as usize].clone();
        let (mant, scale) = (rng.int().unsigned_abs() as i128 & i128::MAX, rng.below(140) as i32 - 60);
        let (num, den, offset) = match &suffix {
            Suffix::Percent => (1, 100, None),
            Suffix::Time(nanos) => (*nanos, 1, None),
            Suffix::Bytes(power) => (1 << power, 1, None),
            Suffix::Unit(unit) => (unit.factor.num(), unit.factor.den(), unit.offset),
            _ => (1, 1, None),
        };
        let tens = Int::pow(10, scale.unsigned_abs());
        let (mut a, mut b) = (Int::new(mant).mul(&Int::new(num)), Int::new(den));
        if scale < 0 {
            a = a.mul(&tens)
        } else {
            b = b.mul(&tens)
        }
        if let Some(offset) = offset {
            a = a.mul(&Int::new(offset.den())).add(&b.mul(&Int::new(offset.num())));
            b = b.mul(&Int::new(offset.den()));
        }
        let got = Num { mant, scale, suffix }.ratio();
        assert_eq!(parts(got), slow_ratio(&a, &b), "{mant} {scale}");
        fits += u32::from(got.is_ok());
    }
    assert!(fits > 500, "{fits} fit");
}

/// One rounding from the exact value. `0.07` percent of a step more would show in the last bit.
#[test]
fn a_float_literal_is_rounded_once() {
    let bits = |text: &str| num(text).float().map(|x| x.get());
    let table = [
        ("0.1", 0.1),
        ("70%", 0.7),
        ("0.1m", 0.1),
        ("1.1km", 1100.0),
        ("80°C", 353.15),
        ("1e300", 1e300),
        ("5e-324", 5e-324),
        ("1e-400", 0.0),
        ("123456789012345678901234567890e-60", 1.2345678901234568e-31),
        // Half way between 2^53 and the next: to the even one.
        ("9007199254740993", 9007199254740992.0),
    ];
    for (text, want) in table {
        assert_eq!(bits(text), Ok(want), "{text}");
    }
    assert_eq!(bits("1e309"), Err(ArithError::TooLarge));
    assert_eq!(bits("1e-2147483647"), Ok(0.0));
    assert_eq!(bits("1e300km"), Err(ArithError::TooLarge));
}

#[test]
fn units_multiply_as_a_group() {
    let speed = unit("m/s").unwrap();
    assert_eq!((speed.dim, speed.factor), (dim(&[(Base::M, 1), (Base::S, -1)]), Ratio::ONE));
    let same = [
        ("m/s²", "m/s^2"),
        ("m/s²", "m/s/s"),
        ("m/s²", "m*s^-2"),
        ("m/s²", "m/(s*s)"),
        ("Hz", "1/s"),
        ("N", "kg*m/s²"),
        ("Pa", "N/m²"),
        ("J", "N*m"),
        ("W", "J/s"),
        ("C", "A*s"),
        ("V", "W/A"),
        ("ohm", "V/A"),
        ("S", "1/ohm"),
        ("F", "C/V"),
        ("Wb", "V*s"),
        ("T", "Wb/m²"),
        ("H", "Wb/A"),
        ("kW*h/kW/h", "m/m"),
        ("cm", "mm*(km/m)^0*(cm/mm)"),
        ("kg", "1/(1/kg)"),
        ("µm", "um"),
    ];
    for (a, b) in same {
        assert_eq!(unit(a).unwrap(), unit(b).unwrap(), "{a} and {b}");
    }
    assert!(unit("m/m").unwrap().dim.is_none());
    assert_eq!(unit("km/h").unwrap().factor, ratio(5, 18));
    assert_eq!(
        unit("rad/s").unwrap().dim.powers().collect::<Vec<_>>(),
        [(DimAtom::Base(Base::S), -1), (DimAtom::Base(Base::Rad), 1)]
    );
    assert_ne!(unit("rad/s").unwrap().dim, unit("Hz").unwrap().dim);
    let rate = unit("USD/EUR").unwrap().dim;
    let currency = |code| DimAtom::Cur(Currency::named(code).unwrap());
    assert_eq!((rate.power(currency("USD")), rate.power(currency("EUR")), rate.power(currency("GBP"))), (1, -1, 0));
    // A generic parameter wins over a symbol, as every declared name wins over a core one.
    assert_eq!(unit("u/s").unwrap().dim.power(DimAtom::Param(0)), 1);
    assert_eq!(unit("K").unwrap().dim.power(DimAtom::Param(2)), 1);
}

#[test]
fn what_is_no_unit_is_refused() {
    for text in [
        "1", "2*m", "2/s", "1*m", "m+s", "m^s", "m^0.5", "m^1e2", "(m, s)", "(m,)", "(a: m)", "-m", "m.s", "\"m\"",
        "[m]",
    ] {
        assert_eq!(unit(text), Err(NumError::Malformed), "{text}");
    }
    let unknown = |suffix: &str, nearest: Option<&str>| {
        Err(NumError::UnknownSuffix { suffix: suffix.to_string(), nearest: nearest.map(str::to_string) })
    };
    // A byte size, a width and a percent carry no unit, and `°C` has another zero.
    assert_eq!((unit("KiB/s"), unit("u8")), (unknown("KiB", None), unknown("u8", None)));
    assert_eq!(unit("m/sec"), unknown("sec", None));
    for text in ["m^9999999999", "km^99", "m^2147483647*m", "(m^2147483647)^2"] {
        assert_eq!(unit(text), Err(NumError::TooLarge), "{text}");
    }
}

#[test]
fn an_unknown_suffix_offers_the_one_symbol_it_may_mean() {
    let table = [
        ("5xg", "xg", None),
        ("5usd", "usd", Some("USD")),
        ("5hz", "hz", Some("Hz")),
        ("5mins", "mins", Some("min")),
        ("5KB", "KB", None),
        ("5Kib", "Kib", Some("KiB")),
        ("5u128", "u128", None),
        ("5e", "e", None),
        ("0xg", "xg", None),
        ("5°F", "°F", None),
        ("5XAU", "XAU", None),
    ];
    for (text, suffix, nearest) in table {
        let want = NumError::UnknownSuffix { suffix: suffix.to_string(), nearest: nearest.map(str::to_string) };
        assert_eq!(Num::parse(text), Err(want), "{text}");
    }
}

/// `min` is a minute and never a milli-anything: no symbol is spelled in two tables.
#[test]
fn every_symbol_means_one_thing() {
    let all: Vec<String> = units::suffixes().collect();
    let distinct: BTreeSet<&String> = all.iter().collect();
    assert_eq!(all.len(), distinct.len());
    for symbol in &all {
        assert!(Num::parse(&format!("1{symbol}")).is_ok(), "{symbol}");
        assert!(!symbol.starts_with('e') || !symbol[1..].starts_with(|c: char| c.is_ascii_digit()), "{symbol}");
    }
}

#[test]
fn money_has_the_digits_of_its_currency() {
    let digits = |code| Currency::named(code).map(Currency::digits);
    assert_eq!(["USD", "EUR", "JPY", "KWD", "CLF"].map(digits), [2, 2, 0, 3, 4].map(Some));
    assert_eq!(["XAU", "XXX", "HRK", "usd", "", "USDX"].map(digits), [None; 6]);
    let all: Vec<Currency> = Currency::all().collect();
    assert_eq!((all.len(), all.iter().map(|c| c.code()).collect::<BTreeSet<_>>().len()), (165, 165));
    assert!(all.iter().all(|c| c.code().len() == 3 && c.code().bytes().all(|b| b.is_ascii_uppercase())));
}

#[test]
fn the_laws_of_a_group() {
    let mut rng = Rng(21);
    let atoms = [
        DimAtom::Base(Base::M),
        DimAtom::Base(Base::S),
        DimAtom::Cur(Currency::named("USD").unwrap()),
        DimAtom::Param(0),
        DimAtom::Var(0),
    ];
    let mut any = || Dim::product((0..4).map(|_| (atoms[rng.below(5) as usize], rng.below(7) as i32 - 3))).unwrap();
    for _ in 0..2_000 {
        let (a, b, c) = (any(), any(), any());
        assert_eq!(a.mul(&b), b.mul(&a));
        assert_eq!(a.mul(&b).unwrap().mul(&c), a.mul(&b.mul(&c).unwrap()));
        assert_eq!((a.mul(&Dim::default()), a.div(&a)), (Ok(a.clone()), Ok(Dim::default())));
        assert_eq!(a.div(&b).unwrap().mul(&b), Ok(a.clone()));
        assert_eq!((a.pow(3), a.pow(0)), (a.mul(&a).unwrap().mul(&a), Ok(Dim::default())));
        assert!(a.powers().all(|(_, n)| n != 0));
    }
    let far = Dim::product([(atoms[0], i32::MAX)]).unwrap();
    let back = [(atoms[0], i32::MAX), (atoms[0], 1), (atoms[0], -1)];
    assert_eq!(Dim::product(back), Ok(far.clone()));
    assert_eq!((far.mul(&far), far.pow(2)), (Err(ArithError::TooLarge), Err(ArithError::TooLarge)));
}
