//! What a call that is being written takes, and which of it is next.

use crate::complete::{members_behind, module_at};
use crate::workspace::{Doc, Workspace};
use spec_lang_ir::{DeclRef, Field, Module, NameTarget, Param, Program, TypeDef, UseItem};
use spec_lang_syntax::FileId;
use spec_lang_syntax::lexer::lex;
use spec_lang_syntax::token::{Punct, TokenKind};
use spec_lang_wire::{Json, Object};

/// A call whose brackets are open, by the words before them.
#[derive(Debug, PartialEq, Eq)]
struct Call<'t> {
    /// `board`, `add` of `board.add(`.
    path: Vec<&'t str>,
    is_note: bool,
    /// The byte its last word begins at.
    word: usize,
    /// How many arguments stand before the cursor.
    before: usize,
    /// The name that the argument of now is given by.
    named: Option<&'t str>,
}

/// What something is called with: its text, and each parameter as it stands there, behind its name.
struct Form {
    label: String,
    params: Vec<(String, String)>,
    why: Option<String>,
}

/// `textDocument/signatureHelp` at byte `offset` of a document.
pub(crate) fn help(w: &Workspace, uri: &str, offset: u32) -> Option<Json> {
    let doc = w.doc(uri)?;
    let before = doc.text.get(..offset as usize)?;
    // The nearest that means something: `add(1, (2` is in brackets of its own, and in the call.
    let (call, form) = open_calls(before).into_iter().find_map(|call| {
        let form = form(w, doc, before, offset, &call)?;
        Some((call, form))
    })?;
    let by_name = call.named.and_then(|name| form.params.iter().position(|(n, _)| n == name));
    let next = by_name.unwrap_or(call.before);
    let params: Json = form.params.iter().map(|(_, text)| Object::new().set("label", text)).collect();
    let signature = Object::new().set("label", form.label).set_opt("documentation", form.why).set("parameters", params);
    let all: Json = [signature].into_iter().collect();
    Some(Object::new().set("signatures", all).set("activeSignature", 0).set("activeParameter", next).into())
}

/// The calls that are open at the end of a text, the innermost first, up to the braces around them.
fn open_calls(text: &str) -> Vec<Call<'_>> {
    struct Open {
        kind: Punct,
        at: usize,
        commas: usize,
        /// The first token of the argument of now.
        from: usize,
    }
    let tokens = lex(FileId(0), text);
    let mut open: Vec<Open> = Vec::new();
    for (i, t) in tokens.iter().enumerate() {
        let TokenKind::Punct(kind) = t.kind else { continue };
        match kind {
            Punct::LParen | Punct::LBracket | Punct::LBrace => open.push(Open { kind, at: i, commas: 0, from: i + 1 }),
            Punct::RParen | Punct::RBracket | Punct::RBrace => {
                open.pop();
            }
            Punct::Comma => {
                if let Some(last) = open.last_mut() {
                    (last.commas, last.from) = (last.commas + 1, i + 1);
                }
            }
            _ => {}
        }
    }
    let word = |i: usize| {
        let t = tokens.get(i).filter(|t| t.kind == TokenKind::Word)?;
        text.get(t.span.lo as usize..t.span.hi as usize)
    };
    let is = |i: usize, p: Punct| tokens.get(i).is_some_and(|t| t.kind == TokenKind::Punct(p));
    let call = |o: &Open| {
        let last = o.at.checked_sub(1)?;
        let mut path = vec![word(last)?];
        let mut first = last;
        while first >= 2 && is(first - 1, Punct::Dot) {
            // Behind a value that is no name only the member counts.
            let Some(outer) = word(first - 2) else { break };
            path.insert(0, outer);
            first -= 2;
        }
        let is_note = first.checked_sub(1).is_some_and(|i| is(i, Punct::At));
        let named = word(o.from).filter(|_| is(o.from + 1, Punct::Colon));
        Some(Call { path, is_note, word: tokens[last].span.lo as usize, before: o.commas, named })
    };
    let near = open.iter().rev().take_while(|o| o.kind != Punct::LBrace);
    near.filter(|o| o.kind == Punct::LParen).filter_map(call).collect()
}

fn form(w: &Workspace, doc: &Doc, before: &str, offset: u32, call: &Call<'_>) -> Option<Form> {
    let p = w.state(doc)?.program.as_ref()?.program();
    let name = call.path.join(".");
    if call.is_note {
        let note = p.notes.iter().find(|n| n.info.name == name && !n.is_trigger())?;
        return Some(written(&note.form(), note.info.why.clone()));
    }
    let m = module_at(p, &crate::uri::path(&doc.uri)?)?;
    if let Some(to) = meant(p, m, &call.path) {
        return declared(p, &name, to);
    }
    let head = before.get(..call.word).filter(|head| head.trim_end().ends_with('.'))?;
    let member = call.path.last()?;
    let offers = members_behind(w, doc, head, doc.text.get(offset as usize..).unwrap_or(""));
    let offer = offers.into_iter().find(|o| o.name == *member && o.form.starts_with('('))?;
    Some(written(&format!("{member}{}", offer.form), None))
}

/// A text whose first brackets hold the parameters, between commas.
fn written(label: &str, why: Option<String>) -> Form {
    let mut params = Vec::new();
    let (mut depth, mut from) = (0, 0);
    for (i, c) in label.char_indices() {
        match c {
            '(' | '[' => {
                depth += 1;
                if depth == 1 {
                    from = i + 1;
                }
            }
            ')' | ']' | ',' if depth == 1 => {
                let one = label[from..i].trim();
                if !one.is_empty() {
                    let name = one.split([':', ' ']).next().unwrap_or(one);
                    params.push((name.to_string(), one.to_string()));
                }
                from = i + 1;
                if c != ',' {
                    break;
                }
            }
            ')' | ']' => depth -= 1,
            _ => {}
        }
    }
    Form { label: label.to_string(), params, why }
}

