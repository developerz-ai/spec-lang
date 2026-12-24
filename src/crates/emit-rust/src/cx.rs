//! What every part of the printer reads: the LIR and its facts, names, Rust types, and what printing one file asks of
//! another (checks of declared types, generators, writes to undo).

use crate::moves::Moves;
use crate::names::{Names, of_core};
use crate::undo::Writes;
use crate::value::Units;
use spec_lang_diag::Diag;
use spec_lang_emit::marks::{Level, Mark, Marks, is_mark};
use spec_lang_emit::model::Ask;
use spec_lang_emit::names::{Unique, type_word};
use spec_lang_emit::project::location;
use spec_lang_ir::{ConstId, FnId, ModuleId, StateId, TypeId};
use spec_lang_lir::facts::{Effects, Facts};
use spec_lang_lir::node::{Expr, ExprKind, Lambda, Pat, PatStep, StmtKind};
use spec_lang_lir::pending::UNPRINTED;
use spec_lang_lir::walk::Piece;
use spec_lang_lir::{Body, ClaimId, DTy, Field, Info, LTy, Lir, Param, StateRole, TypeDef, walk};
use std::collections::BTreeSet;

/// The declared types a file has a function for, each with the function's name.
#[derive(Debug)]
pub struct Registry {
    pub items: Vec<(DTy, String)>,
    names: Unique,
    prefix: &'static str,
}

impl Registry {
    /// Its functions are named after their types, after `prefix`.
    fn new(prefix: &'static str) -> Self {
        Registry { items: Vec::new(), names: Unique::new("_"), prefix }
    }

    /// Without these names, which something beside it has.
    fn beside(mut self, taken: &[&str]) -> Self {
        for name in taken {
            self.names.take(name);
        }
        self
    }

    /// The function's name, registering it on first use.
    pub fn name(&mut self, lir: &Lir, d: &DTy) -> String {
        if let Some((_, n)) = self.items.iter().find(|(x, _)| x == d) {
            return n.clone();
        }
        let n = self.names.take(&crate::names::ident(&format!("{}{}", self.prefix, type_word(lir, d))));
        self.items.push((d.clone(), n.clone()));
        n
    }
}

/// Which mode a printed program runs in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Checks only: handlers run their pretend, foreign bodies block.
    Tests,
    /// An app: handlers run their pretend in checks and the library runtime in the app; foreign bodies call it.
    App,
}

#[derive(Debug)]
pub struct Cx<'a> {
    pub lir: &'a Lir,
    pub facts: Facts,
    pub names: Names,
    /// The reads of a local that give its value away.
    pub moves: Moves,
    pub pretends: crate::pretend::Types,
    /// The names the program gives, and the units it counts in.
    pub spoken: BTreeSet<String>,
    pub units: Units,
    pub mode: Mode,
    pub conforms: Registry,
    pub gens: Registry,
    /// The errors whose data somebody reads: a pattern, or the store of an app.
    pub errors: BTreeSet<String>,
    /// The operations that a library makes in this app.
    pub asks: Vec<Ask>,
    /// The types in whose values something is seen (`seen.rs`).
    pub sees: Registry,
    pub writes: Writes,
    /// The declarations of the file being printed.
    pub marks: Marks,
    pub diags: Vec<Diag>,
}

/// Whether code with these effects is given the machine: for a state, an operation, or a function value it calls.
fn needs_m(fx: &Effects) -> bool {
    fx.needs_machine() || fx.applies
}

impl<'a> Cx<'a> {
    pub fn new(lir: &'a Lir, mode: Mode) -> Self {
        Cx {
            lir,
            facts: Facts::of(lir),
            names: Names::new(lir),
            moves: Moves::of(lir),
            pretends: crate::pretend::Types::of(lir),
            spoken: crate::value::spoken(lir),
            units: Units::of(lir),
            mode,
            conforms: Registry::new(""),
            // The fields of `Typed` go by these names, beside its lists of numbers.
            gens: Registry::new("").beside(&["times", "dates", "amounts", "floats"]),
            errors: crate::pat::errors_read(lir),
            asks: Vec::new(),
            sees: Registry::new("see_"),
            writes: Writes::default(),
            marks: Marks::new(),
            diags: Vec::new(),
        }
    }

    /// Where a declaration is written: `todo/board.slg:16`.
    pub fn origin(&self, info: &Info) -> String {
        location(self.lir, info.span)
    }

    /// The items printed for a declaration, marked as its.
    pub fn marked(&mut self, kind: &'static str, info: &Info, items: &str) -> String {
        let mark = Mark { level: Level::Decl, kind, decl: info.qualified.clone(), origin: self.origin(info) };
        self.marks.around(mark, items)
    }

