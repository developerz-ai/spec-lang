//! What is said of a row that goes too far, and the edit that leaves the rows of others out.

use super::Group;
use super::body::Walk;
use super::caller::{Theirs, said};
use super::flow::{Flow, Items, Whose, Why};
use super::place::Sink;
use super::term::Term;
use spec_lang_diag::{Diag, Edit};
use spec_lang_ir::{BinOp, DeclRef, Expr, ExprKind, Guard, LambdaBody, Program, StateId, TypeDef, TypeId};
use spec_lang_syntax::Span;

/// Where the source can leave rows out of a collection.
#[derive(Clone, Debug)]
pub(super) struct Mend {
    decl: DeclRef,
    from: StateId,
    ty: TypeId,
    items: Items,
    /// Where text goes, and what a filter there calls an item; `None` where there is no filter yet.
    at: Span,
    asks: Option<Asks>,
}

#[derive(Clone, Debug)]
struct Asks {
    item: String,
    /// What it asks needs brackets behind an `and`.
    is_loose: bool,
    end: Span,
}

impl Mend {
    pub(super) fn behind(decl: DeclRef, from: StateId, ty: TypeId, items: Items, at: Span) -> Mend {
        Mend { decl, from, ty, items, at: Span { lo: at.hi, ..at }, asks: None }
    }

    /// The same behind `at`, which gives `items`.
    pub(super) fn of(&self, items: Items, at: Span) -> Mend {
        Mend { items, at: Span { lo: at.hi, ..at }, ..self.clone() }
    }

    /// The same where a filter asks `p` already.
    pub(super) fn asked(&self, p: &Expr, prog: &Program) -> Mend {
        let ExprKind::Lambda(l) = &p.kind else { return self.clone() };
        let l = prog.lambda(*l);
        let (LambdaBody::Expr(body), [item]) = (&l.body, l.params.as_slice()) else { return self.clone() };
        let is_loose = matches!(&body.kind, ExprKind::Binary(BinOp::Or | BinOp::Implies, ..));
        let at = Span { hi: body.span.lo, ..body.span };
        let end = Span { lo: body.span.hi, ..body.span };
        Mend { at, asks: Some(Asks { item: item.to_string(), is_loose, end }), ..self.clone() }
    }
}

