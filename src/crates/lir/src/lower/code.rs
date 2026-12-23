//! The code of one declaration: its locals, and the types the program gave its expressions.

use super::Lowerer;
use super::entries::Names;
use super::number::{decimal, with_unit};
use crate::ty::LTy;
use spec_lang_diag::Diag;
use spec_lang_ir as ir;
use spec_lang_syntax::Span;
use spec_lang_types::Type;

pub(crate) type R<T> = Result<T, Diag>;

/// A lambda being lowered: the scope depth where it starts, and the outer
/// locals it reads.
#[derive(Debug)]
struct Frame {
    base: usize,
    captures: Vec<(String, LTy)>,
}

/// Lowers the expressions of one declaration.
#[derive(Debug)]
pub(crate) struct Code<'l, 'p> {
    pub(crate) low: &'l mut Lowerer<'p>,
    pub(crate) decl: String,
    scopes: Vec<(String, LTy)>,
    frames: Vec<Frame>,
    /// What a `return` gives, innermost block last.
    pub(crate) returns: Vec<LTy>,
    /// How many locals no source names.
    made: usize,
    /// What the rule's note names, for the writes that ask.
    pub(crate) names: Names<'p>,
    /// The locals that hold the arguments of a call, by the parameters they are for: while something of the called
    /// declaration is lowered in its caller.
    pub(crate) stands_for: Vec<(ir::Name, String)>,
}

impl<'l, 'p> Code<'l, 'p> {
    pub(crate) fn new(low: &'l mut Lowerer<'p>, decl: String) -> Self {
        Code {
            low,
            decl,
            scopes: Vec::new(),
            frames: Vec::new(),
            returns: Vec::new(),
            made: 0,
            names: Names::default(),
            stands_for: Vec::new(),
        }
    }

    pub(crate) fn unsupported(&self, span: Span, what: impl std::fmt::Display) -> Diag {
        Diag::unsupported(span, what).with_decl(self.decl.clone())
    }

    /// The type of `e`.
    pub(crate) fn ty(&mut self, e: &ir::Expr) -> R<LTy> {
        // A hole gives nothing, whatever type its place wants.
        if let ir::ExprKind::Hole { .. } = &e.kind {
            return Ok(LTy::Never);
        }
        let typed = self.low.typed;
        match typed.ty(e) {
            Some(t) => {
                let known = self.low.lty(t);
                known.ok_or_else(|| self.unsupported(e.span, format!("`{}`", t.text(self.low.prog))))
            }
            None => Err(self.unsupported(e.span, "an expression without a type")),
        }
    }

    /// The parameters and the result of a function.
    pub(crate) fn func(&mut self, e: &ir::Expr) -> R<(Vec<LTy>, LTy)> {
        match self.ty(e)? {
            LTy::Func(params, result) => Ok((params, *result)),
            _ => Err(self.unsupported(e.span, "a function known only when it runs")),
        }
    }

    // ---- locals ----

    pub(crate) fn mark(&self) -> usize {
        self.scopes.len()
    }

    pub(crate) fn reset(&mut self, mark: usize) {
        self.scopes.truncate(mark);
    }

    pub(crate) fn bind(&mut self, name: &str, ty: LTy) {
        self.scopes.push((name.to_string(), ty));
    }

    /// A local that no source names and no other has.
    pub(crate) fn name(&mut self, what: &str) -> String {
        self.made += 1;
        format!("${what}{}", self.made)
    }

    /// A local's type; a lambda that reads an outer local captures it.
    pub(crate) fn local(&mut self, name: &str, span: Span) -> R<LTy> {
        let Some(i) = self.scopes.iter().rposition(|(n, _)| n == name) else {
            return Err(self.unsupported(span, format!("`{name}`, which has no value here")));
        };
        let ty = self.scopes[i].1.clone();
        for f in self.frames.iter_mut().filter(|f| f.base > i) {
            if !f.captures.iter().any(|(n, _)| n == name) {
                f.captures.push((name.to_string(), ty.clone()));
            }
        }
        Ok(ty)
    }

    pub(crate) fn open_lambda(&mut self) {
        self.frames.push(Frame { base: self.scopes.len(), captures: Vec::new() });
    }

    pub(crate) fn close_lambda(&mut self) -> Vec<(String, LTy)> {
        self.frames.pop().map(|f| f.captures).unwrap_or_default()
    }
}

impl Lowerer<'_> {
    /// `None`: no backend has a value of it.
    pub(crate) fn lty(&mut self, t: &Type) -> Option<LTy> {
        let mut one = |t: &Type| self.lty(t);
        Some(match t {
            Type::Unit => LTy::Unit,
            Type::Bool => LTy::Bool,
            Type::Int(unit) if *unit == ir::num::Dim::NONE => LTy::Int,
            Type::Text => LTy::Text,
            Type::Named(id, args) => {
                let args = self.closed(args);
                LTy::Named(self.type_instance(*id, args))
            }
            Type::Param(i) => {
                let known = self.targs.get(*i as usize)?.ty()?.clone();
                self.lty(&known)?
            }
            Type::Option(t) => LTy::option(one(t)?),
            Type::List(t) => LTy::list(one(t)?),
            Type::Set(t) => LTy::set(one(t)?),
            Type::Map(k, v) => LTy::map(one(k)?, one(v)?),
            Type::Tuple(ts) => LTy::Tuple(ts.iter().map(one).collect::<Option<_>>()?),
            Type::Time => LTy::Time,
            Type::Word(w) => LTy::Word(*w),
            Type::Decimal(scale, unit) => with_unit(decimal(*scale, unit), unit),
            Type::Float(unit) => with_unit(LTy::Float, unit),
            Type::RangeOf(t) => LTy::range(one(t)?),
            Type::Func(params, result) => LTy::func(params.iter().map(&mut one).collect::<Option<_>>()?, one(result)?),
            Type::Result(t) => LTy::Outcome(Box::new(one(t)?)),
            Type::Failure => LTy::Failure,
            Type::Event(rules) => LTy::Event(rules.clone()),
            Type::Reply(rules) => LTy::Reply(rules.clone()),
            Type::Step(rules) => LTy::Step(rules.clone()),
            Type::Trace(rules) => LTy::Trace(rules.clone()),
            Type::World(_) => LTy::World,
            Type::Never => LTy::Never,
            Type::Int(_)
            | Type::Bytes
            | Type::Regex
            | Type::Url
            | Type::Date
            | Type::Token
            | Type::Data
            | Type::Id(_)
            | Type::Group(_)
            | Type::Atomic(_)
            | Type::Array(..)
            | Type::Var(_)
            | Type::Error => return None,
        })
    }
}
