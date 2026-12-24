//! The primitives, each as the C++ the runtime gives it.

use super::{Code, Gen, int_literal, value};
use spec_lang_ir::num::Word;
use spec_lang_lir::node::{Expr, ExprKind};
use spec_lang_lir::pending::UNPRINTED;
use spec_lang_lir::{LTy, Prim};

/// A primitive on operands of any type, giving a `ty`. One that means the same on a value under a name (`10min`) as on
/// the number inside is written on the value where C++ has it so; any other goes by what is inside.
pub fn on(g: &Gen<'_>, op: Prim, args: &[&Expr], a: &[Code], ty: &LTy) -> Code {
    let whole = |i: usize| match args.get(i).map(|x| &x.kind) {
        Some(ExprKind::Int(n)) => *n,
        _ => 0,
    };
    let yes = |i: usize| matches!(args.get(i).map(|x| &x.kind), Some(ExprKind::Bool(true)));
    let bare = |i: usize| match &args[i].kind {
        ExprKind::Int(n) => int_literal(*n),
        _ => value::inside(&a[i], &args[i].ty),
    };
    let call = |name: &str, args: &[String]| Code::atom(format!("rt::{name}({})", args.join(", ")));
    let order = |little: bool| format!("rt::Order::{}", if little { "little" } else { "big" });
    let first = || &args[0].ty;
    match op {
        Prim::IntWrap | Prim::IntWrapMul | Prim::IntWrapPow | Prim::IntWrapShl => return wrapped(op, args, a, ty),
        Prim::IntWrapShr => {
            return if let LTy::Word(_) = first() {
                let made = call("wrapping_shr", &[a[0].at(2), bare(1).at(2)]);
                if ty == first() { made } else { value::named(value::inside(&made, first()), ty) }
            } else {
                value::named(call("wrapping_shr", &[bare(0).at(2), bare(1).at(2), whole(2).to_string()]), ty)
            };
        }
        Prim::IntSplit | Prim::BytesList => {
            let parts = match op {
                Prim::IntSplit => call("split", &[bare(0).at(2), bare(1).at(2)]),
                _ => call("list", &[a[0].at(2)]),
            };
            return match ty {
                LTy::List(of) if **of != LTy::Int => {
                    let named = value::named(Code::atom("n"), of);
                    call("map", &[parts.s, format!("[](rt::Int n) {{ return {}; }}", named.at(2))])
                }
                _ => parts,
            };
        }
        Prim::IntTrailingZeros | Prim::IntLeadingZeros | Prim::IntCountOnes => {
            let name = op.name().trim_start_matches("int.");
            return value::named(call(name, &[bare(0).at(2), whole(1).to_string()]), ty);
        }
        Prim::ExactOf => {
            let made = Code::atom(format!("rt::Exact::of({}, {})", bare(0).at(2), whole(1)));
            return value::named(made, ty);
        }
        Prim::ExactRound => {
            let made = call("round", &[bare(0).at(2), whole(1).to_string(), a[2].at(2)]);
            return value::named(made, ty);
        }
        Prim::BytesOfInt => {
            return call("to_bytes", &[bare(0).at(2), whole(1).to_string(), order(yes(2))]);
        }
        Prim::BytesInt => {
            let little = match args[1].kind {
                ExprKind::Bool(little) => order(little),
                _ => format!("{} ? {} : {}", a[1].at(3), order(true), order(false)),
            };
            return value::named(call("to_int", &[a[0].at(2), little, a[2].at(2)]), ty);
        }
        Prim::BytesIndex => return value::named(call("at", &[a[0].at(2), bare(1).at(2)]), ty),
        Prim::TextBytes if *ty == LTy::Bytes => return call("to_bytes", &[bare(0).at(2)]),
        Prim::AtomicNew => return Code::atom(format!("{}{{{}}}", g.ty(ty), a[0].at(2))),
        Prim::AtomicLoad => {
            let order = args.get(1).map_or("", |order| memory_order(order));
            return Code::atom(format!("{}.load({order})", a[0].at(16)));
        }
        Prim::ArrayFill => {
            let LTy::Array(item, n) = ty else { return Code::atom(UNPRINTED) };
            return Code::atom(format!("rt::filled<{}, {n}>({})", g.ty(item), a[0].at(2)));
        }
        Prim::MapEntries => {
            let LTy::List(entry) = ty else { return Code::atom(UNPRINTED) };
            return Code::atom(format!("rt::entries<{}>({})", g.ty(entry), a[0].at(2)));
        }
        // Words add up to an Int.
        Prim::ListSum | Prim::ListSumBy if matches!(ty, LTy::Word(_)) => return value::named(apply(op, a), ty),
        _ => {}
    }
    let on_numbers = ["int.", "exact.", "float.", "text."].iter().any(|of| op.name().starts_with(of));
    if !on_numbers || !(value::is_named(ty) || args.iter().any(|x| value::is_named(&x.ty))) {
        return apply(op, a);
    }
    let alike = args.iter().all(|x| x.ty == *first());
    let written = match op {
        Prim::IntLt | Prim::IntLe | Prim::IntGt | Prim::IntGe => true,
        Prim::ExactLt | Prim::ExactLe | Prim::ExactGt | Prim::ExactGe => true,
        Prim::FloatLt | Prim::FloatLe | Prim::FloatGt | Prim::FloatGe => true,
        Prim::TextLt | Prim::TextLe | Prim::TextGt | Prim::TextGe => true,
        Prim::IntAdd | Prim::IntSub | Prim::IntNeg => *ty == *first() && value::adds(ty),
        Prim::ExactAdd | Prim::ExactSub | Prim::ExactNeg => *ty == *first(),
        Prim::FloatAdd | Prim::FloatSub | Prim::FloatNeg => *ty == *first(),
        _ => false,
    };
    if alike && written {
        return apply(op, a);
    }
    if alike && *ty == *first() {
        match op {
            Prim::IntBand | Prim::IntBor | Prim::IntBxor => {
                // A negative one stops, which the machine's own operator does not.
                if let LTy::Word(w) = ty
                    && !w.signed()
                {
                    return bits(op, a, *w);
                }
            }
            Prim::IntMin | Prim::ExactMin | Prim::FloatMin => return least("min", a),
            Prim::IntMax | Prim::ExactMax | Prim::FloatMax => return least("max", a),
            _ => {}
        }
    }
    let inside: Vec<Code> = (0..a.len()).map(bare).collect();
    value::named(apply(op, &inside), ty)
}

