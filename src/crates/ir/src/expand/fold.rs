//! The names a template has for the parts of a use, and what is known when it is opened.
//!
//! | In a template | Is |
//! |---|---|
//! | `this` | the name of the use; as the name of a child, what the use declares |
//! | the data, `data` | the fields of the use, where parameters or arguments stand |
//! | `body` | what stands behind its `=` |
//! | the type parameter, `T` | the result it writes |
//! | `status.code` | the argument `code` of the use's note `@status`, a note that `@allows` the kind |
//!
//! `given(status)` and `path(this)` are known, and so is what `if`, `and`, `or`, `not`, `implies`, `==` and `!=` make of
//! known values: an `if` on one keeps the branch that counts. The fields of a use, the uses of a note on it and the names
//! a note lists are lists that are known too ([`super::list`]). That is all there is to compute. The rest of a template
//! is copied as it stands.

use super::list::label;
use super::template::{Template, UseBody, article};
use super::{CORE_KINDS, Words};
use crate::error::IrError;
use crate::ids::ModuleId;
use crate::lower::cx::R;
use crate::lower::library::form;
use crate::lower::note::{clauses, core_places, slots, written};
use crate::lower::text::{holes, note_text, quote};
use crate::native::{CheckOp, ExpandOp, Native};
use spec_lang_syntax::ast::*;
use spec_lang_syntax::{Span, parse_expr};
use std::cell::RefCell;
use std::collections::BTreeMap;

/// The kinds a template may hold: what declares something that runs, or is read.
const CHILDREN: [&str; 9] = ["type", "const", "state", "fn", "rule", "task", "law", "test", "event"];

