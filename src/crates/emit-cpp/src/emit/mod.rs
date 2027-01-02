//! From LIR nodes to C++ text. [`Gen`] knows the program's declarations and
//! their C++ names; [`Fx`] prints one body, keeping its locals and whether it
//! reached for the machine.

mod conform;
mod expr;
mod pattern;
mod prims;
mod stmt;
pub mod value;

use crate::contracts::Contracts;
use crate::family::Family;
use crate::headers::{Apart, Headers};
use crate::names::{Names, ident, is_another_name, namespace};
use crate::reach::Reach;
use spec_lang_diag::Diag;
use spec_lang_emit::Scopes;
use spec_lang_emit::marks::{Level, Mark, Marks, Taken};
use spec_lang_emit::project::location;
use spec_lang_ir::{ConstId, FnId, HandlerId, RuleId, StateId, TypeId};
use spec_lang_lir::eval::{Env, Machine};
use spec_lang_lir::facts::{Callee, Facts};
use spec_lang_lir::node::{Expr, ExprKind, PlaceRoot, StmtKind};
use spec_lang_lir::pending::UNPRINTED;
use spec_lang_lir::program::StateRole;
use spec_lang_lir::{DTy, Extern, Info, LTy, Lir, Param, State, TypeDef, walk};
use spec_lang_syntax::Span;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

/// A C++ expression with the precedence of its outermost operator: 16 a primary or postfix expression, down to 1 for a
/// comma.
pub use spec_lang_emit::Text as Code;

pub use expr::int_literal;
pub use stmt::Ret;

/// Who a body is that calls a rule. In a program in which something waits that decides what else the call is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Caller {
    /// A rule, or somebody in a program in which nothing waits: the call is a part of whatever goes on.
    #[default]
    Rule,
    Test,
    Task,
}

/// A span for text that comes from no one place of the source.
pub fn no_span() -> Span {
    Span::new(spec_lang_syntax::FileId(0), 0, 0)
}

/// The program-wide part of printing.
#[derive(Debug)]
pub struct Gen<'a> {
    pub lir: &'a Lir,
    pub facts: Facts,
    pub names: Names,
    pub errors: RefCell<Vec<Diag>>,
    /// Which declaration each piece of printed text comes from.
    marks: RefCell<Marks>,
    /// The parts of the runtime that some printed file includes.
    families: RefCell<BTreeSet<Family>>,
    /// Per `fn`: its body needs the machine (a state, a rule, a handler).
    fn_ctx: Vec<bool>,
    /// Per constant: it can stand in a header as its value.
    plain_consts: Vec<bool>,
    /// The defaults that are functions of their own.
    pub(crate) apart: BTreeMap<*const Expr, Apart<'a>>,
    pub headers: Headers,
}

