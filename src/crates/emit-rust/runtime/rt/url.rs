//! An address.

use super::data::{AsData, Data};
use super::{Int, Opt, Show, text};

/// An address in the normal form of the URL standard, which whoever makes one has seen to: equal ones are one text, and
/// each part only has to be cut out of it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Url(pub String);

impl Url {
    /// The address that a text is, when it is written as a literal has it: with a host, in the normal form of the URL
    /// standard, and without a `\` and a brace.
    pub fn read(text: &str) -> Option<Url> {
        is_written(text).then(|| Url(text.to_string()))
    }

    /// `https`.
    pub fn scheme(&self) -> String {
        self.0.split(':').next().unwrap_or_default().to_string()
    }

    /// `a.example`, and `[::1]` with its brackets.
    pub fn host(&self) -> String {
        self.place().0.to_string()
    }

    pub fn port(&self) -> Opt<Int> {
        self.place().1.and_then(|n| n.parse().ok()).into()
    }

    /// `/a/b`, or nothing where nothing follows the host.
    pub fn path(&self) -> String {
        self.behind_scheme().find('/').map_or("", |at| &self.behind_scheme()[at..]).to_string()
    }

    pub fn query(&self) -> Opt<String> {
        parted(parted(&self.0, '#').0, '?').1.map(str::to_string).into()
    }

    pub fn fragment(&self) -> Opt<String> {
        parted(&self.0, '#').1.map(str::to_string).into()
    }

    /// `ada@a.example:81/b` of `https://ada@a.example:81/b?c#d`.
    fn behind_scheme(&self) -> &str {
        let before = parted(parted(&self.0, '#').0, '?').0;
        before.split_once("://").map_or("", |(_, rest)| rest)
    }

    /// The host, and the port as it is written.
    fn place(&self) -> (&str, Option<&str>) {
        let place = parted(self.behind_scheme(), '/').0;
        let place = place.rsplit_once('@').map_or(place, |(_, place)| place);
        // The colons of `[::1]` are its own.
        match place.rsplit_once(':') {
            Some((host, port)) if !port.ends_with(']') => (host, Some(port)),
            _ => (place, None),
        }
    }
}

/// `a` and `b` of `a?b`.
fn parted(text: &str, at: char) -> (&str, Option<&str>) {
    text.split_once(at).map_or((text, None), |(a, b)| (a, Some(b)))
}

impl Show for Url {
    fn show(&self) -> String {
        format!("url{}", text::quote(&self.0))
    }
}

/// Its text.
impl AsData for Url {
    fn to_data(&self) -> Data {
        Data::Text(self.0.clone())
    }
    fn from_data(d: &Data) -> Option<Self> {
        if let Data::Text(t) = d { Url::read(t) } else { None }
    }
}

/// The schemes whose hosts are names of the network, and the port each has when none is written.
const SPECIAL: [(&str, &str); 6] =
    [("http", "80"), ("ws", "80"), ("https", "443"), ("wss", "443"), ("ftp", "21"), ("file", "")];

fn has(text: &str, these: &str) -> bool {
    text.contains(|c| these.contains(c))
}

fn is_written(text: &str) -> bool {
    let (before, fragment) = parted(text, '#');
    let (before, query) = parted(before, '?');
    let Some((scheme, rest)) = before.split_once("://") else { return false };
    let usual = SPECIAL.iter().find(|(name, _)| *name == scheme).map(|(_, port)| *port);
    let (place, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    let (who, place) = place.rsplit_once('@').map_or((None, place), |(who, place)| (Some(who), place));
    let end = if place.starts_with('[') { place.find(']').map(|at| at + 1) } else { place.find(':') };
    let (host, port) = place.split_at(end.unwrap_or(place.len()));
    text.bytes().all(|b| b.is_ascii_graphic())
        && !has(text, "\"<>\\{}")
        && scheme.starts_with(|c: char| c.is_ascii_lowercase())
        && scheme.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "+-.".contains(c))
        && who.is_none_or(is_user)
        && is_host(host, usual.is_some())
        && (port.is_empty() || port.strip_prefix(':').is_some_and(|n| is_port(n) && Some(n) != usual))
        // Of a file there is neither a user nor a port, and one here has no host.
        && (scheme != "file" || who.is_none() && port.is_empty() && host != "localhost")
        && !(path.is_empty() && usual.is_some())
        && is_path(path, scheme == "file")
        && !(usual.is_some() && query.is_some_and(|q| q.contains('\'')))
        && !fragment.is_some_and(|f| f.contains('`'))
}