/// One use of a kind, being opened.
pub(super) struct Opening<'a, 't> {
    words: &'a Words<'t>,
    template: &'a Template<'t>,
    /// The module of the use.
    module: ModuleId,
    of: &'t Decl,
    /// Its notes that the kind reads, by who declares the note and its name.
    notes: BTreeMap<(ModuleId, &'t str), Vec<usize>>,
    read: Vec<usize>,
    natives: RefCell<Vec<(Span, Native)>>,
    /// What the copies of a child and the questions about a list call the item they are at, innermost last.
    items: RefCell<Vec<(String, Part)>>,
}

/// What an expression of a template is once it is opened.
#[derive(Clone, Debug)]
pub(super) enum Part {
    /// Code of the program.
    Code(Expr),
    /// Known here, and as code this literal.
    Known(Known, Expr),
    /// A field of the use, by its place. As code it is its name.
    Field(usize),
    /// A note of the use, by its place among those the use has.
    Note(usize),
    /// Of any of these. There is no value of it: its items stand where parameters or arguments do.
    List(Vec<Part>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Known {
    Bool(bool),
    Text(String),
}

impl Part {
    pub(super) fn bool(value: bool, span: Span) -> Part {
        Part::Known(Known::Bool(value), Expr::new(ExprKind::Name(value.to_string()), span))
    }

    pub(super) fn text(text: &str, span: Span) -> Part {
        let quoted = quote(text);
        let raw = quoted.trim_matches('"').to_string();
        let lit = TextLit { prefix: None, raw, raw_offset: span.lo, span };
        Part::Known(Known::Text(text.to_string()), Expr::new(ExprKind::Text(lit), span))
    }
}

impl<'a, 't> Opening<'a, 't> {
    pub(super) fn new(words: &'a Words<'t>, template: &'a Template<'t>, module: ModuleId, of: &'t Decl) -> Self {
        let mut opening = Opening {
            words,
            template,
            module,
            of,
            notes: BTreeMap::new(),
            read: Vec::new(),
            natives: RefCell::default(),
            items: RefCell::default(),
        };
        for (i, n) in of.notes.iter().enumerate() {
            if let Some((by, note)) =
                words.note(module, &n.path.dotted()).filter(|_| core_places(&n.path.dotted()).is_none())
                && stands_on(note, template.name())
            {
                opening.read.push(i);
                opening.notes.entry((by, note.name.name.as_str())).or_default().push(i);
            }
        }
        opening
    }

    /// The children of the template, opened, with the notes of the use that are not the kind's on the one named `this`.
    pub(super) fn parts(self) -> R<super::Parts> {
        let mut parts: Vec<(String, Decl)> = Vec::new();
        for (child, role, decl) in self.children()? {
            // `pub type this(data); state this: Map[Int, this];`: a type and a state of one use may be called alike.
            let kinds = |d: &Decl| [d.kind.dotted(), decl.kind.dotted()];
            let alike = |d: &Decl| {
                let both = kinds(d);
                role.is_empty() && ["type", "state"].iter().all(|k| both.iter().any(|b| b == k))
            };
            if parts.iter().any(|(r, d)| *r == role && !alike(d)) {
                return Err(form(
                    child.name.span,
                    format!("two declarations of this kind are called `{}`", child.name.name),
                ));
            }
            parts.push((role, decl));
        }
        for (_, n) in self.of.notes.iter().enumerate().filter(|(i, _)| !self.read.contains(i)) {
            let name = n.path.dotted();
            let word = self.words.note(self.module, &name);
            let places: Vec<String> = match (core_places(&name), word) {
                (Some(places), _) => places.iter().map(|p| p.to_string()).collect(),
                (None, Some((_, note))) => {
                    clauses(&note.notes, "allows").filter_map(|e| Some(e.as_name()?.into())).collect()
                }
                // Whoever reads the notes of the part says that there is none.
                (None, None) => vec!["*".into()],
            };
            let fits = |d: &Decl| places.iter().any(|p| p == "*" || *p == d.kind.dotted());
            let Some((_, part)) = parts.iter_mut().find(|(role, d)| role.is_empty() && fits(d)) else {
                let kind = self.template.name();
                let what = format!("`@{name}` does not belong on {} `{kind}`", article(kind));
                let e = IrError::error("E-NOTE-PLACE", n.span, what);
                return Err(e.with_expected(places.join(", "), kind));
            };
            // What the use says of itself counts more than what its kind says of every use.
            part.notes.retain(|own| own.path.dotted() != name || name != "why");
            part.notes.push(n.clone());
        }
        Ok(super::Parts { parts, read: self.read, natives: self.natives.into_inner() })
    }

    /// Every child with its role, in the order of the template: `@each` copies one, `@when` leaves one out.
    fn children(&self) -> R<Vec<(&'t Decl, String, Decl)>> {
        let mut out = Vec::new();
        for child in self.template.children {
            let Some((name, items)) = self.each(child)? else {
                out.extend(self.child(child, "")?.map(|(role, d)| (child, role, d)));
                continue;
            };
            for (i, item) in items.iter().enumerate() {
                // `Task.unique_owner_title`: called by the item, or by its place where that has no name.
                let of = label(self, item).unwrap_or_else(|| (i + 1).to_string());
                let copy = self.at(name, item.clone(), || self.child(child, &of))?;
                out.extend(copy.map(|(role, d)| (child, role, d)));
            }
        }
        Ok(out)
    }

    /// `@each(u in unique)`: what the copies of `d` call an item, and the list.
    fn each<'d>(&self, d: &'d Decl) -> R<Option<(&'d str, Vec<Part>)>> {
        let is_each = |n: &&Note| {
            self.words.native(self.template.module, &n.path.dotted()) == Some(Native::Expand(ExpandOp::Each))
        };
        let mut all = d.notes.iter().filter(is_each);
        let Some(n) = all.next() else { return Ok(None) };
        let takes = || form(n.span, format!("`@{0}` takes an item and a list: `@{0}(f in data)`", n.path.dotted()));
        let [Arg { name: None, value, .. }] = n.args.as_deref().unwrap_or(&[]) else { return Err(takes()) };
        let ExprKind::Compare(item, rest) = &value.kind else { return Err(takes()) };
        let [(CmpOp::In, list)] = rest.as_slice() else { return Err(takes()) };
        let Some(name) = item.as_name() else { return Err(takes()) };
        self.binds(&Ident { name: name.to_string(), span: item.span })?;
        let Some(items) = self.list(list)? else {
            return Err(form(
                list.span,
                "a list that is known where a use stands: its data, a note, what a note lists",
            ));
        };
        if let Some(second) = all.next() {
            return Err(IrError::unsupported(second.span, "copies of copies"));
        }
        if d.name.name == "this" && items.len() > 1 {
            return Err(form(d.name.span, "a use declares one `this`: give the copies a name of their own"));
        }
        Ok(Some((name, items)))
    }

    /// `f` where `name` is `item`.
    pub(super) fn at<T>(&self, name: &str, item: Part, f: impl FnOnce() -> R<T>) -> R<T> {
        self.items.borrow_mut().push((name.to_string(), item));
        let out = f();
        self.items.borrow_mut().pop();
        out
    }

    pub(super) fn item(&self, name: &str) -> Option<Part> {
        self.items.borrow().iter().rev().find(|(n, _)| n == name).map(|(_, item)| item.clone())
    }

    /// A child with its role, of the copy `of`; `None` when `@when` leaves it out.
    fn child(&self, d: &Decl, of: &str) -> R<Option<(String, Decl)>> {
        let kind = d.kind.dotted();
        if !CORE_KINDS.contains(&kind.as_str()) {
            return Err(IrError::unsupported(d.kind.span, format!("the kind `{kind}` in the template of another")));
        }
        if kind == "handler" {
            return Err(IrError::unsupported(d.kind.span, "a `handler` in a template"));
        }
        if !CHILDREN.contains(&kind.as_str()) {
            let what = format!("no use of a kind stands for {} `{kind}`", article(&kind));
            return Err(form(d.kind.span, what).with_expected(CHILDREN.join(", "), kind));
        }
        if let Some(g) = d.generics.iter().flatten().next() {
            return Err(IrError::unsupported(g.span, "generic parameters in a template"));
        }
        let mut notes = Vec::new();
        for n in &d.notes {
            match self.words.native(self.template.module, &n.path.dotted()) {
                None => notes.push(self.opened_note(n)?),
                Some(Native::Expand(ExpandOp::Each)) => {}
                Some(Native::Expand(ExpandOp::When)) => {
                    let [Arg { name: None, value, .. }] = n.args.as_deref().unwrap_or(&[]) else {
                        return Err(form(n.span, format!("`@{}` takes one condition", n.path.dotted())));
                    };
                    match self.part(value)? {
                        Part::Known(Known::Bool(true), _) => {}
                        Part::Known(Known::Bool(false), _) => return Ok(None),
                        _ => return Err(form(value.span, "whether a use has this part is known where the use stands")),
                    }
                }
                Some(op) => {
                    let what =
                        format!("the note `@{}` (`foreign {} \"{}\"`)", n.path.dotted(), op.stage(), op.symbol());
                    return Err(IrError::unsupported(n.span, what));
                }
            }
        }
        let role = match (d.name.name.as_str(), of) {
            ("this", _) => String::new(),
            (name, "") => name.to_string(),
            (name, of) => format!("{name}_{of}"),
        };
        let name = if role.is_empty() { self.of.name.name.clone() } else { format!("{}.{role}", self.of.name.name) };
        let result = match &d.result {
            Some(r) => Some(ResultType { sep: r.sep, ty: self.code(&r.ty)? }),
            None => None,
        };
        let opened = Decl {
            notes,
            is_pub: d.is_pub && self.of.is_pub,
            kind: d.kind.clone(),
            name: Ident { name, span: self.of.name.span },
            generics: None,
            params: d.params.as_ref().map(|p| self.params(p)).transpose()?,
            result,
            tail: self.tail(d)?,
            span: self.of.span,
        };
        Ok(Some((role, opened)))
    }

    fn tail(&self, d: &Decl) -> R<Tail> {
        Ok(match &d.tail {
            Tail::Semi => Tail::Semi,
            Tail::Body(Body::Value(v)) => Tail::Body(Body::Value(self.value(v)?)),
            Tail::Body(Body::Foreign { .. } | Body::Machine(_)) => {
                return Err(form(d.name.span, "a part of a template has a body in this language"));
            }
            Tail::Children(_) => {
                return Err(form(d.name.span, format!("a `{}` has no parts of its own", d.kind.dotted())));
            }
        })
    }

    fn params(&self, params: &[Param]) -> R<Vec<Param>> {
        let mut out = Vec::new();
        for p in params {
            if p.ty.is_none() && self.template.data == Some(p.name.name.as_str()) {
                out.extend(self.of.params.iter().flatten().cloned());
                continue;
            }
            self.binds(&p.name)?;
            out.push(Param {
                notes: p.notes.iter().map(|n| self.opened_note(n)).collect::<R<_>>()?,
                name: p.name.clone(),
                ty: p.ty.as_ref().map(|t| self.code(t)).transpose()?,
                default: p.default.as_ref().map(|d| self.code(d)).transpose()?,
                span: p.span,
            });
        }
        Ok(out)
    }

    fn opened_note(&self, n: &Note) -> R<Note> {
        Ok(Note { args: n.args.as_ref().map(|a| self.args(a)).transpose()?, ..n.clone() })
    }

    /// A name the template gives something of its own: not one that it has for a part of the use.
    pub(super) fn binds(&self, name: &Ident) -> R<()> {
        if self.is_taken(&name.name) {
            let what = format!("`{}` is a part of the use here, so nothing else goes by that name", name.name);
            return Err(form(name.span, what));
        }
        Ok(())
    }

    fn is_taken(&self, name: &str) -> bool {
        let body = match self.template.body {
            UseBody::None => false,
            UseBody::Of => name == "body",
            UseBody::Own(own) => name == "body" || name == own,
        };
        let ours = name == "this" || body || self.template.data == Some(name);
        ours || self.note_named(name).is_some() || self.item(name).is_some()
    }

    /// The note that the template calls `name`: one that may stand on a use.
    fn note_named(&self, name: &str) -> Option<(ModuleId, &'t Decl)> {
        self.words.note(self.template.module, name).filter(|(_, note)| stands_on(note, self.template.name()))
    }

    fn code(&self, e: &Expr) -> R<Expr> {
        self.as_code(self.part(e)?, e.span)
    }

    /// `part` as code, of what stands at `at` in the template.
    pub(super) fn as_code(&self, part: Part, at: Span) -> R<Expr> {
        match part {
            Part::Code(e) | Part::Known(_, e) => Ok(e),
            Part::Field(i) => Ok(self.field_name(i, at)),
            Part::Note(_) => Err(form(at, "a note of a use is no value: `u.by` is its argument `by`")),
            Part::List(_) => Err(form(
                at,
                "the data of a use stands where parameters or arguments do: `fn cause(data)`, `this(data)`",
            )),
        }
    }

    pub(super) fn field(&self, i: usize) -> Option<&'t Param> {
        self.of.params.as_deref()?.get(i)
    }

