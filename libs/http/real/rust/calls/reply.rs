//! The reply of another machine as it stands on the wire. What one may be, `libs/http/README.md` says for every language.

use super::Lost;
use std::io::{self, ErrorKind, Read};

const MOST_HEAD: usize = 16 * 1024;
/// The size of a chunk, eight digits, and the end of its line.
const MOST_SIZE: usize = 10;
const MOST_HEADERS: usize = 100;
const MOST_BODY: usize = 1024 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub struct Reply {
    pub status: u16,
    pub body: String,
}

/// The names in lower case, in the order in which they came.
struct Head {
    status: u16,
    headers: Vec<(String, String)>,
}

impl Head {
    fn all(&self, name: &str) -> Vec<&str> {
        self.headers.iter().filter(|(own, _)| own == name).map(|(_, value)| value.as_str()).collect()
    }
}

/// What reads a connection until its time is over, which it says with [`ErrorKind::TimedOut`].
pub struct Reader<R> {
    from: R,
    is_secure: bool,
    read: Vec<u8>,
}

impl<R: Read> Reader<R> {
    pub fn new(from: R, is_secure: bool) -> Self {
        Reader { from, is_secure, read: Vec::new() }
    }

    /// Whether nothing came that nobody has read.
    pub fn is_all_read(&self) -> bool {
        self.read.is_empty()
    }

    /// Nothing of it is there before all of it is.
    pub fn reply(&mut self, has_body: bool) -> Result<Reply, Lost> {
        let mut left = MOST_HEAD;
        loop {
            let head = self.head(&mut left)?;
            match head.status {
                // `100 Continue` and `103 Early Hints` say that the reply is still to come; nobody asked for 101.
                101 => return Err(Lost("broken")),
                ..200 => {}
                status @ (204 | 304) => return Ok(Reply { status, body: String::new() }),
                status if !has_body => return Ok(Reply { status, body: String::new() }),
                status => {
                    let body = self.body(&head)?;
                    let is_plain = head.all("content-encoding").iter().all(|c| c.eq_ignore_ascii_case("identity"));
                    if !body.is_empty() && !is_plain {
                        return Err(Lost("text"));
                    }
                    let body = String::from_utf8(body).map_err(|_| Lost("text"))?;
                    return Ok(Reply { status, body });
                }
            }
        }
    }

    /// `most`: so many bytes may still come of heads; what this one took is taken off.
    fn head(&mut self, most: &mut usize) -> Result<Head, Lost> {
        let text = self.up_to(b"\r\n\r\n", *most)?;
        *most -= text.len() + 4;
        // One character for a byte: what is not ASCII stands in a value that nobody reads.
        let text: String = text.into_iter().map(char::from).collect();
        let mut lines = text.split("\r\n");
        let status = status(lines.next().unwrap_or_default()).ok_or(Lost("broken"))?;
        let lines: Vec<&str> = lines.collect();
        if lines.len() > MOST_HEADERS {
            return Err(Lost("size"));
        }
        let headers = lines.into_iter().map(header).collect::<Option<_>>().ok_or(Lost("broken"))?;
        Ok(Head { status, headers })
    }

    /// Where it ends. What says so in two ways could be read in two ways, and is broken.
    fn body(&mut self, head: &Head) -> Result<Vec<u8>, Lost> {
        match (head.all("content-length").as_slice(), head.all("transfer-encoding").as_slice()) {
            // Whoever stands between the two can end the connection, and not every language's TLS tells that from its own end.
            ([], []) if self.is_secure => Err(Lost("broken")),
            ([], []) => {
                while self.read.len() <= MOST_BODY && self.more()? {}
                if self.read.len() > MOST_BODY { Err(Lost("size")) } else { Ok(std::mem::take(&mut self.read)) }
            }
            ([], [coding]) if coding.eq_ignore_ascii_case("chunked") => self.chunks(),
            ([size], []) => match number(size, 10).ok_or(Lost("broken"))? {
                size if size > MOST_BODY => Err(Lost("size")),
                size => self.exactly(size),
            },
            _ => Err(Lost("broken")),
        }
    }

