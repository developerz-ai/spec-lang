//! Types: an [`LTy`] or a [`DTy`] as a TypeScript type, and as a value of the runtime's `Type` (`rt.int`,
//! `rt.list(Task)`, `TaskNo`), which orders, shows and checks values of it.

use crate::code::{Code, prec};
use crate::names::{float_literal, int_literal, string_literal};
use crate::out::Out;
use spec_lang_ir::num::{Dim, DimAtom};
use spec_lang_ir::{Brand, TypeId, dim_text};
use spec_lang_lir::pending::UNPRINTED;
use spec_lang_lir::program::TypeDef;
use spec_lang_lir::{ClaimId, DTy, LTy, walk};

impl Out<'_, '_> {
    // ---- as TypeScript types ----

    pub fn type_text(&mut self, t: &LTy) -> String {
        match t {
            LTy::Unit => "null".into(),
            LTy::Bool => "boolean".into(),
            LTy::Int => "bigint".into(),
            LTy::Text => "string".into(),
            // Stored as a `bigint`, a `string` or what the unit measures.
            LTy::Time
            | LTy::Decimal { .. }
            | LTy::Word(_)
            | LTy::Id(_)
            | LTy::Date
            | LTy::Url
            | LTy::Token
            | LTy::Qty(..) => self.type_text(t.bare()),
            LTy::Exact => self.rt_type("Exact"),
            LTy::Float => "number".into(),
            LTy::Bytes => "Uint8Array".into(),
            LTy::Outcome(of) => self.generic("Attempt", &[of]),
            LTy::Regex => self.rt_type("Pattern"),
            LTy::Data => UNPRINTED.into(),
            LTy::Named(id) => self.named_text(*id),
            LTy::Option(x) => self.generic("Option", &[x]),
            LTy::List(x) | LTy::Array(x, _) => readonly_array(&self.type_text(x)),
            // One thread: an atomic place is what it holds.
            LTy::Atomic(x) => self.type_text(x),
            LTy::Set(x) => self.generic("OrdSet", &[x]),
            LTy::Map(k, v) => self.generic("OrdMap", &[k, v]),
            LTy::Tuple(xs) => {
                let items: Vec<String> = xs.iter().map(|x| self.type_text(x)).collect();
                format!("readonly [{}]", items.join(", "))
            }
            LTy::Range(of) if **of == LTy::Int => self.rt_type("Range"),
            LTy::Range(of) => self.generic("RangeOf", &[of]),
            LTy::Func(ps, r) => {
                let param = |(i, p): (usize, &LTy)| format!("a{i}: {}", self.type_text(p));
                let params: Vec<String> = ps.iter().enumerate().map(param).collect();
                format!("({}) => {}", params.join(", "), self.type_text(r))
            }
            LTy::Event(_) => self.rt_type("Event"),
            LTy::Reply(_) => self.rt_type("Reply"),
            LTy::Failure => self.rt_type("FailureValue"),
            LTy::Step(_) => format!("{}<{}>", self.rt_type("Step"), self.machine_type("WorldValue")),
            LTy::Trace(_) => format!("{}<{}>", self.rt_type("Trace"), self.machine_type("WorldValue")),
            LTy::World => self.machine_type("WorldValue"),
            LTy::Never => "never".into(),
        }
    }

    /// A declared type: an alias by its name, a range as `bigint`, a claim as its base.
    pub fn declared_text(&mut self, t: &DTy) -> String {
        match t {
            DTy::Unit => "null".into(),
            DTy::Bool => "boolean".into(),
            DTy::Int | DTy::Range { .. } | DTy::Time | DTy::Decimal { .. } | DTy::Word(_) | DTy::Id(_) | DTy::Date => {
                "bigint".into()
            }
            DTy::Exact => self.rt_type("Exact"),
            DTy::Text | DTy::Url | DTy::Token => "string".into(),
            DTy::Float => "number".into(),
            DTy::Bytes => "Uint8Array".into(),
            DTy::Regex => self.rt_type("Pattern"),
            DTy::Data => UNPRINTED.into(),
            DTy::Where(of, _)
            | DTy::Qty(of, _)
            | DTy::Between { of, .. }
            | DTy::FloatRange { of, .. }
            | DTy::Len { of, .. } => self.declared_text(of),
            DTy::Func(params, result) => self.type_text(&LTy::Func(params.clone(), result.clone())),
            DTy::Unchecked(of) => self.type_text(of),
            DTy::Named(id) => self.named_text(*id),
            DTy::Option(x) => format!("{}<{}>", self.rt_type("Option"), self.declared_text(x)),
            DTy::List(x) | DTy::Array(x, _) => readonly_array(&self.declared_text(x)),
            DTy::Atomic(x) => self.declared_text(x),
            DTy::Set(x) => format!("{}<{}>", self.rt_type("OrdSet"), self.declared_text(x)),
            DTy::Map(k, v) => {
                format!("{}<{}, {}>", self.rt_type("OrdMap"), self.declared_text(k), self.declared_text(v))
            }
            DTy::Tuple(xs) => {
                let items: Vec<String> = xs.iter().map(|x| self.declared_text(x)).collect();
                format!("readonly [{}]", items.join(", "))
            }
            DTy::Trace(_) => self.type_text(&LTy::Trace(Vec::new())),
        }
    }

