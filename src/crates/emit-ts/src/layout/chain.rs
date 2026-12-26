//! Fields, indices and calls taken one from another: `a.b(c).d(e)` stays on a line, or breaks before each `.`
//! that starts a group ending in a call.

use super::call::{arguments, is_curried, is_simple};
use super::doc::*;
use super::expr::{Place, expr, is_held};
use super::tree::*;
use super::ty::type_args;

/// The call `e`, whose parts are the other arguments.
pub fn call(e: &Expr<'_>, callee: &Expr<'_>, types: &[Type<'_>], args: &[Expr<'_>], place: Place<'_>) -> Doc {
    let outer = outer_args(place);
    if matches!(callee, Expr::Field { .. } | Expr::Index { .. }) {
        return Chain::of(e, place).doc(is_curried(args, outer), place);
    }
    let callee_doc = expr(callee, Place::Callee { args: args.len(), held: is_held(place) });
    let doc = seq([callee_doc, type_args(types), arguments(args, outer)]);
    if matches!(callee, Expr::Call { .. }) { group(doc) } else { doc }
}

fn outer_args(place: Place<'_>) -> Option<usize> {
    if let Place::Callee { args, .. } = place { Some(args) } else { None }
}

/// A field or an index that is not called.
pub fn member(e: &Expr<'_>, place: Place<'_>) -> Doc {
    // `new a.b()`, `a.b = c` and `a.b = c.d` never break before a `.`.
    let whole = match place {
        Place::Object { whole, .. } => whole,
        Place::Class | Place::Target | Place::Assigned { name: false } => true,
        _ => false,
    };
    let inner = Place::Object { whole, held: is_held(place) };
    match e {
        Expr::Index { object, index } => seq([expr(object, inner), lookup(index)]),
        Expr::Field { object, name } => {
            let nested = matches!(place, Place::Object { .. } | Place::Index);
            let after_call = match &**object {
                Expr::Call { args, .. } => !args.is_empty() || starts_with_chain(object),
                _ => starts_with_chain(object),
            };
            let value = matches!(place, Place::Value | Place::Default | Place::Assigned { .. });
            let stays = whole || (value && after_call) || (!nested && matches!(**object, Expr::Atom(Atom::Name, _)));
            let field = seq([".".into(), Doc::from(*name)]);
            let field = if stays { field } else { group(indent(seq([line(Line::Soft), field]))) };
            seq([expr(object, inner), field])
        }
        _ => nil(),
    }
}

/// Whether the expression starts with calls that may break one per line.
fn starts_with_chain(e: &Expr<'_>) -> bool {
    match e {
        Expr::Field { object, .. } | Expr::Index { object, .. } => starts_with_chain(object),
        Expr::Call { callee, .. } => matches!(**callee, Expr::Field { .. } | Expr::Index { .. }) && is_long(e),
        _ => false,
    }
}

/// Whether the call has more than one group after its head.
pub fn is_long(call: &Expr<'_>) -> bool {
    Chain::of(call, Place::Other).tail.len() > 1
}

/// `[index]`
fn lookup(index: &Expr<'_>) -> Doc {
    let doc = expr(index, Place::Index);
    let doc = if matches!(index, Expr::Atom(Atom::Number, _)) { doc } else { soft_block(doc) };
    group(seq(["[".into(), doc, "]".into()]))
}

/// One step of a chain.
#[derive(Clone, Copy)]
enum Link<'a, 't> {
    /// What it starts from.
    Head(&'a Expr<'t>),
    /// A call of a plain name or another head: `f(x)`.
    Start(&'a Expr<'t>, &'a [Expr<'t>]),
    Call(&'a [Type<'t>], &'a [Expr<'t>]),
    Field(&'t str),
    Index(&'a Expr<'t>),
}

impl<'a, 't> Link<'a, 't> {
    fn args(self) -> Option<&'a [Expr<'t>]> {
        if let Link::Start(_, args) | Link::Call(_, args) = self { Some(args) } else { None }
    }
    fn is_field(self) -> bool {
        matches!(self, Link::Field(_) | Link::Index(_))
    }
    /// `[0]`, which belongs to what it is taken from.
    fn is_element(self) -> bool {
        matches!(self, Link::Index(Expr::Atom(Atom::Number, _)))
    }
}

struct Chain<'a, 't> {
    head: Vec<Link<'a, 't>>,
    /// Each a `.name` or more of them, then the calls of the last.
    tail: Vec<Vec<Link<'a, 't>>>,
}

impl<'a, 't> Chain<'a, 't> {
    fn of(call: &'a Expr<'t>, place: Place<'_>) -> Chain<'a, 't> {
        let mut head = links(call);
        let rest = head.split_off(head_len(&head));
        let mut tail: Vec<Vec<Link<'a, 't>>> = Vec::new();
        let mut called = true;
        for link in rest {
            // A field after a call starts a group; anything else goes on with the last one.
            let starts = tail.is_empty() || (called && link.is_field() && !link.is_element());
            called = link.args().is_some() || (called && !starts);
            if starts {
                tail.push(vec![link]);
            } else if let Some(group) = tail.last_mut() {
                group.push(link);
            }
        }
        if joins_head(&head, tail.first(), place) {
            head.extend(tail.remove(0));
        }
        Chain { head, tail }
    }

