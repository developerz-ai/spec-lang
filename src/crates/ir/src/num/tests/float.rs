use super::*;
use std::cmp::Ordering;

fn f(x: f64) -> F64 {
    F64::new(x)
}

/// A random `Float`, not NaN: any bits, a whole number, or eighths, which lie on halves of decimals.
fn finite(rng: &mut Rng) -> f64 {
    loop {
        let x = match rng.below(4) {
            0 => rng.int() as f64,
            1 => (rng.next() >> rng.below(64)) as f64 / 8.0,
            2 => (rng.next() >> 11) as f64 / (1u64 << rng.below(63)) as f64,
            _ => f64::from_bits(rng.next()),
        };
        if x.is_finite() {
            return if rng.below(2) == 0 { x } else { -x };
        }
    }
}

/// `x` as an exact fraction.
fn exact(x: f64) -> (Int, Int) {
    let (bits, sign) = (x.abs().to_bits(), if x < 0.0 { -1 } else { 1 });
    let (exponent, fraction) = ((bits >> 52) as i32, i128::from(bits % (1 << 52)));
    let (size, power) = if exponent == 0 { (fraction, -1074) } else { (fraction + (1 << 52), exponent - 1075) };
    let two = Int::pow(2, power.unsigned_abs());
    let size = Int::new(sign * size);
    if power < 0 { (size, two) } else { (size.mul(&two), Int::new(1)) }
}

/// How far `x` is from `a / b`, as a fraction.
fn distance(x: f64, a: &Int, b: &Int) -> (Int, Int) {
    let (n, d) = exact(x);
    let apart = n.mul(b).sub(&a.mul(&d));
    (if apart.cmp(&Int::new(0)).is_lt() { apart.neg() } else { apart }, b.mul(&d))
}

fn nearer(x: &(Int, Int), y: &(Int, Int)) -> Ordering {
    x.0.mul(&y.1).cmp(&y.0.mul(&x.1))
}

/// Neither neighbour of `x` is nearer to `a / b`, and one as near is odd.
fn assert_nearest(x: f64, a: &Int, b: &Int) {
    let own = distance(x, a, b);
    for other in [x.next_up(), x.next_down()] {
        let order = nearer(&own, &distance(other, a, b));
        assert!(
            order.is_lt() || order.is_eq() && x.to_bits().is_multiple_of(2),
            "{x:e} for {a:?} / {b:?}, not {other:e}"
        );
    }
}

#[test]
fn there_is_one_nan_and_one_zero() {
    let odd = f64::from_bits(0xfff8_0000_dead_beef);
    assert!(odd.is_nan());
    assert_eq!((f(odd).get().to_bits(), f(f64::NAN).get().to_bits()), (0x7ff8 << 48, 0x7ff8 << 48));
    assert_eq!((f(odd), f(-0.0)), (f(f64::NAN), f(0.0)));
    assert_eq!(f(-0.0).get().to_bits(), 0);
}

#[test]
fn nan_comes_last_and_the_rest_by_value() {
    let sorted = [f64::NEG_INFINITY, f64::MIN, -1.0, -5e-324, 0.0, 5e-324, 1.0, f64::MAX, f64::INFINITY, f64::NAN];
    let mut xs = sorted.map(f);
    xs.reverse();
    xs.sort();
    assert_eq!(xs, sorted.map(f));
    let mut rng = Rng(10);
    for _ in 0..5_000 {
        let (x, y) = (finite(&mut rng), finite(&mut rng));
        let ((a, b), (c, d)) = (exact(x), exact(y));
        assert_eq!(f(x).cmp(&f(y)), a.mul(&d).cmp(&c.mul(&b)), "{x:e} {y:e}");
        assert_eq!(f(x) == f(y), f(x).cmp(&f(y)).is_eq());
        assert!(f(x) < f(f64::NAN));
    }
}

/// Bits from Python 3.15: `struct.pack('>d', a / b)`, which divides whole numbers correctly rounded.
#[test]
fn ratio_of_known_numbers() {
    let table = [
        (1, 3, 0x3fd5_5555_5555_5555),
        (2, 3, 0x3fe5_5555_5555_5555),
        (1, 10, 0x3fb9_9999_9999_999a),
        (70, 100, 0x3fe6_6666_6666_6666),
        (1000000000, 60000000000, 0x3f91_1111_1111_1111),
        (170141183460469231731687303715884105727, 1, 0x47e0_0000_0000_0000),
        (1, 170141183460469231731687303715884105727, 0x3800_0000_0000_0000),
        (170141183460469231731687303715884105727, 170141183460469231731687303715884105725, 0x3ff0_0000_0000_0000),
        (9007199254740993, 1, 0x4340_0000_0000_0000),
        (9007199254740995, 1, 0x4340_0000_0000_0002),
        (18014398509481986, 1, 0x4350_0000_0000_0000),
        (18014398509481986, 3, 0x4335_5555_5555_5556),
        (100000000000000000000000000000000000000, 7, 0x47a5_7ea8_3019_dd5d),
        (86400000000000, 7000000, 0x4167_8ac9_2492_4925),
        (5463, 20, 0x4071_1266_6666_6666),
        (1152921504606847104, 1, 0x43b0_0000_0000_0000),
        (1152921504606847105, 1, 0x43b0_0000_0000_0001),
        (1, 100000000000000000000000000000000000000, 0x380b_38fb_9daa_78e4),
    ];
    for (a, b, bits) in table {
        assert_eq!(F64::ratio(a, b).get().to_bits(), bits, "{a} / {b}");
        assert_eq!(F64::ratio(-a, b), f(-f64::from_bits(bits)));
    }
    let by_zero = [1, -1, 0, i128::MIN].map(|a| F64::ratio(a, 0));
    assert_eq!(by_zero, [f64::INFINITY, f64::NEG_INFINITY, f64::NAN, f64::NEG_INFINITY].map(f));
    assert_eq!((F64::ratio(0, -3), F64::ratio(i128::MIN, i128::MIN)), (f(0.0), f(1.0)));
}

