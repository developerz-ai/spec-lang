//! Where a program keeps what, read off the types of its states: what a guess can speak of, as a law writes it.

use crate::story::{one_of, words};
use spec_lang_engine::Value;
use spec_lang_engine::display::show_in;
use spec_lang_ir::*;
use std::rc::Rc;

/// A field of a field of a field is nobody's law.
const DEEP: usize = 2;

/// How a value of a state is come to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Of {
    /// It is there once.
    One,
    /// Under each key of a map.
    Each,
    /// It is a key of a map.
    Key,
    /// It is in a list or a set.
    Item,
}

/// Values of one type in a state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Place {
    pub(super) state: StateId,
    pub(super) of: Of,
    /// The fields that lead on from there.
    pub(super) path: Vec<String>,
    /// As it is declared.
    pub(super) ty: Ty,
}

impl Place {
    fn fields(&self) -> String {
        self.path.iter().map(|f| format!(".{f}")).collect()
    }
}

/// One way a value can be: a variant, `some`, true, zero.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Case {
    test: Test,
    /// `sold`.
    pub(super) words: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Test {
    Same(String),
    Fits(String),
    True,
    False,
}

impl Case {
    /// That what stands at `at` is so.
    pub(super) fn holds(&self, at: &str) -> String {
        match &self.test {
            Test::Same(v) => format!("{at} == {v}"),
            Test::Fits(pattern) => format!("{at}.is({pattern})"),
            Test::True => at.to_string(),
            Test::False => format!("not {at}"),
        }
    }

    /// The variant as a value, when it holds nothing.
    pub(super) fn value(&self) -> Option<&str> {
        if let Test::Same(v) = &self.test { Some(v) } else { None }
    }
}

/// A number that a world has once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Measure {
    pub(super) state: StateId,
    /// Behind the name of the state: `.values.sum(it.balance)`.
    pub(super) how: String,
    pub(super) words: String,
    /// What it counts in: the type of it without claims.
    pub(super) unit: Ty,
    /// It adds up many.
    pub(super) is_sum: bool,
}

/// The names of a program as a law of the module `home` writes them.
#[derive(Clone, Copy)]
pub(super) struct Names<'p> {
    pub(super) p: &'p Program,
    pub(super) home: ModuleId,
}

/// The type of a number: `Int` for `1..=9` and for `Int where self >= 0`.
pub(super) fn unit(p: &Program, ty: &Ty) -> Option<Ty> {
    let (open, _) = open(p, ty);
    match &*open {
        Ty::Int | Ty::Time | Ty::Date | Ty::Decimal(_) | Ty::Qty(..) | Ty::Word(_) => Some(open.into_owned()),
        Ty::Range(r) => unit(p, &r.base),
        _ => None,
    }
}

/// Whether `sum` adds values of it.
fn adds_up(unit: &Ty) -> bool {
    matches!(unit, Ty::Int | Ty::Decimal(_) | Ty::Qty(..))
}

impl<'p> Names<'p> {
    /// The states of the home module.
    pub(super) fn states(&self) -> Vec<StateId> {
        let decls = self.p.module(self.home).decls.iter();
        decls.filter_map(|d| if let DeclRef::State(s) = d { Some(*s) } else { None }).collect()
    }

    pub(super) fn ty(&self, s: StateId) -> Ty {
        open(self.p, &self.p.state(s).ty).0.into_owned()
    }

    /// The state in the world `w`.
    pub(super) fn state(&self, s: StateId, w: &str) -> String {
        format!("{w}.{}", self.p.state(s).info.name)
    }

    /// One of what the state holds: `seat`.
    pub(super) fn one(&self, s: StateId) -> String {
        one_of(&self.p.state(s).info.name)
    }

    pub(super) fn many(&self, s: StateId) -> String {
        words(&self.p.state(s).info.name)
    }

