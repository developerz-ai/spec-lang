//! A `fn` that asks for the time gets it from whoever calls it: `late(loan)` becomes `late(loan, at: now())`.

use spec_lang_diag::Edit;
use spec_lang_ir::visit::{exprs_of, walk_block, walk_expr};
use spec_lang_ir::*;
use spec_lang_syntax::Span;

const NOW: &str = "now()";

/// The edits that give `f` the time as its last parameter, in its body and at each of its calls. `None` where it asks
/// for the time through another `fn`, or its text says more than an edit of this kind can follow.
pub(crate) fn as_an_argument(p: &Program, f: FnId) -> Option<Vec<Edit>> {
    let decl = p.func(f);
    let own = exprs_of(p, DeclRef::Fn(f));
    let mut asks = Vec::new();
    own.iter().for_each(|e| walk_expr(p, e, &mut |e| asks.extend(Some(e.span).filter(|at| p.snippet(*at) == NOW))));
    let is_simple = decl.cases.is_empty() && decl.generics.is_empty();
    if asks.is_empty() || !is_simple {
        return None;
    }
    let is_taken = |name: &str| {
        let is_word = |text: &str| text.split(|c: char| !c.is_alphanumeric() && c != '_').any(|word| word == name);
        own.iter().any(|e| is_word(p.snippet(e.span)))
            || decl.params.iter().any(|x| x.name.as_str() == name)
            || p.own().any(|d| p.info(d).name == name)
    };
    let name = ["at", "time", "moment"].into_iter().find(|name| !is_taken(name))?;
    let insert = |at: Span, lo: u32, text: String| Edit { span: Span { lo, hi: lo, ..at }, text };
    let parameter = match decl.params.last() {
        Some(last) => insert(last.span, last.span.hi, format!(", {name}: Time")),
        None => insert(decl.info.name_span, behind_the_bracket(p, decl.info.name_span)?, format!("{name}: Time")),
    };
    let mut edits = vec![parameter];
    edits.extend(asks.into_iter().map(|span| Edit { span, text: name.to_string() }));
    let mut calls = Vec::new();
    let mut found = |e: &Expr| {
        if let ExprKind::Call { callee: Callee::Fn(called), args, .. } = &e.kind
            && *called == f
        {
            calls.push((e.span, args.is_empty()));
        }
    };
    for d in p.own() {
        exprs_of(p, d).into_iter().for_each(|e| walk_expr(p, e, &mut found));
        if let DeclRef::Test(t) = d {
            walk_block(p, &p.test(t).body, &mut found);
        }
    }
    // What a kind or a default copies is written once.
    calls.sort_by_key(|(span, _)| (span.file, span.lo));
    calls.dedup();
    for (span, is_bare) in calls {
        // A call that ends otherwise is one that the reader of the text wrote for its author.
        let inside = p.snippet(span).strip_suffix(')')?.trim_end();
        let text = match (is_bare, inside.ends_with('('), inside.ends_with(',')) {
            (true, ..) => NOW.to_string(),
            (false, true, _) => format!("{name}: {NOW}"),
            (false, _, true) => format!(" {name}: {NOW}"),
            (false, false, false) => format!(", {name}: {NOW}"),
        };
        edits.push(insert(span, span.hi - 1, text));
    }
    Some(edits)
}

/// Where the parameters of the declaration called at `name` begin: `fn late ()` may have a space before them.
fn behind_the_bracket(p: &Program, name: Span) -> Option<u32> {
    let rest = p.sources.get(name.file)?.text.get(name.hi as usize..)?;
    let spaces = rest.len() - rest.trim_start().len();
    rest.trim_start().starts_with('(').then_some(name.hi + u32::try_from(spaces).ok()? + 1)
}
