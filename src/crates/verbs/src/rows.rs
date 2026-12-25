//! Calls and answers as a table or a test writes them, with the names that its module has for them. A `@pii` or a
//! `@secret` value is a hole: whoever writes a row asks first whether all of it is said.

use crate::gave::Gave;
use spec_lang_engine::Value;
use spec_lang_engine::display::{goes_without_saying, show_in};
use spec_lang_ir::*;
use std::borrow::Cow;

/// `31, today: 2`: the first without its name, and nothing of one that takes its default, nor of a private one that has it.
pub(crate) fn args<'v>(
    p: &Program,
    home: ModuleId,
    params: &[Param],
    values: impl Iterator<Item = Option<&'v Value>>,
) -> String {
    let one = |(i, (x, v)): (usize, (&Param, Option<&Value>))| {
        let labels = p.labels_of(&x.labels, &x.ty);
        let v = v.filter(|v| !goes_without_saying(labels, x.default.as_ref(), v))?;
        let v = show_in(p, labels, v, home);
        Some(if i == 0 { v } else { format!("{}: {v}", x.name) })
    };
    params.iter().zip(values).enumerate().filter_map(one).collect::<Vec<_>>().join(", ")
}

/// What stands behind the arrow, of a value with these labels; `None` for a call that ended in no reply.
pub(crate) fn reply(p: &Program, home: ModuleId, labels: LabelSet, gave: &Gave) -> Option<String> {
    match gave {
        Gave::Ok(Value::Unit) => Some("()".to_string()),
        Gave::Ok(v) => Some(show_in(p, labels, v, home)),
        Gave::Refused(f) => Some(show_in(p, LabelSet::NONE, &Value::Failure(f.clone()), home)),
        _ => None,
    }
}

/// A row of a table, whose reply has the labels `of`.
pub(crate) fn row(
    p: &Program,
    home: ModuleId,
    params: &[Param],
    values: &[Value],
    of: LabelSet,
    gave: &Gave,
) -> Option<String> {
    let (asked, gives) = (args(p, home, params, values.iter().map(Some)), reply(p, home, of, gave)?);
    Some(if params.len() == 1 { format!("{asked} -> {gives}") } else { format!("({asked}) -> {gives}") })
}

/// `seats -> Map(1 -> Owner)`, in a `@given`.
pub(crate) fn set(p: &Program, home: ModuleId, s: &StateDecl, v: &Value) -> String {
    format!("{} -> {}", s.info.name, show_in(p, p.labels_of(&s.info.labels, &s.ty), v, home))
}

/// What a test of the declaration `name` begins its own name with: `bits_has`, for `Bits.has` is no name for a test.
pub(crate) fn in_a_test(name: &str) -> Cow<'_, str> {
    if name.contains('.') { name.replace('.', "_").to_lowercase().into() } else { name.into() }
}

/// The parameters of what is called, or of a pretend.
pub(crate) fn params_of(p: &Program, d: DeclRef) -> &[Param] {
    match d {
        DeclRef::Fn(f) => &p.func(f).params,
        DeclRef::Rule(r) => &p.rule(r).params,
        DeclRef::Pretend(x) => &p.pretend(x).config,
        _ => &[],
    }
}