    fn field_name(&self, i: usize, at: Span) -> Expr {
        let name = self.field(i).map(|p| p.name.clone()).unwrap_or(Ident { name: String::new(), span: at });
        Expr::new(ExprKind::Name(name.name), name.span)
    }

    fn boxed(&self, e: &Expr) -> R<Box<Expr>> {
        self.code(e).map(Box::new)
    }

    pub(super) fn part(&self, e: &Expr) -> R<Part> {
        let span = e.span;
        let kind = match &e.kind {
            ExprKind::Name(name) => return self.name(name, span),
            ExprKind::Text(t) => return self.text(t, e),
            ExprKind::Field(of, name) => {
                if let Some(known) = self.known_member(of, name)? {
                    return Ok(known);
                }
                ExprKind::Field(self.boxed(of)?, self.member(name))
            }
            ExprKind::Call(callee, args) => {
                if let Some(answer) = self.of_list(callee, args, span)? {
                    return Ok(answer);
                }
                match callee.as_name().and_then(|n| self.words.native(self.template.module, n)) {
                    Some(native) => return self.native(native, callee, args, span),
                    None => ExprKind::Call(self.boxed(callee)?, self.args(args)?),
                }
            }
            ExprKind::Cond(cond, then, els) => match self.part(cond)? {
                Part::Known(Known::Bool(holds), _) => return self.part(if holds { then } else { els }),
                Part::Code(cond) => ExprKind::Cond(Box::new(cond), self.boxed(then)?, self.boxed(els)?),
                _ => return Err(form(cond.span, "this is no condition")),
            },
            ExprKind::Unary(UnOp::Not, x) => match self.part(x)? {
                Part::Known(Known::Bool(b), _) => return Ok(Part::bool(!b, span)),
                other => ExprKind::Unary(UnOp::Not, Box::new(self.as_code(other, x.span)?)),
            },
            ExprKind::Binary(op @ (BinOp::And | BinOp::Or | BinOp::Implies), l, r) => {
                return self.connective(*op, l, r, span);
            }
            ExprKind::Compare(first, rest) => {
                let left = self.part(first)?;
                let rest = rest.iter().map(|(op, x)| Ok((*op, x.span, self.part(x)?))).collect::<R<Vec<_>>>()?;
                if let (Part::Known(a, _), [(op @ (CmpOp::Eq | CmpOp::Ne), _, Part::Known(b, _))]) = (&left, &rest[..])
                {
                    return Ok(Part::bool((a == b) == (matches!(op, CmpOp::Eq)), span));
                }
                let rest = rest.into_iter().map(|(op, at, x)| Ok((op, self.as_code(x, at)?))).collect::<R<_>>()?;
                ExprKind::Compare(Box::new(self.as_code(left, first.span)?), rest)
            }
            ExprKind::Num(_) | ExprKind::Hole(_) => e.kind.clone(),
            ExprKind::Group { args, trailing_comma } => match args.as_slice() {
                // Parentheses around one value are that value.
                [Arg { name: None, value, .. }] if !trailing_comma => return self.part(value),
                _ => ExprKind::Group { args: self.args(args)?, trailing_comma: *trailing_comma },
            },
            ExprKind::List(args) => ExprKind::List(self.args(args)?),
            ExprKind::Index(of, args) => ExprKind::Index(self.boxed(of)?, self.args(args)?),
            ExprKind::Unary(op, x) => ExprKind::Unary(*op, self.boxed(x)?),
            ExprKind::Binary(op, l, r) => ExprKind::Binary(*op, self.boxed(l)?, self.boxed(r)?),
            ExprKind::Sup(x, n) => ExprKind::Sup(self.boxed(x)?, *n),
            ExprKind::Lambda(params, body) => {
                self.lambda_binds(params)?;
                let body = match body {
                    LambdaBody::Expr(x) => LambdaBody::Expr(self.boxed(x)?),
                    LambdaBody::Block(b) => LambdaBody::Block(self.block(b)?),
                };
                ExprKind::Lambda(params.clone(), body)
            }
            ExprKind::Arrow(l, r) => ExprKind::Arrow(self.boxed(l)?, self.boxed(r)?),
            ExprKind::Else(l, r) => ExprKind::Else(self.boxed(l)?, self.boxed(r)?),
            ExprKind::Fail(x) => ExprKind::Fail(self.boxed(x)?),
        };
        Ok(Part::Code(Expr::new(kind, span)))
    }

