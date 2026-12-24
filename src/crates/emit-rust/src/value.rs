//! Numbers and texts under a name: `Time`, `Decimal[2]`, `u8`, `Money[USD]`. Each is a Rust type of its own, so what
//! is shown and ordered goes by the type. A primitive works on the number or the text inside, and what it gives is named
//! again.

use crate::code::{Code, Fx, before};
use crate::cx::Cx;
use crate::decls::VALUE;
use crate::expr::{int_lit, spelled};
use crate::names::of_core;
use spec_lang_emit::names::{Unique, pascal};
use spec_lang_ir::Date;
use spec_lang_ir::num::{Dim, DimAtom, Word};
use spec_lang_ir::ty::dim_text;
use spec_lang_lir::node::{Expr, ExprKind};
use spec_lang_lir::{Automaton, DTy, Fitting, Info, LTy, Lir, Param, Pattern, Prim, TypeDef, walk};
use std::collections::BTreeSet;
use std::f64::consts;

/// The runtime's types of values, each with its file.
pub const TYPES: &[(&str, &str)] = &[
    ("Bytes", "bytes"),
    ("Date", "date"),
    ("Dead", "task"),
    ("Decimal", "decimal"),
    ("Exact", "exact"),
    ("Float", "float"),
    ("Id", "id"),
    ("Interval", "interval"),
    ("Leg", "world"),
    ("Regex", "pattern"),
    ("Rounding", "rounding"),
    ("Time", "time"),
    ("Token", "token"),
    ("Url", "url"),
];

/// Whether the Rust type of `t` holds an `Int`, a `String`, an `Exact` or a `Float` as its one field.
pub fn is_named(t: &LTy) -> bool {
    match t {
        LTy::Time | LTy::Decimal { .. } | LTy::Id(_) | LTy::Date | LTy::Url | LTy::Token | LTy::Qty(..) => true,
        LTy::Unit
        | LTy::Bool
        | LTy::Int
        | LTy::Text
        | LTy::Exact
        | LTy::Word(_)
        | LTy::Regex
        | LTy::Float
        | LTy::Bytes
        | LTy::Data
        | LTy::Named(_)
        | LTy::Option(_)
        | LTy::List(_)
        | LTy::Array(..)
        | LTy::Atomic(_)
        | LTy::Set(_)
        | LTy::Map(..)
        | LTy::Tuple(_)
        | LTy::Outcome(_)
        | LTy::Range(_)
        | LTy::Func(..)
        | LTy::Event(_)
        | LTy::Reply(_)
        | LTy::Failure
        | LTy::Step(_)
        | LTy::World
        | LTy::Trace(_)
        | LTy::Never => false,
    }
}

/// Whether `t` is stored as something else says: under a name, or a machine word.
pub fn is_label(t: &LTy) -> bool {
    is_named(t) || matches!(t, LTy::Word(_))
}

/// Whether the primitive works on what is stored, whatever it is called, and gives such a thing.
pub fn on_stored(op: Prim) -> bool {
    let family = op.name().split('.').next().unwrap_or("");
    matches!(family, "int" | "text" | "exact" | "float" | "bytes") || matches!(op, Prim::ListSum | Prim::ListSumBy)
}

/// The machine word of these bits.
pub fn word_of(bits: &ExprKind, signed: &ExprKind) -> Option<Word> {
    let (ExprKind::Int(bits), ExprKind::Bool(signed)) = (bits, signed) else { return None };
    Word::ALL.into_iter().find(|w| i128::from(w.bits()) == *bits && w.signed() == *signed)
}

impl Cx<'_> {
    /// A `Float` as Rust source.
    pub fn float(&self, x: f64) -> String {
        let float = self.runtime_type("Float");
        match x {
            _ if x.is_nan() => format!("{float}::new(f64::NAN)"),
            _ if x.is_infinite() => format!("{float}::new({}f64::INFINITY)", if x < 0.0 { "-" } else { "" }),
            _ => format!("{float}::new({})", digits(x)),
        }
    }
}