    /// Nothing of `unit`, as a law writes it: `0`, `0m`.
    pub(super) fn zero(&self, unit: &Ty) -> Option<String> {
        let none = Value::Int(0);
        let none = match unit {
            Ty::Int => none,
            Ty::Qty(_, dim) => Value::Qty(Rc::new(none), Rc::new(dim.clone())),
            _ => return None,
        };
        Some(show_in(self.p, LabelSet::NONE, &none, self.home))
    }

    /// The place in the world `w`; `k` is the key, or the item itself.
    pub(super) fn at(&self, place: &Place, w: &str, k: &str) -> String {
        let of = self.state(place.state, w);
        let from = match place.of {
            Of::One => of,
            Of::Each => format!("{of}[{k}]"),
            Of::Key | Of::Item => k.to_string(),
        };
        from + &place.fields()
    }

    /// `claim` of every one that `w` has, by the name `k`: a key, or the item itself.
    pub(super) fn every(&self, place: &Place, w: &str, k: &str, claim: &str) -> String {
        let of = self.state(place.state, w);
        match place.of {
            Of::One => claim.to_string(),
            Of::Each | Of::Key => format!("{of}.keys.all({k} => {claim})"),
            Of::Item => format!("{of}.all({k} => {claim})"),
        }
    }

    /// The life of a task, a seat, lift's floor.
    pub(super) fn words(&self, place: &Place) -> String {
        let field = words(&place.path.join(" "));
        match (place.of, field.is_empty()) {
            (Of::One, true) => self.many(place.state),
            (Of::One, false) => format!("the {field} of {}", self.many(place.state)),
            (Of::Key, true) => format!("a key of {}", self.many(place.state)),
            (_, true) => format!("{} {}", article(&self.one(place.state)), self.one(place.state)),
            (_, false) => format!("the {field} of {} {}", article(&self.one(place.state)), self.one(place.state)),
        }
    }

    /// Every place in a state, the whole first, then its fields.
    pub(super) fn places(&self, state: StateId) -> Vec<Place> {
        let mut out = Vec::new();
        let place = |of, ty: &Ty| Place { state, of, path: Vec::new(), ty: ty.clone() };
        match self.ty(state) {
            Ty::Map(k, v) => {
                self.with_fields(place(Of::Each, &v), &mut out);
                self.with_fields(place(Of::Key, &k), &mut out);
            }
            Ty::List(x) | Ty::Set(x) => self.with_fields(place(Of::Item, &x), &mut out),
            ty => self.with_fields(place(Of::One, &ty), &mut out),
        }
        out
    }

    fn with_fields(&self, place: Place, out: &mut Vec<Place>) {
        let fields: Vec<Place> = match (self.record(&place.ty), place.path.len() < DEEP) {
            (Some(fields), true) => fields
                .into_iter()
                .map(|(name, ty)| Place { path: [&place.path[..], &[name]].concat(), ty, ..place.clone() })
                .collect(),
            _ => Vec::new(),
        };
        out.push(place);
        fields.into_iter().for_each(|f| self.with_fields(f, out));
    }

    /// The fields of a record that anybody may see: a law about a labelled one could not show what breaks it.
    fn record(&self, ty: &Ty) -> Option<Vec<(String, Ty)>> {
        let (open, _) = open(self.p, ty);
        let Ty::Named(t, args) = &*open else { return None };
        let TypeDef::Record(fields) = &self.p.ty(*t).def else { return None };
        let shown = fields.iter().filter(|f| self.p.labels_of(&f.labels, &f.ty).is_empty());
        Some(shown.map(|f| (f.name.to_string(), f.ty.subst(args).into_owned())).collect())
    }

