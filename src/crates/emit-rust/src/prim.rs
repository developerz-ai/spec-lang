//! The primitives, each once: an operator or method where Rust's meaning is the LIR's, else the runtime. What works on
//! numbers and texts works on what they hold, whatever they are called (`value.rs`).

use crate::code::{As, Code, Fx, as_words, before};
use crate::value::on_stored;
use spec_lang_ir::num::Word;
use spec_lang_lir::node::{Expr, ExprKind};
use spec_lang_lir::pending::UNPRINTED;
use spec_lang_lir::{LTy, Prim};

/// The opposite of a question.
pub fn not(c: &Code) -> Code {
    let text = c.not.clone().unwrap_or_else(|| format!("!{}", c.operand()));
    Code { not: Some(c.text.clone()), text, atomic: false, place: false, simple: false, ..c.clone() }
}

/// The list and the function of `xs.map(f).min()`, which needs no list of what `f` gives. Not of `sum`, whose overflow would
/// come before a failure of `f` further on.
fn in_one_pass(op: Prim, args: &[Expr]) -> Option<&[Expr]> {
    match args {
        [Expr { kind: ExprKind::Prim { op: Prim::ListMap, args: from, .. }, .. }]
            if matches!(op, Prim::ListMin | Prim::ListMax) =>
        {
            Some(from)
        }
        _ => None,
    }
}

/// A prepared argument: its code and type; `closure` when it is a lambda written in place.
struct Arg {
    code: Code,
    ty: LTy,
    closure: bool,
}

/// How an array is read as a list.
const AS_SLICE: &str = ".as_slice()";

impl Fx<'_, '_> {
    /// The value for one who only looks at it: `&x`, or `x` when it is behind that reference; a literal as Rust borrows
    /// one.
    pub fn lend(&self, c: &Code) -> String {
        if c.place {
            return c.reference();
        }
        if let Some(items) = array(&c.text) {
            let one = self.copied(&items).map(|item| format!("std::slice::from_ref({})", item.reference()));
            return one.unwrap_or_else(|| format!("&{items}"));
        }
        if let Some(item) = self.copied(&c.text) {
            return format!("std::array::from_ref({})", item.reference());
        }
        str_literal(&c.text).map_or_else(|| c.reference(), str::to_string)
    }

    /// The place that the only item of `[x.clone()]` is a copy of.
    fn copied(&self, items: &str) -> Option<Code> {
        let Ok(syn::Expr::Array(list)) = syn::parse_str(items) else { return None };
        if list.elems.len() != 1 || !matches!(list.elems.first(), Some(syn::Expr::MethodCall(_))) {
            return None;
        }
        let item = items.strip_prefix('[')?.strip_suffix(']')?;
        let of = |text: String, atomic| Code { place: true, atomic, ..Code::val(text) };
        let place = match (item.strip_suffix(".clone()"), item.strip_suffix(".to_owned()")) {
            (Some(place), _) => of(place.to_string(), true),
            (_, Some(lent)) => of(format!("*{lent}"), false),
            _ => return None,
        };
        (!self.is_slice(&place)).then_some(place)
    }

    /// What a set or a map is asked for: it may be a slice, but no array.
    fn key(&self, c: &Code) -> String {
        if array(&c.text).is_some() { format!("&{}", c.taken()) } else { self.lend(c) }
    }

    /// What is at `m[k]` or `xs[i]`, if it is there: an `Option`, when nothing else in it can fail.
    pub fn found(&mut self, value: &Expr) -> Option<String> {
        let ExprKind::Prim { op: op @ (Prim::MapIndex | Prim::ListIndex), args, .. } = &value.kind else { return None };
        let [of, at] = args.as_slice() else { return None };
        let items = vec![self.expr(of), self.expr(at)];
        let (pre, items) = self.args(items, false);
        if !pre.is_empty() || items.iter().any(|c| c.fail) {
            return None;
        }
        let there = if *op == Prim::MapIndex {
            format!("{}.get({})", items[0].receiver(), self.key(&items[1]))
        } else {
            format!("rt::list::nth({}, {})", self.lend(&items[0]), items[1].taken())
        };
        Some(format!("{there}.{}()", if self.cx.copy(&value.ty) { "copied" } else { "cloned" }))
    }

