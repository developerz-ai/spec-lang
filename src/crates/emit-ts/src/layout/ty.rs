//! Types and the signatures made of them.

use super::assign;
use super::doc::*;
use super::expr::{Place, expr};
use super::tree::*;

/// What a type stands in, as far as its layout depends on it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Around {
    /// The argument of a generic, or alone in a tuple: a broken union starts where the type does.
    Whole,
    /// In a tuple with others.
    Tuple,
    /// Of the only parameter: an object type breaks with the parameters.
    OnlyParam,
    /// Under an operator that binds tighter: `(A | B)[]`.
    Operand,
    Union,
    /// The result of an arrow function, where `=>` of a type would read as the arrow's own.
    ArrowResult,
    Other,
}

pub fn ty(t: &Type<'_>, around: Around) -> Doc {
    let doc = match t {
        Type::Word(_, text) => Doc::from(*text),
        Type::Generic { name, args } => seq([Doc::from(*name), type_args(args)]),
        Type::Prefixed(op, t) => seq([Doc::from(*op), space(), ty(t, Around::Operand)]),
        Type::Array(t) => seq([ty(t, Around::Operand), "[]".into()]),
        Type::Tuple(of) if of.is_empty() => "[]".into(),
        Type::Tuple(of) => {
            let within = if of.len() > 1 { Around::Tuple } else { Around::Whole };
            seq(["[".into(), group(soft_block(comma_list(of.iter().map(|t| ty(t, within))))), "]".into()])
        }
        Type::Function(sig) => {
            let result = sig.result.as_ref().map_or_else(nil, |t| ty(t, Around::Other));
            group(returning(sig, seq([" =>".into(), space(), result])))
        }
        Type::Object { members, .. } if members.is_empty() => "{}".into(),
        Type::Object { open, members } => {
            let inner = spaced_block(object_members(members));
            let inner = if around == Around::OnlyParam { inner } else { group_if(inner, *open) };
            seq(["{".into(), inner, "}".into()])
        }
        Type::Union(of) => return union(t, of, around),
        Type::Indexed(t, index) => seq([ty(t, Around::Operand), "[".into(), ty(index, Around::Other), "]".into()]),
    };
    let parens = match t {
        Type::Function(_) => matches!(around, Around::Operand | Around::Union | Around::ArrowResult),
        Type::Prefixed(op, _) => around == Around::Operand && *op != "typeof",
        _ => false,
    };
    if parens { seq(["(".into(), doc, ")".into()]) } else { doc }
}

fn union(t: &Type<'_>, of: &[Type<'_>], around: Around) -> Doc {
    let parens = around == Around::Operand;
    if hugs(t) {
        let types = join(of.iter().map(|t| ty(t, Around::Union)), " | ".into());
        return if parens { seq(["(".into(), types, ")".into()]) } else { types };
    }
    // One variant per line, each two columns further than its `|`.
    let variants = of.iter().map(|t| indent(ty(t, Around::Union)));
    let types = join(variants, seq([line(Line::Space), "| ".into()]));
    let lead = |own_line: bool| {
        let bar = if own_line { seq([line(Line::Space), "| ".into()]) } else { "| ".into() };
        if_broken(bar, nil())
    };
    let doc = match around {
        Around::Whole => seq([lead(false), types]),
        Around::Operand => {
            seq(["(".into(), indent(seq([line(Line::Soft), lead(false), types])), line(Line::Soft), ")".into()])
        }
        Around::Tuple => seq([
            indent(seq([if_broken(seq(["(".into(), line(Line::Soft)]), nil()), lead(false), types])),
            line(Line::Soft),
            if_broken(")".into(), nil()),
        ]),
        Around::OnlyParam | Around::Union | Around::ArrowResult | Around::Other => indent(seq([lead(true), types])),
    };
    group(doc)
}

