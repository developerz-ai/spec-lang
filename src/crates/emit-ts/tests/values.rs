//! Values beyond `Int` and `Text`, from programs made by hand: each line of `lir/vectors/values.tsv` as a printed
//! function that must give what the line says, on literals and on parameters; and what a declared type lets through.

#![allow(clippy::panic, clippy::expect_used)]

mod support;

use spec_lang_ir::num::{Base, Currency, Dim, DimAtom, F64, Word};
use spec_lang_ir::{Brand, ModuleId, TypeId};
use spec_lang_lir::build::{self, block, func, int, local, node, prim, stmt, text};
use spec_lang_lir::node::{Expr, ExprKind, Part, Place, PlaceRoot, StmtKind};
use spec_lang_lir::program::{Func, Info, Module, TypeDecl, TypeDef, Variant};
use spec_lang_lir::{DTy, LTy, Lir, Prim};
use std::collections::BTreeMap;
use support::{project, script};

/// A declared type, values it lets through and values it does not.
type Declared = ((DTy, LTy), Vec<Expr>, Vec<Expr>);

const VECTORS: &str = include_str!("../../lir/vectors/values.tsv");

/// Core's `Rounding`, the first type after `Option` and `Result`.
const ROUNDING: TypeId = TypeId(2);
const MODES: [&str; 6] = ["floor", "ceil", "trunc", "away", "half_even", "half_away"];

/// Prints what a call gives as `values.tsv` writes it.
const SCRIPT: &str = r#"
import * as rt from "./src/runtime/index.ts";

const bits = new DataView(new ArrayBuffer(8));

function written(v: unknown): string {
  if (typeof v === "number") {
    // JavaScript shows neither the sign of a NaN nor that of a zero.
    bits.setFloat64(0, Number.isNaN(v) ? Number.NaN : v + 0);
    return bits.getBigUint64(0).toString(16).padStart(16, "0");
  }
  if (typeof v === "string") return JSON.stringify(v);
  if (v instanceof Uint8Array) return `0x${Buffer.from(v).toString("hex")}`;
  if (typeof v === "object" && v !== null && "den" in v) return `${v.num}/${v.den}`;
  return Array.isArray(v) ? `[${v.map(written).join(",")}]` : String(v);
}

function ended(call: () => unknown): string {
  try {
    return written(call());
  } catch (e) {
    if (e instanceof rt.Failure) return `fail ${e.failure}`;
    if (e instanceof rt.Stop) return `stop ${e.code}`;
    throw e;
  }
}

for (let i = 0; await Bun.file(`./src/m${i}.ts`).exists(); i++) {
  for (const [name, call] of Object.entries(await import(`./src/m${i}.ts`))) {
    if (/^[cls][0-9]+$/.test(name)) console.log(`${name} ${ended(call as () => unknown)}`);
  }
}
"#;

/// A program of these functions, some hundreds in a module, with core's `Rounding`.
fn program(mut fns: Vec<Func>) -> Lir {
    const FULL: usize = 60;
    let mut modules = Vec::new();
    for (i, some) in fns.chunks_mut(FULL).enumerate() {
        let id = ModuleId(i as u32 + 1);
        let name = format!("m{i}");
        for f in some {
            f.info.module = id;
            f.info.qualified = format!("{name}.{}", f.info.name);
        }
        modules.push(Module { id, path: format!("{name}.slg"), name, vocabularies: Vec::new() });
    }
    let mut lir = build::lir(fns, Vec::new());
    lir.modules.truncate(1);
    lir.modules.extend(modules);
    let info = Info { module: ModuleId(0), qualified: "core.Rounding".into(), ..build::info("Rounding") };
    let variants = MODES.map(|m| Variant { name: m.into(), fields: Vec::new(), height: 1 }).into();
    lir.types.push(TypeDecl { info, builtin: false, recursive: false, def: TypeDef::Sum { variants } });
    lir
}

fn float(x: f64) -> Expr {
    node(ExprKind::Float(F64::new(x)), LTy::Float)
}

fn boolean(b: bool) -> Expr {
    node(ExprKind::Bool(b), LTy::Bool)
}