    pub fn unsupported(&mut self, span: spec_lang_syntax::Span, msg: impl Into<String>) {
        self.diags.push(Diag::error("E-UNSUPPORTED", span, msg));
    }

    // ---- types ----

    /// The Rust type of an `LTy`, written from module `from`.
    pub fn ty(&self, t: &LTy, from: Option<ModuleId>) -> String {
        match t {
            LTy::Unit => "()".into(),
            LTy::Bool => "bool".into(),
            LTy::Int => "Int".into(),
            LTy::Text => "String".into(),
            LTy::Time => self.runtime_type("Time"),
            LTy::Decimal { scale } => format!("{}<{scale}>", self.runtime_type("Decimal")),
            LTy::Exact => self.runtime_type("Exact"),
            LTy::Word(w) => w.name().into(),
            LTy::Id(_) => self.runtime_type("Id"),
            LTy::Date => self.runtime_type("Date"),
            LTy::Url => self.runtime_type("Url"),
            LTy::Token => self.runtime_type("Token"),
            LTy::Float => self.runtime_type("Float"),
            LTy::Bytes => self.runtime_type("Bytes"),
            LTy::Qty(..) => format!("crate::units::{}", self.units.name(t)),
            LTy::Regex => self.runtime_type("Regex"),
            LTy::Outcome(x) => format!("Result<{}, Failure>", self.ty(x, from)),
            LTy::Data => UNPRINTED.into(),
            LTy::Named(id) if *id == self.lir.option_type => "Opt<()>".into(),
            LTy::Named(id) if *id == self.lir.result_type => "crate::machine::Reply".into(),
            LTy::Named(id) => self.type_path(*id, from),
            LTy::Option(x) => format!("Opt<{}>", self.ty(x, from)),
            LTy::List(x) => format!("Vec<{}>", self.ty(x, from)),
            LTy::Array(x, n) => format!("[{}; {n}]", self.ty(x, from)),
            LTy::Atomic(x) => format!("rt::atomic::Atomic<{}>", self.ty(x, from)),
            LTy::Set(x) => format!("BTreeSet<{}>", self.ty(x, from)),
            LTy::Map(k, v) => format!("BTreeMap<{}, {}>", self.ty(k, from), self.ty(v, from)),
            LTy::Tuple(xs) => self.tuple_ty(xs, from),
            LTy::Range(of) if **of == LTy::Int => "Range".into(),
            LTy::Range(of) => format!("{}<{}>", self.runtime_type("Interval"), self.ty(of, from)),
            LTy::Func(ps, r) => format!("Fun<Machine, {}, {}>", self.tuple_ty(ps, from), self.ty(r, from)),
            LTy::Event(_) => "crate::machine::Event".into(),
            LTy::Reply(_) => "crate::machine::Reply".into(),
            LTy::Failure => "rt::Failure".into(),
            LTy::Step(_) => "crate::machine::Step".into(),
            LTy::World => "crate::machine::Moment".into(),
            LTy::Trace(_) => "crate::machine::Trace".into(),
            LTy::Never => "Never".into(),
        }
    }

    pub fn tuple_ty(&self, xs: &[LTy], from: Option<ModuleId>) -> String {
        match xs {
            [] => "()".into(),
            [x] => format!("({},)", self.ty(x, from)),
            xs => format!("({})", xs.iter().map(|x| self.ty(x, from)).collect::<Vec<_>>().join(", ")),
        }
    }

    /// A type of the runtime's (`value::TYPES`): by its name alone, unless the program gives that name to something.
    pub fn runtime_type(&self, name: &str) -> String {
        match crate::value::TYPES.iter().find(|(n, _)| *n == name) {
            Some((_, file)) if self.spoken.contains(name) => format!("rt::{file}::{name}"),
            _ => name.into(),
        }
    }

    /// Where the machine has a state: `world.orders`, or `kernel.queue` of one that no program sees.
    pub fn state(&self, s: StateId) -> String {
        let of = if self.lir.state(s).role == StateRole::Kernel { "kernel" } else { "world" };
        format!("{of}.{}", self.names.state(s))
    }

    pub fn type_path(&self, id: TypeId, from: Option<ModuleId>) -> String {
        let d = self.lir.ty(self.lir.values_of(id));
        if let Some(own) = of_core(d) {
            return self.runtime_type(own);
        }
        self.names.path(from, d.info.module, self.names.ty(id))
    }

    /// Whether a value of the type is `Copy` in Rust (read without `.clone()`).
    pub fn copy(&self, t: &LTy) -> bool {
        match t.bare() {
            LTy::Unit | LTy::Bool | LTy::Int | LTy::Exact | LTy::Float | LTy::Never => true,
            LTy::Range(of) | LTy::Array(of, _) => self.copy(of),
            LTy::Tuple(xs) => xs.iter().all(|x| self.copy(x)),
            LTy::Named(t) => of_core(self.lir.ty(*t)).is_some_and(|own| own != "Dead"),
            // A clone too many is right for any other type.
            _ => false,
        }
    }