impl<'a> Gen<'a> {
    pub fn new(lir: &'a Lir) -> Gen<'a> {
        let mut g = Gen {
            lir,
            facts: Facts::of(lir),
            names: Names::of(lir),
            errors: RefCell::new(Vec::new()),
            marks: RefCell::new(Marks::new()),
            families: RefCell::new(BTreeSet::new()),
            fn_ctx: vec![false; lir.fns.len()],
            plain_consts: Vec::new(),
            apart: BTreeMap::new(),
            headers: Headers::default(),
        };
        while g.find_fn_ctx() {}
        g.plain_consts = g.find_plain_consts();
        g.set_circles();
        while g.unmake_plain_consts() {}
        g.set_headers();
        g
    }

    /// A constant that needs a lambda, or one that is no value in a header, is none either; whether there was one.
    fn unmake_plain_consts(&mut self) -> bool {
        let stands = |value: &Expr| {
            let mut stands = self.stands_outside(value);
            walk::exprs(value, &mut |x| stands &= !matches!(x.kind, ExprKind::Const(c) if !self.const_is_plain(c)));
            stands
        };
        let consts = self.lir.consts.iter().zip(&self.plain_consts);
        let left: Vec<bool> = consts.map(|(c, plain)| *plain && stands(&c.value)).collect();
        let found = left != self.plain_consts;
        self.plain_consts = left;
        found
    }

    /// Whether `e` can be written outside every body: a lambda there may say neither `[&]` nor `[=]`, whatever it reads.
    fn stands_outside(&self, e: &Expr) -> bool {
        // What it refuses is said where `e` is printed.
        let refused = self.errors.borrow().len();
        let text = Fx::new(self, None, e.span).expr_typed(e);
        let stands = !["[&]", "[="].iter().any(|capture| text.contains(capture));
        self.errors.borrow_mut().truncate(refused);
        stands
    }

    /// One pass over every `fn`; whether one more needs the machine.
    fn find_fn_ctx(&mut self) -> bool {
        let mut found = false;
        for (i, d) in self.lir.fns.iter().enumerate() {
            let asked = crate::decls::asked(&d.guards).chain(Contracts::from(d).exprs());
            let mut parts = d.params.iter().filter_map(|p| p.default.as_ref()).chain(d.body.expr()).chain(asked);
            if !self.fn_ctx[i] && parts.any(|e| self.needs_ctx(e)) {
                self.fn_ctx[i] = true;
                found = true;
            }
        }
        found
    }

    /// The constants made of values, constructors and primitives alone, whose value never stops: evaluated here to
    /// know. One that calls a `fn` could run before what that `fn` reads is there.
    fn find_plain_consts(&self) -> Vec<bool> {
        let machine = Machine::nowhere(self.lir);
        let has_value = |e: &'a Expr| machine.fork().eval(&mut Env::default(), e).is_ok();
        let consts = self.lir.consts.iter().zip(&self.facts.consts);
        consts
            .map(|(c, fx)| {
                let calls = fx.calls.iter().any(|c| matches!(c, Callee::Fn(_) | Callee::Rule(_)));
                !calls && !self.needs_ctx(&c.value) && has_value(&c.value)
            })
            .collect()
    }

    /// Whether evaluating `e`, or a lambda it makes, needs the machine. No claim does: `check` refuses one that reads a
    /// state. A default does by a lambda alone.
    pub fn needs_ctx(&self, e: &Expr) -> bool {
        let mut needs = false;
        walk::exprs(e, &mut |x| {
            needs |= match &x.kind {
                ExprKind::State(_)
                | ExprKind::CallRule { .. }
                | ExprKind::Engine { .. }
                | ExprKind::Effect { .. }
                | ExprKind::EffectRead { .. } => true,
                ExprKind::CallFn { func, .. } => self.fn_ctx[func.index()],
                _ => false,
            }
        });
        walk::stmts(e, &mut |s| {
            if let StmtKind::Assign { place, .. } | StmtKind::Mutate { place, .. } = &s.kind {
                needs |= matches!(place.root, PlaceRoot::State(_));
            }
        });
        needs
    }

    /// Whether some call can nest without a limit the program sets.
    pub fn recurses(&self) -> bool {
        let fns = (0..).zip(&self.lir.fns).map(|(i, _)| Callee::Fn(FnId(i)));
        let mut all = fns.chain((0..).zip(&self.lir.rules).map(|(i, _)| Callee::Rule(RuleId(i))));
        all.any(|c| self.facts.is_recursive(c))
    }

    /// Whether a `fn` takes the machine as its first parameter.
    pub fn fn_ctx(&self, f: FnId) -> bool {
        self.fn_ctx[f.index()]
    }

    /// Whether `conform` to this type checks anything at run time.
    pub fn checks(&self, d: &DTy) -> bool {
        !self.facts.check_is_trivial(d) && self.has_claim(d, &mut BTreeSet::new())
    }

    /// Whether the type limits its values more than its C++ type does: a machine word has one that says all.
    fn has_claim(&self, d: &DTy, seen: &mut BTreeSet<TypeId>) -> bool {
        match d {
            DTy::Word(_) => false,
            DTy::Range { .. } | DTy::Between { .. } | DTy::FloatRange { .. } | DTy::Len { .. } | DTy::Where(..) => true,
            DTy::Named(id) => {
                seen.insert(*id)
                    && match &self.lir.ty(*id).def {
                        TypeDef::Alias { of } => self.has_claim(of, seen),
                        TypeDef::Record { fields } => fields.iter().any(|f| self.has_claim(&f.check, seen)),
                        TypeDef::Sum { variants } => {
                            variants.iter().flat_map(|v| &v.fields).any(|f| self.has_claim(&f.check, seen))
                        }
                        TypeDef::RuleSet { .. } | TypeDef::Template => false,
                    }
            }
            _ => d.inside().into_iter().any(|t| self.has_claim(t, seen)),
        }
    }

    /// The includes of the runtime's parts a file needs, but those of `had`.
    pub fn family_includes(&self, needs: &Reach, had: Option<&Reach>) -> String {
        let new = needs.families.iter().filter(|f| had.is_none_or(|h| !h.families.contains(f)));
        self.families.borrow_mut().extend(&needs.families);
        new.map(|f| format!("#include \"{}\"\n", f.header())).collect()
    }

    /// The parts of the runtime the printed files include.
    pub fn families(&self) -> Vec<Family> {
        crate::family::closed(self.families.borrow().iter().copied())
    }

    /// Where a declaration is written: `todo/board.slg:16`.
    pub fn location(&self, info: &Info) -> String {
        location(self.lir, info.span)
    }

    /// The text printed for a declaration, marked as its.
    pub fn marked(&self, kind: &'static str, info: &Info, text: &str) -> String {
        let mark = Mark { level: Level::Decl, kind, decl: info.qualified.clone(), origin: self.location(info) };
        self.marks.borrow_mut().around(mark, text)
    }

    /// A file's text without its marks, and where they were.
    pub fn unmarked(&self, text: &str) -> Result<Taken, String> {
        self.marks.borrow().take(text)
    }

    /// An operation of a handler, as a member of its class.
    pub fn op_name(&self, h: HandlerId, op: u32) -> &str {
        self.names.handlers[h.index()].ops.get(op as usize).map_or("", String::as_str)
    }

    /// Whether an operation is handed the machine: a pretend that answers it reads the clock.
    pub fn op_ctx(&self, h: HandlerId, op: u32) -> bool {
        let mut arms = self.lir.answers(h).into_iter().filter_map(|p| p.arms.get(op as usize)?.as_ref());
        arms.any(|arm| self.needs_ctx(&arm.body))
    }

    /// Whether a field is kept in an `rt::Box`.
    pub fn is_boxed(&self, t: TypeId, tag: Option<u32>, field: u32) -> bool {
        self.facts.is_boxed(t, tag, field)
    }

    /// `base.field`, through its box when it has one.
    pub fn field(&self, base: &str, t: TypeId, tag: Option<u32>, index: u32) -> String {
        let name = self.field_name(t, tag, index);
        if self.is_boxed(t, tag, index) { format!("(*{base}.{name})") } else { format!("{base}.{name}") }
    }

    pub fn field_name(&self, t: TypeId, tag: Option<u32>, index: u32) -> &str {
        let fields = self.names.fields[t.index()].get(tag.unwrap_or(0) as usize);
        fields.and_then(|fs| fs.get(index as usize)).map_or("", String::as_str)
    }

    pub fn unsupported(&self, span: Span, what: impl std::fmt::Display) {
        self.errors.borrow_mut().push(Diag::unsupported(span, format!("the C++ printer does not print {what}")));
    }

    pub fn module_ns(&self, module: spec_lang_ir::ModuleId) -> String {
        namespace(&self.lir.modules[module.index()].name)
    }

    /// A sum whose variants all have no fields: an `enum class`.
    pub fn is_enum(&self, t: TypeId) -> bool {
        let d = self.lir.ty(t);
        !d.builtin && matches!(&d.def, TypeDef::Sum { variants } if variants.iter().all(|v| v.fields.is_empty()))
    }

    pub fn type_name(&self, t: TypeId) -> String {
        if let Some(name) = of_runtime(self.lir, t) {
            return name.into();
        }
        let d = self.lir.ty(t);
        format!("{}::{}", self.module_ns(d.info.module), self.names.types[t.index()])
    }

    pub fn variant_name(&self, t: TypeId, tag: u32) -> String {
        if let (Some(name), TypeDef::Sum { variants }) = (of_runtime(self.lir, t), &self.lir.ty(t).def) {
            return format!("{name}::{}", variants[tag as usize].name);
        }
        let name = self.names.variants[t.index()].get(tag as usize).map_or("", String::as_str);
        format!("{}::{name}", self.type_name(t))
    }

    /// The function that says whether a value conforms to a declared type with claims. A record's or a sum's is
    /// found by the type of its argument; an alias has no type of its own, so its function has a name.
    pub fn valid_name(&self, t: TypeId) -> String {
        let d = self.lir.ty(t);
        if !is_another_name(d) {
            return "valid".into();
        }
        format!("{}::{}", self.module_ns(d.info.module), self.names.valid[t.index()])
    }

    pub fn fn_name(&self, f: FnId) -> String {
        format!("{}::{}", self.module_ns(self.lir.func(f).info.module), self.names.fns[f.index()])
    }

    pub fn rule_name(&self, r: RuleId) -> String {
        format!("{}::{}", self.module_ns(self.lir.rule(r).info.module), self.names.rules[r.index()])
    }

    /// The namespace of a library's foreign functions; those of no library stand in the outer one.
    pub fn foreign_ns(&self, library: &str) -> String {
        self.names.foreign.libraries.get(library).map_or("foreign".into(), |name| format!("foreign::{name}"))
    }

    /// The function a foreign declaration is bound to.
    pub fn foreign_name(&self, x: &Extern) -> String {
        format!("{}::{}", self.foreign_ns(&x.library), self.foreign_symbol(x))
    }

    pub fn foreign_symbol(&self, x: &Extern) -> &str {
        self.names.foreign.symbols.get(&(x.library.clone(), x.symbol.clone())).map_or("", String::as_str)
    }

    /// The rule's number, as generated code names it.
    pub fn rule_const(&self, r: RuleId) -> String {
        format!("program::rule::{}", self.names.rule_numbers[r.index()])
    }

    /// A plain constant is an `inline const`; any other is a function with a static.
    pub fn const_is_plain(&self, c: ConstId) -> bool {
        self.plain_consts[c.index()]
    }

    pub fn const_ref(&self, c: ConstId) -> String {
        let d = self.lir.constant(c);
        let name = format!("{}::{}", self.module_ns(d.info.module), self.names.consts[c.index()]);
        if self.const_is_plain(c) { name } else { format!("{name}()") }
    }

    pub fn state_field(&self, s: StateId) -> &str {
        &self.names.states[s.index()]
    }

    /// Where the machine has a state: `world.orders`, or `kernel.queue` of one that no program sees.
    pub fn member(&self, s: StateId) -> String {
        let of = if self.lir.state(s).role == StateRole::Kernel { "kernel" } else { "world" };
        format!("{of}.{}", self.state_field(s))
    }

    /// The states of a role, by number.
    pub fn states(&self, role: StateRole) -> impl Iterator<Item = (StateId, &'a State)> {
        (0..).map(StateId).zip(&self.lir.states).filter(move |(_, s)| s.role == role)
    }

    /// The states of a world: the program's, and the ledgers of its owned values.
    pub fn world_states(&self) -> impl Iterator<Item = (StateId, &'a State)> {
        (0..).map(StateId).zip(&self.lir.states).filter(|(_, s)| s.role != StateRole::Kernel)
    }

    pub fn ty(&self, t: &LTy) -> String {
        match t {
            LTy::Unit => "rt::Unit".into(),
            LTy::Bool => "bool".into(),
            LTy::Int => "rt::Int".into(),
            LTy::Text => "rt::Text".into(),
            LTy::Time => "rt::Time".into(),
            LTy::Decimal { scale } => format!("rt::Decimal<{scale}>"),
            LTy::Exact => "rt::Exact".into(),
            LTy::Word(w) => value::word(*w).into(),
            LTy::Id(_) => "rt::Id".into(),
            LTy::Date => "rt::Date".into(),
            LTy::Url => "rt::Url".into(),
            LTy::Token => "rt::Token".into(),
            LTy::Float => "rt::Float".into(),
            LTy::Bytes => "rt::Bytes".into(),
            LTy::Qty(of, dim) => format!("rt::Quantity<{}, {}>", self.ty(of), value::unit(dim)),
            LTy::Regex => "rt::Regex".into(),
            LTy::Outcome(t) => format!("rt::Outcome<{}>", self.ty(t)),
            LTy::Data => UNPRINTED.into(),
            LTy::Named(id) => self.type_name(*id),
            LTy::Option(t) => format!("rt::Option<{}>", self.ty(t)),
            LTy::List(t) => format!("rt::List<{}>", self.ty(t)),
            LTy::Array(t, n) => format!("rt::Array<{}, {n}>", self.ty(t)),
            LTy::Atomic(t) => format!("rt::Shared<{}>", self.ty(t)),
            LTy::Set(t) => format!("rt::Set<{}>", self.ty(t)),
            LTy::Map(k, v) => format!("rt::Map<{}, {}>", self.ty(k), self.ty(v)),
            LTy::Tuple(ts) => format!("std::tuple<{}>", ts.iter().map(|t| self.ty(t)).collect::<Vec<_>>().join(", ")),
            LTy::Range(of) if **of == LTy::Int => "rt::Range".into(),
            LTy::Range(of) => format!("rt::Interval<{}>", self.ty(of)),
            LTy::Func(ps, r) => {
                format!(
                    "std::function<{}({})>",
                    self.ty(r),
                    ps.iter().map(|p| self.param_ty(p)).collect::<Vec<_>>().join(", ")
                )
            }
            LTy::Event(_) => "rt::Event".into(),
            LTy::Reply(_) => "rt::Reply".into(),
            LTy::Failure => "rt::Failure".into(),
            LTy::Step(_) => "rt::Step<program::World>".into(),
            LTy::World => "program::World".into(),
            LTy::Trace(_) => "rt::Trace<program::World>".into(),
            LTy::Never => "rt::Never".into(),
        }
    }

    /// A declared type by the names the program gave: an alias is its `using`.
    pub fn dty(&self, d: &DTy) -> String {
        match d {
            DTy::Unit => "rt::Unit".into(),
            DTy::Bool => "bool".into(),
            DTy::Int | DTy::Range { .. } => "rt::Int".into(),
            DTy::Text => "rt::Text".into(),
            DTy::Time => self.ty(&LTy::Time),
            DTy::Decimal { scale } => self.ty(&LTy::Decimal { scale: *scale }),
            DTy::Exact => self.ty(&LTy::Exact),
            DTy::Word(w) => value::word(*w).into(),
            DTy::Id(brand) => self.ty(&LTy::Id(brand.clone())),
            DTy::Date => self.ty(&LTy::Date),
            DTy::Url => self.ty(&LTy::Url),
            DTy::Token => self.ty(&LTy::Token),
            DTy::Float => self.ty(&LTy::Float),
            DTy::Bytes => self.ty(&LTy::Bytes),
            DTy::Qty(of, dim) => format!("rt::Quantity<{}, {}>", self.dty(of), value::unit(dim)),
            DTy::Func(ps, r) => self.ty(&LTy::Func(ps.clone(), r.clone())),
            DTy::Regex => self.ty(&LTy::Regex),
            DTy::Data => UNPRINTED.into(),
            DTy::Named(id) => match &self.lir.ty(*id).def {
                TypeDef::RuleSet { .. } => "rt::Event".into(),
                _ => self.type_name(*id),
            },
            DTy::Option(t) => format!("rt::Option<{}>", self.dty(t)),
            DTy::List(t) => format!("rt::List<{}>", self.dty(t)),
            DTy::Array(t, n) => format!("rt::Array<{}, {n}>", self.dty(t)),
            DTy::Atomic(t) => format!("rt::Shared<{}>", self.dty(t)),
            DTy::Set(t) => format!("rt::Set<{}>", self.dty(t)),
            DTy::Map(k, v) => format!("rt::Map<{}, {}>", self.dty(k), self.dty(v)),
            DTy::Tuple(ts) => format!("std::tuple<{}>", ts.iter().map(|t| self.dty(t)).collect::<Vec<_>>().join(", ")),
            DTy::Where(of, _) | DTy::Between { of, .. } | DTy::FloatRange { of, .. } | DTy::Len { of, .. } => {
                self.dty(of)
            }
            DTy::Trace(_) => "rt::Trace<program::World>".into(),
            DTy::Unchecked(t) => self.ty(t),
        }
    }

    /// The type of the numbers a range type is a range of.
    pub fn number_type(&self, d: &DTy) -> LTy {
        match d {
            DTy::Time => LTy::Time,
            DTy::Decimal { scale } => LTy::Decimal { scale: *scale },
            DTy::Word(w) => LTy::Word(*w),
            DTy::Id(brand) => LTy::Id(brand.clone()),
            DTy::Date => LTy::Date,
            DTy::Float => LTy::Float,
            DTy::Qty(of, dim) => LTy::Qty(Box::new(self.number_type(of)), dim.clone()),
            DTy::Between { of, .. } | DTy::FloatRange { of, .. } | DTy::Where(of, _) => self.number_type(of),
            DTy::Named(id) => match &self.lir.ty(*id).def {
                TypeDef::Alias { of } => self.number_type(of),
                _ => LTy::Int,
            },
            _ => LTy::Int,
        }
    }

    /// Small values travel by value, the rest by reference to const.
    pub fn by_value(&self, t: &LTy) -> bool {
        match t.bare() {
            LTy::Unit | LTy::Bool | LTy::Int | LTy::Float => true,
            LTy::Range(of) => self.by_value(of),
            LTy::Named(id) => self.is_enum(*id),
            // A reference is right for any other type.
            _ => false,
        }
    }

    pub fn param_ty(&self, t: &LTy) -> String {
        if self.by_value(t) { self.ty(t) } else { format!("const {}&", self.ty(t)) }
    }

    /// A parameter's type as declared (`const Title&`), passed as its erased type asks.
    pub fn param_dty(&self, t: &LTy, d: &DTy) -> String {
        // No declaration says `Exact`, a decimal nobody has rounded.
        fn has_exact(t: &LTy) -> bool {
            *t == LTy::Exact || t.inside().into_iter().any(has_exact)
        }
        let unnamed = matches!(t, LTy::Func(..) | LTy::Step(_) | LTy::Event(_) | LTy::Reply(_) | LTy::World);
        let name = if unnamed || has_exact(t) { self.ty(t) } else { self.dty(d) };
        if self.by_value(t) { name } else { format!("const {name}&") }
    }

    /// The first parameter from which every later one has a closed default, a C++ default argument. Arguments before it
    /// are always written at the call.
    pub fn first_cpp_default(&self, params: &[Param]) -> usize {
        let stands = |d: &Expr| closed(d) && !self.needs_ctx(d) && self.stands_outside(d);
        params.iter().rposition(|p| !p.default.as_ref().is_some_and(stands)).map_or(0, |i| i + 1)
    }

    /// How many arguments a call writes: the last are left to the defaults of the C++ function.
    pub fn written(&self, params: &[Param], args: &[Option<Expr>]) -> usize {
        let given = args.iter().rposition(Option::is_some).map_or(0, |i| i + 1);
        if given == params.len() { given } else { given.max(self.first_cpp_default(params)) }
    }

    /// The defaults whose text stands in that of `e`, for what `e` leaves out. One that stands apart is called there.
    pub fn written_for(&self, e: &Expr) -> Vec<&'a Expr> {
        let of_call = |params: &'a [Param], args: &[Option<Expr>]| -> Vec<&'a Expr> {
            if args.iter().all(Option::is_some) {
                return Vec::new();
            }
            let given = params.iter().zip(args).take(self.written(params, args));
            given.filter(|(_, a)| a.is_none()).filter_map(|(p, _)| p.default.as_ref()).collect()
        };
        let mut all = match &e.kind {
            ExprKind::CallFn { func, args } => of_call(&self.lir.func(*func).params, args),
            ExprKind::CallRule { rule, args } => of_call(&self.lir.rule(*rule).params, args),
            ExprKind::Construct { ty, tag, args } => {
                let left_out = self.fields(*ty, *tag).iter().zip(args).filter(|(_, a)| a.is_none());
                left_out
                    .filter(|(f, _)| self.default_in_struct(f).is_none())
                    .filter_map(|(f, _)| f.default.as_ref())
                    .collect()
            }
            _ => Vec::new(),
        };
        all.retain(|d| !self.is_apart(d));
        all
    }