/// The digits that read back as `x`, or the name of the constant it is. An approximation of one is written as a power
/// of ten, for clippy takes `3.14` for a mistake.
fn digits(x: f64) -> String {
    let (sign, size) = if x < 0.0 { ("-", -x) } else { ("", x) };
    if let Some((_, name)) = CONSTANTS.iter().find(|(c, _)| c.to_bits() == size.to_bits()) {
        return format!("{sign}std::f64::consts::{name}");
    }
    let text = format!("{size:?}");
    let near = |c: f64| c.to_string().starts_with(&text) || format!("{c:.*}", text.len().saturating_sub(2)) == text;
    let looks_meant = text.len() > 3 && CONSTANTS.iter().any(|(c, _)| near(*c));
    format!("{sign}{text}{}", if looks_meant { "e0" } else { "" })
}

/// Those that clippy knows.
const CONSTANTS: &[(f64, &str)] = &[
    (consts::E, "E"),
    (consts::FRAC_1_PI, "FRAC_1_PI"),
    (consts::FRAC_1_SQRT_2, "FRAC_1_SQRT_2"),
    (consts::FRAC_2_PI, "FRAC_2_PI"),
    (consts::FRAC_2_SQRT_PI, "FRAC_2_SQRT_PI"),
    (consts::FRAC_PI_2, "FRAC_PI_2"),
    (consts::FRAC_PI_3, "FRAC_PI_3"),
    (consts::FRAC_PI_4, "FRAC_PI_4"),
    (consts::FRAC_PI_6, "FRAC_PI_6"),
    (consts::FRAC_PI_8, "FRAC_PI_8"),
    (consts::LN_2, "LN_2"),
    (consts::LN_10, "LN_10"),
    (consts::LOG10_2, "LOG10_2"),
    (consts::LOG10_E, "LOG10_E"),
    (consts::LOG2_10, "LOG2_10"),
    (consts::LOG2_E, "LOG2_E"),
    (consts::PI, "PI"),
    (consts::SQRT_2, "SQRT_2"),
    (consts::TAU, "TAU"),
];

impl Fx<'_, '_> {
    /// `n` stored under type `t`.
    pub fn int(&self, n: i128, t: &LTy) -> Code {
        match t {
            LTy::Word(w) => Code { atomic: n >= 0, ..Code::lit(format!("{n}_{}", w.name())) },
            LTy::Regex => Code::lit(format!("&crate::patterns::P{n}")),
            LTy::Date => match Date::from_days(n).map(Date::parts) {
                Some((year, month, day)) => {
                    Code::lit(format!("{}::on({year}, {month}, {day})", self.cx.runtime_type("Date")))
                }
                None => self.named(int_lit(n), t),
            },
            _ => self.named(int_lit(n), t),
        }
    }

    /// What a value of type `t` holds, or a list of such what each of its items holds.
    pub fn stored(&self, c: Code, t: &LTy) -> Code {
        if is_named(t)
            && let Some(inside) = self.inside(&c.text, t)
        {
            // Of `Time(n)` it is `n`.
            return Code { atomic: false, text: inside, ..c };
        }
        match t {
            LTy::Word(_) => Code { text: format!("Int::from({})", c.text), atomic: true, place: false, ..c },
            LTy::List(x) if is_named(x) => {
                let text = format!("{}.iter().map(|x| x.0).collect::<Vec<_>>()", c.receiver());
                Code { text, atomic: true, place: false, simple: false, ..c }
            }
            LTy::List(x) if is_label(x) => {
                let text = format!("{}.iter().map(|x| Int::from(*x)).collect::<Vec<_>>()", c.receiver());
                Code { text, atomic: true, place: false, simple: false, ..c }
            }
            _ if is_named(t) => Code { text: format!("{}.0", c.receiver()), atomic: true, copy: self.cx.copy(t), ..c },
            _ => c,
        }
    }

    /// A value of type `t` that holds `c`. One that a machine word cannot hold stops `E-CLAIM`.
    pub fn named(&self, c: Code, t: &LTy) -> Code {
        match t {
            LTy::Word(w) => {
                let text = format!("rt::word::fit::<{}>({})?", w.name(), c.text);
                Code { text, atomic: true, place: false, simple: false, fail: true, ..c }
            }
            _ if is_named(t) => {
                Code { text: format!("{}({})", self.maker(t), c.text), atomic: true, place: false, ..c }
            }
            _ => c,
        }
    }

