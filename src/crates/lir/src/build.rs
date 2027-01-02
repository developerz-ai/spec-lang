//! A LIR made by hand, for a printer's own tests: a node no program lowers to yet is printed from one of these.
//!
//! What is made is as the lowering makes it: each `fn` and rule in module 1, `m`, and nothing at a place in a source.

use crate::node::*;
use crate::program::*;
use crate::{DTy, LTy, Prim};
use spec_lang_ir::{ModuleId, RuleKind, TypeId};
use spec_lang_syntax::{FileId, SourceMap, Span};
use spec_lang_types::Labels;

pub(crate) fn nowhere() -> Span {
    Span { file: FileId(0), lo: 0, hi: 0 }
}

/// `n`, of `Int` or of a type stored as one.
pub fn int(n: i128, ty: LTy) -> Expr {
    Expr::new(ExprKind::Int(n), ty, nowhere())
}

pub fn text(t: &str) -> Expr {
    Expr::new(ExprKind::Text(t.into()), LTy::Text, nowhere())
}

pub fn local(name: &str, ty: LTy) -> Expr {
    Expr::new(ExprKind::Local(name.into()), ty, nowhere())
}

pub fn prim(op: Prim, args: Vec<Expr>, ty: LTy) -> Expr {
    Expr::prim(op, args, ty, nowhere())
}

/// Any other node.
pub fn node(kind: ExprKind, ty: LTy) -> Expr {
    Expr::new(kind, ty, nowhere())
}

pub fn stmt(kind: StmtKind) -> Stmt {
    Stmt::new(kind, nowhere())
}

/// The statements as a value: what a `return` among them gives.
pub fn block(stmts: Vec<Stmt>, ty: LTy) -> Expr {
    node(ExprKind::Block(Block { stmts, ty: ty.clone(), span: nowhere() }), ty)
}

pub fn info(name: &str) -> Info {
    Info {
        module: ModuleId(1),
        name: name.into(),
        qualified: format!("m.{name}"),
        is_pub: true,
        why: None,
        span: nowhere(),
        args: Vec::new(),
        place: None,
        assume: None,
        notes: Vec::new(),
        labels: Vec::new(),
        via: Via::default(),
    }
}

/// A parameter without a default.
pub fn param(name: &str, ty: LTy, check: DTy) -> Param {
    Param { name: name.into(), ty, check, default: None, labels: Vec::new(), trusted: false, owned: None }
}

/// A `fn` that gives `body`.
pub fn func(name: &str, params: Vec<Param>, body: Expr) -> Func {
    Func {
        info: info(name),
        params,
        result: body.ty.clone(),
        result_check: None,
        result_trusted: false,
        guards: Vec::new(),
        pre: Vec::new(),
        body: Body::Expr(body),
        post: Vec::new(),
        olds: Vec::new(),
        uses: Vec::new(),
        triggers: Vec::new(),
        budget: Budget::default(),
        memo: None,
        copy_of: None,
        view_of: None,
    }
}

/// A rule without guards that nothing calls from outside.
pub fn rule(name: &str, params: Vec<Param>, body: Expr) -> Rule {
    Rule {
        info: info(name),
        params,
        result: body.ty.clone(),
        result_check: None,
        result_trusted: false,
        kind: RuleKind::Rule,
        guards: Vec::new(),
        replay: None,
        pre: Vec::new(),
        body: Body::Expr(body),
        post: Vec::new(),
        olds: Vec::new(),
        uses: Vec::new(),
        triggers: Vec::new(),
        budget: Budget::default(),
        task: None,
        first_of: None,
        on_behalf: None,
        asked: Vec::new(),
    }
}

/// A program of these, with nothing to check. Change its tables for anything else.
pub fn lir(fns: Vec<Func>, rules: Vec<Rule>) -> Lir {
    let core = |name: &str, variants: [&str; 2]| {
        let variant = |v: &str| Variant { name: v.into(), fields: Vec::new(), height: 1 };
        let info = Info { module: ModuleId(0), qualified: format!("core.{name}"), ..info(name) };
        TypeDecl {
            info,
            builtin: true,
            recursive: false,
            layout: None,
            view_of: None,
            sentence: None,
            def: TypeDef::Sum { variants: variants.map(variant).into() },
        }
    };
    let module =
        |id, name: &str, path: &str| Module { id, name: name.into(), path: path.into(), vocabularies: Vec::new() };
    Lir {
        modules: vec![module(ModuleId(0), "core", ""), module(ModuleId(1), "m", "m.slg")],
        types: vec![core("Option", ["Some", "none"]), core("Result", ["Ok", "Err"])],
        claims: Vec::new(),
        consts: Vec::new(),
        states: Vec::new(),
        devices: Vec::new(),
        fns,
        rules,
        events: Vec::new(),
        flows: Vec::new(),
        rows: Vec::new(),
        queries: Vec::new(),
        tests: Vec::new(),
        laws: Vec::new(),
        checks: Vec::new(),
        apps: Vec::new(),
        handlers: Vec::new(),
        pretends: Vec::new(),
        kernel: None,
        durations: Vec::new(),
        patterns: Vec::new(),
        kinds: Vec::new(),
        vias: vec![Vec::new()],
        option_type: TypeId(0),
        result_type: TypeId(1),
        libraries: Vec::new(),
        sources: SourceMap::new(),
        labels: Labels::default(),
    }
}