#[test]
fn ratio_is_the_nearest_float() {
    let mut rng = Rng(11);
    for _ in 0..5_000 {
        let (a, b) = (rng.int(), rng.int());
        if b != 0 {
            let (n, d) = if b < 0 { (Int::new(a).neg(), Int::new(b).neg()) } else { (Int::new(a), Int::new(b)) };
            assert_nearest(F64::ratio(a, b).get(), &n, &d);
        }
        // Just around a half: 2^54 + 2 lies between two floats, the even one below.
        let (half, b) = ((1i128 << 54) + 2 + 4 * i128::from(rng.below(1 << 50)), i128::from(rng.below(1 << 40)) + 1);
        for off in [-1, 0, 1] {
            assert_nearest(F64::ratio(half * b + off, b).get(), &Int::new(half * b + off), &Int::new(b));
        }
    }
}

#[test]
fn the_exact_value_is_a_fraction_that_fits() {
    let most = 2f64.powi(127);
    assert_eq!(f(-most).exact(), Ok(Ratio::from(i128::MIN)));
    assert_eq!(f(most).exact(), Err(ArithError::TooLarge));
    assert_eq!(f(-0.75).exact(), Ratio::new(-3, 4));
}

#[test]
fn round_of_halves_edges_and_no_numbers() {
    let all = |x: f64| Rounding::ALL.map(|mode| f(x).round(mode));
    assert_eq!(all(2.5), [2, 3, 2, 3, 2, 3].map(Ok));
    assert_eq!(all(-2.5), [-3, -2, -2, -3, -2, -3].map(Ok));
    assert_eq!(all(0.49999999999999994), [0, 1, 0, 1, 0, 0].map(Ok));
    assert_eq!(all(-5e-324), [-1, 0, 0, -1, 0, 0].map(Ok));
    let odd = (1 << 51) + 1;
    assert_eq!(all(odd as f64 + 0.5), [odd, odd + 1, odd, odd + 1, odd + 1, odd + 1].map(Ok));
    assert_eq!(all(0.0), [Ok(0); 6]);
    let most = 2f64.powi(127);
    assert_eq!((all(-most), all(most)), ([Ok(i128::MIN); 6], [Err(ArithError::TooLarge); 6]));
    assert_eq!(all(most.next_down()), [Ok(i128::MAX - (1 << 74) + 1); 6]);
    assert_eq!(all(f64::MAX), [Err(ArithError::TooLarge); 6]);
    for x in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(all(x), [Err(ArithError::NotFinite); 6]);
    }
}

#[test]
fn round_is_the_rounding_of_the_definition() {
    let mut rng = Rng(12);
    for _ in 0..5_000 {
        let (x, mode) = (finite(&mut rng), rng.mode());
        let (a, b) = exact(x);
        let want = slow::round(&a, &b, mode).narrow().ok_or(ArithError::TooLarge);
        assert_eq!(f(x).round(mode), want, "{x:e} {mode:?}");
    }
}

/// `(a + b) + c` is not `a + (b + c)` for these, so each shape has its own sum.
#[test]
fn sum_has_the_shape_of_the_fixed_tree() {
    let xs = [0.1, 0.7, 1e16, -1e16, 0.3, 1e8, 3.3, -0.9, 1e-9].map(f);
    let [a, b, c, d, e, g, h, i, j] = xs.map(F64::get);
    let want = [
        0.0,
        a,
        a + b,
        (a + b) + c,
        (a + b) + (c + d),
        ((a + b) + (c + d)) + e,
        ((a + b) + (c + d)) + (e + g),
        ((a + b) + (c + d)) + ((e + g) + h),
        ((a + b) + (c + d)) + ((e + g) + (h + i)),
        (((a + b) + (c + d)) + ((e + g) + (h + i))) + j,
    ];
    for (n, want) in want.into_iter().enumerate() {
        assert_eq!(F64::sum(&xs[..n]), f(want), "{n} items");
    }
    assert_eq!(F64::sum(&[f(f64::INFINITY), f(f64::NEG_INFINITY)]), f(f64::NAN));
    // Summed in one line, ten tenths are 0.9999999999999999; so a wrong tree shows.
    assert_eq!(F64::sum(&[f(0.1); 10]).to_string(), "1.0");
}

