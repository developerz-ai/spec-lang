//! Draws of addresses, each in its normal form.

use super::draw::Draw;
use super::program::Program;
use super::rng::Rng;
use super::url::Url;

/// One that the check mentions, or one made of parts that are easily taken for others.
pub fn any<P: Program>(draw: &mut Draw<'_, P>) -> Url {
    if draw.rng.below(16) < 5
        && let Some(url) = draw.rng.pick(draw.mentions.urls)
    {
        return Url((*url).to_string());
    }
    let parts = PARTS.iter().map(|(odds, some)| if maybe(draw.rng, *odds) { draw.rng.pick(some) } else { None });
    Url(parts.flatten().copied().collect())
}

/// One time in `odds`; of what is always there nothing is drawn.
fn maybe(rng: &mut Rng, odds: u64) -> bool {
    odds == 1 || rng.chance(1, odds)
}

/// Scheme, user, host, port, path, query and fragment: how rarely each is there, and what it is one of.
const PARTS: &[(u64, &[&str])] = &[
    (1, &["https://", "https://", "https://", "http://", "wss://", "postgres://"]),
    (8, &["ada@", "ada:pw@"]),
    (1, &["a.example", "b.example", "www.a.example", "localhost", "127.0.0.1", "10.0.0.1", "[::1]", "[2001:db8::1]"]),
    (4, &[":1", ":8080", ":8443", ":65535"]),
    (1, &["/", "/", "/a", "/a/b", "/a/", "/a%20b", "//a", "/a@b:1"]),
    (4, &["?a=1", "?a=1&b=%26", "?", "?a=/?@:"]),
    (8, &["#a", "#", "#a?b/c", "#a#b"]),
];
