//! What could be written at a place: names that mean something there, by the text up to it.

use crate::workspace::{Doc, Workspace};
use spec_lang_ir::{CORE_KINDS, DeclRef, Module, Program, TypeDef, UseItem, core_notes};
use spec_lang_syntax::lexer::lex;
use spec_lang_syntax::token::{Punct, RESERVED, Token, TokenKind};
use spec_lang_syntax::{FileId, parse_all};
use spec_lang_types::{Member, Offer};
use spec_lang_verbs::names::members_in_place_of;
use spec_lang_wire::{Json, Object};
use std::collections::BTreeMap;
use std::path::Path;

const BUILT_IN: [&str; 13] =
    ["Int", "Text", "Bool", "List", "Set", "Map", "Option", "Id", "Time", "Decimal", "Money", "Float", "Trace"];

/// Kinds of `CompletionItemKind`.
const METHOD: u32 = 2;
const FUNCTION: u32 = 3;
const FIELD: u32 = 5;
const VARIABLE: u32 = 6;
const CLASS: u32 = 7;
const MODULE: u32 = 9;
const PROPERTY: u32 = 10;
const KEYWORD: u32 = 14;
const VARIANT: u32 = 20;
const CONSTANT: u32 = 21;

/// By name, so that each is offered once.
#[derive(Default)]
struct Offers(BTreeMap<String, (u32, String)>);

impl Offers {
    fn add(&mut self, name: &str, kind: u32, detail: impl Into<String>) {
        self.0.entry(name.to_string()).or_insert_with(|| (kind, detail.into()));
    }

    fn json(self) -> Json {
        let item = |(name, (kind, detail)): (String, (u32, String))| {
            let detail = (!detail.is_empty()).then_some(detail);
            Object::new().set("label", name).set("kind", kind).set_opt("detail", detail)
        };
        self.0.into_iter().map(item).collect()
    }
}

/// `textDocument/completion` at byte `offset` of a document. The editor keeps those that fit what is typed.
pub(crate) fn offers(w: &Workspace, uri: &str, offset: u32) -> Json {
    let Some(doc) = w.doc(uri) else { return Json::Null };
    let before = doc.text.get(..offset as usize).unwrap_or(&doc.text);
    let head = before.trim_end_matches(|c: char| c.is_alphanumeric() || c == '_');
    let mut out = Offers::default();
    let program = w.state(doc).and_then(|s| s.program.as_ref()).map(|known| known.program());
    let module = program.and_then(|p| Some((p, module_at(p, &crate::uri::path(uri)?)?)));
    let line = before.lines().next_back().unwrap_or("");
    if let Some(note) = line.rfind('@').map(|i| &line[i + 1..]).filter(|note| is_path(note)) {
        notes(program, note.rsplit_once('.').map(|(library, _)| library), &mut out);
    } else if let Some(path) = line.trim_start().strip_prefix("use ") {
        if let Some(p) = program {
            uses(p, path.rsplit_once('.').map_or("", |(outer, _)| outer), &mut out);
        }
    } else if let Some(receiver) = head.strip_suffix('.') {
        if let Some((p, m)) = module {
            let name = last_word(receiver);
            // The program may call something else by the name of a handler, `tasks`, so that comes later.
            let _ = of_module(p, m, name, &mut out)
                || typed_members(w, doc, head, offset, &mut out)
                || of_handler(p, name, &mut out)
                || any_member(p, &mut out);
        }
    } else if ["", "pub "].contains(&&head[head.rfind('\n').map_or(0, |i| i + 1)..]) {
        kinds(module, &mut out);
    } else {
        locals(before, &mut out);
        if let Some((p, m)) = module {
            names(p, m, &mut out);
        }
        RESERVED.iter().chain(&["it"]).for_each(|word| out.add(word, KEYWORD, ""));
        BUILT_IN.iter().for_each(|name| out.add(name, CLASS, "built in"));
    }
    out.json()
}

/// Where a declaration begins: the kinds of the language, and those that the module declares or a library brings.
fn kinds(module: Option<(&Program, &Module)>, out: &mut Offers) {
    ["pub", "use"].iter().for_each(|word| out.add(word, KEYWORD, ""));
    CORE_KINDS.iter().for_each(|kind| out.add(kind, KEYWORD, "kind"));
    let Some((p, m)) = module else { return };
    let used = m.uses.iter().filter_map(|u| match u {
        UseItem::Vocabulary { name, .. } => p.library(name).map(|l| l.module),
        UseItem::Module { module, .. } => Some(*module),
        UseItem::Decl { .. } => None,
    });
    for of in used.map(|of| p.module(of)).chain([m]) {
        let kinds = of.words.kinds.iter().map(|k| &p.kind(*k).info.name);
        kinds.for_each(|name| out.add(name, KEYWORD, format!("kind of {}", of.name)));
    }
}