    /// Whether it is a text or a list that is lent as a slice, which a `String` or a `Vec` is not.
    fn is_slice(&self, c: &Code) -> bool {
        c.text.strip_prefix('*').is_some_and(|n| n.ends_with(AS_SLICE) || self.lent.get(n) == Some(&As::Slice))
    }

    /// `fits` says that the result of an operation on whole numbers is one.
    pub fn prim(&mut self, op: Prim, args: &[Expr], fits: bool, ty: &LTy) -> Code {
        if let Some(n) = crate::names::negative(op, args, ty) {
            return if self.spells_ints { crate::expr::spelled_int(n) } else { self.int(n, ty) };
        }
        if let Some(c) = self.on_atomic(op, args) {
            return c;
        }
        let known = if fits { self.fitting(op, args, ty) } else { None };
        if let Some(c) = known.or_else(|| self.on_words(op, args, ty)).or_else(|| self.in_range(op, args)) {
            return c;
        }
        let args = in_one_pass(op, args).unwrap_or(args);
        self.prim_of(op, None, args, ty)
    }

    /// A filter whose items nobody keeps: references to them.
    pub fn picked(&mut self, filter: &Expr) -> Code {
        let ExprKind::Prim { op, args, .. } = &filter.kind else { return self.expr(filter) };
        self.prim_of(*op, Some("those"), args, &filter.ty)
    }

    /// `instead`: the function of `rt::list` that does what is asked of the primitive here.
    fn prim_of(&mut self, op: Prim, instead: Option<&str>, args: &[Expr], ty: &LTy) -> Code {
        // Who looks at each item of a state's list with the machine in hand gets a list apart from the machine.
        let is_lent = |picked: &Expr| match args.last().map(|f| &f.kind) {
            Some(ExprKind::Lambda(l)) => {
                let is_one_pass = matches!(op, Prim::ListMin | Prim::ListMax);
                (is_one_pass || crate::picks::looks(op)) && !(self.cx.lambda_m(l) && self.cx.expr_m(picked))
            }
            _ => op == Prim::ListSize,
        };
        let is_large = |a: &Expr| matches!(&a.ty, LTy::List(item) if !self.cx.copy(item));
        let is_picked = args.first().is_some_and(|a| crate::picks::is_filter(a) && is_lent(a) && is_large(a));
        // Of a fold, what it begins with may be a function too, and so may an item of a list: neither is called here.
        let called = match op {
            Prim::ListPush | Prim::ListInsert => None,
            Prim::ListFold => args.get(2),
            _ => args.get(1),
        };
        let is_called = |a: &Expr| called.is_some_and(|f| std::ptr::eq(f, a));
        let one = |fx: &mut Self, a: &Expr| match &a.kind {
            ExprKind::Lambda(l) if is_called(a) => fx.lambda_inline(l, op == Prim::ListSumBy),
            _ => fx.expr(a),
        };
        let items = match args {
            [first, rest @ ..] if is_picked => {
                let mut items: Vec<Code> = rest.iter().map(|a| one(self, a)).collect();
                // Then the list is worked out in a statement of its own, and may lend nothing from there.
                let is_ahead = items.iter().any(|c| !c.pre.is_empty() || c.m);
                items.insert(0, if is_ahead { self.expr(first) } else { self.picked(first) });
                items
            }
            _ => args.iter().map(|a| one(self, a)).collect(),
        };
        let (pre, items) = self.args(items, false);
        let given = |(a, code): (&Expr, Code)| {
            let closure = is_called(a) && matches!(a.kind, ExprKind::Lambda(_));
            Arg { code, ty: a.ty.clone(), closure }
        };
        let args = args.iter().zip(items).map(given).collect();
        let mut c = self.apply(op, args, ty);
        if let Some(name) = instead {
            c.text = c.text.replacen("rt::list::filter(", &format!("rt::list::{name}("), 1);
        }
        let mut all = pre;
        all.append(&mut c.pre);
        c.pre = all;
        c
    }

