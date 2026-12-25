//! HTTP/1.1 as it stands on the wire: a request read, an answer written. Strict, for whoever stands between a client and
//! this server must not read one request where it reads two: whatever could be read in two ways is refused, and the
//! connection ends.

use std::io::{self, ErrorKind, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// libs/http/README.md, Limits of a request.
pub const MOST_HEAD: usize = 16 * 1024;
pub const MOST_HEADERS: usize = 100;
pub const MOST_BODY: usize = 1024 * 1024;
pub const PATIENCE: Duration = Duration::from_secs(10);

/// The most of a refused request that is read before the connection ends, so that its sender comes to the answer.
const MOST_LEFT: usize = 4 * 1024 * 1024;

/// Why a request is none, by the status that says so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bad(pub u16);

const MALFORMED: Bad = Bad(400);
const TOO_LARGE: Bad = Bad(413);
const TOO_MANY: Bad = Bad(431);
const OTHER_VERSION: Bad = Bad(505);
const NO_METHOD: Bad = Bad(501);

const METHODS: [&[u8]; 9] = [b"GET", b"HEAD", b"POST", b"PUT", b"PATCH", b"DELETE", b"OPTIONS", b"TRACE", b"CONNECT"];

/// What a body says of its length.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Length {
    Of(usize),
    Chunked,
}

/// A request without its body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Head {
    pub method: String,
    /// The path and what follows it, as it was sent.
    pub target: String,
    /// By their names in lower case, in the order in which they came.
    pub headers: Vec<(String, String)>,
    pub length: Length,
    /// The connection goes on after it.
    pub goes_on: bool,
}

impl Head {
    /// The header with this name; one that came several times is one, with commas.
    pub fn header(&self, name: &str) -> Option<String> {
        let all: Vec<&str> = self.headers.iter().filter(|(n, _)| n == name).map(|(_, v)| v.as_str()).collect();
        (!all.is_empty()).then(|| all.join(", "))
    }
}

fn is_token(text: &[u8]) -> bool {
    !text.is_empty() && text.iter().all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(b))
}

/// The head that `bytes` begin with and where it ends; `None` when more has to come.
pub fn head(bytes: &[u8]) -> Result<Option<(Head, usize)>, Bad> {
    // An empty line before a request is what some clients leave behind the last one.
    let start = if bytes.starts_with(b"\r\n") { 2 } else { 0 };
    let Some(end) = bytes[start..].windows(4).take(MOST_HEAD).position(|w| w == b"\r\n\r\n") else {
        return if bytes.len() - start >= MOST_HEAD { Err(TOO_MANY) } else { Ok(None) };
    };
    let text = &bytes[start..start + end];
    let mut lines = text.split(|b| *b == b'\n').enumerate().peekable();
    let mut all = Vec::new();
    while let Some((_, line)) = lines.next() {
        // The last line has lost its end to the empty one.
        let line = if lines.peek().is_some() { line.strip_suffix(b"\r").ok_or(MALFORMED)? } else { line };
        if line.iter().any(|b| *b < 0x20 && *b != b'\t' || *b == 0x7f) {
            return Err(MALFORMED);
        }
        all.push(line);
    }
    let (first, rest) = all.split_first().ok_or(MALFORMED)?;
    let (method, target, minor) = request_line(first)?;
    if rest.len() > MOST_HEADERS {
        return Err(TOO_MANY);
    }
    let headers = rest.iter().map(|line| header(line)).collect::<Result<Vec<_>, _>>()?;
    let mut head = Head { method, target, headers, length: Length::Of(0), goes_on: minor == 1 };
    hosts(&head, minor)?;
    head.length = length(&head, minor)?;
    let connection = head.header("connection").unwrap_or_default().to_lowercase();
    head.goes_on &= !connection.split(',').any(|word| word.trim() == "close");
    Ok(Some((head, start + end + 4)))
}