/// The digits of these are the same in Node's engine family, Ruby, Python and C++; the layout is this language's.
#[test]
fn the_text_of_known_values() {
    let (two_49, two_50) = (2f64.powi(49), 2f64.powi(50));
    let table = [
        (0.0, "0.0"),
        (-0.0, "0.0"),
        (1.0, "1.0"),
        (-1.5, "-1.5"),
        (0.1, "0.1"),
        (0.1 + 0.2, "0.30000000000000004"),
        (1200.0, "1200.0"),
        (123456.789, "123456.789"),
        // Where the exponent begins, on both sides.
        (0.000001, "0.000001"),
        (0.0000012, "0.0000012"),
        (0.00000099, "9.9e-7"),
        (1e-7, "1e-7"),
        (1.5e-7, "1.5e-7"),
        (1e20, "100000000000000000000.0"),
        (123456789012345680000.0, "123456789012345680000.0"),
        (999999999999999900000.0, "999999999999999900000.0"),
        (1e21, "1e21"),
        (-1.5e300, "-1.5e300"),
        (1e23, "1e23"),
        // Two decimals equally near: the even one.
        (two_50 + 0.25, "1125899906842624.2"),
        (two_50 + 0.75, "1125899906842624.8"),
        (two_49 + 0.125, "562949953421312.1"),
        (-two_50 - 1.25, "-1125899906842625.2"),
        // But at a power of two the even one may belong to the value below.
        (2f64.powi(-24), "5.960464477539063e-8"),
        (9007199254740992.0, "9007199254740992.0"),
        // The ends.
        (5e-324, "5e-324"),
        (2.225073858507201e-308, "2.225073858507201e-308"),
        (f64::MIN_POSITIVE, "2.2250738585072014e-308"),
        (f64::MAX, "1.7976931348623157e308"),
        (f64::INFINITY, "inf"),
        (f64::NEG_INFINITY, "-inf"),
        (f64::NAN, "nan"),
    ];
    for (x, text) in table {
        assert_eq!(f(x).to_string(), text);
        assert_eq!(F64::parse(text), Some(f(x)), "{text}");
    }
}

#[test]
fn a_text_that_is_not_the_one_of_its_value_is_no_float() {
    let others = [
        "",
        "1",
        "1.",
        ".5",
        "1.50",
        "01.5",
        "+1.5",
        "-0.0",
        "1e+21",
        "1.0e21",
        "1E21",
        "1e021",
        "0.0000001",
        "1e5",
        "NaN",
        "-nan",
        "Inf",
        "infinity",
        "1e400",
        "1e-400",
        " 1.0",
        "1_0.0",
        "0x1p3",
        "1125899906842624.3",
        "0.30000000000000001",
    ];
    for text in others {
        assert_eq!(F64::parse(text), None, "{text}");
    }
}

/// Reads back to the same bits, and is the shortest, then the nearest, then the even decimal that does.
#[test]
fn a_text_is_the_first_decimal_that_reads_back() {
    let mut rng = Rng(13);
    // Powers of two: the next value below is nearer than the one above.
    let powers = (-70..130).chain([-1022, -1021, -300, 300, 1023]).map(|n| 2f64.powi(n)).chain([5e-324, 1e-323]);
    let random: Vec<f64> = (0..600).map(|_| finite(&mut rng).abs()).filter(|x| *x != 0.0).collect();
    for x in powers.chain(random) {
        let text = f(x).to_string();
        assert_eq!(F64::parse(&text).map(|y| y.get().to_bits()), Some(x.to_bits()), "{x:e}");
        assert_eq!(Num::parse(&text).and_then(|n| Ok(n.float()?)), Ok(f(x)), "{text} is a literal");
        assert_eq!(f(-x).to_string(), format!("-{text}"));
        assert_eq!(digits(&text), shortest(x), "{x:e}");
    }
}

/// `120.0` and `1.2e2` are `12`.
fn digits(text: &str) -> String {
    let number = text.split_once('e').map_or(text, |(number, _)| number).replace('.', "");
    number.trim_start_matches('0').trim_end_matches('0').to_string()
}

fn shortest(x: f64) -> String {
    let (a, b) = exact(x);
    let top = x.log10().floor() as i32 + 1;
    for places in -top - 1..=-top + 18 {
        // x * 10^places, and the whole numbers around it.
        let tens = Int::pow(10, places.unsigned_abs());
        let (a, b) = if places < 0 { (a.clone(), b.mul(&tens)) } else { (a.mul(&tens), b.clone()) };
        let below = a.div_floor(&b).0.narrow().unwrap();
        let mut back = Vec::from([below, below + 1]);
        back.retain(|n| format!("{n}e{}", -places).parse() == Ok(x));
        let apart = |n: i128| {
            let apart = Int::new(n).mul(&b).sub(&a);
            if n == below { apart.neg() } else { apart }
        };
        back.sort_by(|m, n| apart(*m).cmp(&apart(*n)).then((m % 2).cmp(&(n % 2))));
        if let Some(best) = back.first() {
            return best.to_string().trim_end_matches('0').to_string();
        }
    }
    String::new()
}
