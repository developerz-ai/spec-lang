//! `provenance.json` of a generated project: which emitted lines came from
//! which declaration (`docs/idea/10-compiler-and-ir.md`, "Provenance").
//!
//! ```json
//! {"spans":[
//! {"file":"src/board.ts","start":1,"end":12,"level":"decl","kind":"rule","decl":"todo.board.done","origin":"todo/board.slg:44"}
//! ]}
//! ```
//!
//! The crate `emit` writes it. A span whose `decl` names no declaration of
//! the program is kept and never matches.

use spec_lang_wire::Json;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Provenance {
    /// The backend's name: `rust`.
    pub backend: String,
    /// What a link to an emitted file starts with, relative to the site's
    /// folder: `../../../out/rust/`. Empty: files are named, not linked.
    pub href: String,
    pub spans: Vec<EmittedSpan>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EmittedSpan {
    /// Path inside the generated project.
    pub file: String,
    /// First and last line, 1-based.
    pub lines: (i128, i128),
    /// What it was generated from: `rule`, or `statement` for a part of one.
    pub kind: String,
    /// Qualified name of the declaration it was generated from.
    pub decl: String,
}

impl Provenance {
    /// Read the text of a `provenance.json` of the project printed for `backend`.
    pub fn parse(text: &str, backend: &str, href: &str) -> Result<Provenance, String> {
        let json = Json::parse(text).map_err(|e| format!("provenance: {e}"))?;
        let items = json.get("spans").and_then(Json::as_arr).ok_or("provenance: no `spans` array")?;
        let mut spans = Vec::new();
        for (i, s) in items.iter().enumerate() {
            let wrong = |name: &str, is: &str| format!("provenance: span {i} has no `{name}` that is {is}");
            let text = |name: &str| {
                let value = s.get(name).and_then(Json::as_str);
                value.map(str::to_string).ok_or_else(|| wrong(name, "a text"))
            };
            let line = |name: &str| s.get(name).and_then(Json::as_int).ok_or_else(|| wrong(name, "a line"));
            spans.push(EmittedSpan {
                file: text("file")?,
                lines: (line("start")?, line("end")?),
                kind: text("kind")?,
                decl: text("decl")?,
            });
        }
        spans.sort_by(|a, b| (&a.file, a.lines, &a.decl, &a.kind).cmp(&(&b.file, b.lines, &b.decl, &b.kind)));
        Ok(Provenance { backend: backend.to_string(), href: href.to_string(), spans })
    }

    /// The spans generated from one declaration, in file then line order.
    pub fn of_decl<'a>(&'a self, qname: &'a str) -> impl Iterator<Item = &'a EmittedSpan> {
        self.spans.iter().filter(move |s| s.decl == qname)
    }
}

impl EmittedSpan {
    /// `src/board/done.rs:1-12`.
    pub fn text(&self) -> String {
        match self.lines {
            (lo, hi) if lo == hi => format!("{}:{lo}", self.file),
            (lo, hi) => format!("{}:{lo}-{hi}", self.file),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_spans_in_a_fixed_order() {
        let text = r#"{"spans":[
{"file":"src/b.rs","start":4,"end":4,"level":"stmt","kind":"statement","decl":"m.b","origin":"m.slg:7"},
{"file":"src/a.rs","start":3,"end":9,"level":"decl","kind":"rule","decl":"m.a","origin":"m.slg:1"}
]}"#;
        let p = Provenance::parse(text, "rust", "../out/rust/").unwrap();
        assert_eq!(p.backend, "rust");
        let spans: Vec<_> = p.spans.iter().map(|s| (s.text(), s.kind.as_str())).collect();
        assert_eq!(spans, [("src/a.rs:3-9".into(), "rule"), ("src/b.rs:4".into(), "statement")]);
        assert_eq!(p.of_decl("m.a").count(), 1);
    }

    #[test]
    fn refuses_a_span_it_cannot_place() {
        let refused = |text: &str| Provenance::parse(text, "x", "").unwrap_err();
        let span = r#"{"spans":[{"file":"a.rs","start":1,"end":2,"kind":"rule","decl":"m.a"}]}"#;
        assert!(Provenance::parse(span, "x", "").is_ok());
        assert_eq!(refused(&span.replace(r#","decl":"m.a""#, "")), "provenance: span 0 has no `decl` that is a text");
        assert_eq!(
            refused(&span.replace(r#""end":2"#, r#""end":"2""#)),
            "provenance: span 0 has no `end` that is a line"
        );
        assert_eq!(refused(r#"{"files":[]}"#), "provenance: no `spans` array");
        assert!(refused(r#"{"spans":["#).starts_with("provenance: "));
    }
}
