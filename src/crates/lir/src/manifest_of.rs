//! Building an app's manifest from the IR's app declaration.

use crate::facts::{Callee, Facts};
use crate::manifest::{AppParam, Manifest, Named, Note, NoteArg, NoteValue};
use spec_lang_diag::Diag;
use spec_lang_ir as ir;
use spec_lang_ir::DeclRef;
use spec_lang_syntax::Span;

/// A note or a trigger as data.
pub fn note(n: &ir::NoteUse) -> Result<Note, Diag> {
    Ok(Note { library: n.library.clone(), name: n.name.clone(), args: args(&n.args, n.span)? })
}

fn args(all: &[ir::NoteArg], span: Span) -> Result<Vec<NoteArg>, Diag> {
    all.iter()
        .map(|a| {
            let value = match &a.value {
                ir::NoteValue::Int(i) => NoteValue::Int(*i),
                ir::NoteValue::Num { value, unit } => NoteValue::Quantity { value: *value, unit: unit.clone() },
                ir::NoteValue::Text(t) => NoteValue::Text(t.clone()),
                ir::NoteValue::Variant { name, args: inner } => {
                    NoteValue::Variant { name: name.clone(), args: args(inner, span)? }
                }
                // Of a declared type, whose claim `check` has asked: `http.post("/orders/pay")`.
                ir::NoteValue::Value(e) if let Some(value) = literal(e) => value,
                ir::NoteValue::Bool(_)
                | ir::NoteValue::Name(_)
                | ir::NoteValue::Value(_)
                | ir::NoteValue::Expr(_)
                | ir::NoteValue::List(_) => {
                    let what = format!("the argument `{}` of a note", a.param);
                    return Err(Diag::unsupported(span, what));
                }
            };
            Ok(NoteArg { param: a.param.clone(), value })
        })
        .collect()
}

/// A text, a whole number or a length of time, which is in nanoseconds.
fn literal(e: &ir::Expr) -> Option<NoteValue> {
    Some(match &e.kind {
        ir::ExprKind::Text(t) => NoteValue::Text(t.clone()),
        ir::ExprKind::Int(n) => NoteValue::Int(*n),
        ir::ExprKind::Num(n) if matches!(n.suffix, ir::num::Suffix::Time(_)) => {
            NoteValue::Quantity { value: n.whole().ok()?, unit: "ns".into() }
        }
        _ => return None,
    })
}

pub(crate) fn manifest(prog: &ir::Program, facts: &Facts, a: &ir::AppDecl) -> Result<Manifest, Diag> {
    let roots = a.named().into_iter().filter_map(|d| match d {
        DeclRef::Rule(r) => Some(Callee::Rule(r)),
        DeclRef::Fn(f) => Some(Callee::Fn(f)),
        _ => None,
    });
    Ok(Manifest { rules: facts.reached_rules(roots).into_iter().collect(), ..declared(prog, a)? })
}

/// The manifest as far as the declaration of the app has it: of its rules those that it names. Nothing is lowered for it.
pub fn declared(prog: &ir::Program, a: &ir::AppDecl) -> Result<Manifest, Diag> {
    let named = |f: &ir::AppField, d: &DeclRef| match d {
        DeclRef::Rule(r) => Ok(Named::Rule(*r)),
        DeclRef::Fn(x) => Ok(Named::Fn(*x)),
        // What a shape asks for by its kind may be made of any of these: `services: [Api]`.
        DeclRef::Type(t) if prog.ty(*t).generics.is_empty() => Ok(Named::Type(*t)),
        DeclRef::Const(c) => Ok(Named::Const(*c)),
        DeclRef::State(s) => Ok(Named::State(*s)),
        DeclRef::Event(e) => Ok(Named::Event(*e)),
        DeclRef::Flow(x) => Ok(Named::Flow(*x)),
        d => Err(Diag::unsupported(f.span, format!("an app that names a `{}`", prog.kind_of(*d)))),
    };
    let mut params = Vec::new();
    if !a.rules.is_empty() {
        params.push(AppParam { name: "rules".into(), decls: a.rules.iter().map(|r| Named::Rule(*r)).collect() });
    }
    for f in &a.fields {
        let decls = f.decls.iter().map(|d| named(f, d)).collect::<Result<_, _>>()?;
        params.push(AppParam { name: f.name.clone(), decls });
    }
    Ok(Manifest {
        name: a.info.name.clone(),
        qualified: prog.qualified(&a.info),
        module: prog.module(a.info.module).name.clone(),
        target: a.target.clone(),
        shape: a.shape.clone(),
        notes: a.notes.iter().map(note).collect::<Result<_, _>>()?,
        params,
        span: a.info.span,
        rules: a.rules.clone(),
    })
}
