//! The initial world can start, and defaults and constants are of their declared types, claims included.

use spec_lang_diag::{Diag, Severity};
use spec_lang_engine::display::{show, show_ty};
use spec_lang_engine::{Halt, Interp};
use spec_lang_ir::*;
use spec_lang_types::Checked;

pub(crate) fn check_defaults(program: &Checked) -> Vec<Diag> {
    let p = &program.prog;
    let mut out = Vec::new();
    let mut it = match Interp::new(program) {
        Ok(it) => it,
        // No default can be evaluated either.
        Err(h) => return halt(h, None).into_iter().collect(),
    };
    let mut one = |it: &mut Interp<'_>, decl: &DeclInfo, what: &str, e: &Expr, ty: &Ty| {
        let d = match it.eval_closed(e) {
            Ok(v) => match it.conform(&v, ty) {
                Ok(None) => None,
                Ok(Some(reason)) => Some(
                    Diag::error("E-TYPE-MISMATCH", e.span, format!("{what} is not a {}: {reason}", show_ty(p, ty)))
                        .with_expected(show_ty(p, ty), show(p, &v)),
                ),
                Err(h) => halt(h, Some(e.span)),
            },
            // A default that reads parameters cannot be evaluated alone; the test stage checks it on use.
            Err(Halt::Fatal(_)) if crate::mentions_local(p, e) => None,
            Err(h) => halt(h, Some(e.span)),
        };
        if let Some(d) = d {
            out.push(d.with_decl(p.qualified(decl)));
        }
    };
    for t in &p.types {
        if let TypeDef::Record(fields) = &t.def {
            for f in fields {
                if let Some(d) = &f.default {
                    one(&mut it, &t.info, &format!("the default of field `{}`", f.name), d, &f.ty);
                }
            }
        }
    }
    let params = p
        .fns
        .iter()
        .map(|f| (&f.info, &f.params))
        .chain(p.rules.iter().map(|r| (&r.info, &r.params)))
        .chain(p.tests.iter().map(|t| (&t.info, &t.params)));
    for (info, ps) in params {
        for prm in ps.iter() {
            if let Some(d) = &prm.default {
                one(&mut it, info, &format!("the default of `{}`", prm.name), d, &prm.ty);
            }
        }
    }
    for c in &p.consts {
        if let Some(ty) = &c.ty {
            one(&mut it, &c.info, "the constant", &c.value, ty);
        }
    }
    out
}

/// A value that could not be computed; `None` when it reaches a `foreign`
/// body, which only a backend runs: the test stage reports each use blocked.
fn halt(h: Halt, span: Option<spec_lang_syntax::Span>) -> Option<Diag> {
    let message = match h {
        Halt::Fatal(d) | Halt::Check(d) => return Some(*d),
        Halt::Blocked(d) if d.code == "B-FOREIGN" => return None,
        Halt::Blocked(d) => {
            return Some(Diag {
                severity: Severity::Error,
                code: "E-TYPE-MISMATCH",
                message: format!("it {}", d.message),
                ..*d
            });
        }
        Halt::Fail(f) => format!("evaluating it failed with {}", f.name),
        Halt::Paused | Halt::Crashed | Halt::Unknown => return Some(Halt::escaped()),
    };
    let d = Diag::new(Severity::Error, "E-TYPE-MISMATCH", message);
    Some(span.map_or(d.clone(), |s| d.with_span(s)))
}