    /// How many bytes a value of the type takes in place, at most.
    pub fn size(&self, t: &LTy) -> usize {
        let whole = |n: usize| n.next_multiple_of(16);
        let fields = |fields: &[Field], ty: TypeId, tag: Option<u32>| {
            let one = |(i, f): (u32, &Field)| match () {
                () if self.is_boxed(ty, tag, i) => 16,
                () if tag.is_none() && self.is_word(ty, i) => 8,
                () => whole(self.size(&f.ty)),
            };
            whole((0..).zip(fields).map(one).sum::<usize>())
        };
        match t.bare() {
            LTy::Unit | LTy::Never => 0,
            LTy::Bool | LTy::Word(_) | LTy::Atomic(_) | LTy::Float | LTy::Func(..) | LTy::Regex => 8,
            LTy::Int => 16,
            LTy::Exact | LTy::Text | LTy::Bytes | LTy::List(_) | LTy::Set(_) | LTy::Map(..) => 32,
            LTy::Array(x, n) => whole(self.size(x)) * usize::try_from(*n).unwrap_or(usize::MAX),
            LTy::Option(x) | LTy::Outcome(x) => 32.max(whole(self.size(x)) + 16),
            LTy::Range(x) => 2 * whole(self.size(x)) + 16,
            LTy::Tuple(xs) => xs.iter().map(|x| whole(self.size(x))).sum(),
            LTy::Named(id) => match &self.lir.ty(*id).def {
                TypeDef::Record { fields: list } => fields(list, *id, None),
                TypeDef::Sum { variants } => {
                    let sizes = (0..).zip(variants).map(|(tag, v)| fields(&v.fields, *id, Some(tag)));
                    16 + sizes.max().unwrap_or(0)
                }
                TypeDef::Alias { .. } | TypeDef::RuleSet { .. } | TypeDef::Template => 32,
            },
            // A trace and what is in it: more than any limit there is on a size.
            _ => 1024,
        }
    }

    /// The `LTy` a value of a declared type has.
    pub fn lty(&self, d: &DTy) -> LTy {
        crate::value::lty(self.lir, d)
    }

    // ---- facts ----

    pub fn is_boxed(&self, ty: TypeId, tag: Option<u32>, field: u32) -> bool {
        self.facts.is_boxed(ty, tag, field)
    }

    /// Whether the record keeps the field, an `Int`, in 64 bits: its declared type lets no wider number in. Who reads it
    /// has an `Int` again, so what is worked out of it is as wide as ever.
    pub fn is_word(&self, ty: TypeId, field: u32) -> bool {
        let decl = self.lir.ty(self.lir.values_of(ty));
        let TypeDef::Record { fields } = &decl.def else { return false };
        if decl.builtin || of_core(decl).is_some() {
            return false;
        }
        let ends = |f: &Field| crate::dty::ends(self.lir, &f.check).filter(|_| f.ty == LTy::Int);
        let word = |n: i128| i64::try_from(n).is_ok();
        fields.get(field as usize).and_then(ends).is_some_and(|(lo, hi)| word(lo) && word(hi))
    }

    /// Whether checking a value of `d`'s Rust type against `d` is needless: for `Int` and `List[Text]`, and for a record
    /// or a sum, because each field was checked when the value was made, at every write into it, and when it came from
    /// a library (`AsData`). Only a claim that reads a state can have become false since. A view, `Page[Score]`, asks more of
    /// the values of `Page[Int]` than was asked of their fields.
    pub fn trivial(&self, d: &DTy) -> bool {
        match d {
            DTy::Named(t) => match &self.lir.ty(*t).def {
                TypeDef::Alias { of } => self.trivial(of),
                _ if self.lir.ty(*t).view_of.is_some() => false,
                TypeDef::Record { .. } | TypeDef::Sum { .. } | TypeDef::RuleSet { .. } | TypeDef::Template => {
                    !self.dty_m(d)
                }
            },
            DTy::Option(x) | DTy::List(x) | DTy::Array(x, _) | DTy::Set(x) => self.trivial(x),
            DTy::Map(k, v) => self.trivial(k) && self.trivial(v),
            DTy::Tuple(xs) => xs.iter().all(|x| self.trivial(x)),
            // The type says it: no other value of it can be made.
            DTy::Time
            | DTy::Decimal { .. }
            | DTy::Exact
            | DTy::Word(_)
            | DTy::Atomic(_)
            | DTy::Id(_)
            | DTy::Date
            | DTy::Url
            | DTy::Token
            | DTy::Regex
            | DTy::Float
            | DTy::Bytes
            | DTy::Func(..) => true,
            DTy::Qty(x, _) => self.trivial(x),
            DTy::Unit
            | DTy::Bool
            | DTy::Int
            | DTy::Text
            | DTy::Range { .. }
            | DTy::Where(..)
            | DTy::Trace(_)
            | DTy::Data
            | DTy::Between { .. }
            | DTy::FloatRange { .. }
            | DTy::Len { .. }
            | DTy::Unchecked(_) => self.facts.check_is_trivial(d),
        }
    }

