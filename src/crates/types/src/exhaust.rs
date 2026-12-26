//! Whether the arms of a `match` leave a value out, and whether one of them never runs (`docs/idea/30-type-rules.md`,
//! section 6). The test is the usual one on a matrix of patterns: a row for each arm, a column for each part of the
//! value still to be looked at. Each question is asked once for each constructor of the first column.

use crate::ty::Type;
use spec_lang_ir::{
    ERR_TAG, ExprKind, Field, NONE_TAG, OK_TAG, PatArg, Pattern, Program, RuleId, SOME_TAG, Ty, TyArg, TypeDef, TypeId,
    Variant, open,
};
use std::borrow::Cow;
use std::collections::BTreeSet;

/// How many questions one `match` may take before it is given up.
const MOST: usize = 100_000;

/// How many missing values are named.
const SAID: usize = 4;

/// The type of a column. One that is written keeps its ranges: `1`, `2` and `3` are all of a `1..=3`.
#[derive(Clone, Debug)]
pub(crate) enum Column<'p> {
    Written(Cow<'p, Ty>),
    Found(Type),
}

/// What a value is made with.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Ctor {
    Bool(bool),
    Variant(TypeId, u32),
    /// A tuple, a record or `()`: there is one.
    Whole(Option<TypeId>),
    Rule(RuleId),
    /// Every whole number of the range, both ends included.
    Ints(i128, i128),
    Text(String),
    /// With the record type that declares its data.
    Error(String, Option<TypeId>),
    /// A value that no arm names: of a type with no end, any other one.
    Other,
}

/// A pattern as the test sees it.
#[derive(Clone, Debug)]
enum Pat {
    Any,
    Made(Ctor, Vec<Pat>),
    /// Matches some values, and nobody can say here which: a comparison with a local.
    Some,
}

/// The constructors of a column, with the types of what each holds.
enum Space<'p> {
    All(Vec<(Ctor, Vec<Column<'p>>)>),
    Ints(i128, i128),
    /// No end of them, or none that a pattern can name.
    Open,
}

/// What is wrong with the arms of a `match`.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Fault {
    /// These values have no arm.
    Missing(Vec<Missing>),
    /// So have these, and more.
    MissingMore(Vec<Missing>),
    /// The arm of this number never runs: those before it take its values, the one that is named all of them.
    Dead(usize, Option<usize>),
    /// The arm of this number never runs: no value of the type is like that.
    Never(usize),
    /// The question is too large.
    GivenUp,
}

/// Values without an arm.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Missing {
    /// The pattern that takes them; `_` is every other one.
    pub(crate) shown: String,
    /// The arm to write for them, up to its `;`: it binds what they hold and leaves its answer open.
    pub(crate) arm: String,
}

/// What is wrong with `arms` against a value of type `of`. `is_name` says which names mean something where they stand: an
/// arm to write binds none of them, for it would compare.
pub(crate) fn faults(p: &Program, of: Column<'_>, arms: &[&Pattern], is_name: &dyn Fn(&str) -> bool) -> Vec<Fault> {
    let is_unknown = match &of {
        Column::Written(t) => p.holds_unknown(t),
        Column::Found(t) => t.any(&|t| match t {
            Type::Error => true,
            Type::Named(id, _) => p.holds_unknown(&Ty::Named(*id, Vec::new())),
            _ => false,
        }),
    };
    if is_unknown {
        return Vec::new();
    }
    let rows = arms.iter().map(|a| vec![pat(p, a)]).collect();
    let mut test = Test { p, left: MOST };
    test.faults(rows, &[of], is_name).unwrap_or_else(|| vec![Fault::GivenUp])
}

struct Test<'p> {
    p: &'p Program,
    left: usize,
}

