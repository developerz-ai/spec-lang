//! Declared types as code: one `conform` function per checked type (`conform.rs`), and one generator per type a
//! property, a law or a trace draws from (`draw.rs`), the engine's algorithm draw for draw. What a world holds of these
//! types is `seen.rs`.

use crate::code::{Code, Fx, match_stmt, of_word, word};
use crate::cx::Cx;
use crate::expr::int_lit;
use crate::names::ident;
use crate::value::drawn_text;
use spec_lang_emit::model::shown;
use spec_lang_ir::num::Word;
use spec_lang_ir::{Open, TypeId};
use spec_lang_lir::pending::UNPRINTED;
use spec_lang_lir::{DTy, Field, LTy, LabelKind, Layout, Lir, TypeDecl, TypeDef, set_of};
use std::fmt::Write;

/// The name of the function in `conform.rs` checking a value against `d` (never asked for a trivial `d`).
pub fn conform_fn(cx: &mut Cx<'_>, d: &DTy) -> String {
    cx.conforms.name(cx.lir, d)
}

/// The name of the generator in `draw.rs` for `d`.
pub fn gen_fn(cx: &mut Cx<'_>, d: &DTy) -> String {
    cx.gens.name(cx.lir, d)
}

fn m_arg(cx: &Cx<'_>, d: &DTy) -> &'static str {
    if cx.dty_m(d) { "m, " } else { "" }
}

/// A check of the value at `v` (an expression of type `&T`) against `d`: `if !c(&v)? { return Ok(false); }`.
fn sub_check(cx: &mut Cx<'_>, d: &DTy, v: &str) -> Option<String> {
    if cx.trivial(d) {
        return None;
    }
    let f = conform_fn(cx, d);
    Some(format!("if !{f}({}{v})? {{ return Ok(false); }}", m_arg(cx, d)))
}

fn conform_body(cx: &mut Cx<'_>, d: &DTy) -> Vec<String> {
    let lir = cx.lir;
    let mut out = Vec::new();
    match d {
        DTy::Range { lo, hi, inclusive } => {
            let op = if *inclusive { "..=" } else { ".." };
            out.push(format!("Ok(({}{op}{}).contains(v))", int_lit(*lo).text, int_lit(*hi).text));
            return out;
        }
        DTy::Between { of, lo, hi, inclusive } => {
            out.extend(sub_check(cx, of, "v"));
            let t = cx.lty(of);
            let fx = Fx::new(cx, None, false);
            let (lo, hi) = (fx.int(*lo, &t).operand(), fx.int(*hi, &t).operand());
            out.push(format!("Ok(({lo}{}{hi}).contains(v))", if *inclusive { "..=" } else { ".." }));
            return out;
        }
        DTy::FloatRange { of, lo, hi, inclusive } => {
            out.extend(sub_check(cx, of, "v"));
            let t = cx.lty(of);
            let (lo, hi) = (Code::lit(cx.float(lo.get())), Code::lit(cx.float(hi.get())));
            let fx = Fx::new(cx, None, false);
            let (lo, hi) = (fx.named(lo, &t).text, fx.named(hi, &t).text);
            out.push(format!("Ok(({lo}{}{hi}).contains(v))", if *inclusive { "..=" } else { ".." }));
            return out;
        }
        DTy::Len { of, lo, hi } => {
            out.extend(sub_check(cx, of, "v"));
            let size = match cx.lty(of) {
                LTy::Text => "v.chars().count()",
                LTy::Bytes => "v.0.len()",
                _ => "v.len()",
            };
            let fits = if lo == hi { format!("{size} == {lo}") } else { format!("({lo}..={hi}).contains(&{size})") };
            out.push(format!("Ok({fits})"));
            return out;
        }
        DTy::Option(x) => {
            if let Some(c) = sub_check(cx, x, "x") {
                let c = c.trim_start_matches("if ");
                out.push(format!("if let Opt::Some(x) = v && {c}"));
            }
        }
        DTy::List(x) | DTy::Array(x, _) | DTy::Set(x) => {
            if let Some(c) = sub_check(cx, x, "x") {
                out.push(format!("for x in v {{ {c} }}"));
            }
        }
        DTy::Map(k, x) => {
            if let Some(c) = sub_check(cx, k, "x") {
                out.push(format!("for x in v.keys() {{ {c} }}"));
            }
            if let Some(c) = sub_check(cx, x, "x") {
                out.push(format!("for x in v.values() {{ {c} }}"));
            }
        }
        DTy::Tuple(xs) => {
            for (i, x) in xs.iter().enumerate() {
                if let Some(c) = sub_check(cx, x, &format!("&v.{i}")) {
                    out.push(c);
                }
            }
        }
        DTy::Where(b, c) => {
            if let Some(line) = sub_check(cx, b, "v") {
                out.push(line);
            }
            let m = if cx.claim_m(*c) { "m, " } else { "" };
            let path = cx.names.path(None, lir.claim(*c).module, cx.names.claim(*c));
            let given = match (cx.is_claim_lent(*c), cx.copy(&cx.lty(d))) {
                (true, _) => "v",
                (_, true) => "*v",
                _ => "v.to_owned()",
            };
            out.push(format!("rt::holds({path}({m}{given}))"));
            return out;
        }
        DTy::Named(t) => match &lir.ty(*t).def {
            TypeDef::Alias { of } => {
                let f = conform_fn(cx, of);
                out.push(format!("{f}({}v)", m_arg(cx, of)));
                return out;
            }
            TypeDef::Record { fields } => {
                for (i, f) in (0..).zip(fields) {
                    if let Some(c) = sub_check(cx, &f.check, &format!("&{}", read(cx, *t, i, f))) {
                        out.push(c);
                    }
                }
            }
            TypeDef::Sum { variants } => {
                let path = cx.type_path(*t, None);
                let mut arms = Vec::new();
                for (tag, var) in (0..).zip(variants) {
                    let mut checks = Vec::new();
                    let mut names = Vec::new();
                    for (fi, f) in var.fields.iter().enumerate() {
                        let x = format!("x{fi}");
                        if let Some(c) = sub_check(cx, &f.check, &x) {
                            checks.push(c);
                            names.push(format!("{}: {x}", ident(&f.name)));
                        }
                    }
                    if !checks.is_empty() {
                        let pat = format!("{path}::{} {{ {}, .. }}", cx.names.variant(*t, tag), names.join(", "));
                        arms.push((pat, checks.join(" ")));
                    }
                }
                if !arms.is_empty() {
                    out.push(match_stmt("v", &arms, arms.len() < variants.len()));
                }
            }
            // An event is made only by a call of one of the rules: `Cx::trivial`.
            TypeDef::RuleSet { .. } | TypeDef::Template => {}
        },
        _ => {}
    }
    // `if !c(..)? { return Ok(false); } Ok(true)` is `c(..)`.
    match out.last().and_then(|l| l.strip_prefix("if !")).and_then(|l| l.strip_suffix("? { return Ok(false); }")) {
        Some(call) => {
            let call = call.to_string();
            out.pop();
            out.push(call);
        }
        None => out.push("Ok(true)".into()),
    }
    out
}

/// `conform.rs`: every registered check, including the ones registering more as they are printed.
pub fn conform_file(cx: &mut Cx<'_>) -> String {
    let mut out = Vec::new();
    let mut i = 0;
    while i < cx.conforms.items.len() {
        let (d, name) = cx.conforms.items[i].clone();
        let lty = cx.lty(&d);
        // A slice where Rust would borrow one: `&str`, `&[T]`.
        let t = match &lty {
            LTy::Text => "str".to_string(),
            LTy::List(x) => format!("[{}]", cx.ty(x, None)),
            other => cx.ty(other, None),
        };
        let m = if cx.dty_m(&d) { "m: &mut Machine, " } else { "" };
        let body = conform_body(cx, &d);
        out.push(format!(
            "/// Whether a value is of `{}`.\npub fn {name}({m}v: &{t}) -> R<bool> {{ {} }}",
            shown(cx.lir, &d),
            body.join(" ")
        ));
        i += 1;
    }
    out.join("\n\n")
}

/// The same for a place with these labels beside those around it.
pub fn draw_for(cx: &mut Cx<'_>, labels: &[LabelKind], d: &DTy) -> String {
    let v = draw(cx, d);
    match set_of(labels).bits() {
        0 => v,
        labels => format!("{{ let around = draw.go_under({labels}); let v = {v}; draw.come_from(around); v }}"),
    }
}

/// The draw of one parameter or one state, for the body of a function that has `m` and `draw`.
pub fn draw(cx: &mut Cx<'_>, d: &DTy) -> String {
    format!("crate::draw::{}(m, draw)?", gen_fn(cx, d))
}

/// The field of the record `v` as a place, or the number that it holds.
pub fn read(cx: &Cx<'_>, ty: TypeId, index: u32, f: &Field) -> String {
    let field = format!("v.{}", ident(&f.name));
    if cx.is_word(ty, index) { of_word(&field) } else { field }
}

/// The least and the greatest whole number of a range, under whatever name and claim.
pub fn ends(lir: &Lir, d: &DTy) -> Option<(i128, i128)> {
    match d {
        DTy::Range { lo, hi, inclusive } => Some((*lo, if *inclusive { *hi } else { hi.checked_sub(1)? })),
        DTy::Where(of, _) => ends(lir, of),
        DTy::Named(t) => match &lir.ty(*t).def {
            TypeDef::Alias { of } => ends(lir, of),
            _ => None,
        },
        _ => None,
    }
}

/// Whether the type itself can hold a value of its own type: what is inside one is a level further in.
fn is_recursive(cx: &Cx<'_>, d: &DTy) -> bool {
    matches!(d, DTy::Named(t) if cx.lir.ty(*t).recursive)
}

/// Whether a value of `d` may be drawn again: a number, a text, an id, a record, a sum with data, under any name and
/// claim. Of the others every value comes soon, or what they hold is drawn again.
pub fn repeats(cx: &Cx<'_>, d: &DTy) -> bool {
    match d {
        DTy::Text | DTy::Bytes | DTy::Token | DTy::Url | DTy::Id(_) | DTy::Where(..) | DTy::Len { .. } => true,
        _ if Number::of(d).is_some() => true,
        DTy::Named(t) => match &cx.lir.ty(*t).def {
            TypeDef::Alias { of } => repeats(cx, of),
            TypeDef::Record { .. } => true,
            TypeDef::Sum { variants } => variants.iter().any(|v| !v.fields.is_empty()),
            TypeDef::RuleSet { .. } | TypeDef::Template => false,
        },
        _ => false,
    }
}

/// The numbers a draw may lean on are of five kinds, and none leans on another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Number {
    Whole,
    /// A length of time, in nanoseconds.
    Length,
    /// A day of the calendar, in days from 1970-01-01.
    Day,
    /// With so many digits after the point, or with all of them.
    Amount(Option<u32>),
    Float,
}