    /// A field's default when it stands in the struct. One that makes a value of a type that can hold itself, or a
    /// collection of them, could need its own struct whole there: it is written where a constructor leaves it out.
    pub fn default_in_struct<'f>(&self, field: &'f spec_lang_lir::Field) -> Option<&'f Expr> {
        let default = field.default.as_ref()?;
        if self.is_apart(default) {
            return Some(default);
        }
        let mut recursive = self.lir.holds_recursive(&field.check);
        walk::exprs(default, &mut |x| {
            if let ExprKind::Construct { ty, .. } | ExprKind::Variant { ty, .. } = &x.kind {
                recursive |= self.lir.ty(*ty).recursive;
            }
        });
        (!recursive).then_some(default)
    }

    pub fn fields(&self, t: TypeId, tag: Option<u32>) -> &'a [spec_lang_lir::Field] {
        match (&self.lir.ty(t).def, tag) {
            (TypeDef::Record { fields }, None) => fields,
            (TypeDef::Sum { variants }, Some(tag)) => {
                variants.get(tag as usize).map(|v| v.fields.as_slice()).unwrap_or(&[])
            }
            _ => &[],
        }
    }
}

/// One body being printed.
#[derive(Debug)]
pub struct Fx<'g, 'a> {
    pub g: &'g Gen<'a>,
    /// Source name to C++ text; each with the number of its declaration.
    locals: Scopes<u32>,
    /// How this body names the machine, when it has one.
    ctx: Option<String>,
    pub caller: Caller,
    pub ctx_used: bool,
    declared: u32,
    /// The declarations the printed body reads.
    read: BTreeSet<u32>,
    /// The members of its object that the printed body names.
    members: BTreeSet<String>,
    /// Where the body is declared, for a diagnostic.
    pub span: Span,
}