    /// What gives a list of whole numbers gives one of `item`s.
    pub fn named_items(&self, c: Code, item: &LTy) -> Code {
        if !is_named(item) {
            return c;
        }
        let text = format!("{}.into_iter().map({}).collect::<Vec<_>>()", c.text, self.maker(item));
        Code { text, atomic: true, place: false, ..c }
    }

    /// `Decimal::<2>`, which makes a value of type `t`.
    fn maker(&self, t: &LTy) -> String {
        self.ty(t).replacen('<', "::<", 1)
    }

    /// What `text` makes a value of type `t` from, when that is all it does.
    fn inside(&self, text: &str, t: &LTy) -> Option<String> {
        let inside = text.strip_prefix(&self.maker(t))?.strip_prefix('(')?.strip_suffix(')')?;
        matches!(syn::parse_str(text), Ok(syn::Expr::Call(_))).then(|| inside.to_string())
    }

    /// Arithmetic whose result is known to be an `Int`: Rust's own operators, with nothing to check.
    pub fn fitting(&mut self, op: Prim, args: &[Expr], ty: &LTy) -> Option<Code> {
        let sign = match op {
            Prim::IntAdd => "+",
            Prim::IntSub | Prim::IntNeg => "-",
            Prim::IntMul => "*",
            _ => return None,
        };
        let (pre, items) = self.bare_args(&args.iter().collect::<Vec<_>>());
        let text = match items.as_slice() {
            [a] => format!("{sign}{}", a.operand()),
            [a, b] => format!("{} {sign} {}", before(a.operand()), b.operand()),
            _ => return None,
        };
        let c = Code { pre, ..Code::op(text) }.with(&items.iter().collect::<Vec<_>>());
        Some(self.named(c, ty))
    }

    /// Arithmetic on machine words, where Rust has it: `a.wrapping_add(b)`, `a & b`.
    pub fn on_words(&mut self, op: Prim, args: &[Expr], ty: &LTy) -> Option<Code> {
        let (code, word) = match (op, args) {
            (Prim::IntWrap, [x, bits, signed]) => {
                let w = word_of(&bits.kind, &signed.kind)?;
                (self.wrapped(x, w), w)
            }
            (Prim::IntWrapMul, [a, b, bits, signed]) => {
                let w = word_of(&bits.kind, &signed.kind)?;
                let product = self.method("wrapping_mul", &[a, b]);
                (if is_word(&[a, b], w) { product } else { cast(&product, w) }, w)
            }
            (Prim::IntWrapPow, [a, n, bits, signed]) => {
                let w = word_of(&bits.kind, &signed.kind)?;
                let (pre, items) = self.bare_args(&[a, n]);
                let text = format!("rt::word::pow({}, {})?", items[0].text, items[1].text);
                let power = Code { pre, fail: true, ..Code::val(text) }.with(&items.iter().collect::<Vec<_>>());
                (cast(&power, w), w)
            }
            (Prim::IntWrapShl, [a, by, bits, signed]) => {
                let w = word_of(&bits.kind, &signed.kind)?;
                let a = if a.ty == LTy::Word(w) { self.value(a) } else { self.wrapped(a, w) };
                (self.shifted(a, "<<", by, w.bits()), w)
            }
            (Prim::IntWrapShr, [a, by, bits]) => {
                let bits = word_of(&bits.kind, &ExprKind::Bool(false))?.bits();
                let moved = self.value(a);
                let moved = self.shifted(moved, ">>", by, bits);
                let LTy::Word(w) = a.ty else { return Some(self.named(moved, ty)) };
                (moved, w)
            }
            (Prim::IntTrailingZeros | Prim::IntLeadingZeros | Prim::IntCountOnes, [x, bits]) => {
                let w = word_of(&bits.kind, &ExprKind::Bool(false))?;
                let name = match op {
                    Prim::IntTrailingZeros => "trailing_zeros",
                    Prim::IntLeadingZeros => "leading_zeros",
                    _ => "count_ones",
                };
                let x = if matches!(x.ty, LTy::Word(v) if v.bits() == w.bits()) {
                    self.value(x)
                } else {
                    self.wrapped(x, w)
                };
                let count =
                    Code { text: format!("Int::from({}.{name}())", x.receiver()), atomic: true, place: false, ..x };
                return Some(self.named(count, ty));
            }
            // A number below 0 has no bits here.
            (Prim::IntBand | Prim::IntBor | Prim::IntBxor, [a, b]) => {
                let LTy::Word(w) = a.ty else { return None };
                if w.signed() || !is_word(&[a, b], w) {
                    return None;
                }
                let sign = match op {
                    Prim::IntBand => "&",
                    Prim::IntBor => "|",
                    _ => "^",
                };
                let items = vec![self.value(a), self.value(b)];
                let (pre, items) = self.args(items, false);
                let text = format!("{} {sign} {}", before(items[0].operand()), items[1].operand());
                (Code { pre, ..Code::op(text) }.with(&[&items[0], &items[1]]), w)
            }
            _ => return None,
        };
        if *ty == LTy::Word(word) {
            return Some(code);
        }
        let code = self.stored(code, &LTy::Word(word));
        Some(self.named(code, ty))
    }

