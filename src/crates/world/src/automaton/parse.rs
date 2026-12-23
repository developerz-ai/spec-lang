//! The core dialect of patterns, read into a tree.

use super::{PatternError, strange};
use std::ops::Range;

/// Code points, as ranges that ascend and do not touch.
pub(super) type Set = Vec<(u32, u32)>;

#[derive(Clone, Debug)]
pub(super) enum Node {
    /// One code point of the set.
    One(Set),
    /// One after another; none is the empty text.
    All(Vec<Node>),
    Any(Vec<Node>),
    /// At least `min` times, at most `max` where there is one.
    Repeat {
        of: Box<Node>,
        min: u32,
        max: Option<u32>,
        /// Where it is written, with what it repeats.
        at: Range<usize>,
    },
}

/// The deepest groups may nest.
const DEEPEST: u32 = 200;

/// The most one `{m,n}` may ask for.
const MOST_TIMES: u32 = 1000;

const LAST: u32 = char::MAX as u32;

/// Between them no character is.
const SURROGATES: (u32, u32) = (0xD800, 0xDFFF);

pub(super) fn parse(pattern: &str) -> Result<Node, PatternError> {
    let mut p = Parser { text: pattern, at: 0, deep: 0 };
    let node = p.any()?;
    match p.peek() {
        None => Ok(node),
        Some(_) => Err(p.wrong(p.at..p.at + 1, "a `)` that closes nothing")),
    }
}

/// Ascending, and joined where they touch.
pub(super) fn normal(mut ranges: Set) -> Set {
    ranges.sort_unstable();
    let mut out: Set = Vec::new();
    for (lo, hi) in ranges {
        match out.last_mut() {
            Some((_, last)) if lo <= last.saturating_add(1) => *last = hi.max(*last),
            _ => out.push((lo, hi)),
        }
    }
    out
}

/// Every character that is not in the set.
pub(super) fn others(set: Set) -> Set {
    let mut taken = set;
    taken.push(SURROGATES);
    let mut out = Vec::new();
    let mut from = 0;
    for (lo, hi) in normal(taken) {
        if from < lo {
            out.push((from, lo - 1));
        }
        from = hi + 1;
    }
    if from <= LAST {
        out.push((from, LAST));
    }
    out
}

/// What a `\` and the character after it stand for.
enum Escape {
    Char(char),
    Class(&'static [(u32, u32)]),
}

const DIGIT: &[(u32, u32)] = &[(0x30, 0x39)];
const WORD: &[(u32, u32)] = &[(0x30, 0x39), (0x41, 0x5A), (0x5F, 0x5F), (0x61, 0x7A)];
const SPACE: &[(u32, u32)] = &[(0x09, 0x0D), (0x20, 0x20)];

struct Parser<'p> {
    text: &'p str,
    at: usize,
    deep: u32,
}