    /// `x in lo..=hi` as Rust writes it: `(lo..=hi).contains(&x)`. Not of literals the wrong way round, which clippy
    /// takes for a mistake.
    fn in_range(&mut self, op: Prim, args: &[Expr]) -> Option<Code> {
        let (Prim::RangeHas | Prim::RangeHasOf, [range, x]) = (op, args) else { return None };
        let ExprKind::Range { lo, hi, inclusive } = &range.kind else { return None };
        if matches!((&lo.kind, &hi.kind), (ExprKind::Int(a), ExprKind::Int(b)) if a >= b) {
            return None;
        }
        let items = vec![self.value(lo), self.value(hi), self.expr(x)];
        let (pre, items) = self.args(items, false);
        let dots = if *inclusive { "..=" } else { ".." };
        let text = format!("({}{dots}{}).contains({})", items[0].operand(), items[1].operand(), items[2].reference());
        Some(Code { pre, ..Code::val(text) }.with(&items.iter().collect::<Vec<_>>()))
    }

    /// A primitive on values whose statements are already placed (no function arguments).
    pub fn prim_on(&mut self, op: Prim, args: Vec<(Code, LTy)>, ty: &LTy) -> Code {
        self.apply(op, args.into_iter().map(|(code, ty)| Arg { code, ty, closure: false }).collect(), ty)
    }

    /// The primitive on these values, a value of type `ty`.
    fn apply(&mut self, op: Prim, mut args: Vec<Arg>, ty: &LTy) -> Code {
        // Two of one type are compared as they are, and the lesser of them is one.
        let alike = matches!(args.as_slice(), [a, b] if a.ty == b.ty && (*ty == LTy::Bool || *ty == a.ty));
        let as_they_are = alike && (compares(op) || matches!(op.name().split_once('.'), Some((_, "min" | "max"))));
        if !on_stored(op) || as_they_are {
            return self.applied(op, &args, ty);
        }
        // `sum_by` calls its function with the items themselves.
        let items_stay = op == Prim::ListSumBy;
        if let (Prim::ListSum, [Arg { code, ty: LTy::List(item), .. }]) = (op, args.as_slice())
            && item.bare() != &**item
        {
            let one = self.stored(Code { place: true, copy: true, atomic: false, ..Code::lit("*x") }, item);
            let sum = Code::val(format!("rt::list::sum_by({}, |x| Ok({}))?", self.lend(code), one.text));
            return self.named(sum.failing().with(&[code]), ty);
        }
        for a in args.iter_mut().filter(|a| !items_stay && !matches!(a.ty, LTy::Func(..))) {
            a.code = self.stored(std::mem::take(&mut a.code), &a.ty);
        }
        let c = self.applied(op, &args, ty);
        match (op, ty) {
            (Prim::IntSplit, LTy::List(part)) => self.named_items(c, part),
            _ => self.named(c, ty),
        }
    }

