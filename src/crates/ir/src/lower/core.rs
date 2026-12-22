//! `libs/core`: read with every program, lowered behind it, and the only source that may write the forms and types a
//! program is still refused ([`Lowerer::core`]).

use super::Lowerer;
use super::cx::R;
use super::decl::body_expr;
use super::library::form;
use super::scope::Binding;
use crate::core::{CoreHead, CoreIds, CoreSig, CoreTable};
use crate::error::IrError;
use crate::ids::*;
use crate::library::{LibFrom, Library};
use crate::num::Word;
use crate::program::*;
use crate::ty::{Bound, Brand, Generic, Scale, Ty, TyArg};
use spec_lang_syntax::ast::{self, ExprKind as AK, Tail};
use spec_lang_syntax::{SourceFile, SourceMap, parse_all};
use spec_lang_wire::Sha256;
use std::collections::BTreeMap;
use std::sync::Arc;

/// The module of the core library.
pub(super) const CORE: ModuleId = ModuleId(0);

const FILES: [(&str, &str); 2] = [
    ("vocab.slg", include_str!("../../../../../libs/core/vocab.slg")),
    ("members.slg", include_str!("../../../../../libs/core/members.slg")),
];

/// `libs/core`, parsed.
pub(super) struct CoreSource {
    vocab: Arc<ast::File>,
    members: ast::File,
    hash: [u8; 32],
}

impl CoreSource {
    /// Its files come behind those of the program, so that no `FileId` there depends on them.
    pub(super) fn read(map: &mut SourceMap) -> Result<CoreSource, Vec<IrError>> {
        let mut hash = Sha256::new();
        let mut errors = Vec::new();
        let [vocab, members] = FILES.map(|(name, text)| {
            hash.part(name.as_bytes());
            hash.part(text.as_bytes());
            let id = map.add(SourceFile::new(format!("libs/core/{name}"), text.to_string(), 1));
            let (tree, wrong) = parse_all(id, text);
            errors.extend(wrong.iter().map(IrError::syntax));
            tree
        });
        if errors.is_empty() {
            Ok(CoreSource { vocab: Arc::new(vocab), members, hash: hash.finish() })
        } else {
            Err(errors)
        }
    }
}

/// The library before anything of it is read.
pub(super) fn library(hash: [u8; 32]) -> Library {
    Library { name: "core".into(), from: LibFrom::Bundled, hash, module: CORE }
}

type Entry<'t> = (DeclRef, &'t ast::Decl);