impl Number {
    pub fn of(d: &DTy) -> Option<Number> {
        match d {
            DTy::Int | DTy::Word(_) | DTy::Range { .. } => Some(Number::Whole),
            DTy::Time => Some(Number::Length),
            DTy::Date => Some(Number::Day),
            DTy::Decimal { scale } => Some(Number::Amount(Some(*scale))),
            DTy::Exact => Some(Number::Amount(None)),
            DTy::Float | DTy::FloatRange { .. } => Some(Number::Float),
            DTy::Qty(x, _) | DTy::Between { of: x, .. } => Number::of(x),
            _ => None,
        }
    }

    /// Where they are kept once seen: the field of `Seen`, or its type and its field of `Typed`.
    pub fn list(self) -> (&'static str, Option<&'static str>) {
        match self {
            Number::Whole => ("ints", None),
            Number::Length => ("times", Some("Int")),
            Number::Day => ("dates", Some("Int")),
            Number::Amount(_) => ("amounts", Some("Exact")),
            Number::Float => ("floats", Some("Float")),
        }
    }

    /// Whether those of this kind are kept once seen: the generators draw one that leans on them, or time does, which goes
    /// near the moments that a world keeps (`rt::choice`).
    pub fn is_kept(self, cx: &Cx<'_>) -> bool {
        let list = |n: Number| n.list().0;
        let drawn = |n: Number| cx.gens.items.iter().any(|(d, _)| Number::of(d).is_some_and(|x| list(x) == list(n)));
        drawn(self) || self == Number::Length && time_passes(cx)
    }

