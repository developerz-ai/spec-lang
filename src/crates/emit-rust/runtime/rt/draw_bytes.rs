//! Draws of `Bytes`, of `Bytes[1..=16]`, and of how many a layout counts.

use super::bytes::Bytes;
use super::draw::Draw;
use super::program::Program;

/// As many as a collection has items: all 0, all 255, or any.
pub fn any<P: Program>(draw: &mut Draw<'_, P>) -> Bytes {
    let size = draw.open();
    draw.close();
    let alike = match draw.rng.below(8) {
        0 => Some(0),
        1 => Some(u8::MAX),
        _ => None,
    };
    Bytes((0..size).map(|_| alike.unwrap_or_else(|| byte(draw))).collect())
}

/// How many there are of what a field of a layout counts, `each` so large, where `left` bytes have room for them. Takes
/// theirs away.
pub fn counted<P: Program>(draw: &mut Draw<'_, P>, left: &mut u64, each: u64, most: u64) -> u64 {
    let size = draw.open();
    draw.close();
    let n = size.min(left.checked_div(each).unwrap_or(u64::MAX)).min(most);
    *left = left.saturating_sub(n.saturating_mul(each));
    n
}

/// `b` with a size in `lo..=hi`: cut, or it goes on with one to eight bytes over and over.
pub fn sized<P: Program>(draw: &mut Draw<'_, P>, b: &Bytes, lo: u64, hi: u64) -> Bytes {
    let size = draw.fitted(b.0.len() as u64, lo, hi);
    let size = usize::try_from(size).unwrap_or(usize::MAX);
    if size <= b.0.len() {
        return Bytes(b.0[..size].to_vec());
    }
    let n = 1 + draw.rng.below(8);
    let more: Vec<u8> = (0..n).map(|_| byte(draw)).collect();
    Bytes(b.0.iter().chain(more.iter().cycle()).take(size).copied().collect())
}

fn byte<P: Program>(draw: &mut Draw<'_, P>) -> u8 {
    u8::try_from(draw.rng.below(256)).unwrap_or(0)
}