    fn generic(&mut self, name: &str, args: &[&LTy]) -> String {
        let args: Vec<String> = args.iter().map(|a| self.type_text(a)).collect();
        format!("{}<{}>", self.rt_type(name), args.join(", "))
    }

    fn named_text(&mut self, id: TypeId) -> String {
        let plan = self.plan;
        if id == plan.lir.result_type {
            return self.rt_type("Reply");
        }
        if id == plan.lir.option_type {
            return self.rt_type("Option") + "<unknown>";
        }
        let decl = plan.lir.ty(plan.lir.values_of(id));
        match &decl.def {
            TypeDef::RuleSet { .. } => self.rt_type("Event"),
            TypeDef::Alias { .. } | TypeDef::Record { .. } | TypeDef::Sum { .. } | TypeDef::Template => {
                self.decl_type(&decl.info)
            }
        }
    }

    // ---- as values ----

    /// A type as a value: how a value of it orders and shows.
    pub fn type_value(&mut self, t: &LTy) -> String {
        match t {
            LTy::Unit => self.rt("unit"),
            LTy::Bool => self.rt("bool"),
            LTy::Int => self.rt("int"),
            LTy::Text => self.rt("text"),
            LTy::Time => self.rt("time"),
            LTy::Decimal { scale } => format!("{}({scale})", self.rt("decimal")),
            LTy::Exact => self.rt("exact"),
            LTy::Word(w) => self.rt(w.name()),
            LTy::Id(brand) => self.id_value(brand),
            LTy::Date => self.rt("date"),
            LTy::Url => self.rt("url"),
            LTy::Token => self.rt("token"),
            LTy::Float => self.rt("float"),
            LTy::Bytes => self.rt("bytes"),
            LTy::Qty(of, unit) => {
                let of = self.type_value(of);
                self.measured(&of, unit)
            }
            LTy::Outcome(of) => format!("{}({})", self.rt("attempt"), self.type_value(of)),
            LTy::Regex => self.rt("pattern"),
            LTy::Data => UNPRINTED.into(),
            LTy::Named(id) => self.named_value(*id),
            LTy::Option(x) => format!("{}({})", self.rt("option"), self.type_value(x)),
            LTy::List(x) => format!("{}({})", self.rt("list"), self.type_value(x)),
            LTy::Array(x, n) => format!("{}({}, {n})", self.rt("array"), self.type_value(x)),
            LTy::Atomic(x) => self.type_value(x),
            LTy::Set(x) => format!("{}({})", self.rt("set"), self.type_value(x)),
            LTy::Map(k, v) => format!("{}({}, {})", self.rt("map"), self.type_value(k), self.type_value(v)),
            LTy::Tuple(xs) => {
                let items: Vec<String> = xs.iter().map(|x| self.type_value(x)).collect();
                format!("{}({})", self.rt("tuple"), items.join(", "))
            }
            LTy::Range(of) if **of == LTy::Int => self.rt("rangeValue"),
            LTy::Range(of) => format!("{}({})", self.rt("ranges"), self.type_value(of)),
            LTy::Func(..) | LTy::Never => self.rt("func"),
            LTy::Event(_) => self.rt("event"),
            LTy::Reply(_) => self.rt("replies"),
            LTy::Failure => self.rt("failure"),
            LTy::World => self.machine_value("worldType"),
            LTy::Step(_) => format!("new {}({})", self.rt("StepType"), self.machine_value("worldType")),
            LTy::Trace(_) => format!("new {}({})", self.rt("TraceType"), self.machine_value("worldType")),
        }
    }

