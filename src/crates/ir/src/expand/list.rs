//! The lists that are known when a use is opened: its data, the uses of a note on it, and what a note lists.
//!
//! | Asked | Is |
//! |---|---|
//! | `data.any(f => p)`, `data.all(f => p)` | known where `p` is; else `p1 or p2 ..`, `p1 and p2 ..` |
//! | `data.map(f => e)`, `data.filter(f => p)` | a list; `p` is known |
//! | `by.contains("id")` | known |
//!
//! `it` stands for the item where no name is given, as in any other body. Each goes over a list of the use once, so an
//! answer is as long as the lists that the use wrote.

use super::fold::{Known, Opening, Part};
use crate::lower::cx::R;
use crate::lower::library::form;
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::*;

/// What the copy of a child for `item` is called after: a field, or the names that a note lists.
pub(super) fn label(of: &Opening<'_, '_>, item: &Part) -> Option<String> {
    let name = match item {
        Part::Field(i) => of.field(*i)?.name.name.clone(),
        Part::Code(e) => e.as_name()?.to_string(),
        Part::Known(Known::Text(text), _) => text.clone(),
        Part::Note(i) => {
            let args: Option<Vec<String>> = of.note(*i).args.iter().flatten().map(|a| name_of(&a.value)).collect();
            args.filter(|names| !names.is_empty())?.join("_")
        }
        Part::Known(Known::Bool(_), _) | Part::List(_) => return None,
    };
    let is_name = name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !name.is_empty();
    is_name.then_some(name)
}

fn name_of(e: &Expr) -> Option<String> {
    e.as_name().map(str::to_string)
}

impl Opening<'_, '_> {
    /// `e` as a list that is known; `None` when it is code.
    pub(super) fn list(&self, e: &Expr) -> R<Option<Vec<Part>>> {
        match &e.kind {
            ExprKind::Name(name) => match self.item(name) {
                Some(Part::List(items)) => Ok(Some(items)),
                Some(_) => Ok(None),
                None if self.is_data(name) => Ok(Some(self.fields())),
                None => Ok(self.notes_named(name)),
            },
            ExprKind::Field(of, name) if of.as_name().is_some() => match self.known_member(of, name)? {
                Some(Part::List(items)) => Ok(Some(items)),
                _ => Ok(None),
            },
            ExprKind::Call(callee, args) => match self.of_list(callee, args, e.span)? {
                Some(Part::List(items)) => Ok(Some(items)),
                _ => Ok(None),
            },
            _ => Ok(None),
        }
    }

    /// `xs.any(f => p)`, where `xs` is a list that is known; `None` for any other call.
    pub(super) fn of_list(&self, callee: &Expr, args: &[Arg], span: Span) -> R<Option<Part>> {
        let ExprKind::Field(of, op) = &callee.kind else { return Ok(None) };
        let Some(items) = self.list(of)? else { return Ok(None) };
        let [Arg { name: None, value: asked, .. }] = args else {
            return Err(form(span, format!("`{}` of a list of a use takes one argument", op.name)));
        };
        Ok(Some(match op.name.as_str() {
            "any" => self.joined(BinOp::Or, items, asked, span)?,
            "all" => self.joined(BinOp::And, items, asked, span)?,
            "map" => Part::List(self.each_of(items, asked)?.into_iter().map(|(_, to)| to).collect()),
            "filter" => {
                let mut kept = Vec::new();
                for (item, answer) in self.each_of(items, asked)? {
                    match answer {
                        Part::Known(Known::Bool(true), _) => kept.push(item),
                        Part::Known(Known::Bool(false), _) => {}
                        _ => return Err(form(asked.span, "which items stay is known where the use stands")),
                    }
                }
                Part::List(kept)
            }
            "contains" => {
                let of = self.part(asked)?;
                let same = |item: &Part| match (self.word(item), self.word(&of)) {
                    (Some(a), Some(b)) => a == b,
                    _ => false,
                };
                Part::bool(items.iter().any(same), span)
            }
            other => {
                let what = format!("a list of a use has `any`, `all`, `map`, `filter` and `contains`, not `{other}`");
                return Err(form(op.span, what));
            }
        }))
    }

    /// What `asked` is of each item: `f => p`, or `p` over `it`.
    fn each_of(&self, items: Vec<Part>, asked: &Expr) -> R<Vec<(Part, Part)>> {
        let (name, body) = match &asked.kind {
            ExprKind::Lambda(param, LambdaBody::Expr(body)) => {
                let Some(name) = param.as_name() else {
                    return Err(form(param.span, "one name for the item: `f => f.name`"));
                };
                self.binds(&Ident { name: name.to_string(), span: param.span })?;
                (name, &**body)
            }
            ExprKind::Lambda(_, LambdaBody::Block(b)) => {
                return Err(form(b.span, "what is asked of an item of a list is one expression"));
            }
            _ => ("it", asked),
        };
        items.into_iter().map(|item| Ok((item.clone(), self.at(name, item, || self.part(body))?))).collect()
    }

    /// `p1 and p2 ..`; of no item what changes nothing, `true`.
    fn joined(&self, op: BinOp, items: Vec<Part>, asked: &Expr, span: Span) -> R<Part> {
        let neutral = op == BinOp::And;
        let mut out: Option<Expr> = None;
        for (_, answer) in self.each_of(items, asked)? {
            if let Part::Known(Known::Bool(b), _) = answer {
                if b == neutral {
                    continue;
                }
                return Ok(Part::bool(b, span));
            }
            let next = self.as_code(answer, asked.span)?;
            out = Some(match out {
                None => next,
                Some(before) => Expr::new(ExprKind::Binary(op, Box::new(before), Box::new(next)), span),
            });
        }
        Ok(out.map_or_else(|| Part::bool(neutral, span), Part::Code))
    }

    /// The word or the text that `part` is.
    fn word(&self, part: &Part) -> Option<String> {
        match part {
            Part::Field(i) => Some(self.field(*i)?.name.name.clone()),
            Part::Known(Known::Text(text), _) => Some(text.clone()),
            Part::Code(e) => name_of(e),
            _ => None,
        }
    }
}