/// The bits of two unsigned words of one width: none leaves it, but C++ computes in no less than an `int`.
fn bits(op: Prim, a: &[Code], w: Word) -> Code {
    let (sign, p) = match op {
        Prim::IntBand => ('&', 7),
        Prim::IntBor => ('|', 5),
        _ => ('^', 6),
    };
    let made = format!("{} {sign} {}", a[0].at(15), a[1].at(15));
    if w.bits() < 32 { Code::atom(format!("static_cast<{}>({made})", value::word(w))) } else { Code::new(made, p) }
}

/// The lesser or the greater of two values of one type.
fn least(name: &str, a: &[Code]) -> Code {
    Code::atom(format!("std::{name}({}, {})", a[0].at(2), a[1].at(2)))
}

/// `int.wrap` and what computes under it. On two words of the width asked for nothing leaves the machine's own.
fn wrapped(op: Prim, args: &[&Expr], a: &[Code], ty: &LTy) -> Code {
    let literal = |i: usize| match args.get(i).map(|x| &x.kind) {
        Some(ExprKind::Int(n)) => Some(*n),
        Some(ExprKind::Bool(b)) => Some(i128::from(*b)),
        _ => None,
    };
    let at = args.len() - 2;
    let word = literal(at).zip(literal(at + 1)).and_then(|(bits, signed)| value::word_of(bits, signed != 0));
    let Some(word) = word else { return Code::atom(UNPRINTED) };
    let name = value::word(word);
    // An operand as this word: itself where it is one.
    let low = |x: &Expr, code: &Code| {
        if x.ty == LTy::Word(word) {
            code.at(2)
        } else {
            format!("rt::wrap<{name}>({})", value::inside(code, &x.ty).at(2))
        }
    };
    let made = match (op, &args[0].kind) {
        (Prim::IntWrapMul, _) => format!("rt::wrapping_mul({}, {})", low(args[0], &a[0]), low(args[1], &a[1])),
        (Prim::IntWrapShl, _) => {
            let count = value::inside(&a[1], &args[1].ty);
            format!("rt::wrapping_shl({}, {})", low(args[0], &a[0]), count.at(2))
        }
        (Prim::IntWrapPow, _) => {
            let exponent = value::inside(&a[1], &args[1].ty);
            format!("rt::wrapping_pow({}, {})", low(args[0], &a[0]), exponent.at(2))
        }
        _ => low(args[0], &a[0]),
    };
    let made = Code::atom(made);
    match ty {
        LTy::Word(w) if *w == word => made,
        _ => value::named(value::inside(&made, &LTy::Word(word)), ty),
    }
}

