//! Hashes, and the short handles that stand for them in a reply.

use spec_lang_wire::Sha256;
use std::fmt;
use std::str::FromStr;

/// A SHA-256.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Hash(pub [u8; 32]);

impl Hash {
    /// The hash of a list of texts, each apart from the next.
    pub(crate) fn of<'a>(parts: impl IntoIterator<Item = &'a [u8]>) -> Hash {
        let mut h = Sha256::new();
        parts.into_iter().for_each(|p| h.part(p));
        Hash(h.finish())
    }
}

/// All 64 digits.
impl fmt::Display for Hash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|b| write!(f, "{b:02x}"))
    }
}

impl fmt::Debug for Hash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self}")
    }
}

/// What a handle names. The letter keeps the hash of a body from being taken for that of an interface.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Space {
    /// A declaration as written, but a law or a test.
    Body,
    Iface,
    Law,
    Test,
    Program,
    /// A payload too large for a reply.
    Object,
    /// A counterexample.
    Replay,
    Fix,
    /// A claim and all it leans on.
    Claim,
}

/// Every space and its letter.
const LETTERS: [(Space, char); 9] = [
    (Space::Body, 'b'),
    (Space::Iface, 'i'),
    (Space::Law, 'l'),
    (Space::Test, 't'),
    (Space::Program, 'g'),
    (Space::Object, 'o'),
    (Space::Replay, 'c'),
    (Space::Fix, 'f'),
    (Space::Claim, 'p'),
];

impl fmt::Display for Space {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        LETTERS.iter().filter(|(s, _)| s == self).try_for_each(|(_, letter)| write!(f, "{letter}"))
    }
}

/// `b:41f0c3d2a9b8`: what a reply calls a thing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Handle {
    pub space: Space,
    pub hash: Hash,
}

/// How many digits a handle shows. More can be given back, and as few as [`FEWEST`].
const SHOWN: usize = 12;
const FEWEST: usize = 4;

impl fmt::Display for Handle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{:.SHOWN$}", self.space, self.hash.to_string())
    }
}

/// A handle as somebody writes it back: a space, and the first digits of a hash.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prefix {
    pub space: Space,
    digits: String,
}

/// Why a written handle names nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HandleError {
    /// Not a letter of a space, a colon, and 4 to 64 hexadecimal digits in lower case.
    Malformed(String),
    Unknown(String),
    /// Several hashes start so: write more digits.
    Ambiguous(String),
}

impl fmt::Display for HandleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HandleError::Malformed(text) => {
                write!(f, "`{text}` is not a handle: write a letter, a colon and at least {FEWEST} digits, as `b:41f0`")
            }
            HandleError::Unknown(text) => write!(f, "nothing has the handle `{text}`"),
            HandleError::Ambiguous(text) => write!(f, "`{text}` fits several hashes: write more digits"),
        }
    }
}

impl std::error::Error for HandleError {}

impl FromStr for Prefix {
    type Err = HandleError;

    fn from_str(text: &str) -> Result<Prefix, HandleError> {
        let parsed = || {
            let (letter, digits) = text.split_once(':')?;
            let (space, _) = LETTERS.iter().find(|(_, l)| letter.chars().eq([*l]))?;
            let hex = digits.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
            (hex && (FEWEST..=64).contains(&digits.len())).then(|| Prefix { space: *space, digits: digits.to_string() })
        };
        parsed().ok_or_else(|| HandleError::Malformed(text.to_string()))
    }
}

impl fmt::Display for Prefix {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.space, self.digits)
    }
}

impl Prefix {
    /// The things among `items` with the one hash that starts so. Several may share it: two bodies that say the same.
    pub fn find<T>(&self, items: impl IntoIterator<Item = (Handle, T)>) -> Result<Vec<T>, HandleError> {
        let fits = |h: &Handle| h.space == self.space && h.hash.to_string().starts_with(&self.digits);
        let found: Vec<(Handle, T)> = items.into_iter().filter(|(h, _)| fits(h)).collect();
        match found.first() {
            None => Err(HandleError::Unknown(self.to_string())),
            Some((one, _)) if found.iter().any(|(h, _)| h != one) => Err(HandleError::Ambiguous(self.to_string())),
            Some(_) => Ok(found.into_iter().map(|(_, item)| item).collect()),
        }
    }
}