/// `num / den`: from two whole decimals where the denominator is no 1.
fn exact(num: i128, den: i128) -> Expr {
    let whole = |n| prim(Prim::ExactOf, vec![int(n, LTy::Int), int(0, LTy::Int)], LTy::Exact);
    if den == 1 { whole(num) } else { prim(Prim::ExactDiv, vec![whole(num), whole(den)], LTy::Exact) }
}

/// A value of `ty` as the file writes one.
fn value(ty: &LTy, written: &str) -> Expr {
    let number = |s: &str| s.parse::<i128>().unwrap_or_else(|_| panic!("no Int: {s}"));
    match ty {
        LTy::Bool => boolean(written == "true"),
        LTy::Named(_) => {
            let tag = MODES.iter().position(|m| *m == written).unwrap_or_else(|| panic!("no rounding: {written}"));
            node(ExprKind::Variant { ty: ROUNDING, tag: tag as u32 }, ty.clone())
        }
        LTy::Float => float(f64::from_bits(u64::from_str_radix(written, 16).expect("the bits of a Float"))),
        LTy::Exact => {
            let (num, den) = written.split_once('/').expect("a fraction");
            exact(number(num), number(den))
        }
        LTy::Bytes => {
            let digits = written.strip_prefix("0x").expect("bytes");
            let byte = |i| u8::from_str_radix(&digits[i..i + 2], 16).expect("a byte");
            node(ExprKind::Bytes((0..digits.len()).step_by(2).map(byte).collect()), LTy::Bytes)
        }
        LTy::Text | LTy::Url | LTy::Token => Expr { ty: ty.clone(), ..text(&unquoted(written)) },
        LTy::List(of) => {
            let items = written.trim_start_matches('[').trim_end_matches(']').split(',').filter(|s| !s.is_empty());
            node(ExprKind::List(items.map(|x| value(of, x)).collect()), ty.clone())
        }
        LTy::Qty(of, _) => Expr { ty: ty.clone(), ..value(of, written) },
        _ => int(number(written), ty.clone()),
    }
}

/// A Text of the file: JSON, of which it uses these escapes.
fn unquoted(written: &str) -> String {
    let mut out = String::new();
    let mut chars = written[1..written.len() - 1].chars();
    while let Some(c) = chars.next() {
        out.push(match (c, if c == '\\' { chars.next() } else { None }) {
            (_, Some('n')) => '\n',
            (_, Some('t')) => '\t',
            (_, Some(c @ ('"' | '\\'))) => c,
            (c, None) => c,
            (_, Some(c)) => panic!("an escape `\\{c}` in {written}"),
        });
    }
    out
}

/// The types of a primitive's arguments, which of them are literals always, and the type of its result.
fn signature(op: Prim) -> (Vec<(LTy, bool)>, LTy) {
    let ty = |name: &str| match name {
        "Int" => LTy::Int,
        "Bool" => LTy::Bool,
        "Text" => LTy::Text,
        "Bytes" => LTy::Bytes,
        "Exact" => LTy::Exact,
        "Rounding" => LTy::Named(ROUNDING),
        "List[Int]" => LTy::list(LTy::Int),
        "List[Exact]" => LTy::list(LTy::Exact),
        // The file orders and compares Floats.
        "Float" | "T" => LTy::Float,
        "List[Float]" | "List[T]" => LTy::list(LTy::Float),
        other => panic!("a primitive on {other}"),
    };
    let (args, result) = op.signature().split_once(" -> ").expect("a signature");
    let literal = |name: &str| {
        let wraps = op.name().starts_with("int.") && ["bits", "signed"].contains(&name);
        wraps || op.meaning().contains(&format!("`{name}`")) && op.meaning().contains("literal")
    };
    let arg = |a: &str| a.split_once(": ").map_or_else(|| (ty(a), false), |(n, t)| (ty(t), literal(n)));
    (args.trim_matches(['(', ')']).split(", ").map(arg).collect(), ty(result))
}