fn is_path(text: &str) -> bool {
    text.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.')
}

fn last_word(text: &str) -> &str {
    text.rsplit(|c: char| !(c.is_alphanumeric() || c == '_')).next().unwrap_or("")
}

pub(crate) fn module_at<'p>(p: &'p Program, path: &Path) -> Option<&'p Module> {
    p.modules.iter().find(|m| Path::new(&m.path) == path)
}

/// `@why`, `@terminal.title`: the notes of the language, and those of the libraries the program uses.
fn notes(p: Option<&Program>, library: Option<&str>, out: &mut Offers) {
    if library.is_none() {
        core_notes().for_each(|(name, on)| out.add(name, PROPERTY, format!("on {}", on.join(", "))));
    }
    for note in p.into_iter().flat_map(|p| &p.notes).filter(|n| !n.is_trigger()) {
        let (outer, name) =
            note.info.name.rsplit_once('.').map_or((None, note.info.name.as_str()), |(o, n)| (Some(o), n));
        if outer == library {
            out.add(name, PROPERTY, note.form());
        }
    }
}

/// The next name of `use todo.`: modules, what they declare for others, libraries.
fn uses(p: &Program, outer: &str, out: &mut Offers) {
    let inside = |name: &str| -> Option<String> {
        let rest = if outer.is_empty() { name } else { name.strip_prefix(outer)?.strip_prefix('.')? };
        rest.split('.').next().map(str::to_string)
    };
    for m in p.modules.iter().skip(1) {
        if let Some(next) = inside(&m.name) {
            out.add(&next, MODULE, m.library.as_ref().map_or("module", |_| "library"));
        }
        if m.name == outer {
            m.decls.iter().filter(|d| p.info(**d).is_pub).for_each(|d| decl(p, *d, out));
        }
    }
}

fn decl(p: &Program, d: DeclRef, out: &mut Offers) {
    let kind = match d {
        DeclRef::Type(_) => CLASS,
        DeclRef::Const(_) => CONSTANT,
        DeclRef::State(_) => VARIABLE,
        _ => FUNCTION,
    };
    let info = p.info(d);
    // What stands inside a type is called through it.
    if !info.name.contains('.') {
        let head = p.snippet(info.span).lines().find(|line| line.contains(&info.name)).unwrap_or("");
        out.add(&info.name, kind, head.trim().trim_end_matches(['{', '=', ' ']));
    }
}

fn variants(p: &Program, d: DeclRef, out: &mut Offers) {
    if let DeclRef::Type(t) = d
        && let TypeDef::Sum(variants) = &p.ty(t).def
    {
        variants.iter().for_each(|v| out.add(&v.name, VARIANT, &p.info(d).name));
    }
}

/// What a module can name: its own, what its `use` items bring, the handlers of its libraries.
fn names(p: &Program, m: &Module, out: &mut Offers) {
    for d in &m.decls {
        decl(p, *d, out);
        variants(p, *d, out);
    }
    for u in &m.uses {
        match u {
            UseItem::Decl { decl: d, .. } => {
                decl(p, *d, out);
                variants(p, *d, out);
            }
            UseItem::Module { alias, module, .. } => {
                out.add(alias, MODULE, format!("module {}", p.module(*module).name))
            }
            UseItem::Vocabulary { name, .. } => {
                let handlers = p.library(name).into_iter().flat_map(|l| p.library_handlers(l));
                handlers.for_each(|h| out.add(&p.handler(h).info.name, MODULE, format!("handler of {name}")));
            }
        }
    }
}

/// Behind `receiver.` where that is a module, what it declares. False for anything else.
fn of_module(p: &Program, m: &Module, receiver: &str, out: &mut Offers) -> bool {
    let of = m.uses.iter().find_map(|u| match u {
        UseItem::Module { alias, module, .. } if alias == receiver => Some(*module),
        _ => None,
    });
    if let Some(of) = of {
        let is_seen = |d: &&DeclRef| p.info(**d).is_pub || matches!(d, DeclRef::State(_));
        p.module(of).decls.iter().filter(is_seen).for_each(|d| decl(p, *d, out));
        return true;
    }
    false
}

/// Behind the name of a handler, what it does.
fn of_handler(p: &Program, receiver: &str, out: &mut Offers) -> bool {
    let Some(handler) = p.handlers.iter().find(|h| h.info.name == receiver) else { return false };
    handler.ops.iter().for_each(|op| out.add(&op.name, METHOD, format!("of {receiver}")));
    true
}

