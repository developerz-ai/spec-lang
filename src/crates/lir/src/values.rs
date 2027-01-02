//! `vectors/values.tsv` as a program: a `fn` for each primitive and row of types with a `@cases` row for each line, and a
//! `fn` for each line that has the same on literals. What a target prints for it says of every line whether it holds.

mod bodies;
mod by_hand;

pub use bodies::bodies;
pub use by_hand::{arrays, declared, named};

use crate::build::{func, info, int, lir, local, node, param, prim, text};
use crate::node::{Expected, Expr, ExprKind, Part};
use crate::program::{CaseTarget, Check, CheckKind, CheckWhat, Func, Info, Module, TypeDecl, TypeDef, Variant};
use crate::{DTy, LTy, Lir, Prim};
use spec_lang_ir::num::{Base, Currency, Dim, DimAtom, F64, Word};
use spec_lang_ir::{Brand, FnId, ModuleId, TypeId};

/// Core's `Rounding`, the first type after `Option` and `Result`.
pub const ROUNDING: TypeId = TypeId(2);
const MODES: [&str; 6] = ["floor", "ceil", "trunc", "away", "half_even", "half_away"];

/// How many functions a module holds: a file of thousands is slow to print and to compile.
const FULL: usize = 60;

/// How a check of the program must end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct End<'v> {
    pub check: String,
    /// The code it stops with; none when it passes.
    pub stops: Option<&'v str>,
    /// The line it is made of, if of one.
    pub line: &'v str,
}

/// The program of these lines, and how its checks end, in their order.
pub fn program(vectors: &str) -> Result<(Lir, Vec<End<'_>>), String> {
    let mut made = Made::default();
    for (i, line) in vectors.lines().enumerate() {
        made.line(i, line).map_err(|why| format!("line {}, `{line}`: {why}", i + 1))?;
    }
    Ok(made.finish())
}

#[derive(Default)]
struct Made<'v> {
    fns: Vec<Func>,
    /// A function on parameters: what its lines have in common, and where it is.
    by_kind: Vec<(String, usize)>,
    /// The function, its arguments, what it must give and the line.
    cases: Vec<(usize, Vec<Expr>, Gives<'v>, &'v str)>,
}

