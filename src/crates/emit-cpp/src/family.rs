//! The parts of the runtime that only some programs need: one header for each kind of value, included where a file uses
//! one and carried by the projects that do.

use crate::emit::of_runtime;
use spec_lang_ir::{EngineOp, TypeId};
use spec_lang_lir::{DTy, LTy, Lir, Prim};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Family {
    /// What comes after the traces of a law.
    Ahead,
    Array,
    Bytes,
    Chance,
    Choice,
    Date,
    Decimal,
    DrawAmount,
    DrawBytes,
    DrawDate,
    DrawFloat,
    DrawPattern,
    DrawTime,
    DrawUrl,
    Exact,
    Float,
    Id,
    Interval,
    Memo,
    Moment,
    Outcome,
    /// What a trace hands on of what somebody owns.
    Owned,
    /// The two runs of a law over two traces.
    Pair,
    Pattern,
    /// The traces whose faults are planned.
    Planned,
    Quantity,
    Rate,
    Rounding,
    Shared,
    Task,
    Time,
    Token,
    Url,
    Wide,
    Word,
    World,
}

impl Family {
    pub const ALL: &'static [Family] = &[
        Family::Ahead,
        Family::Array,
        Family::Bytes,
        Family::Chance,
        Family::Choice,
        Family::Date,
        Family::Decimal,
        Family::DrawAmount,
        Family::DrawBytes,
        Family::DrawDate,
        Family::DrawFloat,
        Family::DrawPattern,
        Family::DrawTime,
        Family::DrawUrl,
        Family::Exact,
        Family::Float,
        Family::Id,
        Family::Interval,
        Family::Memo,
        Family::Moment,
        Family::Outcome,
        Family::Owned,
        Family::Pair,
        Family::Pattern,
        Family::Planned,
        Family::Quantity,
        Family::Rate,
        Family::Rounding,
        Family::Shared,
        Family::Task,
        Family::Time,
        Family::Token,
        Family::Url,
        Family::Wide,
        Family::Word,
        Family::World,
    ];

    /// The family whose C++ type `t` itself is, what is inside it left out.
    pub fn of_type(lir: &Lir, t: &LTy) -> Option<Family> {
        Some(match t {
            LTy::Time => Family::Time,
            LTy::Decimal { .. } => Family::Decimal,
            LTy::Exact => Family::Exact,
            LTy::Word(_) => Family::Word,
            LTy::Atomic(_) => Family::Shared,
            LTy::Id(_) => Family::Id,
            LTy::Date => Family::Date,
            LTy::Url => Family::Url,
            LTy::Token => Family::Token,
            LTy::Float => Family::Float,
            LTy::Bytes => Family::Bytes,
            LTy::Regex => Family::Pattern,
            LTy::Qty(..) => Family::Quantity,
            LTy::Outcome(_) => Family::Outcome,
            LTy::Range(of) if **of != LTy::Int => Family::Interval,
            LTy::Named(id) => return Family::of_name(lir, *id),
            _ => return None,
        })
    }

    fn of_name(lir: &Lir, id: TypeId) -> Option<Family> {
        of_runtime(lir, id).map(|name| if name == "rt::Leg" { Family::World } else { Family::Rounding })
    }

    /// The same for a declared type.
    pub fn of_declared(lir: &Lir, t: &DTy) -> Option<Family> {
        Some(match t {
            DTy::Time => Family::Time,
            DTy::Decimal { .. } => Family::Decimal,
            DTy::Exact => Family::Exact,
            DTy::Word(_) => Family::Word,
            DTy::Atomic(_) => Family::Shared,
            DTy::Id(_) => Family::Id,
            DTy::Date => Family::Date,
            DTy::Url => Family::Url,
            DTy::Token => Family::Token,
            DTy::Float => Family::Float,
            DTy::Bytes => Family::Bytes,
            DTy::Regex => Family::Pattern,
            DTy::Qty(..) => Family::Quantity,
            DTy::Named(id) => return Family::of_name(lir, *id),
            _ => return None,
        })
    }

    /// The family that performs an operation of core; the machine's own has the others.
    pub fn of_engine(op: EngineOp) -> Option<Family> {
        matches!(op, EngineOp::IdFresh | EngineOp::RandomInt | EngineOp::RandomToken).then_some(Family::Chance)
    }

    /// The family that has the primitive, where the types of its operands do not say so.
    pub fn of_prim(op: Prim) -> Option<Family> {
        Some(match op {
            Prim::IntDivRound | Prim::IntSplit => Family::Rounding,
            Prim::FloatExact => Family::Rate,
            Prim::IntWrap
            | Prim::IntWrapMul
            | Prim::IntWrapPow
            | Prim::IntWrapShl
            | Prim::IntWrapShr
            | Prim::IntTrailingZeros
            | Prim::IntLeadingZeros
            | Prim::IntCountOnes => Family::Word,
            Prim::ArrayIndex | Prim::ArrayFill | Prim::ArrayList => Family::Array,
            Prim::WorldAt => Family::Moment,
            _ => return None,
        })
    }

    /// What its files include or call of other families.
    fn needs(self) -> &'static [Family] {
        match self {
            Family::Exact | Family::Float => &[Family::Rounding, Family::Wide],
            Family::DrawAmount => &[Family::Exact, Family::Rounding, Family::Wide],
            Family::DrawFloat => &[Family::Float, Family::Rounding, Family::Wide],
            Family::DrawPattern => &[Family::Pattern],
            Family::DrawTime => &[Family::Time],
            Family::DrawBytes => &[Family::Bytes],
            Family::DrawDate => &[Family::Date],
            Family::DrawUrl => &[Family::Url],
            Family::Rate => &[Family::Exact, Family::Float, Family::Rounding, Family::Wide],
            Family::World => &[Family::Time],
            Family::Task => &[Family::Outcome, Family::Time, Family::World],
            Family::Chance => &[Family::Id, Family::Time, Family::Token, Family::World],
            Family::Choice => &[Family::Time, Family::World],
            Family::Moment => &[Family::Time],
            Family::Planned => &[Family::Choice, Family::Outcome, Family::Task, Family::Time, Family::World],
            Family::Ahead => &[Family::Choice, Family::Moment, Family::Time, Family::World],
            _ => &[],
        }
    }

    /// What a file that uses it includes.
    pub fn header(self) -> &'static str {
        match self {
            // The program's own, over the runtime's.
            Family::Pattern => crate::patterns::HEADER,
            _ => self.files()[0].0.trim_start_matches("include/").trim_start_matches("tests/"),
        }
    }

    /// The header, and the source where there is one.
    pub fn files(self) -> &'static [(&'static str, &'static str)] {
        macro_rules! files {
            ($name:literal) => {
                &[(
                    concat!("include/rt/", $name, ".hpp"),
                    include_str!(concat!("../runtime/include/rt/", $name, ".hpp")),
                )]
            };
            ($name:literal, tests) => {
                &[(concat!("tests/rt/", $name, ".hpp"), include_str!(concat!("../runtime/tests/rt/", $name, ".hpp")))]
            };
            ($name:literal, tests, source) => {
                &[
                    (concat!("tests/rt/", $name, ".hpp"), include_str!(concat!("../runtime/tests/rt/", $name, ".hpp"))),
                    (concat!("tests/rt/", $name, ".cpp"), include_str!(concat!("../runtime/tests/rt/", $name, ".cpp"))),
                ]
            };
            ($name:literal, source) => {
                &[
                    (
                        concat!("include/rt/", $name, ".hpp"),
                        include_str!(concat!("../runtime/include/rt/", $name, ".hpp")),
                    ),
                    (concat!("src/rt/", $name, ".cpp"), include_str!(concat!("../runtime/src/rt/", $name, ".cpp"))),
                ]
            };
        }
        match self {
            Family::Ahead => files!("ahead", tests, source),
            Family::Array => files!("array"),
            Family::Bytes => files!("bytes", source),
            Family::Chance => files!("chance", source),
            Family::Choice => files!("choice", tests, source),
            Family::Date => files!("date", source),
            Family::Decimal => files!("decimal", source),
            Family::DrawAmount => files!("draw_amount", tests),
            Family::DrawBytes => files!("draw_bytes", tests),
            Family::DrawDate => files!("draw_date", tests),
            Family::DrawFloat => files!("draw_float", tests),
            Family::DrawPattern => files!("draw_pattern", tests, source),
            Family::DrawTime => files!("draw_time", tests),
            Family::DrawUrl => files!("draw_url", tests),
            Family::Exact => files!("exact", source),
            Family::Float => files!("float", source),
            Family::Id => files!("id"),
            Family::Interval => files!("interval"),
            Family::Memo => files!("memo"),
            Family::Moment => files!("moment"),
            Family::Outcome => files!("outcome"),
            Family::Owned => files!("owned", tests),
            Family::Pair => files!("pair", tests),
            Family::Pattern => files!("pattern", source),
            Family::Planned => files!("planned", tests, source),
            Family::Quantity => files!("quantity", source),
            Family::Rate => files!("rate", source),
            Family::Rounding => files!("rounding", source),
            Family::Shared => files!("shared"),
            Family::Task => files!("task", source),
            Family::Time => files!("time", source),
            Family::Token => files!("token"),
            Family::Url => files!("url", source),
            Family::Wide => files!("wide", source),
            Family::Word => files!("word", source),
            Family::World => files!("world", source),
        }
    }
}

/// These and all they need, each once.
pub fn closed(families: impl IntoIterator<Item = Family>) -> Vec<Family> {
    let mut all: Vec<Family> = families.into_iter().flat_map(|f| f.needs().iter().copied().chain([f])).collect();
    all.sort();
    all.dedup();
    all
}