    /// The bits of `a` moved by `by`, which is below `width`.
    fn shifted(&mut self, a: Code, sign: &str, by: &Expr, width: u32) -> Code {
        let by = match by.kind {
            ExprKind::Int(n) if (0..i128::from(width)).contains(&n) => Code::lit(n.to_string()),
            _ => {
                let c = self.value(by);
                let c = self.stored(c, &by.ty);
                Code {
                    fail: true,
                    m: c.m,
                    pre: c.pre.clone(),
                    ..Code::val(format!("rt::word::shift({}, {width})?", c.taken()))
                }
            }
        };
        let (pre, items) = self.args(vec![a, by], false);
        let text = format!("{} {sign} {}", before(items[0].operand()), items[1].text);
        Code { pre, ..Code::op(text) }.with(&[&items[0], &items[1]])
    }

    /// The low bits of the exact `x`.
    fn wrapped(&mut self, x: &Expr, w: Word) -> Code {
        if let ExprKind::Prim { op, args, .. } = &x.kind {
            let name = match op {
                Prim::IntAdd => "wrapping_add",
                Prim::IntSub => "wrapping_sub",
                Prim::IntMul => "wrapping_mul",
                Prim::IntNeg => "wrapping_neg",
                _ => "",
            };
            let args: Vec<&Expr> = args.iter().collect();
            if !name.is_empty() && is_word(&args, w) {
                return self.method(name, &args);
            }
        }
        if let Some(n) = literal(x) {
            return self.int(w.wrap(n), &LTy::Word(w));
        }
        let (pre, items) = self.bare_args(&[x]);
        cast(&Code { pre, ..items[0].clone() }, w)
    }

    /// `a.name(b)`: of two machine words as they are, else of what they hold.
    fn method(&mut self, name: &str, args: &[&Expr]) -> Code {
        let same = matches!(args, [a, rest @ ..] if matches!(a.ty, LTy::Word(w) if is_word(rest, w)));
        let (pre, items) = if same {
            let items = args.iter().map(|a| self.value(a)).collect();
            self.args(items, false)
        } else {
            self.bare_args(args)
        };
        let rest: Vec<&str> = items[1..].iter().map(|c| c.text.as_str()).collect();
        let on = Code { text: spelled(&items[0].text), ..items[0].clone() };
        let text = format!("{}.{name}({})", on.receiver(), rest.join(", "));
        Code { pre, ..Code::val(text) }.with(&items.iter().collect::<Vec<_>>())
    }

    fn bare_args(&mut self, args: &[&Expr]) -> (Vec<String>, Vec<Code>) {
        let mut items = Vec::new();
        for a in args {
            let c = self.value(a);
            items.push(self.stored(c, &a.ty));
        }
        self.args(items, false)
    }
}

/// Whether each is a machine word of this width and sign.
fn is_word(args: &[&Expr], w: Word) -> bool {
    args.iter().all(|a| a.ty == LTy::Word(w))
}

