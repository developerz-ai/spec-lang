//! The LIR's primitives. Where a Ruby method means exactly the primitive it is called; the rest are in the
//! runtime (`lib/spec/prims.rb`), each once.

use crate::code::{self, ADD, ATOM, CMP, EQ, MUL, UNARY};
use crate::gen_::{Fx, R};
use spec_lang_diag::Diag;
use spec_lang_emit::Text;
use spec_lang_lir::Prim;
use spec_lang_lir::node::{Expr, ExprKind};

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

impl Fx<'_> {
    pub(crate) fn prim(&mut self, op: Prim, args: &[Expr]) -> R<Text> {
        if !takes_function(op) {
            let codes = args.iter().map(|a| self.expr(a)).collect::<R<Vec<_>>>()?;
            return self.prim_of(op, codes);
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

    /// A primitive over arguments already printed, in the primitive's order.
    pub(crate) fn prim_of(&mut self, op: Prim, a: Vec<Text>) -> R<Text> {
        use Prim::*;
        Ok(match (op, a.as_slice()) {
            (Eq, [x, y]) => Text::new(format!("{} == {}", x.at(EQ + 1), y.at(EQ + 1)), EQ),
            (Ne, [x, y]) => Text::new(format!("{} != {}", x.at(EQ + 1), y.at(EQ + 1)), EQ),
            (Not, [x]) => Text::new(format!("!{}", x.at(ATOM)), UNARY),
            (IntAdd, [x, y]) => int(&binary("+", ADD, x, y)),
            (IntSub, [x, y]) => int(&binary("-", ADD, x, y)),
            (IntMul, [x, y]) => int(&binary("*", MUL, x, y)),
            (IntNeg, [x]) if literal(x).is_some() => negative(x),
            (IntNeg, [x]) => int(&negative(x)),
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
            (TextBytes, [x]) => method(x, "bytes"),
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
            (RangeList, _) => helper("Spec::Ranges.list", &a),
            (RangeHas, [x, y]) => send(x, "cover?", &[y]),
            (TraceSteps, [x]) => method(x, "steps"),
            (TraceStates, [x]) => method(x, "states"),
            (StepEvent, [x]) => method(x, "event"),
            (StepReply, [x]) => method(x, "reply"),
            (StepBefore, [x]) => method(x, "before"),
            (StepAfter, [x]) => method(x, "after"),
            _ => return Err(wrong(op)),
        })
    }
}

/// A result the program computes: it stops there when it leaves 128 bits, before anything that comes after it.
fn int(result: &Text) -> Text {
    code::call("Spec.int", std::slice::from_ref(&result.s))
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