    /// Whether checking a value against `d` runs a claim that needs the machine.
    pub fn dty_m(&self, d: &DTy) -> bool {
        needs_m(&self.facts.check(d))
    }

    /// Which parameters of a `fn` or a rule are lent: those that are no `Copy`, unless there is a default to stand for one
    /// or the body gives the name another value or another meaning.
    pub fn lent_by(&self, params: &[Param], body: &Body) -> Vec<bool> {
        let (Body::Expr(e) | Body::Machine(e)) = body else { return vec![false; params.len()] };
        let own = given_anew(e);
        params.iter().map(|p| p.default.is_none() && !self.copy(&p.ty) && !own.contains(&p.name)).collect()
    }

    /// Whether a claim is lent the value it is about.
    pub fn is_claim_lent(&self, c: ClaimId) -> bool {
        let c = self.lir.claim(c);
        !self.copy(&c.self_ty) && !given_anew(&c.body).contains("self")
    }

    /// A parameter's type when it is lent: a slice where Rust borrows one.
    pub fn lent_ty(&self, t: &LTy, from: Option<ModuleId>) -> String {
        match t {
            LTy::Text => "&str".into(),
            LTy::List(x) => format!("&[{}]", self.ty(x, from)),
            _ => format!("&{}", self.ty(t, from)),
        }
    }

    pub fn fn_m(&self, f: FnId) -> bool {
        needs_m(&self.facts.fns[f.index()])
    }

    pub fn const_m(&self, c: ConstId) -> bool {
        needs_m(&self.facts.consts[c.index()])
    }

    pub fn claim_m(&self, c: ClaimId) -> bool {
        needs_m(&self.facts.claims[c.index()])
    }

    /// Whether evaluating `e` needs the machine.
    pub fn expr_m(&self, e: &Expr) -> bool {
        needs_m(&self.facts.expr(e))
    }

    /// Whether a lambda's body needs the machine: an inline closure then captures it.
    pub fn lambda_m(&self, l: &Lambda) -> bool {
        needs_m(&self.facts.lambda(l))
    }
}

/// The locals that the piece assigns, or declares under a name that may be there already.
pub fn given_anew<'e>(piece: impl Into<Piece<'e>>) -> BTreeSet<String> {
    let piece = piece.into();
    let mut out = walk::assigned(piece);
    let mut found: Vec<&'e str> = Vec::new();
    let bound = |p: &'e Pat, found: &mut Vec<&'e str>| {
        found.extend(
            p.steps.iter().filter_map(|s| if let PatStep::Bind { name, .. } = s { Some(&**name) } else { None }),
        );
    };
    let mut in_expr = |x: &'e Expr| match &x.kind {
        ExprKind::Lambda(l) => found.extend(l.params.iter().map(|(n, _)| &**n)),
        ExprKind::Match { arms, .. } => arms.iter().for_each(|a| bound(&a.pat, &mut found)),
        ExprKind::Is { pat, .. } => bound(pat, &mut found),
        _ => {}
    };
    match piece {
        Piece::Expr(e) => walk::exprs(e, &mut in_expr),
        Piece::Stmts(list) => list.iter().for_each(|s| walk::stmt_exprs(s, &mut in_expr)),
    }
    walk::stmts(piece, &mut |s| match &s.kind {
        StmtKind::Let { name, .. } | StmtKind::For { var: name, .. } => found.push(name),
        StmtKind::Match { arms, .. } => arms.iter().for_each(|a| bound(&a.pat, &mut found)),
        _ => {}
    });
    out.extend(found.into_iter().map(str::to_string));
    out
}

/// A doc comment: `///` before each line. What Rust takes in no comment (a lone `\r`, a change of the text's direction)
/// is shown as a character that cannot be.
pub fn doc(text: &str) -> String {
    let refused = |c| is_mark(c) || matches!(c, '\r' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}');
    let safe: String = text.chars().map(|c| if refused(c) { char::REPLACEMENT_CHARACTER } else { c }).collect();
    safe.split('\n').map(|l| if l.is_empty() { "///\n".to_string() } else { format!("/// {l}\n") }).collect()
}