/// `n` or `-n`, as it is written.
fn literal(x: &Expr) -> Option<i128> {
    match &x.kind {
        ExprKind::Int(n) => Some(*n),
        ExprKind::Prim { op: Prim::IntNeg, args, .. } => match &args[..] {
            [Expr { kind: ExprKind::Int(n), .. }] => n.checked_neg(),
            _ => None,
        },
        _ => None,
    }
}

/// Its low bits, as Rust's `as` takes them.
fn cast(c: &Code, w: Word) -> Code {
    Code {
        text: format!("{} as {}", before(c.operand()), w.name()),
        atomic: false,
        place: false,
        simple: false,
        ..c.clone()
    }
}

/// The units a program counts in, each a type of its own, by its name.
#[derive(Debug, Default)]
pub struct Units(Vec<(LTy, String)>);

impl Units {
    pub fn of(lir: &Lir) -> Units {
        let mut found: BTreeSet<LTy> = BTreeSet::new();
        every_type(lir, &mut |t| {
            if matches!(t, LTy::Qty(..)) {
                found.insert(t.clone());
            }
        });
        let mut taken = Unique::new("");
        Units(found.into_iter().map(|t| (t.clone(), taken.take(&unit_name(&t)))).collect())
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn name(&self, t: &LTy) -> &str {
        self.0.iter().find(|(u, _)| u == t).map_or("Unit", |(_, n)| n)
    }
}

/// `patterns.rs`: each pattern of the program with its tables.
pub fn patterns_file(lir: &Lir) -> String {
    let one = |(i, p): (usize, &Pattern)| {
        format!(
            "pub static P{i}: rt::pattern::Pattern = rt::pattern::Pattern {{ text: {:?}, automaton: {} }};",
            p.text,
            table(&p.automaton)
        )
    };
    lir.patterns.iter().enumerate().map(one).collect::<Vec<_>>().join("\n\n")
}

/// The table of a pattern.
fn table(a: &Automaton) -> String {
    let classes: Vec<String> = a.classes.iter().map(|(lo, hi, c)| format!("({lo}, {hi}, {c})")).collect();
    let row = |r: &Vec<u16>| format!("&[{}]", r.iter().map(u16::to_string).collect::<Vec<_>>().join(", "));
    let next: Vec<String> = a.next.iter().map(row).collect();
    let accept: Vec<String> = a.accept.iter().map(bool::to_string).collect();
    format!(
        "rt::pattern::Automaton {{ classes: &[{}], next: &[{}], accept: &[{}] }}",
        classes.join(", "),
        next.join(", "),
        accept.join(", ")
    )
}

/// The draw of a text that patterns leave, as the statements of a block.
pub fn drawn_text(lir: &Lir, texts: &Fitting) -> String {
    let table = match lir.patterns.iter().position(|p| p.automaton == texts.table) {
        Some(at) => format!("crate::patterns::P{at}.automaton"),
        None => table(&texts.table),
    };
    let (new, least) = ("rt::draw_text::Texts", texts.least);
    let most = texts.most.map_or("None".into(), |most| format!("Some({most})"));
    format!(
        "static TEXTS: {new} = {new} {{ table: &{table}, least: {least}, most: {most} }}; rt::draw_text::any(draw, &TEXTS)"
    )
}

/// Whether some value is a machine word.
pub fn has_words(lir: &Lir) -> bool {
    let mut found = false;
    every_type(lir, &mut |t| found |= matches!(t, LTy::Word(_)));
    found
}

/// The one currency a unit is, with nothing over or under it.
fn currency(d: &Dim) -> Option<&'static str> {
    let mut powers = d.powers();
    match (powers.next(), powers.next()) {
        (Some((DimAtom::Cur(c), 1)), None) => Some(c.code()),
        _ => None,
    }
}

/// `Usd` for money, else what is counted and the unit: `FloatMPerS2`, `ExactUsd`.
fn unit_name(t: &LTy) -> String {
    let LTy::Qty(of, unit) = t else { return String::new() };
    let unit_words = dim_text(unit).replace('/', " per ").replace(['*', '^'], " ").to_lowercase();
    let counted = match (&**of, currency(unit)) {
        (LTy::Decimal { .. }, Some(_)) if is_money(of, unit) => String::new(),
        (LTy::Decimal { scale }, _) => format!("decimal {scale}"),
        (LTy::Exact, _) => "exact".into(),
        (LTy::Float, _) => "float".into(),
        _ => "int".into(),
    };
    pascal(&format!("{counted} {unit_words}").replace(' ', "_"))
}

