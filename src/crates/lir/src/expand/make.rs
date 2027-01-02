//! Nodes and declarations made by a pass: typed, at the place in the source that asked for them.

use crate::node::*;
use crate::program::*;
use crate::{DTy, LTy, Lir, Prim, names, walk};
use spec_lang_ir::{FnId, ModuleId, NONE_TAG, RuleId, RuleKind, SOME_TAG, StateId, TypeId};
use spec_lang_syntax::Span;
use std::collections::BTreeSet;

/// Where what is made comes from.
#[derive(Clone, Copy, Debug)]
pub(super) struct At {
    pub(super) span: Span,
    pub(super) via: Via,
}

/// `x`: a name and its type, a parameter or a field.
pub(super) type Named = (String, LTy);

pub(super) fn named(name: &str, ty: LTy) -> Named {
    (name.to_string(), ty)
}

/// A record made by a pass, with its fields by name.
#[derive(Clone, Debug)]
pub(super) struct Shape {
    pub(super) id: TypeId,
    fields: Vec<Named>,
}

impl Shape {
    pub(super) fn of(id: TypeId, fields: Vec<Named>) -> Shape {
        Shape { id, fields }
    }

    pub(super) fn ty(&self) -> LTy {
        LTy::Named(self.id)
    }

    fn index(&self, name: &str) -> (u32, &LTy) {
        let i = self.fields.iter().position(|(n, _)| n == name).unwrap_or(self.fields.len());
        debug_assert!(i < self.fields.len(), "no field {name}");
        (id32(i), self.fields.get(i).map_or(&LTy::Never, |(_, t)| t))
    }
}

/// A sum made by a pass.
#[derive(Clone, Debug)]
pub(super) struct Cases {
    pub(super) id: TypeId,
    variants: Vec<(String, Vec<Named>)>,
}

impl Cases {
    pub(super) fn ty(&self) -> LTy {
        LTy::Named(self.id)
    }
}

pub(super) fn id32(i: usize) -> u32 {
    u32::try_from(i).unwrap_or(u32::MAX)
}

/// Whether the key of an `@idempotent` has every parameter in it: then no call with other arguments comes with the same
/// one, and none is `KeyReused`.
pub(super) fn is_whole_call(key: &Expr, params: &[Named]) -> bool {
    let parts = if let ExprKind::Tuple(parts) = &key.kind { parts.as_slice() } else { std::slice::from_ref(key) };
    params.iter().all(|(name, _)| parts.iter().any(|k| matches!(&k.kind, ExprKind::Local(local) if local == name)))
}

impl At {
    pub(super) fn e(self, kind: ExprKind, ty: LTy) -> Expr {
        Expr { kind, ty, span: self.span, via: self.via }
    }
    pub(super) fn s(self, kind: StmtKind) -> Stmt {
        Stmt { kind, span: self.span, via: self.via }
    }
    pub(super) fn int(self, n: impl Into<i128>) -> Expr {
        self.e(ExprKind::Int(n.into()), LTy::Int)
    }
    pub(super) fn bool(self, b: bool) -> Expr {
        self.e(ExprKind::Bool(b), LTy::Bool)
    }
    pub(super) fn unit(self) -> Expr {
        self.e(ExprKind::Unit, LTy::Unit)
    }
    pub(super) fn local(self, (name, ty): &Named) -> Expr {
        self.e(ExprKind::Local(name.clone()), ty.clone())
    }
    /// The parameters of a declaration, as the arguments of a call with the same ones.
    pub(super) fn locals(self, of: &[Named]) -> Vec<Expr> {
        of.iter().map(|p| self.local(p)).collect()
    }
    pub(super) fn state(self, s: StateId, ty: &LTy) -> Expr {
        self.e(ExprKind::State(s), ty.clone())
    }
    pub(super) fn prim(self, op: Prim, args: Vec<Expr>, ty: LTy) -> Expr {
        self.e(ExprKind::Prim { op, args, fits: false, divides: false }, ty)
    }
    pub(super) fn add(self, a: Expr, b: impl Into<i128>) -> Expr {
        let ty = a.ty.clone();
        let b = self.e(ExprKind::Int(b.into()), ty.clone());
        self.prim(Prim::IntAdd, vec![a, b], ty)
    }
    pub(super) fn eq(self, a: Expr, b: Expr) -> Expr {
        self.prim(Prim::Eq, vec![a, b], LTy::Bool)
    }
    pub(super) fn not(self, a: Expr) -> Expr {
        self.prim(Prim::Not, vec![a], LTy::Bool)
    }
    pub(super) fn logic(self, op: Logic, a: Expr, b: Expr) -> Expr {
        self.e(ExprKind::Logic { op, left: Box::new(a), right: Box::new(b) }, LTy::Bool)
    }
    pub(super) fn if_else(self, cond: Expr, then: Expr, els: Expr) -> Expr {
        let ty = if then.ty == LTy::Never { els.ty.clone() } else { then.ty.clone() };
        self.e(ExprKind::If { cond: Box::new(cond), then: Box::new(then), els: Box::new(els) }, ty)
    }
    pub(super) fn call_fn(self, func: FnId, args: Vec<Expr>, ty: LTy) -> Expr {
        self.e(ExprKind::CallFn { func, args: args.into_iter().map(Some).collect() }, ty)
    }
    pub(super) fn call_rule(self, rule: RuleId, args: Vec<Expr>, ty: LTy) -> Expr {
        self.e(ExprKind::CallRule { rule, args: args.into_iter().map(Some).collect() }, ty)
    }
    pub(super) fn fail(self, name: &str) -> Expr {
        self.e(ExprKind::Fail { name: name.into(), ty: None, args: Vec::new() }, LTy::Never)
    }
    /// Several values as one: a tuple, or `0` where there are none, so that they can be a key and compared.
    pub(super) fn all_of(self, mut xs: Vec<Expr>) -> Expr {
        match xs.len() {
            0 => self.int(0),
            1 => xs.remove(0),
            _ => {
                let ty = all_of(xs.iter().map(|x| x.ty.clone()).collect());
                self.e(ExprKind::Tuple(xs), ty)
            }
        }
    }

