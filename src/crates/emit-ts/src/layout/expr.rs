//! Expressions: which of them need parentheses, and how operators, conditions, literals and lists break.

use super::assign;
use super::call::{self, Arrow};
use super::chain;
use super::doc::*;
use super::parse_expr::{Prec, binding};
use super::tree::*;
use super::ty::{Around, ty};

/// What an expression stands in, as far as its layout or its parentheses depend on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place<'t> {
    /// An argument of a call.
    Argument,
    /// An element, an index, the subject of a loop: nothing around it matters.
    Other,
    Statement,
    Return,
    ArrowBody,
    Template,
    /// The test of an `if` or a `while`.
    Test,
    /// The value a name is declared with.
    Value,
    /// The value of a parameter that nobody gives.
    Default,
    /// The value assigned to a place, which may be only a name.
    Assigned {
        name: bool,
    },
    /// The value of a property.
    Pair,
    /// The left side of an assignment.
    Target,
    /// The test of a conditional expression. For its three parts, `held` tells that a call or a `return` holds
    /// the conditional.
    CondTest {
        held: bool,
    },
    CondThen {
        held: bool,
    },
    CondElse {
        held: bool,
    },
    /// Of a binary operator.
    Left(&'t str),
    Right(&'t str),
    Unary(&'t str),
    Spread,
    /// The value of an `as`, with a cast that is itself a value, returned, or under a unary operator when `held`.
    As {
        held: bool,
    },
    /// What is called, with how many arguments. For it and `Object`, `held` is that of the whole chain of fields
    /// and calls.
    Callee {
        args: usize,
        held: bool,
    },
    /// What `new` makes.
    Class,
    /// What a field or an index is taken from; `whole` when the fields after it stay on its line.
    Object {
        whole: bool,
        held: bool,
    },
    Index,
}

pub fn expr(e: &Expr<'_>, place: Place<'_>) -> Doc {
    let doc = bare(e, place);
    if needs_parens(e, place) { seq(["(".into(), doc, ")".into()]) } else { doc }
}

/// Whether a value stands here that is given a name, assigned, returned, or under a unary operator.
fn is_operand(place: Place<'_>) -> bool {
    matches!(place, Place::Value | Place::Default | Place::Assigned { .. } | Place::Return | Place::Unary(_))
}

/// As [`is_operand`], for the chain of fields and calls this is part of.
pub fn is_held(place: Place<'_>) -> bool {
    match place {
        Place::Object { held, .. } | Place::Callee { held, .. } | Place::As { held } => held,
        place => is_operand(place),
    }
}

fn bare(e: &Expr<'_>, place: Place<'_>) -> Doc {
    match e {
        Expr::Atom(_, text) => Doc::from(*text),
        Expr::Template(pieces) => template(pieces),
        Expr::Unary { op, arg } => seq([Doc::from(*op), expr(arg, Place::Unary(op))]),
        Expr::Binary { .. } => binary(e, place),
        Expr::Cond { test, then, els } => cond(test, then, els, place),
        Expr::Assign { left, right } => assign::assign(left, right),
        Expr::As { value, ty: t } => {
            let doc =
                seq([expr(value, Place::As { held: is_operand(place) }), " as".into(), space(), ty(t, Around::Other)]);
            if matches!(place, Place::Callee { .. } | Place::Class | Place::Object { .. }) {
                group(soft_block(doc))
            } else {
                doc
            }
        }
        Expr::Call { callee, types, args } => chain::call(e, callee, types, args, place),
        Expr::New { callee, types, args } => call::new(callee, types, args),
        Expr::Field { .. } | Expr::Index { .. } => chain::member(e, place),
        Expr::Array(items) => array(items),
        Expr::Object { open, props } => object(*open, props),
        Expr::Arrow { .. } => Arrow::of(e).map_or_else(nil, |a| a.doc(place)),
        Expr::Spread(value) => seq(["...".into(), expr(value, Place::Spread)]),
    }
}

fn needs_parens(e: &Expr<'_>, place: Place<'_>) -> bool {
    use Place::*;
    let head = matches!(place, Callee { .. } | Class | Object { .. });
    let operand = matches!(place, Left(_) | Right(_) | Unary(_));
    let cond_part = matches!(place, CondTest { .. } | CondThen { .. } | CondElse { .. });
    match e {
        Expr::Arrow { .. } => head || operand || matches!(place, As { .. } | CondTest { .. }),
        Expr::Cond { .. } => head || operand || matches!(place, As { .. } | Spread | CondTest { .. }),
        Expr::As { .. } => head || operand || cond_part || place == Spread,
        Expr::Binary { op, .. } => match place {
            Left(outer) => under(op, outer, false),
            Right(outer) => under(op, outer, true),
            _ => head || matches!(place, Unary(_) | As { .. } | Spread),
        },
        Expr::Unary { op, .. } => head || (*op == "-" && place == Unary("-")),
        Expr::Assign { .. } => place != Statement,
        // `1.a` would be a number with a fraction.
        Expr::Atom(Atom::Number, _) => matches!(place, Object { .. }),
        _ => false,
    }
}

/// Whether `inner` needs parentheses as an operand of `outer`.
fn under(inner: &str, outer: &str, right: bool) -> bool {
    let (Some(a), Some(b)) = (binding(inner), binding(outer)) else { return false };
    a < b || (a == b && (right || !flattens(outer, inner))) || b == Prec::Shift || (a, b) == (Prec::And, Prec::Or)
}

/// Whether `a inner b outer c` is laid out as one row of three operands.
fn flattens(outer: &str, inner: &str) -> bool {
    let prec = binding(outer);
    prec == binding(inner)
        && match prec {
            Some(Prec::Equality | Prec::Shift) => false,
            // `(a * b) / c`
            Some(Prec::Product) => inner == outer,
            _ => true,
        }
}

// ---- operators ---------------------------------------------------------------------------------------

fn is_logical(e: &Expr<'_>) -> bool {
    matches!(e, Expr::Binary { op: "&&" | "||", .. })
}

/// A logical operator whose right side opens on its line: `a && { ... }`.
pub fn is_inline(e: &Expr<'_>) -> bool {
    let Expr::Binary { right, .. } = e else { return false };
    is_logical(e)
        && match &**right {
            Expr::Object { props, .. } => !props.is_empty(),
            Expr::Array(items) => !items.is_empty(),
            _ => false,
        }
}

fn binary(e: &Expr<'_>, place: Place<'_>) -> Doc {
    let mut parts = Vec::new();
    let around = match place {
        Place::Left(op) | Place::Right(op) => Some(matches!(op, "&&" | "||")),
        _ => None,
    };
    operands(e, around, place == Place::Test, &mut parts);
    let row = matches!(place, Place::Return | Place::ArrowBody | Place::Template)
        || matches!(
            place,
            Place::CondTest { held: false } | Place::CondThen { held: false } | Place::CondElse { held: false }
        );
    let value = matches!(place, Place::Value | Place::Assigned { .. } | Place::Pair);
    match place {
        Place::Test => seq(parts),
        Place::Callee { .. } | Place::Class | Place::Object { .. } | Place::Unary(_) => group(soft_block(seq(parts))),
        _ if row || if is_inline(e) { parts.len() <= 2 } else { value } => group(seq(parts)),
        _ => {
            let rest = parts.split_off(1);
            group(seq([seq(parts), indent(seq(rest))]))
        }
    }
}

/// The first operand, then each operator with the operand after it. `around` is the kind of the operator this one
/// is an operand of, logical or not; `test` that the whole is the test of an `if`.
fn operands(e: &Expr<'_>, around: Option<bool>, test: bool, out: &mut Vec<Doc>) {
    let Expr::Binary { op, left, right } = e else { return };
    let logical = is_logical(e);
    match &**left {
        Expr::Binary { op: inner, .. } if flattens(op, inner) => operands(left, Some(logical), test, out),
        _ => out.push(group(expr(left, Place::Left(op)))),
    }
    let gap = if is_inline(e) { space() } else { line(Line::Space) };
    let doc = seq([space(), Doc::from(*op), gap, expr(right, Place::Right(op))]);
    let alike = |e: &Expr<'_>| matches!(e, Expr::Binary { .. }) && is_logical(e) == logical;
    let joined = around == Some(logical) || alike(left) || alike(right) || (test && logical);
    out.push(if joined { doc } else { group(doc) });
}

/// `test ? then : els`
fn cond(test: &Expr<'_>, then: &Expr<'_>, els: &Expr<'_>, place: Place<'_>) -> Doc {
    let held = matches!(place, Place::Argument | Place::Return);
    let is_cond = |e: &Expr<'_>| matches!(e, Expr::Cond { .. });
    let test_doc = expr(test, Place::CondTest { held });
    let test_doc = if matches!(place, Place::CondElse { .. }) { indent(test_doc) } else { test_doc };
    let then_doc = indent(expr(then, Place::CondThen { held }));
    let then_doc = if is_cond(then) {
        seq([if_broken(nil(), "(".into()), then_doc, if_broken(nil(), ")".into())])
    } else {
        then_doc
    };
    let els_doc = indent(expr(els, Place::CondElse { held }));
    let branches = seq([line(Line::Space), "? ".into(), then_doc, line(Line::Space), ": ".into(), els_doc]);
    match place {
        // A row of conditions stands at one level.
        Place::CondThen { .. } | Place::CondElse { .. } => seq([test_doc, branches]),
        Place::CondTest { .. } => group(soft_block(seq([test_doc, indent(branches)]))),
        Place::Object { held: true, .. } | Place::Callee { held: true, .. } | Place::As { held: true } => {
            group(soft_block(group(seq([test_doc, indent(branches)]))))
        }
        Place::Object { .. } => group(seq([test_doc, indent(branches), line(Line::Soft)])),
        _ => group(seq([test_doc, indent(branches)])),
    }
}

// ---- literals ----------------------------------------------------------------------------------------

fn template(pieces: &[Piece<'_>]) -> Doc {
    let docs = pieces.iter().map(|p| match p {
        Piece::Raw(text) => Doc::from(*text),
        Piece::Show(e) => {
            let doc = expr(e, Place::Template);
            // It stays on the line of the text whatever its length, unless a function with a body is in it.
            let doc = match e {
                _ if !doc.will_break() => doc.flat(),
                Expr::Field { .. } | Expr::Index { .. } | Expr::Cond { .. } | Expr::As { .. } | Expr::Binary { .. } => {
                    soft_block(doc)
                }
                _ => doc,
            };
            seq(["${".into(), doc, "}".into()])
        }
    });
    seq(["`".into(), seq(docs), "`".into()])
}

fn array(items: &[Expr<'_>]) -> Doc {
    if items.is_empty() {
        return "[]".into();
    }
    // A table: rows of at least two cells each, one row per line.
    let rows = |n: fn(&Expr<'_>) -> usize| items.len() > 1 && items.iter().all(|e| n(e) > 1);
    let table = rows(|e| if let Expr::Object { props, .. } = e { props.len() } else { 0 })
        || rows(|e| if let Expr::Array(items) = e { items.len() } else { 0 });
    let docs = items.iter().map(|e| group(expr(e, Place::Other)));
    let list = if is_numbers(items) { filled(docs) } else { comma_list(docs) };
    group_if(seq(["[".into(), soft_block(list), "]".into()]), table)
}

/// Numbers, which stand as many on a line as fit.
pub fn is_numbers(items: &[Expr<'_>]) -> bool {
    !items.is_empty()
        && items.iter().all(|e| match e {
            Expr::Atom(Atom::Number, _) => true,
            Expr::Unary { op: "-", arg } => matches!(**arg, Expr::Atom(Atom::Number, _)),
            _ => false,
        })
}

fn object(open: bool, props: &[Prop<'_>]) -> Doc {
    if props.is_empty() {
        return "{}".into();
    }
    let docs = props.iter().map(|p| match p {
        Prop::Short(name) => Doc::from(*name),
        Prop::Pair { name, value } => assign::pair(name, value),
        Prop::Spread(e) => seq(["...".into(), expr(e, Place::Spread)]),
    });
    seq(["{".into(), group_if(spaced_block(comma_list(docs)), open), "}".into()])
}