impl Parser<'_> {
    fn peek(&self) -> Option<char> {
        self.text.get(self.at..).and_then(|t| t.chars().next())
    }

    fn next(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.at += c.len_utf8();
        Some(c)
    }

    fn takes(&mut self, c: char) -> bool {
        let is = self.peek() == Some(c);
        if is {
            self.at += c.len_utf8();
        }
        is
    }

    fn wrong(&self, at: Range<usize>, what: impl Into<String>) -> PatternError {
        PatternError::new(at, what)
    }

    /// What is not read yet.
    fn rest(&self) -> &str {
        self.text.get(self.at..).unwrap_or("")
    }

    /// `a|b|c`.
    fn any(&mut self) -> Result<Node, PatternError> {
        let mut ways = vec![self.all()?];
        while self.takes('|') {
            ways.push(self.all()?);
        }
        Ok(if ways.len() == 1 { ways.swap_remove(0) } else { Node::Any(ways) })
    }

    fn all(&mut self) -> Result<Node, PatternError> {
        let mut items = Vec::new();
        while !matches!(self.peek(), None | Some('|' | ')')) {
            let from = self.at;
            let item = self.item()?;
            items.push(self.repeated(from, item)?);
        }
        Ok(Node::All(items))
    }

    fn item(&mut self) -> Result<Node, PatternError> {
        let from = self.at;
        let Some(c) = self.next() else { return Err(self.wrong(from..from, "a pattern that ends too early")) };
        let here = from..self.at;
        Ok(match c {
            '(' => {
                if let Some(rest) = self.rest().strip_prefix('?') {
                    return Err(strange::group(from, rest));
                }
                self.deep += 1;
                if self.deep > DEEPEST {
                    return Err(self.wrong(here, format!("groups more than {DEEPEST} deep")));
                }
                let inside = self.any()?;
                if !self.takes(')') {
                    return Err(self.wrong(here, "a `(` that nothing closes"));
                }
                self.deep -= 1;
                inside
            }
            '[' => self.class(from)?,
            '.' => Node::One(others(vec![(0x0A, 0x0A)])),
            '^' | '$' => return Err(strange::end_of_text(self.text, from, c)),
            '\\' => match self.escape(from, false)? {
                Escape::Char(c) => Node::One(vec![(c.into(), c.into())]),
                Escape::Class(set) => Node::One(set.to_vec()),
            },
            '*' | '+' | '?' => return Err(self.wrong(here, format!("a `{c}` with nothing before it to repeat"))),
            '{' if self.is_of_a_value() => return Err(self.value(from)),
            '{' | '}' | ']' => {
                let what = format!("a `{c}` that stands for itself is written `\\{c}`");
                return Err(self.wrong(here, what).instead(format!("\\{c}")));
            }
            c => Node::One(vec![(c.into(), c.into())]),
        })
    }

    /// Behind a `{`: the name of a value, as in a text.
    fn is_of_a_value(&self) -> bool {
        self.rest().starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') && self.rest().contains('}')
    }

    fn value(&self, from: usize) -> PatternError {
        let end = self.rest().find('}').map_or(self.at, |i| self.at + i + 1);
        self.wrong(from..end, "no value is put into a pattern: it is compiled before the program runs")
    }

    /// `item`, which starts at `from`, and how often it stands.
    fn repeated(&mut self, from: usize, item: Node) -> Result<Node, PatternError> {
        let (min, max) = match self.peek() {
            Some('{') => self.times()?,
            Some(sign @ ('*' | '+' | '?')) => {
                self.at += 1;
                match sign {
                    '*' => (0, None),
                    '+' => (1, None),
                    _ => (0, Some(1)),
                }
            }
            _ => return Ok(item),
        };
        if let Some(c @ ('*' | '+' | '?' | '{')) = self.peek() {
            return Err(strange::repeated_twice(self.at, c));
        }
        Ok(Node::Repeat { of: Box::new(item), min, max, at: from..self.at })
    }

    /// `{m}`, `{m,}`, `{m,n}`.
    fn times(&mut self) -> Result<(u32, Option<u32>), PatternError> {
        let from = self.at;
        self.at += 1;
        if self.is_of_a_value() {
            return Err(self.value(from));
        }
        let least = self.number();
        let most = if self.takes(',') {
            if self.peek() == Some('}') { Some(None) } else { self.number().map(Some) }
        } else {
            least.map(Some)
        };
        let closed = self.takes('}');
        let here = from..self.at;
        let (min, max) = match (least, most) {
            (Some(min), Some(max)) if closed => (min, max),
            (None, Some(Some(max))) if closed => {
                let what = format!("`{{,{max}}}` does not say how often at least");
                return Err(self.wrong(here, what).instead(format!("{{0,{max}}}")));
            }
            _ => {
                let what = "a repetition is `{m}`, `{m,}` or `{m,n}`; a plain `{` is written `\\{`";
                return Err(self.wrong(from..from + 1, what));
            }
        };
        if max.is_some_and(|max| max < min) {
            let what = format!("at least {min} times and at most {} is never", max.unwrap_or(0));
            return Err(self.wrong(here, what));
        }
        if min.max(max.unwrap_or(0)) > MOST_TIMES {
            return Err(self.wrong(here, format!("more than {MOST_TIMES} times")));
        }
        Ok((min, max))
    }

    fn number(&mut self) -> Option<u32> {
        let digits = self.text.get(self.at..)?.bytes().take_while(u8::is_ascii_digit).count();
        // A number no `u32` holds is above every limit.
        let n = self.text.get(self.at..self.at + digits).filter(|d| !d.is_empty())?.parse().unwrap_or(u32::MAX);
        self.at += digits;
        Some(n)
    }

    /// After the `[` at `from`.
    fn class(&mut self, from: usize) -> Result<Node, PatternError> {
        let not = self.takes('^');
        let open = |p: &Self| p.wrong(from..from + 1, "a `[` that nothing closes");
        let mut set = Set::new();
        loop {
            let at = self.at;
            let first = match self.next() {
                None => return Err(open(self)),
                Some(']') if set.is_empty() => return Err(self.wrong(from..self.at, "a class with nothing in it")),
                Some(']') => break,
                Some('[') if self.peek() == Some(':') => {
                    let what = "`[:`, a class by its name: write what is in it, as `a-z`; a plain `[` is `\\[`";
                    return Err(self.wrong(at..self.at + 1, what));
                }
                Some('\\') => self.escape(at, true)?,
                Some(c) => Escape::Char(c),
            };
            let lo = match first {
                Escape::Class(ranges) => {
                    set.extend(ranges);
                    continue;
                }
                Escape::Char(c) => u32::from(c),
            };
            // A `-` between two characters makes a range; first or last it is itself.
            if !self.rest().starts_with('-') || self.rest().starts_with("-]") {
                set.push((lo, lo));
                continue;
            }
            self.at += 1;
            let to = self.at;
            let hi = match self.next() {
                None => return Err(open(self)),
                Some('\\') => self.escape(to, true)?,
                Some(c) => Escape::Char(c),
            };
            match hi {
                Escape::Class(_) => return Err(self.wrong(to..self.at, "a range ends in one character")),
                Escape::Char(hi) if u32::from(hi) < lo => {
                    return Err(self.wrong(at..self.at, "a range that ends before it starts"));
                }
                Escape::Char(hi) => set.push((lo, hi.into())),
            }
        }
        // The surrogates inside a range are no characters.
        Ok(Node::One(if not { others(set) } else { others(others(set)) }))
    }

    /// After the `\` at `from`.
    fn escape(&mut self, from: usize, in_class: bool) -> Result<Escape, PatternError> {
        Ok(match self.next() {
            Some('d') => Escape::Class(DIGIT),
            Some('w') => Escape::Class(WORD),
            Some('s') => Escape::Class(SPACE),
            Some('n') => Escape::Char('\n'),
            Some('t') => Escape::Char('\t'),
            Some('r') => Escape::Char('\r'),
            Some('u') if self.rest().starts_with('{') => match self.code_point() {
                Some(c) => Escape::Char(c),
                None => {
                    let end = self.rest().find('}').map_or(self.at, |i| self.at + i + 1);
                    let what = "a character by its number is `\\u{0}` to `\\u{10FFFF}`, but none from D800 to DFFF";
                    return Err(self.wrong(from..end, what));
                }
            },
            Some(c) if c.is_ascii_punctuation() || c == ' ' => Escape::Char(c),
            Some(c) => return Err(strange::escape(from, c, self.rest(), in_class)),
            None => return Err(self.wrong(from..self.at, "a `\\` with nothing after it")),
        })
    }

    /// `{1F600}`.
    fn code_point(&mut self) -> Option<char> {
        let digits = self.text.get(self.at..)?.strip_prefix('{')?.split_once('}')?.0;
        if digits.is_empty() || digits.len() > 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        self.at += digits.len() + 2;
        char::from_u32(u32::from_str_radix(digits, 16).ok()?)
    }
}