    /// Keeps the one at `v`, a reference where it is `lent`, among those that `seen` has.
    pub fn keep(self, d: &DTy, v: &str, lent: bool, seen: &str, cx: &Cx<'_>) -> String {
        let t = cx.lty(d);
        let n = match &t {
            LTy::Word(_) if lent => format!("Int::from(*{v})"),
            LTy::Word(_) => format!("Int::from({v})"),
            _ if crate::value::is_named(&t) => format!("{v}.0"),
            _ if lent => format!("*{v}"),
            _ => v.to_string(),
        };
        match self {
            Number::Whole => format!("{seen}.ints.push({n});"),
            Number::Length => format!("{seen}.of.times.push({n});"),
            Number::Day => format!("{seen}.of.dates.push({n});"),
            Number::Amount(Some(scale)) => format!("{seen}.of.amounts.extend(rt::exact::of({n}, {scale}));"),
            Number::Amount(None) => format!("{seen}.of.amounts.push({n});"),
            Number::Float if n.starts_with('*') => format!("{seen}.of.floats.extend({v}.finite());"),
            Number::Float => format!("{seen}.of.floats.extend({n}.finite());"),
        }
    }
}

/// Whether time passes in the traces of some law.
pub fn time_passes(cx: &Cx<'_>) -> bool {
    cx.lir.kernel.is_some() && cx.lir.laws.iter().any(|l| l.timed)
}

