//! Building an app's manifest from the IR's app declaration.

use crate::facts::{Callee, Facts};
use crate::manifest::{AppParam, Manifest, Named, Note, NoteArg, NoteValue};
use spec_lang_diag::Diag;
use spec_lang_ir as ir;
use spec_lang_ir::DeclRef;
use spec_lang_syntax::Span;

/// A note or a trigger as data, its texts without their escapes.
pub(crate) fn note(n: &ir::NoteUse) -> Result<Note, Diag> {
    Ok(Note { library: n.library.clone(), name: n.name.clone(), args: args(&n.args, n.span)? })
}

fn args(all: &[ir::NoteArg], span: Span) -> Result<Vec<NoteArg>, Diag> {
    all.iter()
        .map(|a| {
            let value = match &a.value {
                ir::NoteValue::Int(i) => NoteValue::Int(*i),
                ir::NoteValue::Num { value, unit } => NoteValue::Quantity { value: *value, unit: unit.clone() },
                ir::NoteValue::Text(raw) => NoteValue::Text(text(raw, span)?),
                ir::NoteValue::Variant { name, args: inner } => {
                    NoteValue::Variant { name: name.clone(), args: args(inner, span)? }
                }
            };
            Ok(NoteArg { param: a.param.clone(), value })
        })
        .collect()
}

/// The text a literal in a note stands for: read here and nowhere after.
fn text(raw: &str, span: Span) -> Result<String, Diag> {
    ir::note_text(raw)
        .map_err(|what| Diag::error("E-UNSUPPORTED", span, format!("unsupported: {what} in a note's text")))
}

pub(crate) fn manifest(prog: &ir::Program, facts: &Facts, a: &ir::AppDecl) -> Result<Manifest, Diag> {
    let named = |d: &DeclRef| match d {
        DeclRef::Rule(r) => Some(Named::Rule(*r)),
        DeclRef::Fn(f) => Some(Named::Fn(*f)),
        _ => None,
    };
    let mut params = Vec::new();
    if !a.rules.is_empty() {
        params.push(AppParam { name: "rules".into(), decls: a.rules.iter().map(|r| Named::Rule(*r)).collect() });
    }
    for f in &a.fields {
        params.push(AppParam { name: f.name.clone(), decls: named(&f.decl).into_iter().collect() });
    }
    let roots = a.named().into_iter().filter_map(|d| match named(&d)? {
        Named::Rule(r) => Some(Callee::Rule(r)),
        Named::Fn(f) => Some(Callee::Fn(f)),
    });
    Ok(Manifest {
        name: a.info.name.clone(),
        qualified: prog.qualified(&a.info),
        module: prog.module(a.info.module).name.clone(),
        target: a.target.clone(),
        shape: a.shape.clone(),
        notes: a.notes.iter().map(note).collect::<Result<_, _>>()?,
        params,
        span: a.info.span,
        rules: facts.reached_rules(roots).into_iter().collect(),
    })
}