/// Every answer is `None` when the test gives up.
impl<'p> Test<'p> {
    fn faults(
        &mut self,
        mut rows: Vec<Vec<Pat>>,
        columns: &[Column<'p>],
        is_name: &dyn Fn(&str) -> bool,
    ) -> Option<Vec<Fault>> {
        let mut out = Vec::new();
        for (i, row) in rows.iter().enumerate() {
            if self.uncovered(&rows[..i], row, columns)?.is_some() {
                continue;
            }
            if self.uncovered(&[], row, columns)?.is_none() {
                out.push(Fault::Never(i));
                continue;
            }
            let mut by = None;
            for (j, one) in rows[..i].iter().enumerate() {
                if by.is_none() && self.uncovered(std::slice::from_ref(one), row, columns)?.is_none() {
                    by = Some(j);
                }
            }
            out.push(Fault::Dead(i, by));
        }
        // One value without an arm, then one that an arm for the first does not take either, and so on.
        let mut missing = Vec::new();
        while missing.len() < SAID
            && let Some(value) = self.uncovered(&rows, &[Pat::Any], columns)?
        {
            let arm: Vec<Pat> = value.into_iter().map(Pat::into_arm).collect();
            missing.extend(arm.iter().map(|x| self.missing(x, is_name)));
            rows.push(arm);
        }
        if missing.len() == SAID && self.uncovered(&rows, &[Pat::Any], columns)?.is_some() {
            out.push(Fault::MissingMore(missing));
        } else if !missing.is_empty() {
            out.push(Fault::Missing(missing));
        }
        Some(out)
    }

    /// A value, a part for each column, that `q` matches and none of `rows` does.
    fn uncovered(&mut self, rows: &[Vec<Pat>], q: &[Pat], columns: &[Column<'p>]) -> Option<Option<Vec<Pat>>> {
        self.left = self.left.checked_sub(1)?;
        let (Some((head, others)), Some((column, rest))) = (q.split_first(), columns.split_first()) else {
            return Some(rows.is_empty().then(Vec::new));
        };
        let heads: Vec<&Pat> = rows.iter().filter_map(|r| r.first()).chain([head]).collect();
        for (ctor, holds) in self.asked(&heads, head, column) {
            let n = holds.len();
            let special = |row: &Vec<Pat>| {
                let (first, others) = row.split_first()?;
                let mut inside = first.inside(&ctor, n)?;
                inside.extend_from_slice(others);
                Some(inside)
            };
            let rows: Vec<Vec<Pat>> = rows.iter().filter_map(special).collect();
            // What nobody can say here is asked as if it matched: such an arm runs unless the others take everything.
            let mut asked = head.inside(&ctor, n).unwrap_or_else(|| vec![Pat::Any; n]);
            asked.extend_from_slice(others);
            let columns: Vec<Column<'p>> = holds.into_iter().chain(rest.iter().cloned()).collect();
            if let Some(mut value) = self.uncovered(&rows, &asked, &columns)? {
                let others = value.split_off(n);
                let mut found = vec![Pat::Made(ctor, value)];
                found.extend(others);
                return Some(Some(found));
            }
        }
        Some(None)
    }

    /// The constructors to ask about in a column where the arms have `heads`: those that `head` matches, and no more
    /// than the arms tell apart.
    fn asked(&self, heads: &[&Pat], head: &Pat, column: &Column<'p>) -> Vec<(Ctor, Vec<Column<'p>>)> {
        let named = || heads.iter().filter_map(|x| if let Pat::Made(ctor, _) = x { Some(ctor) } else { None });
        if named().next().is_none() {
            return vec![(Ctor::Other, Vec::new())];
        }
        let all = match self.space(column) {
            Space::All(all) => all,
            Space::Ints(lo, hi) => pieces(lo, hi, named()).into_iter().map(|piece| (piece, Vec::new())).collect(),
            Space::Open => {
                let mut all = vec![(Ctor::Other, Vec::new())];
                for ctor in named() {
                    if all.iter().all(|(c, _)| c != ctor) {
                        all.push((ctor.clone(), self.data(ctor)));
                    }
                }
                all
            }
        };
        match head {
            Pat::Made(only, _) => all.into_iter().filter(|(ctor, _)| only.covers(ctor)).collect(),
            Pat::Any | Pat::Some => all,
        }
    }

    /// What a constructor holds that only its name says: the data of an error.
    fn data(&self, ctor: &Ctor) -> Vec<Column<'p>> {
        match ctor {
            Ctor::Error(_, Some(ty)) => self.fields(*ty, &[]),
            _ => Vec::new(),
        }
    }

    fn space(&self, column: &Column<'p>) -> Space<'p> {
        let p = self.p;
        let written = |t: &Ty| Column::Written(Cow::Owned(t.clone()));
        let found = |t: &Type| Column::Found(t.clone());
        let option = |of: Column<'p>| {
            let ctor = |tag| Ctor::Variant(p.option_type, tag);
            Space::All(vec![(ctor(SOME_TAG), vec![of]), (ctor(NONE_TAG), Vec::new())])
        };
        let result = |of: Type| {
            let ctor = |tag| Ctor::Variant(p.result_type, tag);
            let ok = (ctor(OK_TAG), vec![Column::Found(of)]);
            Space::All(vec![ok, (ctor(ERR_TAG), vec![Column::Found(Type::Failure)])])
        };
        let whole = |of: Option<TypeId>, parts| Space::All(vec![(Ctor::Whole(of), parts)]);
        let calls = |rules: &[RuleId]| {
            let params = |r: &RuleId| p.rule(*r).params.iter().map(|x| Column::Written(Cow::Borrowed(&x.ty))).collect();
            Space::All(rules.iter().map(|r| (Ctor::Rule(*r), params(r))).collect())
        };
        let t = match column {
            Column::Written(t) => t.clone(),
            Column::Found(Type::Option(t)) => return option(found(t)),
            Column::Found(Type::Tuple(ts)) => return whole(None, ts.iter().map(found).collect()),
            Column::Found(Type::Result(t)) => return result((**t).clone()),
            // The rules of a reply may give different types; an arm that reads one says of which.
            Column::Found(Type::Reply(_)) => return result(Type::Error),
            Column::Found(Type::Event(rules)) => return calls(rules),
            Column::Found(t) => match t.written() {
                Some(t) => Cow::Owned(t),
                None => return Space::Open,
            },
        };
        let (t, _) = open(p, t);
        match &*t {
            Ty::Unit => whole(None, Vec::new()),
            Ty::Bool => Space::All(vec![(Ctor::Bool(true), Vec::new()), (Ctor::Bool(false), Vec::new())]),
            Ty::Option(t) => option(written(t)),
            Ty::Tuple(ts) => whole(None, ts.iter().map(written).collect()),
            Ty::Int => Space::Ints(i128::MIN, i128::MAX),
            Ty::Range(r) if r.base == Ty::Int => match r.whole() {
                Ok((lo, hi)) => Space::Ints(lo, if r.inclusive { hi } else { hi.saturating_sub(1) }),
                Err(_) => Space::Open,
            },
            Ty::Named(ty, args) => match &p.ty(*ty).def {
                TypeDef::Record(_) => whole(Some(*ty), self.fields(*ty, args)),
                TypeDef::Sum(variants) => {
                    let one = |(tag, v): (u32, &'p Variant)| (Ctor::Variant(*ty, tag), columns(&v.fields, args));
                    Space::All((0..).zip(variants).map(one).collect())
                }
                TypeDef::Rules(set) => calls(&set.rules),
                TypeDef::Alias(_) => Space::Open,
            },
            _ => Space::Open,
        }
    }

    fn fields(&self, record: TypeId, args: &[TyArg]) -> Vec<Column<'p>> {
        match &self.p.ty(record).def {
            TypeDef::Record(fields) => columns(fields, args),
            _ => Vec::new(),
        }
    }

    /// `x` as a source writes it.
    fn missing(&self, x: &Pat, is_name: &dyn Fn(&str) -> bool) -> Missing {
        let mut words = vec!["on".to_string()];
        self.words(x, &mut words);
        if words.len() == 1 {
            words.push("rest".into());
        }
        let mut bound = BTreeSet::new();
        let pattern = self.text(x, None, &mut |name| {
            let binds = !is_name(name) && bound.insert(name.to_string());
            if binds { name.to_string() } else { "_".into() }
        });
        Missing { shown: self.text(x, None, &mut |_| "_".into()), arm: format!("{pattern} => ?{}", words.join("_")) }
    }

    /// What tells these values from others, in words: `held`, `3`.
    fn words(&self, x: &Pat, out: &mut Vec<String>) {
        let Pat::Made(ctor, parts) = x else { return };
        let number = |n: &i128| if *n < 0 { format!("minus_{}", n.unsigned_abs()) } else { n.to_string() };
        match ctor {
            Ctor::Bool(b) => out.push(b.to_string()),
            Ctor::Variant(ty, tag) => {
                if let TypeDef::Sum(variants) = &self.p.ty(*ty).def {
                    out.extend(variants.get(*tag as usize).map(|v| snake(&v.name)));
                }
            }
            Ctor::Rule(r) => out.push(self.p.rule(*r).info.name.clone()),
            Ctor::Ints(lo, hi) if lo == hi => out.push(number(lo)),
            Ctor::Ints(lo, hi) => out.extend([number(lo), "to".into(), number(hi)]),
            Ctor::Error(name, _) => out.push(snake(name)),
            Ctor::Whole(_) | Ctor::Text(_) | Ctor::Other => {}
        }
        parts.iter().for_each(|x| self.words(x, out));
    }

    /// `x` as a pattern. `bind` is asked what to write for a part that may be anything, which is the field `name`.
    fn text(&self, x: &Pat, name: Option<&str>, bind: &mut dyn FnMut(&str) -> String) -> String {
        let p = self.p;
        let Pat::Made(ctor, parts) = x else { return name.map_or_else(|| "_".into(), bind) };
        let fields = fields_of(p, ctor);
        let parts: Vec<String> =
            parts.iter().enumerate().map(|(i, x)| self.text(x, fields.get(i).copied(), bind)).collect();
        let named = |name: &str| if parts.is_empty() { name.into() } else { format!("{name}({})", parts.join(", ")) };
        match ctor {
            Ctor::Bool(b) => b.to_string(),
            Ctor::Variant(ty, tag) => match &p.ty(*ty).def {
                TypeDef::Sum(variants) => named(variants.get(*tag as usize).map_or("_", |v| &v.name)),
                _ => "_".into(),
            },
            Ctor::Whole(Some(ty)) => named(&p.ty(*ty).info.name),
            Ctor::Whole(None) if parts.len() == 1 => format!("({},)", parts.join(", ")),
            Ctor::Whole(None) => format!("({})", parts.join(", ")),
            Ctor::Rule(r) => named(&p.rule(*r).info.name),
            Ctor::Ints(lo, hi) if lo == hi => lo.to_string(),
            Ctor::Ints(lo, hi) => format!("{lo}..={hi}"),
            Ctor::Error(name, _) => named(name),
            Ctor::Text(_) | Ctor::Other => "_".into(),
        }
    }
}

impl Ctor {
    /// Whether a value made with `other` is one made with this.
    fn covers(&self, other: &Ctor) -> bool {
        match (self, other) {
            (Ctor::Ints(lo, hi), Ctor::Ints(from, to)) => lo <= from && to <= hi,
            _ => self == other,
        }
    }
}

impl Pat {
    /// The patterns of the `n` parts of a value made with `ctor`; `None` when this is not sure to match one.
    fn inside(&self, ctor: &Ctor, n: usize) -> Option<Vec<Pat>> {
        match self {
            Pat::Any => Some(vec![Pat::Any; n]),
            Pat::Made(own, parts) if own.covers(ctor) => Some(parts.clone()),
            Pat::Made(..) | Pat::Some => None,
        }
    }