/// A fresh number of `d`.
fn number(cx: &mut Cx<'_>, kind: Number, d: &DTy) -> String {
    let bounds = |d: &DTy| match d {
        DTy::Range { lo, hi, inclusive } | DTy::Between { lo, hi, inclusive, .. } => {
            Some((*lo, if *inclusive { *hi } else { hi - 1 }))
        }
        DTy::Word(w) => Some(((*w).min(), (*w).max())),
        _ => None,
    };
    let ends = bounds(d).map(|(lo, hi)| format!("{}, {}", int_lit(lo).text, int_lit(hi).text));
    let of = |list: &str| format!("draw, |seen| &seen.of.{list}");
    let raw = match (kind, d, ends) {
        (Number::Whole, _, Some(ends)) => format!("draw.range({ends})"),
        (Number::Whole, ..) => "draw.int()".to_string(),
        (Number::Length, _, Some(ends)) => format!("rt::draw_time::between({}, {ends})", of("times")),
        (Number::Length, ..) => format!("rt::draw_time::any({})", of("times")),
        (Number::Day, ..) => format!("rt::draw_date::any({})", of("dates")),
        (Number::Amount(Some(scale)), _, Some(ends)) => {
            format!("rt::draw_amount::between({}, {scale}, {ends})", of("amounts"))
        }
        (Number::Amount(Some(scale)), ..) => format!("rt::draw_amount::units({}, {scale})", of("amounts")),
        (Number::Amount(None), ..) => format!("rt::draw_amount::fraction({})?", of("amounts")),
        (Number::Float, DTy::FloatRange { lo, hi, inclusive, .. }, _) => {
            let hi = if *inclusive { hi.get() } else { hi.get().next_down() };
            format!("rt::draw_float::between({}, {}, {})", of("floats"), cx.float(lo.get()), cx.float(hi))
        }
        (Number::Float, ..) => format!("rt::draw_float::any({})", of("floats")),
    };
    let t = cx.lty(d);
    Fx::new(cx, None, false).named(Code::val(raw), &t).text
}

/// A value of `v`'s type made of the fields at `path`, each drawn in order.
fn fields(cx: &mut Cx<'_>, t: TypeId, tag: Option<u32>, path: &str, fields: &[Field]) -> String {
    let inits: Vec<String> = (0..)
        .zip(fields)
        .map(|(i, f)| {
            let v = draw_for(cx, &f.labels, &f.check);
            let v = match tag {
                _ if cx.is_boxed(t, tag, i) => format!("Box::new({v})"),
                None if cx.is_word(t, i) => word(&v),
                _ => v,
            };
            format!("{}: {v}", ident(&f.name))
        })
        .collect();
    format!("{path} {{ {} }}", inits.join(", "))
}