/// `a +% b` and `a -% b` on two words of the width they wrap to: what C++ calls it, and the two.
pub fn wrapping<'e>(args: &'e [Expr], ty: &LTy) -> Option<(&'static str, [&'e Expr; 2])> {
    let [of, bits, signed] = args else { return None };
    let (ExprKind::Int(bits), ExprKind::Bool(signed)) = (&bits.kind, &signed.kind) else { return None };
    let ExprKind::Prim { op, args: sides, .. } = &of.kind else { return None };
    let ([left, right], LTy::Int) = (sides.as_slice(), &of.ty) else { return None };
    let word = LTy::Word(value::word_of(*bits, *signed)?);
    let name = match op {
        Prim::IntAdd => "wrapping_add",
        Prim::IntSub => "wrapping_sub",
        _ => return None,
    };
    [&left.ty, &right.ty, ty].iter().all(|t| **t == word).then_some((name, [left, right]))
}

/// Who is handed a function.
#[derive(Clone, Copy, Debug)]
pub enum Helper {
    Op(Prim),
    /// `rt::comes`, which looks for a world.
    Comes,
}

/// The helpers of the runtime that call the function they are handed and forget it, each with the place of that function
/// among its arguments. A lambda there refers to the locals around it; one handed to anything else, a new helper too, is
/// kept until this list says otherwise: it has copies.
pub fn lent(to: Helper) -> Option<usize> {
    let Helper::Op(op) = to else { return Some(3) };
    match op {
        Prim::ListFold => Some(2),
        Prim::ListFilter
        | Prim::ListMap
        | Prim::ListFlatMap
        | Prim::ListAll
        | Prim::ListAny
        | Prim::ListFind
        | Prim::ListPosition
        | Prim::ListSumBy
        | Prim::ListMinBy
        | Prim::ListMaxBy
        | Prim::ListSortBy
        | Prim::ListGroupBy => Some(1),
        _ => None,
    }
}