fn dim(text: &str) -> Dim {
    let atom = |name: &str| match Currency::named(name) {
        Some(c) => DimAtom::Cur(c),
        None => DimAtom::Base(
            [Base::M, Base::Kg, Base::S].into_iter().find(|b| b.symbol() == name).unwrap_or_else(|| panic!("{name}")),
        ),
    };
    let power = |part: &str, sign: i32| {
        let (name, n) = part.split_once('^').unwrap_or((part, "1"));
        (atom(name), sign * n.parse::<i32>().expect("an exponent"))
    };
    let mut parts = text.split('/');
    let over = parts.next().unwrap_or("").split('*').filter(|p| *p != "1").map(|p| power(p, 1)).collect::<Vec<_>>();
    Dim::product(over.into_iter().chain(parts.map(|p| power(p, -1)))).expect("a unit")
}

/// A type as the file names it: `Decimal[2]`, `Float[m/s^2]`, `Money[USD]`.
fn shown_type(name: &str) -> LTy {
    let (base, inside) = name.split_once('[').map_or((name, None), |(b, i)| (b, Some(i.trim_end_matches(']'))));
    let of = match base {
        "Time" => LTy::Time,
        "Decimal" => return LTy::Decimal { scale: inside.expect("a scale").parse().expect("a scale") },
        "Money" => LTy::Decimal { scale: inside.and_then(Currency::named).expect("a currency").digits() },
        "Exact" => LTy::Exact,
        "Float" => LTy::Float,
        "Int" => LTy::Int,
        "Id" => LTy::Id(Brand::Name("User".into())),
        "Date" => LTy::Date,
        "Url" => LTy::Url,
        "Token" => LTy::Token,
        "Bytes" => LTy::Bytes,
        word => LTy::Word(Word::named(word).unwrap_or_else(|| panic!("a type {word}"))),
    };
    inside.map_or(of.clone(), |unit| LTy::Qty(Box::new(of), dim(unit)))
}

fn shown(e: Expr) -> Expr {
    node(ExprKind::Interp(vec![Part::Show(e)]), LTy::Text)
}

/// What the printed functions give, by name.
fn ends(test: &str, fns: Vec<Func>) -> BTreeMap<String, String> {
    let lines = script(&project(test, &program(fns)), "ends.ts", SCRIPT);
    let pair = |l: String| l.split_once(' ').map(|(n, v)| (n.to_string(), v.to_string())).expect("a name and a value");
    lines.into_iter().map(pair).collect()
}

#[test]
fn every_line_of_the_vectors_holds_of_what_is_printed() {
    let mut fns = Vec::new();
    let mut expected = Vec::new();
    for (i, line) in VECTORS.lines().enumerate() {
        let fields: Vec<&str> = line.split('\t').collect();
        let [name, args @ .., gives] = fields.as_slice() else { panic!("{line}") };
        let mut wants = |name: String, gives: &str| expected.push((name, gives.to_string(), line));
        if let ("show" | "print", [ty, written]) = (*name, args) {
            let x = value(&shown_type(ty), written);
            // In a list, a text is shown and not raw.
            let list = LTy::list(x.ty.clone());
            let x = if *name == "show" { node(ExprKind::List(vec![x]), list) } else { x };
            fns.push(func(&format!("s{i}"), Vec::new(), shown(x)));
            let gives =
                if *name == "show" { format!("\"[{}]\"", &gives[1..gives.len() - 1]) } else { gives.to_string() };
            wants(format!("s{i}"), &gives);
            continue;
        }
        let op = *Prim::ALL.iter().find(|p| p.name() == *name).unwrap_or_else(|| panic!("no primitive {name}"));
        let (types, result) = signature(op);
        assert_eq!(types.len(), args.len(), "{line}");
        let values: Vec<Expr> = types.iter().zip(args).map(|((t, _), a)| value(t, a)).collect();
        fns.push(func(&format!("l{i}"), Vec::new(), prim(op, values.clone(), result.clone())));

        // The same of parameters.
        let mut params = Vec::new();
        let mut inner = Vec::new();
        let mut given = Vec::new();
        for (k, (v, (t, literal))) in values.into_iter().zip(&types).enumerate() {
            if *literal {
                inner.push(v);
            } else {
                let name = format!("a{k}");
                params.push(build::param(&name, t.clone(), declared(t)));
                inner.push(local(&name, t.clone()));
                given.push(Some(v));
            }
        }
        let callee = spec_lang_ir::FnId(fns.len() as u32);
        fns.push(func(&format!("p{i}"), params, prim(op, inner, result.clone())));
        fns.push(func(&format!("c{i}"), Vec::new(), node(ExprKind::CallFn { func: callee, args: given }, result)));
        ["l", "c"].iter().for_each(|kind| wants(format!("{kind}{i}"), gives));
    }
    let ends = ends("vectors", fns);
    assert_eq!(ends.len(), expected.len());
    let wrong: Vec<String> = expected
        .iter()
        .filter(|(name, gives, _)| ends[name] != *gives)
        .map(|(name, _, line)| format!("{name}: {line}\n    gave {}", ends[name]))
        .collect();
    assert!(wrong.is_empty(), "{} of {}:\n{}", wrong.len(), expected.len(), wrong.join("\n"));
}

