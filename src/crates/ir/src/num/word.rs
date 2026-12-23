//! Integers of a fixed width.

/// `u8 ... i64`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Word {
    U8,
    U16,
    U32,
    U64,
    I8,
    I16,
    I32,
    I64,
}

impl Word {
    pub const ALL: [Word; 8] = [Word::U8, Word::U16, Word::U32, Word::U64, Word::I8, Word::I16, Word::I32, Word::I64];

    pub fn named(name: &str) -> Option<Word> {
        Word::ALL.into_iter().find(|w| w.name() == name)
    }

    pub fn name(self) -> &'static str {
        match self {
            Word::U8 => "u8",
            Word::U16 => "u16",
            Word::U32 => "u32",
            Word::U64 => "u64",
            Word::I8 => "i8",
            Word::I16 => "i16",
            Word::I32 => "i32",
            Word::I64 => "i64",
        }
    }

    pub fn bits(self) -> u32 {
        match self {
            Word::U8 | Word::I8 => 8,
            Word::U16 | Word::I16 => 16,
            Word::U32 | Word::I32 => 32,
            Word::U64 | Word::I64 => 64,
        }
    }

    pub fn signed(self) -> bool {
        matches!(self, Word::I8 | Word::I16 | Word::I32 | Word::I64)
    }

    pub fn min(self) -> i128 {
        if self.signed() { -(1 << (self.bits() - 1)) } else { 0 }
    }

    pub fn max(self) -> i128 {
        (1 << (self.bits() - u32::from(self.signed()))) - 1
    }

    /// The low bits of `n`, read as two's complement when signed.
    pub fn wrap(self, n: i128) -> i128 {
        let spare = i128::BITS - self.bits();
        if self.signed() { n << spare >> spare } else { n & self.max() }
    }
}