    fn chunks(&mut self) -> Result<Vec<u8>, Lost> {
        let mut body = Vec::new();
        // What stands behind a size and behind the last chunk is told to nobody, and has as much room as a head, all
        // together.
        let mut left = MOST_HEAD;
        loop {
            let line = self.up_to(b"\r\n", left + MOST_SIZE)?;
            let (digits, beside) = size_in(&line).ok_or(Lost("broken"))?;
            let size = number(digits, 16).ok_or(Lost("broken"))?;
            if beside > left || size > MOST_BODY - body.len() {
                return Err(Lost("size"));
            }
            left -= beside;
            if size == 0 {
                break;
            }
            body.append(&mut self.exactly(size)?);
            if self.exactly(2)? != b"\r\n" {
                return Err(Lost("broken"));
            }
        }
        loop {
            match self.up_to(b"\r\n", left)?.len() {
                0 => return Ok(body),
                size => left -= size + 2,
            }
        }
    }

    /// What stands before these bytes, which are read with it: `most` of them all together.
    fn up_to(&mut self, end: &[u8], most: usize) -> Result<Vec<u8>, Lost> {
        let mut from = 0;
        loop {
            if let Some(at) = self.read[from..].windows(end.len()).position(|w| w == end) {
                let size = from + at;
                if size + end.len() > most {
                    return Err(Lost("size"));
                }
                let mut taken: Vec<u8> = self.read.drain(..size + end.len()).collect();
                taken.truncate(size);
                return Ok(taken);
            }
            if self.read.len() >= most {
                return Err(Lost("size"));
            }
            from = (self.read.len() + 1).saturating_sub(end.len());
            if !self.more()? {
                return Err(Lost("broken"));
            }
        }
    }

    fn exactly(&mut self, size: usize) -> Result<Vec<u8>, Lost> {
        while self.read.len() < size {
            if !self.more()? {
                return Err(Lost("broken"));
            }
        }
        Ok(self.read.drain(..size).collect())
    }

    /// Waits until more bytes are there; false when none will come.
    fn more(&mut self) -> Result<bool, Lost> {
        let mut some = [0; MOST_HEAD];
        loop {
            return match self.from.read(&mut some) {
                Ok(n) => {
                    self.read.extend_from_slice(&some[..n]);
                    Ok(n > 0)
                }
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(e) if is_late(&e) => Err(Lost("time")),
                // Many end TLS without the end that it has, and a length says better what is missing.
                Err(_) => Ok(false),
            };
        }
    }
}

/// The digits of the size of a chunk, and how much stands behind them: nothing, or a `;` and what nobody here hears.
fn size_in(line: &[u8]) -> Option<(&str, usize)> {
    let (digits, behind) = line.split_at(line.iter().take_while(|b| b.is_ascii_hexdigit()).count());
    let blank = behind.iter().take_while(|b| matches!(b, b' ' | b'\t')).count();
    let is_said = behind.get(blank) == Some(&b';') && !behind.iter().any(|b| matches!(b, 0 | b'\r' | b'\n'));
    let digits = str::from_utf8(digits).ok().filter(|d| d.len() <= 8 && (behind.is_empty() || is_said))?;
    Some((digits, behind.len()))
}

/// Whether the time was over: a socket says either.
pub fn is_late(e: &io::Error) -> bool {
    matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock)
}

/// `HTTP/1.1 200 OK`; the word behind the number may be missing.
fn status(line: &str) -> Option<u16> {
    let rest = line.strip_prefix("HTTP/1.1 ").or_else(|| line.strip_prefix("HTTP/1.0 "))?;
    let (digits, word) = rest.split_once(' ').unwrap_or((rest, ""));
    let is_status = digits.len() == 3 && digits.bytes().all(|b| b.is_ascii_digit()) && is_line(word);
    digits.parse().ok().filter(|n| is_status && (100..=599).contains(n))
}

/// `Name: value`, without a space before the colon and none at the start of the line, where an old rule had it go on.
fn header(line: &str) -> Option<(String, String)> {
    let (name, value) = line.split_once(':')?;
    let fits = |b: u8| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b);
    let is_header = !name.is_empty() && name.bytes().all(fits) && is_line(value);
    is_header.then(|| (name.to_ascii_lowercase(), value.trim_matches([' ', '\t']).to_string()))
}

/// Without what could end a line for somebody else.
fn is_line(text: &str) -> bool {
    !text.contains(['\0', '\r', '\n'])
}

fn number(digits: &str, base: u32) -> Option<usize> {
    let is_number = !digits.is_empty() && digits.chars().all(|c| c.is_digit(base));
    // More digits than a number has say no less that it is too large.
    is_number.then(|| usize::from_str_radix(digits, base).unwrap_or(usize::MAX))
}
