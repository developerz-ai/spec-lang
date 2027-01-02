//! What the texts of two versions of a declaration say, before anybody has asked either.

use super::more::with_edits;
use super::parts::{asserts, typed};
use super::short::both;
use super::weaker::{Finder, on_a_line, quoted};
use crate::diff::{Named, Which, promised_less, slots};
use spec_lang_engine::display::show_ty;
use spec_lang_ident::Clause;
use spec_lang_ir::visit::{exprs_of, walk_expr};
use spec_lang_ir::{DeclRef, Expr, ExprKind, NameTarget, Program, TypeDef, is_refined};
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{Decl, Note, Tail};
use spec_lang_testing::checks_of;
use std::collections::BTreeSet;

/// What a note that guarantees something means where it is another one, or new.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Holds {
    /// It refuses, and runs show what.
    Refuses,
    /// It promises, and a promise less is seen in no run.
    Promises,
    /// It lets something be that was not: one that is new is weaker, and one that is gone is not.
    Allows,
}

/// Those notes, but `@cases`.
const NOTES: [(&str, Holds); 12] = [
    ("access", Holds::Refuses),
    ("guard", Holds::Refuses),
    ("pre", Holds::Refuses),
    ("edge", Holds::Allows),
    ("assume", Holds::Allows),
    ("post", Holds::Promises),
    ("within", Holds::Promises),
    ("alloc", Holds::Promises),
    ("idempotent", Holds::Promises),
    ("pii", Holds::Promises),
    ("secret", Holds::Promises),
    ("tenant", Holds::Promises),
];

/// The other notes that something here reads: runs, the checks themselves, or a comparison of what the program does.
const READ: [&str; 5] = ["cases", "fails", "given", "uses", "why"];

/// What the texts of a declaration say, before anybody has asked it.
#[derive(Default)]
pub(super) struct Texts {
    /// Weaker, whatever runs show.
    pub(super) less: Vec<String>,
    /// Another one, and runs show which way.
    pub(super) other: Vec<String>,
    /// What a type or a state may hold is another one, both of them: runs show which way.
    pub(super) claim: Option<String>,
    /// It takes something that nothing took before.
    pub(super) more: Vec<String>,
    /// What it asked of a parameter that it has no more.
    pub(super) gone: Vec<String>,
}

/// A clause with its text on one line.
type Read = (Clause, String);

/// A declaration in the template of a kind.
struct Part {
    /// `rule up`.
    name: String,
    /// What it guarantees: its notes; a law and a test whole.
    says: Vec<String>,
}