/// `GET /orders?status=Open HTTP/1.1`: the method, the target and the number behind the point.
fn request_line(line: &[u8]) -> Result<(String, String, u8), Bad> {
    let mut words = line.split(|b| *b == b' ');
    let (Some(method), Some(target), Some(version), None) = (words.next(), words.next(), words.next(), words.next())
    else {
        return Err(MALFORMED);
    };
    let is_shown = |word: &[u8]| !word.is_empty() && word.iter().all(u8::is_ascii_graphic);
    if !is_token(method) || !is_shown(target) || !is_shown(version) || !version.starts_with(b"HTTP/") {
        return Err(MALFORMED);
    }
    let minor = match version {
        b"HTTP/1.1" => 1,
        b"HTTP/1.0" => 0,
        _ => return Err(OTHER_VERSION),
    };
    if !METHODS.contains(&method) {
        return Err(NO_METHOD);
    }
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    let target = text(target);
    // Whoever takes this server for a proxy says the whole address.
    let behind = target.strip_prefix("http://").or_else(|| target.strip_prefix("https://"));
    let own = match behind {
        Some(rest) => rest.find(['/', '?', '#']).map_or("/".to_string(), |at| {
            let path = &rest[at..];
            if path.starts_with('/') { path.to_string() } else { format!("/{path}") }
        }),
        None if target.starts_with('/') || target == "*" => target,
        None => return Err(MALFORMED),
    };
    Ok((text(method), own, minor))
}

/// `Name: value`, without a space before the colon and none at the start of the line, where an old rule had it go on.
fn header(line: &[u8]) -> Result<(String, String), Bad> {
    let at = line.iter().position(|b| *b == b':').ok_or(MALFORMED)?;
    let (name, value) = (&line[..at], &line[at + 1..]);
    if !is_token(name) {
        return Err(MALFORMED);
    }
    let name = String::from_utf8_lossy(name).to_ascii_lowercase();
    // Bytes beyond ASCII mean nothing here; each is kept as what it was.
    let value: String = value.trim_ascii().iter().map(|b| char::from(*b)).collect();
    Ok((name, value))
}

fn hosts(head: &Head, minor: u8) -> Result<(), Bad> {
    let mut all = head.headers.iter().filter(|(name, _)| name == "host");
    let (first, second) = (all.next(), all.next());
    let is_host = |h: &str| h.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._~%!$&'()*+,;=:[]".contains(&b));
    match (first, second) {
        (Some((_, host)), None) if is_host(host) => Ok(()),
        (None, None) if minor == 0 => Ok(()),
        _ => Err(MALFORMED),
    }
}

/// One length or one way to tell the end, never both and never two.
fn length(head: &Head, minor: u8) -> Result<Length, Bad> {
    let of = |name: &str| head.headers.iter().filter(|(n, _)| n == name).map(|(_, v)| v.as_str()).collect::<Vec<_>>();
    match (of("content-length").as_slice(), of("transfer-encoding").as_slice()) {
        ([], []) => Ok(Length::Of(0)),
        ([digits], []) => {
            if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
                return Err(MALFORMED);
            }
            // More digits than a length has say no less that it is too long.
            digits.parse().ok().filter(|n| *n <= MOST_BODY).map(Length::Of).ok_or(TOO_LARGE)
        }
        ([], [coding]) if minor == 1 && coding.eq_ignore_ascii_case("chunked") => Ok(Length::Chunked),
        _ => Err(MALFORMED),
    }
}

/// What comes next of a body in chunks.
#[derive(Debug, Default)]
enum Next {
    #[default]
    Size,
    /// So many bytes of a chunk.
    Bytes(usize),
    /// The end of the line behind a chunk, which may be the last one.
    End { is_last: bool },
}

/// The chunks of a body that have come.
#[derive(Debug, Default)]
pub struct Chunks {
    pub body: Vec<u8>,
    next: Next,
}

impl Chunks {
    /// Takes what `bytes` begin with: how many bytes that was, and whether the last chunk is over.
    pub fn take(&mut self, bytes: &[u8]) -> Result<(usize, bool), Bad> {
        let mut at = 0;
        loop {
            match self.next {
                Next::Size => {}
                Next::Bytes(size) => {
                    let some = &bytes[at..bytes.len().min(at + size)];
                    self.body.extend_from_slice(some);
                    at += some.len();
                    if some.len() < size {
                        self.next = Next::Bytes(size - some.len());
                        return Ok((at, false));
                    }
                    self.next = Next::End { is_last: false };
                    continue;
                }
                Next::End { is_last } => match &bytes[at..] {
                    [] | [b'\r'] => return Ok((at, false)),
                    [b'\r', b'\n', ..] => {
                        at += 2;
                        self.next = Next::Size;
                        if is_last {
                            return Ok((at, true));
                        }
                    }
                    _ => return Err(MALFORMED),
                },
            }
            // Eight digits are more than any chunk may have.
            let line = &bytes[at..bytes.len().min(at + 10)];
            let digits = line.iter().take_while(|b| b.is_ascii_hexdigit()).count();
            match (&line[digits..], digits) {
                ([], _) | ([b'\r'], 1..) if line.len() < 10 => return Ok((at, false)),
                ([b'\r', b'\n', ..], 1..) => {}
                // What may stand behind a size says nothing that anybody here would hear.
                _ => return Err(MALFORMED),
            }
            let size = String::from_utf8_lossy(&line[..digits]);
            let size = usize::from_str_radix(&size, 16).map_err(|_| TOO_LARGE)?;
            if size > MOST_BODY - self.body.len() {
                return Err(TOO_LARGE);
            }
            at += digits + 2;
            self.next = if size == 0 { Next::End { is_last: true } } else { Next::Bytes(size) };
        }
    }
}