/// A primitive applied to printed arguments, each of the very type its signature says.
pub fn apply(op: Prim, a: &[Code]) -> Code {
    // Comparisons do not chain in C++: both sides bind tighter.
    let bin = |sym: &str, p: u8| {
        let (left, right) = if p == 8 || p == 9 { (10, 10) } else { (p, p + 1) };
        Code::new(format!("{} {sym} {}", a[0].at(left), a[1].at(right)), p)
    };
    let call =
        |name: &str| Code::atom(format!("rt::{name}({})", a.iter().map(|x| x.at(2)).collect::<Vec<_>>().join(", ")));
    let member = |name: &str| Code::atom(format!("{}.{name}", a[0].at(16)));
    match op {
        Prim::Eq => bin("==", 8),
        Prim::Ne => bin("!=", 8),
        Prim::Not => Code::new(format!("!{}", a[0].at(15)), 15),
        Prim::IntAdd => bin("+", 12),
        Prim::IntSub => bin("-", 12),
        Prim::IntMul => bin("*", 13),
        Prim::IntNeg => Code::new(format!("-{}", a[0].at(16)), 15),
        Prim::IntMod => call("mod"),
        Prim::IntPow => call("pow"),
        Prim::IntDiv => call("div"),
        Prim::IntBand => call("band"),
        Prim::IntBor => call("bor"),
        Prim::IntBxor => call("bxor"),
        Prim::IntShl => call("shl"),
        Prim::IntShr => call("shr"),
        Prim::IntLt | Prim::TextLt => bin("<", 9),
        Prim::IntLe | Prim::TextLe => bin("<=", 9),
        Prim::IntGt | Prim::TextGt => bin(">", 9),
        Prim::IntGe | Prim::TextGe => bin(">=", 9),
        Prim::IntAbs => call("abs"),
        Prim::IntMin | Prim::ListMin => call("min"),
        Prim::IntMax | Prim::ListMax => call("max"),
        Prim::IntClamp | Prim::ExactClamp | Prim::FloatClamp => call("clamp"),
        Prim::TextSize | Prim::ListSize | Prim::SetSize | Prim::MapSize => call("size"),
        Prim::TextBytes => call("bytes"),
        Prim::TextTrim => call("trim"),
        Prim::TextLower => call("lower"),
        Prim::TextStartsWith => call("starts_with"),
        Prim::TextContains | Prim::ListContains | Prim::SetContains | Prim::MapHas | Prim::RangeHas => call("contains"),
        Prim::TextSplit => call("split"),
        Prim::TextReplace => call("replace"),
        Prim::TextTake | Prim::ListTake => call("take"),
        Prim::TextDrop | Prim::ListDrop => call("drop"),
        Prim::ListFirst => call("first"),
        Prim::ListLast => call("last"),
        Prim::ListGet | Prim::MapGet => call("get"),
        Prim::ListIndex | Prim::MapIndex => call("at"),
        Prim::ListFilter => call("filter"),
        Prim::ListMap => call("map"),
        Prim::ListFlatMap => call("flat_map"),
        Prim::ListFold => call("fold"),
        Prim::ListAll => call("all"),
        Prim::ListAny => call("any"),
        Prim::ListFind => call("find"),
        Prim::ListPosition => call("position"),
        Prim::ListSum => call("sum"),
        Prim::ListSumBy => call("sum_by"),
        Prim::ListMinBy => call("min_by"),
        Prim::ListMaxBy => call("max_by"),
        Prim::ListDistinct => call("distinct"),
        Prim::ListSort | Prim::ListSortBy => {
            // `desc: false` is the default of the runtime's sort.
            let n = if a.last().is_some_and(|d| d.s == "false") { a.len() - 1 } else { a.len() };
            let name = if op == Prim::ListSort { "sort" } else { "sort_by" };
            Code::atom(format!("rt::{name}({})", a[..n].iter().map(|x| x.at(2)).collect::<Vec<_>>().join(", ")))
        }
        Prim::ListReversed => call("reversed"),
        Prim::ListZip => call("zip"),
        Prim::ListGroupBy => call("group_by"),
        Prim::ListJoin => call("join"),
        Prim::ListConcat => call("concat"),
        Prim::ListPush => call("pushed"),
        Prim::ListInsert => call("inserted_at"),
        Prim::ListRemove => call("removed_at"),
        Prim::SetList | Prim::RangeList => call("list"),
        Prim::SetOfList => call("set_of"),
        Prim::SetUnion => call("set_union"),
        Prim::SetDifference => call("difference"),
        Prim::SetInsert => call("with"),
        Prim::SetRemove | Prim::MapRemove => call("without"),
        Prim::MapKeys => call("keys"),
        Prim::MapValues => call("values"),
        Prim::TraceSteps => member("steps"),
        Prim::TraceStates => member("states"),
        Prim::StepEvent => member("event"),
        Prim::StepReply => member("reply"),
        Prim::StepBefore => member("before"),
        Prim::StepAfter => member("after"),
        Prim::StepAt => Code::atom(format!("rt::Time{{{}.at}}", a[0].at(16))),
        Prim::WorldAt => Code::atom(format!("rt::Time{{{}.moment.at}}", a[0].at(16))),
        Prim::IntDivRound => call("div"),
        Prim::ExactAdd | Prim::FloatAdd | Prim::BytesConcat => bin("+", 12),
        Prim::ExactSub | Prim::FloatSub => bin("-", 12),
        Prim::ExactMul | Prim::FloatMul => bin("*", 13),
        Prim::ExactDiv | Prim::FloatDiv => bin("/", 13),
        Prim::ExactNeg | Prim::FloatNeg => Code::new(format!("-{}", a[0].at(16)), 15),
        Prim::ExactLt | Prim::FloatLt | Prim::BytesLt => bin("<", 9),
        Prim::ExactLe | Prim::FloatLe | Prim::BytesLe => bin("<=", 9),
        Prim::ExactGt | Prim::FloatGt | Prim::BytesGt => bin(">", 9),
        Prim::ExactGe | Prim::FloatGe | Prim::BytesGe => bin(">=", 9),
        Prim::ExactPow | Prim::FloatPow => call("pow"),
        Prim::ExactAbs | Prim::FloatAbs => call("abs"),
        Prim::ExactMin | Prim::FloatMin => least("min", a),
        Prim::ExactMax | Prim::FloatMax => least("max", a),
        Prim::ExactSum | Prim::FloatSum => call("sum"),
        Prim::FloatRatio => call("Float::ratio"),
        Prim::FloatSqrt => call("sqrt"),
        Prim::FloatRound => call("round"),
        Prim::FloatExact => call("exact"),
        Prim::DateYear => call("year"),
        Prim::DateMonth => call("month"),
        Prim::DateDay => call("day"),
        Prim::DateWeekday => call("weekday"),
        Prim::UrlScheme => call("scheme"),
        Prim::UrlHost => call("host"),
        Prim::UrlPort => call("port"),
        Prim::UrlPath => call("path"),
        Prim::UrlQuery => call("query"),
        Prim::UrlFragment => call("fragment"),
        Prim::BytesSize => call("size"),
        Prim::BytesTake => call("take"),
        Prim::BytesDrop => call("drop"),
        Prim::BytesText => call("to_text"),
        Prim::BytesOfList => call("to_bytes"),
        Prim::ArrayIndex => call("item"),
        Prim::ArrayList => call("list"),
        Prim::AtomicValue => Code::atom(format!("{}.get()", a[0].at(16))),
        Prim::TextMatches => Code::atom(format!("{}.matches({})", a[1].at(16), a[0].at(2))),
        Prim::RangeHasOf => Code::atom(format!("{}.has({})", a[0].at(16), a[1].at(2))),
        // `pending` refuses a program with any other.
        _ => Code::atom(UNPRINTED),
    }
}