    /// The word after a dot: `s.this` is the state that the use declares, read from a world, and `row.f` the field that
    /// the item `f` names.
    fn member(&self, name: &Ident) -> Ident {
        if name.name == "this" {
            return self.of.name.clone();
        }
        let named = |e: Expr| Some(Ident { name: e.as_name()?.to_string(), span: e.span });
        let item = self.item(&name.name).and_then(|item| match item {
            Part::Code(e) => named(e),
            Part::Field(i) => named(self.field_name(i, name.span)),
            Part::Known(..) | Part::Note(_) | Part::List(_) => None,
        });
        item.unwrap_or_else(|| name.clone())
    }

    fn name(&self, name: &str, span: Span) -> R<Part> {
        let of = self.of;
        if name == "this" {
            return Ok(Part::Code(Expr::new(ExprKind::Name(of.name.name.clone()), of.name.span)));
        }
        if let Some(item) = self.item(name) {
            return Ok(item);
        }
        if self.template.data == Some(name) {
            return Ok(Part::List(self.fields()));
        }
        match (self.template.body, &of.tail, &of.result) {
            (UseBody::Own(own), _, Some(r)) if own == name => return Ok(Part::Code(r.ty.clone())),
            (UseBody::Of | UseBody::Own(_), Tail::Body(Body::Value(v)), _) if name == "body" => {
                let Value::Expr(e) = v else {
                    let kind = self.template.name();
                    let what = format!(
                        "the body of {} `{kind}` is one expression: its text is part of a longer one",
                        article(kind)
                    );
                    return Err(IrError::error("E-KIND-FORM", v.span(), what));
                };
                return Ok(Part::Code(e.clone()));
            }
            _ => {}
        }
        if self.note_named(name).is_some() {
            let what = format!(
                "`{name}` is a note: `given({name})` asks whether a use has it, `{name}.x` is its argument `x`"
            );
            return Err(form(span, what));
        }
        Ok(match name {
            "true" => Part::bool(true, span),
            "false" => Part::bool(false, span),
            _ => Part::Code(Expr::new(ExprKind::Name(name.into()), span)),
        })
    }

