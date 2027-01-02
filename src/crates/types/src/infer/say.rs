//! Two types that should be one: what the mistake is called, and the edit that repairs it when there is one.

use super::Body;
use crate::ty::Type;
use spec_lang_diag::Diag;
use spec_lang_ir::num::Word;
use spec_lang_ir::visit::walk_expr;
use spec_lang_ir::{BinOp, Expr, ExprKind, Pattern, Scale, dim_text};
use spec_lang_syntax::Span;

/// Why a place wants the type it wants.
#[derive(Clone, Copy, Debug)]
pub(super) enum Why<'p> {
    /// For the parameter `name` of `of`.
    Argument {
        name: &'p str,
        of: &'p str,
    },
    /// For the field `name` of `of`, a type or a variant.
    Field {
        name: &'p str,
        of: &'p str,
    },
    /// For the parameter `name` of the note `of`.
    Noted {
        name: &'p str,
        of: &'p str,
    },
    /// The parameter `name` of a listener, which the event `by` fills.
    Told {
        name: &'p str,
        by: &'p str,
    },
    /// Who calls, for the rows of this state.
    Caller(&'p str),
    /// `if`, `while`, a claim, a law: what is a `Bool`.
    Truth(&'static str),
    /// A side of `and`, `or`, `implies`, `not`.
    Logic(&'static str),
    /// The other side of an operator on two values of one type.
    Operand(BinOp),
    /// A link of `a == b`, `a < b`.
    Compared,
    /// `x in xs`.
    Member,
    /// `m[k]`, or a key of a place.
    Key,
    /// `xs[i]`.
    /// `u8(n)`.
    Converted(Word),
    Shift,
    Position,
    /// The items of one collection.
    Item,
    /// What another branch of an `if` or a `match` gives.
    Branch,
    /// Behind `else`.
    Fallback,
    /// The type written on a `let`, a constant or a state.
    Written,
    /// The result written on the declaration, or that of another `return`.
    Result,
    /// The result of a `pub` declaration that writes none.
    Unwritten,
    /// Assigned to a place.
    Place,
    /// `call -> value`, or a row of `@cases`.
    Expected,
    /// A literal or a name in a pattern.
    Pattern,
    /// The bounds of a range.
    Bound,
}

impl Why<'_> {
    fn message(self) -> String {
        match self {
            Why::Argument { name, of } => format!("`{of}` takes another type for `{name}`"),
            Why::Field { name, of } => format!("the field `{name}` of `{of}` has another type"),
            Why::Noted { name, of } => format!("the note `{of}` takes another type for `{name}`"),
            Why::Told { name, by } => format!("the event `{by}` tells its `{name}` as another type"),
            Why::Caller(state) => format!("the `@access` of `{state}` asks about a caller of another type"),
            Why::Truth(what) => format!("{what} is a Bool"),
            Why::Logic(op) => format!("`{op}` is about Bools"),
            Why::Operand(op) => format!("`{}` takes two values of one type", symbol(op)),
            Why::Compared => "only values of one type compare".into(),
            Why::Member => "`in` looks for a value of the type of the items, in a Map of the keys".into(),
            Why::Key => "a key of this map has another type".into(),
            Why::Converted(word) => format!("`{}(..)` is made of an Int: `x.int` is one", word.name()),
            Why::Shift => "a shift goes by a number of bits, an Int".into(),
            Why::Position => "a place in a list is an Int, from 0".into(),
            Why::Item => "the items of one collection are of one type".into(),
            Why::Branch => "every branch gives one type".into(),
            Why::Fallback => "what stands behind `else` is of the type it replaces".into(),
            Why::Written => "this is not of the type written".into(),
            Why::Result => "this is not the type of the result".into(),
            Why::Unwritten => "a `pub` declaration writes what it gives, and this one says it gives nothing".into(),
            Why::Place => "a write keeps the type of its place".into(),
            Why::Expected => "the call gives another type, never this".into(),
            Why::Pattern => "this pattern is of another type than the value, so it never matches".into(),
            Why::Bound => "the bounds of a range are of one type".into(),
        }
    }
}

/// An operator as source writes it.
pub(super) fn symbol(op: BinOp) -> &'static str {
    match op {
        BinOp::Add => "+",
        BinOp::Sub => "-",
        BinOp::Mul => "*",
        BinOp::Div => "/",
        BinOp::Mod => "mod",
        BinOp::Pow => "^",
        BinOp::Band => "band",
        BinOp::Bor => "bor",
        BinOp::Bxor => "bxor",
        BinOp::Shl => "shl",
        BinOp::Shr => "shr",
        BinOp::And => "and",
        BinOp::Or => "or",
        BinOp::Implies => "implies",
    }
}