    // ---- options, records, sums ----

    pub(super) fn some(self, x: Expr) -> Expr {
        let ty = LTy::option(x.ty.clone());
        self.e(ExprKind::Some(Box::new(x)), ty)
    }
    /// `[]` of a list type.
    pub(super) fn nothing(self, list: LTy) -> Expr {
        self.e(ExprKind::List(Vec::new()), list)
    }
    pub(super) fn none(self, of: LTy) -> Expr {
        self.e(ExprKind::None, LTy::option(of))
    }
    /// `match x { Some(name) => then; none => els; }`.
    pub(super) fn if_some(self, option: TypeId, x: Expr, name: &str, then: Expr, els: Expr) -> Expr {
        let LTy::Option(inner) = &x.ty else { return x };
        let tag = |tag| PatStep::Tag { path: Vec::new(), ty: option, tag };
        let path = vec![PathStep::VariantField { ty: option, tag: SOME_TAG, index: 0 }];
        let some = Pat { steps: vec![tag(SOME_TAG), PatStep::Bind { name: name.into(), path, ty: (**inner).clone() }] };
        let none = Pat { steps: vec![tag(NONE_TAG)] };
        self.choose(x, vec![Arm { pat: some, value: then }, Arm { pat: none, value: els }])
    }
    pub(super) fn choose(self, x: Expr, arms: Vec<Arm>) -> Expr {
        let ty = arms.iter().map(|a| &a.value.ty).find(|t| **t != LTy::Never).cloned().unwrap_or(LTy::Never);
        self.e(ExprKind::Match { scrutinee: Box::new(x), arms }, ty)
    }
    pub(super) fn record(self, of: &Shape, args: Vec<Expr>) -> Expr {
        debug_assert_eq!(args.len(), of.fields.len());
        self.e(ExprKind::Construct { ty: of.id, tag: None, args: args.into_iter().map(Some).collect() }, of.ty())
    }
    pub(super) fn field(self, of: &Shape, recv: Expr, name: &str) -> Expr {
        let (index, ty) = of.index(name);
        self.e(ExprKind::Field { recv: Box::new(recv), ty: of.id, index, name: name.into() }, ty.clone())
    }
    /// A copy with other values in these fields.
    pub(super) fn with(self, of: &Shape, recv: Expr, changes: Vec<(&str, Expr)>) -> Expr {
        let changes = changes.into_iter().map(|(n, x)| (of.index(n).0, x)).collect();
        self.e(ExprKind::With { recv: Box::new(recv), ty: of.id, changes }, of.ty())
    }
    pub(super) fn variant(self, of: &Cases, tag: usize, args: Vec<Expr>) -> Expr {
        let kind = if args.is_empty() {
            ExprKind::Variant { ty: of.id, tag: id32(tag) }
        } else {
            ExprKind::Construct { ty: of.id, tag: Some(id32(tag)), args: args.into_iter().map(Some).collect() }
        };
        self.e(kind, of.ty())
    }
    /// The arm of one variant; `value` gets its fields as locals `<name><tag>`, so that no two arms share one.
    pub(super) fn arm(self, of: &Cases, tag: usize, value: impl FnOnce(Vec<Expr>) -> Expr) -> Arm {
        let (ty, tag32) = (of.id, id32(tag));
        let fields = of.variants.get(tag).map_or(&[][..], |(_, fs)| fs);
        let names: Vec<Named> = fields.iter().map(|(n, t)| (format!("{n}{tag}"), t.clone())).collect();
        let mut steps = vec![PatStep::Tag { path: Vec::new(), ty, tag: tag32 }];
        steps.extend((0..).zip(&names).map(|(index, (name, t))| PatStep::Bind {
            name: name.clone(),
            path: vec![PathStep::VariantField { ty, tag: tag32, index }],
            ty: t.clone(),
        }));
        Arm { pat: Pat { steps }, value: value(self.locals(&names)) }
    }

