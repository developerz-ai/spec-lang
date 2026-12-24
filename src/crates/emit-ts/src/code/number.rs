//! Primitives on the values beyond `Int` and `Text`: roundings, words, decimals nobody rounded, floats, bytes, arrays
//! and patterns. What the runtime takes as a name or a JavaScript number is printed as one: `rt.divRound(a, b, "floor")`.

use super::known::is_literal;
use super::prim::Form;
use super::{Code, prec};
use spec_lang_emit::Text;
use spec_lang_lir::node::{Expr, ExprKind};
use spec_lang_lir::{LTy, Prim};

/// Whether what the operation gives of machine words may be none: a number that nothing cuts to one.
pub(super) fn may_leave(op: Prim) -> bool {
    let cut = matches!(op, Prim::IntWrap | Prim::IntWrapMul | Prim::IntWrapPow | Prim::IntWrapShl | Prim::IntWrapShr);
    !cut && op.signature().ends_with("-> Int")
}

impl Code<'_, '_, '_> {
    /// Argument `i` of a primitive.
    pub(super) fn argument(&mut self, op: Prim, i: usize, e: &Expr) -> Text {
        match (op, i) {
            (Prim::IntDivRound | Prim::ExactRound, 2) | (Prim::FloatRound, 1) => self.mode(e),
            (Prim::IntWrapMul | Prim::IntWrapPow | Prim::IntWrapShl | Prim::IntWrapShr, 2)
            | (
                Prim::IntWrap
                | Prim::IntTrailingZeros
                | Prim::IntLeadingZeros
                | Prim::IntCountOnes
                | Prim::ExactOf
                | Prim::ExactRound
                | Prim::BytesOfInt
                | Prim::ArrayFill,
                1,
            )
            | (Prim::AtomicAdd, 2) => self.small(e),
            _ => self.operand(op, e),
        }
    }

    /// A `Rounding` as its name.
    fn mode(&mut self, e: &Expr) -> Text {
        match self.kind_of(e) {
            Some(kind) => Text::atom(kind),
            None => Text::new(format!("{}.kind", self.expr(e).at(prec::CALL)), prec::CALL),
        }
    }

    /// A small `Int` as a JavaScript number.
    fn small(&mut self, e: &Expr) -> Text {
        match e.kind {
            ExprKind::Int(n) if n >= 0 => Text::atom(n.to_string()),
            _ => Text::new(format!("Number({})", self.expr(e).s), prec::CALL),
        }
    }

    /// Arithmetic on whole numbers by JavaScript's own operator, where the result is certain to be an Int: the
    /// optimiser says so, or the operands are words, of which no sum comes near the limit.
    pub(super) fn plain(&mut self, op: Prim, fits: bool, args: &[Expr]) -> Option<Text> {
        let words = op != Prim::IntMul && args.iter().all(|a| matches!(a.ty, LTy::Word(_)));
        if !fits && !words {
            return None;
        }
        let sign = match op {
            Prim::IntAdd => '+',
            Prim::IntSub | Prim::IntNeg => '-',
            Prim::IntMul => '*',
            _ => return None,
        };
        let texts: Vec<Text> = args.iter().map(|a| self.expr(a)).collect();
        Some(match texts.as_slice() {
            [a] => negative(a),
            [a, b] => arithmetic(a, sign, b),
            _ => return None,
        })
    }

    /// How a primitive on these values reads; none for one the printer does not have.
    pub(super) fn number_form<'t>(&mut self, op: Prim, a: &[Text], written: &[&'t Expr]) -> Option<Form<'t>> {
        use Form::{Call, Compared, Method, Ordered, Runtime, Whole};
        let arg = |i: usize| a.get(i).cloned().unwrap_or_else(|| Text::atom("undefined"));
        let literal = |i: usize| written.get(i).is_some_and(|e| is_literal(e));
        let signed = |i: usize| match written.get(i)?.kind {
            ExprKind::Bool(signed) => Some(signed),
            _ => None,
        };
        Some(match op {
            Prim::IntDivRound => Runtime("divRound"),
            Prim::IntSplit => Runtime("shares"),
            Prim::IntWrap => Whole(wrapped(&arg(0).s, &arg(1), signed(2)?)),
            Prim::IntWrapMul => Whole(wrapped(&arithmetic(&arg(0), '*', &arg(1)).s, &arg(2), signed(3)?)),
            Prim::IntWrapPow => Runtime("wrapPow"),
            Prim::IntWrapShl if one_of_the_bits(written) => {
                Whole(wrapped(&shift(&arg(0), "<<", &arg(1)).s, &arg(2), signed(3)?))
            }
            Prim::IntWrapShl => Runtime("wrapShl"),
            Prim::IntWrapShr if one_of_the_bits(written) => Whole(shift(&arg(0), ">>", &arg(1))),
            Prim::IntWrapShr => Runtime("wrapShr"),
            Prim::IntTrailingZeros => Runtime("trailingZeros"),
            Prim::IntLeadingZeros => Runtime("leadingZeros"),
            Prim::IntCountOnes => Runtime("countOnes"),

            Prim::ExactOf => Runtime("Exact.decimal"),
            Prim::ExactAdd => Method("plus"),
            Prim::ExactSub => Method("minus"),
            Prim::ExactMul => Method("times"),
            Prim::ExactDiv => Method("over"),
            Prim::ExactPow => Method("pow"),
            Prim::ExactNeg => Method("negated"),
            Prim::ExactAbs => Method("abs"),
            Prim::ExactMin => Method("min"),
            Prim::ExactMax => Method("max"),
            Prim::ExactClamp => Method("clamp"),
            Prim::ExactLt => Ordered("exact", "<"),
            Prim::ExactLe => Ordered("exact", "<="),
            Prim::ExactGt => Ordered("exact", ">"),
            Prim::ExactGe => Ordered("exact", ">="),
            Prim::ExactRound => Method("round"),
            Prim::ExactSum => Runtime("sumExact"),

            Prim::FloatRatio => Runtime("ratio"),
            Prim::FloatAdd => Whole(arithmetic(&arg(0), '+', &arg(1))),
            Prim::FloatSub => Whole(arithmetic(&arg(0), '-', &arg(1))),
            Prim::FloatMul => Whole(arithmetic(&arg(0), '*', &arg(1))),
            // The runtime looks whether the divisor is a zero with a sign.
            Prim::FloatDiv if literal(1) && arg(1).s != "0" => Whole(quotient(&arg(0), &arg(1))),
            Prim::FloatDiv => Runtime("divide"),
            Prim::FloatPow => Runtime("powFloat"),
            Prim::FloatNeg => Whole(negative(&arg(0))),
            Prim::FloatAbs => Call("Math.abs"),
            Prim::FloatSqrt => Call("Math.sqrt"),
            Prim::FloatMin => Runtime("minFloat"),
            Prim::FloatMax => Call("Math.max"),
            Prim::FloatClamp => Runtime("clampFloat"),
            Prim::FloatExact => Runtime("Exact.float"),
            // A NaN is above every number, and JavaScript's comparisons with one are false: right on this side of a
            // literal, which is none.
            Prim::FloatLt if literal(1) => Compared("<", "float"),
            Prim::FloatLe if literal(1) => Compared("<=", "float"),
            Prim::FloatGt if literal(0) => Compared(">", "float"),
            Prim::FloatGe if literal(0) => Compared(">=", "float"),
            Prim::FloatLt => Ordered("float", "<"),
            Prim::FloatLe => Ordered("float", "<="),
            Prim::FloatGt => Ordered("float", ">"),
            Prim::FloatGe => Ordered("float", ">="),
            Prim::FloatRound => Runtime("roundFloat"),
            Prim::FloatSum => Runtime("sumFloats"),

            Prim::DateYear => Runtime("date.year"),
            Prim::DateMonth => Runtime("date.month"),
            Prim::DateDay => Runtime("date.day"),
            Prim::DateWeekday => Runtime("date.weekday"),
            Prim::UrlScheme => Runtime("url.scheme"),
            Prim::UrlHost => Runtime("url.host"),
            Prim::UrlPort => Runtime("url.port"),
            Prim::UrlPath => Runtime("url.path"),
            Prim::UrlQuery => Runtime("url.query"),
            Prim::UrlFragment => Runtime("url.fragment"),
            Prim::BytesSize => Whole(Text::new(format!("BigInt({}.length)", arg(0).at(prec::CALL)), prec::CALL)),
            Prim::BytesIndex => Runtime("byteAt"),
            Prim::BytesTake => Runtime("takeBytes"),
            Prim::BytesDrop => Runtime("dropBytes"),
            Prim::BytesConcat => Runtime("concatBytes"),
            Prim::BytesText => Runtime("decodeText"),
            Prim::BytesList => Runtime("byteList"),
            Prim::BytesOfList => Runtime("bytesOf"),
            Prim::BytesOfInt => Runtime("bytesOfInt"),
            Prim::BytesInt => Runtime("intOfBytes"),
            Prim::BytesLt => Ordered("bytes", "<"),
            Prim::BytesLe => Ordered("bytes", "<="),
            Prim::BytesGt => Ordered("bytes", ">"),
            Prim::BytesGe => Ordered("bytes", ">="),

            Prim::ArrayIndex => Runtime("item"),
            Prim::ArrayFill => Runtime("fill"),
            Prim::AtomicNew | Prim::AtomicValue | Prim::AtomicLoad => Whole(arg(0)),
            Prim::AtomicStore => Whole(arg(1)),
            Prim::AtomicAdd => Whole(wrapped(&arithmetic(&arg(0), '+', &arg(1)).s, &arg(2), arg(3).s == "true")),
            Prim::AtomicReplaceIf => Whole(self.runtime("replaceIf", &[arg(0).s, arg(1).s, arg(2).s])),
            Prim::RangeHasOf => Method("has"),
            _ => return None,
        })
    }
}

