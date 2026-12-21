//! What has a value on its right, `const a = b`, `a = b`, `a: b`, `type A = B`, and where it breaks.

use super::WIDTH;
use super::chain;
use super::doc::*;
use super::expr::{Place, expr, is_inline};
use super::tree::*;
use super::ty::{annotation, is_complex_args};

/// Where the right side goes when the two do not fit on a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Layout {
    /// On the next line, whole when it fits there.
    AfterOperator,
    /// After the operator whatever happens.
    Never,
    /// After the operator; the left side breaks.
    LeftSide,
    /// On the next line when its start does not fit on this one.
    Fluid,
}

/// `name: T = value`
pub fn declare(name: Doc, t: Option<&Type<'_>>, value: &Expr<'_>) -> Doc {
    let left = seq([name, annotation(t)]);
    let arrow = matches!(value, Expr::Arrow { .. });
    let breaks_left = t.is_some_and(|t| is_long(t) || (arrow && is_generic(t)));
    let layout = if breaks_left { Layout::LeftSide } else { layout(value, false, left.has_line()) };
    sides(left, " =", value, Place::Value, layout)
}

pub fn assign(left: &Expr<'_>, right: &Expr<'_>) -> Doc {
    let name = matches!(left, Expr::Atom(..));
    let left = expr(left, Place::Target);
    let layout = layout(right, false, left.has_line());
    sides(left, " =", right, Place::Assigned { name }, layout)
}

/// `name: value`
pub fn pair(name: &str, value: &Expr<'_>) -> Doc {
    // The name of a property is short when a line break after it wins nothing.
    let short = width(name) < 5;
    sides(Doc::from(name), ":", value, Place::Pair, layout(value, short, false))
}

/// A type alias, whose right side is a type.
pub fn fluid_right(left: Doc, right: Doc) -> Doc {
    group(seq([group(left), " =".into(), fluid(right)]))
}

fn sides(left: Doc, operator: &str, value: &Expr<'_>, place: Place<'_>, layout: Layout) -> Doc {
    let right = expr(value, place);
    let left = if layout == Layout::LeftSide { left } else { group(left) };
    let right = match layout {
        Layout::AfterOperator => group(indented_line(right)),
        Layout::Never => seq([space(), right]),
        Layout::LeftSide => seq([space(), group(right)]),
        Layout::Fluid => fluid(right),
    };
    group(seq([left, operator.into(), right]))
}

fn is_generic(t: &Type<'_>) -> bool {
    matches!(t, Type::Generic { .. })
}

/// A generic of two arguments or more, one of them a generic.
fn is_long(t: &Type<'_>) -> bool {
    matches!(t, Type::Generic { args, .. } if args.len() > 1 && args.iter().any(is_generic))
}

fn layout(value: &Expr<'_>, short: bool, left_may_break: bool) -> Layout {
    if breaks_after_operator(value) {
        return Layout::AfterOperator;
    }
    if short {
        return Layout::Never;
    }
    match under_unary(value) {
        Expr::Atom(Atom::Text, _) => Layout::AfterOperator,
        e if is_poorly_breakable(e) => Layout::AfterOperator,
        Expr::Template(_) | Expr::Atom(Atom::Bool | Atom::Number, _) if !left_may_break => Layout::Never,
        _ => Layout::Fluid,
    }
}

fn under_unary<'a, 't>(mut e: &'a Expr<'t>) -> &'a Expr<'t> {
    while let Expr::Unary { arg, .. } = e {
        e = arg;
    }
    e
}

fn breaks_after_operator(value: &Expr<'_>) -> bool {
    match value {
        Expr::Binary { .. } => !is_inline(value),
        Expr::Cond { test, .. } => matches!(**test, Expr::Binary { .. }) && !is_inline(test),
        Expr::Unary { .. } => {
            let arg = under_unary(value);
            is_literal(arg) || is_poorly_breakable(arg)
        }
        _ => false,
    }
}

fn is_literal(e: &Expr<'_>) -> bool {
    use Atom::*;
    matches!(e, Expr::Atom(Null | Bool | Number | BigInt | Text, _))
}

/// Fields and calls that have no good place to break: a name, then fields and calls of one short argument at most.
fn is_poorly_breakable(e: &Expr<'_>) -> bool {
    let mut at = e;
    loop {
        at = match at {
            Expr::Call { callee, types, args } => {
                let short = match &args[..] {
                    [] => true,
                    [one] => is_short(one),
                    _ => false,
                };
                if !short || is_complex_args(types) || chain::is_long(at) {
                    return false;
                }
                callee
            }
            Expr::Field { object, .. } | Expr::Index { object, .. } => object,
            Expr::Atom(Atom::Name | Atom::This, _) => {
                return !matches!(e, Expr::Atom(..));
            }
            _ => return false,
        };
    }
}

/// An argument that takes at most a quarter of a line.
fn is_short(e: &Expr<'_>) -> bool {
    match e {
        Expr::Atom(Atom::Name | Atom::Text, text) => width(text) <= WIDTH / 4,
        Expr::Atom(..) => true,
        Expr::Unary { op: "-", arg } => matches!(**arg, Expr::Atom(Atom::Number, _)),
        Expr::Template(pieces) => match &pieces[..] {
            [Piece::Raw(text)] => text.len() <= WIDTH / 4,
            _ => false,
        },
        _ => false,
    }
}