    fn text(&self, t: &TextLit, e: &Expr) -> R<Part> {
        let src = self.words.sources.get(t.span.file).map_or("", |f| f.text.as_str());
        for hole in holes(&t.raw) {
            let at = t.raw_offset as usize;
            // What is no expression is told when the text is lowered.
            let Ok(inside) = parse_expr(t.span.file, src, at + hole.start, at + hole.end) else { continue };
            if !matches!(self.part(&inside), Ok(Part::Code(same)) if same == inside) {
                return Err(form(
                    inside.span,
                    "a text of a template holds no part of the use: give that to a `fn` of the library, whose text holds it",
                ));
            }
        }
        Ok(match (&t.prefix, note_text(&t.raw)) {
            (None, Ok(text)) => Part::Known(Known::Text(text), e.clone()),
            _ => Part::Code(e.clone()),
        })
    }

    pub(super) fn is_data(&self, name: &str) -> bool {
        self.template.data == Some(name)
    }

    pub(super) fn note(&self, i: usize) -> &'t Note {
        &self.of.notes[i]
    }

    /// The fields of the use.
    pub(super) fn fields(&self) -> Vec<Part> {
        (0..self.of.params.as_ref().map_or(0, Vec::len)).map(Part::Field).collect()
    }

    /// The notes of the use that the template calls `name`; `None` where no note is called so.
    pub(super) fn notes_named(&self, name: &str) -> Option<Vec<Part>> {
        let (by, note) = self.note_named(name)?;
        let given = self.notes.get(&(by, note.name.name.as_str()));
        Some(given.into_iter().flatten().map(|i| Part::Note(*i)).collect())
    }