    fn doc(&self, curried: bool, place: Place<'_>) -> Doc {
        let all: Vec<Link<'_, '_>> = self.head.iter().chain(self.tail.iter().flatten()).copied().collect();
        let mut docs = link_docs(&all, place).into_iter();
        let head = seq(docs.by_ref().take(self.head.len()).collect::<Vec<_>>());
        let tail: Vec<Doc> = self.tail.iter().map(|g| seq(docs.by_ref().take(g.len()).collect::<Vec<_>>())).collect();
        let row = seq([head.clone(), seq(tail.iter().cloned())]);
        let (last, before) = match tail.split_last() {
            Some((last, before)) if !before.is_empty() => (last, before),
            _ => return if curried { row } else { group(row) },
        };
        let lines = tail.iter().map(|d| seq([line(Line::Hard), d.clone()]));
        let column = seq([head.clone(), indent(group(seq(lines)))]);
        let ends_broken = last.will_break() && all.last().is_some_and(|l| l.args().is_some());
        if self.is_dense(&all, ends_broken) || head.will_break() || before.iter().any(Doc::will_break) {
            return group(column);
        }
        let expand = if last.will_break() { expand_parent() } else { nil() };
        seq([expand, best(vec![row, column])])
    }

    /// Whether the calls are too many or too large to read on one line.
    fn is_dense(&self, all: &[Link<'_, '_>], ends_broken: bool) -> bool {
        let calls: Vec<&[Expr<'_>]> = all.iter().filter_map(|l| l.args()).collect();
        let complex = calls.iter().any(|args| !args.iter().all(|e| is_simple(e, 0)));
        let before = &calls[..calls.len().saturating_sub(1)];
        let function = before.iter().any(|args| args.iter().any(|e| matches!(e, Expr::Arrow { .. })));
        (calls.len() > 2 && complex) || (ends_broken && function)
    }
}

/// The steps of the chain that ends in `e`, first to last.
fn links<'a, 't>(mut e: &'a Expr<'t>) -> Vec<Link<'a, 't>> {
    let mut out = Vec::new();
    loop {
        e = match e {
            Expr::Call { callee, types, args } => {
                if !matches!(**callee, Expr::Field { .. } | Expr::Index { .. } | Expr::Call { .. }) {
                    out.push(Link::Start(e, args));
                    break;
                }
                out.push(Link::Call(types, args));
                callee
            }
            Expr::Field { object, name } => {
                out.push(Link::Field(name));
                object
            }
            Expr::Index { object, index } => {
                out.push(Link::Index(index));
                object
            }
            _ => {
                out.push(Link::Head(e));
                break;
            }
        };
    }
    out.reverse();
    out
}

fn link_docs(links: &[Link<'_, '_>], place: Place<'_>) -> Vec<Doc> {
    let held = is_held(place);
    links
        .iter()
        .enumerate()
        .map(|(i, link)| {
            let outer = match links.get(i + 1) {
                None => outer_args(place),
                Some(Link::Call(_, args)) => Some(args.len()),
                Some(_) => None,
            };
            match *link {
                Link::Head(e) => expr(e, Place::Object { whole: false, held }),
                Link::Start(e, _) => expr(
                    e,
                    match outer {
                        Some(args) => Place::Callee { args, held },
                        None => Place::Object { whole: false, held },
                    },
                ),
                Link::Call(types, args) => seq([type_args(types), arguments(args, outer)]),
                Link::Field(name) => seq([".".into(), Doc::from(name)]),
                Link::Index(index) => lookup(index),
            }
        })
        .collect()
}

/// How many steps the head takes: what the chain starts from with the calls and `[0]`s right after it, and, when
/// it does not start with a call, the fields before the last one of the first row of fields.
fn head_len(links: &[Link<'_, '_>]) -> usize {
    let taken = |l: &Link<'_, '_>| matches!(l, Link::Call(..)) || l.is_element();
    let start = 1 + links[1..].iter().take_while(|l| taken(l)).count();
    if matches!(links.first(), Some(Link::Start(..))) {
        return start;
    }
    let rest = &links[start..];
    let is_last = |i: usize| !(rest[i].is_field() && rest.get(i + 1).is_some_and(|l| l.is_field()));
    start + (0..rest.len()).find(|i| is_last(*i)).unwrap_or(rest.len())
}

/// Whether the first group stays on the line of the head: after `this`, a class, a one-letter name.
fn joins_head(head: &[Link<'_, '_>], first: Option<&Vec<Link<'_, '_>>>, place: Place<'_>) -> bool {
    let Some(first) = first.and_then(|g| g.first()) else { return false };
    let indexed = matches!(first, Link::Index(_));
    match head {
        [Link::Head(Expr::Atom(Atom::This, _))] => true,
        [Link::Head(Expr::Atom(Atom::Name, name))] => {
            indexed || is_class(name) || (place == Place::Statement && name.len() <= super::print::INDENT)
        }
        [_, .., Link::Field(name)] => indexed || is_class(name),
        _ => false,
    }
}

/// A name by which classes and factories go: `Board`, `_`, `$`.
fn is_class(name: &str) -> bool {
    match name.chars().next() {
        Some('_' | '$') => name.chars().all(|c| matches!(c, '_' | '$')),
        Some(c) => c.is_uppercase(),
        None => false,
    }
}