/// What the words before the brackets mean in a module, by the names it has.
fn meant(p: &Program, m: &Module, path: &[&str]) -> Option<NameTarget> {
    let (last, outer) = path.split_last()?;
    match outer {
        [] => in_scope(p, m, last),
        // What a task, an event and a value of a record are called with is what they take.
        [.., of] if ["start", "emit"].contains(last) => {
            let to = meant(p, m, outer).or_else(|| in_scope(p, m, of))?;
            matches!(to, NameTarget::Decl(DeclRef::Rule(_) | DeclRef::Event(_))).then_some(to)
        }
        [of] => {
            let of_module = m.uses.iter().find_map(|u| match u {
                UseItem::Module { alias, module, .. } if alias == of => declares(p, p.module(*module), last),
                _ => None,
            });
            of_module.or_else(|| {
                let (id, handler) = p.handlers.iter().enumerate().find(|(_, h)| h.info.name == *of)?;
                let op = handler.ops.iter().position(|op| op.name == *last)?;
                let number = |n: usize| u32::try_from(n).ok();
                Some(NameTarget::Op(spec_lang_ir::Effect {
                    handler: spec_lang_ir::HandlerId(number(id)?),
                    op: number(op)?,
                }))
            })
        }
        _ => None,
    }
}

fn in_scope(p: &Program, m: &Module, name: &str) -> Option<NameTarget> {
    let used = m.uses.iter().find_map(|u| match u {
        UseItem::Decl { name: known, decl, .. } if known == name => Some(NameTarget::Decl(*decl)),
        UseItem::Decl { decl, .. } => variant(p, *decl, name),
        _ => None,
    });
    used.or_else(|| declares(p, m, name))
}

/// The declaration or the variant of this name in a module.
fn declares(p: &Program, m: &Module, name: &str) -> Option<NameTarget> {
    let own = m.decls.iter().find(|d| p.info(**d).name == name).map(|d| NameTarget::Decl(*d));
    own.or_else(|| m.decls.iter().find_map(|d| variant(p, *d, name)))
}

fn variant(p: &Program, d: DeclRef, name: &str) -> Option<NameTarget> {
    let DeclRef::Type(t) = d else { return None };
    let TypeDef::Sum(variants) = &p.ty(t).def else { return None };
    let tag = variants.iter().position(|v| v.name == name)?;
    Some(NameTarget::Variant(t, u32::try_from(tag).ok()?))
}

fn declared(p: &Program, name: &str, to: NameTarget) -> Option<Form> {
    let params = |all: &[Param]| all.iter().map(|x| (x.name.to_string(), p.snippet(x.span).to_string())).collect();
    let fields = |all: &[Field]| all.iter().map(|f| (f.name.to_string(), p.snippet(f.span).to_string())).collect();
    let mut result = None;
    let mut why = None;
    let params: Vec<(String, String)> = match to {
        NameTarget::Decl(d) => {
            why.clone_from(&p.info(d).why);
            result = p.ast_of(d).and_then(|tree| tree.result.as_ref()).map(|r| p.snippet(r.ty.span));
            match d {
                DeclRef::Fn(f) => params(&p.func(f).params),
                DeclRef::Rule(r) => params(&p.rule(r).params),
                DeclRef::Test(t) => params(&p.test(t).params),
                DeclRef::Event(e) => params(&p.event(e).params),
                DeclRef::Type(t) => match &p.ty(t).def {
                    TypeDef::Record(all) => fields(all),
                    _ => return None,
                },
                _ => return None,
            }
        }
        NameTarget::Variant(t, tag) => match &p.ty(t).def {
            TypeDef::Sum(variants) => fields(&variants.get(tag as usize)?.fields),
            _ => return None,
        },
        NameTarget::Op(e) => params(p.effect_op(e)?.params.as_deref()?),
        _ => return None,
    };
    let texts: Vec<&str> = params.iter().map(|(_, text)| text.as_str()).collect();
    let result = result.map_or(String::new(), |ty| format!(" -> {ty}"));
    Some(Form { label: format!("{name}({}){result}", texts.join(", ")), params, why })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn nearest(text: &str) -> Option<(String, usize, Option<&str>)> {
        open_calls(text).into_iter().next().map(|c| (c.path.join("."), c.before, c.named))
    }

    #[test]
    fn a_call_is_found_by_its_open_brackets() {
        let is = |path: &str, before: usize, named: Option<&'static str>| Some((path.to_string(), before, named));
        assert_eq!(nearest("rule f() = {\n  add("), is("add", 0, None));
        assert_eq!(nearest("board.add(1, f(2, 3), "), is("board.add", 2, None));
        assert_eq!(nearest("add(1, title: \"a, b"), is("add", 1, Some("title")));
        assert_eq!(nearest("xs.filter(it > 1).map("), is("map", 0, None));
        assert_eq!(nearest("add(1, [2, "), is("add", 1, None));
        assert_eq!(nearest("add(1)"), None);
        assert_eq!(nearest("add(x => { let y = "), None, "the block is a place of its own");
        assert!(open_calls("@page(").first().unwrap().is_note);
    }

    #[test]
    fn the_parameters_stand_between_the_first_brackets() {
        let form = written("fold(start: B, f: (B, A) -> B) -> B", None);
        let names: Vec<&str> = form.params.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["start", "f"]);
        assert_eq!(form.params[1].1, "f: (B, A) -> B");
        assert!(written("keys()", None).params.is_empty());
    }
}