    /// `ty` is that of the value.
    fn applied(&self, op: Prim, args: &[Arg], ty: &LTy) -> Code {
        let m = args.iter().any(|a| a.code.m);
        let fail_in = args.iter().any(|a| a.code.fail);
        let o = |i: usize| -> String {
            let a = &args[i];
            a.code.taken()
        };
        let r = |i: usize| self.lend(&args[i].code);
        // Something is asked of it with a `.`, or it stands beside an operator.
        let v = |i: usize| array(&args[i].code.text).unwrap_or_else(|| args[i].code.receiver());
        let x = |i: usize| match &args[i].code {
            // `n != -1`: nothing beside a sign takes a number apart.
            c if c.simple && c.text.starts_with('-') => c.text.clone(),
            c => c.compared(),
        };
        // Of the type that a collection holds, not a slice of it.
        let item = |i: usize| {
            let c = &args[i].code;
            if c.place && self.is_slice(c) { format!("&{}", o(i)) } else { c.reference() }
        };
        let key = |i: usize| self.key(&args[i].code);
        // An item that is lent to one who keeps it.
        let of_place = |t: String| {
            if args[0].code.place {
                Code { place: true, atomic: false, copy: self.cx.copy(ty), ..Code::val(format!("*{t}")).failing() }
            } else if self.cx.copy(ty) {
                Code { atomic: false, copy: true, ..Code::val(format!("*{t}")).failing() }
            } else {
                Code::val(format!("{t}.to_owned()")).failing()
            }
        };
        // What a method of the value itself is called on: `(*n).max(5)`, not of a reference to it.
        let called = |i: usize| {
            let text = Code { text: crate::expr::spelled(&args[i].code.text), ..args[i].code.clone() }.operand();
            if text.starts_with('*') { format!("({text})") } else { text }
        };
        // A text literal compared as `&str`: `t == "milk"`, no `String` made for it.
        let literal = |i: usize| str_literal(&args[i].code.text).map(str::to_string);
        // The slice that is looked at, also where a value was made of it: `s` of `s.to_owned()`.
        let slice = |i: usize| {
            let c = &args[i].code;
            let copied = c.text.strip_suffix(".to_owned()").filter(|_| c.atomic);
            let c = copied.map_or_else(|| c.clone(), |s| Code { text: format!("*{s}"), atomic: false, ..c.clone() });
            self.is_slice(&c).then(|| c.receiver())
        };
        let text = |i: usize| slice(i).or_else(|| literal(i)).unwrap_or_else(|| format!("{}.as_str()", v(i)));
        let cmp = |i: usize| match (literal(i), literal(1 - i)) {
            (Some(literal), _) => literal,
            (_, Some(_)) if !args[i].code.text.ends_with(".to_owned()") => v(i),
            _ => x(i),
        };
        // `a[..] < b[..]` where one of them is a slice, and two texts as `&str` where one is no `String`.
        let slices = (0..args.len()).any(|i| slice(i).is_some());
        let as_str =
            args.iter().all(|a| a.ty == LTy::Text) && (slices || (0..args.len()).any(|i| literal(i).is_some()));
        let ord = |i: usize| match (as_str, slices) {
            (true, _) => text(i),
            (false, true) => format!("{}[..]", before(slice(i).unwrap_or_else(|| v(i)))),
            (false, false) => x(i),
        };
        let f = |i: usize| -> String {
            let a = &args[i];
            match &a.ty {
                LTy::Func(ps, result) if !a.closure => {
                    let names: Vec<String> = (0..ps.len()).map(|k| format!("a{k}")).collect();
                    let last = ps.len().wrapping_sub(1);
                    let own = |k: usize| match (k == last, self.cx.copy(&ps[k])) {
                        (false, _) => names[k].clone(),
                        (true, true) => format!("*{}", names[k]),
                        (true, false) => format!("{}.to_owned()", names[k]),
                    };
                    let given: Vec<String> = (0..ps.len()).map(own).collect();
                    let call = format!("{}.call(m, {})", a.code.receiver(), crate::expr::tuple_text(given));
                    let call = if op == Prim::ListSumBy && result.bare() != &**result {
                        crate::code::ok(&self.stored(Code::val(format!("{call}?")), result).text)
                    } else {
                        call
                    };
                    format!("|{}| {call}", names.join(", "))
                }
                _ => a.code.text.clone(),
            }
        };
        let fun_m = args.iter().any(|a| matches!(a.ty, LTy::Func(..)) && !a.closure);
        let call = |t: String| Code::val(t).failing();
        let pure = Code::val;
        let bin = |t: String| Code::op(t);
        let order = |sign: &str, other: &str| {
            let (a, b) = as_words(&ord(0), &ord(1)).unwrap_or_else(|| (before(ord(0)), ord(1)));
            let text = |sign: &str| format!("{a} {sign} {b}");
            Code { not: Some(text(other)), ..bin(text(sign)) }
        };
        let c = match op {
            Prim::Eq | Prim::Ne => {
                let (a, b) = as_words(&cmp(0), &cmp(1)).unwrap_or_else(|| (before(cmp(0)), cmp(1)));
                let empty = if b == "\"\"" {
                    Some(v(0))
                } else if a == "\"\"" {
                    Some(v(1))
                } else {
                    None
                };
                let same = match empty {
                    Some(x) => Code { not: Some(format!("!{x}.is_empty()")), ..pure(format!("{x}.is_empty()")) },
                    None => Code { not: Some(format!("{a} != {b}")), ..bin(format!("{a} == {b}")) },
                };
                if op == Prim::Eq { same } else { not(&same) }
            }
            Prim::Not => not(&args[0].code),
            Prim::IntAdd => call(format!("rt::int::add({}, {})?", o(0), o(1))),
            Prim::IntSub => call(format!("rt::int::sub({}, {})?", o(0), o(1))),
            Prim::IntMul => call(format!("rt::int::mul({}, {})?", o(0), o(1))),
            Prim::IntNeg => call(format!("rt::int::neg({})?", o(0))),
            Prim::IntMod => call(format!("rt::int::modulo({}, {})?", o(0), o(1))),
            Prim::IntPow => call(format!("rt::int::pow({}, {})?", o(0), o(1))),
            Prim::IntDiv => call(format!("rt::int::div({}, {})?", o(0), o(1))),
            Prim::IntBand => call(format!("rt::int::band({}, {})?", o(0), o(1))),
            Prim::IntBor => call(format!("rt::int::bor({}, {})?", o(0), o(1))),
            Prim::IntBxor => call(format!("rt::int::bxor({}, {})?", o(0), o(1))),
            Prim::IntShl => call(format!("rt::int::shl({}, {})?", o(0), o(1))),
            Prim::IntShr => call(format!("rt::int::shr({}, {})?", o(0), o(1))),
            Prim::IntLt | Prim::TextLt | Prim::ExactLt | Prim::FloatLt | Prim::BytesLt => order("<", ">="),
            Prim::IntLe | Prim::TextLe | Prim::ExactLe | Prim::FloatLe | Prim::BytesLe => order("<=", ">"),
            Prim::IntGt | Prim::TextGt | Prim::ExactGt | Prim::FloatGt | Prim::BytesGt => order(">", "<="),
            Prim::IntGe | Prim::TextGe | Prim::ExactGe | Prim::FloatGe | Prim::BytesGe => order(">=", "<"),
            Prim::IntAbs => call(format!("rt::int::abs({})?", o(0))),
            Prim::IntMin | Prim::ExactMin | Prim::FloatMin => pure(format!("{}.min({})", called(0), o(1))),
            Prim::IntMax | Prim::ExactMax | Prim::FloatMax => pure(format!("{}.max({})", called(0), o(1))),
            Prim::IntClamp | Prim::ExactClamp | Prim::FloatClamp => {
                call(format!("rt::clamp({}, {}, {})?", o(0), o(1), o(2)))
            }
            Prim::TextSize => pure(format!("rt::text::size({})", r(0))),
            Prim::TextBytes => pure(format!("rt::bytes::of_text({})", r(0))),
            Prim::TextTrim => pure(format!("rt::text::trim({})", r(0))),
            Prim::TextMatches => {
                let pattern = v(1);
                // Of a literal, `&crate::patterns::P0`, the dot sees through the reference.
                pure(format!("{}.automaton.matches({})", pattern.strip_prefix('&').unwrap_or(&pattern), r(0)))
            }
            Prim::TextLower => pure(format!("rt::text::lower({})", r(0))),
            Prim::TextStartsWith => pure(format!("{}.starts_with({})", v(0), text(1))),
            Prim::TextContains => pure(format!("{}.contains({})", v(0), text(1))),
            Prim::TextSplit => call(format!("rt::text::split({}, {})?", r(0), r(1))),
            Prim::TextReplace => call(format!("rt::text::replace({}, {}, {})?", r(0), r(1), r(2))),
            Prim::TextTake => pure(format!("rt::text::take({}, {})", r(0), o(1))),
            Prim::TextDrop => pure(format!("rt::text::drop({}, {})", r(0), o(1))),
            Prim::ListSize | Prim::SetSize | Prim::MapSize => pure(format!("rt::int::count({}.len())", v(0))),
            Prim::ListFirst => of_place(format!("rt::list::first({})?", r(0))),
            Prim::ListLast => of_place(format!("rt::list::last({})?", r(0))),
            Prim::ListGet => pure(format!("rt::list::get({}, {})", r(0), o(1))),
            Prim::ListIndex => of_place(format!("rt::list::at({}, {})?", r(0), o(1))),
            Prim::ListFilter => call(format!("rt::list::filter({}, {})?", r(0), f(1))),
            Prim::ListMap => call(format!("rt::list::map({}, {})?", r(0), f(1))),
            Prim::ListFlatMap => call(format!("rt::list::flat_map({}, {})?", r(0), f(1))),
            Prim::ListFold => call(format!("rt::list::fold({}, {}, {})?", r(0), o(1), f(2))),
            Prim::ListAll => call(format!("rt::list::all({}, {})?", r(0), f(1))),
            Prim::ListAny => call(format!("rt::list::any({}, {})?", r(0), f(1))),
            Prim::ListFind => call(format!("rt::list::find({}, {})?", r(0), f(1))),
            Prim::ListPosition => call(format!("rt::list::position({}, {})?", r(0), f(1))),
            Prim::ListSum => call(format!("rt::list::sum({})?", r(0))),
            Prim::ListSumBy => call(format!("rt::list::sum_by({}, {})?", r(0), f(1))),
            Prim::ListMin if args.len() > 1 => call(format!("rt::list::least_of({}, {})?", r(0), f(1))),
            Prim::ListMax if args.len() > 1 => call(format!("rt::list::greatest_of({}, {})?", r(0), f(1))),
            Prim::ListMin => call(format!("rt::list::min({})?", r(0))),
            Prim::ListMax => call(format!("rt::list::max({})?", r(0))),
            Prim::ListMinBy => call(format!("rt::list::min_by({}, {})?", r(0), f(1))),
            Prim::ListMaxBy => call(format!("rt::list::max_by({}, {})?", r(0), f(1))),
            Prim::ListContains => pure(format!("{}.contains({})", v(0), item(1))),
            Prim::SetContains => pure(format!("{}.contains({})", v(0), key(1))),
            Prim::ListDistinct => pure(format!("rt::list::distinct({})", r(0))),
            Prim::ListSort => pure(format!("rt::list::sort({}, {})", r(0), o(1))),
            Prim::ListSortBy => call(format!("rt::list::sort_by({}, {}, {})?", r(0), f(1), o(2))),
            Prim::ListReversed => pure(format!("rt::list::reversed({})", r(0))),
            Prim::ListTake => call(format!("rt::list::take({}, {})?", r(0), o(1))),
            Prim::ListDrop => call(format!("rt::list::drop({}, {})?", r(0), o(1))),
            Prim::ListZip => call(format!("rt::list::zip({}, {})?", r(0), r(1))),
            Prim::ListGroupBy => call(format!("rt::list::group_by({}, {})?", r(0), f(1))),
            Prim::ListJoin => pure(format!("{}.join({})", v(0), text(1))),
            Prim::ListConcat => pure(format!("rt::list::concat({}, {})", r(0), r(1))),
            Prim::ListPush => pure(format!("rt::list::push({}, {})", r(0), o(1))),
            Prim::ListInsert => call(format!("rt::list::insert({}, {}, {})?", r(0), o(1), o(2))),
            Prim::ListRemove => call(format!("rt::list::remove({}, {})?", r(0), o(1))),
            Prim::SetList => pure(format!("{}.iter().cloned().collect::<Vec<_>>()", v(0))),
            Prim::SetOfList => pure(format!("{}.iter().cloned().collect::<BTreeSet<_>>()", v(0))),
            Prim::SetUnion => pure(format!("rt::list::union({}, {})", r(0), r(1))),
            Prim::SetDifference => pure(format!("rt::list::difference({}, {})", r(0), r(1))),
            Prim::SetInsert => pure(format!("rt::list::set_insert({}, {})", r(0), o(1))),
            Prim::SetRemove => pure(format!("rt::list::set_remove({}, {})", r(0), key(1))),
            Prim::MapKeys => pure(format!("{}.keys().cloned().collect::<Vec<_>>()", v(0))),
            Prim::MapValues => pure(format!("{}.values().cloned().collect::<Vec<_>>()", v(0))),
            // The result says which record an entry is.
            Prim::MapEntries if let (LTy::Map(k, of), LTy::List(entry)) = (&args[0].ty, ty) => {
                let part = |n: &str, t| {
                    format!("{n}: {}", if self.cx.copy(t) { format!("*{n}") } else { format!("{n}.clone()") })
                };
                let one = format!("{} {{ {}, {} }}", self.ty(entry), part("key", k), part("value", of));
                pure(format!("{}.iter().map(|(key, value)| {one}).collect::<Vec<_>>()", v(0)))
            }
            Prim::MapGet => pure(format!("rt::list::map_get({}, {})", r(0), key(1))),
            Prim::MapIndex => of_place(format!("rt::list::map_at({}, {})?", r(0), key(1))),
            Prim::MapHas => pure(format!("{}.contains_key({})", v(0), key(1))),
            Prim::MapRemove => pure(format!("rt::list::map_remove({}, {})", r(0), key(1))),
            Prim::RangeSize => call(format!("{}.size()?", v(0))),
            Prim::RangeList => call(format!("{}.list()?", v(0))),
            Prim::RangeHas => pure(format!("{}.has({})", v(0), o(1))),
            Prim::RangeHasOf => pure(format!("{}.has({})", v(0), item(1))),
            Prim::IntSplit => call(format!("rt::int::split({}, {})?", o(0), o(1))),
            Prim::IntDivRound => call(format!("rt::rounding::div({}, {}, {})?", o(0), o(1), o(2))),
            Prim::ExactOf => call(format!("rt::exact::of({}, {})?", o(0), o(1))),
            Prim::ExactAdd => call(format!("rt::exact::add({}, {})?", o(0), o(1))),
            Prim::ExactSub => call(format!("rt::exact::sub({}, {})?", o(0), o(1))),
            Prim::ExactMul => call(format!("rt::exact::mul({}, {})?", o(0), o(1))),
            Prim::ExactDiv => call(format!("rt::exact::div({}, {})?", o(0), o(1))),
            Prim::ExactPow => call(format!("rt::exact::pow({}, {})?", o(0), o(1))),
            Prim::ExactNeg => call(format!("rt::exact::neg({})?", o(0))),
            Prim::ExactAbs => call(format!("rt::exact::abs({})?", o(0))),
            Prim::ExactRound => call(format!("rt::exact::round({}, {}, {})?", o(0), o(1), o(2))),
            Prim::ExactSum => call(format!("rt::exact::sum({})?", r(0))),
            Prim::FloatRatio => pure(format!("{}::ratio({}, {})", self.cx.runtime_type("Float"), o(0), o(1))),
            Prim::FloatAdd => bin(format!("{} + {}", before(x(0)), x(1))),
            Prim::FloatSub => bin(format!("{} - {}", before(x(0)), x(1))),
            Prim::FloatMul => bin(format!("{} * {}", before(x(0)), x(1))),
            Prim::FloatDiv => bin(format!("{} / {}", before(x(0)), x(1))),
            Prim::FloatNeg => bin(format!("-{}", x(0))),
            Prim::FloatPow => call(format!("{}.pow({})?", v(0), o(1))),
            Prim::FloatAbs => pure(format!("{}.abs()", v(0))),
            Prim::FloatSqrt => pure(format!("{}.sqrt()", v(0))),
            Prim::FloatExact => call(format!("rt::rate::exact({})?", o(0))),
            Prim::FloatRound => call(format!("{}.round({})?", v(0), o(1))),
            Prim::FloatSum => pure(format!("{}::sum({})", self.cx.runtime_type("Float"), r(0))),
            Prim::DateYear => pure(format!("{}.year()", v(0))),
            Prim::DateMonth => pure(format!("{}.month()", v(0))),
            Prim::DateDay => pure(format!("{}.day()", v(0))),
            Prim::DateWeekday => pure(format!("{}.weekday()", v(0))),
            Prim::UrlScheme => pure(format!("{}.scheme()", v(0))),
            Prim::UrlHost => pure(format!("{}.host()", v(0))),
            Prim::UrlPort => pure(format!("{}.port()", v(0))),
            Prim::UrlPath => pure(format!("{}.path()", v(0))),
            Prim::UrlQuery => pure(format!("{}.query()", v(0))),
            Prim::UrlFragment => pure(format!("{}.fragment()", v(0))),
            Prim::BytesSize => pure(format!("rt::bytes::size({})", r(0))),
            Prim::BytesIndex => call(format!("rt::bytes::at({}, {})?", r(0), o(1))),
            Prim::BytesTake => pure(format!("rt::bytes::take({}, {})", r(0), o(1))),
            Prim::BytesDrop => pure(format!("rt::bytes::drop({}, {})", r(0), o(1))),
            Prim::BytesConcat => pure(format!("rt::bytes::concat({}, {})", r(0), r(1))),
            Prim::BytesText => call(format!("rt::bytes::text({})?", r(0))),
            Prim::BytesList if *ty == LTy::list(LTy::Word(Word::U8)) => pure(format!("rt::bytes::words({})", r(0))),
            Prim::BytesList => pure(format!("rt::bytes::list({})", r(0))),
            Prim::BytesOfList => call(format!("rt::bytes::of_list({})?", r(0))),
            Prim::BytesOfInt => pure(format!("rt::bytes::of_int({}, {}, {})", o(0), o(1), o(2))),
            Prim::BytesInt => pure(format!("rt::bytes::int({}, {}, {})", r(0), o(1), o(2))),
            Prim::ArrayIndex => of_place(format!("rt::array::at({}, {})?", r(0), o(1))),
            Prim::ArrayFill => match ty {
                LTy::Array(item, n) if self.cx.copy(item) => pure(format!("[{}; {n}]", o(0))),
                LTy::Array(_, n) => pure(format!("rt::array::filled::<_, {n}>({})", o(0))),
                _ => pure(UNPRINTED.into()),
            },
            // All of it as a slice, which is copied where somebody keeps the list.
            Prim::ArrayList => {
                Code { place: true, atomic: false, ..Code::val(format!("*{}{AS_SLICE}", args[0].code.receiver())) }
            }
            Prim::TraceSteps
            | Prim::TraceStates
            | Prim::StepEvent
            | Prim::StepReply
            | Prim::StepBefore
            | Prim::StepAfter => {
                let field = match op {
                    Prim::TraceSteps => "steps",
                    Prim::TraceStates => "states",
                    Prim::StepEvent => "event",
                    Prim::StepReply => "reply",
                    Prim::StepBefore => "before",
                    _ => "after",
                };
                let a = &args[0].code;
                Code {
                    text: format!("{}.{field}", a.receiver()),
                    atomic: true,
                    place: a.place,
                    simple: a.simple,
                    ..Code::default()
                }
            }
            Prim::StepAt => pure(format!("{}({}.at)", self.cx.runtime_type("Time"), v(0))),
            Prim::WorldAt => pure(format!("{}(rt::trace::Moment::at({}))", self.cx.runtime_type("Time"), r(0))),
            // `pending` refuses a program with any other.
            _ => pure(UNPRINTED.into()),
        };
        let mut c = c.m(m || fun_m);
        c.fail |= fail_in;
        c
    }
}