/// A record of a layout some of whose parts say how large others are, each field a local until all are there. One that
/// is not of its type has all drawn again.
fn measured(cx: &mut Cx<'_>, d: &DTy, (t, path): (TypeId, &str), layout: &Layout, fields: &[Field]) -> String {
    let lir = cx.lir;
    let counts = (0..).zip(fields).any(|(i, _)| layout.counts(i).is_some());
    let mut out = match layout.room {
        Some(room) => format!("let {}left: u64 = {room};", if counts { "mut " } else { "" }),
        // Whatever is counted has room.
        None if counts => "let mut left = u64::MAX;".into(),
        None => String::new(),
    };
    let mut asks = false;
    let count_of = |i: u32| match lir.unclaimed(&fields[i as usize].check) {
        DTy::Word(Word::U64) => format!("f{i}"),
        _ => format!("u64::from(f{i})"),
    };
    for (i, f) in (0..).zip(fields) {
        let bytes = |cx: &mut Cx<'_>, n: &str| {
            format!("let b = {}; let n = {n}; rt::draw_bytes::sized(draw, &b, n, n)", draw(cx, &DTy::Bytes))
        };
        let (own, each) = (layout.of(i), layout.counts(i));
        let v = match (own, each, lir.unclaimed(&f.check)) {
            (Some(Open::Counted { count, .. }), _, DTy::List(item)) => {
                let item = draw(cx, item);
                format!(
                    "draw.enclose(); let mut xs = Vec::new(); for _ in 0..f{count} {{ xs.push({item}); }} draw.close(); xs"
                )
            }
            (Some(Open::Counted { count, .. }), ..) => bytes(cx, &count_of(count)),
            (Some(Open::Rest), ..) if layout.room.is_some() => bytes(cx, "left"),
            (None, Some(each), DTy::Word(w)) => {
                let (ty, most) = (cx.ty(&LTy::Word(*w), None), u64::try_from((*w).max()).unwrap_or(u64::MAX));
                let n = format!("rt::draw_bytes::counted(draw, &mut left, {each}, {most})");
                if *w == Word::U64 { n } else { format!("{ty}::try_from({n}).unwrap_or({ty}::MAX)") }
            }
            _ => draw(cx, &f.check),
        };
        let v = match set_of(&f.labels).bits() {
            0 => format!("{{ {v} }}"),
            labels => {
                format!("{{ let around = draw.go_under({labels}); let v = {{ {v} }}; draw.come_from(around); v }}")
            }
        };
        let _ = write!(out, " let f{i}: {} = {v};", cx.ty(&cx.lty(&f.check), None));
        if (own.is_some() || each.is_some()) && !cx.trivial(&f.check) {
            asks = true;
            let (check, m) = (conform_fn(cx, &f.check), m_arg(cx, &f.check));
            let _ = write!(out, " if !crate::conform::{check}({m}&f{i})? {{ continue; }}");
        }
    }
    let made = |(i, f): (u32, &Field)| {
        let v = format!("f{i}");
        format!("{}: {}", ident(&f.name), if cx.is_word(t, i) { word(&v) } else { v })
    };
    let made = format!("{path} {{ {} }}", (0..).zip(fields).map(made).collect::<Vec<_>>().join(", "));
    if !asks {
        return format!("{out} {made}");
    }
    let none = format!("no value of `{}` found in 400 tries", shown(lir, d));
    format!(
        "'made: {{ for _ in 0..rt::draw::TRIES {{ {out} break 'made {made}; }} return Err(rt::stop(\"E-GEN\", {none:?})); }}"
    )
}

/// `value`, drawn one level further in where `d` is recursive.
fn within(cx: &Cx<'_>, d: &DTy, value: String) -> String {
    if !is_recursive(cx, d) {
        return value;
    }
    format!("let around = draw.enter(); let v = {value}; draw.leave(around); v")
}

