//! The header of a `kind`, which mirrors a use of it: `( )` where a use has data, `-> T` where it has a body.

use super::native_of;
use crate::error::IrError;
use crate::ids::ModuleId;
use crate::lower::cx::R;
use crate::lower::library::form;
use crate::lower::note::clauses;
use crate::native::{ExpandOp, Native};
use spec_lang_syntax::ast::{self, Body, ResultSep, Tail};
use spec_lang_syntax::{SourceMap, Span};

/// `kind error(data: List[Field]) -> Text { .. }`.
pub(super) struct Template<'t> {
    pub(super) module: ModuleId,
    pub(super) decl: &'t ast::Decl,
    /// What the template calls the fields of a use: `data`.
    pub(super) data: Option<&'t str>,
    pub(super) body: UseBody<'t>,
    pub(super) children: &'t [ast::Decl],
    /// `= foreign expand "layout"`: the toolchain makes the declarations.
    pub(super) made: Option<Native>,
    /// `note retain(keep: Time) { .. }`: it is of what a note stands on, not of a use of a kind.
    pub(super) is_note: bool,
}

/// What stands behind the `=` of a use.
#[derive(Clone, Copy)]
pub(super) enum UseBody<'t> {
    None,
    /// `-> Text`: one of this type.
    Of,
    /// `[T](..) -> T`: one of the type the use writes, which the template calls so.
    Own(&'t str),
}

impl<'t> Template<'t> {
    pub(super) fn read(module: ModuleId, decl: &'t ast::Decl, sources: &SourceMap) -> R<Self> {
        let places: Vec<&ast::Expr> = clauses(&decl.notes, "allows").collect();
        if places.is_empty() {
            return Err(form(decl.name.span, "a kind says where it may stand: `@allows(module)`"));
        }
        if let Some(other) = places.iter().find(|p| p.as_name() != Some("module")) {
            return Err(form(other.span, "a kind declares something in a module: `@allows(module)`"));
        }
        let made = native_of(decl).filter(|n| *n == Native::Expand(ExpandOp::Layout));
        let Some(children) = (match &decl.tail {
            Tail::Children(children) => Some(children.as_slice()),
            _ => made.map(|_| &[][..]),
        }) else {
            let what = "a kind is the declarations a use of it stands for: `kind error(data: List[Field]) { .. }`";
            return Err(form(decl.name.span, what));
        };
        if children.is_empty() && made.is_none() {
            return Err(form(decl.name.span, "a kind that stands for no declaration says nothing"));
        }
        let data = match decl.params.as_deref() {
            None => None,
            Some([one]) if one.ty.as_ref().is_some_and(|t| is_fields(sources, t.span)) => {
                if let Some(span) = one.notes.first().map(|n| n.span).or(one.default.as_ref().map(|d| d.span)) {
                    return Err(form(span, "the data of a kind is `data: List[Field]`, nothing beside it"));
                }
                Some(one.name.name.as_str())
            }
            Some(many) => {
                let at = many.first().map_or(decl.name.span, |p| p.span);
                return Err(form(at, "a kind takes the data of a use as one list: `(data: List[Field])`"));
            }
        };
        let own = own_type(decl)?;
        let body = match (&decl.result, own) {
            (None, None) => UseBody::None,
            (Some(r), _) if r.sep == ResultSep::Colon => {
                return Err(form(r.ty.span, "what the body of a use gives is written `-> T`"));
            }
            (Some(r), Some(own)) if r.ty.as_name() == Some(own) => UseBody::Own(own),
            (Some(_), None) => UseBody::Of,
            (_, Some(own)) => {
                let what = format!("`{own}` is the type a use writes, so it is the result: `-> {own}`");
                return Err(form(decl.name.span, what));
            }
        };
        Ok(Template { module, decl, data, body, children, made, is_note: false })
    }

