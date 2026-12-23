//! `kind Name(data) -> Result = body` is one shape for every declaration, and not every kind has a use for each part. One
//! that its kind does not take is an error where it stands: nobody reads it, so it says nothing.

use crate::error::IrError;
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{self, Body, Tail};

/// What a kind takes beside a name and notes.
struct Parts {
    data: bool,
    result: bool,
    body: bool,
    /// How one is written.
    form: &'static str,
}

/// `None`: the kind takes each part, or says itself what it takes, as `note` and `handler` do.
fn parts(kind: &str) -> Option<Parts> {
    let (data, result, body, form) = match kind {
        "type" => (true, false, true, "`type Name(field: T);` or `type Name = T;`"),
        "layout" => (true, false, false, "`layout Name(field: u8);`"),
        "const" => (false, true, true, "`const Name: T = value;`"),
        "state" => (false, true, true, "`state Name: T = value;`"),
        "law" => (true, false, true, "`law Name(t: Trace[rule]) = claim;`"),
        "event" => (true, false, false, "`event Name(data: T);`"),
        "flow" => (true, false, false, "`flow Name(at: Record.field);`"),
        "app" => (true, false, false, "`app Name(rules: [rule]);`"),
        _ => return None,
    };
    Some(Parts { data, result, body, form })
}

/// Each part of `decl` that its kind does not take.
pub(super) fn surplus(kind: &str, decl: &ast::Decl) -> Vec<IrError> {
    let Some(Parts { data, result, body, form }) = parts(kind) else { return Vec::new() };
    let one = if matches!(kind, "event" | "app") { "an" } else { "a" };
    let wrong = |at: Span, what: &str| {
        IrError::error("E-KIND-FORM", at, format!("{one} {kind} has no {what}")).with_expected(form, what)
    };
    let mut out = Vec::new();
    if !data && let Some(params) = &decl.params {
        out.push(wrong(params.first().map_or(decl.name.span, |p| p.span), "parameters"));
    }
    if !result && let Some(r) = &decl.result {
        out.push(wrong(r.ty.span, "result"));
    }
    match &decl.tail {
        Tail::Body(_) if !body => out.push(wrong(decl.span, "body")),
        Tail::Body(Body::Foreign { lang, symbol }) => out.push(wrong(lang.span.to(symbol.span), "`foreign` body")),
        Tail::Body(Body::Machine(_)) => out.push(wrong(decl.span, "`machine` body")),
        Tail::Body(Body::Value(_)) | Tail::Semi | Tail::Children(_) => {}
    }
    out
}