#[derive(Clone)]
enum Gives<'v> {
    Value(Expr),
    /// A refusal; its data too, unless there is none.
    Fail(&'v str, Vec<Expr>),
    Stop(&'v str),
}

impl<'v> Made<'v> {
    fn line(&mut self, i: usize, line: &'v str) -> Result<(), String> {
        let fields: Vec<&str> = line.split('\t').collect();
        let [name, args @ .., gives] = fields.as_slice() else { return Err("no result".into()) };
        if let ("show" | "print", [ty, written]) = (*name, args) {
            let ty = shown_type(ty)?;
            let x = value(&ty, written)?;
            let mut shown = unquoted(gives)?;
            // An item of a list is shown; a value alone is printed.
            let list = *name == "show";
            if list {
                shown = format!("[{shown}]");
            }
            let on = |x: Expr| {
                let part = if list { node(ExprKind::List(vec![x]), LTy::list(ty.clone())) } else { x };
                node(ExprKind::Interp(vec![Part::Show(part)]), LTy::Text)
            };
            let kind = format!("{name}_{}", fields[1]);
            return self.both(i, line, kind, vec![(x, false)], &Gives::Value(text(&shown)), on1(on));
        }
        let op = *Prim::ALL.iter().find(|p| p.name() == *name).ok_or("no such primitive")?;
        let (types, result) = signature(op)?;
        if types.len() != args.len() {
            return Err(format!("{} arguments, not {}", args.len(), types.len()));
        }
        let gives = match gives.split_once(' ') {
            Some(("fail", name)) => Gives::Fail(name, Vec::new()),
            Some(("stop", code)) => Gives::Stop(code),
            _ => Gives::Value(value(&result, gives)?),
        };
        // A literal is a part of the function: another one is another function.
        let mut kind = (*name).to_string();
        let mut given = Vec::new();
        for ((ty, literal), written) in types.iter().zip(args) {
            given.push((value(ty, written)?, *literal));
            if *literal {
                kind += &format!("_{written}");
            }
        }
        self.both(i, line, kind, given, &gives, |args| prim(op, args, result.clone()))
    }

    /// The case on parameters and the one on literals. Of the arguments, those marked are literals in both.
    fn both(
        &mut self,
        i: usize,
        line: &'v str,
        kind: String,
        given: Vec<(Expr, bool)>,
        gives: &Gives<'v>,
        body: impl Fn(Vec<Expr>) -> Expr,
    ) -> Result<(), String> {
        let at = match self.by_kind.iter().find(|(k, _)| *k == kind) {
            Some((_, at)) => *at,
            None => {
                let named = |k: usize, x: &Expr, literal: bool| {
                    if literal { x.clone() } else { local(&format!("a{k}"), x.ty.clone()) }
                };
                let args = given.iter().enumerate().map(|(k, (x, literal))| named(k, x, *literal)).collect();
                let params = given.iter().enumerate().filter(|(_, (_, literal))| !literal);
                let params = params.map(|(k, (x, _))| param(&format!("a{k}"), x.ty.clone(), dty_of(&x.ty))).collect();
                let name = kind.replace(|c: char| !c.is_ascii_alphanumeric(), "_").to_lowercase();
                self.fns.push(func(name.trim_end_matches('_'), params, body(args)));
                self.by_kind.push((kind, self.fns.len() - 1));
                self.fns.len() - 1
            }
        };
        let args = given.iter().filter(|(_, literal)| !literal).map(|(x, _)| x.clone()).collect();
        self.cases.push((at, args, gives.clone(), line));
        self.fns.push(func(&format!("line_{}", i + 1), Vec::new(), body(given.into_iter().map(|(x, _)| x).collect())));
        self.cases.push((self.fns.len() - 1, Vec::new(), gives.clone(), line));
        Ok(())
    }

    fn finish(mut self) -> (Lir, Vec<End<'v>>) {
        let mut modules = Vec::new();
        for (i, some) in self.fns.chunks_mut(FULL).enumerate() {
            let name = format!("m{i}");
            let id = ModuleId(i as u32 + 1);
            for f in some {
                f.info.module = id;
                f.info.qualified = format!("{name}.{}", f.info.name);
            }
            modules.push(Module { id, path: format!("{name}.slg"), name, vocabularies: Vec::new() });
        }
        let mut ends = Vec::new();
        let mut checks = Vec::new();
        let mut rows = vec![0; self.fns.len()];
        for (at, args, gives, line) in self.cases {
            let f = &self.fns[at].info;
            let check = format!("{} case[{}]", f.qualified, rows[at]);
            rows[at] += 1;
            let (expect, stops) = match gives {
                Gives::Value(x) => (Expected::Value(x), None),
                Gives::Fail(name, args) => (Expected::Fail { name: name.into(), args }, None),
                // It never comes to be compared.
                Gives::Stop(code) => (Expected::Fail { name: "Never".into(), args: Vec::new() }, Some(code)),
            };
            ends.push(End { check: check.clone(), stops, line });
            checks.push(Check {
                name: check,
                module: format!("m{}", at / FULL),
                kind: CheckKind::Case,
                decl: f.qualified.clone(),
                what: CheckWhat::Case {
                    target: CaseTarget::Fn(FnId(at as u32)),
                    args: args.into_iter().map(Some).collect(),
                    expect,
                },
            });
        }
        let mut lir = lir(self.fns, Vec::new());
        lir.modules.truncate(1);
        lir.modules.extend(modules);
        lir.checks = checks;
        lir.types.push(rounding());
        (lir, ends)
    }
}

/// Core's `Rounding`, to be type [`ROUNDING`] of a program.
pub fn rounding() -> TypeDecl {
    let info = Info { module: ModuleId(0), qualified: "core.Rounding".into(), ..info("Rounding") };
    let variants = MODES.map(|m| Variant { name: m.into(), fields: Vec::new(), height: 1 }).into();
    TypeDecl {
        info,
        builtin: false,
        recursive: false,
        layout: None,
        view_of: None,
        sentence: None,
        def: TypeDef::Sum { variants },
    }
}

/// A function of the only argument.
fn on1(f: impl Fn(Expr) -> Expr) -> impl Fn(Vec<Expr>) -> Expr {
    move |mut args| args.pop().map_or_else(|| node(ExprKind::Unit, LTy::Unit), &f)
}

fn boolean(b: bool) -> Expr {
    node(ExprKind::Bool(b), LTy::Bool)
}

/// A value of `ty` as the file writes one.
fn value(ty: &LTy, written: &str) -> Result<Expr, String> {
    let bad = || format!("`{written}` is no value of the type");
    let number = |s: &str| s.parse::<i128>().map_err(|_| bad());
    Ok(match ty {
        LTy::Bool => boolean(written.parse().map_err(|_| bad())?),
        LTy::Named(_) => {
            let tag = MODES.iter().position(|m| *m == written).ok_or_else(bad)?;
            node(ExprKind::Variant { ty: ROUNDING, tag: tag as u32 }, ty.clone())
        }
        LTy::Float => {
            let bits = u64::from_str_radix(written, 16).map_err(|_| bad())?;
            node(ExprKind::Float(F64::new(f64::from_bits(bits))), LTy::Float)
        }
        // From two whole decimals.
        LTy::Exact => {
            let (num, den) = written.split_once('/').ok_or_else(bad)?;
            let whole = |n| prim(Prim::ExactOf, vec![int(n, LTy::Int), int(0, LTy::Int)], LTy::Exact);
            let (num, den) = (whole(number(num)?), number(den)?);
            if den == 1 { num } else { prim(Prim::ExactDiv, vec![num, whole(den)], LTy::Exact) }
        }
        LTy::Bytes => {
            let digits = written.strip_prefix("0x").ok_or_else(bad)?;
            let byte = |i| digits.get(i..i + 2).and_then(|d| u8::from_str_radix(d, 16).ok()).ok_or_else(bad);
            node(ExprKind::Bytes((0..digits.len()).step_by(2).map(byte).collect::<Result<_, _>>()?), LTy::Bytes)
        }
        LTy::Text | LTy::Url | LTy::Token => Expr { ty: ty.clone(), ..text(&unquoted(written)?) },
        LTy::List(of) | LTy::Array(of, _) => {
            let items = written.strip_prefix('[').and_then(|w| w.strip_suffix(']')).ok_or_else(bad)?;
            let items = items.split(',').filter(|s| !s.is_empty()).map(|x| value(of, x));
            node(ExprKind::List(items.collect::<Result<_, _>>()?), ty.clone())
        }
        LTy::Option(_) if written == "none" => node(ExprKind::None, ty.clone()),
        LTy::Option(of) => node(ExprKind::Some(Box::new(value(of, written)?)), ty.clone()),
        LTy::Qty(of, _) => Expr { ty: ty.clone(), ..value(of, written)? },
        _ => int(number(written)?, ty.clone()),
    })
}

/// A Text of the file: JSON, of which it uses these escapes.
fn unquoted(written: &str) -> Result<String, String> {
    let inside = written.strip_prefix('"').and_then(|w| w.strip_suffix('"')).ok_or("a Text without quotes")?;
    let mut out = String::new();
    let mut chars = inside.chars();
    while let Some(c) = chars.next() {
        out.push(match (c, if c == '\\' { chars.next() } else { None }) {
            (_, Some('n')) => '\n',
            (_, Some('t')) => '\t',
            (_, Some('u')) => {
                let code: String = chars.by_ref().take(4).collect();
                let c = u32::from_str_radix(&code, 16).ok().and_then(char::from_u32);
                c.ok_or_else(|| format!("the escape `\\u{code}`"))?
            }
            (_, Some(c @ ('"' | '\\'))) => c,
            (c, None) => c,
            (_, Some(c)) => return Err(format!("the escape `\\{c}`")),
        });
    }
    Ok(out)
}

/// The types of a primitive's arguments, which of them are literals always, and the type of its result.
fn signature(op: Prim) -> Result<(Vec<(LTy, bool)>, LTy), String> {
    let ty = |name: &str| {
        Ok(match name {
            "Int" => LTy::Int,
            "Bool" => LTy::Bool,
            "Text" => LTy::Text,
            "Bytes" => LTy::Bytes,
            "Date" => LTy::Date,
            "Url" => LTy::Url,
            "Option[Int]" => LTy::option(LTy::Int),
            "Option[Text]" => LTy::option(LTy::Text),
            "Exact" => LTy::Exact,
            "Rounding" => LTy::Named(ROUNDING),
            "List[Int]" => LTy::list(LTy::Int),
            "List[Exact]" => LTy::list(LTy::Exact),
            // The file orders and compares Floats.
            "Float" | "T" => LTy::Float,
            "List[Float]" | "List[T]" => LTy::list(LTy::Float),
            other => return Err(format!("a primitive on {other}")),
        })
    };
    let (args, result) = op.signature().split_once(" -> ").ok_or("no signature")?;
    let literal = |name: &str| {
        // A wrapping type and the type of what is rounded are known where they are written.
        let of_a_type = matches!(name, "bits" | "signed") && op.name().starts_with("int.") || name == "scale";
        of_a_type || op.meaning().contains(&format!("`{name}`")) && op.meaning().contains("literal")
    };
    let arg = |a: &str| match a.split_once(": ") {
        Some((n, t)) => Ok((ty(t)?, literal(n))),
        None => Ok((ty(a)?, false)),
    };
    let args = args.trim_matches(['(', ')']).split(", ").map(arg).collect::<Result<_, String>>()?;
    Ok((args, ty(result)?))
}

fn dim(text: &str) -> Result<Dim, String> {
    let bad = || format!("the unit `{text}`");
    let power = |part: &str, sign: i32| {
        let (name, n) = part.split_once('^').unwrap_or((part, "1"));
        let base = || [Base::M, Base::Kg, Base::S].into_iter().find(|b| b.symbol() == name).map(DimAtom::Base);
        let atom = Currency::named(name).map(DimAtom::Cur).or_else(base).ok_or_else(bad)?;
        Ok((atom, sign * n.parse::<i32>().map_err(|_| bad())?))
    };
    let mut parts = text.split('/');
    let over = parts.next().unwrap_or("").split('*').filter(|p| *p != "1").map(|p| power(p, 1));
    let powers: Vec<_> = over.chain(parts.map(|p| power(p, -1))).collect::<Result<_, String>>()?;
    Dim::product(powers).map_err(|_| bad())
}

/// A type as the file names it: `Decimal[2]`, `Float[m/s^2]`, `Money[USD]`.
fn shown_type(name: &str) -> Result<LTy, String> {
    let bad = || format!("the type `{name}`");
    let (base, inside) = name.split_once('[').map_or((name, None), |(b, i)| (b, Some(i.trim_end_matches(']'))));
    let of = match base {
        "Time" => LTy::Time,
        "Decimal" => {
            return Ok(LTy::Decimal { scale: inside.and_then(|s| s.parse().ok()).ok_or_else(bad)? });
        }
        "Money" => LTy::Decimal { scale: inside.and_then(Currency::named).ok_or_else(bad)?.digits() },
        "Exact" => LTy::Exact,
        "Float" => LTy::Float,
        "Int" => LTy::Int,
        "Id" => LTy::Id(Brand::Name("User".into())),
        "Date" => LTy::Date,
        "Url" => LTy::Url,
        "Token" => LTy::Token,
        "Bytes" => LTy::Bytes,
        word => LTy::Word(Word::named(word).ok_or_else(bad)?),
    };
    Ok(match inside {
        Some(unit) => LTy::Qty(Box::new(of), dim(unit)?),
        None => of,
    })
}

/// The declared type that asks no more than `t` does.
fn dty_of(t: &LTy) -> DTy {
    let boxed = |t: &LTy| Box::new(dty_of(t));
    match t {
        LTy::Bool => DTy::Bool,
        LTy::Int => DTy::Int,
        LTy::Text => DTy::Text,
        LTy::Time => DTy::Time,
        LTy::Decimal { scale } => DTy::Decimal { scale: *scale },
        LTy::Word(w) => DTy::Word(*w),
        LTy::Id(of) => DTy::Id(of.clone()),
        LTy::Date => DTy::Date,
        LTy::Url => DTy::Url,
        LTy::Token => DTy::Token,
        LTy::Float => DTy::Float,
        LTy::Bytes => DTy::Bytes,
        LTy::Named(id) => DTy::Named(*id),
        LTy::List(of) => DTy::List(boxed(of)),
        LTy::Array(of, n) => DTy::Array(boxed(of), *n),
        LTy::Atomic(of) => DTy::Atomic(boxed(of)),
        LTy::Qty(of, unit) if **of != LTy::Exact => DTy::Qty(boxed(of), unit.clone()),
        // Nothing declares a number that nobody has rounded.
        _ => DTy::Unit,
    }
}