/// Whether a shift of a word goes by a literal number of places that the word has.
fn one_of_the_bits(written: &[&Expr]) -> bool {
    match written {
        [_, by, bits, ..] => {
            matches!((&by.kind, &bits.kind), (ExprKind::Int(n), ExprKind::Int(b)) if (0..*b).contains(n))
        }
        _ => false,
    }
}

/// `a << b` or `a >> b`. The formatter wants an operator beside a shift in parentheses.
fn shift(a: &Text, sign: &str, b: &Text) -> Text {
    Text::new(format!("{} {sign} {}", a.at(prec::UNARY), b.at(prec::UNARY)), prec::SHIFT)
}

/// `BigInt.asUintN(8, x)`: the low bits of a whole number of any size.
fn wrapped(value: &str, bits: &Text, signed: bool) -> Text {
    let f = if signed { "asIntN" } else { "asUintN" };
    Text::new(format!("BigInt.{f}({}, {value})", bits.s), prec::CALL)
}

/// `a + b`, `a - b` or `a * b`.
fn arithmetic(a: &Text, sign: char, b: &Text) -> Text {
    let level = if sign == '*' { prec::PRODUCT } else { prec::SUM };
    let left = if sign == '*' && a.prec == prec::QUOTIENT { format!("({})", a.s) } else { a.at(level) };
    let right = if level == prec::PRODUCT { prec::UNARY } else { prec::PRODUCT };
    Text::new(format!("{left} {sign} {}", b.at(right)), level)
}

