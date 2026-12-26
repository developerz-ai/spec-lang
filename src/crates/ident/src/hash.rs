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

    /// Whether `text` is this hash as it is written.
    pub fn is_written(&self, text: &str) -> bool {
        text.len() == 64 && text.as_bytes().as_chunks().0.iter().zip(self.0).all(|(two, b)| *two == digits(b))
    }
}

fn digits(b: u8) -> [u8; 2] {
    [b >> 4, b & 15].map(|digit| b"0123456789abcdef"[usize::from(digit)])
}

/// The parts of a hash to come, as [`Hash::of`] takes them, in one text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Parts(Vec<u8>);

impl Parts {
    /// One part, which is these texts joined.
    pub(crate) fn push(&mut self, texts: &[&[u8]]) {
        let len: usize = texts.iter().map(|t| t.len()).sum();
        self.0.extend_from_slice(&(len as u64).to_be_bytes());
        texts.iter().for_each(|t| self.0.extend_from_slice(t));
    }

    pub(crate) fn hash(&self) -> Hash {
        let mut h = Sha256::new();
        h.bytes(&self.0);
        Hash(h.finish())
    }

    /// Each part, in order.
    pub(crate) fn iter(&self) -> impl Iterator<Item = &[u8]> {
        let mut rest = self.0.as_slice();
        std::iter::from_fn(move || {
            let (len, after) = rest.split_first_chunk::<8>()?;
            let (part, after) = after.split_at_checked(usize::try_from(u64::from_be_bytes(*len)).ok()?)?;
            rest = after;
            Some(part)
        })
    }
}

/// All 64 digits.
impl fmt::Display for Hash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut text = [0; 64];
        for (two, b) in text.as_chunks_mut().0.iter_mut().zip(self.0) {
            *two = digits(b);
        }
        f.write_str(std::str::from_utf8(&text).map_err(|_| fmt::Error)?)
    }
}

impl fmt::Debug for Hash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self}")
    }
}

/// All 64 digits, in lower case, as they are printed.
impl FromStr for Hash {
    type Err = HandleError;

    fn from_str(text: &str) -> Result<Hash, HandleError> {
        let malformed = || HandleError::Malformed(text.to_string());
        if text.len() != 64 || !text.bytes().all(is_digit) {
            return Err(malformed());
        }
        let mut hash = [0; 32];
        for (to, digits) in hash.iter_mut().zip(text.as_bytes().chunks(2)) {
            let digits = std::str::from_utf8(digits).map_err(|_| malformed())?;
            *to = u8::from_str_radix(digits, 16).map_err(|_| malformed())?;
        }
        Ok(Hash(hash))
    }
}

/// A hexadecimal digit in lower case.
fn is_digit(b: u8) -> bool {
    matches!(b, b'0'..=b'9' | b'a'..=b'f')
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
    /// A declaration to the letter, its layout and comments included: what an edit of it is based on.
    Written,
}

impl Space {
    /// The handle of a hash in this space.
    pub fn of(self, hash: Hash) -> Handle {
        Handle { space: self, hash }
    }
}

/// Every space and its letter.
const LETTERS: [(Space, char); 10] = [
    (Space::Body, 'b'),
    (Space::Iface, 'i'),
    (Space::Law, 'l'),
    (Space::Test, 't'),
    (Space::Program, 'g'),
    (Space::Object, 'o'),
    (Space::Replay, 'c'),
    (Space::Fix, 'f'),
    (Space::Claim, 'p'),
    (Space::Written, 'w'),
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
            (digits.bytes().all(is_digit) && (FEWEST..=64).contains(&digits.len()))
                .then(|| Prefix { space: *space, digits: digits.to_string() })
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
    /// The digits that were written.
    pub fn digits(&self) -> &str {
        &self.digits
    }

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