/// The declared type that is no more than `t`.
fn declared(t: &LTy) -> DTy {
    match t {
        LTy::Int => DTy::Int,
        LTy::Bool => DTy::Bool,
        LTy::Text => DTy::Text,
        LTy::Float => DTy::Float,
        LTy::Bytes => DTy::Bytes,
        LTy::Named(id) => DTy::Named(*id),
        LTy::List(of) => DTy::List(Box::new(declared(of))),
        // Nothing declares a decimal nobody rounded: its value is checked as what it is stored as would be.
        _ => DTy::Unit,
    }
}

#[test]
fn a_declared_type_lets_its_own_values_through() {
    let usd = || Dim::product([(DimAtom::Cur(Currency::named("USD").expect("USD")), 1)]).expect("a unit");
    let boxed = |t: DTy| Box::new(t);
    let word = |w| (DTy::Word(w), LTy::Word(w));
    let time = |lo, hi, inclusive| (DTy::Between { of: boxed(DTy::Time), lo, hi, inclusive }, LTy::Time);
    let ratio = |inclusive| {
        let (lo, hi) = (F64::new(0.0), F64::new(1.0));
        (DTy::FloatRange { of: boxed(DTy::Float), lo, hi, inclusive }, LTy::Float)
    };
    let money = DTy::Qty(boxed(DTy::Decimal { scale: 2 }), usd());
    let price = (
        DTy::Between { of: boxed(money), lo: 0, hi: 500, inclusive: true },
        LTy::Qty(Box::new(LTy::Decimal { scale: 2 }), usd()),
    );
    let len = |of: DTy, t: LTy, lo, hi| (DTy::Len { of: boxed(of), lo, hi }, t);
    let bytes = |b: &[u8]| node(ExprKind::Bytes(b.to_vec()), LTy::Bytes);
    let ints = |n: i128| node(ExprKind::List((0..n).map(|i| int(i, LTy::Int)).collect()), LTy::list(LTy::Int));

    let cases: Vec<Declared> = vec![
        (word(Word::U8), vec![int(0, LTy::Int), int(255, LTy::Int)], vec![int(-1, LTy::Int), int(256, LTy::Int)]),
        (word(Word::I8), vec![int(-128, LTy::Int), int(127, LTy::Int)], vec![int(-129, LTy::Int), int(128, LTy::Int)]),
        (word(Word::U64), vec![int((1 << 64) - 1, LTy::Int)], vec![int(1 << 64, LTy::Int)]),
        (
            time(40, 60, true),
            vec![int(40, LTy::Time), int(60, LTy::Time)],
            vec![int(39, LTy::Time), int(61, LTy::Time)],
        ),
        (time(40, 60, false), vec![int(59, LTy::Time)], vec![int(60, LTy::Time)]),
        (ratio(true), vec![float(0.0), float(1.0)], vec![float(-0.1), float(1.1), float(f64::NAN)]),
        (ratio(false), vec![float(0.5)], vec![float(1.0), float(f64::NAN)]),
        (price, vec![int(500, LTy::Int)], vec![int(501, LTy::Int), int(-1, LTy::Int)]),
        (len(DTy::Text, LTy::Text, 1, 2), vec![text("é😀")], vec![text(""), text("abc")]),
        (len(DTy::Bytes, LTy::Bytes, 2, 2), vec![bytes(b"ab")], vec![bytes(b"a"), bytes(b"abc")]),
        (len(DTy::List(boxed(DTy::Int)), LTy::list(LTy::Int), 0, 3), vec![ints(3)], vec![ints(4)]),
    ];
    let mut fns = Vec::new();
    let mut expected = BTreeMap::new();
    for ((check, ty), good, bad) in cases {
        let callee = spec_lang_ir::FnId(fns.len() as u32);
        let takes = func(&format!("takes{}", fns.len()), vec![build::param("x", ty, check)], boolean(true));
        fns.push(takes);
        for (x, fits) in good.into_iter().map(|x| (x, true)).chain(bad.into_iter().map(|x| (x, false))) {
            let name = format!("c{}", expected.len());
            let call = node(ExprKind::CallFn { func: callee, args: vec![Some(x)] }, LTy::Bool);
            fns.push(func(&name, Vec::new(), call));
            expected.insert(name, if fits { "true" } else { "stop E-CLAIM" }.to_string());
        }
    }
    assert_eq!(ends("declared", fns), expected);
}