    /// `note retain(keep: Time, by: Name) { rule purge(..) = ..; }`; `None` for a note without children.
    pub(super) fn of_note(module: ModuleId, decl: &'t ast::Decl) -> R<Option<Self>> {
        let Tail::Children(children) = &decl.tail else { return Ok(None) };
        if children.is_empty() {
            return Err(form(
                decl.name.span,
                "a note that stands for no declaration has no braces: `note page(size: Int);`",
            ));
        }
        if let Some(on) = clauses(&decl.notes, "allows").find(|e| e.as_name() == Some("on")) {
            return Err(form(on.span, "a trigger says when a rule runs, and stands for no declaration"));
        }
        let mut names = decl.params.iter().flatten().map(|p| &p.name);
        let own = own_type(decl)?;
        let taken =
            |n: &&ast::Ident| ["this", "data", "body"].contains(&n.name.as_str()) || own == Some(n.name.as_str());
        if let Some(taken) = names.find(taken) {
            let what =
                format!("`{}` is of the declaration that the note stands on: call this one otherwise", taken.name);
            return Err(form(taken.span, what));
        }
        let body = match (&decl.result, own) {
            (None, None) => UseBody::Of,
            (Some(r), Some(own)) if r.sep == ResultSep::Arrow && r.ty.as_name() == Some(own) => UseBody::Own(own),
            _ => {
                let what = "a note gives the type of what it stands on a name: `note page[T](size: Int) -> T { .. }`";
                return Err(form(decl.name.span, what));
            }
        };
        Ok(Some(Template { module, decl, data: Some("data"), body, children, made: None, is_note: true }))
    }

    pub(super) fn name(&self) -> &'t str {
        &self.decl.name.name
    }

    /// Whether `of` has the parts that the header asks for, and no other.
    pub(super) fn fits(&self, of: &ast::Decl) -> R<()> {
        let kind = self.name();
        let wrong = |at: Span, what: &str| {
            let e = IrError::error("E-KIND-FORM", at, format!("{} {kind} {what}", article(kind)));
            Err(e.with_expected(self.form(), format!("{kind} {}", of.name.name)))
        };
        if let Some(g) = of.generics.iter().flatten().next() {
            return wrong(g.span, "has no generic parameters");
        }
        // Without `( )` a use has no fields: `error Closed = "the house is closed";`.
        if let (Some(params), None) = (&of.params, self.data) {
            return wrong(params.first().map_or(of.name.span, |p| p.span), "has no data");
        }
        match (&of.result, self.body) {
            (None, UseBody::Own(_)) => return wrong(of.name.span, "writes its result: `-> T`"),
            (Some(r), UseBody::None | UseBody::Of) => return wrong(r.ty.span, "has no result"),
            (Some(r), UseBody::Own(_)) if r.sep == ResultSep::Colon => {
                return wrong(r.ty.span, "writes its result `-> T`");
            }
            _ => {}
        }
        match (&of.tail, self.body) {
            (Tail::Semi, UseBody::None) | (Tail::Body(Body::Value(_)), UseBody::Of | UseBody::Own(_)) => Ok(()),
            // What the toolchain makes is a type, and has members as one.
            (Tail::Children(_), UseBody::None) if self.made.is_some() => Ok(()),
            (Tail::Children(_), _) => wrong(of.name.span, "has no declarations in it"),
            (Tail::Semi, _) => wrong(of.name.span, "has a body: `= ..`"),
            (Tail::Body(_), UseBody::None) => wrong(of.name.span, "has no body"),
            (Tail::Body(Body::Machine(_) | Body::Foreign { .. }), _) => {
                wrong(of.name.span, "has a value for its body, in this language")
            }
        }
    }

    /// How one is written: `error Name(data) = Text;`.
    fn form(&self) -> String {
        let data = if self.data.is_some() { "(field: T, ..)" } else { "" };
        let body = match self.body {
            UseBody::None => ";",
            UseBody::Of => " = value;",
            UseBody::Own(_) => " -> T = value;",
        };
        format!("{} Name{data}{body}", self.name())
    }
}

/// `[T]`: what the template calls the type that the use writes.
fn own_type(decl: &ast::Decl) -> R<Option<&str>> {
    match decl.generics.as_deref() {
        None => Ok(None),
        Some([one]) if one.ty.is_none() => Ok(Some(&one.name.name)),
        Some(many) => {
            let at = many.last().map_or(decl.name.span, |p| p.span);
            Err(form(at, "a use writes at most one type: `kind query[T](data: List[Field]) -> T`"))
        }
    }
}

pub(crate) fn article(word: &str) -> &'static str {
    if word.starts_with(['a', 'e', 'i', 'o']) { "an" } else { "a" }
}

fn is_fields(sources: &SourceMap, at: Span) -> bool {
    sources.slice(at).split_whitespace().collect::<String>() == "List[Field]"
}
