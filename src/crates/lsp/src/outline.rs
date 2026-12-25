//! What a text declares, and its one layout, both by the text alone; and what all the open projects declare.

use crate::place::{self, Lines};
use crate::view::Places;
use crate::workspace::Workspace;
use spec_lang_syntax::ast::{Decl, Tail};
use spec_lang_syntax::{FileId, format, parse_all};
use spec_lang_wire::{Json, Object};

/// `textDocument/documentSymbol`. A text with errors shows the declarations that can be read.
pub(crate) fn symbols(text: &str) -> Json {
    let (tree, _) = parse_all(FileId(0), text);
    let lines = Lines::of(text);
    tree.decls.iter().map(|d| symbol(&lines, d)).collect()
}

fn symbol(lines: &Lines<'_>, d: &Decl) -> Object {
    let kind = d.kind.dotted();
    let children: Json = match &d.tail {
        Tail::Children(children) => children.iter().map(|c| symbol(lines, c)).collect(),
        _ => Json::Arr(Vec::new()),
    };
    Object::new()
        .set("name", &d.name.name)
        .set("detail", &kind)
        .set("kind", number(&kind))
        .set("range", lines.range(d.span.lo, d.span.hi))
        .set("selectionRange", lines.range(d.name.span.lo, d.name.span.hi))
        .set("children", children)
}

/// `workspace/symbol`: the declarations of the open projects with the letters of `query` in this order.
pub(crate) fn found(w: &Workspace, query: &str) -> Json {
    let wanted = query.to_lowercase();
    let fits = |name: &str| {
        let mut letters = name.chars().flat_map(char::to_lowercase);
        wanted.chars().all(|c| letters.any(|l| l == c))
    };
    let mut out = Vec::new();
    for (project, p) in w.programs() {
        let mut places = Places::of(w, p);
        let own = p.own().filter(|d| !p.is_part(*d) && fits(&p.qualified(p.info(*d))));
        for d in own {
            let info = p.info(d);
            let is_here = p.sources.get(info.name_span.file).is_some_and(|f| project.path_of(&f.path).is_some());
            if let Some(at) = is_here.then(|| places.now(info.name_span)).flatten() {
                let symbol = Object::new()
                    .set("name", &info.name)
                    .set("kind", number(p.kind_of(d)))
                    .set("containerName", &p.module(info.module).name);
                out.push(symbol.set("location", at.location()));
            }
        }
    }
    out.into()
}

/// The nearest `SymbolKind` of the protocol; a law is what it calls a boolean, a test an event.
pub(crate) fn number(kind: &str) -> u32 {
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