/// JavaScript has a zero with a sign, which only a quotient could show; and a calendar goes on before its first year.
#[test]
fn a_zero_has_no_sign_and_a_date_may_lie_before_the_first_year() {
    let two = |op, a, b| prim(op, vec![a, b], LTy::Float);
    let zeros = [
        two(Prim::FloatMul, float(0.0), float(-1.0)),
        prim(Prim::FloatNeg, vec![float(0.0)], LTy::Float),
        two(Prim::FloatDiv, float(0.0), float(-5.0)),
        two(Prim::FloatMin, two(Prim::FloatMul, float(0.0), float(-1.0)), float(0.0)),
    ];
    let mut fns = Vec::new();
    let mut expected = BTreeMap::new();
    let mut wants = |body: Expr, gives: &str| {
        let name = format!("c{}", expected.len());
        fns.push(func(&name, Vec::new(), body));
        expected.insert(name, gives.to_string());
    };
    for zero in zeros {
        wants(shown(zero.clone()), "\"0.0\"");
        wants(prim(Prim::Eq, vec![zero.clone(), float(0.0)], LTy::Bool), "true");
        wants(two(Prim::FloatDiv, float(1.0), zero), "7ff0000000000000");
    }
    for (days, date) in [(-719_468, "0000-03-01"), (-719_469, "0000-02-29"), (-719_528, "0000-01-01")] {
        wants(shown(int(days, LTy::Date)), &format!("\"date\\\"{date}\\\"\""));
    }
    assert_eq!(ends("zeros", fns), expected);
}

/// What an operation adds to a list of a given size is counted, though every item is fine by itself.
#[test]
fn a_list_of_a_size_stays_one() {
    let ints = || LTy::list(LTy::Int);
    let sized = || DTy::Len { of: Box::new(DTy::List(Box::new(DTy::Int))), lo: 0, hi: 2 };
    let xs = || Place {
        root: PlaceRoot::Local("xs".into()),
        path: Vec::new(),
        ty: ints(),
        check: Some(sized()),
        key: None,
        around: Vec::new(),
    };
    let pushes = |name: &str, n: i128| {
        let empty = node(ExprKind::List(Vec::new()), ints());
        let mut body =
            vec![StmtKind::Let { name: "xs".into(), mutable: true, ty: ints(), check: Some(sized()), value: empty }];
        let push = |k| StmtKind::Mutate { place: xs(), op: Prim::ListPush, args: vec![int(k, LTy::Int)] };
        body.extend((1..=n).map(push));
        body.push(StmtKind::Return(Some(shown(local("xs", ints())))));
        func(name, Vec::new(), block(body.into_iter().map(stmt).collect(), LTy::Text))
    };
    let expected = [("c2", "\"[1, 2]\""), ("c3", "stop E-CLAIM")].map(|(n, v)| (n.to_string(), v.to_string()));
    assert_eq!(ends("sizes", vec![pushes("c2", 2), pushes("c3", 3)]), BTreeMap::from(expected));
}