/// A value of `d` before its checks, as the statements and the value of a block.
fn base(cx: &mut Cx<'_>, d: &DTy) -> String {
    let lir = cx.lir;
    let or_empty = |cx: &Cx<'_>, empty: &str, drawn: String| {
        if cx.lir.holds_recursive(d) { format!("if draw.ended() {{ {empty} }} else {{ {drawn} }}") } else { drawn }
    };
    let items = |new: &str, add: String| {
        format!("let n = draw.open(); let mut xs = {new}; for _ in 0..n {{ {add} }} draw.close(); xs")
    };
    match d {
        DTy::Unit => "()".into(),
        DTy::Bool => "draw.rng.chance(1, 2)".into(),
        DTy::Text => "draw.text()".into(),
        DTy::Bytes => "rt::draw_bytes::any(draw)".into(),
        DTy::Token => Fx::new(cx, None, false).named(Code::val("draw.text()"), &LTy::Token).text,
        DTy::Option(x) => {
            let some = draw(cx, x);
            let ended = if lir.holds_recursive(d) { "draw.ended() || " } else { "" };
            format!("if {ended}draw.rng.chance(1, 3) {{ Opt::None }} else {{ Opt::Some({some}) }}")
        }
        DTy::List(x) => {
            let item = draw(cx, x);
            or_empty(cx, "Vec::new()", items("Vec::new()", format!("xs.push({item});")))
        }
        DTy::Array(x, n) => {
            let item = draw(cx, x);
            format!("let mut xs = Vec::new(); for _ in 0..{n} {{ xs.push({item}); }} rt::array::of(xs)?")
        }
        DTy::Atomic(x) => format!("rt::atomic::Atomic::new({})", draw(cx, x)),
        DTy::Set(x) => {
            let item = draw(cx, x);
            or_empty(cx, "BTreeSet::new()", items("BTreeSet::new()", format!("xs.insert({item});")))
        }
        DTy::Map(k, v) => {
            let (k, v) = (draw(cx, k), draw(cx, v));
            let add = format!("let k = {k}; let v = {v}; xs.insert(k, v);");
            or_empty(cx, "BTreeMap::new()", items("BTreeMap::new()", add))
        }
        DTy::Tuple(xs) => {
            let items: Vec<String> = xs.iter().map(|x| draw(cx, x)).collect();
            crate::expr::tuple_text(items)
        }
        DTy::Where(b, claim) => match &lir.claim(*claim).texts {
            Some(texts) => drawn_text(lir, texts),
            None => draw(cx, b),
        },
        DTy::Len { of, lo, hi } if **of == DTy::Bytes => {
            format!("let b = {}; rt::draw_bytes::sized(draw, &b, {lo}, {hi})", draw(cx, of))
        }
        DTy::Len { of, lo, hi } => format!("let t = {}; draw.sized(&t, {lo}, {hi})", draw(cx, of)),
        DTy::Named(t) => {
            let decl = lir.ty(*t);
            match &decl.def {
                TypeDef::Alias { of } => draw(cx, of),
                TypeDef::Record { fields: fs } => {
                    let path = cx.type_path(*t, None);
                    match &decl.layout {
                        Some(layout) => measured(cx, d, (*t, &path), layout, fs),
                        None => {
                            let value = fields(cx, *t, None, &path, fs);
                            within(cx, d, value)
                        }
                    }
                }
                TypeDef::Sum { variants } if !decl.builtin => {
                    let path = cx.type_path(*t, None);
                    let mut arms = Vec::new();
                    for (tag, var) in (0..).zip(variants) {
                        let head = format!("{path}::{}", cx.names.variant(*t, tag));
                        let value =
                            if var.fields.is_empty() { head } else { fields(cx, *t, Some(tag), &head, &var.fields) };
                        let pat = if tag as usize + 1 == variants.len() { "_".into() } else { tag.to_string() };
                        arms.push(format!("{pat} => {value},"));
                    }
                    let any = format!("draw.rng.below({})", variants.len());
                    if !decl.recursive {
                        return format!("match {any} {{ {} }}", arms.join(" "));
                    }
                    let least = variants.iter().map(|v| v.height).min().unwrap_or(0);
                    let small = variants.iter().enumerate().filter(|(_, v)| v.height == least);
                    let small: Vec<String> = small.map(|(i, _)| i.to_string()).collect();
                    // Among several, one draw picks; the only one is still drawn, for the draws after it.
                    let smallest = format!("[{}][draw.rng.count({})]", small.join(", "), small.len());
                    let value = within(cx, d, format!("match tag {{ {} }}", arms.join(" ")));
                    format!("let tag = if draw.ended() {{ {smallest} }} else {{ {any} }}; {value}")
                }
                _ => format!("return Err(rt::stop(\"E-GEN\", \"no value of `{}` is generated\"))", decl.info.qualified),
            }
        }
        DTy::Int
        | DTy::Range { .. }
        | DTy::Word(_)
        | DTy::Time
        | DTy::Date
        | DTy::Decimal { .. }
        | DTy::Exact
        | DTy::Float
        | DTy::Qty(..)
        | DTy::Between { .. }
        | DTy::FloatRange { .. } => match Number::of(d) {
            Some(kind) => number(cx, kind, d),
            None => UNPRINTED.into(),
        },
        DTy::Id(_) => format!("{}(draw.rng.between(1, 9))", cx.runtime_type("Id")),
        DTy::Url => "rt::draw_url::any(draw)".into(),
        DTy::Regex => {
            let all: Vec<String> = (0..lir.patterns.len()).map(|i| format!("&crate::patterns::P{i}")).collect();
            format!("[{}][draw.rng.count({})]", all.join(", "), all.len())
        }
        DTy::Data | DTy::Func(..) | DTy::Unchecked(_) => UNPRINTED.into(),
        DTy::Trace(_) => "return Err(rt::stop(\"E-GEN\", \"a Trace is not generated\"))".into(),
    }
}

