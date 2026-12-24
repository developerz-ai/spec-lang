//! Every library operation and operator the LIR names, each with one fixed
//! meaning. A printer implements each once in its runtime; `README.md`
//! lists them all (a unit test keeps the list and this table equal).
//!
//! Arguments are evaluated left to right in the order of the signature, the
//! receiver first. "fails `E`" is a language failure (handled by `else`,
//! reported by a rule as its refusal); "stops `CODE`" ends the check with
//! that diagnostic and is never handled.

macro_rules! prims {
    ($($v:ident = $name:literal, $sig:literal, $meaning:literal;)*) => {
        /// A named primitive.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum Prim { $($v,)* }

        impl Prim {
            /// Every primitive, in table order.
            pub const ALL: &'static [Prim] = &[$(Prim::$v,)*];

            /// The stable name printers and the JSON use: `list.filter`.
            pub fn name(self) -> &'static str {
                match self { $(Prim::$v => $name,)* }
            }

            /// The signature, receiver first.
            pub fn signature(self) -> &'static str {
                match self { $(Prim::$v => $sig,)* }
            }

            /// What it does, exactly.
            pub fn meaning(self) -> &'static str {
                match self { $(Prim::$v => $meaning,)* }
            }
        }
    };
}

prims! {
    Eq = "eq", "(T, T) -> Bool", "structural equality on every type but functions";
    Ne = "ne", "(T, T) -> Bool", "not `eq`";
    Not = "not", "(Bool) -> Bool", "negation";

    IntAdd = "int.add", "(Int, Int) -> Int", "exact sum; stops E-RUNTIME outside the printer's integer range (the engine's is i128)";
    IntSub = "int.sub", "(Int, Int) -> Int", "exact difference; stops E-RUNTIME on overflow";
    IntMul = "int.mul", "(Int, Int) -> Int", "exact product; stops E-RUNTIME on overflow";
    IntNeg = "int.neg", "(Int) -> Int", "negation; stops E-RUNTIME on overflow";
    IntMod = "int.mod", "(Int, Int) -> Int", "floored modulo: the result has the sign of the divisor (`-1 mod 4 == 3`, `1 mod -4 == -3`); divisor 0 fails DivByZero";
    IntPow = "int.pow", "(Int, Int) -> Int", "exact power; a negative exponent stops E-CLAIM; overflow stops E-RUNTIME";
    IntDiv = "int.div", "(Int, Int) -> Int", "always stops E-OPEN: `/` on Int is an open choice (write `a.div(b, floor)`)";
    IntBand = "int.band", "(Int, Int) -> Int", "bitwise and; a negative operand stops E-CLAIM";
    IntBor = "int.bor", "(Int, Int) -> Int", "bitwise or; a negative operand stops E-CLAIM";
    IntBxor = "int.bxor", "(Int, Int) -> Int", "bitwise xor; a negative operand stops E-CLAIM";
    IntShl = "int.shl", "(Int, Int) -> Int", "a * 2^b; a negative operand stops E-CLAIM; overflow stops E-RUNTIME";
    IntShr = "int.shr", "(Int, Int) -> Int", "floor(a / 2^b), 0 when b >= 128; a negative operand stops E-CLAIM";
    IntLt = "int.lt", "(Int, Int) -> Bool", "a < b";
    IntLe = "int.le", "(Int, Int) -> Bool", "a <= b";
    IntGt = "int.gt", "(Int, Int) -> Bool", "a > b";
    IntGe = "int.ge", "(Int, Int) -> Bool", "a >= b";
    IntAbs = "int.abs", "(Int) -> Int", "absolute value; stops E-RUNTIME when it does not fit";
    IntMin = "int.min", "(Int, Int) -> Int", "the smaller";
    IntMax = "int.max", "(Int, Int) -> Int", "the larger";
    IntClamp = "int.clamp", "(Int, lo: Int, hi: Int) -> Int", "the value pulled into lo..=hi; lo > hi stops E-CLAIM";

    TextLt = "text.lt", "(Text, Text) -> Bool", "code point order; a prefix comes first";
    TextLe = "text.le", "(Text, Text) -> Bool", "code point order";
    TextGt = "text.gt", "(Text, Text) -> Bool", "code point order";
    TextGe = "text.ge", "(Text, Text) -> Bool", "code point order";
    TextSize = "text.size", "(Text) -> Int", "number of code points";
    TextBytes = "text.bytes", "(Text) -> Bytes", "its UTF-8";
    TextTrim = "text.trim", "(Text) -> Text", "removes Unicode White_Space (25 code points; not U+200B, U+FEFF, U+180E) from both ends";
    TextLower = "text.lower", "(Text) -> Text", "full Unicode lowercase mapping, no locale";
    TextStartsWith = "text.starts_with", "(Text, Text) -> Bool", "prefix test";
    TextContains = "text.contains", "(Text, Text) -> Bool", "substring test (also `x in t`)";
    TextSplit = "text.split", "(Text, sep: Text) -> List[Text]", "pieces between separators, empty ones kept; an empty separator stops E-CLAIM";
    TextReplace = "text.replace", "(Text, old: Text, new: Text) -> Text", "every non-overlapping match, left to right; an empty `old` stops E-CLAIM";
    TextTake = "text.take", "(Text, Int) -> Text", "the first n code points (a negative n is 0)";
    TextDrop = "text.drop", "(Text, Int) -> Text", "all but the first n code points (a negative n is 0)";

    ListSize = "list.size", "(List[T]) -> Int", "number of items";
    ListFirst = "list.first", "(List[T]) -> T", "the first item; empty fails Missing";
    ListLast = "list.last", "(List[T]) -> T", "the last item; empty fails Missing";
    ListGet = "list.get", "(List[T], Int) -> Option[T]", "the item at an index from 0, or none";
    ListIndex = "list.index", "(List[T], Int) -> T", "`xs[i]`: the item at i; outside fails Missing";
    ListFilter = "list.filter", "(List[T], T -> Bool) -> List[T]", "the items the predicate keeps, in order";
    ListMap = "list.map", "(List[T], T -> U) -> List[U]", "f of every item, in order; the first failure wins";
    ListFlatMap = "list.flat_map", "(List[T], T -> List[U]) -> List[U]", "the lists f gives, joined in order";
    ListFold = "list.fold", "(List[T], A, (A, T) -> A) -> A", "left to right from the start value";
    ListAll = "list.all", "(List[T], T -> Bool) -> Bool", "every item holds; stops at the first false; empty is true";
    ListAny = "list.any", "(List[T], T -> Bool) -> Bool", "some item holds; stops at the first true; empty is false";
    ListFind = "list.find", "(List[T], T -> Bool) -> Option[T]", "the earliest item that holds";
    ListPosition = "list.position", "(List[T], T -> Bool) -> Option[Int]", "the index of the earliest item that holds";
    ListSum = "list.sum", "(List[Int]) -> Int", "the sum, 0 when empty; overflow stops E-RUNTIME";
    ListSumBy = "list.sum_by", "(List[T], T -> Int) -> Int", "the sum of f of every item";
    ListMin = "list.min", "(List[T]) -> T", "the least item in the value order, the earliest of ties; empty fails Missing";
    ListMax = "list.max", "(List[T]) -> T", "the greatest item, the earliest of ties; empty fails Missing";
    ListMinBy = "list.min_by", "(List[T], T -> K) -> T", "the item with the least key, the earliest of ties; empty fails Missing";
    ListMaxBy = "list.max_by", "(List[T], T -> K) -> T", "the item with the greatest key, the earliest of ties; empty fails Missing";
    ListContains = "list.contains", "(List[T], T) -> Bool", "some item equals x";
    ListDistinct = "list.distinct", "(List[T]) -> List[T]", "the earliest of each group of equal items, in order";
    ListSort = "list.sort", "(List[T], desc: Bool) -> List[T]", "stable sort by the value order; desc reverses the order, not the ties";
    ListSortBy = "list.sort_by", "(List[T], T -> K, desc: Bool) -> List[T]", "stable sort by the key's value order; desc reverses the order, not the ties";
    ListReversed = "list.reversed", "(List[T]) -> List[T]", "the items in reverse order";
    ListTake = "list.take", "(List[T], Int) -> List[T]", "the first n items (all when fewer); a negative n stops E-CLAIM";
    ListDrop = "list.drop", "(List[T], Int) -> List[T]", "all but the first n items; a negative n stops E-CLAIM";
    ListZip = "list.zip", "(List[T], List[U]) -> List[(T, U)]", "pairs by position; unequal sizes fail Uneven";
    ListGroupBy = "list.group_by", "(List[T], T -> K) -> Map[K, List[T]]", "items by key, order kept inside a group";
    ListJoin = "list.join", "(List[Text], Text) -> Text", "the texts with the separator between";
    ListConcat = "list.concat", "(List[T], List[T]) -> List[T]", "`a + b`: a then b";
    ListPush = "list.push", "(List[T], T) -> List[T]", "the list with x at the end";
    ListInsert = "list.insert", "(List[T], Int, T) -> List[T]", "x put before index at (0..=size); outside fails Missing";
    ListRemove = "list.remove", "(List[T], Int) -> List[T]", "the item at index removed; outside fails Missing";

    SetList = "set.list", "(Set[T]) -> List[T]", "the elements in ascending value order";
    SetOfList = "set.of_list", "(List[T]) -> Set[T]", "the set of the items";
    SetSize = "set.size", "(Set[T]) -> Int", "number of elements";
    SetContains = "set.contains", "(Set[T], T) -> Bool", "membership (also `x in s`)";
    SetUnion = "set.union", "(Set[T], Set[T]) -> Set[T]", "`a + b`";
    SetDifference = "set.difference", "(Set[T], Set[T]) -> Set[T]", "`a - b`";
    SetInsert = "set.insert", "(Set[T], T) -> Set[T]", "the set with x; already there: unchanged";
    SetRemove = "set.remove", "(Set[T], T) -> Set[T]", "the set without x; absent: unchanged";

    MapSize = "map.size", "(Map[K, V]) -> Int", "number of entries";
    MapKeys = "map.keys", "(Map[K, V]) -> List[K]", "keys ascending";
    MapValues = "map.values", "(Map[K, V]) -> List[V]", "values in ascending key order";
    MapGet = "map.get", "(Map[K, V], K) -> Option[V]", "the value at k, or none";
    MapIndex = "map.index", "(Map[K, V], K) -> V", "`m[k]`: the value at k; absent fails Missing";
    MapHas = "map.has", "(Map[K, V], K) -> Bool", "`k in m`: k is a key";
    MapRemove = "map.remove", "(Map[K, V], K) -> Map[K, V]", "the map without k; absent: unchanged";

    RangeSize = "range.size", "(Range) -> Int", "how many numbers there are from lo to hi (before hi, for lo..<hi); 0 when hi comes first; overflow stops E-RUNTIME";
    RangeList = "range.list", "(Range) -> List[Int]", "the numbers lo..=hi (or lo..<hi) ascending; a last number more than ten million above the first stops E-RUNTIME";
    RangeHas = "range.has", "(Range, Int) -> Bool", "`x in lo..=hi`";

    TraceSteps = "trace.steps", "(Trace[R]) -> List[Step[R]]", "the steps in order";
    TraceStates = "trace.states", "(Trace[R]) -> List[World]", "the start world, then the world after each step";
    StepEvent = "step.event", "(Step[R]) -> Event[R]", "the call: its rule and arguments";
    StepReply = "step.reply", "(Step[R]) -> Reply[R]", "Ok(value) or Err(failure); a refused step has before == after";
    StepBefore = "step.before", "(Step[R]) -> World", "the world before the call";
    StepAfter = "step.after", "(Step[R]) -> World", "the world after the call";

    IntDivRound = "int.div_round", "(Int, Int, Rounding) -> Int", "the exact quotient, rounded; divisor 0 fails DivByZero; overflow stops E-RUNTIME";
    IntWrap = "int.wrap", "(Int, bits: Int, signed: Bool) -> Int", "the low `bits` bits, read as two's complement when signed; `bits` and `signed` are literals";
    IntWrapMul = "int.wrap_mul", "(Int, Int, bits: Int, signed: Bool) -> Int", "`int.wrap` of the exact product, which may pass 128 bits; `bits` and `signed` are literals";
    IntWrapPow = "int.wrap_pow", "(Int, Int, bits: Int, signed: Bool) -> Int", "`int.wrap` of the exact power; a negative exponent stops E-CLAIM; `bits` and `signed` are literals";
    IntTrailingZeros = "int.trailing_zeros", "(Int, bits: Int) -> Int", "zero bits below the lowest 1 of the low `bits` bits; of 0, `bits`";
    IntLeadingZeros = "int.leading_zeros", "(Int, bits: Int) -> Int", "zero bits above the highest 1 of the low `bits` bits; of 0, `bits`";
    IntCountOnes = "int.count_ones", "(Int, bits: Int) -> Int", "the 1s among the low `bits` bits";
    IntWrapShl = "int.wrap_shl", "(Int, Int, bits: Int, signed: Bool) -> Int", "`int.wrap` of a * 2^b, `a` being such a word; a `b` outside of 0..<bits stops E-CLAIM; `bits` and `signed` are literals";
    IntWrapShr = "int.wrap_shr", "(Int, Int, bits: Int) -> Int", "floor(a / 2^b), `a` being such a word; a `b` outside of 0..<bits stops E-CLAIM; `bits` is a literal";
    IntSplit = "int.split", "(Int, Int) -> List[Int]", "b numbers that sum to a: each is trunc(a / b), and the first ones, as many as are left over, are one further from 0; b = 0 fails DivByZero, a negative one stops E-CLAIM, one above ten million stops E-RUNTIME";

    ExactOf = "exact.of", "(Int, scale: Int) -> Exact", "n / 10^scale; `scale` is a literal";
    ExactAdd = "exact.add", "(Exact, Exact) -> Exact", "exact and reduced; a part past 128 bits stops E-RUNTIME, here and below";
    ExactSub = "exact.sub", "(Exact, Exact) -> Exact", "exact difference";
    ExactMul = "exact.mul", "(Exact, Exact) -> Exact", "exact product";
    ExactDiv = "exact.div", "(Exact, Exact) -> Exact", "exact quotient; divisor 0 fails DivByZero";
    ExactPow = "exact.pow", "(Exact, Int) -> Exact", "exact power; a negative exponent stops E-CLAIM";
    ExactNeg = "exact.neg", "(Exact) -> Exact", "negation";
    ExactAbs = "exact.abs", "(Exact) -> Exact", "absolute value";
    ExactMin = "exact.min", "(Exact, Exact) -> Exact", "the smaller";
    ExactMax = "exact.max", "(Exact, Exact) -> Exact", "the larger";
    ExactLt = "exact.lt", "(Exact, Exact) -> Bool", "a < b, by value";
    ExactLe = "exact.le", "(Exact, Exact) -> Bool", "a <= b";
    ExactGt = "exact.gt", "(Exact, Exact) -> Bool", "a > b";
    ExactGe = "exact.ge", "(Exact, Exact) -> Bool", "a >= b";
    ExactRound = "exact.round", "(Exact, scale: Int, Rounding) -> Int", "x * 10^scale, rounded: a decimal of that scale; `scale` is a literal";
    ExactClamp = "exact.clamp", "(Exact, lo: Exact, hi: Exact) -> Exact", "the value pulled into lo..=hi; lo > hi stops E-CLAIM";
    ExactSum = "exact.sum", "(List[Exact]) -> Exact", "the sum, 0 when empty";

    FloatRatio = "float.ratio", "(Int, Int) -> Float", "the Float nearest to the exact a / b, ties to even; b = 0 gives inf, -inf or NaN by the sign of a";
    FloatAdd = "float.add", "(Float, Float) -> Float", "binary64, nearest, ties to even; never fused, never reordered";
    FloatSub = "float.sub", "(Float, Float) -> Float", "as float.add";
    FloatMul = "float.mul", "(Float, Float) -> Float", "as float.add";
    FloatDiv = "float.div", "(Float, Float) -> Float", "as float.add; by zero gives inf, -inf or NaN";
    FloatPow = "float.pow", "(Float, Int) -> Float", "r = 1.0, then n times r = r * x; a negative exponent stops E-CLAIM";
    FloatNeg = "float.neg", "(Float) -> Float", "negation; of 0.0, 0.0";
    FloatAbs = "float.abs", "(Float) -> Float", "absolute value";
    FloatSqrt = "float.sqrt", "(Float) -> Float", "the correctly rounded square root; of a negative number, NaN";
    FloatMin = "float.min", "(Float, Float) -> Float", "the smaller; NaN is the greatest number";
    FloatMax = "float.max", "(Float, Float) -> Float", "the larger";
    FloatLt = "float.lt", "(Float, Float) -> Bool", "a < b in the order with one NaN, last, and one zero";
    FloatLe = "float.le", "(Float, Float) -> Bool", "a <= b";
    FloatGt = "float.gt", "(Float, Float) -> Bool", "a > b";
    FloatGe = "float.ge", "(Float, Float) -> Bool", "a >= b";
    FloatRound = "float.round", "(Float, Rounding) -> Int", "exact; NaN and the infinities fail NotFinite; past 128 bits stops E-RUNTIME";
    FloatClamp = "float.clamp", "(Float, lo: Float, hi: Float) -> Float", "the value pulled into lo..=hi, NaN being the greatest number; lo > hi stops E-CLAIM";
    FloatExact = "float.exact", "(Float) -> Exact", "its exact value; NaN and the infinities fail NotFinite; a part past 128 bits stops E-RUNTIME";
    FloatSum = "float.sum", "(List[Float]) -> Float", "0.0 when empty; else sum(first m) + sum(rest), m the largest power of two below the length";

    TextMatches = "text.matches", "(Text, Regex) -> Bool", "the automaton accepts the whole text";
    BytesSize = "bytes.size", "(Bytes) -> Int", "number of bytes";
    BytesIndex = "bytes.index", "(Bytes, Int) -> Int", "the byte at i from 0, 0..=255; outside fails Missing";
    BytesTake = "bytes.take", "(Bytes, Int) -> Bytes", "the first n bytes, all when fewer; a negative n is 0";
    BytesDrop = "bytes.drop", "(Bytes, Int) -> Bytes", "all but the first n bytes; a negative n is 0";
    BytesConcat = "bytes.concat", "(Bytes, Bytes) -> Bytes", "`a + b`";
    BytesText = "bytes.text", "(Bytes) -> Text", "strict UTF-8; anything else fails NotText";
    BytesList = "bytes.list", "(Bytes) -> List[Int]", "every byte, 0..=255";
    BytesOfList = "bytes.of_list", "(List[Int]) -> Bytes", "an item outside 0..=255 stops E-CLAIM";
    BytesOfInt = "bytes.of_int", "(Int, count: Int, little: Bool) -> Bytes", "the low 8 * count bits, two's complement; `count` and `little` are literals";
    BytesInt = "bytes.int", "(Bytes, little: Bool, signed: Bool) -> Int", "the number those bytes are; at most 8 of them";
    BytesLt = "bytes.lt", "(Bytes, Bytes) -> Bool", "byte order; a prefix comes first";
    BytesLe = "bytes.le", "(Bytes, Bytes) -> Bool", "byte order";
    BytesGt = "bytes.gt", "(Bytes, Bytes) -> Bool", "byte order";
    BytesGe = "bytes.ge", "(Bytes, Bytes) -> Bool", "byte order";

    DateYear = "date.year", "(Date) -> Int", "the year, 1 to 9999";
    DateMonth = "date.month", "(Date) -> Int", "the month, 1 to 12";
    DateDay = "date.day", "(Date) -> Int", "the day of the month, 1 to 31";
    DateWeekday = "date.weekday", "(Date) -> Int", "1 for Monday to 7 for Sunday";

    UrlScheme = "url.scheme", "(Url) -> Text", "`https`, without its `:`";
    UrlHost = "url.host", "(Url) -> Text", "between the `//` or the `@` and the port or the path; `[::1]` with its brackets";
    UrlPort = "url.port", "(Url) -> Option[Int]", "none where it is not written";
    UrlPath = "url.path", "(Url) -> Text", "`/a/b`, up to the first `?` or `#`; empty where nothing follows the host";
    UrlQuery = "url.query", "(Url) -> Option[Text]", "from behind the first `?` to the first `#`; none without a `?` before it";
    UrlFragment = "url.fragment", "(Url) -> Option[Text]", "behind the first `#`";

    ArrayIndex = "array.index", "(Array[T, n], Int) -> T", "the item at i from 0; outside stops E-CLAIM";
    ArrayFill = "array.fill", "(T, n: Int) -> Array[T, n]", "n times the value; `n` is a literal";
    ArrayList = "array.list", "(Array[T, n]) -> List[T]", "its items in order; what a `list.*` reads of an array";

    AtomicNew = "atomic.new", "(T) -> Atomic[T]", "a place that starts with the value";
    AtomicValue = "atomic.value", "(Atomic[T]) -> T", "what it holds, in a law or a test, beside which nobody runs";
    AtomicLoad = "atomic.load", "(Atomic[T], order: Text) -> T", "what it holds; `order`, here and below, is the literal `relaxed`, `acquire`, `release` or `seq`";
    AtomicStore = "atomic.store", "(Atomic[T], T, order: Text) -> Atomic[T]", "only in a `Mutate`, as the two below: one step on the place";
    AtomicAdd = "atomic.add", "(Atomic[T], T, bits: Int, signed: Bool, order: Text) -> Atomic[T]", "goes on at the smallest value past the largest; `bits` and `signed` are literals";
    AtomicReplaceIf = "atomic.replace_if", "(Atomic[T], old: T, new: T, order: Text) -> Atomic[T]", "fails Changed, and changes nothing, where it does not hold `old`";
    RangeHasOf = "range.has_of", "(Range[T], T) -> Bool", "`x in lo..=hi` over any ordered type but Int, by the value order";
    DataField = "data.field", "(Data, Text) -> Data", "the field or named argument; absent fails Missing";
    StepAt = "step.at", "(Step[R]) -> Time", "the time of the step";
    WorldAt = "world.at", "(World) -> Time", "when a world of a trace came to be";
    MapEntries = "map.entries", "(Map[K, V]) -> List[Entry[K, V]]", "each key with its value, in ascending key order";
}