impl<'p> Walk<'_, 'p> {
    /// Rows of others are told to whoever called, by `what`.
    pub(super) fn leaked(&mut self, wrong: &Flow, at: Span, what: &str) {
        let Some((group, whose, why)) = self.first_of(wrong) else { return };
        let (p, answers) = (self.pass.p, self.pass.answers.get(&self.decl).cloned());
        let theirs = answers.as_ref().and_then(|a| a.theirs(group));
        if let Some(Theirs::Unsaid(found)) = theirs {
            return self.unsaid(group, found);
        }
        let cause = (group, whose.clone());
        if *whose != Whose::Any && self.said.contains(&cause) {
            return;
        }
        let (row, name) = (&p.ty(why.ty).info.name, &p.info(self.decl).name);
        let to = if theirs.is_some() { "`by`" } else { "somebody nobody knows" };
        let which = match (whose, theirs) {
            (_, None) => format!("rows of `{row}`"),
            (Whose::Any, _) => format!("rows of any `{row}`"),
            _ => format!("a row of `{row}` that is not known to be theirs"),
        };
        let d = Diag::error("E-LABEL-FLOW", at, format!("`{name}` tells {to} of {which}, by {what}"));
        let mut d = self.with_path(d, why);
        if let Some(theirs) = theirs
            && let Some((does, edits)) = self.left_out(whose, why, theirs)
        {
            if self.offered.contains(&edits) {
                return;
            }
            self.offered.push(edits.clone());
            // A filter asks it of each row, so that it gave no answer would say that there is one.
            let is_filter = why.mend.is_some() && self.one_row(whose).is_none();
            let stays_out = match theirs {
                Theirs::In(says) if is_filter => self.may_stay_out(says),
                _ => None,
            };
            d = match stays_out {
                Some((name, call)) => d.with_note(format!(
                    "`{name}` is not known to give an answer each time: ask it before the rows, `let found = {call};`, and \
                     leave out what is not in `found`"
                )),
                None => d.with_alternative(does, edits),
            };
        }
        self.said.push(cause);
        self.report(d);
    }

    /// The rows of `wrong` that are spoken of: the same ones wherever in the text each declaration stands.
    fn first_of<'f>(&self, wrong: &'f Flow) -> Option<(Group, &'f Whose, &'f Why)> {
        let by_name = &self.pass.by_name;
        wrong.rows().min_by_key(|(group, whose, _)| {
            let whose = match whose {
                Whose::Any => (0, None),
                Whose::One(t) => (1, Some(t.place(by_name))),
                Whose::In(t) => (2, Some(t.place(by_name))),
            };
            (*group, whose)
        })
    }

    /// Rows go to a place that does not say so.
    pub(super) fn misplaced(&mut self, wrong: &Flow, sink: &Sink, at: Span, what: &str) {
        let Some((_, whose, why)) = self.first_of(wrong) else { return };
        // That the row there is not known to be the caller's was said.
        if let Sink::Tenant(of, Some(t)) = sink
            && self.said.contains(&(*of, self.stand.facts.whose(t)))
        {
            return;
        }
        let row = &self.pass.p.ty(why.ty).info.name;
        let which = if *whose == Whose::Any { format!("rows of any `{row}`") } else { format!("a row of `{row}`") };
        let where_to = match sink {
            Sink::Tenant(..) => "which is not known to be of the same",
            Sink::Place(_) => "which does not say whose it is",
        };
        let d = Diag::error("E-LABEL-FLOW", at, format!("what is made of {which} goes to {what}, {where_to}"));
        let d = self.with_path(d, why);
        self.report(d);
    }

    fn with_path(&self, mut d: Diag, why: &Why) -> Diag {
        for (at, how) in self.pass.steps.to(why.path) {
            d = d.with_note(format!("{how} ({})", self.pass.p.location(at)));
        }
        d
    }

    fn report(&mut self, d: Diag) {
        let d = d.with_decl(self.pass.p.qualified(self.pass.p.info(self.decl)));
        // The body of a loop is read more than once, and what is wrong at a place is mended there.
        if self.pass.errors.iter().all(|e| (e.span, e.code) != (d.span, d.code)) {
            self.pass.errors.push(d);
        }
    }

    /// Whose rows a caller may have is a question: nothing answers it, or `found` do.
    fn unsaid(&mut self, group: super::Group, found: &[Term]) {
        let p = self.pass.p;
        let of = &self.pass.groups[group];
        let d = p.ty(of.ty);
        let Some(note) = d.tenant else { return };
        let TypeDef::Record(fields) = &d.def else { return };
        let field = &fields[note.field as usize];
        let (row, name) = (&d.info.name, &p.info(self.decl).name);
        let what = format!("whose rows of `{row}` the caller of `{name}` may have: nothing says it");
        let several = format!("whose rows of `{row}` the caller of `{name}` may have: more than one place says it");
        let what = if found.len() > 1 { several } else { what };
        let mut out = Diag::error("E-OPEN", note.span, what);
        let caller = self.caller().map(|t| said(p, t)).unwrap_or_default();
        let gives = said(p, &field.ty);
        for t in found {
            let Some(theirs) = self.text(t) else { continue };
            let f = format!("{}s_of", field.name);
            let decl = format!("fn {f}(by: {caller}) -> Set[{gives}] = Set({theirs});\n\n");
            let (before, end) =
                (Span { hi: d.info.span.lo, ..d.info.span }, Span { lo: note.span.hi - 1, ..note.span });
            let edits = vec![
                Edit { span: before, text: decl },
                Edit { span: Span { hi: end.lo, ..end }, text: format!(", of: {f}") },
            ];
            out = out.with_alternative(format!("those of `{theirs}`"), edits);
        }
        let form = format!(
            "a `fn` says it: `@tenant({}, of: theirs)`, with `fn theirs(by: {caller}) -> Set[{gives}]`",
            field.name
        );
        self.report(out.with_note(form));
    }

    fn caller(&self) -> Option<&'p spec_lang_ir::Ty> {
        let p = self.pass.p;
        let params = match self.decl {
            DeclRef::Fn(f) => &p.func(f).params,
            DeclRef::Rule(r) => &p.rule(r).params,
            _ => return None,
        };
        params.iter().find(|x| x.name == "by").map(|x| &x.ty)
    }

    /// The text of whose the one row is.
    fn one_row(&self, whose: &Whose) -> Option<String> {
        if let Whose::One(t) = whose { self.text(t) } else { None }
    }

    /// What leaves the rows out that are not `theirs`, and the edits that do.
    fn left_out(&self, whose: &Whose, why: &Why, theirs: &Theirs) -> Option<(String, Vec<Edit>)> {
        let p = self.pass.p;
        let is_theirs = match theirs {
            Theirs::One(t) => format!("== {}", self.text(t)?),
            Theirs::In(t) => format!("in {}", self.text(t)?),
            Theirs::Unsaid(_) => return None,
        };
        let one = self.one_row(whose);
        if let (None, Some(mend)) = (&one, &why.mend) {
            let (_, x) = *self.pass.of.get(&mend.ty)?;
            let field = self.fields_of(mend.ty).get(x as usize)?.to_string();
            let (Theirs::One(says) | Theirs::In(says)) = theirs else { return None };
            // Behind a write to it the same text says something else, and the filter would leave the rows of another.
            if mend.decl != self.decl || !p.info(self.decl).wrote(mend.at) || !self.is_as_it_was(says) {
                return None;
            }
            let item = mend.asks.as_ref().map_or("it", |a| a.item.as_str());
            let of = match mend.items {
                Items::Rows => format!("{item}.{field}"),
                Items::Keys => format!("{}[{item}].{field}", p.state(mend.from).info.name),
                Items::Entries => format!("{item}.value.{field}"),
            };
            let asks = format!("{of} {is_theirs}");
            if self.is_asked_there(mend, &asks) {
                return None;
            }
            let does = "only the rows of `by`".to_string();
            let edits = match &mend.asks {
                None => vec![Edit { span: mend.at, text: format!(".filter({asks})") }],
                Some(a) if a.is_loose => {
                    vec![Edit { span: mend.at, text: format!("{asks} and (") }, Edit { span: a.end, text: ")".into() }]
                }
                Some(_) => vec![Edit { span: mend.at, text: format!("{asks} and ") }],
            };
            return Some((does, edits));
        }
        if self.is_unasked {
            return None;
        }
        let asks = format!("{} {is_theirs}", one?);
        let (info, access): (_, &[Guard]) = match self.decl {
            DeclRef::Fn(f) => (&p.func(f).info, &p.func(f).access),
            DeclRef::Rule(r) => (&p.rule(r).info, &p.rule(r).access),
            _ => return None,
        };
        let does = format!("only where `{asks}`");
        let Some(first) = access.first() else {
            let at = Span { hi: info.span.lo, ..info.span };
            return Some((does, vec![Edit { span: at, text: format!("@access({asks})\n") }]));
        };
        let at = first.cond.span;
        // It asks that already, and it was not enough.
        if p.snippet(at).contains(&asks) {
            return None;
        }
        Some(match &first.cond.kind {
            _ if !info.wrote(at) => return None,
            ExprKind::Bool(true) => (does, vec![Edit { span: at, text: asks }]),
            ExprKind::Binary(BinOp::Or | BinOp::Implies, ..) => {
                let text = format!("{asks} and ({})", p.snippet(at));
                (does, vec![Edit { span: at, text }])
            }
            _ => (does, vec![Edit { span: Span { hi: at.lo, ..at }, text: format!("{asks} and ") }]),
        })
    }

    /// The `fn` that `t` calls and that is not known to give an answer each time, and the text of `t`.
    fn may_stay_out(&self, t: &Term) -> Option<(&'p str, String)> {
        let Term::Call(f, ..) = t else { return None };
        let known = self.pass.known.get(&DeclRef::Fn(*f))?;
        let name = self.pass.p.func(*f).info.name.as_str();
        if known.stops.is_empty() && known.ends.is_empty() { None } else { Some((name, self.text(t)?)) }
    }

    /// Whether `asks` stands in the filter there, or in the one that begins there: it was not enough.
    fn is_asked_there(&self, mend: &Mend, asks: &str) -> bool {
        let p = self.pass.p;
        match &mend.asks {
            Some(a) => p.snippet(Span { hi: a.end.lo, ..mend.at }).contains(asks),
            None => {
                let rest = p.sources.get(mend.at.file).and_then(|f| f.text.get(mend.at.lo as usize..));
                rest.is_some_and(|rest| rest.starts_with(&format!(".filter({asks}")))
            }
        }
    }

    /// Whether nothing that `t`, a term of the world as the call begins, was read from has been written since.
    fn is_as_it_was(&self, t: &Term) -> bool {
        let (log, now) = (&self.stand.log, self.now());
        let own = match t {
            Term::Row(s, ..) | Term::Whole(s, _) => log.entries_at(*s, now) == 0,
            Term::Field(of, ty, i, _) => !of.is_of_a_place() || log.field_at(*ty, *i, now) == 0,
            Term::Call(f, ..) => self.as_of(*f) == 0,
            Term::Param(_) | Term::Const(_) | Term::Local(_) | Term::Item => true,
        };
        own && t.parts().iter().all(|t| self.is_as_it_was(t))
    }

    /// `t` as this declaration would write it where a call begins. `None` where its module has no name for a part of it.
    fn text(&self, t: &Term) -> Option<String> {
        let p = self.pass.p;
        let named = |d| p.name_in(p.info(self.decl).module, d);
        Some(match t {
            Term::Param(i) => {
                let params = match self.decl {
                    DeclRef::Fn(f) => &p.func(f).params,
                    DeclRef::Rule(r) => &p.rule(r).params,
                    _ => return None,
                };
                params.get(*i as usize)?.name.to_string()
            }
            Term::Const(c) => named(DeclRef::Const(*c))?,
            Term::Row(s, 0, key) => format!("{}[{}]", named(DeclRef::State(*s))?, self.text(key)?),
            Term::Whole(s, 0) => named(DeclRef::State(*s))?,
            Term::Field(of, ty, i, 0) => format!("{}.{}", self.text(of)?, self.fields_of(*ty).get(*i as usize)?),
            Term::Call(f, 0, args) => {
                let args: Option<Vec<String>> = args.iter().map(|a| self.text(a)).collect();
                format!("{}({})", named(DeclRef::Fn(*f))?, args?.join(", "))
            }
            _ => return None,
        })
    }
}
