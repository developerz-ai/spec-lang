//! `conform`: whether a value is of a declared type, claims included, as a
//! C++ condition. A type with nothing to check gives no condition.

use super::{Fx, closed};
use spec_lang_lir::pending::UNPRINTED;
use spec_lang_lir::{ClaimId, DTy};

impl<'g, 'a> Fx<'g, 'a> {
    /// The condition that `v` (a C++ expression safe to repeat) conforms to `d`, or `None` when it always does.
    pub fn conform(&mut self, d: &DTy, v: &str) -> Option<String> {
        if !self.g.checks(d) {
            return None;
        }
        match d {
            DTy::Unit | DTy::Bool | DTy::Int | DTy::Text | DTy::Trace(_) | DTy::Unchecked(_) => None,
            DTy::Time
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
            | DTy::Func(..) => Some(UNPRINTED.into()),
            DTy::Named(t) => Some(format!("{}({v})", self.g.valid_name(*t))),
            DTy::Range { lo, hi, inclusive } => {
                let lo = super::expr::int_literal(*lo).at(10);
                let hi = super::expr::int_literal(*hi).at(10);
                Some(format!("({v} >= {lo} && {v} {} {hi})", if *inclusive { "<=" } else { "<" }))
            }
            DTy::Option(inner) => {
                let c = self.conform(inner, &format!("(*{v})"))?;
                Some(format!("(!{v}.has_value() || {c})"))
            }
            DTy::List(t) | DTy::Set(t) => {
                let x = self.fresh("item");
                let c = self.conform(t, &x)?;
                Some(all_of(v, &x, &c))
            }
            DTy::Map(k, t) => {
                let x = self.fresh("entry");
                // Keys first, then values.
                let mut parts = Vec::new();
                for (of, part) in [(k, "first"), (t, "second")] {
                    if let Some(c) = self.conform(of, &format!("{x}.{part}")) {
                        parts.push(all_of(v, &x, &c));
                    }
                }
                Some(format!("({})", parts.join(" && ")))
            }
            DTy::Tuple(ts) => {
                let parts: Vec<String> = ts
                    .iter()
                    .enumerate()
                    .filter_map(|(i, t)| self.conform(t, &format!("std::get<{i}>({v})")))
                    .collect();
                Some(format!("({})", parts.join(" && ")))
            }
            DTy::Where(base, claim) => {
                let mut parts: Vec<String> = self.conform(base, v).into_iter().collect();
                parts.push(self.claim(*claim, v));
                Some(if parts.len() == 1 { parts.remove(0) } else { format!("({})", parts.join(" && ")) })
            }
        }
    }

    /// The condition that a claim holds of `v`, a value of the type it is written on: true holds; false or a failure
    /// does not.
    pub fn claim(&mut self, claim: ClaimId, v: &str) -> String {
        let c = self.g.lir.claim(claim);
        self.push_scope();
        self.bind("self", v);
        let body = self.expr(&c.body);
        self.pop_scope();
        let holds = if self.g.facts.expr(&c.body).can_fail() {
            format!("rt::holds([&] {{ return {}; }})", body.s)
        } else {
            body.at(5)
        };
        // A claim need not look at its value; the parameter that carries it is still named.
        if closed(&c.body) { format!("(static_cast<void>({v}), {holds})") } else { holds }
    }
}

/// Whether `holds` is true of every item `x` of `list`.
fn all_of(list: &str, x: &str, holds: &str) -> String {
    format!("std::ranges::all_of({list}, [](const auto& {x}) {{ return {holds}; }})")
}