/// Whether it is a decimal with as many digits as its currency has.
fn is_money(of: &LTy, unit: &Dim) -> bool {
    let digits = unit.powers().next().and_then(|(a, _)| if let DimAtom::Cur(c) = a { Some(c.digits()) } else { None });
    currency(unit).is_some() && matches!(of, LTy::Decimal { scale } if Some(*scale) == digits)
}

/// `units.rs`: each unit as a type, and how a value of it is written.
pub fn units_file(cx: &Cx<'_>) -> String {
    let one = |(t, name): &(LTy, String)| {
        let LTy::Qty(of, unit) = t else { return String::new() };
        let held = cx.ty(of.bare(), None);
        let text = dim_text(unit);
        let (written, show) = match (&**of, currency(unit)) {
            (LTy::Decimal { scale }, Some(code)) => {
                (format!("{{}}{code}"), format!("rt::decimal::text(self.0, {scale})"))
            }
            (LTy::Decimal { scale }, None) => (format!("{{}}[{text}]"), format!("rt::decimal::text(self.0, {scale})")),
            (LTy::Exact, Some(code)) => (String::new(), format!("rt::exact::in_currency(self.0, {code:?})")),
            _ => (format!("{{}}[{text}]"), "self.0.show()".to_string()),
        };
        let show = if written.is_empty() { show } else { format!("format!({written:?}, {show})") };
        let says = match &**of {
            LTy::Decimal { scale: 0 } => format!("Whole numbers in `{text}`."),
            LTy::Decimal { scale } => {
                format!("Numbers with {scale} digits after the point, in `{text}`: how many of the last digit.")
            }
            LTy::Exact => format!("Fractions in `{text}` that nobody has rounded."),
            LTy::Float => format!("Floats in `{text}`."),
            _ => format!("Whole numbers in `{text}`."),
        };
        let derives = VALUE.replacen("Clone", "Clone, Copy", 1);
        format!(
            "/// {says}\n{derives}\npub struct {name}(pub {held});\n\nimpl Show for {name} {{ fn show(&self) -> String {{ {show} }} }}"
        )
    };
    cx.units.0.iter().map(one).collect::<Vec<_>>().join("\n\n")
}

/// Every name the program gives to a declaration, a parameter or a local: a file with one of them does not take the
/// runtime's type of that name under its short name.
pub fn spoken(lir: &Lir) -> BTreeSet<String> {
    let runtimes = |i: &&Info| !lir.types.iter().any(|t| of_core(t).is_some() && t.info.qualified == i.qualified);
    let mut out: BTreeSet<String> = infos(lir).filter(runtimes).map(|i| i.name.clone()).collect();
    walk::program_exprs(lir, &mut |e| match &e.kind {
        ExprKind::Local(n) => {
            out.insert(n.clone());
        }
        ExprKind::Lambda(l) => out.extend(l.params.iter().map(|(n, _)| n.clone())),
        _ => {}
    });
    every_params(lir, &mut |ps| out.extend(ps.iter().map(|p| p.name.clone())));
    out
}

/// What the program declares.
pub fn infos(lir: &Lir) -> impl Iterator<Item = &Info> {
    let values = lir.consts.iter().map(|c| &c.info).chain(lir.states.iter().map(|s| &s.info));
    let code = lir.fns.iter().map(|f| &f.info).chain(lir.rules.iter().map(|r| &r.info));
    let checks = lir.tests.iter().map(|t| &t.info).chain(lir.laws.iter().map(|l| &l.info));
    lir.types.iter().map(|t| &t.info).chain(values).chain(code).chain(checks)
}

fn every_params(lir: &Lir, f: &mut dyn FnMut(&[Param])) {
    lir.fns.iter().for_each(|d| f(&d.params));
    lir.rules.iter().for_each(|d| f(&d.params));
    lir.events.iter().for_each(|d| f(&d.params));
    lir.tests.iter().for_each(|d| f(&d.params));
    lir.laws.iter().for_each(|d| f(&d.params));
    lir.handlers.iter().flat_map(|h| &h.ops).filter_map(|o| o.params.as_ref()).for_each(|ps| f(ps));
    lir.pretends.iter().flat_map(|p| [&p.config, &p.state]).for_each(|ps| f(ps));
}