impl Prim {
    /// How a comparison by it is written: `<` for `int.lt`.
    pub fn sign(self) -> Option<&'static str> {
        if self.is_containment() {
            return Some("in");
        }
        match self.name().rsplit('.').next()? {
            "eq" => Some("=="),
            "ne" => Some("!="),
            "lt" => Some("<"),
            "le" => Some("<="),
            "gt" => Some(">"),
            "ge" => Some(">="),
            _ => None,
        }
    }

    /// The primitives `x in c` names: in a comparison chain the collection
    /// (the right side) is their first argument.
    pub fn is_containment(self) -> bool {
        matches!(
            self,
            Prim::ListContains
                | Prim::SetContains
                | Prim::MapHas
                | Prim::RangeHas
                | Prim::RangeHasOf
                | Prim::TextContains
        )
    }
}

#[cfg(test)]
mod tests {
    use super::Prim;

    #[test]
    fn names_are_unique_and_documented() {
        let mut names: Vec<&str> = Prim::ALL.iter().map(|p| p.name()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), Prim::ALL.len());
        let readme = include_str!("../README.md");
        let missing: Vec<&str> =
            Prim::ALL.iter().map(|p| p.name()).filter(|n| !readme.contains(&format!("`{n}`"))).collect();
        assert!(missing.is_empty(), "primitives missing from README.md: {missing:?}");
    }
}
