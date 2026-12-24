//! `conform`: whether a value is of a declared type, claims included, as a
//! C++ condition. A type with nothing to check gives no condition.

use super::{Code, Fx, Gen, closed, int_literal, value};
use spec_lang_lir::{ClaimId, DTy, LTy};
use spec_lang_syntax::Span;

impl Gen<'_> {
    /// [`Fx::conform`] where no body is around it, for a type or a declaration at `at`.
    pub fn conform(&self, d: &DTy, v: &str, at: Span) -> Option<String> {
        let mut fx = Fx::new(self, None, at);
        let condition = fx.conform(d, v)?;
        Some(fx.resolve(&condition))
    }
}

impl<'g, 'a> Fx<'g, 'a> {
    /// The condition that `v` (a C++ expression safe to repeat) conforms to `d`, or `None` when it always does.
    pub fn conform(&mut self, d: &DTy, v: &str) -> Option<String> {
        if !self.g.checks(d) {
            return None;
        }
        match d {
            DTy::Unit
            | DTy::Bool
            | DTy::Int
            | DTy::Text
            | DTy::Time
            | DTy::Decimal { .. }
            | DTy::Exact
            | DTy::Word(_)
            | DTy::Id(_)
            | DTy::Date
            | DTy::Url
            | DTy::Token
            | DTy::Regex
            | DTy::Float
            | DTy::Bytes
            | DTy::Data
            | DTy::Func(..)
            | DTy::Trace(_)
            | DTy::Atomic(_)
            | DTy::Unchecked(_) => None,
            DTy::Qty(of, _) => self.conform(of, &format!("{v}.number")),
            DTy::Named(t) => Some(format!("{}({v})", self.g.valid_name(*t))),
            DTy::Range { lo, hi, inclusive } => {
                Some(between(v, &int_literal(*lo), &int_literal(*hi), *inclusive).at(5))
            }
            DTy::Between { of, lo, hi, inclusive } => {
                let ty = self.g.number_type(of);
                self.and(of, v, between(v, &value::number(*lo, &ty), &value::number(*hi, &ty), *inclusive).at(5))
            }
            // NaN is above every number, so no range of numbers has it.
            DTy::FloatRange { of, lo, hi, inclusive } => {
                let bound = |x| match self.g.number_type(of) {
                    LTy::Qty(_, dim) => value::quantity(&value::float(x), &dim),
                    _ => value::float(x),
                };
                let (lo, hi) = (bound(*lo), bound(*hi));
                self.and(of, v, between(v, &lo, &hi, *inclusive).at(5))
            }
            DTy::Len { of, lo, hi } => {
                let size = format!("rt::size({v})");
                let holds = if lo == hi {
                    format!("{size} == {lo}_i")
                } else if *lo == 0 {
                    format!("{size} <= {hi}_i")
                } else {
                    format!("rt::Range{{{lo}_i, {hi}_i}}.has({size})")
                };
                self.and(of, v, holds)
            }
            DTy::Option(inner) => {
                let c = self.conform(inner, &format!("(*{v})"))?;
                Some(format!("(!{v}.has_value() || {c})"))
            }
            DTy::List(t) | DTy::Array(t, _) | DTy::Set(t) => {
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
                // What the base asks is written first, and its temporaries are named first.
                let of_base = self.conform(base, v);
                let claim = self.claim(*claim, v);
                Some(both(of_base, claim))
            }
        }
    }

    /// What `base` asks of `v`, then `holds`.
    fn and(&mut self, base: &DTy, v: &str, holds: String) -> Option<String> {
        Some(both(self.conform(base, v), holds))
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

fn both(first: Option<String>, then: String) -> String {
    match first {
        Some(first) => format!("({first} && {then})"),
        None => then,
    }
}

/// The condition that `v` is from `lo` to `hi`.
pub(super) fn between(v: &str, lo: &Code, hi: &Code, inclusive: bool) -> Code {
    Code::new(format!("{v} >= {} && {v} {} {}", lo.at(10), if inclusive { "<=" } else { "<" }, hi.at(10)), 4)
}

/// Whether `holds` is true of every item `x` of `list`.
fn all_of(list: &str, x: &str, holds: &str) -> String {
    format!("std::ranges::all_of({list}, [](const auto& {x}) {{ return {holds}; }})")
}
