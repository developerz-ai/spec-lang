//! Addresses as the URL standard (url.spec.whatwg.org) reads them, without a base: what a text is an address of, and
//! the one way in which the standard writes it. `tests/url.rs` holds this to every row of the standard's own test data.

mod host;

use std::fmt;

/// An address, taken apart. It is written in its normal form, and two are the same address when that is one text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address {
    pub scheme: String,
    pub user: String,
    pub password: String,
    /// `None`: it has none, `mailto:a@b.c`. An empty one is that of a file here, `file:///tmp`.
    pub host: Option<String>,
    /// `None` where it is the one that the scheme has anyway.
    pub port: Option<u16>,
    pub path: Path,
    pub query: Option<String>,
    pub fragment: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Path {
    /// `/a/b`
    Segments(Vec<String>),
    /// What follows a scheme that no `/` follows: `a@b.c` of `mailto:a@b.c`.
    Opaque(String),
}

impl Address {
    /// `text` as a `Url`: an address with a host, written in its normal form. Else why it is none, and that form where
    /// there is one.
    pub fn as_written(text: &str) -> Result<Address, (NoAddress, Option<String>)> {
        let address = Address::read(text).map_err(|why| (why, None))?;
        if address.host.as_ref().is_none_or(String::is_empty) {
            return Err((NoAddress::Wrong("a Url says where something is, and this has no host".into()), None));
        }
        let form = address.to_string();
        if form == text {
            return Ok(address);
        }
        Err((NoAddress::Wrong("the same address is written in one way".into()), Some(form)))
    }
}

/// Why a text is no address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoAddress {
    Wrong(String),
    /// Whether it is one hangs on the tables of Unicode for names of hosts, which are not here.
    Unicode,
}

fn wrong<T>(why: impl Into<String>) -> Result<T, NoAddress> {
    Err(NoAddress::Wrong(why.into()))
}

/// The schemes whose addresses always have a host, and the port each has when none is written.
fn port_of(scheme: &str) -> Option<u16> {
    match scheme {
        "http" | "ws" => Some(80),
        "https" | "wss" => Some(443),
        "ftp" => Some(21),
        _ => None,
    }
}

/// What is written `%XX`: everything outside of ASCII, the control characters, and these.
mod escaped {
    pub const OPAQUE: &str = "";
    pub const FRAGMENT: &str = " \"<>`";
    pub const QUERY: &str = " \"#<>";
    pub const SPECIAL_QUERY: &str = " \"#<>'";
    pub const PATH: &str = " \"#<>?^`{}";
    pub const USER: &str = " \"#<>?^`{}/:;=@[\\]|";
}

fn escape(text: &str, these: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if matches!(c, ' '..='~') && !these.contains(c) {
            out.push(c);
        } else {
            c.encode_utf8(&mut [0; 4]).bytes().for_each(|b| out.push_str(&format!("%{b:02X}")));
        }
    }
    out
}

