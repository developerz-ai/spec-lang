//! Layouts in memory: records whose fields stand as bytes where the declaration says (`docs/idea/14-systems.md`).

use super::Program;
use crate::ids::TypeId;
use crate::num::Word;
use crate::ty::ClaimUse;
use spec_lang_syntax::Span;

/// `layout Page(...)`, one that is no device.
#[derive(Debug)]
pub struct LayoutDecl {
    pub ty: TypeId,
    /// `@endian(little)`, and without the note.
    pub little: bool,
    /// `@size(n)`: what the parts come to, whatever is in them.
    pub size: Option<u64>,
    pub parts: Vec<Part>,
    /// That the parts come to the size, and are as many as others say: over `self`, where their types leave it open.
    pub claim: Option<ClaimUse>,
}

/// A field, or bytes that only take room.
#[derive(Clone, Debug)]
pub struct Part {
    /// Its index in the record; `None` where the name begins with `_`.
    pub field: Option<u32>,
    pub form: Form,
    /// `@at(n)`: where it says that it stands.
    pub at: Option<u64>,
    pub span: Span,
}

/// How a value stands as bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Form {
    Word(Word),
    /// One byte, 0 or 1.
    Bool,
    /// `Bit`, a `Bool`, and `Bits[n]`, a whole number: they share bytes with the ones beside them.
    Bits {
        width: u32,
        is_bool: bool,
    },
    /// `Bytes[n]`.
    Bytes(u64),
    /// `Array[T, n]`.
    Array(Box<Form>, u64),
    /// `Array[T, count]`: as many as that field says, which is before it.
    Counted(Box<Form>, u32),
    /// `Bytes[count]`: as many as that field says.
    Run(u32),
    /// `Rest`: what is left.
    Rest,
    /// Another layout, of one size.
    Layout(TypeId),
}

impl Form {
    /// Whether two values of it may take different room.
    pub fn is_open(&self) -> bool {
        matches!(self, Form::Counted(..) | Form::Run(_) | Form::Rest)
    }
}

/// Of a field whose room is open: where its size comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Open {
    /// As many items as the field `count` says, of `each` bytes.
    Counted { count: u32, each: u64 },
    /// What is left.
    Rest,
}

impl Program {
    pub fn layout_of(&self, ty: TypeId) -> Option<&LayoutDecl> {
        self.layouts.iter().find(|l| l.ty == ty)
    }

    /// How many bytes every value of `form` takes; `None` where that depends on the value. The lowering has refused a
    /// layout inside itself.
    pub fn room(&self, form: &Form) -> Option<u64> {
        match form {
            Form::Word(w) => Some(u64::from(w.bits() / 8)),
            Form::Bool => Some(1),
            Form::Bytes(n) => Some(*n),
            Form::Array(of, n) => self.room(of)?.checked_mul(*n),
            Form::Layout(t) => self.layout_of(*t)?.room(self),
            Form::Bits { .. } | Form::Counted(..) | Form::Run(_) | Form::Rest => None,
        }
    }
}

impl LayoutDecl {
    /// How many bytes every value of it takes.
    pub fn room(&self, p: &Program) -> Option<u64> {
        if self.parts.iter().any(|x| x.form.is_open()) { self.size } else { self.least(p) }
    }

    /// The fields whose room is open, by their indexes.
    pub fn open(&self, p: &Program) -> Vec<(u32, Open)> {
        let open = |part: &Part| match &part.form {
            Form::Counted(of, count) => Some((part.field?, Open::Counted { count: *count, each: p.room(of)? })),
            Form::Run(count) => Some((part.field?, Open::Counted { count: *count, each: 1 })),
            Form::Rest => Some((part.field?, Open::Rest)),
            _ => None,
        };
        self.parts.iter().filter_map(open).collect()
    }

    /// What the parts of one size come to.
    pub fn least(&self, p: &Program) -> Option<u64> {
        let (mut bytes, mut bits) = (0_u64, 0_u64);
        for part in &self.parts {
            match &part.form {
                Form::Bits { width, .. } => bits += u64::from(*width),
                form if form.is_open() => {}
                form => bytes = bytes.checked_add(p.room(form)?)?,
            }
        }
        bytes.checked_add(bits / 8)
    }
}
