//! An address.

use super::{Int, Opt, Show, text};

/// An address in the normal form of the URL standard, which whoever makes one has seen to: equal ones are one text, and
/// each part only has to be cut out of it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Url(pub String);

impl Url {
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
