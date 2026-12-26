//! Arguments and arrow functions: which argument stays on the line of the `(` when the call breaks.

use super::doc::*;
use super::expr::{Place, expr, is_numbers};
use super::stmt;
use super::tree::*;
use super::ty::{Around, annotation_in, is_named, is_plain, params, type_args};

pub fn new(callee: &Expr<'_>, types: &[Type<'_>], args: &[Expr<'_>]) -> Doc {
    seq(["new ".into(), expr(callee, Place::Class), type_args(types), arguments(args, None)])
}

/// `(a, b)`. `outer` is how many arguments the call of the result takes, when it is called: `f(a, b)(c)`.
pub fn arguments(args: &[Expr<'_>], outer: Option<usize>) -> Doc {
    if args.is_empty() {
        return "()".into();
    }
    let docs = || args.iter().map(|e| expr(e, Place::Argument)).collect::<Vec<_>>();
    if is_hook(args) {
        return parens(join(docs(), ", ".into()));
    }
    if is_composition(args) {
        return broken_out(&docs(), true);
    }
    match grouped(args) {
        Some(side) => hug(args, side),
        None if is_curried(args, outer) => parens(soft_block(comma_list(docs()))),
        None => broken_out(&docs(), false),
    }
}

/// Whether the call takes more arguments than its result does.
pub fn is_curried(args: &[Expr<'_>], outer: Option<usize>) -> bool {
    outer.is_some_and(|n| n > 0 && args.len() > n)
}

fn parens(d: Doc) -> Doc {
    seq(["(".into(), d, ")".into()])
}

fn broken_out(args: &[Doc], expand: bool) -> Doc {
    group_if(parens(soft_block(comma_list(args.iter().cloned()))), expand)
}

/// `(() => { ... }, [a, b])`, with at most one argument before.
fn is_hook(args: &[Expr<'_>]) -> bool {
    let [.., Expr::Arrow { sig, body, .. }, Expr::Array(_)] = args else { return false };
    args.len() <= 3 && sig.params.is_empty() && matches!(**body, ArrowBody::Block(_))
}

/// Two functions, or a call that takes one: each stands on its own line.
fn is_composition(args: &[Expr<'_>]) -> bool {
    let is_arrow = |e: &Expr<'_>| matches!(e, Expr::Arrow { .. });
    args.len() > 1
        && (args.iter().filter(|e| is_arrow(e)).count() > 1
            || args.iter().any(|e| matches!(e, Expr::Call { args, .. } if args.iter().any(is_arrow))))
}

// ---- the argument that breaks alone ------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    First,
    Last,
}

/// The argument that may stay on the line of the `(`, broken inside, while the others stay whole.
fn grouped(args: &[Expr<'_>]) -> Option<Side> {
    if let [Expr::Arrow { body, .. }, second] = args {
        let whole = !matches!(second, Expr::Arrow { .. } | Expr::Cond { .. }) && !opens(second, false);
        if matches!(**body, ArrowBody::Block(_)) && whole && is_brief(second) {
            return Some(Side::First);
        }
    }
    let (last, others) = args.split_last()?;
    if !opens(last, false) || others.last().is_some_and(|e| same_kind(e, last)) {
        return None;
    }
    if let Expr::Array(items) = last {
        let after_arrow = matches!(others, [Expr::Arrow { .. }]);
        if !others.is_empty() && (after_arrow || is_numbers(items)) {
            return None;
        }
    }
    Some(Side::Last)
}

fn same_kind(a: &Expr<'_>, b: &Expr<'_>) -> bool {
    std::mem::discriminant(a) == std::mem::discriminant(b)
}

/// Whether the expression opens a bracket it can break in: `{`, `[` or a function. `nested` for the body of an
/// arrow in one.
fn opens(e: &Expr<'_>, nested: bool) -> bool {
    match e {
        Expr::Object { props, .. } => !props.is_empty(),
        Expr::Array(items) => !items.is_empty(),
        Expr::As { value, .. } => opens(value, false),
        Expr::Arrow { sig, body, .. } => {
            let named = sig.result.as_ref().is_some_and(|t| matches!(t, Type::Generic { .. }) || is_named(t));
            let body_opens = match &**body {
                ArrowBody::Block(_) => true,
                ArrowBody::Expr(Expr::Object { .. } | Expr::Array(_)) => true,
                ArrowBody::Expr(e @ Expr::Arrow { .. }) => opens(e, true),
                ArrowBody::Expr(Expr::Call { .. } | Expr::Cond { .. }) => !nested,
                ArrowBody::Expr(_) => false,
            };
            body_opens && (!named || matches!(&**body, ArrowBody::Block(stmts) if !stmts.is_empty()))
        }
        _ => false,
    }
}

/// An argument that is short beside a function.
fn is_brief(e: &Expr<'_>) -> bool {
    match e {
        Expr::Binary { left, right, .. } => is_simple(left, 0) && is_simple(right, 0),
        Expr::As { value, ty } => is_plain(ty) && is_simple(value, 0),
        Expr::Call { args, .. } => args.is_empty() || (args.len() == 1 && is_simple(e, 0)),
        _ => is_simple(e, 0),
    }
}

/// An argument that reads as one thing: names, literals, and calls and lists of them, two levels deep at most.
pub fn is_simple(e: &Expr<'_>, depth: usize) -> bool {
    if depth >= 2 {
        return false;
    }
    match e {
        Expr::Atom(..) => true,
        Expr::Template(pieces) => pieces.iter().all(|p| match p {
            Piece::Raw(text) => !text.contains('\n'),
            Piece::Show(e) => is_simple(e, depth + 1),
        }),
        Expr::Object { props, .. } => props.iter().all(|p| match p {
            Prop::Short(_) => true,
            Prop::Pair { value, .. } => is_simple(value, depth + 1),
            Prop::Spread(_) => false,
        }),
        Expr::Array(items) => items.iter().all(|e| is_simple(e, depth + 1)),
        Expr::Unary { arg, .. } => is_simple(arg, depth),
        Expr::Field { object, .. } => is_simple(object, depth),
        Expr::Index { object, index } => is_simple(object, depth) && is_simple(index, depth),
        Expr::Call { callee, args, .. } | Expr::New { callee, args, .. } => {
            is_simple(callee, depth) && args.len() + depth <= 2 && args.iter().all(|e| is_simple(e, depth + 1))
        }
        _ => false,
    }
}

/// The arguments with the one at `side` broken inside when they do not fit; all broken out when that is not
/// enough.
fn hug(args: &[Expr<'_>], side: Side) -> Doc {
    let at = if side == Side::First { 0 } else { args.len() - 1 };
    let arrow = Arrow::of(&args[at]);
    let docs: Vec<Doc> = args
        .iter()
        .enumerate()
        .map(|(i, e)| match &arrow {
            Some(a) if i == at => a.doc(Place::Argument),
            _ => expr(e, Place::Argument),
        })
        .collect();
    let all_broken = broken_out(&docs, true);
    if docs.iter().enumerate().any(|(i, d)| i != at && d.will_break()) {
        return all_broken;
    }
    let hugged = match &arrow {
        None => docs[at].clone(),
        Some(a) => match a.hugged(side == Side::Last) {
            Some(d) => d,
            // A signature that breaks takes every argument with it.
            None => return all_broken,
        },
    };
    let row = |grouped: Doc| {
        let one = |(i, d): (usize, &Doc)| if i == at { grouped.clone() } else { d.clone() };
        parens(join(docs.iter().enumerate().map(one), seq([",".into(), line(Line::Space)])))
    };
    let middle = row(group_if(hugged.clone(), true));
    if docs[at].will_break() {
        seq([expand_parent(), best(vec![middle, all_broken])])
    } else {
        best(vec![row(hugged), middle, all_broken])
    }
}

// ---- arrow functions ---------------------------------------------------------------------------------

/// An arrow function with its body laid out: `(a) => (b) => body` is one, of two signatures.
pub struct Arrow<'a, 't> {
    sigs: Vec<&'a Signature<'t>>,
    body: Doc,
    /// The body opens on the line of the last `=>`.
    opens: bool,
    /// The body is `a ? b : c`: where it goes on a line of its own, a column stays free behind the `=>`.
    asks: bool,
    /// It stands on lines of its own between the parentheses it is called by.
    shown: bool,
}

impl<'a, 't> Arrow<'a, 't> {
    pub fn of(e: &'a Expr<'t>) -> Option<Arrow<'a, 't>> {
        let Expr::Arrow { sig, body, shown } = e else { return None };
        let mut sigs = vec![&**sig];
        let mut body = &**body;
        while let ArrowBody::Expr(Expr::Arrow { sig, body: inner, .. }) = body {
            sigs.push(sig);
            body = inner;
        }
        let (doc, opens) = match body {
            ArrowBody::Block(stmts) => (stmt::block(stmts), true),
            ArrowBody::Expr(e) => {
                let doc = expr(e, Place::ArrowBody);
                let doc = match doc.guarded() {
                    Some(guarded) => guarded,
                    None if matches!(e, Expr::Cond { .. }) => {
                        seq([if_broken(nil(), "(".into()), doc, if_broken(nil(), ")".into())])
                    }
                    None => doc,
                };
                (doc, matches!(e, Expr::Object { .. } | Expr::Array(_)))
            }
        };
        let asks = matches!(body, ArrowBody::Expr(Expr::Cond { .. }));
        Some(Arrow { sigs, body: doc, opens, asks, shown: *shown })
    }

    /// Where no list of arguments decides its layout.
    pub fn doc(&self, place: Place<'_>) -> Doc {
        if let [sig] = self.sigs[..] {
            let doc = self.single(signature(sig), nil());
            return if self.shown { group(soft_block(doc)) } else { doc };
        }
        let called = matches!(place, Place::Callee { .. });
        let indented = called || matches!(place, Place::Value | Place::Assigned { .. } | Place::Pair);
        let mut docs = Vec::new();
        for (i, sig) in self.sigs.iter().enumerate() {
            let sig = if i == 0 { signature(sig) } else { seq([line(Line::Space), signature(sig)]) };
            docs.push(if i == 0 || indented { sig } else { indent(sig) });
        }
        let sigs = group_if(join(docs, " =>".into()), self.breaks_signatures());
        let sigs = if indented { indent(seq([line(Line::Soft), sigs])) } else { sigs };
        // Called at once, `((a) => (b) => body)(x)`, it stands between its parentheses.
        let sigs = if called && !self.opens { seq([expand_parent(), sigs]) } else { sigs };
        let end = if called { line(Line::Hard) } else { nil() };
        group(hang(sigs, seq([" =>".into(), self.tail()]), end))
    }

    /// As the argument on the line of its `(`; nothing when its signature cannot stay on one line.
    fn hugged(&self, last: bool) -> Option<Doc> {
        let sigs: Vec<Doc> = self.sigs.iter().map(|sig| signature(sig).flat()).collect();
        if sigs.iter().any(Doc::will_break) {
            return None;
        }
        let end = if last { seq([if_broken(",".into(), nil()), line(Line::Soft)]) } else { nil() };
        if let [sig] = &sigs[..] {
            return Some(self.single(sig.clone(), end));
        }
        let head = group_if(join(sigs, " => ".into()), self.breaks_signatures());
        Some(group(seq([head, " =>".into(), group(self.tail())])))
    }

    fn single(&self, signature: Doc, end: Doc) -> Doc {
        if self.opens {
            return seq([signature, " => ".into(), self.body.clone()]);
        }
        let free = if self.asks { if_broken(free_column(), nil()) } else { nil() };
        seq([signature, " =>".into(), group(seq([free, indented_line(self.body.clone()), end]))])
    }

    /// The body after the last `=>` of several.
    fn tail(&self) -> Doc {
        if self.opens { seq([space(), self.body.clone()]) } else { indented_line(self.body.clone()) }
    }

    /// Signatures with types on both ends are read one per line.
    fn breaks_signatures(&self) -> bool {
        self.sigs.iter().any(|sig| {
            (sig.result.is_some() && !sig.params.is_empty()) || sig.params.iter().any(|p| p.default.is_some())
        })
    }
}

fn signature(sig: &Signature<'_>) -> Doc {
    group(seq([params(&sig.params), annotation_in(sig.result.as_ref(), Around::ArrowResult)]))
}
