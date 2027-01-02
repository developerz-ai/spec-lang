//! What every program has without a `use`: `libs/core` (`docs/idea/28-standard-library.md`).
//!
//! `libs/core/vocab.slg` holds its declarations and words, `libs/core/members.slg` the signatures of what is called on a
//! value of a built-in type. The declarations are in module 0 and in the tables of the program, behind everything else
//! there, so that no id of a program depends on them. A program cannot name them yet.

use crate::ids::*;
use crate::library::Library;
use crate::program::{OpKind, Param};
use crate::ty::{Generic, Ty};
use spec_lang_syntax::Span;
use std::collections::BTreeMap;

#[derive(Debug)]
pub struct Core {
    pub library: Library,
    pub members: CoreTable,
    pub ids: CoreIds,
}

/// The declarations of `libs/core/vocab.slg` that the toolchain names.
#[derive(Clone, Copy, Debug, Default)]
pub struct CoreIds {
    pub rounding: TypeId,
    pub ordering: TypeId,
    pub endian: TypeId,
    pub leg: TypeId,
    pub entry: TypeId,
    pub dead: TypeId,
    pub now: FnId,
    pub crash: RuleId,
    /// Where the types and the functions of the program end: behind them are those the words of its libraries are made
    /// of ([`crate::Words::decls`]), then core's.
    pub first_type: TypeId,
    pub first_fn: FnId,
    /// Where core's own begin.
    pub first_rule: RuleId,
    pub first_handler: HandlerId,
    pub first_note: NoteId,
}

/// The built-in types that have members. The eight machine words are one, and so are `Decimal` and `Money`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum CoreHead {
    Int,
    Word,
    Decimal,
    Float,
    Time,
    Date,
    Url,
    Text,
    Bytes,
    List,
    Set,
    Map,
    Range,
    Id,
    Atomic,
    Array,
}

impl CoreHead {
    /// The name its members are listed under.
    pub fn named(name: &str) -> Option<CoreHead> {
        Some(match name {
            "Int" => CoreHead::Int,
            "Word" => CoreHead::Word,
            "Decimal" => CoreHead::Decimal,
            "Float" => CoreHead::Float,
            "Time" => CoreHead::Time,
            "Date" => CoreHead::Date,
            "Url" => CoreHead::Url,
            "Text" => CoreHead::Text,
            "Bytes" => CoreHead::Bytes,
            "List" => CoreHead::List,
            "Set" => CoreHead::Set,
            "Map" => CoreHead::Map,
            "Range" => CoreHead::Range,
            "Id" => CoreHead::Id,
            "Atomic" => CoreHead::Atomic,
            "Array" => CoreHead::Array,
            _ => return None,
        })
    }
}

/// The members of the built-in types: `xs.find(p)`, `t.size`.
#[derive(Debug, Default)]
pub struct CoreTable {
    pub sigs: BTreeMap<(CoreHead, String), CoreSig>,
}

/// One member. In its types `Param(0)` is `Self`, then come the arguments of the head (`T` of `List[T]`), then its own
/// generics.
#[derive(Debug)]
pub struct CoreSig {
    /// `Fn`, or `Rule`: it changes the place it is called on, and is a statement.
    pub kind: OpKind,
    /// `u8.wrap(300)`: called on the type's name.
    pub on_type: bool,
    /// `List[Text]` for `join`: the only receiver that has it.
    pub receiver: Option<Ty>,
    pub generics: Vec<Generic>,
    /// `None`: read without parentheses.
    pub params: Option<Vec<Param>>,
    pub result: Ty,
    /// The complete list; none, and it is total.
    pub fails: Vec<String>,
    pub span: Span,
}

impl CoreTable {
    pub fn get(&self, head: CoreHead, name: &str) -> Option<&CoreSig> {
        self.sigs.get(&(head, name.to_string()))
    }

    /// The members of one built-in type, by name.
    pub fn of(&self, head: CoreHead) -> impl Iterator<Item = (&str, &CoreSig)> {
        let from = (head, String::new());
        self.sigs.range(from..).take_while(move |((h, _), _)| *h == head).map(|((_, name), sig)| (name.as_str(), sig))
    }

    /// The names that some member fails with.
    pub fn failures(&self) -> impl Iterator<Item = &String> {
        self.sigs.values().flat_map(|sig| &sig.fails)
    }

    fn named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = (CoreHead, &'a CoreSig)> {
        self.sigs.iter().filter(move |((_, n), _)| n == name).map(|((head, _), sig)| (*head, sig))
    }

    /// Whether some built-in type has a member `name`.
    pub fn has(&self, name: &str) -> bool {
        self.named(name).next().is_some()
    }

    /// Whether some member `name` takes a function: an argument of it that mentions `it` is `it => argument`
    /// (card, Expressions).
    pub fn takes_fn(&self, name: &str) -> bool {
        let func = |p: &Param| matches!(p.ty, Ty::Func(..));
        self.named(name).any(|(_, sig)| sig.params.iter().flatten().any(func))
    }

    /// The types that a member `name` may ask for as its argument `at`, or as the one `named` so.
    pub fn asked<'a>(&'a self, name: &'a str, at: usize, named: Option<&'a str>) -> impl Iterator<Item = &'a Ty> {
        self.named(name).filter_map(move |(_, sig)| {
            let params = sig.params.as_ref()?;
            let param = match named {
                Some(n) => params.iter().find(|p| p.name == n),
                None => params.get(at),
            };
            param.map(|p| &p.ty)
        })
    }

    /// Whether `x.name(..)` changes the place `x`, so it is a statement. What changes an `Atomic` is a form of a
    /// `machine` body, not a member.
    pub fn changes_place(&self, name: &str) -> bool {
        self.named(name).any(|(head, sig)| sig.kind == OpKind::Rule && head != CoreHead::Atomic)
    }
}
