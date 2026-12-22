//! Primitives: each an operator, a method of the native type, or a function of the runtime.

use super::{Code, prec};
use spec_lang_emit::Text;
use spec_lang_lir::node::{Expr, ExprKind};
use spec_lang_lir::pending::UNPRINTED;
use spec_lang_lir::{LTy, Prim};

/// How a primitive on `a`, `b` ... reads.
enum Form<'t> {
    /// `a op b`, a comparison.
    Compared(&'static str),
    /// `rt.f(a, b)`.
    Runtime(&'static str),
    /// `rt.f(a, b, T)`, `T` the type whose value order the function uses.
    Ordered(&'static str, &'t LTy),
    /// `rt.f(a, T)` or `rt.f(a, T, true)`: whether the order is the other way round is the last argument.
    Sorted(&'static str, &'t LTy),
    /// `a.f(b)`.
    Method(&'static str),
    /// `a.f`.
    Property(&'static str),
}

impl Code<'_, '_, '_> {
    /// A primitive on printed arguments; `written` are the expressions they come from, whose types an order needs.
    pub(super) fn prim(&mut self, op: Prim, a: &[Text], written: &[&Expr]) -> Text {
        use Form::{Compared, Method, Ordered, Property, Runtime, Sorted};
        let ty = |i: usize| written.get(i).map_or(&LTy::Unit, |e| &e.ty);
        let item = item_type(ty(0));
        let key = result_type(ty(1));
        let arg = |i: usize| a.get(i).cloned().unwrap_or_else(|| Text::atom("undefined"));
        let form = match op {
            Prim::Eq | Prim::Ne => {
                let sides = [written.first().copied(), written.get(1).copied()];
                return self.equal(op, [arg(0), arg(1)], sides, ty(0));
            }
            Prim::Not => return Text::new(format!("!{}", arg(0).at(prec::UNARY)), prec::UNARY),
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
            Prim::IntLt => Compared("<"),
            Prim::IntLe => Compared("<="),
            Prim::IntGt => Compared(">"),
            Prim::IntGe => Compared(">="),
            Prim::IntAbs => Runtime("abs"),
            Prim::IntMin => Runtime("minInt"),
            Prim::IntMax => Runtime("maxInt"),
            Prim::IntClamp => Runtime("clamp"),
            Prim::TextLt => Runtime("textLt"),
            Prim::TextLe => Runtime("textLe"),
            Prim::TextGt => Runtime("textGt"),
            Prim::TextGe => Runtime("textGe"),
            Prim::TextSize => Runtime("textSize"),
            Prim::TextBytes => Runtime("bytes"),
            Prim::TextTrim => Runtime("trim"),
            Prim::TextLower => Method("toLowerCase"),
            Prim::TextStartsWith => Method("startsWith"),
            Prim::TextContains => Method("includes"),
            Prim::TextSplit => Runtime("split"),
            Prim::TextReplace => Runtime("replace"),
            Prim::TextTake => Runtime("takeText"),
            Prim::TextDrop => Runtime("dropText"),
            Prim::ListSize => {
                return Text::new(format!("BigInt({}.length)", arg(0).at(prec::CALL)), prec::CALL);
            }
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
            Prim::ListMin => Ordered("min", item),
            Prim::ListMax => Ordered("max", item),
            Prim::ListMinBy => Ordered("minBy", key),
            Prim::ListMaxBy => Ordered("maxBy", key),
            Prim::ListContains if is_native(item) => Method("includes"),
            Prim::ListContains => Runtime("contains"),
            Prim::ListDistinct => Ordered("distinct", item),
            Prim::ListSort => Sorted("sort", item),
            Prim::ListSortBy => Sorted("sortBy", key),
            Prim::ListReversed => Method("toReversed"),
            Prim::ListTake => Runtime("take"),
            Prim::ListDrop => Runtime("drop"),
            Prim::ListZip => Runtime("zip"),
            Prim::ListGroupBy => Ordered("groupBy", key),
            Prim::ListJoin => Method("join"),
            Prim::ListConcat => {
                return Text::atom(format!("[...{}, ...{}]", arg(0).at(prec::AS), arg(1).at(prec::AS)));
            }
            Prim::ListPush => return Text::atom(format!("[...{}, {}]", arg(0).at(prec::AS), arg(1).s)),
            Prim::ListInsert => Runtime("insert"),
            Prim::ListRemove => Runtime("removeAt"),
            Prim::SetList | Prim::RangeList => Method("list"),
            Prim::SetOfList => {
                let of = self.out.type_value(item);
                return self.runtime("OrdSet.of", &[of, arg(0).s]);
            }
            Prim::SetSize | Prim::MapSize => Property("size"),
            Prim::SetContains | Prim::MapHas | Prim::RangeHas => Method("has"),
            Prim::SetUnion => Method("union"),
            Prim::SetDifference => Method("difference"),
            Prim::SetInsert => Method("insert"),
            Prim::SetRemove | Prim::MapRemove => Method("remove"),
            Prim::MapKeys => Method("keys"),
            Prim::MapValues => Method("values"),
            Prim::MapGet => Method("get"),
            Prim::MapIndex => Method("at"),
            Prim::TraceSteps => Property("steps"),
            Prim::TraceStates => Property("states"),
            Prim::StepEvent => Property("event"),
            Prim::StepReply => Property("reply"),
            Prim::StepBefore => Property("before"),
            Prim::StepAfter => Property("after"),
            // `pending` refuses a program with any other.
            _ => return Text::atom(UNPRINTED),
        };
        let mut args: Vec<String> = a.iter().map(|x| x.s.clone()).collect();
        match form {
            // The linter refuses a comparison whose answer it knows; the program may write one.
            Compared(sign) if is_decided(&arg(0), &arg(1)) => {
                let order = self.out.rt("int.compare");
                Text::new(format!("{order}({}) {sign} 0", args.join(", ")), prec::REL)
            }
            Compared(sign) => {
                Text::new(format!("{} {sign} {}", arg(0).at(prec::REL), arg(1).at(prec::REL + 1)), prec::REL)
            }
            Runtime(f) => self.runtime(f, &args),
            Ordered(f, of) => {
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
        }
    }
}

/// Whether two operands are the same text or both literals: whoever reads the comparison knows its answer.
pub(super) fn is_decided(a: &Text, b: &Text) -> bool {
    let is_literal = |x: &Text| {
        let digits = x.s.trim_start_matches('-');
        x.s.starts_with(['"', '\'']) || digits.starts_with(|c: char| c.is_ascii_digit()) && digits.ends_with('n')
    };
    a.s == b.s || is_literal(a) && is_literal(b)
}

/// Whether `===` is the language's equality on the type.
pub(super) fn is_native(t: &LTy) -> bool {
    matches!(t, LTy::Int | LTy::Text | LTy::Bool | LTy::Unit)
}

fn item_type(t: &LTy) -> &LTy {
    match t {
        LTy::List(x) | LTy::Set(x) => x,
        _ => &LTy::Unit,
    }
}

fn result_type(t: &LTy) -> &LTy {
    match t {
        LTy::Func(_, r) => r,
        _ => &LTy::Unit,
    }
}
