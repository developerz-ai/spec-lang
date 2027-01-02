//! A type as source writes it; what no source can write, by the word the language has for it.

use crate::ty::{Type, TypeArg};
use spec_lang_ir::{DeclRef, ModuleId, Program, RuleId, Ty, TyArg, TyText};
use std::cell::Cell;

/// `ty` as the text of module `home` has it. `None` where that has no name for a part of it.
pub(crate) fn type_in(p: &Program, home: ModuleId, ty: &Ty) -> Option<String> {
    let unseen = Cell::new(false);
    let name = |d: DeclRef| {
        p.name_in(home, d).unwrap_or_else(|| {
            unseen.set(true);
            String::new()
        })
    };
    let text = TyText { p, name: &name, claim: &str::to_string }.ty(ty);
    (!unseen.get()).then_some(text)
}

impl Type {
    /// `Map[Text, List[Int]]`. What is not known is `_`.
    pub fn text(&self, p: &Program) -> String {
        self.in_words(p, &[])
    }

    /// This type as the text of module `home` has it behind a `let`, `List[shop.Item]`. `None` for one that no `let` writes,
    /// as a function, which is no data, and for one with a name that the module has no `use` for, or that is a library's.
    pub fn text_in(&self, p: &Program, home: ModuleId) -> Option<String> {
        let is_none = |t: &Type| match t {
            Type::Func(..) | Type::RangeOf(_) | Type::Param(_) | Type::Never | Type::Error => true,
            Type::Named(id, _) => p.module(p.ty(*id).info.module).library.is_some() || p.is_core(&p.ty(*id).info),
            _ => false,
        };
        let written = if self.any(&is_none) { None } else { self.written() };
        type_in(p, home, &written?)
    }

    /// [`Type::text`] inside a declaration with these generic parameters.
    pub(crate) fn in_words(&self, p: &Program, generics: &[&str]) -> String {
        let one = |t: &Type| t.in_words(p, generics);
        let of = |word: &str, inner: &Type| format!("{word}[{}]", one(inner));
        let all = |ts: &[Type]| ts.iter().map(one).collect::<Vec<_>>().join(", ");
        let rules = |rules: &[RuleId]| {
            let names: Vec<&str> = rules.iter().map(|r| p.rule(*r).info.name.as_str()).collect();
            names.join(" | ")
        };
        match self {
            Type::Unit => written(p, &Ty::Unit),
            Type::Bool => written(p, &Ty::Bool),
            Type::Text => written(p, &Ty::Text),
            Type::Bytes => written(p, &Ty::Bytes),
            Type::Time => written(p, &Ty::Time),
            Type::Regex => written(p, &Ty::Regex),
            Type::Url => written(p, &Ty::Url),
            Type::Date => written(p, &Ty::Date),
            Type::Token => written(p, &Ty::Token),
            Type::Data => written(p, &Ty::Data),
            Type::Int(unit) => written(p, &Ty::qty(Ty::Int, unit.clone())),
            Type::Float(unit) => written(p, &Ty::qty(Ty::Float, unit.clone())),
            Type::Decimal(scale, unit) => written(p, &Ty::qty(Ty::Decimal(*scale), unit.clone())),
            Type::Word(w) => written(p, &Ty::Word(*w)),
            Type::Param(i) => match generics.get(*i as usize) {
                Some(name) => (*name).to_string(),
                None => written(p, &Ty::Param(*i)),
            },
            Type::Id(t) => of("Id", t),
            Type::Brand(name) => name.clone(),
            Type::Named(id, args) => {
                let name = &p.ty(*id).info.name;
                let arg = |a: &TypeArg| match a {
                    TypeArg::Ty(t) => one(t),
                    TypeArg::Dim(d) => argument(p, TyArg::Dim(d.clone())),
                };
                match args.as_slice() {
                    [] => name.clone(),
                    args => format!("{name}[{}]", args.iter().map(arg).collect::<Vec<_>>().join(", ")),
                }
            }
            Type::Option(t) => of("Option", t),
            Type::List(t) => of("List", t),
            Type::Set(t) => of("Set", t),
            Type::Map(k, v) => format!("Map[{}, {}]", one(k), one(v)),
            Type::Tuple(ts) => format!("({}{}", all(ts), if ts.len() == 1 { ",)" } else { ")" }),
            Type::Group(ts) => {
                let named = |(name, t): &(String, Type)| format!("{name}: {}", one(t));
                format!("({})", ts.iter().map(named).collect::<Vec<_>>().join(", "))
            }
            Type::RangeOf(t) => of("Range", t),
            Type::Func(params, result) => match params.as_slice() {
                [from] if !matches!(from, Type::Func(..)) => format!("{} -> {}", one(from), one(result)),
                _ => format!("({}) -> {}", all(params), one(result)),
            },
            Type::Atomic(t) => of("Atomic", t),
            Type::Array(t, n) => format!("Array[{}, {}]", one(t), one(n)),
            Type::Size(n) => argument(p, TyArg::Size(n.clone())),
            Type::Result(t) => of("Result", t),
            Type::Failure => "an error".into(),
            Type::Event(set) => format!("a call of {}", rules(set)),
            Type::Reply(set) => format!("a reply of {}", rules(set)),
            Type::Step(set) => format!("a step of {}", rules(set)),
            Type::Trace(set) => format!("Trace[{}]", rules(set)),
            Type::World(_) => "a world".into(),
            Type::Never => "no value".into(),
            Type::Var(_) | Type::Error => "_".into(),
        }
    }
}

/// A declared type as its source writes it.
pub(crate) fn written(p: &Program, t: &Ty) -> String {
    TyText { p, name: &|d: DeclRef| p.info(d).name.clone(), claim: &str::to_string }.ty(t)
}

/// A unit or a size, taken out of the brackets of a type that has nothing else.
fn argument(p: &Program, a: TyArg) -> String {
    let text = written(p, &Ty::Named(p.option_type, vec![a]));
    let inner = text.split_once('[').and_then(|(_, rest)| rest.strip_suffix(']'));
    inner.unwrap_or(&text).to_string()
}