    /// `status.code`, `u.by`, `f.name`: what is asked of a note or a field of the use. `None` when `of` is neither.
    pub(super) fn known_member(&self, of: &Expr, name: &Ident) -> R<Option<Part>> {
        let Some(word) = of.as_name() else { return Ok(None) };
        match self.item(word) {
            Some(Part::Note(i)) => return self.argument(i, name).map(Some),
            Some(Part::Field(i)) => return self.of_field(i, name).map(Some),
            Some(_) => return Ok(None),
            None => {}
        }
        match self.notes_named(word).as_deref() {
            None => Ok(None),
            // A second one that may not be there is refused with the types of its arguments.
            Some([Part::Note(i), rest @ ..]) if rest.is_empty() || !self.repeats(word) => {
                self.argument(*i, name).map(Some)
            }
            Some([]) => {
                let has = self
                    .note_named(word)
                    .is_some_and(|(_, note)| note.params.iter().flatten().any(|p| p.name.name == name.name));
                let what = if has {
                    format!("this use has no `@{word}`: read its `{}` where `given({word})` holds", name.name)
                } else {
                    format!("`@{word}` has no `{}`", name.name)
                };
                Err(form(name.span, what))
            }
            Some(_) => Err(form(of.span, format!("a use may have `@{word}` more than once: `@each(u in {word})`"))),
        }
    }

    /// Whether a use may have the note that the template calls `name` more than once: that note has `@repeats`.
    fn repeats(&self, name: &str) -> bool {
        self.note_named(name).is_some_and(|(by, note)| {
            let says = |n: &Note| self.words.native(by, &n.path.dotted());
            note.notes.iter().any(|n| says(n) == Some(Native::Expand(ExpandOp::Repeats)))
        })
    }