/// A value of `d` that is there already, or else a fresh one; `name` is its generator's.
fn again(cx: &mut Cx<'_>, d: &DTy, name: &str, fresh: &str) -> String {
    let mut taken = "Some(v) => v,".to_string();
    if let DTy::Named(t) = d
        && let TypeDecl { def: TypeDef::Record { fields }, layout: None, .. } = cx.lir.ty(*t)
        && !fields.is_empty()
    {
        let one = |(i, f): (u32, &Field)| {
            let v = draw_for(cx, &f.labels, &f.check);
            let v = match () {
                () if cx.is_boxed(*t, None, i) => format!("Box::new({v})"),
                () if cx.is_word(*t, i) => word(&v),
                () => v,
            };
            (format!("Some({i})"), format!("v.{} = {v}", ident(&f.name)))
        };
        let arms: Vec<(String, String)> = (0..).zip(fields).map(one).collect();
        let anew = match_stmt(&format!("draw.other_field({})", fields.len()), &arms, true);
        let anew =
            if is_recursive(cx, d) { format!("let around = draw.enter(); {anew} draw.leave(around);") } else { anew };
        taken = format!("Some(mut v) => {{ {anew} v }}");
    }
    let there = format!("draw.again(m, |of| &of.{name})?");
    let there =
        if cx.lir.holds_recursive(d) { format!("if draw.outside() {{ {there} }} else {{ None }}") } else { there };
    format!("match {there} {{ {taken} None => {{ {fresh} }} }}")
}

/// What every generator takes.
pub fn draw_params() -> Vec<String> {
    ["m: &mut Machine", "draw: &mut Draw<'_>"].map(str::to_string).to_vec()
}

/// `draw.rs`: every registered generator.
pub fn gen_file(cx: &mut Cx<'_>) -> String {
    let mut out = Vec::new();
    let mut i = 0;
    while i < cx.gens.items.len() {
        let (d, name) = cx.gens.items[i].clone();
        let t = cx.ty(&cx.lty(&d), None);
        let fresh = base(cx, &d);
        let kept = if cx.copy(&cx.lty(&d)) { "v" } else { "v.clone()" };
        let (b, mut keep) = if repeats(cx, &d) {
            (again(cx, &d, &name, &fresh), format!("seen.of.{name}.push({kept});"))
        } else {
            (format!("{{ {fresh} }}"), String::new())
        };
        match Number::of(&d) {
            Some(n) => keep.push_str(&n.keep(&d, "v", false, "seen", cx)),
            None if d == DTy::Text => keep.push_str("seen.texts.push(v.clone());"),
            None => {}
        }
        if !keep.is_empty() {
            keep = format!("draw.keep(|seen| {{ {keep} }});");
        }
        let body = if !cx.trivial(&d) {
            let f = conform_fn(cx, &d);
            let m = if cx.dty_m(&d) { "m, " } else { "" };
            format!(
                "for _ in 0..rt::draw::TRIES {{ let v = {b}; if crate::conform::{f}({m}&v)? {{ {keep} return Ok(v); }} }} Err(rt::stop(\"E-GEN\", {:?}))",
                format!("no value of `{}` found in 400 tries", shown(cx.lir, &d))
            )
        } else if keep.is_empty() && !fresh.starts_with("let ") {
            crate::code::ok(&fresh)
        } else {
            format!("let v = {b}; {keep} Ok(v)")
        };
        out.push(format!(
            "/// A value of `{}`.\npub fn {name}({}) -> R<{t}> {{ {body} }}",
            shown(cx.lir, &d),
            crate::code::params(&draw_params(), &body)
        ));
        i += 1;
    }
    out.join("\n\n")
}
