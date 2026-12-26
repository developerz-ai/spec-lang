//! Primitives: each an operator, a method of the native type, or a function of the runtime.

use super::{Code, prec};
use spec_lang_emit::Text;
use spec_lang_lir::node::{Expr, ExprKind};
use spec_lang_lir::pending::UNPRINTED;
use spec_lang_lir::{LTy, Prim};

/// How a primitive on `a`, `b` ... reads.
pub(super) enum Form<'t> {
    /// `a op b`, a comparison; and the runtime's type whose order it is.
    Compared(&'static str, &'static str),
    /// `rt.T.compare(a, b) op 0`, `T` a type of the runtime.
    Ordered(&'static str, &'static str),
    /// `rt.f(a, b)`.
    Runtime(&'static str),
    /// `f(a, b)`, `f` JavaScript's own.
    Call(&'static str),
    /// `rt.f(a, b, T)`, `T` the type whose value order the function uses.
    By(&'static str, &'t LTy),
    /// `rt.f(a, T)` or `rt.f(a, T, true)`: whether the order is the other way round is the last argument.
    Sorted(&'static str, &'t LTy),
    /// `a.f(b)`.
    Method(&'static str),
    /// `a.f`.
    Property(&'static str),
    /// Anything else.
    Whole(Text),
}

/// What stands in a list for the items of `list`: each of one that is written out, else all of it.
fn items(list: &Text, written: Option<&Expr>) -> String {
    let is_written = written.is_some_and(|e| {
        matches!(e.kind, ExprKind::List(_) | ExprKind::Prim { op: Prim::ListConcat | Prim::ListPush, .. })
    });
    match list.s.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        Some(each) if is_written => each.to_string(),
        _ => format!("...{}", list.at(prec::AS)),
    }
}

/// The sides of a comparison between a size and a literal, or between two sizes, as numbers of JavaScript:
/// `xs.length > 0`.
pub(super) fn sizes(sides: [&Text; 2], written: [Option<&Expr>; 2]) -> Option<[Text; 2]> {
    let size = |i: usize| {
        let ExprKind::Prim { op: Prim::ListSize | Prim::BytesSize, .. } = &written[i]?.kind else { return None };
        let length = sides[i].s.strip_prefix("BigInt(")?.strip_suffix(')')?;
        Some(Text::new(length, prec::CALL))
    };
    let literal = |i: usize| match &written[i]?.kind {
        ExprKind::Int(n) if (0..1 << 53).contains(n) => sides[i].s.strip_suffix('n').map(Text::atom),
        _ => None,
    };
    match [size(0), size(1)] {
        [Some(a), Some(b)] if a.s != b.s => Some([a, b]),
        [Some(a), None] => Some([a, literal(1)?]),
        [None, Some(b)] => Some([literal(0)?, b]),
        _ => None,
    }
}

impl Code<'_, '_, '_> {
    /// A primitive on printed arguments; `written` are the expressions they come from, whose types an order needs.
    pub(super) fn prim(&mut self, op: Prim, a: &[Text], written: &[&Expr]) -> Text {
        use Form::{By, Compared, Method, Property, Runtime, Sorted, Whole};
        let ty = |i: usize| written.get(i).map_or(&LTy::Unit, |e| &e.ty);
        let item = item_type(ty(0));
        let key = result_type(ty(1));
        let arg = |i: usize| a.get(i).cloned().unwrap_or_else(|| Text::atom("undefined"));
        let sides = [written.first().copied(), written.get(1).copied()];
        let numbers = sizes([&arg(0), &arg(1)], sides);
        // `includes` finds a NaN.
        let has_includes = is_native(item) || *item.bare() == LTy::Float;
        // What TypeScript has to know of an argument that it cannot see in its text.
        let typed: Option<Vec<Text>> = match (op, a, written) {
            (Prim::ListFold, [xs, start, f], [_, of, _]) => Some(vec![xs.clone(), self.start(of, start), f.clone()]),
            (Prim::ListContains, [xs, x], [of, _]) if has_includes && xs.s == "[]" => {
                Some(vec![self.widened(xs, &of.ty), x.clone()])
            }
            _ => None,
        };
        let a = match (op, &numbers, &typed) {
            (Prim::IntLt | Prim::IntLe | Prim::IntGt | Prim::IntGe, Some(numbers), _) => numbers.as_slice(),
            (_, _, Some(typed)) => typed,
            _ => a,
        };
        let form = match op {
            Prim::Eq | Prim::Ne => return self.equal(op, [arg(0), arg(1)], sides, ty(0)),
            Prim::IntNeg if written.first().is_some_and(|e| matches!(e.kind, ExprKind::Int(n) if n > 0)) => {
                return Text::new(format!("-{}", arg(0).s), prec::UNARY);
            }
            Prim::IntNeg => Runtime("neg"),
            Prim::IntAdd => Runtime("add"),
            Prim::IntSub => Runtime("sub"),
            Prim::IntMul => Runtime("mul"),
            Prim::IntMod => Runtime("mod"),
            Prim::IntPow => Runtime("pow"),
            Prim::IntDiv => Runtime("div"),
            Prim::IntBand => Runtime("band"),
            Prim::IntBor => Runtime("bor"),
            Prim::IntBxor => Runtime("bxor"),
            Prim::IntShl => Runtime("shl"),
            Prim::IntShr => Runtime("shr"),
            Prim::IntLt => Compared("<", "int"),
            Prim::IntLe => Compared("<=", "int"),
            Prim::IntGt => Compared(">", "int"),
            Prim::IntGe => Compared(">=", "int"),
            Prim::IntAbs => Runtime("abs"),
            Prim::IntMin => Runtime("minInt"),
            Prim::IntMax => Runtime("maxInt"),
            Prim::IntClamp => Runtime("clamp"),
            Prim::TextLt => Runtime("textLt"),
            Prim::TextLe => Runtime("textLe"),
            Prim::TextGt => Runtime("textGt"),
            Prim::TextGe => Runtime("textGe"),
            Prim::TextSize => Runtime("textSize"),
            Prim::TextBytes => Runtime("utf8"),
            Prim::TextMatches => Runtime("matches"),
            Prim::TextTrim => Runtime("trim"),
            Prim::TextLower => Method("toLowerCase"),
            Prim::TextStartsWith => Method("startsWith"),
            Prim::TextContains => Method("includes"),
            Prim::TextSplit => Runtime("split"),
            Prim::TextReplace => Runtime("replace"),
            Prim::TextTake => Runtime("takeText"),
            Prim::TextDrop => Runtime("dropText"),
            Prim::ListSize => Whole(Text::new(format!("BigInt({}.length)", arg(0).at(prec::CALL)), prec::CALL)),
            Prim::ListFirst => Runtime("first"),
            Prim::ListLast => Runtime("last"),
            Prim::ListGet => Runtime("get"),
            Prim::ListIndex => Runtime("at"),
            Prim::ListFilter => Method("filter"),
            Prim::ListMap => Method("map"),
            Prim::ListFlatMap => Method("flatMap"),
            Prim::ListFold => Runtime("fold"),
            Prim::ListAll => Method("every"),
            Prim::ListAny => Method("some"),
            Prim::ListFind => Runtime("find"),
            Prim::ListPosition => Runtime("position"),
            Prim::ListSum => Runtime("sum"),
            Prim::ListSumBy => Runtime("sumBy"),
            Prim::ListMin => By("min", item),
            Prim::ListMax => By("max", item),
            Prim::ListMinBy => By("minBy", key),
            Prim::ListMaxBy => By("maxBy", key),
            Prim::ListContains if has_includes => Method("includes"),
            Prim::ListContains => Runtime("contains"),
            Prim::ListDistinct => By("distinct", item),
            Prim::ListSort => Sorted("sort", item),
            Prim::ListSortBy => Sorted("sortBy", key),
            Prim::ListReversed => Method("toReversed"),
            Prim::ListTake => Runtime("take"),
            Prim::ListDrop => Runtime("drop"),
            Prim::ListZip => Runtime("zip"),
            Prim::ListGroupBy => By("groupBy", key),
            Prim::ListJoin => Method("join"),
            Prim::ListConcat => {
                let of = |i: usize| items(&arg(i), written.get(i).copied());
                let items: Vec<String> = [of(0), of(1)].into_iter().filter(|x| !x.is_empty()).collect();
                return Text::atom(format!("[{}]", items.join(", ")));
            }
            Prim::ListPush => {
                let before = items(&arg(0), written.first().copied());
                return Text::atom(format!("[{before}{}{}]", if before.is_empty() { "" } else { ", " }, arg(1).s));
            }
            Prim::ListInsert => Runtime("insert"),
            Prim::ListRemove => Runtime("removeAt"),
            Prim::SetList | Prim::RangeList => Method("list"),
            // Both are an array of TypeScript.
            Prim::ArrayList => Whole(arg(0)),
            Prim::SetOfList => {
                let of = self.out.type_value(item);
                return self.runtime("OrdSet.of", &[of, arg(0).s]);
            }
            Prim::SetSize | Prim::MapSize | Prim::RangeSize => Property("size"),
            Prim::SetContains | Prim::MapHas | Prim::RangeHas => Method("has"),
            Prim::SetUnion => Method("union"),
            Prim::SetDifference => Method("difference"),
            Prim::SetInsert => Method("insert"),
            Prim::SetRemove | Prim::MapRemove => Method("remove"),
            Prim::MapKeys => Method("keys"),
            Prim::MapValues => Method("values"),
            Prim::MapEntries => Method("entries"),
            Prim::MapGet => Method("get"),
            Prim::MapIndex => Method("at"),
            Prim::TraceSteps => Property("steps"),
            Prim::TraceStates => Property("states"),
            Prim::StepEvent => Property("event"),
            Prim::StepReply => Property("reply"),
            Prim::StepBefore => Property("before"),
            Prim::StepAfter => Property("after"),
            Prim::StepAt => Property("at"),
            Prim::WorldAt => Runtime("timeOf"),
            // `pending` refuses a program with any other.
            _ => match self.number_form(op, a, written) {
                Some(form) => form,
                None => return Text::atom(UNPRINTED),
            },
        };
        self.formed(form, a)
    }

    fn formed(&mut self, form: Form<'_>, a: &[Text]) -> Text {
        use Form::{By, Call, Compared, Method, Ordered, Property, Runtime, Sorted, Whole};
        let arg = |i: usize| a.get(i).cloned().unwrap_or_else(|| Text::atom("undefined"));
        let mut args: Vec<String> = a.iter().map(|x| x.s.clone()).collect();
        match form {
            // The linter refuses a comparison whose answer it knows; the program may write one.
            Compared(sign, of) if is_decided(&arg(0), &arg(1)) => self.formed(Ordered(of, sign), a),
            Ordered(of, sign) => {
                let order = self.runtime(&format!("{of}.compare"), &args);
                Text::new(format!("{} {sign} 0", order.s), prec::REL)
            }
            Compared(sign, _) => {
                Text::new(format!("{} {sign} {}", arg(0).at(prec::REL), arg(1).at(prec::REL + 1)), prec::REL)
            }
            Runtime(f) => self.runtime(f, &args),
            Call(f) => Text::new(format!("{f}({})", args.join(", ")), prec::CALL),
            By(f, of) => {
                args.push(self.out.type_value(of));
                self.runtime(f, &args)
            }
            Sorted(f, of) => {
                let descending = args.pop().filter(|d| d != "false");
                args.push(self.out.type_value(of));
                args.extend(descending);
                self.runtime(f, &args)
            }
            Method(f) => Text::new(
                format!("{}.{f}({})", arg(0).at(prec::CALL), args[1.min(args.len())..].join(", ")),
                prec::CALL,
            ),
            Property(p) => Text::new(format!("{}.{p}", arg(0).at(prec::CALL)), prec::CALL),
            Whole(text) => text,
        }
    }
}

/// Whether two operands are the same text or both literals: whoever reads the comparison knows its answer.
pub(super) fn is_decided(a: &Text, b: &Text) -> bool {
    let is_literal = |x: &Text| {
        let digits = x.s.trim_start_matches('-').trim_end_matches('n').replace('_', "");
        let named = x.s.starts_with("Number.") && !x.s.contains('(');
        named
            || matches!(x.s.as_str(), "true" | "false")
            || x.s.starts_with(['"', '\''])
            || digits.starts_with(|c: char| c.is_ascii_digit()) && digits.parse::<f64>().is_ok()
    };
    a.s == b.s || is_literal(a) && is_literal(b)
}

/// Whether `===` is the language's equality on the type.
pub(super) fn is_native(t: &LTy) -> bool {
    matches!(t.bare(), LTy::Int | LTy::Text | LTy::Bool | LTy::Unit)
}

fn item_type(t: &LTy) -> &LTy {
    match t {
        LTy::List(x) | LTy::Array(x, _) | LTy::Set(x) => x,
        _ => &LTy::Unit,
    }
}

fn result_type(t: &LTy) -> &LTy {
    match t {
        LTy::Func(_, r) => r,
        _ => &LTy::Unit,
    }
}