/// The number of the machine's mark: it is a parameter like any other.
const MACHINE: &str = "ctx";

/// The number of every member of an object: none is declared here.
const MEMBER: u32 = u32::MAX;

/// The machine as a function's first parameter.
pub fn machine_param() -> String {
    format!("\u{1}{MACHINE}\u{2}program::Machine& ctx")
}

/// A local as its declaration writes it: `mark` stands before the type, and [`Fx::resolve`] settles it.
#[derive(Clone, Debug)]
pub struct Declared {
    pub mark: String,
    pub name: String,
    number: u32,
}

impl<'g, 'a> Fx<'g, 'a> {
    pub fn new(g: &'g Gen<'a>, ctx: Option<&str>, span: Span) -> Fx<'g, 'a> {
        Fx {
            g,
            locals: Scopes::new("_"),
            ctx: ctx.map(str::to_string),
            caller: Caller::Rule,
            ctx_used: false,
            declared: 0,
            read: BTreeSet::new(),
            members: BTreeSet::new(),
            span,
        }
    }

    /// The printed body with every mark settled: `[[maybe_unused]] ` where nothing read the local.
    pub fn resolve(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some((before, after)) = rest.split_once('\u{1}') {
            out.push_str(before);
            let (id, next) = after.split_once('\u{2}').unwrap_or((after, ""));
            let is_read = if id == MACHINE { self.ctx_used } else { id.parse().is_ok_and(|n| self.read.contains(&n)) };
            if !is_read {
                out.push_str("[[maybe_unused]] ");
            }
            rest = next;
        }
        out.push_str(rest);
        out
    }

