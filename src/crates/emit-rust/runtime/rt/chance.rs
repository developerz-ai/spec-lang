//! What a rule or a task takes from chance. In a check the world holds the seed, so the same calls take the same again; in
//! an app a number or a token is the system's.

use super::id::Id;
use super::rng::Rng;
use super::token::Token;
use super::world::{Counters, Waits};
use super::{Int, R, Range, stop};
use std::fs::File;
use std::io::Read;

const HALF: Int = 1 << 32;

/// `Id.fresh()`: no two of a world are equal, and none is small.
pub fn id<P: Waits>(m: &mut P) -> R<Id> {
    let counters = m.counters();
    let n = counters.ids;
    if n >= HALF {
        return Err(stop("E-RUNTIME", "2^32 fresh ids were taken"));
    }
    m.set_counters(Counters { ids: n + 1, ..counters });
    let low = counters.seed & (HALF - 1);
    Ok(Id(HALF + (((n ^ low) * 0x9E37_79B1) & (HALF - 1))))
}

/// `random.int(range)`.
pub fn int<P: Waits>(m: &mut P, range: Range) -> R<Int> {
    let last = if range.inclusive { Some(range.hi) } else { range.hi.checked_sub(1) };
    let Some(last) = last.filter(|last| range.lo <= *last) else {
        return Err(stop("E-CLAIM", "a number of an empty range"));
    };
    let word = two_words(m)?;
    // The span of all of `Int` is one more than a `u128` holds.
    let word = last.abs_diff(range.lo).checked_add(1).map_or(word, |span| word % span);
    Ok(range.lo.wrapping_add_unsigned(word))
}

/// `random.token()`.
pub fn token<P: Waits>(m: &mut P) -> R<Token> {
    Ok(Token(format!("{:032x}", two_words(m)?)))
}

fn two_words<P: Waits>(m: &mut P) -> R<u128> {
    let high = u128::from(word(m)?);
    Ok(high << 64 | u128::from(word(m)?))
}

fn word<P: Waits>(m: &mut P) -> R<u64> {
    if m.between().is_app {
        return system_word();
    }
    let counters = m.counters();
    // Whoever sets it gives 64 bits.
    let mut rng = Rng::new(u64::try_from(counters.words).unwrap_or(0));
    let word = rng.next_u64();
    m.set_counters(Counters { words: rng.state().into(), ..counters });
    Ok(word)
}

/// 64 bits that nobody can foresee.
pub fn system_word() -> R<u64> {
    let mut bytes = [0; 8];
    let read = File::open("/dev/urandom").and_then(|mut chance| chance.read_exact(&mut bytes));
    read.map_err(|e| stop("E-RUNTIME", format!("the system gives nothing by chance: {e}")))?;
    Ok(u64::from_ne_bytes(bytes))
}