/// A connection, and what was read of it that no request has taken yet.
#[derive(Debug)]
pub struct Wire {
    stream: TcpStream,
    read: Vec<u8>,
}

/// Why no request came.
#[derive(Debug)]
pub enum Ended {
    /// It is over, or what came took too long.
    Gone,
    Bad(Bad),
}

impl From<Bad> for Ended {
    fn from(why: Bad) -> Self {
        Ended::Bad(why)
    }
}

impl Wire {
    pub fn of(stream: TcpStream) -> io::Result<Self> {
        stream.set_nodelay(true)?;
        stream.set_write_timeout(Some(PATIENCE))?;
        Ok(Wire { stream, read: Vec::new() })
    }

    /// Reads what there is, until `end` at the latest.
    fn more(&mut self, end: Instant) -> Result<(), Ended> {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() || self.stream.set_read_timeout(Some(left)).is_err() {
            return Err(Ended::Gone);
        }
        let mut bytes = [0; 16 * 1024];
        loop {
            match self.stream.read(&mut bytes) {
                Ok(0) => return Err(Ended::Gone),
                Ok(n) => {
                    self.read.extend_from_slice(&bytes[..n]);
                    return Ok(());
                }
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(_) => return Err(Ended::Gone),
            }
        }
    }

    /// The next request without its body, which has to be there in time with it.
    pub fn head(&mut self, end: Instant) -> Result<Head, Ended> {
        loop {
            if let Some((head, at)) = head(&self.read)? {
                self.read.drain(..at);
                return Ok(head);
            }
            self.more(end)?;
        }
    }

    pub fn body(&mut self, head: &Head, end: Instant) -> Result<Vec<u8>, Ended> {
        if self.read.is_empty() && head.header("expect").is_some_and(|e| e.eq_ignore_ascii_case("100-continue")) {
            self.stream.write_all(b"HTTP/1.1 100 Continue\r\n\r\n").map_err(|_| Ended::Gone)?;
        }
        // It is held until its call is made, with those of everybody else: so it has the room that it needs, and once.
        let Length::Of(size) = head.length else { return self.chunks(end) };
        let mut body = Vec::with_capacity(size);
        loop {
            let some = self.read.len().min(size - body.len());
            body.extend(self.read.drain(..some));
            if body.len() == size {
                return Ok(body);
            }
            self.more(end)?;
        }
    }

    fn chunks(&mut self, end: Instant) -> Result<Vec<u8>, Ended> {
        let mut chunks = Chunks::default();
        loop {
            let (at, is_last) = chunks.take(&self.read)?;
            self.read.drain(..at);
            if is_last {
                chunks.body.shrink_to_fit();
                return Ok(chunks.body);
            }
            self.more(end)?;
        }
    }

    pub fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.stream.write_all(bytes)
    }

    /// Ends the connection. What was sent and not read is read first, or the answer could be lost with it.
    pub fn end(mut self) {
        let end = Instant::now() + Duration::from_secs(1);
        let mut left = MOST_LEFT;
        if self.stream.shutdown(Shutdown::Write).is_err() {
            return;
        }
        while left > 0 && self.more(end).is_ok() {
            left = left.saturating_sub(self.read.len());
            self.read.clear();
        }
    }
}

/// What an answer says before its body.
#[derive(Debug)]
pub struct Reply<'a> {
    pub status: u16,
    /// None for a status without one.
    pub body: Option<&'a str>,
    pub headers: &'a [(&'static str, String)],
    /// `HEAD`: the length of the body, and not the body.
    pub is_head: bool,
    /// The connection ends with it.
    pub is_last: bool,
}