    /// The arm to write for this value. One of a type with no end stands for all the others.
    fn into_arm(self) -> Pat {
        match self {
            Pat::Made(Ctor::Other | Ctor::Text(_) | Ctor::Ints(i128::MIN, _) | Ctor::Ints(_, i128::MAX), _) => Pat::Any,
            Pat::Made(ctor, parts) => {
                let parts: Vec<Pat> = parts.into_iter().map(Pat::into_arm).collect();
                let plain = matches!(ctor, Ctor::Whole(_)) && parts.iter().all(|x| matches!(x, Pat::Any));
                if plain { Pat::Any } else { Pat::Made(ctor, parts) }
            }
            Pat::Any | Pat::Some => Pat::Any,
        }
    }
}

/// `lo..=hi` cut wherever a pattern begins or ends.
fn pieces<'a>(lo: i128, hi: i128, named: impl Iterator<Item = &'a Ctor>) -> Vec<Ctor> {
    // Where a piece begins, after the first.
    let mut cuts = BTreeSet::new();
    for ctor in named {
        if let Ctor::Ints(from, to) = ctor {
            cuts.extend([Some(*from), to.checked_add(1)].into_iter().flatten().filter(|n| lo < *n && *n <= hi));
        }
    }
    let begins = std::iter::once(lo).chain(cuts.iter().copied());
    let ends = cuts.iter().map(|n| n - 1).chain([hi]);
    begins.zip(ends).filter(|(from, to)| from <= to).map(|(from, to)| Ctor::Ints(from, to)).collect()
}