    /// The argument `param` of the note at this place of the use. One that is a list has the items the use writes.
    fn argument(&self, i: usize, param: &Ident) -> R<Part> {
        let given = &self.of.notes[i];
        let word = self.words.note(self.module, &given.path.dotted());
        let Some((_, note)) = word else { return Ok(Part::List(Vec::new())) };
        let params = note.params.as_deref().unwrap_or(&[]);
        let Some(at) = params.iter().position(|p| p.name.name == param.name) else {
            return Err(form(param.span, format!("`@{}` has no `{}`", note.name.name, param.name)));
        };
        let args = given.args.as_deref().unwrap_or(&[]);
        if params[at].ty.as_ref().is_some_and(is_list) {
            let rest = args.iter().skip(at).map(|a| Part::Code(a.value.clone()));
            return Ok(Part::List(rest.collect()));
        }
        let names: Vec<&str> = params.iter().map(|p| p.name.name.as_str()).collect();
        let slots = slots(&names, written(args)).unwrap_or_default();
        let arg = slots.iter().position(|slot| *slot == at).map(|i| args[i].value.clone());
        // An argument that is missing or stands nowhere is refused where the notes of the use are read.
        let hole = || Expr::new(ExprKind::Hole(param.clone()), given.span);
        Ok(Part::Code(arg.or_else(|| params[at].default.clone()).unwrap_or_else(hole)))
    }

    /// `f.name`, a text; `f.type` and `f.default`, as the use has them; `f.given`, whether it has a default.
    fn of_field(&self, i: usize, asked: &Ident) -> R<Part> {
        let Some(field) = self.field(i) else { return Ok(Part::List(Vec::new())) };
        match (asked.name.as_str(), &field.ty, &field.default) {
            ("name", ..) => Ok(Part::text(&field.name.name, asked.span)),
            ("type", Some(ty), _) => Ok(Part::Code(ty.clone())),
            ("optional", _, default) => Ok(Part::bool(default.is_some(), asked.span)),
            ("default", _, Some(default)) => Ok(Part::Code(default.clone())),
            ("default", _, None) => Err(form(asked.span, "this field has no default: ask `f.optional` first")),
            _ => Err(form(asked.span, "a field has `name`, `type`, `optional` and `default`")),
        }
    }

    /// `given(status)`, `path(this)`, `raised(this)`.
    fn native(&self, native: Native, callee: &Expr, args: &[Arg], span: Span) -> R<Part> {
        let one = match args {
            [Arg { name: None, value, .. }] => value.as_name(),
            _ => None,
        };
        let name = callee.as_name().unwrap_or_default();
        let takes = |what: &str| Err(form(span, format!("`{name}` takes {what}")));
        match native {
            Native::Expand(ExpandOp::Given) => match one.and_then(|n| self.note_named(n)) {
                Some((by, note)) => Ok(Part::bool(self.notes.contains_key(&(by, note.name.name.as_str())), span)),
                None => takes(&format!(
                    "a note that may stand on {} `{}`",
                    article(self.template.name()),
                    self.template.name()
                )),
            },
            Native::Expand(ExpandOp::Path) => {
                if one != Some("this") {
                    return takes("`this`");
                }
                let path = format!("{}.{}", self.words.modules[self.module.index()].name, self.of.name.name);
                Ok(Part::text(&path, span))
            }
            Native::Check(CheckOp::Raised) => {
                if one != Some("this") {
                    return takes("`this`");
                }
                self.natives.borrow_mut().push((callee.span, native));
                Ok(Part::Code(Expr::new(ExprKind::Call(Box::new(callee.clone()), self.args(args)?), span)))
            }
            other => Err(IrError::unsupported(
                span,
                format!("`{name}` (`foreign {} \"{}\"`)", other.stage(), other.symbol()),
            )),
        }
    }

    /// `and`, `or`, `implies`: one side that is known can leave the other, or decide.
    fn connective(&self, op: BinOp, l: &Expr, r: &Expr, span: Span) -> R<Part> {
        let left = self.part(l)?;
        if let Part::Known(Known::Bool(known), _) = left {
            return match (op, known) {
                (BinOp::And, false) => Ok(Part::bool(false, span)),
                (BinOp::Or, true) | (BinOp::Implies, false) => Ok(Part::bool(true, span)),
                _ => self.part(r),
            };
        }
        Ok(Part::Code(Expr::new(ExprKind::Binary(op, Box::new(self.as_code(left, l.span)?), self.boxed(r)?), span)))
    }