    /// The ways a value of `ty` can be, by variant. None for a type with one variant, or with none.
    pub(super) fn cases(&self, ty: &Ty) -> Vec<Case> {
        let (open, _) = open(self.p, ty);
        let case = |test, words: &str| Case { test, words: words.to_string() };
        match &*open {
            Ty::Bool => vec![case(Test::True, "true"), case(Test::False, "false")],
            Ty::Option(_) => vec![case(Test::Fits("Some(_)".into()), "there"), case(Test::Same("none".into()), "none")],
            Ty::Named(t, _) => {
                let TypeDef::Sum(variants) = &self.p.ty(*t).def else { return Vec::new() };
                if variants.len() < 2 {
                    return Vec::new();
                }
                let one = |(tag, v): (u32, &Variant)| {
                    let name = show_in(self.p, LabelSet::NONE, &Value::Variant(*t, tag, Rc::default()), self.home);
                    let test = if v.fields.is_empty() {
                        Test::Same(name)
                    } else {
                        Test::Fits(format!("{name}({})", vec!["_"; v.fields.len()].join(", ")))
                    };
                    case(test, &words(&v.name))
                };
                (0..).zip(variants).map(one).collect()
            }
            _ => Vec::new(),
        }
    }

    /// What a value of `ty` holds in one of its variants: the pattern that calls it `x`, its type, the variant, and how
    /// it is called there.
    pub(super) fn held(&self, ty: &Ty) -> Vec<(String, Ty, String, String)> {
        let (open, _) = open(self.p, ty);
        match &*open {
            Ty::Option(of) => vec![("Some(x)".into(), (**of).clone(), "there".into(), "value".into())],
            Ty::Named(t, args) => {
                let TypeDef::Sum(variants) = &self.p.ty(*t).def else { return Vec::new() };
                let mut out = Vec::new();
                for (tag, v) in (0..).zip(variants) {
                    let name = show_in(self.p, LabelSet::NONE, &Value::Variant(*t, tag, Rc::default()), self.home);
                    for (i, f) in v.fields.iter().enumerate() {
                        let binds = (0..v.fields.len()).map(|j| if i == j { "x" } else { "_" }).collect::<Vec<_>>();
                        let ty = f.ty.subst(args).into_owned();
                        out.push((format!("{name}({})", binds.join(", ")), ty, words(&v.name), words(&f.name)));
                    }
                }
                out
            }
            _ => Vec::new(),
        }
    }

    /// The numbers that a world has of a state: itself, or what it adds up to, and how many there are.
    pub(super) fn measures(&self, state: StateId) -> Vec<Measure> {
        let mut out = Vec::new();
        for place in self.places(state) {
            let Some(unit) = unit(self.p, &place.ty) else { continue };
            let how = match (place.of, place.path.is_empty()) {
                (Of::One, _) => place.fields(),
                (Of::Each, true) => ".values.sum()".into(),
                (Of::Each, false) => format!(".values.sum(it{})", place.fields()),
                (Of::Item, true) => ".sum()".into(),
                (Of::Item, false) => format!(".sum(it{})", place.fields()),
                (Of::Key, _) => continue,
            };
            let is_sum = place.of != Of::One;
            if is_sum && !adds_up(&unit) {
                continue;
            }
            let words = match (place.of, place.path.is_empty()) {
                (Of::One, _) => self.words(&place),
                (_, true) => format!("the sum of {}", self.many(state)),
                (_, false) => format!("the {} of all {} together", words(&place.path.join(" ")), self.many(state)),
            };
            out.push(Measure { state, how, words, unit, is_sum });
        }
        if matches!(self.ty(state), Ty::Map(..) | Ty::List(_) | Ty::Set(_)) {
            let words = format!("the number of {}", self.many(state));
            out.push(Measure { state, how: ".size".into(), words, unit: Ty::Int, is_sum: true });
        }
        out
    }

    pub(super) fn measured(&self, m: &Measure, w: &str) -> String {
        self.state(m.state, w) + &m.how
    }
}

pub(super) fn article(word: &str) -> &'static str {
    let begins_with_a_you = ["us", "uni", "eu", "one"].iter().any(|sound| word.starts_with(sound));
    if word.starts_with(['a', 'e', 'i', 'o', 'u']) && !begins_with_a_you { "an" } else { "a" }
}
