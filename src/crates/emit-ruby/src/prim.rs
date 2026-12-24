//! The LIR's primitives. Where a Ruby method means exactly the primitive it is called; the rest are in the
//! runtime (`lib/spec/prims.rb`), each once.

use crate::code::{self, ADD, ATOM, CMP, EQ, MUL, UNARY};
use crate::gen_::{Fx, R};
use spec_lang_diag::Diag;
use spec_lang_emit::Text;
use spec_lang_lir::node::{Expr, ExprKind};
use spec_lang_lir::{LTy, Prim};

fn binary(op: &str, prec: u8, a: &Text, b: &Text) -> Text {
    Text::new(format!("{} {op} {}", a.at(prec), b.at(prec + 1)), prec)
}

fn compare(op: &str, a: &Text, b: &Text) -> Text {
    Text::new(format!("{} {op} {}", a.at(CMP + 1), b.at(CMP + 1)), CMP)
}

fn method(recv: &Text, name: &str) -> Text {
    Text::atom(format!("{}.{name}", recv.at(ATOM)))
}

fn send(recv: &Text, name: &str, args: &[&Text]) -> Text {
    code::call(&format!("{}.{name}", recv.at(ATOM)), &args.iter().map(|a| a.s.clone()).collect::<Vec<_>>())
}

fn helper(name: &str, args: &[Text]) -> Text {
    code::call(name, &args.iter().map(|a| a.s.clone()).collect::<Vec<_>>())
}

/// Whether the last argument of the primitive is a function.
fn takes_function(op: Prim) -> bool {
    use Prim::*;
    matches!(
        op,
        ListFilter
            | ListMap
            | ListFlatMap
            | ListFold
            | ListAll
            | ListAny
            | ListFind
            | ListPosition
            | ListSumBy
            | ListMinBy
            | ListMaxBy
            | ListGroupBy
            | ListSortBy
    )
}

/// Whether what the primitive gives of words may be no word: an `Int` that nothing cuts to one.
pub(crate) fn may_leave(op: Prim) -> bool {
    let cut = matches!(op, Prim::IntWrap | Prim::IntWrapMul | Prim::IntWrapPow);
    !cut && op.signature().ends_with("-> Int")
}

/// `+`, `-` and `*` as Ruby has them, of numbers without an end.
fn arithmetic(op: Prim, a: &[Text]) -> Option<Text> {
    Some(match (op, a) {
        (Prim::IntAdd, [x, y]) => binary("+", ADD, x, y),
        (Prim::IntSub, [x, y]) => binary("-", ADD, x, y),
        (Prim::IntMul, [x, y]) => binary("*", MUL, x, y),
        (Prim::IntNeg, [x]) => negative(x),
        _ => return None,
    })
}

