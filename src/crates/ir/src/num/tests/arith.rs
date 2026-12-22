use super::*;
use Rounding::{Away, Ceil, Floor, HalfAway, HalfEven, Trunc};

const MIN: i128 = i128::MIN;
const MAX: i128 = i128::MAX;

/// The table of `docs/idea/28-standard-library.md`'s six words on halves, quarters and both signs.
#[test]
fn each_rounding_on_halves_and_negatives() {
    let want = [
        // a / b      floor ceil trunc away half_even half_away
        ((5, 2), [2, 3, 2, 3, 2, 3]),
        ((-5, 2), [-3, -2, -2, -3, -2, -3]),
        ((5, -2), [-3, -2, -2, -3, -2, -3]),
        ((-5, -2), [2, 3, 2, 3, 2, 3]),
        ((7, 2), [3, 4, 3, 4, 4, 4]),
        ((-7, 2), [-4, -3, -3, -4, -4, -4]),
        ((1, 2), [0, 1, 0, 1, 0, 1]),
        ((-1, 2), [-1, 0, 0, -1, 0, -1]),
        ((9, 4), [2, 3, 2, 3, 2, 2]),
        ((-9, 4), [-3, -2, -2, -3, -2, -2]),
        ((11, 4), [2, 3, 2, 3, 3, 3]),
        ((-11, 4), [-3, -2, -2, -3, -3, -3]),
        ((6, 2), [3; 6]),
        ((-6, 2), [-3; 6]),
        ((0, -7), [0; 6]),
    ];
    for ((a, b), want) in want {
        assert_eq!([Floor, Ceil, Trunc, Away, HalfEven, HalfAway].map(|mode| mode.div(a, b)), want.map(Ok), "{a}/{b}");
    }
}

#[test]
fn rounding_at_the_ends_of_128_bits() {
    for mode in Rounding::ALL {
        assert_eq!(mode.div(MIN, -1), Err(ArithError::TooLarge));
        assert_eq!(mode.div(MIN, 1), Ok(MIN));
        assert_eq!(mode.div(MIN, MIN), Ok(1));
        assert_eq!(mode.div(MAX, -1), Ok(-MAX));
        assert_eq!(mode.div(3, 0), Err(ArithError::DivByZero));
        assert_eq!(mode.div(0, 0), Err(ArithError::DivByZero));
    }
    // A half of 2^127: the size is a half of nothing else.
    assert_eq!([Floor, Ceil, Trunc, Away, HalfEven, HalfAway].map(|m| m.div(MIN + 1, 2)).map(Result::unwrap), {
        let low = MIN / 2;
        [low, low + 1, low + 1, low, low, low]
    });
    assert_eq!((HalfEven.div(MAX, MIN), HalfAway.div(1, MIN), Away.div(1, MIN)), (Ok(-1), Ok(0), Ok(-1)));
}

#[test]
fn the_tags_are_the_order_of_the_words() {
    let all = (0..6).map(Rounding::of_tag).collect::<Option<Vec<_>>>().unwrap();
    assert_eq!(all, [Floor, Ceil, Trunc, Away, HalfEven, HalfAway]);
    assert_eq!((Rounding::of_tag(6), Rounding::of_tag(u32::MAX)), (None, None));
}

#[test]
fn div_is_the_rounding_of_the_definition() {
    for a in -40..=40 {
        for b in (-12..=12).filter(|b| *b != 0) {
            for mode in Rounding::ALL {
                assert_eq!(mode.div(a, b), slow_div(a, b, mode), "{a}/{b} {mode:?}");
            }
        }
    }
    let mut rng = Rng(1);
    for _ in 0..5_000 {
        let (a, b, mode) = (rng.int(), rng.int(), rng.mode());
        if b != 0 {
            assert_eq!(mode.div(a, b), slow_div(a, b, mode), "{a}/{b} {mode:?}");
        }
    }
}

fn slow_div(a: i128, b: i128, mode: Rounding) -> Result<i128, ArithError> {
    let (a, b) = if b < 0 { (Int::new(a).neg(), Int::new(b).neg()) } else { (Int::new(a), Int::new(b)) };
    slow::round(&a, &b, mode).narrow().ok_or(ArithError::TooLarge)
}

#[test]
fn a_ratio_is_reduced_whatever_it_is_made_of() {
    let new = |a, b| parts(Ratio::new(a, b));
    assert_eq!((new(6, -4), new(0, -5), new(MIN, MIN)), (Ok((-3, 2)), Ok((0, 1)), Ok((1, 1))));
    assert_eq!((new(MIN, 1), new(1, MAX)), (Ok((MIN, 1)), Ok((1, MAX))));
    assert_eq!((new(1, 0), new(0, 0)), (Err(ArithError::DivByZero), Err(ArithError::DivByZero)));
    // 2^127 is one past the largest denominator, and numerator.
    assert_eq!((new(1, MIN), new(MIN, -1)), (Err(ArithError::TooLarge), Err(ArithError::TooLarge)));
    assert_eq!((new(2, MIN), new(MIN, -2)), (Ok((-1, 1 << 126)), Ok((1 << 126, 1))));
}