    fn args(&self, args: &[Arg]) -> R<Vec<Arg>> {
        let mut out = Vec::new();
        for a in args {
            let value = self.part(&a.value)?;
            if let Part::List(items) = value {
                if let Some(label) = &a.name {
                    return Err(form(label.span, "a list of a use is many arguments, so it has no name"));
                }
                for item in items {
                    let value = self.as_code(item, a.value.span)?;
                    out.push(Arg { name: None, span: value.span, value });
                }
                continue;
            }
            out.push(Arg { name: a.name.clone(), value: self.as_code(value, a.value.span)?, span: a.span });
        }
        Ok(out)
    }

    /// The parameters of a lambda are names it binds.
    fn lambda_binds(&self, params: &Expr) -> R<()> {
        match &params.kind {
            ExprKind::Name(name) => self.binds(&Ident { name: name.clone(), span: params.span }),
            ExprKind::Group { args, .. } => args.iter().try_for_each(|a| self.lambda_binds(&a.value)),
            _ => Ok(()),
        }
    }

    fn value(&self, v: &Value) -> R<Value> {
        // All of the body, whatever its form.
        if let (Value::Expr(e), Tail::Body(Body::Value(own))) = (v, &self.of.tail)
            && e.as_name() == Some("body")
            && !matches!(self.template.body, UseBody::None)
        {
            return Ok(own.clone());
        }
        Ok(match v {
            Value::Expr(e) => Value::Expr(self.code(e)?),
            Value::Block(b) => Value::Block(self.block(b)?),
            Value::Match(m) => Value::Match(self.matched(m)?),
        })
    }

    fn matched(&self, m: &Match) -> R<Match> {
        let arm = |a: &Arm| Ok(Arm { pattern: self.code(&a.pattern)?, value: self.value(&a.value)?, span: a.span });
        Ok(Match { scrutinee: self.code(&m.scrutinee)?, arms: m.arms.iter().map(arm).collect::<R<_>>()?, span: m.span })
    }

    fn block(&self, b: &Block) -> R<Block> {
        Ok(Block { stmts: b.stmts.iter().map(|s| self.stmt(s)).collect::<R<_>>()?, span: b.span })
    }

    fn stmt(&self, s: &Stmt) -> R<Stmt> {
        let kind = match &s.kind {
            StmtKind::Let { mutable, name, ty, value } => {
                self.binds(name)?;
                let ty = ty.as_ref().map(|t| self.code(t)).transpose()?;
                StmtKind::Let { mutable: *mutable, name: name.clone(), ty, value: self.value(value)? }
            }
            StmtKind::Return(v) => StmtKind::Return(v.as_ref().map(|v| self.value(v)).transpose()?),
            StmtKind::Assert(e) => StmtKind::Assert(self.code(e)?),
            StmtKind::Expr(e) => StmtKind::Expr(self.code(e)?),
            StmtKind::Assign { place, value } => {
                StmtKind::Assign { place: self.code(place)?, value: self.value(value)? }
            }
            StmtKind::For { var, iter, body } => {
                self.binds(var)?;
                StmtKind::For { var: var.clone(), iter: self.code(iter)?, body: self.block(body)? }
            }
            StmtKind::While { cond, body } => StmtKind::While { cond: self.code(cond)?, body: self.block(body)? },
            StmtKind::If(i) => StmtKind::If(self.branch(i)?),
            StmtKind::Match(m) => StmtKind::Match(self.matched(m)?),
        };
        Ok(Stmt { kind, span: s.span })
    }

    fn branch(&self, i: &IfStmt) -> R<IfStmt> {
        let els = match &i.els {
            None => None,
            Some(Else::If(next)) => Some(Else::If(Box::new(self.branch(next)?))),
            Some(Else::Block(b)) => Some(Else::Block(self.block(b)?)),
        };
        Ok(IfStmt { cond: self.code(&i.cond)?, then: self.block(&i.then)?, els, span: i.span })
    }
}

/// Whether `note` says that it may stand on a declaration of `kind`.
fn stands_on(note: &Decl, kind: &str) -> bool {
    clauses(&note.notes, "allows").any(|e| e.as_name() == Some(kind))
}

/// `List[Name]`.
fn is_list(ty: &Expr) -> bool {
    matches!(&ty.kind, ExprKind::Index(of, _) if of.as_name() == Some("List"))
}
