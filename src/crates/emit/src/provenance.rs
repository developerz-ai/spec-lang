//! `provenance.json`: for each printed file, which lines come from which declaration, and every check of the program by its
//! name. The `view` crate reads the first, the `bin/check` of a printed project the second.

use crate::marks::Lines;
use spec_lang_lir::{Check, OutFile};
use spec_lang_wire::Object;

/// The path of the file in a printed project.
pub const PATH: &str = "provenance.json";

/// The file for the marks of each printed file, one span on a line, in path and line order, then one check on a line.
pub fn file<'a>(files: impl IntoIterator<Item = (&'a str, &'a [Lines])>, checks: &[Check]) -> OutFile {
    let mut spans: Vec<(&str, &Lines)> =
        files.into_iter().flat_map(|(path, lines)| lines.iter().map(move |l| (path, l))).collect();
    // Stable: a declaration before the statements that start on its first line.
    spans.sort_by_key(|(path, l)| (*path, l.start, std::cmp::Reverse(l.end), l.mark.level));
    let spans: Vec<String> = spans
        .into_iter()
        .map(|(path, l)| {
            Object::new()
                .set("file", path)
                .set("start", l.start)
                .set("end", l.end)
                .set("level", l.mark.level.as_str())
                .set("kind", l.mark.kind)
                .set("decl", &l.mark.decl)
                .set("origin", &l.mark.origin)
                .to_string()
        })
        .collect();
    // A name is of letters, digits, `_`, `.`, and the ` case[1]` of a row.
    let checks: Vec<String> = checks.iter().map(|c| format!("\"{}\"", c.name)).collect();
    let text = format!("{{\"spans\":[\n{}\n],\n\"checks\":[\n{}\n]}}\n", spans.join(",\n"), checks.join(",\n"));
    OutFile::new(PATH, text, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::marks::{Level, Mark};

    #[test]
    fn spans_are_in_path_and_line_order() {
        let at = |level, start, end| Lines {
            mark: Mark { level, kind: "rule", decl: "m.add".into(), origin: "m.slg:3".into() },
            start,
            end,
        };
        let b = [at(Level::Stmt, 4, 4), at(Level::Decl, 2, 9)];
        let a = [at(Level::Decl, 1, 1)];
        let file = file([("src/b.rs", b.as_slice()), ("src/a.rs", a.as_slice())], &[]);
        let text = String::from_utf8_lossy(&file.bytes);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 8);
        assert_eq!(
            lines[1],
            r#"{"file":"src/a.rs","start":1,"end":1,"level":"decl","kind":"rule","decl":"m.add","origin":"m.slg:3"},"#
        );
        assert!(lines[2].contains(r#""start":2"#) && lines[3].contains(r#""level":"stmt""#));
    }
}
