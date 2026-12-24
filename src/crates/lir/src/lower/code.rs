//! The code of one declaration: its locals, and the types the program gave its expressions.

use super::Lowerer;
use super::entries::Names;
use super::instance::Args;
use super::lent::changed;
use super::number::{decimal, with_unit};
use crate::node::{Block, Expr, ExprKind, Stmt, StmtKind};
use crate::ty::{GenericArg, LTy};
use spec_lang_diag::Diag;
use spec_lang_ir as ir;
use spec_lang_syntax::Span;
use spec_lang_types::{Type, TypeArg};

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
    /// What runs before the expression being lowered: arguments written before one of an earlier parameter.
    pub(super) first: Vec<Stmt>,
    /// What a `return` gives, innermost block last.
    pub(crate) returns: Vec<LTy>,
    /// How many locals no source names.
    made: usize,
    /// What the rule's note names, for the writes that ask.
    pub(crate) names: Names<'p>,
    /// The locals that hold what a parameter does: of a called rule, while something of it is lowered in its caller; of
    /// a place that the rule being lowered changes.
    pub(crate) stands_for: Vec<(ir::Name, String)>,
    /// While a `@post` is lowered: the local that holds each `old(e)`, by `e`.
    pub(super) olds: Vec<(ir::ExprId, String)>,
}

impl<'l, 'p> Code<'l, 'p> {
    pub(crate) fn new(low: &'l mut Lowerer<'p>, decl: String) -> Self {
        Code {
            low,
            decl,
            scopes: Vec::new(),
            frames: Vec::new(),
            first: Vec::new(),
            returns: Vec::new(),
            made: 0,
            names: Names::default(),
            stands_for: Vec::new(),
            olds: Vec::new(),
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

    // ---- the order of arguments ----

    /// `call` and what has to run before it, which `lower` adds.
    pub(crate) fn as_written(&mut self, lower: impl FnOnce(&mut Self) -> R<Expr>) -> R<Expr> {
        let outer = std::mem::take(&mut self.first);
        let call = lower(self);
        let mut stmts = std::mem::replace(&mut self.first, outer);
        let call = call?;
        if stmts.is_empty() {
            return Ok(call);
        }
        let (ty, span) = (call.ty.clone(), call.span);
        stmts.push(Stmt::new(StmtKind::Return(Some(call)), span));
        Ok(Expr::new(ExprKind::Block(Block { stmts, ty: ty.clone(), span }), ty, span))
    }

    /// `x` as it stands, once what it gives has been put aside.
    pub(crate) fn aside(&mut self, x: Expr) -> Expr {
        let name = self.name("arg");
        let (ty, span) = (x.ty.clone(), x.span);
        let kind = StmtKind::Let { name: name.clone(), mutable: false, ty: ty.clone(), check: None, value: x };
        self.first.push(Stmt::new(kind, span));
        Expr::new(ExprKind::Local(name), ty, span)
    }

    /// Arguments in the order they are written, each with its parameter, as a list by parameter. The LIR runs them by
    /// parameter: where that is another order and it can be told, they are put aside first.
    pub(crate) fn by_place(&mut self, n: usize, written: &[(usize, &'p ir::Expr)]) -> R<Vec<Option<Expr>>> {
        // A local tells when it is read, where another argument lends it to be changed.
        let lends = written.iter().any(|(_, x)| !changed(self.low.prog, x).is_empty());
        let is_quiet = |x: &ir::Expr| !lends && is_quiet(x);
        let told: Vec<usize> = written.iter().filter(|(_, x)| !is_quiet(x)).map(|(i, _)| *i).collect();
        let aside = !told.is_sorted();
        let mut out: Vec<Option<Expr>> = (0..n).map(|_| None).collect();
        for (i, x) in written {
            let value = self.expr(x)?;
            out[*i] = Some(if aside && !is_quiet(x) { self.aside(value) } else { value });
        }
        Ok(out)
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

    /// The local that holds what the source calls `name`.
    pub(crate) fn stand_in<'n>(&'n self, name: &'n str) -> &'n str {
        self.stands_for.iter().find(|(of, _)| of == name).map_or(name, |(_, local)| local)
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
    /// How many items an array has: `n` is a number wherever the declaration that writes it is an instance.
    fn size(&mut self, n: &Type) -> Option<u64> {
        let Type::Size(n) = n.subst(&self.targs.of) else { return None };
        let n = n.known()?;
        let size = u64::try_from(n).ok().filter(|_| n <= ir::MOST_ITEMS);
        if size.is_none() {
            self.sizeless = Some(format!("an array of {n} items"));
        }
        size
    }

    pub(crate) fn generic_arg(&mut self, a: &TypeArg) -> Option<GenericArg> {
        match a.ty()? {
            Type::Size(n) => n.known().map(GenericArg::Size),
            t => self.lty(t).map(GenericArg::Ty),
        }
    }

    /// `None`: no backend has a value of it.
    pub(crate) fn lty(&mut self, t: &Type) -> Option<LTy> {
        let mut one = |t: &Type| self.lty(t);
        Some(match t {
            Type::Unit => LTy::Unit,
            Type::Bool => LTy::Bool,
            Type::Int(unit) if *unit == ir::num::Dim::NONE => LTy::Int,
            Type::Text => LTy::Text,
            Type::Id(of) => LTy::Id(self.brand(of)),
            Type::Named(id, args) => {
                let args = Args::plain(self.closed(args));
                LTy::Named(self.type_instance(*id, args))
            }
            Type::Param(i) => {
                let known = self.targs.of.get(*i as usize)?.ty()?.clone();
                self.lty(&known)?
            }
            Type::Option(t) => LTy::option(one(t)?),
            Type::List(t) => LTy::list(one(t)?),
            Type::Array(t, n) => LTy::Array(Box::new(one(t)?), self.size(n)?),
            Type::Set(t) => LTy::set(one(t)?),
            Type::Map(k, v) => LTy::map(one(k)?, one(v)?),
            Type::Tuple(ts) => LTy::Tuple(ts.iter().map(one).collect::<Option<_>>()?),
            Type::Time => LTy::Time,
            Type::Date => LTy::Date,
            Type::Url => LTy::Url,
            Type::Regex => LTy::Regex,
            Type::Bytes => LTy::Bytes,
            Type::Token => LTy::Token,
            Type::Word(w) => LTy::Word(*w),
            Type::Decimal(scale, unit) => with_unit(decimal(*scale, unit), unit),
            Type::Float(unit) => with_unit(LTy::Float, unit),
            Type::RangeOf(t) => LTy::range(one(t)?),
            Type::Group(parts) => LTy::Tuple(parts.iter().map(|(_, t)| one(t)).collect::<Option<_>>()?),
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
            | Type::Data
            | Type::Brand(_)
            | Type::Atomic(_)
            | Type::Size(_)
            | Type::Var(_)
            | Type::Error => return None,
        })
    }
}

/// Whether nobody can tell when `x` runs: it ends no other way than with its value, and nothing changes that. A
/// constant is no such thing: what it says runs where it is read, and may stop there.
fn is_quiet(x: &ir::Expr) -> bool {
    use ir::ExprKind as K;
    match &x.kind {
        K::Unit | K::Bool(_) | K::Int(_) | K::Text(_) | K::Local(_) | K::Variant { .. } | K::Lambda(_) => true,
        K::Tuple(items) | K::List(items) => items.iter().all(is_quiet),
        _ => false,
    }
}