/// The bytes of an answer. A value of the program is in the body alone.
pub fn reply(r: &Reply<'_>) -> Vec<u8> {
    let mut out = format!("HTTP/1.1 {} {}\r\nDate: {}\r\n", r.status, reason(r.status), date(SystemTime::now()));
    if let Some(body) = r.body {
        out.push_str(&format!("Content-Type: application/json\r\nContent-Length: {}\r\n", body.len()));
    } else if r.status != 204 {
        out.push_str("Content-Length: 0\r\n");
    }
    out.push_str("Cache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n");
    for (name, value) in r.headers {
        out.push_str(&format!("{name}: {value}\r\n"));
    }
    if r.is_last {
        out.push_str("Connection: close\r\n");
    }
    out.push_str("\r\n");
    out.push_str(r.body.filter(|_| !r.is_head).unwrap_or_default());
    out.into_bytes()
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        401 => "Unauthorized",
        402 => "Payment Required",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        410 => "Gone",
        413 => "Content Too Large",
        415 => "Unsupported Media Type",
        422 => "Unprocessable Content",
        429 => "Too Many Requests",
        431 => "Request Header Fields Too Large",
        500 => "Internal Server Error",
        501 => "Not Implemented",
        503 => "Service Unavailable",
        505 => "HTTP Version Not Supported",
        507 => "Insufficient Storage",
        // The number says it.
        _ => "Refused",
    }
}

/// `Tue, 23 Dec 2025 23:59:59 GMT`.
fn date(at: SystemTime) -> String {
    let s = at.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (days, s) = (s / 86_400, s % 86_400);
    // The year begins in March, so that a day more is the last of it.
    let shifted = days + 719_468;
    let (era, of_era) = (shifted / 146_097, shifted % 146_097);
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let day = of_year - (153 * month + 2) / 5 + 1;
    let year = era * 400 + year + u64::from(month >= 10);
    let week = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"][(days % 7) as usize];
    let months = ["Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec", "Jan", "Feb"];
    let month = months[month as usize];
    format!("{week}, {day:02} {month} {year} {:02}:{:02}:{:02} GMT", s / 3600, s / 60 % 60, s % 60)
}

#[cfg(test)]
mod tests {
    use super::{Bad, Chunks, Head, Length, date, head};
    use std::time::{Duration, UNIX_EPOCH};

    fn read(text: &str) -> Result<Option<(Head, usize)>, Bad> {
        head(text.as_bytes())
    }

    fn whole(text: &str) -> Head {
        match read(text) {
            Ok(Some((head, at))) if at == text.len() => head,
            other => panic!("{text:?}: {other:?}"),
        }
    }

    #[test]
    fn a_request_is_read_as_it_is_written() {
        let h = whole("GET /a?b=c HTTP/1.1\r\nHost: a.example:80\r\nX-Key:  k 1 \r\nX-KEY: k2\r\n\r\n");
        assert_eq!((h.method.as_str(), h.target.as_str(), h.length, h.goes_on), ("GET", "/a?b=c", Length::Of(0), true));
        assert_eq!(h.header("x-key").as_deref(), Some("k 1, k2"));
        assert!(!whole("GET / HTTP/1.0\r\n\r\n").goes_on);
        assert!(!whole("GET / HTTP/1.1\r\nHost: a\r\nConnection: x, Close\r\n\r\n").goes_on);
        assert_eq!(whole("GET http://a.example?x=1 HTTP/1.1\r\nHost: a\r\n\r\n").target, "/?x=1");
        assert_eq!(
            whole("\r\nPOST / HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: Chunked\r\n\r\n").length,
            Length::Chunked
        );
    }

    #[test]
    fn a_request_that_could_be_two_is_none() {
        let with = |rest: &str| read(&format!("POST / HTTP/1.1\r\nHost: a\r\n{rest}\r\n\r\n"));
        for bad in [
            "Content-Length: 1\r\nTransfer-Encoding: chunked",
            "Content-Length: 1\r\nContent-Length: 2",
            "Content-Length: 1\r\nContent-Length: 1",
            "Content-Length: 1, 1",
            "Content-Length: +1",
            "Content-Length: 0x1",
            "Content-Length:",
            "Transfer-Encoding: chunked\r\nTransfer-Encoding: chunked",
            "Transfer-Encoding: gzip, chunked",
            "Transfer-Encoding: chunked, identity",
            "Transfer-Encoding : chunked",
            "X: a\r\n b",
            "X: a\nY: b",
            "X: a\rY: b",
            "X: a\0b",
            ": a",
            "no colon",
            "Host: b",
        ] {
            assert_eq!(with(bad), Err(Bad(400)), "{bad:?}");
        }
        assert_eq!(with("Content-Length: 99999999999999999999999999"), Err(Bad(413)));
        for bad in ["GET / HTTP/1.1\r\n\r\n", "GET  / HTTP/1.1\r\nHost: a\r\n\r\n", "GET a HTTP/1.1\r\nHost: a\r\n\r\n"]
        {
            assert_eq!(read(bad), Err(Bad(400)), "{bad:?}");
        }
        assert_eq!(read("GET / HTTP/2.0\r\nHost: a\r\n\r\n"), Err(Bad(505)));
        assert_eq!(read("BREW / HTTP/1.1\r\nHost: a\r\n\r\n"), Err(Bad(501)));
        assert_eq!(read(&format!("GET /{} HTTP/1.1\r\n", "a".repeat(20_000))), Err(Bad(431)));
        assert_eq!(with(&"A: b\r\n".repeat(100)[..598]), Err(Bad(431)));
    }