impl Lowerer {
    /// What `f` does, as `libs/core`: every form is open to it.
    pub(super) fn as_core<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        self.core = true;
        let out = f(self);
        self.core = false;
        out
    }

    /// Pass 2 for core: its types, functions and rules, behind the program's.
    pub(super) fn declare_core<'t>(&mut self, source: &'t CoreSource) -> Vec<Entry<'t>> {
        let first = CoreIds {
            first_type: TypeId(next_id(self.prog.types.len())),
            first_fn: FnId(next_id(self.prog.fns.len())),
            first_rule: RuleId(next_id(self.prog.rules.len())),
            first_handler: HandlerId(next_id(self.prog.handlers.len())),
            first_note: NoteId(next_id(self.prog.notes.len())),
            ..CoreIds::default()
        };
        self.prog.core.ids = first;
        self.prog.core.library = library(source.hash);
        self.prog.modules[CORE.index()].ast = Some(source.vocab.clone());
        self.as_core(|lw| lw.declare_module(CORE, &source.vocab))
    }

    /// Pass 5 for core: signatures, then the members of the built-in types, which name its types.
    pub(super) fn core_signatures(&mut self, source: &CoreSource, decls: &[Entry<'_>]) {
        self.as_core(|lw| {
            decls.iter().for_each(|(d, decl)| lw.lower_signature(*d, decl));
            let done = lw.core_members(&source.members).and_then(|members| {
                lw.prog.core.members = members;
                lw.core_ids()
            });
            done.unwrap_or_else(|e| lw.err(e));
        });
    }

    /// Core's words and bodies. No body of the program is left to lower, so none can meet a word of core.
    pub(super) fn core_bodies(&mut self, source: &CoreSource, decls: &[Entry<'_>]) {
        self.as_core(|lw| {
            for d in source.vocab.decls.iter().filter(|d| is_word(d)) {
                lw.register_word(CORE, d, &BTreeMap::new()).unwrap_or_else(|e| lw.err(e));
            }
            decls.iter().for_each(|(d, decl)| lw.lower_decl_body(*d, decl));
        });
    }

    fn core_ids(&mut self) -> R<()> {
        let find = |name: &str| self.scopes.member(CORE, name);
        let ty = |name: &str| match find(name) {
            Some(Binding::Decl(DeclRef::Type(t))) => Ok(t),
            _ => Err(IrError::load(format!("libs/core declares no type `{name}`"))),
        };
        let (Some(Binding::Decl(DeclRef::Fn(now))), Some(Binding::Decl(DeclRef::Rule(crash)))) =
            (find("now"), find("crash"))
        else {
            return Err(IrError::load("libs/core declares no fn `now` or no rule `crash`"));
        };
        self.prog.core.ids = CoreIds {
            rounding: ty("Rounding")?,
            ordering: ty("Ordering")?,
            endian: ty("Endian")?,
            leg: ty("Leg")?,
            entry: ty("Entry")?,
            dead: ty("Dead")?,
            now,
            crash,
            ..self.prog.core.ids
        };
        Ok(())
    }

    /// `type List[T] { fn size -> Int; ... }`: the table [`CoreTable`].
    fn core_members(&mut self, file: &ast::File) -> R<CoreTable> {
        let mut table = CoreTable::default();
        for d in &file.decls {
            let head = CoreHead::named(&d.name.name).filter(|_| d.kind.dotted() == "type");
            let (Some(head), Tail::Children(members)) = (head, &d.tail) else {
                return Err(form(d.span, "a built-in type and its members: `type Text { fn size -> Int; }`"));
            };
            let this = Generic { name: "Self".into(), bound: Bound::Type, span: d.name.span };
            let mut scope = vec![this];
            scope.extend(self.generics_of(d)?);
            for m in members {
                let sig = self.core_member(m, &scope)?;
                if table.sigs.insert((head, m.name.name.clone()), sig).is_some() {
                    return Err(form(m.name.span, format!("`{}` is declared twice", m.name.name)));
                }
            }
        }
        Ok(table)
    }

    fn core_member(&mut self, d: &ast::Decl, scope: &[Generic]) -> R<CoreSig> {
        let kind = match d.kind.dotted().as_str() {
            "fn" => OpKind::Fn,
            "rule" => OpKind::Rule,
            other => return Err(form(d.kind.span, format!("a member is a fn or a rule, not a `{other}`"))),
        };
        let generics = self.generics_of(d)?;
        self.generics = scope.iter().chain(&generics).cloned().collect();
        let sig = self.core_sig(d, kind, generics);
        self.generics.clear();
        sig
    }

    fn core_sig(&mut self, d: &ast::Decl, kind: OpKind, generics: Vec<Generic>) -> R<CoreSig> {
        let (mut on_type, mut receiver, mut fails) = (false, None, Vec::new());
        for n in &d.notes {
            let args = n.args.as_deref().unwrap_or(&[]);
            match (n.path.dotted().as_str(), args) {
                ("on_type", []) => on_type = true,
                ("receiver", [ty]) => receiver = Some(self.lower_ty(CORE, &ty.value)?),
                ("fails", errors) => {
                    let names = errors.iter().map(|e| e.value.as_name().map(str::to_string));
                    fails = names.collect::<Option<_>>().ok_or_else(|| form(n.span, "`@fails` lists error names"))?;
                }
                _ => return Err(form(n.span, "a member has `@fails`, `@on_type` and `@receiver` only")),
            }
        }
        let params = if d.params.is_some() { Some(self.lower_params(CORE, d)?) } else { None };
        let result = self.lower_result(CORE, d)?.unwrap_or(Ty::Unit);
        Ok(CoreSig { kind, on_type, receiver, generics, params, result, fails, span: d.span })
    }

    /// `[T]`, `[K: Key]`, `[n: Int]`.
    pub(super) fn generics_of(&self, d: &ast::Decl) -> R<Vec<Generic>> {
        let one = |p: &ast::Param| {
            let bound = match p.ty.as_ref().map(|t| t.as_name()) {
                None => Bound::Type,
                Some(Some("Dim")) => Bound::Dim,
                Some(Some("Currency")) => Bound::Currency,
                Some(Some("Int")) => Bound::Int,
                Some(Some("Number")) if self.core => Bound::Number,
                Some(Some("Key")) if self.core => Bound::Key,
                Some(_) => return Err(IrError::unsupported(p.span, "this bound of a generic parameter")),
            };
            Ok(Generic { name: p.name.name.clone(), bound, span: p.span })
        };
        d.generics.iter().flatten().map(one).collect()
    }

    /// The types only core may write; `None` for one that any source may.
    pub(super) fn core_ty(&mut self, m: ModuleId, e: &ast::Expr) -> R<Option<Ty>> {
        Ok(Some(match &e.kind {
            AK::Name(n) => {
                if let Some(i) = self.generics.iter().position(|g| g.name == *n) {
                    return Ok(Some(Ty::Param(next_id(i))));
                }
                match n.as_str() {
                    "Bytes" => Ty::Bytes,
                    "Time" => Ty::Time,
                    "Regex" => Ty::Regex,
                    "Token" => Ty::Token,
                    "Float" => Ty::Float,
                    "Decimal" => Ty::Decimal(Scale::Exact),
                    word => match Word::named(word) {
                        Some(w) => Ty::Word(w),
                        None => return Ok(None),
                    },
                }
            }
            AK::Arrow(params, result) => {
                let params = match &params.kind {
                    AK::Group { args, .. } if args.len() != 1 => {
                        args.iter().map(|a| self.lower_ty(m, &a.value)).collect::<R<_>>()?
                    }
                    _ => vec![self.lower_ty(m, params)?],
                };
                Ty::Func(params, Box::new(self.lower_ty(m, result)?))
            }
            AK::Index(base, args) => {
                let one = match args.as_slice() {
                    [one] => Some(&one.value),
                    _ => None,
                };
                match (base.as_name(), one) {
                    (Some("Range"), Some(of)) => Ty::RangeOf(Box::new(self.lower_ty(m, of)?)),
                    (Some("Id"), Some(of)) => match self.lower_ty(m, of)? {
                        Ty::Param(i) => Ty::Id(Brand::Param(i)),
                        Ty::Named(t, _) => Ty::Id(Brand::Type(t)),
                        _ => return Err(form(of.span, "an id is of a declared type")),
                    },
                    (Some(name), _) => match self.scopes.member(m, name) {
                        Some(Binding::Decl(DeclRef::Type(t))) if !self.prog.ty(t).generics.is_empty() => {
                            let args = args.iter().map(|a| Ok(TyArg::Ty(self.lower_ty(m, &a.value)?)));
                            Ty::Named(t, args.collect::<R<_>>()?)
                        }
                        _ => return Ok(None),
                    },
                    (None, _) => return Ok(None),
                }
            }
            _ => return Ok(None),
        }))
    }

    /// `note every(d: Time) = next_every;`: the function that says when it falls due.
    pub(super) fn timer_of(&self, d: &ast::Decl) -> R<Meaning> {
        let next = body_expr(d).and_then(|e| e.as_name()).and_then(|n| self.scopes.member(CORE, n));
        match next {
            Some(Binding::Decl(DeclRef::Fn(f))) => Ok(Meaning::Timer(f)),
            _ => Err(form(d.span, "a timer names the fn that gives its next time")),
        }
    }
}

/// A declaration of core that adds a word, not a name of its module.
pub(super) fn is_word(d: &ast::Decl) -> bool {
    matches!(d.kind.dotted().as_str(), "note" | "handler")
}

/// `use core;` finds the module every program has, never the directory it was made from.
pub(super) fn is_core(name: &str) -> bool {
    name == "core"
}

#[cfg(test)]
mod tests {
    use crate::core::{CoreHead, CoreTable};
    use crate::program::{Meaning, OpKind};
    use crate::{Body, DeclRef, EngineOp, ModuleId, Native, Program, Ty, TyText, load_sources};

    fn program() -> Program {
        let src = "pub type Leg = left | right;\nfn half(n: Int) -> Int = n;\nconst floor = 1;\n";
        load_sources(vec![("m".into(), "m.slg".into(), src.into())]).unwrap_or_else(|f| panic!("{}", f.render()))
    }

    #[test]
    fn every_declaration_of_core_is_behind_the_programs() {
        let p = program();
        let ids = p.core.ids;
        assert_eq!(p.ty(ids.first_type).info.name, "Rounding");
        assert_eq!(p.func(ids.now).info.name, "now");
        assert!(matches!(p.rule(ids.crash).body, Body::Native(Native::Engine(EngineOp::Crash))));
        assert!(p.own().all(|d| p.info(d).module != ModuleId(0)));
        assert_eq!(p.own().count(), 3);
        assert!(p.own().all(|d| match d {
            DeclRef::Type(t) => t < ids.first_type,
            DeclRef::Fn(f) => f < ids.first_fn,
            _ => true,
        }));
        assert_eq!(p.find_decl("Leg").map(|d| p.qualified(p.info(d))), Ok("m.Leg".to_string()));
        assert!(p.find_decl("now").is_err());
    }

    #[test]
    fn its_words_are_performed_by_the_toolchain() {
        let p = program();
        let words = p.words(&p.core.library);
        let ops = words.handlers.iter().flat_map(|h| &p.handler(*h).ops);
        assert!(ops.clone().all(|o| o.native.is_some()), "an operation without a meaning");
        assert_eq!(ops.count(), 12);
        let notes = words.notes.iter().map(|n| p.note(*n));
        let timers = notes.filter_map(|n| match n.meaning {
            Meaning::Timer(f) => Some((n.info.name.as_str(), p.func(f).info.name.as_str())),
            _ => None,
        });
        assert_eq!(timers.collect::<Vec<_>>(), [("every", "next_every"), ("tick", "next_tick")]);
    }

    fn sig(p: &Program, table: &CoreTable, head: CoreHead, name: &str) -> String {
        let sig = table.get(head, name).unwrap();
        let text = TyText { p, name: &|d| p.info(d).name.clone(), claim: &str::to_string };
        let params = sig.params.as_ref().map(|ps| {
            let one = ps.iter().map(|x| format!("{}: {}", x.name, text.ty(&x.ty)));
            format!("({})", one.collect::<Vec<_>>().join(", "))
        });
        format!("{}{} -> {}", sig.fails.join(" "), params.unwrap_or_default(), text.ty(&sig.result))
    }

    /// `_0` is the receiver, `_1` the items, `_2` the member's own.
    #[test]
    fn a_member_has_the_types_its_row_writes() {
        let p = program();
        let sig = |head, name| sig(&p, &p.core.members, head, name);
        assert_eq!(sig(CoreHead::List, "find"), "(p: _1 -> Bool) -> Option[_1]");
        assert_eq!(sig(CoreHead::List, "fold"), "(start: _2, f: (_2, _1) -> _2) -> _2");
        assert_eq!(sig(CoreHead::Text, "size"), " -> Int");
        assert_eq!(sig(CoreHead::Map, "entries"), " -> List[Entry[_1, _2]]");
        assert_eq!(sig(CoreHead::Int, "div"), "DivByZero(b: Int, mode: Rounding) -> Int");
        assert_eq!(sig(CoreHead::Text, "matches"), "(r: Regex) -> Bool");
        let join = p.core.members.get(CoreHead::List, "join").unwrap();
        assert_eq!(join.receiver, Some(Ty::List(Box::new(Ty::Text))));
        assert!(p.core.members.get(CoreHead::Word, "wrap").unwrap().on_type);
        assert_eq!(p.core.members.get(CoreHead::Set, "remove").unwrap().kind, OpKind::Rule);
    }

    #[test]
    fn a_member_that_takes_a_function_or_changes_a_place_is_known_by_name() {
        let p = program();
        let named = |ask: fn(&CoreTable, &str) -> bool| {
            let names = p.core.members.sigs.keys().map(|(_, n)| n.as_str()).filter(|n| ask(&p.core.members, n));
            names.collect::<std::collections::BTreeSet<_>>().into_iter().collect::<Vec<_>>().join(" ")
        };
        let takes = "all any filter find flat_map fold group_by map max min position sort sum";
        assert_eq!(named(CoreTable::takes_fn), takes);
        assert_eq!(named(CoreTable::changes_place), "insert push remove");
    }
}