impl Finder<'_> {
    /// What the texts of two say: the clauses of their notes, the types and labels of what they take and hold, a body that
    /// nothing here runs, a template.
    pub(super) fn texts(&self, refs: [DeclRef; 2]) -> Texts {
        let mut out = Texts::default();
        let is_less = self.refuses_less(refs);
        self.clauses(refs, is_less, &mut out);
        out.less.extend(if is_less { self.asserts_gone(refs) } else { Vec::new() });
        out.less.extend(promised_less(&self.pairs, refs));
        let [p, q] = [self.pairs.program(Which::Old), self.pairs.program(Which::New)];
        let (less, now) = (self.claims_less(refs), typed(q, refs[1]));
        let is_param = !matches!(refs[1], DeclRef::Type(_) | DeclRef::State(_));
        let iface = |which: Which, d: DeclRef| self.entry(which, d).map(|e| e.iface);
        // Parameters whose types are only called otherwise are the same.
        let is_alike = is_param && iface(Which::Old, refs[0]) == iface(Which::New, refs[1]);
        for (name, was) in typed(p, refs[0]).into_iter().filter(|_| !is_alike) {
            let Some((_, now)) = now.iter().find(|(x, _)| *x == name) else {
                if is_param && is_refined(p, was) && now.len() < typed(p, refs[0]).len() {
                    out.gone.push(format!("parameter `{name}` is gone, which was {}", show_ty(p, was)));
                }
                continue;
            };
            let [old, new] = [show_ty(p, was), show_ty(q, now)];
            if old == new || !(is_param || is_refined(p, was)) {
                continue;
            }
            let [old, new] = both([&old, &new]);
            let of = match (is_param, name.is_empty()) {
                (true, _) => format!("parameter `{name}`"),
                (false, true) => "it".into(),
                (false, false) => format!("`{name}`"),
            };
            let what = format!("{of} is {new}, it was {old}");
            if is_less || less.contains(&name) {
                out.less.push(what);
            } else if name.is_empty() {
                out.claim = Some(what);
            } else {
                out.other.push(what);
            }
        }
        // A name that leads elsewhere now is told by both, for the text shows neither.
        let [a, b] = [(p, refs[0]), (q, refs[1])].map(|(p, d)| p.info(d).span);
        if out.less.is_empty() && out.other.is_empty() && on_a_line(p.snippet(a)) == on_a_line(q.snippet(b)) {
            out.other.extend(self.elsewhere(a, b).map(|names| leads(&names)));
        }
        let now = slots(q, refs[1]);
        for was in slots(p, refs[0]) {
            let Some(now) = now.iter().find(|x| x.name == was.name) else { continue };
            let gone = was.labels.iter().filter(|label| !now.labels.contains(label));
            out.less.extend(gone.map(|label| format!("`{label}` of `{}` is gone or another", was.name)));
        }
        let foreign = |p: &Program, d: DeclRef| match d {
            DeclRef::Fn(f) => p.func(f).body.foreign().map(ToString::to_string),
            DeclRef::Rule(r) => p.rule(r).body.foreign().map(ToString::to_string),
            _ => None,
        };
        if let (None, Some(body)) = (foreign(p, refs[0]), foreign(q, refs[1])) {
            out.less.push(format!("its body is `{body}` now: no check here runs it"));
        }
        if let (DeclRef::Type(x), DeclRef::Type(y)) = (refs[0], refs[1])
            && let (TypeDef::Sum(all), TypeDef::Sum(left)) = (&p.ty(x).def, &q.ty(y).def)
        {
            let gone = all.iter().filter(|v| !left.iter().any(|w| w.name == v.name));
            out.less.extend(gone.map(|v| format!("`{}` is in it no more", v.name)));
        }
        match refs[1] {
            DeclRef::Pretend(_) | DeclRef::Handler(_) => {
                out.less.push("it answers in tests, and says something else now".into());
            }
            DeclRef::Kind(_) => {
                let new = parts(q, refs[1]);
                for part in parts(p, refs[0]) {
                    let now = new.iter().find(|x| x.name == part.name);
                    let gone = part.says.iter().filter(|text| now.is_none_or(|x| !x.says.contains(text)));
                    out.less.extend(gone.map(|text| format!("`{text}` of its `{}` is gone or another", part.name)));
                }
            }
            _ => {}
        }
        out
    }

    /// `is_less`: they ask for less of a call.
    fn clauses(&self, refs: [DeclRef; 2], is_less: bool, out: &mut Texts) {
        let (mut gone, mut new) = self.apart(refs, &|note| NOTES.iter().any(|(n, _)| *n == note));
        // What is asked of the caller is asked still, by the other of the two notes that refuse one.
        if !matches!(refs[1], DeclRef::State(_)) {
            let [old_ones, new_ones] = [(Which::Old, refs[0]), (Which::New, refs[1])]
                .map(|(which, d)| move |c: &Clause| refusal(self.pairs.program(which), d, c));
            gone.retain(|(c, was)| {
                let asks_it = |(x, _): &Read| {
                    let both = old_ones(c).zip(new_ones(x));
                    c.note != x.note && both.is_some_and(|(was, now)| self.is_same(was, now))
                };
                let there = new.iter().position(asks_it);
                let now = there.map(|i| new.remove(i));
                let moved = |(x, now): &Read| format!("{} is {} now", quoted(&c.note, was), quoted(&x.note, now));
                out.other.extend(now.iter().map(moved));
                now.is_none()
            });
        }
        let has_left = |note: &str| {
            let q = self.pairs.program(Which::New);
            self.pairs.index(Which::New).clauses(q, refs[1]).iter().any(|c| c.note == note)
        };
        let p = self.pairs.program(Which::Old);
        for (note, mut holds) in NOTES {
            // No run shows who may have a row of a state.
            if note == "access" && matches!(refs[1], DeclRef::State(_)) {
                holds = Holds::Promises;
            }
            let is_one = |(c, _): &&Read| c.note == note;
            let (gone, new): (Vec<&Read>, Vec<&Read>) =
                (gone.iter().filter(is_one).collect(), new.iter().filter(is_one).collect());
            let pairs = gone.len().min(new.len());
            let another = gone.iter().zip(&new).map(|((c, was), (x, now))| {
                match self.elsewhere(c.span, x.span).filter(|_| was == now) {
                    Some(names) => format!("{}: {}", quoted(note, was), leads(&names)),
                    None => {
                        let [was, now] = both([was, now]);
                        format!("{} is {} now", quoted(note, &was), quoted(note, &now))
                    }
                }
            });
            if holds == Holds::Refuses && !is_less { &mut out.other } else { &mut out.less }.extend(another);
            // Time takes a move of a flow by itself, whoever does nothing.
            let (timed, gone): (Vec<&Read>, Vec<&Read>) =
                gone[pairs..].iter().partition(|(c, _)| note == "edge" && is_timed(p, refs[0], c));
            let gone_too = |all: Vec<&Read>| -> Vec<String> {
                all.into_iter().map(|(_, was)| format!("{} is gone", quoted(note, was))).collect()
            };
            out.less.extend(gone_too(timed));
            let gone = gone_too(gone);
            match holds {
                Holds::Allows if note == "assume" => {}
                // Without any edge everything goes.
                Holds::Allows if has_left(note) => out.more.extend(gone),
                _ => out.less.extend(gone),
            }
            let new = new[pairs..].iter().map(|(_, now)| format!("{} is new", quoted(note, now)));
            match holds {
                Holds::Allows => out.less.extend(new),
                Holds::Promises if note != "access" => {}
                _ => out.more.extend(new),
            }
        }
    }

    /// The clauses that only one of two declarations has, of the notes that `wanted` picks: those of before, and those
    /// of now.
    pub(super) fn apart(&self, [a, b]: [DeclRef; 2], wanted: &dyn Fn(&str) -> bool) -> (Vec<Read>, Vec<Read>) {
        let of = |which: Which, d: DeclRef| {
            let p = self.pairs.program(which);
            let mut all = self.pairs.index(which).clauses(p, d);
            all.retain(|c| wanted(&c.note));
            all
        };
        let (old, new) = (of(Which::Old, a), of(Which::New, b));
        let alone = |all: &[Clause], others: &[Clause], which: Which| {
            let p = self.pairs.program(which);
            let alone = all.iter().filter(|c| !others.iter().any(|x| c.is_said_by(x)));
            alone.map(|c| (c.clone(), on_a_line(p.snippet(c.span)))).collect::<Vec<_>>()
        };
        let (mut gone, mut new) = (alone(&old, &new, Which::Old), alone(&new, &old, Which::New));
        gone.retain(|(c, _)| {
            let there = new.iter().position(|(x, _)| c.note == x.note && self.is_same(c.span, x.span));
            there.map(|i| new.remove(i)).is_none()
        });
        (gone, new)
    }

    /// The clauses that nothing here reads, a trigger or a note of a library: those of before that are gone or another, and
    /// those that are new.
    pub(super) fn unread(&self, refs: [DeclRef; 2]) -> [Vec<String>; 2] {
        let is_other = |note: &str| !READ.contains(&note) && !NOTES.iter().any(|(n, _)| *n == note);
        let (gone, new) = self.apart(refs, &is_other);
        [gone, new].map(|all| all.iter().map(|(clause, text)| quoted(&clause.note, text)).collect())
    }

    /// Whoever speaks of a set of rules speaks of fewer when one of them is gone from it. Whether it is one.
    pub(super) fn rule_set(&mut self, is: &Named, [a, b]: [DeclRef; 2]) -> bool {
        let of = |which: Which, d: DeclRef| {
            let DeclRef::Type(t) = d else { return None };
            let TypeDef::Rules(set) = &self.pairs.program(which).ty(t).def else { return None };
            Some(self.names_of(which, set))
        };
        let (Some(was), Some(now)) = (of(Which::Old, a), of(Which::New, b)) else { return false };
        let what: Vec<String> = was.difference(&now).map(|name| format!("`{name}` is in it no more")).collect();
        if !what.is_empty() {
            self.at(is.clone()).what.extend(what);
        }
        true
    }

    /// Whether two `app`s say the same but for what they open, which [`Finder::does_more`] names.
    pub(super) fn opens_others(&self, [a, b]: [DeclRef; 2]) -> bool {
        let of = |which: Which, d: DeclRef| {
            let (p, DeclRef::App(app)) = (self.pairs.program(which), d) else { return None };
            let opened = self.opened(which, app);
            let names: BTreeSet<String> = opened.iter().flat_map(|name| name.split('.')).map(str::to_string).collect();
            let text = on_a_line(p.snippet(p.info(d).span));
            let words = text.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '"')).map(str::to_string);
            Some((opened, words.filter(|word| !word.is_empty() && !names.contains(word)).collect::<Vec<_>>()))
        };
        let (was, now) = (of(Which::Old, a), of(Which::New, b));
        was.zip(now)
            .is_some_and(|((opened, words), (opened_now, words_now))| opened != opened_now && words == words_now)
    }

    /// What a declaration of the old program guarantees by itself: its notes, its table, and what a type claims of its
    /// values.
    pub(super) fn held(&self, d: DeclRef) -> Vec<String> {
        let p = self.pairs.program(Which::Old);
        let clauses = self.pairs.index(Which::Old).clauses(p, d).into_iter();
        let is_one = |c: &Clause| c.note != "assume" && NOTES.iter().any(|(note, _)| *note == c.note);
        let mut out: Vec<String> =
            clauses.filter(is_one).map(|c| quoted(&c.note, &on_a_line(p.snippet(c.span)))).collect();
        if let DeclRef::Type(t) = d {
            let claims = match &p.ty(t).def {
                TypeDef::Alias(ty) => is_refined(p, ty),
                TypeDef::Record(fields) => fields.iter().any(|f| is_refined(p, &f.ty)),
                TypeDef::Sum(variants) => variants.iter().flat_map(|v| &v.fields).any(|f| is_refined(p, &f.ty)),
                TypeDef::Rules(_) => false,
            };
            out.extend(claims.then(|| format!("what it claims, `{}`", said(p, d))));
        }
        match checks_of(p, d).len() {
            0 => {}
            1 => out.push("a row of `@cases`".into()),
            n => out.push(format!("{n} rows of `@cases`")),
        }
        out
    }

    /// In how many places a `fn` or a rule stops whoever calls it: a `fail`, or an `assert` in the body.
    pub(super) fn stops(&self, which: Which, d: DeclRef) -> usize {
        let p = self.pairs.program(which);
        let mut stops = asserts(p, d).len();
        for e in exprs_of(p, d) {
            walk_expr(p, e, &mut |e| stops += usize::from(matches!(e.kind, ExprKind::Fail(_))));
        }
        stops
    }

    /// The `assert`s of a body that the other one has not, in words.
    fn asserts_gone(&self, [a, b]: [DeclRef; 2]) -> Vec<String> {
        let text = |which: Which, e: &Expr| on_a_line(self.pairs.program(which).snippet(e.span));
        let mut new = asserts(self.pairs.program(Which::New), b);
        let mut gone = asserts(self.pairs.program(Which::Old), a);
        gone.retain(|was| {
            let there = new.iter().position(|now| self.is_same(was.span, now.span));
            there.map(|i| new.remove(i)).is_none()
        });
        let mut new = new.into_iter();
        let how = |was: &Expr| match new.next().map(|now| both([&text(Which::Old, was), &text(Which::New, now)])) {
            Some([was, now]) => format!("`assert {was}` is `assert {now}` now"),
            None => format!("`assert {}` is gone", text(Which::Old, was)),
        };
        gone.into_iter().map(how).collect()
    }

    /// Whether two declarations of one name read the same but for the notes before them.
    pub(super) fn is_same_but_for_notes(&self, [a, b]: [DeclRef; 2]) -> bool {
        let from_name = |which: Which, d: DeclRef| {
            let info = self.pairs.program(which).info(d);
            Span { lo: info.name_span.lo, ..info.span }
        };
        self.is_same(from_name(Which::Old, a), from_name(Which::New, b))
    }

    /// Whether two are the same but for what they call their own parameters and locals.
    pub(super) fn is_same_but_for_locals(&self, [a, b]: [DeclRef; 2]) -> bool {
        let numbered = |which: Which, d: DeclRef| {
            let (p, mut bound) = (self.pairs.program(which), Vec::new());
            let span = p.info(d).span;
            let locals = p.names_in(span).filter_map(|n| match n.to {
                NameTarget::Local(at) => Some((n.span, at)),
                _ => None,
            });
            let numbers: Vec<(Span, String)> = locals
                .map(|(here, at)| {
                    let known = bound.iter().position(|x| *x == at);
                    let number = known.unwrap_or(bound.len());
                    bound.extend(known.is_none().then_some(at));
                    (here, format!("#{number}"))
                })
                .collect();
            (span, on_a_line(&with_edits(p, span, numbers.iter())))
        };
        let ((was, old), (is, new)) = (numbered(Which::Old, a), numbered(Which::New, b));
        old == new && self.elsewhere(was, is).is_none()
    }
}