impl Fx<'_> {
    /// A primitive whose result the optimiser knows to be an `Int`: nothing asks whether it is.
    pub(crate) fn fitting(&mut self, op: Prim, args: &[Expr]) -> R<Text> {
        if !matches!(op, Prim::IntAdd | Prim::IntSub | Prim::IntMul | Prim::IntNeg) {
            return self.prim(op, args);
        }
        let codes = args.iter().map(|a| self.expr(a)).collect::<R<Vec<_>>>()?;
        arithmetic(op, &codes).ok_or_else(|| wrong(op))
    }

    pub(crate) fn prim(&mut self, op: Prim, args: &[Expr]) -> R<Text> {
        if !takes_function(op) {
            let codes = args.iter().map(|a| self.expr(a)).collect::<R<Vec<_>>>()?;
            return self.prim_of(op, codes, args.first().is_some_and(|a| is_float(&a.ty)));
        }
        use Prim::*;
        let recv = match args.first() {
            Some(a) => self.expr(a)?,
            None => return Err(wrong(op)),
        };
        let at = recv.at(ATOM);
        // `sort_by(xs, key, desc)`: the function is the middle argument.
        let (f, head) = match (op, args) {
            (ListFilter, [_, f]) => (f, format!("{at}.select")),
            (ListMap, [_, f]) => (f, format!("{at}.map")),
            (ListFlatMap, [_, f]) => (f, format!("{at}.flat_map")),
            (ListAll, [_, f]) => (f, format!("{at}.all?")),
            (ListAny, [_, f]) => (f, format!("{at}.any?")),
            (ListSumBy, [_, f]) => (f, format!("Spec::Lists.sum_by({})", recv.s)),
            (ListFold, [_, start, f]) => (f, format!("{at}.reduce({})", self.expr(start)?.s)),
            (ListFind, [_, f]) => (f, format!("Spec::Lists.find({})", recv.s)),
            (ListPosition, [_, f]) => (f, format!("Spec::Lists.position({})", recv.s)),
            (ListMinBy, [_, f]) => (f, format!("Spec::Lists.min_by({})", recv.s)),
            (ListMaxBy, [_, f]) => (f, format!("Spec::Lists.max_by({})", recv.s)),
            (ListGroupBy, [_, f]) => (f, format!("Spec::Lists.group_by({})", recv.s)),
            (ListSortBy, [_, f, desc]) => (f, format!("Spec::Lists.sort_by({}{})", recv.s, self.desc(desc)?)),
            _ => return Err(wrong(op)),
        };
        self.with_block(&head, f)
    }

    /// `, desc: true`, or nothing for the ascending default.
    fn desc(&mut self, desc: &Expr) -> R<String> {
        Ok(match desc.kind {
            ExprKind::Bool(false) => String::new(),
            ExprKind::Bool(true) => ", desc: true".into(),
            _ => format!(", desc: {}", self.expr(desc)?.s),
        })
    }

    /// A primitive over arguments already printed, in the primitive's order. `float`: the first is a Float, whose NaN
    /// Ruby does not find equal to itself.
    pub(crate) fn prim_of(&mut self, op: Prim, a: Vec<Text>, float: bool) -> R<Text> {
        use Prim::*;
        if let Some(exact) = arithmetic(op, &a) {
            let is_literal = op == IntNeg && a.first().is_some_and(|x| literal(x).is_some());
            return Ok(if is_literal { exact } else { int(&exact) });
        }
        Ok(match (op, a.as_slice()) {
            (Eq, [x, y]) if float => helper("Spec::Floats.eq?", &[x.clone(), y.clone()]),
            (Ne, [x, y]) if float => Text::new(format!("!Spec::Floats.eq?({}, {})", x.s, y.s), UNARY),
            (Eq, [x, y]) => Text::new(format!("{} == {}", x.at(EQ + 1), y.at(EQ + 1)), EQ),
            (Ne, [x, y]) => Text::new(format!("{} != {}", x.at(EQ + 1), y.at(EQ + 1)), EQ),
            (Not, [x]) => Text::new(format!("!{}", x.at(ATOM)), UNARY),
            // The least Int by -1 leaves the range; any other divisor but 0 stays in it.
            (IntMod, [x, y]) if literal(y).is_some_and(|n| n != 0 && n != -1) => binary("%", MUL, x, y),
            (IntMod, _) => helper("Spec::Ints.mod", &a),
            (IntPow, _) => helper("Spec::Ints.pow", &a),
            (IntDiv, _) => helper("Spec::Ints.div", &a),
            (IntBand, _) => helper("Spec::Ints.band", &a),
            (IntBor, _) => helper("Spec::Ints.bor", &a),
            (IntBxor, _) => helper("Spec::Ints.bxor", &a),
            (IntShl, _) => helper("Spec::Ints.shl", &a),
            (IntShr, _) => helper("Spec::Ints.shr", &a),
            (IntLt | TextLt, [x, y]) => compare("<", x, y),
            (IntLe | TextLe, [x, y]) => compare("<=", x, y),
            (IntGt | TextGt, [x, y]) => compare(">", x, y),
            (IntGe | TextGe, [x, y]) => compare(">=", x, y),
            (IntAbs, _) => helper("Spec::Ints.abs", &a),
            (IntMin, [x, y]) => Text::atom(format!("[{}, {}].min", x.s, y.s)),
            (IntMax, [x, y]) => Text::atom(format!("[{}, {}].max", x.s, y.s)),
            (IntClamp, [x, lo, hi]) => send(x, "clamp", &[lo, hi]),
            (TextSize | ListSize | SetSize | MapSize, [x]) => method(x, "size"),
            (TextBytes, [x]) => method(x, "b"),
            (TextTrim, _) => helper("Spec::Texts.trim", &a),
            (TextLower, _) => helper("Spec::Texts.lower", &a),
            (TextStartsWith, [x, y]) => send(x, "start_with?", &[y]),
            (TextContains | ListContains | SetContains, [x, y]) => send(x, "include?", &[y]),
            (TextSplit, _) => helper("Spec::Texts.split", &a),
            (TextReplace, _) => helper("Spec::Texts.replace", &a),
            (TextTake, _) => helper("Spec::Texts.take", &a),
            (TextDrop, _) => helper("Spec::Texts.drop", &a),
            (ListFirst, _) => helper("Spec::Lists.first", &a),
            (ListLast, _) => helper("Spec::Lists.last", &a),
            (ListGet, _) => helper("Spec::Lists.get", &a),
            (ListIndex, _) => helper("Spec::Lists.at", &a),
            (ListSum, _) => helper("Spec::Lists.sum", &a),
            (ListMin, _) => helper("Spec::Lists.min", &a),
            (ListMax, _) => helper("Spec::Lists.max", &a),
            (ListDistinct, [x]) => method(x, "uniq"),
            (ListSort, [x, desc]) if desc.s == "false" => helper("Spec::Lists.sort", std::slice::from_ref(x)),
            (ListSort, [x, desc]) => Text::atom(format!("Spec::Lists.sort({}, desc: {})", x.s, desc.s)),
            (ListReversed, [x]) => method(x, "reverse"),
            (ListTake, [x, n]) if small(n) => send(x, "take", &[n]),
            (ListTake, _) => helper("Spec::Lists.take", &a),
            (ListDrop, [x, n]) if small(n) => send(x, "drop", &[n]),
            (ListDrop, _) => helper("Spec::Lists.drop", &a),
            (ListZip, _) => helper("Spec::Lists.zip", &a),
            (ListJoin, [x, sep]) if sep.s == "\"\"" => method(x, "join"),
            (ListJoin, [x, sep]) => send(x, "join", &[sep]),
            (ListConcat, [x, y]) => binary("+", ADD, x, y),
            (ListPush, [x, y]) => Text::new(format!("{} + [{}]", x.at(ADD), y.s), ADD),
            (ListInsert, _) => helper("Spec::Lists.insert", &a),
            (ListRemove, _) => helper("Spec::Lists.remove", &a),
            (SetList, [x]) => method(x, "to_a"),
            (SetOfList, _) => helper("Spec::Sets.of", &a),
            (SetUnion, _) => helper("Spec::Sets.union", &a),
            (SetDifference, [x, y]) => binary("-", ADD, x, y),
            (SetInsert, _) => helper("Spec::Sets.add", &a),
            (SetRemove, [x, y]) => Text::new(format!("{} - [{}]", x.at(ADD), y.s), ADD),
            (MapKeys, [x]) => method(x, "keys"),
            (MapValues, [x]) => method(x, "values"),
            (MapGet, _) => helper("Spec::Maps.get", &a),
            (MapIndex, _) => helper("Spec::Maps.at", &a),
            (MapHas, [x, y]) => send(x, "key?", &[y]),
            (MapRemove, [x, y]) => send(x, "except", &[y]),
            (RangeSize, _) => helper("Spec::Ranges.size", &a),
            (RangeList, _) => helper("Spec::Ranges.list", &a),
            (RangeHas, [x, y]) => send(x, "cover?", &[y]),
            (TraceSteps, [x]) => method(x, "steps"),
            (TraceStates, [x]) => method(x, "states"),
            (StepEvent, [x]) => method(x, "event"),
            (StepReply, [x]) => method(x, "reply"),
            (StepBefore, [x]) => method(x, "before"),
            (StepAfter, [x]) => method(x, "after"),
            (StepAt, [x]) => method(x, "at"),
            (WorldAt, [x]) => method(x, "spec_at"),
            (IntDivRound, _) => helper("Spec::Rounding.div", &a),
            (IntWrap, _) => helper("Spec::Words.wrap", &a),
            (IntWrapMul, _) => helper("Spec::Words.wrap_mul", &a),
            (IntWrapPow, _) => helper("Spec::Words.wrap_pow", &a),
            (IntWrapShl, _) => helper("Spec::Words.wrap_shl", &a),
            (IntWrapShr, _) => helper("Spec::Words.wrap_shr", &a),
            (IntSplit, _) => helper("Spec::Decimals.split", &a),
            (IntTrailingZeros, _) => helper("Spec::Words.trailing_zeros", &a),
            (IntLeadingZeros, _) => helper("Spec::Words.leading_zeros", &a),
            (IntCountOnes, _) => helper("Spec::Words.count_ones", &a),
            (ExactOf, _) => helper("Spec::Exacts.of", &a),
            (ExactAdd, [x, y]) => exact(&binary("+", ADD, x, y)),
            (ExactSub, [x, y]) => exact(&binary("-", ADD, x, y)),
            (ExactMul, [x, y]) => exact(&binary("*", MUL, x, y)),
            (ExactDiv, _) => helper("Spec::Exacts.div", &a),
            (ExactPow, _) => helper("Spec::Exacts.pow", &a),
            (ExactNeg, [x]) => exact(&negative(x)),
            (ExactAbs, [x]) => exact(&method(x, "abs")),
            (ExactMin, [x, y]) => Text::atom(format!("[{}, {}].min", x.s, y.s)),
            (ExactMax, [x, y]) => Text::atom(format!("[{}, {}].max", x.s, y.s)),
            (ExactLt | BytesLt, [x, y]) => compare("<", x, y),
            (ExactLe | BytesLe, [x, y]) => compare("<=", x, y),
            (ExactGt | BytesGt, [x, y]) => compare(">", x, y),
            (ExactGe | BytesGe, [x, y]) => compare(">=", x, y),
            (ExactClamp, _) => helper("Spec::Exacts.clamp", &a),
            (ExactRound, _) => helper("Spec::Exacts.round", &a),
            (ExactSum, _) => helper("Spec::Exacts.sum", &a),
            (FloatRatio, _) => helper("Spec::Floats.ratio", &a),
            (FloatAdd, [x, y]) => number(&binary("+", ADD, x, y)),
            (FloatSub, [x, y]) => number(&binary("-", ADD, x, y)),
            (FloatMul, [x, y]) => number(&binary("*", MUL, x, y)),
            (FloatDiv, [x, y]) => number(&binary("/", MUL, x, y)),
            (FloatPow, _) => helper("Spec::Floats.pow", &a),
            (FloatNeg, [x]) => number(&negative(x)),
            (FloatAbs, [x]) => number(&method(x, "abs")),
            (FloatSqrt, _) => helper("Spec::Floats.sqrt", &a),
            (FloatMin, _) => helper("Spec::Floats.min", &a),
            (FloatMax, _) => helper("Spec::Floats.max", &a),
            (FloatLt, _) => compare("<", &helper("Spec.compare_floats", &a), &Text::atom("0")),
            (FloatLe, _) => compare("<=", &helper("Spec.compare_floats", &a), &Text::atom("0")),
            (FloatGt, _) => compare(">", &helper("Spec.compare_floats", &a), &Text::atom("0")),
            (FloatGe, _) => compare(">=", &helper("Spec.compare_floats", &a), &Text::atom("0")),
            (FloatClamp, _) => helper("Spec::Floats.clamp", &a),
            (FloatExact, _) => helper("Spec::Exacts.of_float", &a),
            (FloatRound, _) => helper("Spec::Floats.round", &a),
            (FloatSum, _) => helper("Spec::Floats.sum", &a),
            (TextMatches, [x, y]) => helper("Spec::Patterns.match?", &[x.clone(), y.clone()]),
            (DateYear, _) => helper("Spec::Dates.year", &a),
            (DateMonth, _) => helper("Spec::Dates.month", &a),
            (DateDay, _) => helper("Spec::Dates.day", &a),
            (DateWeekday, _) => helper("Spec::Dates.weekday", &a),
            (UrlScheme, _) => helper("Spec::Urls.scheme", &a),
            (UrlHost, _) => helper("Spec::Urls.host", &a),
            (UrlPort, _) => helper("Spec::Urls.port", &a),
            (UrlPath, _) => helper("Spec::Urls.path", &a),
            (UrlQuery, _) => helper("Spec::Urls.query", &a),
            (UrlFragment, _) => helper("Spec::Urls.fragment", &a),
            (BytesSize, [x]) => method(x, "bytesize"),
            (BytesIndex, _) => helper("Spec::Bytes.at", &a),
            (BytesTake, _) => helper("Spec::Bytes.take", &a),
            (BytesDrop, _) => helper("Spec::Bytes.drop", &a),
            (BytesConcat, [x, y]) => binary("+", ADD, x, y),
            (BytesText, _) => helper("Spec::Bytes.text", &a),
            (BytesList, [x]) => method(x, "bytes"),
            (BytesOfList, _) => helper("Spec::Bytes.of_list", &a),
            (BytesOfInt, _) => helper("Spec::Bytes.of_int", &a),
            (BytesInt, _) => helper("Spec::Bytes.int", &a),
            (ArrayIndex, _) => helper("Spec::Arrays.at", &a),
            (ArrayFill, _) => helper("Spec::Arrays.fill", &a),
            // Both are Ruby's Array, and nobody changes one.
            (ArrayList, [x]) => (*x).clone(),
            (AtomicNew | AtomicValue, [x]) | (AtomicLoad, [x, _]) | (AtomicStore, [_, x, _]) => (*x).clone(),
            (AtomicAdd, [was, n, bits, signed, _]) => {
                helper("Spec::Words.wrap", &[binary("+", ADD, was, n), (*bits).clone(), (*signed).clone()])
            }
            (AtomicReplaceIf, [was, old, new, _]) => {
                helper("Spec::Words.replace_if", &[(*was).clone(), (*old).clone(), (*new).clone()])
            }
            (RangeHasOf, _) => helper("Spec::Intervals.has?", &a),
            _ => return Err(wrong(op)),
        })
    }
}

