//! Integers of a fixed width are Rust's own, `u8` to `i64`: `+ - *` of the language wrap, so they are `wrapping_add`
//! and its like. Here is what Rust has under no name.

use super::data::{AsData, Data};
use super::{Int, R, Show, stop};

/// `u8(n)`: `n` fits, or the claim is broken.
pub fn fit<W: TryFrom<Int>>(n: Int) -> R<W> {
    W::try_from(n).map_err(|_| stop("E-CLAIM", format!("a number that does not fit in {}", std::any::type_name::<W>())))
}

/// How many bits a word of `width` is moved by; none or as many as it has stops `E-CLAIM`.
pub fn shift(by: Int, width: u32) -> R<u32> {
    let by = u32::try_from(by).ok().filter(|by| *by < width);
    by.ok_or_else(|| stop("E-CLAIM", format!("a word of {width} bits is moved by 0 to {}", width - 1)))
}

/// The low bits of the exact `a^n`; a negative `n` stops `E-CLAIM`.
pub fn pow(a: Int, n: Int) -> R<Int> {
    if n < 0 {
        return Err(stop("E-CLAIM", "`^` with a negative exponent"));
    }
    let (mut left, mut square, mut power) = (n, a, 1);
    while left > 0 {
        if left % 2 == 1 {
            power = square.wrapping_mul(power);
        }
        square = square.wrapping_mul(square);
        left /= 2;
    }
    Ok(power)
}

macro_rules! value {
    ($($word:ident)+) => {
        $(impl Show for $word {
            fn show(&self) -> String {
                format!("{self}{}", stringify!($word))
            }
        }

        impl AsData for $word {
            fn to_data(&self) -> Data {
                Data::Int(Int::from(*self))
            }
            fn from_data(d: &Data) -> Option<Self> {
                if let Data::Int(n) = d { Self::try_from(*n).ok() } else { None }
            }
        })+
    };
}

value!(u8 u16 u32 u64 i8 i16 i32 i64);
