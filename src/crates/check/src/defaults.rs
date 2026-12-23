//! The initial world can start, and defaults and constants are of their declared types, claims included.

use crate::note_args::{check_note_args, given};
use spec_lang_diag::{Diag, Severity};
use spec_lang_engine::display::show_ty;
use spec_lang_engine::{Halt, Halted, Interp, Value};
use spec_lang_ir::visit::walk_expr;
use spec_lang_ir::*;
use spec_lang_types::{Checked, Type};

/// The code of a value that is not of its declared type.
const MISFIT: &str = "E-TYPE-MISMATCH";

/// The declarations that hold a value which [`check_defaults`] works out, in the order of the program.
pub fn valued(p: &Program) -> Vec<DeclRef> {
    let any = |params: &[Param]| params.iter().any(|x| x.default.is_some());
    let holds = |d: DeclRef| match d {
        DeclRef::Const(_)
        | DeclRef::State(_)
        | DeclRef::Handler(_)
        | DeclRef::Pretend(_)
        | DeclRef::Device(_)
        | DeclRef::Note(_)
        | DeclRef::Kind(_) => true,
        DeclRef::Type(t) => {
            matches!(&p.ty(t).def, TypeDef::Record(fields) if fields.iter().any(|f| f.default.is_some()))
        }
        DeclRef::Fn(f) => any(&p.func(f).params),
        DeclRef::Rule(r) => any(&p.rule(r).params),
        DeclRef::Test(t) => any(&p.test(t).params),
        DeclRef::Law(_) | DeclRef::App(_) | DeclRef::Event(_) | DeclRef::Flow(_) => false,
    };
    p.own().filter(|d| holds(*d) || !given(p, *d).is_empty()).collect()
}

pub(crate) fn check_defaults(program: &Checked) -> Vec<Diag> {
    let p = &program.prog;
    let mut out = Vec::new();
    let mut it = match Interp::new(program) {
        Ok(it) => it,
        // No default can be evaluated either.
        Err(h) => return halt(h, MISFIT, None).into_iter().collect(),
    };
    let mut one = |it: &mut Interp<'_>, decl: &DeclInfo, what: &str, e: &Expr, gives: Halted<Value>, ty: &Ty| {
        let d = match gives {
            Ok(v) => match it.conform(&v, ty, it.labels.at(e.span)) {
                Ok(None) => None,
                Ok(Some(reason)) => Some(
                    Diag::error(MISFIT, e.span, format!("{what} is not a {}: {reason}", show_ty(p, ty)))
                        .with_expected(show_ty(p, ty), it.told(e.span, &v)),
                ),
                Err(h) => halt(h, MISFIT, Some(e.span)),
            },
            // A default that reads parameters cannot be evaluated alone; the test stage checks it on use.
            Err(Halt::Fatal(_)) if crate::mentions_local(p, e) || is_sized_by_use(program, e) => None,
            Err(h) => halt(h, MISFIT, Some(e.span)),
        };
        if let Some(d) = d {
            out.push(d.with_decl(p.qualified(decl)));
        }
    };
    for t in &p.types {
        if let TypeDef::Record(fields) = &t.def {
            for f in fields {
                if let Some(d) = &f.default {
                    let gives = it.eval_closed(d);
                    one(&mut it, &t.info, &format!("the default of field `{}`", f.name), d, gives, &f.ty);
                }
            }
        }
    }
    let params = p
        .fns
        .iter()
        .map(|f| (&f.info, &f.params))
        .chain(p.rules.iter().map(|r| (&r.info, &r.params)))
        .chain(p.tests.iter().map(|t| (&t.info, &t.params)))
        .chain(p.pretends.iter().flat_map(|h| [(&h.info, &h.config), (&h.info, &h.state)]))
        .chain(p.handlers.iter().flat_map(|h| h.ops.iter().flat_map(move |o| Some((&h.info, o.params.as_ref()?)))));
    for (info, ps) in params {
        for prm in ps.iter() {
            if let Some(d) = &prm.default {
                let gives = it.eval_closed(d);
                one(&mut it, info, &format!("the default of `{}`", prm.name), d, gives, &prm.ty);
            }
        }
    }
    for (id, c) in (0..).map(ConstId).zip(&p.consts) {
        if let Some(ty) = &c.ty {
            let gives = it.constant(id);
            one(&mut it, &c.info, "the constant", &c.value, gives, ty);
        }
    }
    out.extend(check_note_args(program, &mut it));
    out
}

/// Whether `e` leans on a number that whoever uses the declaration says: `Array(fill: 0)` for a field of
/// `type Ring[n: Int]`.
fn is_sized_by_use(program: &Checked, e: &Expr) -> bool {
    let open = |t: &Type| matches!(t, Type::Size(n) if n.known().is_none());
    let mut found = false;
    walk_expr(&program.prog, e, &mut |x| {
        found |= matches!(x.kind, ExprKind::Generic(_)) || program.typed.ty(x).is_some_and(|t| t.any(&open));
    });
    found
}

/// A value that could not be computed; `None` when it reaches a `foreign`
/// body, which only a backend runs: the test stage reports each use blocked.
pub(crate) fn halt(h: Halt, code: &'static str, span: Option<spec_lang_syntax::Span>) -> Option<Diag> {
    let message = match h {
        Halt::Fatal(d) | Halt::Check(d) => return Some(*d),
        Halt::Blocked(d) if d.code == "B-FOREIGN" => return None,
        Halt::Blocked(d) => {
            return Some(Diag { severity: Severity::Error, code, message: format!("it {}", d.message), ..*d });
        }
        Halt::Fail(f) => format!("evaluating it failed with {}", f.name),
        Halt::Paused | Halt::Held(_) | Halt::Crashed | Halt::Unknown => return Some(Halt::escaped()),
    };
    let d = Diag::new(Severity::Error, code, message);
    Some(span.map_or(d.clone(), |s| d.with_span(s)))
}