fn columns<'p>(fields: &'p [Field], args: &[TyArg]) -> Vec<Column<'p>> {
    fields.iter().map(|f| Column::Written(f.ty.subst(args))).collect()
}

/// The names of what a value made with `ctor` holds; none where it holds nothing, or nothing with a name.
fn fields_of<'p>(p: &'p Program, ctor: &Ctor) -> Vec<&'p str> {
    let of = |fields: &'p [Field]| fields.iter().map(|f| f.name.as_str()).collect();
    match ctor {
        Ctor::Variant(ty, tag) if *ty == p.option_type => vec!["value"; usize::from(*tag == SOME_TAG)],
        Ctor::Variant(ty, tag) if *ty == p.result_type => vec![if *tag == OK_TAG { "value" } else { "error" }],
        Ctor::Variant(ty, tag) => match &p.ty(*ty).def {
            TypeDef::Sum(variants) => variants.get(*tag as usize).map_or_else(Vec::new, |v| of(&v.fields)),
            _ => Vec::new(),
        },
        Ctor::Whole(Some(ty)) | Ctor::Error(_, Some(ty)) => match &p.ty(*ty).def {
            TypeDef::Record(fields) => of(fields),
            _ => Vec::new(),
        },
        Ctor::Rule(r) => p.rule(*r).params.iter().map(|x| x.name.as_str()).collect(),
        Ctor::Bool(_) | Ctor::Whole(None) | Ctor::Ints(..) | Ctor::Text(_) | Ctor::Error(_, None) | Ctor::Other => {
            Vec::new()
        }
    }
}