/// `<A, B>`, or nothing.
pub fn type_args(args: &[Type<'_>]) -> Doc {
    match args {
        [] => nil(),
        [one] if hugs(one) => seq(["<".into(), ty(one, Around::Whole), ">".into()]),
        _ => {
            let list = join(args.iter().map(|t| ty(t, Around::Whole)), seq([",".into(), line(Line::Space)]));
            group(seq(["<".into(), soft_block(list), ">".into()]))
        }
    }
}

/// A type without parts, but for a union of simple ones.
fn is_simple(t: &Type<'_>) -> bool {
    matches!(t, Type::Word(..))
}

fn is_nothing(t: &Type<'_>) -> bool {
    matches!(t, Type::Word(_, "null" | "void"))
}

/// Whether the type stays on the line of the bracket before it: a word, an object, or one of them or nothing.
fn hugs(t: &Type<'_>) -> bool {
    match t {
        Type::Union(of) => {
            of.iter().filter(|t| is_nothing(t)).count() + 1 == of.len()
                && of.iter().any(|t| matches!(t, Type::Object { .. } | Type::Generic { .. }) || is_named(t))
        }
        Type::Object { .. } => true,
        t => is_simple(t),
    }
}

/// A type a program or the runtime declares, not one of the language.
pub fn is_named(t: &Type<'_>) -> bool {
    const KEYWORDS: &[&str] = &[
        "any",
        "bigint",
        "boolean",
        "never",
        "null",
        "number",
        "object",
        "string",
        "symbol",
        "undefined",
        "unknown",
        "void",
    ];
    matches!(t, Type::Word(Atom::Name, name) if !KEYWORDS.contains(name))
}

/// A word, or a list (or a list of lists) of a word or of a generic of one word.
pub fn is_plain(t: &Type<'_>) -> bool {
    match t {
        Type::Array(of) => {
            let of = if let Type::Array(inner) = &**of { inner } else { of };
            match &**of {
                Type::Generic { args, .. } => matches!(&args[..], [one] if is_simple(one)),
                of => is_simple(of),
            }
        }
        t => is_simple(t),
    }
}

/// The members of an object type, with `;` between them.
fn object_members(members: &[Item<'_, Member<'_>>]) -> Doc {
    let last = members.len().saturating_sub(1);
    let docs = members.iter().enumerate().map(|(i, m)| {
        let end = if i == last { if_broken(";".into(), nil()) } else { ";".into() };
        super::stmt::item(m, i == 0, line(Line::Space), seq([group(member(&m.node)), end]))
    });
    seq(docs)
}

pub fn member(m: &Member<'_>) -> Doc {
    let modifier = |readonly: bool| if readonly { "readonly ".into() } else { nil() };
    match m {
        Member::Field { readonly, name, ty: t } => seq([modifier(*readonly), Doc::from(*name), annotation(Some(t))]),
        Member::Method { name, sig } => seq([Doc::from(*name), group(signature(sig))]),
        Member::Index { readonly, name, key, ty: t } => seq([
            modifier(*readonly),
            group(seq(["[".into(), soft_block(seq([Doc::from(*name), annotation(Some(key))])), "]".into()])),
            annotation(Some(t)),
        ]),
    }
}

/// `(a: A, b: B): C`
pub fn signature(sig: &Signature<'_>) -> Doc {
    returning(sig, annotation(sig.result.as_ref()))
}

/// The parameters, then `result`, which prints the result type.
fn returning(sig: &Signature<'_>, result: Doc) -> Doc {
    let object = matches!(sig.result, Some(Type::Object { .. }));
    let params = params(&sig.params);
    // The result breaks before the only parameter does.
    let grouped = sig.params.len() == 1 && sig.result.is_some() && (object || result.will_break());
    seq([if grouped { group(params) } else { params }, result])
}

pub fn params(params: &[Param<'_>]) -> Doc {
    match params {
        [] => "()".into(),
        [Param { ty: Some(t @ Type::Object { .. }), default: None, readonly: false, name }] => {
            seq(["(".into(), Doc::from(*name), ": ".into(), ty(t, Around::OnlyParam), ")".into()])
        }
        _ => seq(["(".into(), soft_block(comma_list(params.iter().map(param))), ")".into()]),
    }
}

fn param(p: &Param<'_>) -> Doc {
    let modifier = if p.readonly { "readonly ".into() } else { nil() };
    let name = group(seq([modifier, Doc::from(p.name), annotation(p.ty.as_ref())]));
    let default = p.default.as_ref().map(|e| seq([" = ".into(), expr(e, Place::Default)]));
    seq([name, default.unwrap_or_else(nil)])
}

/// `: T`, or nothing.
pub fn annotation(t: Option<&Type<'_>>) -> Doc {
    annotation_in(t, Around::Other)
}

pub fn annotation_in(t: Option<&Type<'_>>, around: Around) -> Doc {
    t.map_or_else(nil, |t| seq([":".into(), space(), ty(t, around)]))
}

/// Whether the arguments of a generic make a call long enough to break inside them.
pub fn is_complex_args(args: &[Type<'_>]) -> bool {
    match args {
        [] => false,
        [one] => matches!(one, Type::Union(_) | Type::Object { .. }),
        _ => true,
    }
}

/// `type A = T`, without its `;`.
pub fn alias(name: &str, t: &Type<'_>) -> Doc {
    assign::fluid_right(Doc::from(name), ty(t, Around::Other))
}
