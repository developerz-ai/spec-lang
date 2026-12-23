//! Which printed lines come from which declaration or statement. A printer wraps text in a mark while it builds it;
//! the marks survive joining and indenting, are taken out before the formatter runs, and are found again after it by
//! counting words: a formatter moves spaces, commas and parentheses, never a word.
//!
//! ```text
//! let text = marks.around(mark, item);            // while printing
//! let taken = marks.take(&raw)?;                  // `taken.text` goes to the formatter
//! let lines = taken.place(&formatted)?;           // the lines each mark has in the result
//! ```

/// What a mark is around.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Decl,
    Stmt,
}

impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Level::Decl => "decl",
            Level::Stmt => "stmt",
        }
    }
}

/// Where a piece of printed text comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark {
    pub level: Level,
    /// `rule`, `fn`, `type`, `guard`: one lower-case word.
    pub kind: &'static str,
    /// The declaration's qualified name.
    pub decl: String,
    /// `todo/board.slg:16` ([`crate::project::location`]).
    pub origin: String,
}

/// The lines a mark has in a formatted file, from 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lines {
    pub mark: Mark,
    pub start: usize,
    pub end: usize,
}

/// Three characters of a private-use area, which a source text can hold too: a printer writes those as escapes in
/// the language's text literals ([`is_mark`]).
const OPEN: char = '\u{E000}';
const NUMBERED: char = '\u{E001}';
const CLOSE: char = '\u{E002}';

/// Whether a character is one of a mark's, so a text literal must not hold it raw.
pub fn is_mark(c: char) -> bool {
    matches!(c, OPEN | NUMBERED | CLOSE)
}

/// The marks of one file.
#[derive(Debug, Default)]
pub struct Marks {
    all: Vec<Mark>,
}

/// A file without its marks, and the words each was around.
#[derive(Debug)]
pub struct Taken {
    pub text: String,
    words: usize,
    regions: Vec<Region>,
}

#[derive(Debug)]
struct Region {
    mark: Mark,
    first: usize,
    /// One past its last word.
    end: usize,
    /// How many `}` follow its last word: its last line is that of the last of them.
    closers: usize,
}

impl Marks {
    pub fn new() -> Marks {
        Marks::default()
    }

    /// `text` with the mark around it.
    pub fn around(&mut self, mark: Mark, text: &str) -> String {
        self.all.push(mark);
        format!("{OPEN}{}{NUMBERED}{text}{CLOSE}", self.all.len() - 1)
    }

