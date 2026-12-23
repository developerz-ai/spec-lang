//! Which declaration of one program is which of the other, and which of its fields, variants and parameters.

use spec_lang_engine::display::show_ty;
use spec_lang_ident::{Index, Moves};
use spec_lang_ir::*;
use std::collections::BTreeMap;

/// One of the two programs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Which {
    Old,
    New,
}

impl Which {
    pub(super) const BOTH: [Which; 2] = [Which::Old, Which::New];

    pub(super) fn other(self) -> Which {
        match self {
            Which::Old => Which::New,
            Which::New => Which::Old,
        }
    }

    pub(super) fn i(self) -> usize {
        match self {
            Which::Old => 0,
            Which::New => 1,
        }
    }
}

/// Two programs, the old one first.
#[derive(Debug)]
pub(crate) struct Pairs<'p> {
    pub(super) programs: [&'p Program; 2],
    /// A declaration has the same identity in both, also one that somebody renamed without a word in the lock file.
    pub(super) indexes: [Index; 2],
    there: [BTreeMap<DeclRef, DeclRef>; 2],
}

impl<'p> Pairs<'p> {
    pub(crate) fn of(programs: [&'p Program; 2], old: &Index, new: &Index) -> Self {
        let found = Moves::found(old, new);
        let new = if found.is_empty() {
            new.clone()
        } else {
            let mut ids: BTreeMap<String, String> =
                new.decls.iter().filter(|d| d.id != d.name).map(|d| (d.name.clone(), d.id.clone())).collect();
            ids.extend(found.into_iter().filter_map(|(from, to)| Some((to, old.by_name(&from)?.id.clone()))));
            Index::of(programs[1], &Moves::new(ids))
        };
        let indexes = [old.clone(), new];
        let [a, b] = Which::BOTH.map(|w| identities(programs[w.i()], &indexes[w.i()]));
        let [p, q] = programs;
        let of_new: BTreeMap<(&str, &str), DeclRef> =
            b.iter().map(|(d, id)| ((q.kind_of(*d), id.as_str()), *d)).collect();
        let pairs = a.iter().filter_map(|(d, id)| Some((*d, *of_new.get(&(p.kind_of(*d), id.as_str()))?)));
        let there: BTreeMap<DeclRef, DeclRef> = pairs.collect();
        let back = there.iter().map(|(a, b)| (*b, *a)).collect();
        Pairs { programs, indexes, there: [there, back] }
    }

    pub(crate) fn program(&self, which: Which) -> &'p Program {
        self.programs[which.i()]
    }

    pub(crate) fn index(&self, which: Which) -> &Index {
        &self.indexes[which.i()]
    }

    /// What `d` of one program is in the other.
    pub(crate) fn there(&self, from: Which, d: DeclRef) -> Option<DeclRef> {
        self.there[from.i()].get(&d).copied()
    }

    /// Every declaration that is in both, in the order of the old one's tables.
    pub(crate) fn all(&self) -> impl Iterator<Item = [DeclRef; 2]> {
        self.there[0].iter().map(|(a, b)| [*a, *b])
    }

    pub(super) fn state(&self, from: Which, s: StateId) -> Option<StateId> {
        if let DeclRef::State(s) = self.there(from, DeclRef::State(s))? { Some(s) } else { None }
    }

    pub(super) fn type_of(&self, from: Which, t: TypeId) -> Option<TypeId> {
        let (p, q) = (self.program(from), self.program(from.other()));
        if t == p.option_type {
            return Some(q.option_type);
        }
        if t == p.result_type {
            return Some(q.result_type);
        }
        if let DeclRef::Type(t) = self.there(from, DeclRef::Type(t))? { Some(t) } else { None }
    }
}

/// Every declaration of a program, those of core and the words of libraries too, with the name it is known by.
fn identities(p: &Program, index: &Index) -> Vec<(DeclRef, String)> {
    fn each(n: usize, of: impl Fn(u32) -> DeclRef) -> impl Iterator<Item = DeclRef> {
        (0..n).filter_map(|i| u32::try_from(i).ok()).map(of)
    }
    let all = each(p.types.len(), |i| DeclRef::Type(TypeId(i)))
        .chain(each(p.consts.len(), |i| DeclRef::Const(ConstId(i))))
        .chain(each(p.states.len(), |i| DeclRef::State(StateId(i))))
        .chain(each(p.fns.len(), |i| DeclRef::Fn(FnId(i))))
        .chain(each(p.rules.len(), |i| DeclRef::Rule(RuleId(i))))
        .chain(each(p.tests.len(), |i| DeclRef::Test(TestId(i))))
        .chain(each(p.laws.len(), |i| DeclRef::Law(LawId(i))))
        .chain(each(p.apps.len(), |i| DeclRef::App(AppId(i))))
        .chain(each(p.events.len(), |i| DeclRef::Event(EventId(i))))
        .chain(each(p.flows.len(), |i| DeclRef::Flow(FlowId(i))))
        .chain(each(p.handlers.len(), |i| DeclRef::Handler(HandlerId(i))))
        .chain(each(p.pretends.len(), |i| DeclRef::Pretend(PretendId(i))))
        .chain(each(p.notes.len(), |i| DeclRef::Note(NoteId(i))))
        .chain(each(p.kinds.len(), |i| DeclRef::Kind(KindId(i))))
        .chain(each(p.devices.len(), |i| DeclRef::Device(DeviceId(i))));
    all.map(|d| (d, index.get(d).map_or_else(|| p.qualified(p.info(d)), |e| e.id.clone()))).collect()
}

/// Something with a name and a type at a place in a list: a field, a parameter.
pub(super) struct Part<'a> {
    pub(super) name: &'a str,
    /// The type as it is written, to compare with one of another program.
    pub(super) ty: String,
}

pub(super) fn fields<'a>(p: &Program, of: &'a [Field]) -> Vec<Part<'a>> {
    of.iter().map(|f| Part { name: &f.name, ty: show_ty(p, &f.ty) }).collect()
}

pub(super) fn params<'a>(p: &Program, of: &[&'a Param]) -> Vec<Part<'a>> {
    of.iter().map(|x| Part { name: &x.name, ty: show_ty(p, &x.ty) }).collect()
}

/// Which of `old` is which of `new`, by their places: those of one name; then, of what is left, those at one place with
/// one type, which are taken to be renamed.
pub(super) fn matched(old: &[Part<'_>], new: &[Part<'_>]) -> Vec<(usize, usize)> {
    let place = |all: &[Part<'_>], name: &str| all.iter().position(|x| x.name == name);
    let mut pairs = Vec::new();
    for (i, x) in old.iter().enumerate() {
        if let Some(j) = place(new, x.name) {
            pairs.push((i, j));
        } else if let Some(y) = new.get(i)
            && place(old, y.name).is_none()
            && x.ty == y.ty
        {
            pairs.push((i, i));
        }
    }
    pairs
}
