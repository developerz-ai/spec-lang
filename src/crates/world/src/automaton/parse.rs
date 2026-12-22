//! The core dialect of patterns, read into a tree.

use super::PatternError;

/// Code points, as ranges that ascend and do not touch.
pub(super) type Set = Vec<(u32, u32)>;

#[derive(Clone, Debug)]
pub(super) enum Node {
    /// One code point of the set.
    One(Set),
    /// `^`.
    Start,
    /// `$`.
    End,
    /// One after another; none is the empty text.
    All(Vec<Node>),
    Any(Vec<Node>),
    /// At least `min` times, at most `max` where there is one.
    Repeat {
        of: Box<Node>,
        min: u32,
        max: Option<u32>,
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
        Some(_) => Err(p.wrong(p.at, "a `)` that closes nothing")),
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
fn others(set: Set) -> Set {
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

    fn wrong(&self, at: usize, what: impl Into<String>) -> PatternError {
        PatternError { at, what: what.into() }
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
            let item = self.item()?;
            items.push(self.repeated(item)?);
        }
        Ok(Node::All(items))
    }

    fn item(&mut self) -> Result<Node, PatternError> {
        let from = self.at;
        let Some(c) = self.next() else { return Err(self.wrong(from, "a pattern that ends too early")) };
        Ok(match c {
            '(' => {
                if self.peek() == Some('?') {
                    return Err(self.wrong(self.at, "`(?`: a group is only `(..)`, without a name or a condition"));
                }
                self.deep += 1;
                if self.deep > DEEPEST {
                    return Err(self.wrong(from, format!("groups more than {DEEPEST} deep")));
                }
                let inside = self.any()?;
                if !self.takes(')') {
                    return Err(self.wrong(from, "a `(` that nothing closes"));
                }
                self.deep -= 1;
                inside
            }
            '[' => self.class(from)?,
            '.' => Node::One(others(vec![(0x0A, 0x0A)])),
            '^' => Node::Start,
            '$' => Node::End,
            '\\' => match self.escape(from)? {
                Escape::Char(c) => Node::One(vec![(c.into(), c.into())]),
                Escape::Class(set) => Node::One(set.to_vec()),
            },
            '*' | '+' | '?' => return Err(self.wrong(from, format!("a `{c}` with nothing before it to repeat"))),
            '{' | '}' | ']' => {
                return Err(self.wrong(from, format!("a `{c}` that stands for itself is written `\\{c}`")));
            }
            c => Node::One(vec![(c.into(), c.into())]),
        })
    }

    /// `item`, and how often it stands.
    fn repeated(&mut self, item: Node) -> Result<Node, PatternError> {
        let from = self.at;
        let (min, max) = match self.peek() {
            Some('*') => (0, None),
            Some('+') => (1, None),
            Some('?') => (0, Some(1)),
            Some('{') => {
                let times = self.times()?;
                return self.once(from, item, times);
            }
            _ => return Ok(item),
        };
        self.at += 1;
        self.once(from, item, (min, max))
    }

    fn once(&self, from: usize, item: Node, (min, max): (u32, Option<u32>)) -> Result<Node, PatternError> {
        if matches!(item, Node::Start | Node::End) {
            return Err(self.wrong(from, "an end of the text cannot be repeated"));
        }
        if matches!(self.peek(), Some('*' | '+' | '?' | '{')) {
            let what = "two signs of repetition: put a group around the first; no form is lazy or possessive";
            return Err(self.wrong(self.at, what));
        }
        Ok(Node::Repeat { of: Box::new(item), min, max })
    }

    /// `{m}`, `{m,}`, `{m,n}`.
    fn times(&mut self) -> Result<(u32, Option<u32>), PatternError> {
        let from = self.at;
        let wrong = |p: &Self| p.wrong(from, "a repetition is `{m}`, `{m,}` or `{m,n}`; a plain `{` is written `\\{`");
        self.at += 1;
        let Some(min) = self.number() else { return Err(wrong(self)) };
        let max = if self.takes(',') {
            if self.peek() == Some('}') { None } else { Some(self.number().ok_or_else(|| wrong(self))?) }
        } else {
            Some(min)
        };
        if !self.takes('}') {
            return Err(wrong(self));
        }
        if max.is_some_and(|max| max < min) {
            return Err(self.wrong(from, format!("at least {min} and at most {} is never", max.unwrap_or(0))));
        }
        if min.max(max.unwrap_or(0)) > MOST_TIMES {
            return Err(self.wrong(from, format!("more than {MOST_TIMES} times")));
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
        let mut set = Set::new();
        loop {
            let at = self.at;
            let first = match self.next() {
                None => return Err(self.wrong(from, "a `[` that nothing closes")),
                Some(']') if set.is_empty() => return Err(self.wrong(from, "a class with nothing in it")),
                Some(']') => break,
                Some('\\') => self.escape(at)?,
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
            let rest = self.text.get(self.at..).unwrap_or("");
            if !rest.starts_with('-') || rest.starts_with("-]") {
                set.push((lo, lo));
                continue;
            }
            self.at += 1;
            let to = self.at;
            let hi = match self.next() {
                None => return Err(self.wrong(from, "a `[` that nothing closes")),
                Some('\\') => self.escape(to)?,
                Some(c) => Escape::Char(c),
            };
            match hi {
                Escape::Class(_) => return Err(self.wrong(to, "a range ends in one character")),
                Escape::Char(hi) if u32::from(hi) < lo => {
                    return Err(self.wrong(at, "a range that ends before it starts"));
                }
                Escape::Char(hi) => set.push((lo, hi.into())),
            }
        }
        // The surrogates inside a range are no characters.
        Ok(Node::One(if not { others(set) } else { others(others(set)) }))
    }

    /// After the `\` at `from`.
    fn escape(&mut self, from: usize) -> Result<Escape, PatternError> {
        Ok(match self.next() {
            Some('d') => Escape::Class(DIGIT),
            Some('w') => Escape::Class(WORD),
            Some('s') => Escape::Class(SPACE),
            Some('n') => Escape::Char('\n'),
            Some('t') => Escape::Char('\t'),
            Some('r') => Escape::Char('\r'),
            Some('u') => Escape::Char(
                self.code_point().ok_or_else(|| self.wrong(from, "a character by its number is `\\u{1F600}`"))?,
            ),
            Some(c) if c.is_ascii_punctuation() || c == ' ' => Escape::Char(c),
            Some(c) => return Err(self.wrong(from, format!("`\\{c}` is not of the dialect"))),
            None => return Err(self.wrong(from, "a `\\` with nothing after it")),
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