    // ---- statements ----

    pub(super) fn let_(self, name: &str, value: Expr) -> (Named, Stmt) {
        self.bind(name, value, false)
    }
    pub(super) fn var(self, name: &str, value: Expr) -> (Named, Stmt) {
        self.bind(name, value, true)
    }
    fn bind(self, name: &str, value: Expr, mutable: bool) -> (Named, Stmt) {
        let ty = value.ty.clone();
        let of = named(name, ty.clone());
        (of, self.s(StmtKind::Let { name: name.into(), mutable, ty, check: None, value }))
    }
    pub(super) fn ret(self, value: Expr) -> Stmt {
        self.s(StmtKind::Return(Some(value)))
    }
    pub(super) fn when(self, cond: Expr, then: Vec<Stmt>) -> Stmt {
        self.s(StmtKind::If { cond, then: self.block(then), els: None })
    }
    pub(super) fn for_(self, (var, ty): &Named, iter: Expr, body: Vec<Stmt>) -> Stmt {
        self.s(StmtKind::For { var: var.clone(), ty: ty.clone(), iter, body: self.block(body) })
    }
    pub(super) fn block(self, stmts: Vec<Stmt>) -> Block {
        Block { stmts, ty: LTy::Unit, span: self.span }
    }
    /// The statements as a value of `ty`.
    pub(super) fn value(self, stmts: Vec<Stmt>, ty: LTy) -> Expr {
        self.e(ExprKind::Block(Block { stmts, ty: ty.clone(), span: self.span }), ty)
    }
    pub(super) fn assign(self, place: Place, value: Expr) -> Stmt {
        self.s(StmtKind::Assign { place, value })
    }
    pub(super) fn mutate(self, place: Place, op: Prim, args: Vec<Expr>) -> Stmt {
        self.s(StmtKind::Mutate { place, op, args, was: None })
    }
}

/// The type of [`At::all_of`].
pub(super) fn all_of(mut ts: Vec<LTy>) -> LTy {
    match ts.len() {
        0 => LTy::Int,
        1 => ts.remove(0),
        _ => LTy::Tuple(ts),
    }
}

/// A place of a kernel's state or of a local: what is written there has nothing to be checked against.
pub(super) fn place(root: PlaceRoot, path: Vec<PlaceStep>, ty: LTy) -> Place {
    Place { root, path, ty, check: None, trusted: false, key: None, around: Vec::new() }
}

pub(super) fn step(of: &Shape, name: &str) -> PlaceStep {
    PlaceStep::Field { ty: of.id, index: of.index(name).0 }
}

/// Adds declarations to the kernel's module.
pub(super) struct Making<'a> {
    pub(super) lir: &'a mut Lir,
    pub(super) module: ModuleId,
    pub(super) has_app: bool,
    /// Every name the program gives to a local.
    locals: BTreeSet<String>,
    /// Every name given in the module: `a.b.Life` and `a_b.Life` are one word as a function is written.
    names: BTreeSet<String>,
}

impl<'a> Making<'a> {
    pub(super) fn new(lir: &'a mut Lir, module: ModuleId, has_app: bool) -> Making<'a> {
        let locals = super::local_names(lir);
        Making { lir, module, has_app, locals, names: BTreeSet::new() }
    }
}

impl Making<'_> {
    /// A name no local of the program begins with.
    pub(super) fn unused(&self, name: &str) -> String {
        let mut name = name.to_string();
        while self.locals.iter().any(|l| l.starts_with(&name)) {
            name.push('_');
        }
        name
    }

