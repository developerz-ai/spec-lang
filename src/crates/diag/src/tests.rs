use super::*;
use spec_lang_syntax::{SourceFile, SourceMap};
use std::collections::BTreeSet;
use std::path::Path;

fn one_file(path: &str, text: &str, first_line: u32) -> (SourceMap, impl Fn(&str) -> Span + use<>) {
    let mut map = SourceMap::new();
    let id = map.add(SourceFile::new(path, text, first_line));
    let text = text.to_string();
    let at = move |what: &str| {
        let lo = text.find(what).unwrap();
        Span::new(id, lo as u32, (lo + what.len()) as u32)
    };
    (map, at)
}

#[test]
fn a_diagnostic_prints_every_part_it_has() {
    let (map, at) = one_file("m.slg", "state total: Int = 0;\nrule add(n: Int) = { total = totl / n; }\n", 1);
    let end = Span::new(at("; }").file, at("; }").lo, at("; }").lo);
    let d = Diag::error("E-NAME-UNKNOWN", at("totl"), "no `totl` in scope")
        .with_decl("m.add")
        .with_at("body.stmt[0]")
        .with_expected("a name", "totl")
        .with_edit(at("totl"), "total")
        .with_edit(at("/ n"), "")
        .with_alternative("rounds", vec![Edit { span: end, text: ".round()".into() }])
        .with_note("first line\nsecond line");
    let want = "\
error[E-NAME-UNKNOWN]: no `totl` in scope
  --> m.slg:2:30-2:34  in m.add body.stmt[0]
  |
2 | rule add(n: Int) = { total = totl / n; }
  |                              ^^^^
   = expected a name, found totl
   = edit: replace m.slg:2:30-2:34 with \"total\"
   = edit: delete m.slg:2:35-2:38
   = option: rounds: insert \".round()\" at m.slg:2:38-2:38
   = first line
     second line
";
    assert_eq!(d.human(&map), want);
    let place = |from: u32, to: u32| {
        format!(r#"{{"file":"m.slg","start":{{"line":2,"col":{from}}},"end":{{"line":2,"col":{to}}}}}"#)
    };
    let want = [
        r#"{"severity":"error","code":"E-NAME-UNKNOWN","message":"no `totl` in scope","#.to_string(),
        format!(r#""span":{},"decl":"m.add","at":"body.stmt[0]","#, place(30, 34)),
        r#""expected":"a name","found":"totl","#.to_string(),
        format!(r#""edits":[{{"at":{},"text":"total"}},{{"at":{},"text":""}}],"#, place(30, 34), place(35, 38)),
        format!(r#""alternatives":[{{"does":"rounds","edits":[{{"at":{},"text":".round()"}}]}}],"#, place(38, 38)),
        r#""notes":["first line\nsecond line"]}"#.to_string(),
    ];
    assert_eq!(d.json(&map).to_string(), want.concat());
}

/// Columns count code points, and a fence's lines are numbered in its document.
#[test]
fn a_snippet_stands_under_its_line() {
    let (map, at) = one_file("doc.md", "const é: Text = \"ü\";\nfn f() -> Int = {\n  return ü;\n}\n", 99);
    let head = |span: Span| Diag::error("E-PARSE", span, "x").human(&map);
    assert!(head(at("ü;")).contains("--> doc.md:101:10-101:12\n    |\n101 |   return ü;\n    |          ^^\n"));
    // A span over several lines is underlined to the end of its first one.
    assert!(head(at("{\n  return ü;\n}")).contains("\n100 | fn f() -> Int = {\n    |                 ^\n"));
    // The end of the file is a place, with no line to show.
    let end = map.get(at("fn").file).unwrap().text.len() as u32;
    assert!(head(Span::new(at("fn").file, end, end)).ends_with("--> doc.md:103:1-103:1\n"));
    assert_eq!(Diag::load("no file").human(&map), "error[E-LOAD]: no file\n  -->\n");
}

#[test]
fn json_escapes_what_json_must() {
    let text = JsonWriter::str("\"\\\n\r\t\u{1}é");
    assert_eq!(text.to_string(), r#""\"\\\n\r\t\u0001é""#);
}

/// Every code used in the workspace sources is in `codes.md`. The other
/// direction, a registered code nothing reports, is `cli/tests/golden.rs`.
#[test]
fn every_code_is_registered() {
    let mut used = BTreeSet::new();
    codes_under(&Path::new(env!("CARGO_MANIFEST_DIR")).join(".."), &mut used);
    let missing: Vec<_> = used.iter().filter(|c| !CODES.contains(&format!("| `{c}` |"))).collect();
    assert!(used.len() > 30, "found only {} codes: are the crates there?", used.len());
    assert!(missing.is_empty(), "codes missing from codes.md: {missing:?}");
}

/// The codes written as a whole string literal in the `.rs` files under `dir`, comments apart.
fn codes_under(dir: &Path, used: &mut BTreeSet<String>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let path = e.unwrap().path();
        if path.is_dir() {
            codes_under(&path, used);
        } else if path.extension().is_some_and(|x| x == "rs") {
            let text = std::fs::read_to_string(&path).unwrap();
            let code = text.lines().filter(|l| !l.trim_start().starts_with("//"));
            used.extend(code.flat_map(|l| l.split('"')).filter(|s| is_code(s)).map(str::to_string));
        }
    }
}

fn is_code(s: &str) -> bool {
    ["E-", "W-", "F-", "B-"].iter().any(|p| s.len() > p.len() && s.starts_with(p))
        && s.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-')
}