/// The answer wherever there is one, and a refusal nowhere else: steps in between never overflow.
#[test]
fn arithmetic_is_exact_or_refused() {
    let mut rng = Rng(2);
    let (mut fits, mut refused) = (0, 0);
    for _ in 0..1_000 {
        let (x, y) = (rng.ratio(), rng.ratio());
        let [a, b, c, d] = [x.num(), x.den(), y.num(), y.den()].map(Int::new);
        let (ad, cb, bd) = (a.mul(&d), c.mul(&b), b.mul(&d));
        let mut same = |name: &str, got: Result<Ratio, ArithError>, want| {
            assert_eq!(parts(got), want, "{x:?} {name} {y:?}");
            *(if got.is_ok() { &mut fits } else { &mut refused }) += 1;
        };
        same("+", x.add(y), slow_ratio(&ad.add(&cb), &bd));
        same("-", x.sub(y), slow_ratio(&ad.sub(&cb), &bd));
        same("*", x.mul(y), slow_ratio(&a.mul(&c), &bd));
        if y.num() != 0 {
            same("/", x.div(y), slow_ratio(&ad, &b.mul(&c)));
        }
        assert_eq!(x.cmp(&y), ad.cmp(&cb), "{x:?} against {y:?}");
        assert_eq!(x == y, x.cmp(&y).is_eq());
    }
    assert!(fits > 500 && refused > 500, "{fits} fit, {refused} do not");
    assert_eq!(Ratio::ONE.div(Ratio::ZERO), Err(ArithError::DivByZero));
}

#[test]
fn what_fits_is_found_though_its_steps_do_not() {
    let r = |a, b| Ratio::new(a, b).unwrap();
    let big = 10i128.pow(38);
    assert_eq!(r(1, big).add(r(1, big - 1)), Err(ArithError::TooLarge));
    assert_eq!(r(1, big).sub(r(1, big)), Ok(Ratio::ZERO));
    assert_eq!(r(MAX, 2).add(r(MAX, 2)), Ok(Ratio::from(MAX)));
    assert_eq!(r(MIN, 3).sub(r(MIN, 3)), Ok(Ratio::ZERO));
    assert_eq!(Ratio::ZERO.sub(Ratio::from(MIN)), Err(ArithError::TooLarge));
    assert_eq!(Ratio::from(-1).sub(Ratio::from(MIN)), Ok(Ratio::from(MAX)));
    assert_eq!(r(MAX, big).mul(r(big, MAX)), Ok(Ratio::ONE));
    assert_eq!(r(MAX, big).div(r(MAX, big)), Ok(Ratio::ONE));
}

/// Sums and products of fractions in lowest terms that fit do so in any order; where a step does not, there is no claim.
#[test]
fn the_laws_of_a_ring() {
    let mut rng = Rng(3);
    let mut held = [0; 3];
    for _ in 0..20_000 {
        let (a, b, c) = (rng.ratio(), rng.ratio(), rng.ratio());
        assert_eq!((a.add(b), a.mul(b)), (b.add(a), b.mul(a)));
        assert_eq!((a.add(Ratio::ZERO), a.mul(Ratio::ONE), a.mul(Ratio::ZERO)), (Ok(a), Ok(a), Ok(Ratio::ZERO)));
        assert_eq!(a.sub(a), Ok(Ratio::ZERO));
        let laws = [
            (a.add(b).and_then(|x| x.add(c)), b.add(c).and_then(|x| a.add(x))),
            (a.mul(b).and_then(|x| x.mul(c)), b.mul(c).and_then(|x| a.mul(x))),
            (b.add(c).and_then(|x| a.mul(x)), a.mul(b).and_then(|x| x.add(a.mul(c)?))),
        ];
        for (held, (left, right)) in held.iter_mut().zip(laws) {
            if let (Ok(left), Ok(right)) = (left, right) {
                assert_eq!(left, right, "{a:?} {b:?} {c:?}");
                *held += 1;
            }
        }
        if let (Ok(sum), false) = (a.add(b), b == Ratio::ZERO) {
            assert_eq!(sum.sub(b), Ok(a));
            assert_eq!(a.div(b).and_then(|x| x.mul(b)).unwrap_or(a), a);
        }
        assert_eq!(a.cmp(&b), b.cmp(&a).reverse());
        assert!(!(a <= b && b <= c) || a <= c);
    }
    assert!(held.iter().all(|n| *n > 500), "{held:?}");
}