/// Behind a value: the members of its type. False when nobody knows it.
fn typed_members(w: &Workspace, doc: &Doc, head: &str, offset: u32, out: &mut Offers) -> bool {
    let after = doc.text.get(offset as usize..).unwrap_or("");
    let offers = members_behind(w, doc, head, after);
    for o in &offers {
        let kind = match o.member {
            Member::Core(_) | Member::Decl(_) => METHOD,
            _ => FIELD,
        };
        out.add(&o.name, kind, format!("{}{}", o.name, o.form));
    }
    !offers.is_empty()
}

/// The members of the value that `head` ends with, dot included, and `after` stands behind the cursor. The text is read
/// as if a word stood there, with what a statement that is being written lacks at its end. None when it is no program
/// even so.
pub(crate) fn members_behind(w: &Workspace, doc: &Doc, head: &str, after: &str) -> Vec<Offer> {
    const WORD: &str = "member_that_is_meant";
    let after = after.trim_start_matches(|c: char| c.is_alphanumeric() || c == '_');
    let read = || {
        let path = crate::uri::path(&doc.uri)?;
        let (project, unwritten) = w.state(doc)?.read.as_ref()?;
        let path = project.path_of(&path.to_string_lossy())?;
        let mut as_if = ["", ";", ")", ");", "));"].map(|end| format!("{head}{WORD}{end}{after}")).to_vec();
        // The rest of the line may be what the word made no sense with.
        let below = after.find('\n').map_or("", |i| &after[i..]);
        as_if.push(format!("{head}{WORD}{};{below}", closed(head)));
        let text = as_if.into_iter().find(|text| parse_all(FileId(0), text).1.is_empty())?;
        let mut texts = unwritten.clone();
        texts.insert(path, Some(text));
        Some(members_in_place_of(&project.load(&texts).ok()?.program, WORD))
    };
    read().unwrap_or_default()
}

/// What closes the brackets of the statement that a text ends in.
fn closed(text: &str) -> String {
    let mut open = Vec::new();
    for token in lex(FileId(0), text) {
        match token.kind {
            TokenKind::Punct(Punct::LParen) => open.push(')'),
            TokenKind::Punct(Punct::LBracket) => open.push(']'),
            TokenKind::Punct(Punct::LBrace) => open.push('}'),
            TokenKind::Punct(Punct::RParen | Punct::RBracket | Punct::RBrace) => {
                open.pop();
            }
            _ => {}
        }
    }
    open.into_iter().rev().take_while(|c| *c != '}').collect()
}

/// Every member that some value has: the least that can be said.
fn any_member(p: &Program, out: &mut Offers) -> bool {
    for t in p.own().filter_map(|d| if let DeclRef::Type(t) = d { Some(t) } else { None }) {
        let ty = p.ty(t);
        let fields = match &ty.def {
            TypeDef::Record(fields) => fields.iter().collect::<Vec<_>>(),
            TypeDef::Sum(variants) => variants.iter().flat_map(|v| &v.fields).collect(),
            TypeDef::Alias(_) | TypeDef::Rules(_) => Vec::new(),
        };
        fields.iter().for_each(|f| out.add(&f.name, FIELD, format!("{}({})", ty.info.name, p.snippet(f.span))));
    }
    let on_a_value = p.core.members.sigs.iter().filter(|(_, sig)| !sig.on_type);
    on_a_value.for_each(|((head, name), _)| out.add(name, METHOD, format!("of {head:?}")));
    true
}

/// The names bound before a place in the declaration it is in, told by the words around them: the text may not parse.
fn locals(before: &str, out: &mut Offers) {
    // A declaration starts at the start of a line, and nothing inside one does but what closes it.
    let starts = |line: &str| line.starts_with(|c: char| c.is_alphabetic() || c == '@');
    let mut from = before.len();
    for line in before.split_inclusive('\n').rev() {
        from -= line.len();
        let after_note = before[..from].lines().next_back().is_some_and(|line| line.starts_with('@'));
        if starts(line) && !after_note {
            break;
        }
    }
    let text = &before[from..];
    let tokens = lex(FileId(0), text);
    let word = |t: &Token| text.get(t.span.lo as usize..t.span.hi as usize).unwrap_or("");
    let is = |t: Option<&Token>, p: Punct| t.is_some_and(|t| t.kind == TokenKind::Punct(p));
    for (i, t) in tokens.iter().enumerate().filter(|(_, t)| t.kind == TokenKind::Word) {
        let last = i.checked_sub(1).and_then(|i| tokens.get(i));
        let next = tokens.get(i + 1);
        let bound = last.is_some_and(|t| ["let", "var", "for"].contains(&word(t)))
            || is(next, Punct::FatArrow)
            || is(next, Punct::Colon) && (is(last, Punct::LParen) || is(last, Punct::Comma));
        // The word that is being typed ends the text.
        if bound && next.is_some_and(|n| n.kind != TokenKind::Eof) {
            out.add(word(t), VARIABLE, "");
        }
    }
}
