//! What a program declares, a line each: where somebody begins who does not know it.

use crate::called;
use spec_lang_ir::{DeclRef, LabelSet, Program};
use spec_lang_wire::{Json, Object};

/// The characters of a form. A longer one ends in `..`.
const FORM: usize = 80;

/// One declaration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub module: String,
    pub decl: String,
    /// The word it is declared with: `rule`, or a kind of a library.
    pub kind: String,
    pub is_pub: bool,
    /// As it is written, without its notes and its body: `hold(n: SeatNo) -> Time`, `Seat = Free | Sold(to: Person)`.
    /// Its label is there: `@secret key: Option[Token] = none`.
    pub form: String,
    pub why: Option<String>,
}

/// The declarations of the project, or those of the module `name` and the ones below it, in the order written. `None`
/// when no module is called so.
pub(crate) fn listing(p: &Program, name: Option<&str>) -> Option<Vec<Listed>> {
    let modules = name.map(|name| called::modules(p, name));
    if modules.as_ref().is_some_and(|m| m.is_empty()) {
        return None;
    }
    let own = p.own().filter(|d| {
        let module = p.info(*d).module;
        let named = modules.as_ref().is_none_or(|m| m.contains(&module));
        p.module(module).library.is_none() && named && !p.is_part(*d)
    });
    Some(own.map(|d| listed(p, d)).collect())
}

fn listed(p: &Program, d: DeclRef) -> Listed {
    let info = p.info(d);
    let kind = p.written_kind(d);
    let text = p.snippet(info.span);
    let name_at = info.name_span.lo.saturating_sub(info.span.lo) as usize;
    let written = text.get(name_at..).unwrap_or(&info.name);
    // Of a type, a constant and a state what stands behind `=` says what it is; of the others it is the body.
    let end = if ["type", "const", "state"].contains(&kind) { written.find(';') } else { head(written) };
    let label = LabelSet::of(&info.labels).to_string();
    let written = written[..end.unwrap_or(written.len())].split_whitespace();
    let form = label.split_whitespace().chain(written).collect::<Vec<_>>().join(" ");
    Listed {
        module: p.module(info.module).name.clone(),
        decl: p.qualified(info),
        kind: kind.to_string(),
        is_pub: info.is_pub,
        form: cut(form),
        why: info.why.clone(),
    }
}

/// Where the head of a declaration ends: at the first `=`, `{` or `;` outside brackets.
fn head(text: &str) -> Option<usize> {
    let mut depth = 0u32;
    text.char_indices().find_map(|(i, c)| {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            '=' | '{' | ';' if depth == 0 => return Some(i),
            _ => {}
        }
        None
    })
}

fn cut(form: String) -> String {
    match form.char_indices().nth(FORM) {
        Some((end, _)) => format!("{} ..", form[..end].trim_end()),
        None => form,
    }
}

impl Listed {
    pub(crate) fn json(&self) -> Object {
        Object::new()
            .set("decl", &self.decl)
            .set("kind", &self.kind)
            .set("pub", self.is_pub)
            .set("form", &self.form)
            .set_opt("why", self.why.as_ref())
    }
}

pub(crate) fn json(all: &[Listed]) -> Json {
    all.iter().map(Listed::json).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_head_ends_where_the_body_begins() {
        let of = |text: &'static str| head(text).map(|end| text[..end].trim());
        assert_eq!(of("add(a: Int, b: Int = 1) -> Int = a + b;"), Some("add(a: Int, b: Int = 1) -> Int"));
        assert_eq!(of("up() = { n = 1; }"), Some("up()"));
        assert_eq!(of("said(n: Int);"), Some("said(n: Int)"));
        assert_eq!(of("shop { }"), Some("shop"));
    }

    #[test]
    fn a_long_form_says_that_it_goes_on() {
        assert_eq!(cut("x".repeat(80)), "x".repeat(80));
        assert_eq!(cut("ü".repeat(81)), format!("{} ..", "ü".repeat(80)));
    }
}
