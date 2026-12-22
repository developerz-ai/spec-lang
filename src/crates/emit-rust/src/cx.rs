//! What every part of the printer reads: the LIR and its facts, names, Rust types, and what printing one file asks of
//! another (checks of declared types, generators, writes to undo).

use crate::names::Names;
use crate::undo::Writes;
use spec_lang_diag::Diag;
use spec_lang_emit::marks::{Level, Mark, Marks, is_mark};
use spec_lang_emit::names::{Unique, type_word};
use spec_lang_emit::project::location;
use spec_lang_ir::{ConstId, FnId, ModuleId, TypeId};
use spec_lang_lir::facts::{Effects, Facts};
use spec_lang_lir::node::{Expr, Lambda};
use spec_lang_lir::pending::UNPRINTED;
use spec_lang_lir::{ClaimId, DTy, Info, LTy, Lir, TypeDef};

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
    pub mode: Mode,
    pub conforms: Registry,
    pub gens: Registry,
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
            mode,
            conforms: Registry::new(""),
            gens: Registry::new(""),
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
            // Stored as an `Int` or a `String`.
            LTy::Time
            | LTy::Decimal { .. }
            | LTy::Word(_)
            | LTy::Id(_)
            | LTy::Date
            | LTy::Regex
            | LTy::Url
            | LTy::Token
            | LTy::Qty(..) => self.ty(t.bare(), from),
            LTy::Exact | LTy::Float | LTy::Bytes | LTy::Data | LTy::Outcome(_) => UNPRINTED.into(),
            LTy::Named(id) if *id == self.lir.option_type => "Opt<()>".into(),
            LTy::Named(id) if *id == self.lir.result_type => "crate::machine::Reply".into(),
            LTy::Named(id) => self.type_path(*id, from),
            LTy::Option(x) => format!("Opt<{}>", self.ty(x, from)),
            LTy::List(x) => format!("Vec<{}>", self.ty(x, from)),
            LTy::Set(x) => format!("BTreeSet<{}>", self.ty(x, from)),
            LTy::Map(k, v) => format!("BTreeMap<{}, {}>", self.ty(k, from), self.ty(v, from)),
            LTy::Tuple(xs) => self.tuple_ty(xs, from),
            LTy::Range(of) if **of == LTy::Int => "Range".into(),
            LTy::Range(_) => UNPRINTED.into(),
            LTy::Func(ps, r) => format!("Fun<Machine, {}, {}>", self.tuple_ty(ps, from), self.ty(r, from)),
            LTy::Event(_) => "crate::machine::Event".into(),
            LTy::Reply(_) => "crate::machine::Reply".into(),
            LTy::Failure => "rt::Failure".into(),
            LTy::Step(_) => "crate::machine::Step".into(),
            LTy::World => "crate::machine::World".into(),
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

    pub fn type_path(&self, id: TypeId, from: Option<ModuleId>) -> String {
        let d = self.lir.ty(id);
        self.names.path(from, d.info.module, self.names.ty(id))
    }

    /// Whether a value of the type is `Copy` in Rust (read without `.clone()`).
    pub fn copy(&self, t: &LTy) -> bool {
        match t.bare() {
            LTy::Unit | LTy::Bool | LTy::Int | LTy::Range(_) | LTy::Never => true,
            LTy::Tuple(xs) => xs.iter().all(|x| self.copy(x)),
            // A clone too many is right for any other type.
            _ => false,
        }
    }

    /// The `LTy` a value of a declared type has.
    pub fn lty(&self, d: &DTy) -> LTy {
        match d {
            DTy::Unit => LTy::Unit,
            DTy::Bool => LTy::Bool,
            DTy::Int | DTy::Range { .. } => LTy::Int,
            DTy::Text => LTy::Text,
            DTy::Time => LTy::Time,
            DTy::Decimal { scale } => LTy::Decimal { scale: *scale },
            DTy::Word(w) => LTy::Word(*w),
            DTy::Id(of) => LTy::Id(of.clone()),
            DTy::Date => LTy::Date,
            DTy::Url => LTy::Url,
            DTy::Token => LTy::Token,
            DTy::Regex => LTy::Regex,
            DTy::Float => LTy::Float,
            DTy::Bytes => LTy::Bytes,
            DTy::Data => LTy::Data,
            DTy::Qty(x, unit) => LTy::Qty(Box::new(self.lty(x)), unit.clone()),
            DTy::Between { of, .. } | DTy::FloatRange { of, .. } | DTy::Len { of, .. } => self.lty(of),
            DTy::Func(ps, r) => LTy::Func(ps.clone(), r.clone()),
            DTy::Named(t) => match &self.lir.ty(*t).def {
                TypeDef::Alias { of } => self.lty(of),
                TypeDef::RuleSet { rules } => LTy::Event(rules.clone()),
                _ => LTy::Named(*t),
            },
            DTy::Option(x) => LTy::option(self.lty(x)),
            DTy::List(x) => LTy::list(self.lty(x)),
            DTy::Set(x) => LTy::set(self.lty(x)),
            DTy::Map(k, v) => LTy::map(self.lty(k), self.lty(v)),
            DTy::Tuple(xs) => LTy::Tuple(xs.iter().map(|x| self.lty(x)).collect()),
            DTy::Where(b, _) => self.lty(b),
            DTy::Trace(rs) => LTy::Trace(rs.clone()),
            DTy::Unchecked(t) => (**t).clone(),
        }
    }

    // ---- facts ----

    pub fn is_boxed(&self, ty: TypeId, tag: Option<u32>, field: u32) -> bool {
        self.facts.is_boxed(ty, tag, field)
    }

    /// Whether checking a value of `d`'s Rust type against `d` is needless: for `Int` and `List[Text]`, and for a record
    /// or a sum, because each field was checked when the value was made, at every write into it, and when it came from
    /// a library (`AsData`). Only a claim that reads a state can have become false since.
    pub fn trivial(&self, d: &DTy) -> bool {
        match d {
            DTy::Named(t) => match &self.lir.ty(*t).def {
                TypeDef::Alias { of } => self.trivial(of),
                TypeDef::Record { .. } | TypeDef::Sum { .. } | TypeDef::RuleSet { .. } | TypeDef::Template => {
                    !self.dty_m(d)
                }
            },
            DTy::Option(x) | DTy::List(x) | DTy::Set(x) => self.trivial(x),
            DTy::Map(k, v) => self.trivial(k) && self.trivial(v),
            DTy::Tuple(xs) => xs.iter().all(|x| self.trivial(x)),
            DTy::Unit
            | DTy::Bool
            | DTy::Int
            | DTy::Text
            | DTy::Range { .. }
            | DTy::Where(..)
            | DTy::Trace(_)
            | DTy::Time
            | DTy::Decimal { .. }
            | DTy::Word(_)
            | DTy::Id(_)
            | DTy::Date
            | DTy::Url
            | DTy::Token
            | DTy::Regex
            | DTy::Float
            | DTy::Bytes
            | DTy::Data
            | DTy::Qty(..)
            | DTy::Between { .. }
            | DTy::FloatRange { .. }
            | DTy::Len { .. }
            | DTy::Func(..)
            | DTy::Unchecked(_) => self.facts.check_is_trivial(d),
        }
    }

    /// Whether checking a value against `d` runs a claim that needs the machine.
    pub fn dty_m(&self, d: &DTy) -> bool {
        needs_m(&self.facts.check(d))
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

/// A doc comment: `///` before each line. What Rust takes in no comment (a lone `\r`, a change of the text's direction)
/// is shown as a character that cannot be.
pub fn doc(text: &str) -> String {
    let refused = |c| is_mark(c) || matches!(c, '\r' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}');
    let safe: String = text.chars().map(|c| if refused(c) { char::REPLACEMENT_CHARACTER } else { c }).collect();
    safe.split('\n').map(|l| if l.is_empty() { "///\n".to_string() } else { format!("/// {l}\n") }).collect()
}