/// The condition of an `@access` or a `@guard`, without the error behind its `else`.
fn refusal(p: &Program, d: DeclRef, clause: &Clause) -> Option<Span> {
    let all = match d {
        DeclRef::Fn(f) => [&p.func(f).access[..], &[]],
        DeclRef::Rule(r) => [&p.rule(r).access[..], &p.rule(r).guards[..]],
        _ => return None,
    };
    let at = clause.span;
    all.into_iter().flatten().find(|g| at.lo <= g.span.lo && g.span.hi <= at.hi).map(|g| g.cond.span)
}

/// Whether an `@edge` is one that time takes, `after: 1d`.
fn is_timed(p: &Program, d: DeclRef, edge: &Clause) -> bool {
    let DeclRef::Flow(f) = d else { return false };
    let is_it = |at: Span| at.file == edge.span.file && at.lo < edge.span.hi && edge.span.lo < at.hi;
    p.flow(f).edges.iter().any(|e| e.after.is_some() && is_it(e.span))
}

/// The same words, and one of them is another name.
fn leads([was, now]: &[String; 2]) -> String {
    format!("it reads as it did, and `{now}` is meant now where it was `{was}`")
}

fn parts(p: &Program, kind: DeclRef) -> Vec<Part> {
    let Some(Tail::Children(all)) = p.ast_of(kind).map(|tree| &tree.tail) else { return Vec::new() };
    let part = |tree: &Decl| {
        let word = tree.kind.dotted();
        let is_held = |note: &&Note| {
            let name = note.path.dotted();
            ["cases", "given"].contains(&name.as_str()) || NOTES.iter().any(|(of, _)| *of == name)
        };
        let mut says: Vec<String> =
            tree.notes.iter().filter(is_held).map(|note| on_a_line(p.snippet(note.span))).collect();
        if ["law", "test"].contains(&word.as_str()) {
            says.push(on_a_line(p.snippet(Span { lo: tree.kind.span.lo, ..tree.span })));
        }
        Part { name: format!("{word} {}", tree.name.name), says }
    };
    all.iter().map(part).collect()
}

/// A declaration from its name on, on one line.
pub(super) fn said(p: &Program, d: DeclRef) -> String {
    let info = p.info(d);
    on_a_line(p.snippet(Span { lo: info.name_span.lo, ..info.span }))
}
