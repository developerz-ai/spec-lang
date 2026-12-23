//! Another name for something, at every word that means it.

use super::words::replaced;
use super::{Files, is_name};
use crate::Loaded;
use crate::members::{Slot, words_for};
use crate::project::Project;
use spec_lang_ir::{DeclRef, NameTarget, NameUse, Param, Program, TypeDef};
use spec_lang_syntax::Span;
use std::collections::BTreeMap;

/// What can have another name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Named {
    /// A declaration, a variant or a local.
    Name(NameTarget),
    /// A parameter, by the word that declares it: its body knows it as a local.
    Param(Slot, Span),
    /// A field, by the word that declares it.
    Field(Slot, Span),
}

/// Every word that calls `what` by its name.
pub(crate) fn words(p: &Program, what: Named) -> Result<Vec<Span>, String> {
    let named = |to: NameTarget| p.names.iter().filter(move |n| n.to == to).map(|n| n.span);
    let mut out: Vec<Span> = match what {
        Named::Name(to) => named(to).collect(),
        Named::Param(slot, at) | Named::Field(slot, at) => {
            // A field is a local too where a use of a kind gives its data to a function.
            let mut words: Vec<Span> = [at].into_iter().chain(named(NameTarget::Local(at))).collect();
            for slot in declared_by(p, slot) {
                words.extend(words_for(p, slot, p.snippet(at))?);
            }
            words
        }
    };
    out.sort_by_key(|s| (s.file, s.lo));
    out.dedup();
    Ok(out)
}

/// The slots that the word which declares `slot` declares: of a use of a kind, one of each part that takes its data.
fn declared_by(p: &Program, slot: Slot) -> Vec<Slot> {
    let of = |d: DeclRef| -> Vec<(Slot, Span)> {
        let params = |params: &[Param]| (0..).zip(params).map(|(i, x)| (Slot::Param(d, i), x.span)).collect();
        match d {
            DeclRef::Fn(f) => params(&p.func(f).params),
            DeclRef::Rule(r) => params(&p.rule(r).params),
            DeclRef::Type(t) => match &p.ty(t).def {
                TypeDef::Record(fields) => (0..).zip(fields).map(|(i, x)| (Slot::Field(t, i), x.span)).collect(),
                _ => Vec::new(),
            },
            _ => Vec::new(),
        }
    };
    let decl = match slot {
        Slot::Param(d, _) => d,
        Slot::Field(t, _) | Slot::VariantField(t, ..) => DeclRef::Type(t),
    };
    let Some(x) = p.expansion(decl) else { return vec![slot] };
    let at = of(decl).into_iter().find(|(s, _)| *s == slot).map(|(_, at)| at);
    x.parts.iter().flat_map(|(_, part)| of(*part)).filter(|(_, span)| Some(*span) == at).map(|(s, _)| s).collect()
}

/// The files of the project in which something is called `to` instead, and the declarations that call a variant, a
/// parameter or a field so.
pub(crate) fn rename(
    project: &Project,
    loaded: &Loaded,
    what: Named,
    to: &str,
) -> Result<(Files, Vec<String>), String> {
    let p = &loaded.program;
    if !is_name(to) {
        return Err(format!("`{to}` is no name"));
    }
    if let Named::Name(to) = what {
        owned(p, to)?;
    }
    let mut new: BTreeMap<_, Vec<_>> = BTreeMap::new();
    let words = words(p, what)?;
    let holds = |d: &&DeclRef| {
        let own = p.info(**d).span;
        words.iter().any(|w| w.file == own.file && own.lo <= w.lo && w.hi <= own.hi)
    };
    let decls = p.modules.iter().flat_map(|m| &m.decls);
    let follow = match what {
        // A declaration and a local are hashed by what they are, the others by their names.
        Named::Name(NameTarget::Decl(_) | NameTarget::Local(_) | NameTarget::Module(_) | NameTarget::Op(_)) => {
            Vec::new()
        }
        Named::Name(NameTarget::Variant(..)) | Named::Param(..) | Named::Field(..) => {
            decls.filter(holds).map(|d| p.qualified(p.info(*d))).collect()
        }
    };
    for span in words {
        new.entry(span.file).or_default().push((span, to.to_string()));
    }
    let mut files = Files::new();
    for (file, words) in new {
        let Some(source) = p.sources.get(file) else { continue };
        // A word outside the project is its library's, and a library names nothing of the project.
        let Some(path) = project.path_of(&source.path) else { continue };
        files.insert(path, Some(replaced(&source.text, words)));
    }
    Ok((files, follow))
}