/// Every type of a value that the program declares or computes, and every type inside one.
fn every_type(lir: &Lir, f: &mut dyn FnMut(&LTy)) {
    fn inside(t: &LTy, f: &mut dyn FnMut(&LTy)) {
        f(t);
        t.inside().into_iter().for_each(|x| inside(x, f));
    }
    let mut own: Vec<LTy> = Vec::new();
    for t in &lir.types {
        match &t.def {
            TypeDef::Alias { of } => own.push(lty(lir, of)),
            TypeDef::Record { fields } => own.extend(fields.iter().map(|x| x.ty.clone())),
            TypeDef::Sum { variants } => own.extend(variants.iter().flat_map(|v| &v.fields).map(|x| x.ty.clone())),
            TypeDef::RuleSet { .. } | TypeDef::Template => {}
        }
    }
    own.extend(lir.consts.iter().map(|c| c.ty.clone()));
    own.extend(lir.claims.iter().map(|c| c.self_ty.clone()));
    own.extend(lir.states.iter().map(|s| s.ty.clone()));
    own.extend(lir.fns.iter().map(|d| d.result.clone()));
    own.extend(lir.rules.iter().map(|d| d.result.clone()));
    own.extend(lir.tests.iter().map(|d| d.result.clone()));
    own.extend(lir.handlers.iter().flat_map(|h| &h.ops).map(|o| o.result.clone()));
    every_params(lir, &mut |ps| own.extend(ps.iter().map(|p| p.ty.clone())));
    own.iter().for_each(|t| inside(t, f));
    walk::program_exprs(lir, &mut |e| inside(&e.ty, f));
}

/// The type of a value of a declared type.
pub fn lty(lir: &Lir, d: &DTy) -> LTy {
    let of = |d: &DTy| lty(lir, d);
    match d {
        DTy::Unit => LTy::Unit,
        DTy::Bool => LTy::Bool,
        DTy::Int | DTy::Range { .. } => LTy::Int,
        DTy::Text => LTy::Text,
        DTy::Time => LTy::Time,
        DTy::Decimal { scale } => LTy::Decimal { scale: *scale },
        DTy::Exact => LTy::Exact,
        DTy::Word(w) => LTy::Word(*w),
        DTy::Id(brand) => LTy::Id(brand.clone()),
        DTy::Date => LTy::Date,
        DTy::Url => LTy::Url,
        DTy::Token => LTy::Token,
        DTy::Regex => LTy::Regex,
        DTy::Float => LTy::Float,
        DTy::Bytes => LTy::Bytes,
        DTy::Data => LTy::Data,
        DTy::Unchecked(t) => (**t).clone(),
        DTy::Qty(x, unit) => LTy::Qty(Box::new(of(x)), unit.clone()),
        DTy::Between { of: x, .. } | DTy::FloatRange { of: x, .. } | DTy::Len { of: x, .. } | DTy::Where(x, _) => of(x),
        DTy::Func(ps, r) => LTy::Func(ps.clone(), r.clone()),
        DTy::Named(t) => match &lir.ty(*t).def {
            TypeDef::Alias { of: x } => of(x),
            TypeDef::RuleSet { rules } => LTy::Event(rules.clone()),
            _ => LTy::Named(lir.values_of(*t)),
        },
        DTy::Option(x) => LTy::option(of(x)),
        DTy::List(x) => LTy::list(of(x)),
        DTy::Array(x, n) => LTy::Array(Box::new(of(x)), *n),
        DTy::Atomic(x) => LTy::Atomic(Box::new(of(x))),
        DTy::Set(x) => LTy::set(of(x)),
        DTy::Map(k, v) => LTy::map(of(k), of(v)),
        DTy::Tuple(xs) => LTy::Tuple(xs.iter().map(of).collect()),
        DTy::Trace(rs) => LTy::Trace(rs.clone()),
    }
}