/// The powers of a fraction in lowest terms are in lowest terms.
#[test]
fn a_power_is_the_product_of_its_factors() {
    let mut rng = Rng(4);
    let mut bases: Vec<Ratio> = (0..100).map(|_| rng.ratio()).collect();
    bases.extend([(-2, 1), (2, 1), (1, 2), (-1, 1), (0, 1), (-3, 7)].map(|(a, b)| Ratio::new(a, b).unwrap()));
    for x in bases {
        let (mut num, mut den) = (Int::new(1), Int::new(1));
        for n in 0..130 {
            let want = num.narrow().zip(den.narrow()).ok_or(ArithError::TooLarge);
            assert_eq!(parts(x.pow(n)), want, "{x:?}^{n}");
            (num, den) = (num.mul(&Int::new(x.num())), den.mul(&Int::new(x.den())));
        }
    }
    assert_eq!(Ratio::from(-2).pow(127), Ok(Ratio::from(MIN)));
    assert_eq!(Ratio::from(-1).pow(u128::MAX), Ok(Ratio::from(-1)));
}

#[test]
fn round_gives_units_of_the_last_digit() {
    let x = Ratio::new(-19_995, 1_000).unwrap();
    assert_eq!(
        [Floor, Ceil, Trunc, Away, HalfEven, HalfAway].map(|m| x.round(2, m).unwrap()),
        [-2000, -1999, -1999, -2000, -2000, -2000]
    );
    assert_eq!((x.exactly(3), x.exactly(2), x.exactly(4)), (Ok(-19_995), Err(ArithError::Inexact), Ok(-199_950)));
    let third = Ratio::new(1, 3).unwrap();
    assert_eq!(third.round(38, HalfEven), Ok(33_333_333_333_333_333_333_333_333_333_333_333_333));
    assert_eq!(
        (third.round(39, HalfEven), third.round(u32::MAX, Floor)),
        (Err(ArithError::TooLarge), Err(ArithError::TooLarge))
    );
    assert_eq!(Ratio::ZERO.round(u32::MAX, Away), Ok(0));
    // Between 2^128 - 1 and 2^128: up is past what the unsigned size holds, too.
    let edge = Ratio::new(30625413022884461711703714668859139031, 9).unwrap();
    assert_eq!(Rounding::ALL.map(|m| edge.round(2, m)), [Err(ArithError::TooLarge); 6]);
}

#[test]
fn round_is_the_rounding_of_the_definition() {
    let mut rng = Rng(5);
    let mut fits = 0;
    for _ in 0..5_000 {
        let (x, scale, mode) = (rng.ratio(), rng.below(90) as u32 * rng.below(2) as u32, rng.mode());
        let top = Int::new(x.num()).mul(&Int::pow(10, scale));
        let want = slow::round(&top, &Int::new(x.den()), mode).narrow().ok_or(ArithError::TooLarge);
        assert_eq!(x.round(scale, mode), want, "{x:?} at {scale} {mode:?}");
        if let Ok(n) = want {
            let exact = top.div_floor(&Int::new(x.den())).1.is_zero();
            assert_eq!(x.exactly(scale), if exact { Ok(n) } else { Err(ArithError::Inexact) });
            fits += 1;
        }
    }
    assert!(fits > 2_000, "{fits} fit");
}

#[test]
fn words_wrap_as_the_machine_does() {
    let table = [
        (Word::U8, "u8", 0, 255),
        (Word::U16, "u16", 0, 65_535),
        (Word::U32, "u32", 0, i128::from(u32::MAX)),
        (Word::U64, "u64", 0, i128::from(u64::MAX)),
        (Word::I8, "i8", -128, 127),
        (Word::I16, "i16", -32_768, 32_767),
        (Word::I32, "i32", i128::from(i32::MIN), i128::from(i32::MAX)),
        (Word::I64, "i64", i128::from(i64::MIN), i128::from(i64::MAX)),
    ];
    assert_eq!(Word::ALL.map(|w| (w, w.name(), w.min(), w.max())), table);
    assert_eq!(Word::U8.wrap(300), 44);
    assert_eq!((Word::I8.wrap(128), Word::I8.wrap(-129), Word::U64.wrap(-1)), (-128, 127, i128::from(u64::MAX)));
    let mut rng = Rng(6);
    for word in Word::ALL {
        assert_eq!(Word::named(word.name()), Some(word));
        for _ in 0..500 {
            let n = rng.int();
            let wrapped = word.wrap(n);
            assert!((word.min()..=word.max()).contains(&wrapped), "{n} as {word:?} is {wrapped}");
            // The same number, give or take some times 2^bits.
            let apart = Int::new(n).sub(&Int::new(wrapped));
            assert!(apart.div_floor(&Int::pow(2, word.bits())).1.is_zero(), "{n} as {word:?} is {wrapped}");
        }
    }
    assert_eq!((Word::named("u128"), Word::named("U8"), Word::named("")), (None, None, None));
}