/// The program is the project's to change where `what` is declared.
fn owned(p: &Program, what: NameTarget) -> Result<(), String> {
    let decl = match what {
        NameTarget::Decl(d) => d,
        NameTarget::Variant(t, _) => DeclRef::Type(t),
        NameTarget::Local(_) => return Ok(()),
        NameTarget::Module(_) => return Err("a module is called like its file".into()),
        NameTarget::Op(_) => return Err("an operation is its handler's".into()),
    };
    let info = p.info(decl);
    if let Some(of) = p.expansion(decl).filter(|_| p.is_part(decl)) {
        return Err(format!("`{}` is a part that every `{}` has", info.name, of.word));
    }
    match &p.module(info.module).library {
        Some(library) => Err(format!("`{}` belongs to the library `{library}`", info.name)),
        None if p.is_core(info) => Err(format!("`{}` belongs to the language", info.name)),
        None => Ok(()),
    }
}

/// Every word means after a rename what it meant before: the first that does not, in the new program. A new name may
/// be one that a module, a `use` or a local has already.
pub(crate) fn strayed(before: &Program, after: &Program) -> Option<NameUse> {
    let nth = |p: &Program, n: &NameUse| match n.to {
        // A local is known by where it is bound, which moves with the text.
        NameTarget::Local(at) => Err(p.names.partition_point(|x| (x.span.file, x.span.lo) < (at.file, at.lo))),
        to => Ok(to),
    };
    let same = |(a, b): &(&NameUse, &NameUse)| nth(before, a) == nth(after, b);
    let differs = before.names.iter().zip(&after.names).find(|pair| !same(pair)).map(|(_, b)| *b);
    differs.or_else(|| after.names.get(before.names.len()).copied())
}

/// What `at` calls in declaration `d`: a parameter or field, a variant, a local.
pub(crate) fn bound(p: &Program, d: DeclRef, at: &str) -> Result<Named, String> {
    let own = p.info(d).span;
    let slots = slots(p, d).into_iter().filter(|(_, _, name)| name == at).map(|(slot, span, _)| match slot {
        Slot::Param(..) => Named::Param(slot, span),
        Slot::Field(..) | Slot::VariantField(..) => Named::Field(slot, span),
    });
    let mut found: Vec<(Named, Span)> = slots.map(|x| (x, x.at().unwrap_or(own))).collect();
    let here = |s: Span| s.file == own.file && own.lo <= s.lo && s.hi <= own.hi;
    for n in p.names.iter().filter(|n| here(n.span) && p.snippet(n.span) == at) {
        let binds = match n.to {
            NameTarget::Local(bound) => bound == n.span && !found.iter().any(|(_, s)| *s == bound),
            NameTarget::Variant(t, _) => d == DeclRef::Type(t),
            NameTarget::Decl(_) | NameTarget::Module(_) | NameTarget::Op(_) => false,
        };
        if binds {
            found.push((Named::Name(n.to), n.span));
        }
    }
    match found.as_slice() {
        [(one, _)] => Ok(*one),
        [] => Err(format!("it binds no `{at}`")),
        many => {
            let lines: Vec<String> = many.iter().map(|(_, s)| p.location(*s).line.to_string()).collect();
            Err(format!(
                "it binds `{at}` {} times, in lines {}: replace what has one of them",
                many.len(),
                lines.join(", ")
            ))
        }
    }
}

impl Named {
    fn at(self) -> Option<Span> {
        match self {
            Named::Name(_) => None,
            Named::Param(_, at) | Named::Field(_, at) => Some(at),
        }
    }
}

/// The parameters or fields `d` declares: each with its word, and what an edit calls it, `by` or `Held.by`.
pub(crate) fn slots(p: &Program, d: DeclRef) -> Vec<(Slot, Span, String)> {
    let Some(tree) = p.ast_of(d) else { return Vec::new() };
    let params = (0..).zip(tree.params.iter().flatten());
    match d {
        DeclRef::Fn(_) | DeclRef::Rule(_) | DeclRef::Test(_) => {
            params.map(|(i, x)| (Slot::Param(d, i), x.name.span, x.name.name.clone())).collect()
        }
        DeclRef::Type(t) => match &p.ty(t).def {
            TypeDef::Record(_) => params.map(|(i, x)| (Slot::Field(t, i), x.name.span, x.name.name.clone())).collect(),
            TypeDef::Sum(variants) => {
                let named = p.names.iter().filter_map(|n| match n.to {
                    NameTarget::Variant(of, tag)
                        if of == t
                            && tree.span.lo <= n.span.lo
                            && n.span.hi <= tree.span.hi
                            && n.span.file == tree.span.file =>
                    {
                        Some((tag, n.span))
                    }
                    _ => None,
                });
                let fields = named.flat_map(|(tag, word)| {
                    let variant = &variants[tag as usize];
                    (0..).zip(&variant.fields).filter_map(move |(i, f)| {
                        let at = crate::members::given(p, word, &f.name)?;
                        Some((Slot::VariantField(t, tag, i), at, format!("{}.{}", variant.name, f.name)))
                    })
                });
                fields.collect()
            }
            TypeDef::Alias(_) | TypeDef::Rules(_) => Vec::new(),
        },
        _ => Vec::new(),
    }
}