impl<'p> Body<'_, 'p> {
    /// `e` is a `found` where a `want` belongs.
    #[inline(never)]
    pub(super) fn mismatch(&mut self, e: &'p Expr, want: &Type, found: &Type, why: Why<'p>) -> Type {
        if self.is_wrong_in(e) {
            return Type::Error;
        }
        if let Some(d) = self.differ(e, want, found) {
            return self.wrong(d);
        }
        self.blame(e);
        let mut d = self.not_of(e.span, want, found, why);
        if let Some(text) = self.repaired(e, want, found) {
            d = d.with_edit(e.span, text);
        } else if let Type::Option(inside) = self.known(found)
            && self.could_be(&inside, want)
        {
            d = d.with_note(self.none_there(e));
        } else if let Type::Option(_) = self.known(found)
            && matches!(why, Why::Truth(_) | Why::Logic(_))
        {
            // `if o`, and `o or 0`, where a value that is missing counts as false.
            let src = self.p.snippet(e.span);
            d = match why {
                Why::Logic("or") => d.with_note(self.none_there(e)),
                _ => d.with_edit(e.span, format!("{src} != none")).with_note("nothing counts as true but `true`"),
            };
        } else if matches!(why, Why::Operand(BinOp::Add)) && (*want == Type::Text || *found == Type::Text) {
            d = d.with_note("values and text become one text in braces: `\"{a} of {b}\"`");
        } else if let (Why::Operand(BinOp::Add), Type::Date, Type::Int(_)) = (why, self.known(found), self.known(want))
        {
            d = d.with_note(format!("the date stands first: `{} + ..`", self.p.snippet(e.span)));
        }
        self.wrong(d)
    }

    /// Whether something in `e` is told to be wrong already, so that nobody knows what `e` would be without it.
    pub(super) fn is_wrong_in(&self, e: &Expr) -> bool {
        let mut found = false;
        walk_expr(self.p, e, &mut |x| found |= x.is_wrong());
        found
    }

    /// How an Option becomes the value in it.
    pub(super) fn none_there(&self, e: &Expr) -> String {
        let src = self.p.snippet(e.span);
        let known = match &e.kind {
            ExprKind::Method { recv, name, args, .. } if name == "get" && args.len() == 1 => {
                let (recv, key) = (self.p.snippet(recv.span), self.p.snippet(args[0].span));
                format!("; `{recv}[{key}]` is for one that has to be there")
            }
            _ => String::new(),
        };
        format!("it may be `none`: `{src} else ..` says what holds then{known}")
    }

    /// The same of a pattern.
    #[inline(never)]
    pub(super) fn pattern_mismatch(&mut self, p: &'p Pattern, span: Span, value: &Type, found: &Type) -> Type {
        let mut d = self.not_of(span, value, found, Why::Pattern);
        if let Type::Option(inside) = self.known(value)
            && !matches!(p, Pattern::Tuple(..))
            && self.could_be(&inside, found)
        {
            d = d.with_edit(span, format!("Some({})", self.p.snippet(span)));
        }
        if let Type::Reply(_) = self.known(value) {
            d = d.with_note("a reply is `Ok(v)`, or `Err(e)` when the call was refused");
        }
        self.wrong(d)
    }

    #[inline(never)]
    pub(super) fn not_of(&self, span: Span, want: &Type, found: &Type, why: Why<'p>) -> Diag {
        // Every wrong argument of a note has one code, whoever finds it.
        let code = if let Why::Noted { .. } = why { "E-NOTE-ARG" } else { "E-TYPE-MISMATCH" };
        Diag::error(code, span, why.message()).with_expected(self.text(want), self.text(found))
    }

    /// The text that makes a `want` of `e`, when one change of its form does.
    fn repaired(&mut self, e: &Expr, want: &Type, found: &Type) -> Option<String> {
        let src = self.p.snippet(e.span);
        let (want, found) = (self.known(want), self.known(found));
        match (&want, &found) {
            (Type::Int(_), Type::Text) => match &e.kind {
                ExprKind::Text(t) => t.parse::<i128>().ok().map(|n| n.to_string()),
                _ => None,
            },
            // `"\\d+"` is the pattern `\d+`.
            (Type::Regex, Type::Text) => match &e.kind {
                ExprKind::Text(t) if !t.contains(['"', '\n']) => Some(format!("re\"{t}\"")),
                _ => None,
            },
            (Type::Text, Type::Int(_) | Type::Bool) => in_text(src).map(|x| format!("\"{x}\"")),
            (Type::Option(inside), _) if self.could_be(inside, &found) => {
                Some(self.asked_whether(e).unwrap_or_else(|| format!("Some({src})")))
            }
            (Type::Float(u), Type::Int(v)) if u.is_none() && v.is_none() => Some(format!("{}.float", receiver(e, src))),
            (Type::Decimal(s, u), Type::Int(v)) if u.is_none() && v.is_none() => {
                let round = if *s == Scale::Exact { "" } else { ".round(half_even)" };
                Some(format!("{}.decimal{round}", receiver(e, src)))
            }
            (Type::Int(u), Type::Word(_)) if u.is_none() => Some(format!("{}.int", receiver(e, src))),
            (Type::Word(w), Type::Int(v)) if v.is_none() => Some(format!("{}({src})", w.name())),
            (Type::Word(w), Type::Word(_)) => Some(format!("{}({}.int)", w.name(), receiver(e, src))),
            // `x > 0` of an `x` with a unit.
            (Type::Float(u), Type::Int(v) | Type::Decimal(_, v))
                if v.is_none() && matches!(e.kind, ExprKind::Int(_) | ExprKind::Num(_)) =>
            {
                Some(format!("{src}[{}]", dim_text(u)))
            }
            (Type::Int(u), Type::Float(v)) if u.is_none() && v.is_none() => {
                Some(format!("{}.round(half_even)", receiver(e, src)))
            }
            // Of fewer digits than wanted: [`Body::differ`] has the others.
            (Type::Decimal(_, u), Type::Decimal(_, v)) if u == v => {
                Some(format!("{}.round(half_even)", receiver(e, src)))
            }
            (Type::List(a), Type::Set(b)) if self.could_be(a, b) => Some(format!("{}.list", receiver(e, src))),
            (Type::List(a), Type::RangeOf(b)) if self.could_be(a, b) => Some(format!("{}.list", receiver(e, src))),
            (Type::List(item), _) if self.could_be(item, &found) => Some(format!("[{src}]")),
            _ => None,
        }
    }

    /// What fails where nothing is there, as the member that gives `none` then: `xs.find(p)` for `xs.filter(p).first`.
    fn asked_whether(&self, e: &Expr) -> Option<String> {
        let text = |e: &Expr| receiver(e, self.p.snippet(e.span));
        match &e.kind {
            ExprKind::Index { recv, key } if self.gives_or_none(recv) => {
                Some(format!("{}.get({})", text(recv), self.p.snippet(key.span)))
            }
            // A record may have a field of that name.
            ExprKind::Prop { recv, name } if name == "first" && self.is_list(recv) => match &recv.kind {
                ExprKind::Method { recv, name, args, .. } if name == "filter" && args.len() == 1 => {
                    Some(format!("{}.find({})", text(recv), self.p.snippet(args[0].span)))
                }
                _ => Some(format!("{}.get(0)", text(recv))),
            },
            _ => None,
        }
    }

    /// Whether `recv` has the member `get`.
    fn gives_or_none(&self, recv: &Expr) -> bool {
        let of = self.it.typed.ty(recv).map(|t| self.it.solver.known(t));
        matches!(of, Some(Type::Map(..) | Type::List(_)))
    }

    fn is_list(&self, x: &Expr) -> bool {
        matches!(self.it.typed.ty(x).map(|t| self.it.solver.known(t)), Some(Type::List(_)))
    }

    /// Whether nothing known speaks against `a` and `b` being one type.
    fn could_be(&self, a: &Type, b: &Type) -> bool {
        self.it.solver.known(a) == self.it.solver.known(b)
    }
}