fn quotient(a: &Text, b: &Text) -> Text {
    Text::new(format!("{} / {}", a.at(prec::QUOTIENT), b.at(prec::UNARY)), prec::QUOTIENT)
}

/// `-a`. `--a` would take one from it.
fn negative(a: &Text) -> Text {
    let level = if a.s.starts_with('-') { prec::CALL } else { prec::UNARY };
    Text::new(format!("-{}", a.at(level)), prec::UNARY)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_operand_has_the_parentheses_it_needs() {
        let [a, b, c] = ["a", "b", "c"].map(Text::atom);
        let (sum, product) = (arithmetic(&a, '+', &b), arithmetic(&a, '*', &b));
        assert_eq!(arithmetic(&sum, '-', &c).s, "a + b - c");
        assert_eq!(arithmetic(&c, '-', &sum).s, "c - (a + b)");
        assert_eq!(arithmetic(&c, '-', &product).s, "c - a * b");
        assert_eq!(arithmetic(&sum, '*', &product).s, "(a + b) * (a * b)");
        assert_eq!(arithmetic(&quotient(&a, &b), '*', &c).s, "(a / b) * c");
        assert_eq!(quotient(&product, &quotient(&b, &c)).s, "(a * b) / (b / c)");
        assert_eq!(negative(&negative(&sum)).s, "-(-(a + b))");
        assert_eq!(arithmetic(&a, '-', &negative(&b)).s, "a - -b");
    }
}