fn is_user(who: &str) -> bool {
    let (user, password) = parted(who, ':');
    !who.is_empty() && password != Some("") && !has(user, ";=@[]^`|") && !password.is_some_and(|p| has(p, ":;=@[]^`|"))
}

fn is_port(n: &str) -> bool {
    n.parse::<u16>().is_ok_and(|port| port.to_string() == n)
}

/// `.` and `..` are never written: they lead elsewhere. Nor is the `C|` of a file, which is `C:`.
fn is_path(path: &str, is_file: bool) -> bool {
    let is_step = |part: &str| matches!(part.to_ascii_lowercase().replace("%2e", ".").as_str(), "." | "..");
    let is_drive = |part: &str| matches!(part.as_bytes(), [letter, b'|'] if letter.is_ascii_alphabetic());
    let mut parts = path.split('/').skip(1);
    if has(path, "^`") || parts.clone().any(is_step) {
        return false;
    }
    !(is_file && parts.next().is_some_and(is_drive))
}

fn is_host(host: &str, is_special: bool) -> bool {
    if let Some(inside) = host.strip_prefix('[') {
        return inside.strip_suffix(']').is_some_and(is_six);
    }
    let is_name = !host.is_empty() && !has(host, ":@[]^|");
    // Which names outside of ASCII there are is in tables that are not here.
    let is_plain = !host.contains(|c: char| c == '%' || c.is_ascii_uppercase())
        && !host.split('.').any(|label| label.starts_with("xn--"))
        && (!ends_in_a_number(host) || is_four(host));
    is_name && (!is_special || is_plain)
}

fn ends_in_a_number(host: &str) -> bool {
    let last = host.strip_suffix('.').unwrap_or(host).rsplit('.').next().unwrap_or_default();
    let is_hex = |digits: &str| digits.bytes().all(|b| b.is_ascii_hexdigit());
    !last.is_empty() && last.bytes().all(|b| b.is_ascii_digit()) || last.strip_prefix("0x").is_some_and(is_hex)
}

/// `127.0.0.1`.
fn is_four(host: &str) -> bool {
    let is_byte = |n: &str| n.parse::<u8>().is_ok_and(|byte| byte.to_string() == n);
    host.split('.').count() == 4 && host.split('.').all(is_byte)
}

/// Eight numbers in hexadecimal, the first of the longest runs of zeros as `::`.
fn is_six(text: &str) -> bool {
    let read = |side: &str| -> Option<Vec<u16>> {
        if side.is_empty() {
            Some(Vec::new())
        } else {
            side.split(':').map(|n| u16::from_str_radix(n, 16).ok()).collect()
        }
    };
    let (before, after) = text.split_once("::").map_or((text, None), |(a, b)| (a, Some(b)));
    let (Some(mut all), Some(after)) = (read(before), read(after.unwrap_or_default())) else { return false };
    if text.contains("::") {
        all.resize(8_usize.saturating_sub(after.len()).max(all.len()), 0);
    }
    all.extend(after);
    all.len() == 8 && six(&all) == text
}

fn six(all: &[u16]) -> String {
    let run = |at: usize| all[at..].iter().take_while(|n| **n == 0).count();
    let longest = (0..8).rev().max_by_key(|at| run(*at)).filter(|at| run(*at) > 1);
    let hex = |part: &[u16]| part.iter().map(|n| format!("{n:x}")).collect::<Vec<_>>().join(":");
    longest.map_or_else(|| hex(all), |at| format!("{}::{}", hex(&all[..at]), hex(&all[at + run(at)..])))
}