/// `{x}` for a text. An interpolation holds no quote, no brace and no escape.
pub(super) fn in_text(src: &str) -> Option<String> {
    let plain = !src.contains(['"', '{', '}', '\\', '\n']);
    plain.then(|| format!("{{{src}}}"))
}

/// `src` as what stands before a dot.
pub(super) fn receiver(e: &Expr, src: &str) -> String {
    let whole = matches!(
        e.kind,
        ExprKind::Local(_)
            | ExprKind::State(_)
            | ExprKind::Const(_)
            | ExprKind::Prop { .. }
            | ExprKind::Method { .. }
            | ExprKind::Call { .. }
            | ExprKind::Index { .. }
            | ExprKind::SetOf(_)
    );
    let stands_alone = whole || in_brackets(src) || src.bytes().all(|b| b.is_ascii_digit());
    if stands_alone { src.to_string() } else { format!("({src})") }
}

/// Whether one pair of brackets holds all of `text`: `(a + b)`, and not `(a + b) * (c + d)`. A text inside may hold a
/// bracket too, so with one the answer is no.
fn in_brackets(text: &str) -> bool {
    let (mut open, last) = (0i32, text.len().saturating_sub(1));
    let stays_open = |(i, c): (usize, char)| {
        open += match c {
            '(' => 1,
            ')' => -1,
            _ => 0,
        };
        open > 0 || i == last
    };
    !text.contains('"') && text.starts_with('(') && text.char_indices().all(stays_open)
}