impl Address {
    pub fn read(text: &str) -> Result<Address, NoAddress> {
        let text = text.trim_matches(|c| c <= ' ');
        let text: String = text.chars().filter(|c| !matches!(c, '\t' | '\n' | '\r')).collect();
        let starts = text.starts_with(|c: char| c.is_ascii_alphabetic());
        let (scheme, rest) = match text.split_once(':') {
            Some((s, rest)) if starts && s.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)) => (s, rest),
            _ => return wrong("it begins with no scheme, `https:`"),
        };
        let scheme = scheme.to_ascii_lowercase();
        let (rest, fragment) = parted(rest, '#');
        let (rest, query) = parted(rest, '?');
        let is_special = scheme == "file" || port_of(&scheme).is_some();
        let in_query = if is_special { escaped::SPECIAL_QUERY } else { escaped::QUERY };
        let mut address = Address {
            scheme,
            user: String::new(),
            password: String::new(),
            host: None,
            port: None,
            path: Path::Segments(Vec::new()),
            query: query.map(|q| escape(q, in_query)),
            fragment: fragment.map(|f| escape(f, escaped::FRAGMENT)),
        };
        let is_slash = |c: char| c == '/' || is_special && c == '\\';
        let path = if address.scheme == "file" {
            address.file(rest)?
        } else if is_special {
            address.authority(rest.trim_start_matches(is_slash), is_slash)?
        } else if let Some(after) = rest.strip_prefix("//") {
            address.authority(after, is_slash)?
        } else if rest.starts_with('/') {
            rest
        } else {
            let ends = address.query.is_none() && address.fragment.is_none();
            address.path = Path::Opaque(opaque(rest, ends));
            return Ok(address);
        };
        address.path = Path::Segments(address.segments(path, is_slash, is_special));
        Ok(address)
    }

    /// Reads `user:password@host:port` from the beginning of `rest`, and gives the path behind it.
    fn authority<'t>(&mut self, rest: &'t str, is_slash: impl Fn(char) -> bool) -> Result<&'t str, NoAddress> {
        let (authority, path) = rest.split_at(rest.find(is_slash).unwrap_or(rest.len()));
        let place = match authority.rsplit_once('@') {
            Some((_, "")) => return wrong("behind the `@` there is no host"),
            Some((who, place)) => {
                let (user, password) = parted(who, ':');
                self.user = escape(user, escaped::USER);
                self.password = escape(password.unwrap_or_default(), escaped::USER);
                place
            }
            None => authority,
        };
        let mut inside = false;
        let colon = place.find(|c| {
            inside = c == '[' || inside && c != ']';
            c == ':' && !inside
        });
        let (host, port) = colon.map_or((place, None), |at| (&place[..at], Some(&place[at + 1..])));
        let is_special = port_of(&self.scheme).is_some();
        if host.is_empty() && (is_special || port.is_some()) {
            return wrong("it has no host");
        }
        self.host = Some(host::read(host, is_special)?);
        if let Some(port) = port.filter(|p| !p.is_empty()) {
            let digits = port.trim_start_matches('0');
            let number = if digits.is_empty() { Some(0) } else { digits.parse::<u16>().ok() };
            match number.filter(|_| port.bytes().all(|b| b.is_ascii_digit())) {
                Some(n) => self.port = Some(n).filter(|n| port_of(&self.scheme) != Some(*n)),
                None => return wrong(format!("a port is a number from 0 to 65535, not `{port}`")),
            }
        }
        Ok(path)
    }

    /// The same of `file:`, which has neither a user nor a port, and whose `C:` is no host.
    fn file<'t>(&mut self, rest: &'t str) -> Result<&'t str, NoAddress> {
        let is_slash = |c: char| c == '/' || c == '\\';
        self.host = Some(String::new());
        let mut two = rest.chars();
        if !two.next().is_some_and(is_slash) || !two.next().is_some_and(is_slash) {
            return Ok(rest);
        }
        let after = two.as_str();
        let (host, path) = after.split_at(after.find(is_slash).unwrap_or(after.len()));
        if is_drive(host) {
            return Ok(after);
        }
        if !host.is_empty() {
            self.host = Some(host::read(host, true)?).map(|h| if h == "localhost" { String::new() } else { h });
        }
        Ok(path)
    }

    fn segments(&self, path: &str, is_slash: impl Fn(char) -> bool, is_special: bool) -> Vec<String> {
        let path = match path.strip_prefix(&is_slash) {
            Some(path) => path,
            None if path.is_empty() && !is_special => return Vec::new(),
            None => path,
        };
        let is_file = self.scheme == "file";
        let mut out: Vec<String> = Vec::new();
        let mut parts = path.split(is_slash).peekable();
        while let Some(part) = parts.next() {
            let mut part = escape(part, escaped::PATH);
            let is_last = parts.peek().is_none();
            match part.to_ascii_lowercase().replace("%2e", ".").as_str() {
                ".." => {
                    if !(is_file && out.len() == 1 && is_drive(&out[0])) {
                        out.pop();
                    }
                }
                "." => {}
                _ => {
                    if is_file && out.is_empty() && is_drive(&part) {
                        part.replace_range(1..2, ":");
                    }
                    out.push(part);
                    continue;
                }
            }
            if is_last {
                out.push(String::new());
            }
        }
        out
    }
}

/// `a` and `b` of `a?b`.
fn parted(text: &str, at: char) -> (&str, Option<&str>) {
    text.split_once(at).map_or((text, None), |(a, b)| (a, Some(b)))
}

/// `C:` and `C|`.
fn is_drive(text: &str) -> bool {
    matches!(text.as_bytes(), [letter, b':' | b'|'] if letter.is_ascii_alphabetic())
}

/// Spaces stay, but one at its end where something follows.
fn opaque(path: &str, ends: bool) -> String {
    let path = escape(path, escaped::OPAQUE);
    match path.strip_suffix(' ') {
        Some(before) if !ends => format!("{before}%20"),
        _ => path,
    }
}

/// Its normal form.
impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:", self.scheme)?;
        if let Some(host) = &self.host {
            f.write_str("//")?;
            if !self.user.is_empty() || !self.password.is_empty() {
                f.write_str(&self.user)?;
                if !self.password.is_empty() {
                    write!(f, ":{}", self.password)?;
                }
                f.write_str("@")?;
            }
            f.write_str(host)?;
            if let Some(port) = self.port {
                write!(f, ":{port}")?;
            }
        }
        let is_like_a_host = matches!(&self.path, Path::Segments(all) if all.len() > 1 && all[0].is_empty());
        if self.host.is_none() && is_like_a_host {
            f.write_str("/.")?;
        }
        write!(f, "{}", self.path)?;
        if let Some(query) = &self.query {
            write!(f, "?{query}")?;
        }
        if let Some(fragment) = &self.fragment {
            write!(f, "#{fragment}")?;
        }
        Ok(())
    }
}

impl fmt::Display for Path {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Path::Opaque(text) => f.write_str(text),
            Path::Segments(all) => all.iter().try_for_each(|part| write!(f, "/{part}")),
        }
    }
}