/// A result of exact arithmetic: it stops there when a part of it leaves 128 bits.
fn exact(result: &Text) -> Text {
    code::call("Spec.exact", std::slice::from_ref(&result.s))
}

/// A result of Float arithmetic, with the language's one NaN and one zero.
fn number(result: &Text) -> Text {
    code::call("Spec.float", std::slice::from_ref(&result.s))
}

/// A result the program computes: it stops there when it leaves 128 bits, before anything that comes after it.
fn int(result: &Text) -> Text {
    code::call("Spec.int", std::slice::from_ref(&result.s))
}

/// Whether Ruby stores a Float for it.
pub(crate) fn is_float(t: &LTy) -> bool {
    *t.bare() == LTy::Float
}

fn negative(x: &Text) -> Text {
    Text::new(format!("-{}", x.at(ATOM)), UNARY)
}

/// A literal that Ruby takes as a count.
fn small(c: &Text) -> bool {
    literal(c).is_some_and(|n| (0..=i128::from(i32::MAX)).contains(&n))
}

/// The number a literal is.
fn literal(c: &Text) -> Option<i128> {
    c.s.replace('_', "").parse().ok()
}

fn wrong(op: Prim) -> Diag {
    Diag::new(
        spec_lang_diag::Severity::Error,
        "E-UNSUPPORTED",
        format!("unsupported: the primitive `{}` with these arguments (the Ruby printer)", op.name()),
    )
}