/// `[a, b]` when `text` is `vec![a, b]`: where a list is only looked at, or gone over, it needs no `Vec`.
pub fn array(text: &str) -> Option<String> {
    let items = text.strip_prefix("vec![").filter(|items| one_literal(items)).map(|items| format!("[{items}"))?;
    // `vec![x; n]` makes a list of a size that only the run knows.
    matches!(syn::parse_str(&items), Ok(syn::Expr::Array(_))).then_some(items)
}

/// Whether it gives the order of its two arguments.
fn compares(op: Prim) -> bool {
    matches!(op.name().split_once('.'), Some((_, "lt" | "le" | "gt" | "ge")))
}

/// The `&str` that a text is made of: `"x"` of `String::from("x")`, and `NAME`, a constant, of `NAME.to_string()`.
pub fn str_literal(text: &str) -> Option<&str> {
    if let Some(path) = text.strip_suffix(".to_string()") {
        let in_path = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | ':');
        let name = path.rsplit("::").next().unwrap_or(path);
        let constant = !name.is_empty() && !name.contains(|c: char| c.is_ascii_lowercase());
        return (constant && path.chars().all(in_path)).then_some(path);
    }
    let inner = text.strip_prefix("String::from(")?.strip_suffix(')')?;
    let body = inner.strip_prefix('"')?.strip_suffix('"')?;
    let mut escaped = false;
    for c in body.chars() {
        match (c, escaped) {
            ('\\', false) => escaped = true,
            ('"', false) => return None,
            _ => escaped = false,
        }
    }
    Some(inner)
}

/// Whether `items]` closes the bracket of its `vec![` only at its end.
fn one_literal(items: &str) -> bool {
    let mut depth = 1i32;
    let (mut quoted, mut escaped) = (false, false);
    for (i, c) in items.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            '[' if !quoted => depth += 1,
            ']' if !quoted => {
                depth -= 1;
                if depth == 0 {
                    return i + 1 == items.len();
                }
            }
            _ => {}
        }
    }
    false
}