    /// A declared type as a value: its ranges and claims too.
    pub fn declared_value(&mut self, t: &DTy) -> String {
        match t {
            DTy::Unit => self.rt("unit"),
            DTy::Bool => self.rt("bool"),
            DTy::Int => self.rt("int"),
            DTy::Text => self.rt("text"),
            DTy::Time => self.rt("time"),
            DTy::Decimal { scale } => format!("{}({scale})", self.rt("decimal")),
            DTy::Exact => self.rt("exact"),
            DTy::Word(w) => self.rt(w.name()),
            DTy::Id(brand) => self.id_value(brand),
            DTy::Date => self.rt("date"),
            DTy::Url => self.rt("url"),
            DTy::Token => self.rt("token"),
            DTy::Float => self.rt("float"),
            DTy::Bytes => self.rt("bytes"),
            DTy::Qty(of, unit) => {
                let of = self.declared_value(of);
                self.measured(&of, unit)
            }
            DTy::Regex => self.rt("pattern"),
            DTy::Data => UNPRINTED.into(),
            DTy::Between { of, lo, hi, inclusive } => {
                let ends = [lo, hi].map(|n| int_literal(*n, if **of == DTy::Time { &LTy::Time } else { &LTy::Int }));
                format!("{}({}, {}, {inclusive})", self.rt("between"), self.declared_value(of), ends.join(", "))
            }
            DTy::FloatRange { of, lo, hi, inclusive } => {
                let ends = [lo, hi].map(|x| float_literal(*x));
                format!("{}({}, {}, {inclusive})", self.rt("between"), self.declared_value(of), ends.join(", "))
            }
            DTy::Len { of, lo, hi } => format!("{}({}, {lo}, {hi})", self.rt("sized"), self.declared_value(of)),
            DTy::Func(..) => self.rt("func"),
            DTy::Unchecked(of) => self.type_value(of),
            DTy::Named(id) => self.named_value(*id),
            DTy::Option(x) => format!("{}({})", self.rt("option"), self.declared_value(x)),
            DTy::List(x) => format!("{}({})", self.rt("list"), self.declared_value(x)),
            DTy::Array(x, n) => format!("{}({}, {n})", self.rt("array"), self.declared_value(x)),
            DTy::Atomic(x) => self.declared_value(x),
            DTy::Set(x) => format!("{}({})", self.rt("set"), self.declared_value(x)),
            DTy::Map(k, v) => format!("{}({}, {})", self.rt("map"), self.declared_value(k), self.declared_value(v)),
            DTy::Tuple(xs) => {
                let items: Vec<String> = xs.iter().map(|x| self.declared_value(x)).collect();
                format!("{}({})", self.rt("tuple"), items.join(", "))
            }
            DTy::Range { lo, hi, inclusive } => {
                let int = |n| int_literal(n, &LTy::Int);
                format!("{}({}, {}, {inclusive})", self.rt("inRange"), int(*lo), int(*hi))
            }
            DTy::Where(base, claim) => {
                let base = self.declared_value(base);
                let claim = self.claim(*claim);
                format!("{}({base}, {claim})", self.rt("where"))
            }
            DTy::Trace(_) => self.type_value(&LTy::Trace(Vec::new())),
        }
    }

    /// The type of an id, by what it is the id of.
    fn id_value(&mut self, brand: &Brand) -> String {
        let of = match brand {
            Brand::Type(id) => self.plan.lir.ty(*id).info.qualified.clone(),
            Brand::Name(name) => name.clone(),
            // Of a generic declaration, of which nothing is printed.
            Brand::Param(_) => return UNPRINTED.into(),
        };
        format!("{}({})", self.rt("id"), string_literal(&of))
    }

    /// The type `of` of a number, with its unit; one currency is written apart from every other unit.
    fn measured(&mut self, of: &str, unit: &Dim) -> String {
        let powers: Vec<(DimAtom, i32)> = unit.powers().collect();
        let make = if matches!(powers.as_slice(), [(DimAtom::Cur(_), 1)]) { "money" } else { "measured" };
        format!("{}({of}, {})", self.rt(make), string_literal(&dim_text(unit)))
    }

    fn named_value(&mut self, id: TypeId) -> String {
        let plan = self.plan;
        if id == plan.lir.result_type {
            return self.rt("replies");
        }
        match &plan.lir.ty(id).def {
            TypeDef::RuleSet { .. } => self.rt("event"),
            TypeDef::Alias { .. } | TypeDef::Record { .. } | TypeDef::Sum { .. } | TypeDef::Template => {
                self.type_ref(id)
            }
        }
    }

    /// A `where` claim: its name, when a write asks for it apart from its type, else the claim itself.
    pub fn claim(&mut self, c: ClaimId) -> String {
        match self.named_claim(c) {
            Some(name) => name,
            None => self.claim_body(c),
        }
    }

    /// `rt.claim(3, "self >= 1", (self: bigint) => self >= 1n)`.
    pub fn claim_body(&mut self, id: ClaimId) -> String {
        let plan = self.plan;
        let claim = plan.lir.claim(id);
        let self_type = self.type_text(&claim.self_ty);
        let mut code = Code::new(self, false);
        let read = walk::mentions(&claim.body, "self");
        let this = if read { code.bind("self") } else { code.bind_unused("self") };
        let body = code.expr(&claim.body).at(prec::ARROW);
        let text = string_literal(&claim.text);
        format!("{}({}, {text}, ({this}: {self_type}) => {body})", self.rt("claim"), id.0)
    }
}

/// `readonly T[]`, the element in parentheses where its type is more than a name.
fn readonly_array(inner: &str) -> String {
    if inner.starts_with("readonly ") || inner.contains("=>") {
        format!("readonly ({inner})[]")
    } else {
        format!("readonly {inner}[]")
    }
}