    /// A C++ name this body may not give a local: one its surroundings already use.
    pub fn reserve(&mut self, name: &str) {
        self.locals.reserve(name);
    }

    pub fn push_scope(&mut self) {
        self.locals.push();
    }
    pub fn pop_scope(&mut self) {
        self.locals.pop();
    }

    /// A source local under a C++ name nothing in sight has, visible until its scope ends.
    pub fn declare(&mut self, name: &str) -> Declared {
        self.declared += 1;
        let mark = format!("\u{1}{}\u{2}", self.declared);
        Declared { mark, name: self.locals.bind(name, &ident(name), self.declared), number: self.declared }
    }

    /// The C++ name of a local that this body reads, whatever its name stands for by now.
    pub fn read(&mut self, local: &Declared) -> String {
        self.read.insert(local.number);
        local.name.clone()
    }

    /// A source local that is some C++ expression (a claim's `self`).
    pub fn bind(&mut self, name: &str, text: &str) {
        self.locals.bind_as(name, text, 0);
    }

    /// A source local that is a member of the object whose body this is: a pretend's configuration, its state.
    pub fn bind_member(&mut self, name: &str, member: &str) {
        self.locals.bind_as(name, member, MEMBER);
    }

    /// A name of the printer's own.
    pub fn fresh(&mut self, base: &str) -> String {
        self.locals.fresh(base)
    }

