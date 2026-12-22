//! Pattern matching. Bindings are pushed on the environment.

use super::Env;
use crate::error::{Halt, Halted};
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_ir::*;

impl Interp<'_> {
    /// `v.is(pattern)`. The names it binds are locals where it holds, until whoever it decides for ends them.
    pub(super) fn is(&mut self, env: &mut Env, v: &Value, p: &Pattern) -> Halted<Value> {
        let mark = env.mark();
        let m = self.matches(env, v, p);
        if !matches!(m, Ok(true)) {
            env.truncate(mark);
        }
        Ok(Value::Bool(m?))
    }

    pub(crate) fn matches(&mut self, env: &mut Env, v: &Value, p: &Pattern) -> Halted<bool> {
        match p {
            Pattern::Wild => Ok(true),
            Pattern::Bind(n, _) => {
                env.push(n, v.clone());
                Ok(true)
            }
            Pattern::Value(e) => {
                let x = self.eval(env, e)?;
                Ok(&x == v)
            }
            Pattern::Variant { ty, tag, args, .. } => match v {
                Value::Variant(t, g, fields) if t == ty && g == tag => {
                    let names: Vec<String> = match &self.prog.ty(*ty).def {
                        TypeDef::Sum(vs) => vs
                            .get(*tag as usize)
                            .map(|x| x.fields.iter().map(|f| f.name.clone()).collect())
                            .unwrap_or_default(),
                        _ => Vec::new(),
                    };
                    self.match_args(env, fields, &names, args)
                }
                _ => Ok(false),
            },
            Pattern::Record { ty, args, .. } => self.record_pattern(env, v, *ty, args),
            Pattern::Range { lo, hi, inclusive, span } => match (v, lo.whole(), hi.whole()) {
                (Value::Int(n), Ok(lo), Ok(hi)) => Ok(lo <= *n && if *inclusive { *n <= hi } else { *n < hi }),
                _ => Err(Halt::unsupported(*span, "a pattern that is a range of anything but whole numbers")),
            },
            Pattern::Tuple(ps, _) => match v {
                Value::Tuple(xs) if xs.len() == ps.len() => {
                    for (x, p) in xs.iter().zip(ps) {
                        if !self.matches(env, x, p)? {
                            return Ok(false);
                        }
                    }
                    Ok(true)
                }
                _ => Ok(false),
            },
            Pattern::Failure { error, args, .. } => match v {
                Value::Failure(f) if f.name == error.name => {
                    let names: Vec<String> = match error.ty.map(|t| &self.prog.ty(t).def) {
                        Some(TypeDef::Record(fields)) => fields.iter().map(|x| x.name.clone()).collect(),
                        _ => Vec::new(),
                    };
                    self.match_args(env, &f.data, &names, args)
                }
                _ => Ok(false),
            },
            Pattern::Call { rule, args, .. } => match v {
                Value::Event(e) if e.rule() == Some(*rule) => {
                    let names: Vec<String> = self.prog.rule(*rule).params.iter().map(|p| p.name.clone()).collect();
                    self.match_args(env, &e.args, &names, args)
                }
                _ => Ok(false),
            },
        }
    }

    /// `Point(x: 0)`: a value of the record type whose fields match.
    fn record_pattern(&mut self, env: &mut Env, v: &Value, ty: TypeId, args: &[PatArg]) -> Halted<bool> {
        match (v, &self.prog.ty(ty).def) {
            (Value::Record(t, fields), TypeDef::Record(declared)) if *t == ty => {
                let names: Vec<String> = declared.iter().map(|f| f.name.clone()).collect();
                self.match_args(env, fields, &names, args)
            }
            _ => Ok(false),
        }
    }

    /// Positional patterns match fields in order; named ones by name. Fields
    /// a pattern does not mention match anything.
    fn match_args(&mut self, env: &mut Env, fields: &[Value], names: &[String], args: &[PatArg]) -> Halted<bool> {
        for (i, a) in args.iter().enumerate() {
            let idx = match &a.name {
                Some(n) => names.iter().position(|x| x == n),
                None => Some(i),
            };
            let Some(x) = idx.and_then(|i| fields.get(i)) else {
                return Ok(false);
            };
            if !self.matches(env, x, &a.pattern)? {
                return Ok(false);
            }
        }
        Ok(true)
    }
}