    /// The text without marks. An error is a bug of the printer: a mark cut in two, or a private character raw.
    pub fn take(&self, raw: &str) -> Result<Taken, String> {
        let mut out = Taken { text: String::with_capacity(raw.len()), words: 0, regions: Vec::new() };
        // Open regions: the mark, its first word, and the `}` since the last word.
        let mut open: Vec<(usize, usize)> = Vec::new();
        let mut closers = 0;
        let mut in_word = false;
        let mut cs = raw.chars();
        while let Some(c) = cs.next() {
            match c {
                OPEN => {
                    let number: String = cs.by_ref().take_while(|c| *c != NUMBERED).collect();
                    let mark = number.parse().map_err(|_| "a mark without its number".to_string())?;
                    open.push((mark, out.words));
                    in_word = false;
                }
                CLOSE => {
                    let (mark, first) = open.pop().ok_or("a mark that ends and never began")?;
                    let mark = self.all.get(mark).ok_or("a mark of another file")?.clone();
                    if out.words > first {
                        out.regions.push(Region { mark, first, end: out.words, closers });
                    }
                    in_word = false;
                }
                NUMBERED => return Err("a mark's number without a mark".into()),
                c => {
                    let word = is_word(c);
                    if word && !in_word {
                        out.words += 1;
                        closers = 0;
                    }
                    closers += usize::from(c == '}');
                    in_word = word;
                    out.text.push(c);
                }
            }
        }
        if !open.is_empty() {
            return Err("a mark that never ends".into());
        }
        out.regions.sort_by_key(|r| (r.first, std::cmp::Reverse(r.end)));
        Ok(out)
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

impl Taken {
    /// The lines of every mark in the formatted text, in the order they start. An error when the formatter added,
    /// dropped or cut a word, so no line can be trusted.
    pub fn place(&self, formatted: &str) -> Result<Vec<Lines>, String> {
        // Per word its line, and the lines of the `}` between it and the next word.
        let mut words: Vec<(usize, Vec<usize>)> = Vec::with_capacity(self.words);
        for (n, line) in (1..).zip(formatted.split('\n')) {
            let mut in_word = false;
            for c in line.chars() {
                let word = is_word(c);
                if word && !in_word {
                    words.push((n, Vec::new()));
                } else if c == '}'
                    && let Some((_, closers)) = words.last_mut()
                {
                    closers.push(n);
                }
                in_word = word;
            }
        }
        if words.len() != self.words {
            return Err(format!("the formatter changed {} words into {}", self.words, words.len()));
        }
        let lines = |r: &Region| {
            let (start, _) = words.get(r.first)?;
            let (last, closers) = words.get(r.end.checked_sub(1)?)?;
            let end = r.closers.checked_sub(1).and_then(|k| closers.get(k).or(closers.last())).unwrap_or(last);
            Some(Lines { mark: r.mark.clone(), start: *start, end: *end })
        };
        Ok(self.regions.iter().filter_map(lines).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mark(level: Level, decl: &str) -> Mark {
        Mark { level, kind: "rule", decl: decl.into(), origin: format!("{decl}.slg:1") }
    }

    fn at(lines: &[Lines]) -> Vec<(&str, usize, usize)> {
        lines.iter().map(|l| (l.mark.decl.as_str(), l.start, l.end)).collect()
    }

    #[test]
    fn a_mark_is_found_again_after_the_formatter() {
        let mut m = Marks::new();
        let inner = m.around(mark(Level::Stmt, "s"), "if a { return b; }");
        let f = m.around(mark(Level::Decl, "f"), &format!("fn f() {{ {inner} let c = d; }}"));
        let g = m.around(mark(Level::Decl, "g"), "fn g() {}");
        let taken = m.take(&format!("use x;\n{f}\n{g}\n")).expect("whole marks");
        assert_eq!(taken.text, "use x;\nfn f() { if a { return b; } let c = d; }\nfn g() {}\n");
        let formatted = "use x;\n\nfn f() {\n    if a {\n        return b;\n    }\n    let c = d;\n}\n\nfn g() {}\n";
        assert_eq!(taken.place(formatted).as_deref().map(at), Ok(vec![("f", 3, 8), ("s", 4, 6), ("g", 10, 10)]));
    }

    #[test]
    fn a_formatter_that_changes_words_is_an_error() {
        let mut m = Marks::new();
        let raw = m.around(mark(Level::Decl, "f"), "a b");
        let taken = m.take(&raw).expect("whole marks");
        assert!(taken.place("a").is_err() && taken.place("a b c").is_err() && taken.place("a\n, b").is_ok());
    }

    #[test]
    fn a_mark_cut_in_two_is_an_error() {
        let mut m = Marks::new();
        let raw = m.around(mark(Level::Decl, "f"), "a");
        for cut in [&raw[..raw.len() - CLOSE.len_utf8()], &raw[OPEN.len_utf8()..], "\u{E002}"] {
            assert!(m.take(cut).is_err(), "{cut:?}");
        }
        assert!(Marks::new().take(&raw).is_err(), "a mark of another file");
    }

    #[test]
    fn a_mark_around_no_word_has_no_lines() {
        let mut m = Marks::new();
        let raw = format!("a {}", m.around(mark(Level::Stmt, "f"), "{}"));
        assert_eq!(m.take(&raw).expect("whole marks").place("a {}"), Ok(Vec::new()));
    }
}