/// The runtime's name for a `Mutate` done in place, the same on a local and through `rt::Atomic`.
pub fn in_place(op: Prim) -> Option<&'static str> {
    Some(match op {
        Prim::ListPush => "push",
        Prim::ListInsert => "insert_at",
        Prim::ListRemove => "remove_at",
        Prim::SetInsert => "insert",
        Prim::SetRemove | Prim::MapRemove => "erase",
        Prim::AtomicStore => "store",
        Prim::AtomicAdd => "fetch_add",
        Prim::AtomicReplaceIf => "replace_if",
        _ => return None,
    })
}

/// What a change in place takes: its values, and of one on an atomic place the order.
pub fn taken(op: Prim, args: &[Expr]) -> (&[Expr], Option<&'static str>) {
    let values = match op {
        Prim::AtomicStore | Prim::AtomicAdd => 1,
        Prim::AtomicReplaceIf => 2,
        _ => return (args, None),
    };
    (args.get(..values).unwrap_or(args), args.last().map(memory_order))
}

/// The order that a literal names.
fn memory_order(order: &Expr) -> &'static str {
    match &order.kind {
        ExprKind::Text(word) => match word.as_str() {
            "relaxed" => "std::memory_order_relaxed",
            "acquire" => "std::memory_order_acquire",
            "release" => "std::memory_order_release",
            _ => "std::memory_order_seq_cst",
        },
        // The lowering writes the word itself.
        _ => "std::memory_order_seq_cst",
    }
}
