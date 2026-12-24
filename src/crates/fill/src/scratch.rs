//! The program with every operation as a function of its own behind the module that has the hole. The type checker says
//! which of them are right, the names of the module mean there what they mean at the hole, and what is evaluated later
//! is what the program would run.

use crate::hole::{Hole, holes};
use crate::ops::{Kind, Op, Ops, TypeNo};
use spec_lang_diag::Diag;
use spec_lang_ir::visit::walk_expr;
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use spec_lang_types::{Checked, Type};
use std::sync::Arc;

/// What goes behind the text of a file, and what became of each part of it.
#[derive(Debug)]
pub struct Scratch {
    pub(crate) ops: Ops,
    hole: Hole,
    /// No word of the program begins so.
    prefix: String,
    /// Where the added text begins in its file.
    from: u32,
    text: String,
    /// The part of the text that each operation has, by its place there; `None` of one that needs no text, or is wrong.
    parts: Vec<Option<(u32, u32)>>,
}

/// An operation that is right, as the program would run it.
#[derive(Clone, Debug)]
pub(crate) struct Ready {
    pub(crate) op: Op,
    pub(crate) expr: Arc<Expr>,
    /// What its terms are called in `expr`.
    pub(crate) terms: Vec<Name>,
    /// Where the body of the function goes that it asks of each item.
    pub(crate) asks: Option<Span>,
}

impl Scratch {
    /// `None` when the type of the hole is one that nobody can write there.
    pub fn of(program: &Checked, hole: &Hole) -> Option<Scratch> {
        let source = &program.prog.sources.get(hole.at.file)?.text;
        let ops = Ops::of(program, hole)?;
        let mut prefix = "fill_".to_string();
        while source.contains(&prefix) {
            prefix.insert(0, 'x');
        }
        let from = u32::try_from(source.len()).ok()?;
        let parts = vec![None; ops.all.len()];
        let mut scratch = Scratch { ops, hole: hole.clone(), prefix, from, text: "\n".into(), parts };
        scratch.write(|_| true);
        Some(scratch)
    }

    /// What goes behind the text of the file.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// How many operations there are.
    pub fn len(&self) -> usize {
        self.ops.all.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ops.all.is_empty()
    }

    /// What an item is called in the function that is asked of it.
    pub(crate) fn item(&self) -> Name {
        Name::new(&format!("{}it", self.prefix))
    }

    fn write(&mut self, is_right: impl Fn(usize) -> bool) {
        let mut text = "\n".to_string();
        let term =
            |i: usize| crate::form::Written { text: format!("{}{i}", self.prefix), level: crate::form::Level::Atom };
        let ty = |i: TypeNo| self.ops.words[i as usize].as_str();
        let mut parts = Vec::new();
        for (i, op) in self.ops.all.iter().enumerate() {
            if matches!(op.kind, Kind::Local(_)) || !is_right(i) {
                parts.push(None);
                continue;
            }
            let mut terms: Vec<_> = (0..op.takes.len()).map(term).collect();
            if let Kind::Each { gives, .. } = op.kind {
                let (it, hole) = (self.item(), format!("?{}{i}h", self.prefix));
                // Where the member takes any type, the hole says of itself which it is.
                let body = if self.ops.types[gives as usize] == Type::Bool {
                    format!("{it} => {hole}")
                } else {
                    format!("{it} => {{ let {0}r: {1} = {hole}; return {0}r; }}", self.prefix, ty(gives))
                };
                terms.push(crate::form::Written { text: body, level: crate::form::Level::Atom });
            }
            let params: Vec<String> =
                op.takes.iter().enumerate().map(|(n, t)| format!("{}{n}: {}", self.prefix, ty(*t))).collect();
            let lo = text.len();
            text += &format!(
                "fn {}f{i}({}) -> {} = {};\n",
                self.prefix,
                params.join(", "),
                ty(op.gives),
                op.form.with(&terms).text
            );
            let at = |n: usize| self.from + u32::try_from(n).unwrap_or(u32::MAX);
            parts.push(Some((at(lo), at(text.len()))));
        }
        (self.text, self.parts) = (text, parts);
    }

    /// Leaves out the operations that these errors are of. What else is wrong goes with them, for the program was right
    /// without them; where nothing can be left out the first error is given back.
    pub fn without(&mut self, errors: &[Diag]) -> Result<(), String> {
        let is_in = |d: &Diag, (lo, hi): (u32, u32)| {
            d.span.is_some_and(|s| s.file == self.hole.at.file && lo <= s.lo && s.lo < hi)
        };
        let is_wrong = |part: &Option<(u32, u32)>| part.is_some_and(|part| errors.iter().any(|d| is_in(d, part)));
        let wrong: Vec<bool> = self.parts.iter().map(is_wrong).collect();
        if !wrong.contains(&true) {
            return Err(errors.first().map_or_else(String::new, |d| format!("{} {}", d.code, d.message)));
        }
        let there: Vec<bool> = self.parts.iter().map(Option::is_some).collect();
        self.write(|i| there[i] && !wrong[i]);
        Ok(())
    }

    /// The hole in the program that has this text, and its operations there.
    pub(crate) fn read(&self, program: &Checked) -> Option<(Hole, Vec<Ready>)> {
        let p = &program.prog;
        let hole = holes(program).into_iter().find(|h| h.at == self.hole.at)?;
        let home = p.module(p.info(hole.decl).module);
        let mut bodies: Vec<Option<(&Expr, &[Param])>> = vec![None; self.ops.all.len()];
        for d in &home.decls {
            let DeclRef::Fn(f) = d else { continue };
            let d = p.func(*f);
            let number =
                d.info.name.strip_prefix(&self.prefix).and_then(|n| n.strip_prefix('f')?.parse::<usize>().ok());
            if let (Some(place), Some(e)) = (number.and_then(|n| bodies.get_mut(n)), d.body.expr()) {
                *place = Some((e, &d.params));
            }
        }
        let ready = |(op, body): (&Op, Option<(&Expr, &[Param])>)| {
            if let Kind::Local(name) = op.kind {
                let expr = Arc::new(Expr::new(ExprKind::Local(name), hole.at));
                return Some(Ready { op: op.clone(), expr, terms: Vec::new(), asks: None });
            }
            let (e, params) = body?;
            let mut asks = None;
            walk_expr(p, e, &mut |x| {
                if let ExprKind::Hole { .. } = x.kind {
                    asks = Some(x.span);
                }
            });
            let terms = params.iter().map(|x| x.name).collect();
            Some(Ready { op: op.clone(), expr: Arc::new(e.clone()), terms, asks })
        };
        let all = self.ops.all.iter().zip(bodies).filter_map(ready).collect();
        Some((hole, all))
    }
}
