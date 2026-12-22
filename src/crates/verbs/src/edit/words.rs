//! The words of a module that mean something in the program, each with what the text around it says.

use spec_lang_ir::{DeclRef, Module, NameTarget, Program};
use spec_lang_syntax::Span;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Word {
    pub(crate) span: Span,
    pub(crate) to: NameTarget,
    /// The `board.` it is called through, up to the word.
    pub(crate) qualifier: Option<Span>,
    /// It stands behind a value, `w.tasks`: it is found on the value, not in the module.
    pub(crate) member: bool,
    /// The place of a `@uses`, which calls another module by the last part of its name, whatever a `use` binds. A
    /// handler in one goes by its bare name, as in a body.
    pub(crate) label: bool,
    /// Which `use` item it stands in.
    pub(crate) in_use: Option<usize>,
}

pub(crate) fn words(p: &Program, m: &Module) -> Vec<Word> {
    let Some(tree) = &m.ast else { return Vec::new() };
    let within = |outer: Span, s: Span| outer.lo <= s.lo && s.hi <= outer.hi;
    let notes = tree.decls.iter().flat_map(|d| &d.notes);
    let labels: Vec<Span> = notes.filter(|n| n.path.dotted() == "uses").map(|n| n.span).collect();
    let text = p.sources.get(tree.span.file).map_or("", |f| f.text.as_str());
    let from = p.names.partition_point(|n| n.span.file < tree.span.file);
    let here = p.names.iter().skip(from).take_while(|n| n.span.file == tree.span.file);
    let mut before: Option<(Span, NameTarget)> = None;
    let mut out = Vec::new();
    for n in here {
        let is_dot = |s: Span| text.get(s.hi as usize..n.span.lo as usize).is_some_and(|gap| gap.trim() == ".");
        let qualifier = before
            .filter(|(s, to)| matches!(to, NameTarget::Module(_)) && is_dot(*s))
            .map(|(s, _)| Span { hi: n.span.lo, ..s });
        let dotted = text.get(..n.span.lo as usize).is_some_and(|t| t.trim_end().ends_with('.'));
        let handler = matches!(n.to, NameTarget::Decl(DeclRef::Handler(_)));
        out.push(Word {
            span: n.span,
            to: n.to,
            qualifier,
            member: dotted && qualifier.is_none(),
            label: !handler && labels.iter().any(|l| within(*l, n.span)),
            in_use: tree.uses.iter().position(|u| within(u.span, n.span)),
        });
        before = Some((n.span, n.to));
    }
    out
}

/// The declaration a word leans on: a variant is its type's.
pub(crate) fn declared(to: NameTarget) -> Option<DeclRef> {
    match to {
        NameTarget::Decl(d) => Some(d),
        NameTarget::Variant(t, _) => Some(DeclRef::Type(t)),
        NameTarget::Module(_) | NameTarget::Local(_) | NameTarget::Op(_) => None,
    }
}

/// `text` with other texts for some ranges of it, none of which touch.
pub(crate) fn replaced(text: &str, mut new: Vec<(Span, String)>) -> String {
    new.sort_by_key(|(s, _)| (s.lo, s.hi));
    let (mut out, mut from) = (String::new(), 0);
    for (span, word) in new {
        out.push_str(text.get(from..span.lo as usize).unwrap_or(""));
        out.push_str(&word);
        from = span.hi as usize;
    }
    out + text.get(from..).unwrap_or("")
}