    pub fn local(&mut self, name: &str) -> String {
        match self.locals.lookup(name) {
            Some(l) => {
                self.read.insert(l.data);
                if l.data == MEMBER {
                    self.members.insert(l.text.clone());
                }
                l.text.clone()
            }
            None => {
                self.g.unsupported(self.span, format!("`{name}`: no local of that name is in scope here"));
                ident(name)
            }
        }
    }

    /// The machine, where this body has one.
    pub fn ctx(&mut self, span: Span) -> String {
        self.ctx_used = true;
        match &self.ctx {
            Some(c) => c.clone(),
            None => {
                self.g.unsupported(span, "a state, a rule or a handler reached from a body that has no machine");
                "ctx".into()
            }
        }
    }
}

/// Whether an expression reads no local. A closed default can stand anywhere, and C++ may evaluate it in an order of its
/// own: `check` evaluates each one, so it gives a value, the same every time.
pub fn closed(e: &Expr) -> bool {
    walk::locals(e).read.is_empty()
}

/// The types of core that are the runtime's own.
pub fn of_runtime(lir: &Lir, t: TypeId) -> Option<&'static str> {
    match lir.ty(t).info.qualified.as_str() {
        "core.Rounding" => Some("rt::Rounding"),
        "core.Leg" => Some("rt::Leg"),
        _ => None,
    }
}

/// `todo.board` is written in `todo/board.slg`.
pub fn file_of(lir: &Lir, module: spec_lang_ir::ModuleId) -> String {
    format!("{}.slg", lir.modules[module.index()].name.replace('.', "/"))
}
