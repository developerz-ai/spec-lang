//! The host of an address: a name, or an address of the network in one of its two versions.

use super::{NoAddress, escape, escaped, wrong};
use std::fmt::Write;

/// `is_special`: of `https:` and its like, whose hosts are names of the network. Any other scheme has names of its own.
pub fn read(text: &str, is_special: bool) -> Result<String, NoAddress> {
    if let Some(inside) = text.strip_prefix('[') {
        let six = inside.strip_suffix(']').and_then(six);
        return six.map_or_else(|| wrong(format!("`{text}` is no address of IP version 6")), |a| Ok(six_text(a)));
    }
    let never = |c: char| matches!(c, '\0' | '\t' | '\n' | '\r' | ' ') || "#/:<>?@[\\]^|".contains(c);
    let no = |c: char| wrong(format!("no host has a {c:?} in it"));
    if !is_special {
        return text.chars().find(|c| never(*c)).map_or_else(|| Ok(escape(text, escaped::OPAQUE)), no);
    }
    let name = decoded(text);
    if !name.is_ascii() || name.split('.').any(|label| label.to_ascii_lowercase().starts_with("xn--")) {
        return Err(NoAddress::Unicode);
    }
    if name.is_empty() {
        return wrong("it has no host");
    }
    if let Some(c) = name.chars().find(|c| never(*c) || c.is_ascii_control() || *c == '%') {
        return no(c);
    }
    let name = name.to_ascii_lowercase();
    if !ends_in_a_number(&name) {
        return Ok(name);
    }
    match four(&name) {
        Some(n) => Ok(n.to_be_bytes().map(|b| b.to_string()).join(".")),
        None => wrong(format!("`{name}` ends in a number and is no address of IP version 4")),
    }
}

/// `%41` as `A`.
fn decoded(text: &str) -> String {
    let digit = |b: Option<&u8>| b.and_then(|b| char::from(*b).to_digit(16)).and_then(|d| u8::try_from(d).ok());
    let bytes = text.as_bytes();
    let (mut out, mut i) = (Vec::new(), 0);
    while let Some(b) = bytes.get(i) {
        match (b, digit(bytes.get(i + 1)), digit(bytes.get(i + 2))) {
            (b'%', Some(high), Some(low)) => {
                out.push(high << 4 | low);
                i += 3;
            }
            _ => {
                out.push(*b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn ends_in_a_number(name: &str) -> bool {
    let name = name.strip_suffix('.').unwrap_or(name);
    let last = name.rsplit('.').next().unwrap_or(name);
    !last.is_empty() && last.bytes().all(|b| b.is_ascii_digit()) || number(last).is_some()
}

/// `10`, `0x0a` and `012` are one number. One of more than 64 bits is the greatest: it is too large for any place.
fn number(text: &str) -> Option<u64> {
    let (digits, base) = match text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        Some(digits) => (digits, 16),
        None if text.len() > 1 && text.starts_with('0') => (&text[1..], 8),
        None if text.is_empty() => return None,
        None => (text, 10),
    };
    let all = digits.chars().map(|c| c.to_digit(base)).collect::<Option<Vec<u32>>>()?;
    Some(all.into_iter().fold(0, |n: u64, d| n.saturating_mul(base.into()).saturating_add(d.into())))
}

/// `127.0.0.1`, and `127.1`, whose last number fills the places that are not written.
fn four(name: &str) -> Option<u32> {
    let parts = name.strip_suffix('.').unwrap_or(name).split('.').map(number).collect::<Option<Vec<u64>>>()?;
    let (last, first) = parts.split_last()?;
    let free = 4_u32.checked_sub(u32::try_from(first.len()).ok()?).filter(|n| *n > 0)?;
    if first.iter().any(|n| *n > 255) || *last >= 1 << (8 * free) {
        return None;
    }
    let high = first.iter().zip([24, 16, 8]).map(|(n, by)| n << by).sum::<u64>();
    u32::try_from(high + last).ok()
}

/// Eight pieces of 16 bits, `1:2::7:127.0.0.1`: `::` is as many zeros as are missing.
fn six(text: &str) -> Option<[u16; 8]> {
    let pieces = |text: &str, may_end: bool| {
        let mut out = Vec::new();
        let mut parts = text.split(':').peekable();
        while let Some(part) = parts.next() {
            if may_end && parts.peek().is_none() && part.contains('.') {
                let mut bytes = Vec::new();
                for n in part.split('.') {
                    let is_plain = n == "0" || !n.starts_with('0') && n.bytes().all(|b| b.is_ascii_digit());
                    bytes.push(n.parse::<u8>().ok().filter(|_| is_plain)?);
                }
                let [a, b, c, d] = bytes[..] else { return None };
                out.extend([u16::from_be_bytes([a, b]), u16::from_be_bytes([c, d])]);
            } else {
                let is_piece = (1..=4).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_hexdigit());
                out.push(u16::from_str_radix(part, 16).ok().filter(|_| is_piece)?);
            }
        }
        Some(out)
    };
    let side = |text: &str, may_end| if text.is_empty() { Some(Vec::new()) } else { pieces(text, may_end) };
    let Some((before, after)) = text.split_once("::") else { return pieces(text, true)?.try_into().ok() };
    let (before, after) = (side(before, false)?, side(after, true)?);
    let missing = 8_usize.checked_sub(before.len() + after.len()).filter(|n| *n > 0)?;
    [before, vec![0; missing], after].concat().try_into().ok()
}

/// In hexadecimal, the first of the longest runs of zeros as `::`.
fn six_text(pieces: [u16; 8]) -> String {
    let run = |at: usize| pieces[at..].iter().take_while(|n| **n == 0).count();
    let longest = (0..8).rev().max_by_key(|at| run(*at)).filter(|at| run(*at) > 1);
    let mut out = String::from("[");
    let mut at = 0;
    while at < 8 {
        if Some(at) == longest {
            out.push_str(if at == 0 { "::" } else { ":" });
            at += run(at);
        } else {
            let _ = write!(out, "{:x}{}", pieces[at], if at < 7 { ":" } else { "" });
            at += 1;
        }
    }
    out + "]"
}
