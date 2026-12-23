//! Places in a text. The toolchain counts bytes; an editor counts lines and, in a line, UTF-16 units.

use spec_lang_wire::{Json, Object};

/// The byte a position of the protocol names. One behind the end of its line is that end.
pub(crate) fn offset(text: &str, position: &Json) -> Option<u32> {
    let number = |key: &str| usize::try_from(position.get(key)?.as_int()?).ok();
    let (line, unit) = (number("line")?, number("character")?);
    let mut lines = text.split_inclusive('\n');
    let start: usize = lines.by_ref().take(line).map(str::len).sum();
    let line = lines.next().unwrap_or("").trim_end_matches(['\n', '\r']);
    let mut units = 0;
    let before = line.chars().take_while(|c| {
        units += c.len_utf16();
        units <= unit
    });
    u32::try_from(start + before.map(char::len_utf8).sum::<usize>()).ok()
}

pub(crate) fn position(text: &str, offset: u32) -> Object {
    let before = text.get(..offset as usize).unwrap_or(text);
    let line = before.matches('\n').count();
    let start = before.rfind('\n').map_or(0, |i| i + 1);
    Object::new().set("line", line).set("character", before[start..].encode_utf16().count())
}

pub(crate) fn range(text: &str, lo: u32, hi: u32) -> Object {
    Object::new().set("start", position(text, lo)).set("end", position(text, hi))
}

/// The one replacement that makes `new` of `old`: what is between the parts they begin and end with alike.
pub(crate) fn change(old: &str, new: &str) -> Option<Object> {
    if old == new {
        return None;
    }
    let Same { head, tail } = Same::of(old, new);
    let (lo, hi) = (u32::try_from(head).ok()?, u32::try_from(old.len() - tail).ok()?);
    Some(edit(old, lo, hi, &new[head..new.len() - tail]))
}

pub(crate) fn edit(text: &str, lo: u32, hi: u32, new: &str) -> Object {
    Object::new().set("range", range(text, lo, hi)).set("newText", new)
}

/// How many bytes two texts have alike at both ends.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Same {
    head: usize,
    tail: usize,
}

impl Same {
    pub(crate) fn of(a: &str, b: &str) -> Same {
        let both = |x: &mut dyn Iterator<Item = (char, char)>| -> usize {
            x.take_while(|(x, y)| x == y).map(|(x, _)| x.len_utf8()).sum()
        };
        let head = both(&mut a.chars().zip(b.chars()));
        let tail = both(&mut a[head..].chars().rev().zip(b[head..].chars().rev()));
        Same { head, tail }
    }

    /// The byte of `to` at a byte of `from`, the two texts this is of in either order; `None` where they differ.
    pub(crate) fn moved(self, offset: u32, from: &str, to: &str) -> Option<u32> {
        let i = offset as usize;
        if i <= self.head {
            return Some(offset);
        }
        let behind = from.len().checked_sub(i).filter(|behind| *behind <= self.tail)?;
        u32::try_from(to.len() - behind).ok()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn a_place_is_the_same_both_ways() {
        let text = "let ü = 1;\n\"😀\" x\r\nlast";
        for (i, _) in text.char_indices().filter(|(_, c)| *c != '\n' && *c != '\r') {
            let at = position(text, i as u32);
            assert_eq!(offset(text, &at.clone().into()), Some(i as u32), "{at:?}");
        }
        let at = |line: u32, character: u32| Json::from(Object::new().set("line", line).set("character", character));
        assert_eq!(position(text, text.find('x').unwrap() as u32), Object::new().set("line", 1).set("character", 5));
        // Behind the end of a line, and of the text; inside a pair of units.
        assert_eq!(offset(text, &at(1, 99)), Some(text.find('\r').unwrap() as u32));
        assert_eq!(offset(text, &at(9, 0)), Some(text.len() as u32));
        assert_eq!(offset(text, &at(1, 2)), Some(text.find('😀').unwrap() as u32));
    }

    #[test]
    fn a_change_is_as_small_as_one_can_be() {
        let changed = change("a b c\n", "a x c\n").unwrap();
        assert_eq!(changed, edit("a b c\n", 2, 3, "x"));
        assert_eq!(change("a", "a"), None);
        assert_eq!(change("aa", "aaa").unwrap(), edit("aa", 2, 2, "a"));
    }

    #[test]
    fn a_place_outside_a_change_moves_with_the_text() {
        let (old, new) = ("fn a; fn b;", "fn a; fn new; fn b;");
        let same = Same::of(old, new);
        assert_eq!(same.moved(3, old, new), Some(3));
        assert_eq!(same.moved(10, old, new), Some(18));
        assert_eq!(same.moved(18, new, old), Some(10));
        assert_eq!(same.moved(11, new, old), None);
    }
}