    #[test]
    fn chunks_are_put_together_wherever_they_are_cut() {
        let bytes = b"3\r\nabc\r\n00A\r\n0123456789\r\n0\r\n\r\nGET";
        for cut in 0..bytes.len() {
            let mut chunks = Chunks::default();
            let (at, is_last) = chunks.take(&bytes[..cut]).unwrap();
            let is_last = is_last || {
                let (_, is_last) = chunks.take(&bytes[at..]).unwrap();
                is_last
            };
            assert!(is_last && chunks.body == b"abc0123456789", "cut at {cut}");
        }
        for (bad, why) in [
            (&b"3;a=b\r\nabc\r\n"[..], 400),
            (b"3\nabc", 400),
            (b"3\r\nabcd\r\n", 400),
            (b"\r\n", 400),
            (b"-1\r\n", 400),
            (b"000000000000003\r\n", 400),
            (b"0\r\nX: y\r\n\r\n", 400),
            (b"FFFFFFFF\r\n", 413),
        ] {
            assert_eq!(Chunks::default().take(bad), Err(Bad(why)), "{bad:?}");
        }
    }

    /// Whatever comes, the reader ends, reads no further than there is, and says the same of a request however it is cut.
    #[test]
    fn no_bytes_confuse_the_reader() {
        let seeds = [
            "POST /orders?x=%41 HTTP/1.1\r\nHost: a\r\nContent-Length: 5\r\n\r\nhello",
            "GET / HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked\r\nCookie: s=1\r\n\r\n5\r\nhello\r\n0\r\n\r\n",
        ];
        let parts: [&[u8]; 12] = [
            b"\r\n",
            b"\n",
            b"\r",
            b" ",
            b":",
            b"\0",
            b"\xff",
            b"0",
            b"Content-Length: 5\r\n",
            b"chunked",
            b"\t",
            b"HTTP/1.1",
        ];
        // A small generator of its own: the same numbers at each run.
        let mut state = 1_u64;
        let mut next = |n: usize| {
            state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (state >> 33) as usize % n
        };
        for round in 0..200_000 {
            let mut bytes = seeds[round % 2].as_bytes().to_vec();
            for _ in 0..=next(3) {
                let at = next(bytes.len());
                let to = (at + next(8)).min(bytes.len());
                bytes.splice(at..to, parts[next(parts.len())].iter().copied());
            }
            let Ok(Some((found, at))) = head(&bytes) else { continue };
            assert!(at <= bytes.len());
            assert_eq!(head(&bytes[..at]), Ok(Some((found.clone(), at))), "{:?}", String::from_utf8_lossy(&bytes));
            assert!(head(&bytes[..at - 1]).is_ok_and(|h| h.is_none()), "{:?}", String::from_utf8_lossy(&bytes));
            let said = |name: &str| found.headers.iter().filter(|(n, _)| n == name).count();
            assert!(said("content-length") + said("transfer-encoding") <= 1);
            let mut chunks = Chunks::default();
            if let Ok((end, _)) = chunks.take(&bytes[at..]) {
                assert!(end <= bytes.len() - at && chunks.body.len() <= end);
            }
        }
    }

    #[test]
    fn a_date_is_written_as_the_wire_has_it() {
        let at = |s| date(UNIX_EPOCH + Duration::from_secs(s));
        assert_eq!(at(0), "Thu, 01 Jan 1970 00:00:00 GMT");
        assert_eq!(at(951_782_400), "Tue, 29 Feb 2000 00:00:00 GMT");
        assert_eq!(at(1_766_534_399), "Tue, 23 Dec 2025 23:59:59 GMT");
    }
}