/// `NoSuchSeat` as `no_such_seat`.
fn snake(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            out.push('_');
        }
        out.extend(c.to_lowercase());
    }
    out
}

fn pat(p: &Program, x: &Pattern) -> Pat {
    let made = |ctor| Pat::Made(ctor, Vec::new());
    // A field that is not named may be anything.
    let args = |args: &[PatArg], names: Vec<&str>| {
        let mut out = vec![Pat::Any; names.len()];
        for (i, a) in args.iter().enumerate() {
            let at = a.name.as_ref().map_or(Some(i), |name| names.iter().position(|n| n == name));
            if let Some(slot) = at.and_then(|i| out.get_mut(i)) {
                *slot = pat(p, &a.pattern);
            }
        }
        out
    };
    let with = |ctor: Ctor, given: &[PatArg]| {
        let parts = args(given, fields_of(p, &ctor));
        Pat::Made(ctor, parts)
    };
    match x {
        Pattern::Wild | Pattern::Bind(..) => Pat::Any,
        Pattern::Value(e) => match &e.kind {
            ExprKind::Unit => made(Ctor::Whole(None)),
            ExprKind::Bool(b) => made(Ctor::Bool(*b)),
            ExprKind::Int(n) => made(Ctor::Ints(*n, *n)),
            ExprKind::Text(t) => made(Ctor::Text(t.clone())),
            _ => Pat::Some,
        },
        Pattern::Variant { ty, tag, args, .. } => with(Ctor::Variant(*ty, *tag), args),
        Pattern::Record { ty, args, .. } => with(Ctor::Whole(Some(*ty)), args),
        Pattern::Tuple(items, _) => Pat::Made(Ctor::Whole(None), items.iter().map(|x| pat(p, x)).collect()),
        Pattern::Range { lo, hi, inclusive, .. } => match (lo.whole(), hi.whole()) {
            (Ok(lo), Ok(hi)) => made(Ctor::Ints(lo, if *inclusive { hi } else { hi.saturating_sub(1) })),
            _ => Pat::Some,
        },
        Pattern::Failure { error, args, .. } => with(Ctor::Error(error.name.clone(), error.ty), args),
        Pattern::Call { rule, args, .. } => with(Ctor::Rule(*rule), args),
    }
}