    pub(super) fn at(&mut self, span: Span, strategy: &str) -> At {
        At { span, via: self.lir.via(Via::default(), strategy) }
    }

    /// A function that no module of the program declares, `next_every` of core, becomes one of the kernel, with all that
    /// it calls: a backend prints nothing else that core has.
    pub(super) fn adopt(&mut self, f: FnId, at: At) {
        if self.is_of_a_module(f) {
            return;
        }
        let name = self.lir.func(f).info.name.clone();
        let mut calls = Vec::new();
        self.lir.func(f).body.expr().into_iter().for_each(|body| {
            walk::exprs(body, &mut |e| {
                calls.extend(if let ExprKind::CallFn { func, .. } = e.kind { Some(func) } else { None })
            });
        });
        self.lir.fns[f.index()].info = self.info(at, &name);
        calls.into_iter().for_each(|f| self.adopt(f, at));
    }

    /// Whether a module of the program or of a library declares it, and not core.
    pub(super) fn is_of_a_module(&self, f: FnId) -> bool {
        let of = self.lir.func(f).info.module;
        self.lir.modules.iter().skip(1).any(|m| m.id == of)
    }

    fn info(&mut self, at: At, name: &str) -> Info {
        let mut name = name.to_string();
        while !self.names.insert(name.clone()) {
            name.push('_');
        }
        let module = &self.lir.modules[self.module.0 as usize];
        Info {
            module: self.module,
            qualified: format!("{}.{name}", module.name),
            name,
            is_pub: true,
            why: None,
            span: at.span,
            args: Vec::new(),
            place: None,
            assume: None,
            notes: Vec::new(),
            labels: Vec::new(),
            via: at.via,
        }
    }

    fn fields(of: &[Named]) -> Vec<Field> {
        let field = |(name, ty): &Named| Field {
            name: name.clone(),
            ty: ty.clone(),
            check: DTy::Unchecked(Box::new(ty.clone())),
            default: None,
            labels: Vec::new(),
        };
        of.iter().map(field).collect()
    }

    fn params(of: &[Named]) -> Vec<Param> {
        let param = |(name, ty): &Named| Param {
            name: name.clone(),
            ty: ty.clone(),
            check: DTy::Unchecked(Box::new(ty.clone())),
            default: None,
            labels: Vec::new(),
            trusted: true,
            owned: None,
        };
        of.iter().map(param).collect()
    }

    fn add_type(&mut self, at: At, name: &str, def: TypeDef) -> TypeId {
        let id = TypeId(id32(self.lir.types.len()));
        let info = self.info(at, name);
        self.lir.types.push(TypeDecl {
            info,
            builtin: false,
            recursive: false,
            layout: None,
            view_of: None,
            sentence: None,
            def,
        });
        id
    }

    pub(super) fn record(&mut self, at: At, name: &str, fields: Vec<Named>) -> Shape {
        let id = self.add_type(at, name, TypeDef::Record { fields: Self::fields(&fields) });
        Shape { id, fields }
    }

    pub(super) fn sum(&mut self, at: At, name: &str, variants: Vec<(String, Vec<Named>)>) -> Cases {
        let made =
            variants.iter().map(|(name, fs)| Variant { name: name.clone(), fields: Self::fields(fs), height: 1 });
        let id = self.add_type(at, name, TypeDef::Sum { variants: made.collect() });
        Cases { id, variants }
    }

    pub(super) fn state(&mut self, at: At, name: &str, ty: LTy, init: Option<Expr>) -> StateId {
        let id = StateId(id32(self.lir.states.len()));
        let check = DTy::Unchecked(Box::new(ty.clone()));
        let info = self.info(at, name);
        self.lir.states.push(State { info, ty, check, init, role: StateRole::Kernel, level: None });
        id
    }

    pub(super) fn func(&mut self, at: At, name: &str, params: &[Named], body: Expr) -> FnId {
        let id = FnId(id32(self.lir.fns.len()));
        let info = self.info(at, name);
        self.lir.fns.push(Func {
            info,
            params: Self::params(params),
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
        });
        id
    }

    pub(super) fn rule(&mut self, at: At, name: &str, params: &[Named], body: Expr) -> RuleId {
        let id = RuleId(id32(self.lir.rules.len()));
        let info = self.info(at, name);
        self.lir.rules.push(Rule {
            info,
            params: Self::params(params),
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
        });
        id
    }
}

/// `shop.orders.Life` as one name of the kernel's module, as a function or a state is written: `shop_orders_life`.
pub(super) fn flat(info: &Info) -> String {
    names::snake(&info.qualified)
}
