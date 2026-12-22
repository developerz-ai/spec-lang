//! What a text declares, and its one layout. Both need the text alone.

use crate::place;
use spec_lang_syntax::ast::{Decl, Tail};
use spec_lang_syntax::{FileId, format, parse_all};
use spec_lang_wire::{Json, Object};

/// `textDocument/documentSymbol`. A text with errors shows the declarations that can be read.
pub(crate) fn symbols(text: &str) -> Json {
    let (tree, _) = parse_all(FileId(0), text);
    tree.decls.iter().map(|d| symbol(text, d)).collect()
}

fn symbol(text: &str, d: &Decl) -> Object {
    let kind = d.kind.dotted();
    let children: Json = match &d.tail {
        Tail::Children(children) => children.iter().map(|c| symbol(text, c)).collect(),
        _ => Json::Arr(Vec::new()),
    };
    Object::new()
        .set("name", &d.name.name)
        .set("detail", &kind)
        .set("kind", number(&kind))
        .set("range", place::range(text, d.span.lo, d.span.hi))
        .set("selectionRange", place::range(text, d.name.span.lo, d.name.span.hi))
        .set("children", children)
}

/// The nearest `SymbolKind` of the protocol; a law is what it calls a boolean, a test an event.
fn number(kind: &str) -> u32 {
    match kind {
        "type" => 23,
        "const" => 14,
        "state" => 13,
        "rule" => 6,
        "law" => 17,
        "test" | "event" => 24,
        "app" => 2,
        "handler" => 11,
        _ => 12,
    }
}

/// `textDocument/formatting`; none for a text that does not parse.
pub(crate) fn laid_out(text: &str) -> Json {
    let new = format(FileId(0), text).ok();
    new.and_then(|new| place::change(text, &new)).into_iter().collect()
}
