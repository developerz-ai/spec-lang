//! Documents: text with the places where it may break, in the algebra of Wadler's "A prettier printer". A group
//! is one line when it fits and breaks all its own lines when it does not; `print.rs` decides which.

use std::rc::Rc;
use unicode_width::UnicodeWidthChar;

/// A document, shared where it appears more than once (the variants of [`best`] share their parts).
#[derive(Clone, Debug)]
pub struct Doc(Rc<Node>);

#[derive(Debug)]
struct Node {
    kind: Kind,
    /// Holds a line that always breaks, so every group around it breaks too.
    breaks: bool,
    /// As `breaks`, but also when the flattest variant of a [`best`] inside holds one.
    will_break: bool,
    /// Holds a line of any kind.
    has_line: bool,
}

#[derive(Debug)]
pub enum Kind {
    Text {
        text: String,
        width: usize,
    },
    /// A space that vanishes at the end of a line.
    Space,
    Line(Line),
    /// Nothing, but every group around it breaks.
    Break,
    Seq(Vec<Doc>),
    Indent(Doc),
    Group {
        doc: Doc,
        /// Broken whether or not it fits.
        expand: bool,
    },
    /// One of two documents, as the group around it is broken or flat.
    IfBroken {
        broken: Doc,
        flat: Doc,
    },
    /// A space and the document, or a new line and the document indented when what comes before its own first
    /// break does not fit.
    Fluid(Doc),
    /// `head` as a group, then `tail`; when the head broke, `tail` is indented once more and `end` follows it.
    Hang {
        head: Doc,
        tail: Doc,
        end: Doc,
    },
    /// The first variant that fits, else the last one; the last may break anywhere.
    Best(Vec<Doc>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    /// Nothing, or a new line.
    Soft,
    /// A space, or a new line.
    Space,
    /// Always a new line.
    Hard,
    /// Always a new line, with an empty one before it.
    Blank,
}

impl Doc {
    fn new(kind: Kind) -> Doc {
        let any = |docs: &[Doc], f: fn(&Doc) -> bool| docs.iter().any(f);
        let (breaks, will_break, has_line) = match &kind {
            Kind::Text { .. } | Kind::Space => (false, false, false),
            Kind::Line(l) => {
                let always = matches!(l, Line::Hard | Line::Blank);
                (always, always, true)
            }
            Kind::Break => (true, true, false),
            Kind::Seq(ds) => (any(ds, Doc::breaks), any(ds, Doc::will_break), any(ds, Doc::has_line)),
            Kind::Indent(d) => (d.breaks(), d.will_break(), d.has_line()),
            Kind::Group { doc, expand } => (*expand || doc.breaks(), *expand || doc.will_break(), doc.has_line()),
            Kind::IfBroken { broken, flat } => (flat.breaks(), flat.will_break(), broken.has_line() || flat.has_line()),
            Kind::Fluid(d) => (d.breaks(), d.will_break(), true),
            Kind::Hang { head, tail, .. } => {
                let either = |f: fn(&Doc) -> bool| f(head) || f(tail);
                (either(Doc::breaks), either(Doc::will_break), either(Doc::has_line))
            }
            // Which variant is printed is decided inside, so a break in one does not break the groups around.
            Kind::Best(ds) => (false, ds.first().is_some_and(Doc::will_break), any(ds, Doc::has_line)),
        };
        Doc(Rc::new(Node { kind, breaks, will_break, has_line }))
    }

    pub fn kind(&self) -> &Kind {
        &self.0.kind
    }
    pub fn breaks(&self) -> bool {
        self.0.breaks
    }
    pub fn will_break(&self) -> bool {
        self.0.will_break
    }
    pub fn has_line(&self) -> bool {
        self.0.has_line
    }

    /// The document with the `{ ... }` it starts with in parentheses, where a `{` would open a block; nothing when it
    /// starts with something else.
    pub fn guarded(&self) -> Option<Doc> {
        match self.kind() {
            Kind::Seq(ds) => {
                let first = ds.iter().position(|d| !matches!(d.kind(), Kind::Break) && !d.is_nil())?;
                if matches!(ds[first].kind(), Kind::Text { text, .. } if text.starts_with('{')) {
                    return Some(seq(["(".into(), self.clone(), ")".into()]));
                }
                let mut ds = ds.clone();
                ds[first] = ds[first].guarded()?;
                Some(seq(ds))
            }
            Kind::Indent(d) => d.guarded().map(indent),
            Kind::Group { doc, expand } => doc.guarded().map(|d| group_if(d, *expand)),
            Kind::Best(ds) => ds.iter().map(Doc::guarded).collect::<Option<Vec<_>>>().map(best),
            _ => None,
        }
    }

    fn is_nil(&self) -> bool {
        matches!(self.kind(), Kind::Seq(ds) if ds.is_empty())
    }

    /// The document on one line: no place left where it may break. Lines that always break stay.
    pub fn flat(&self) -> Doc {
        match self.kind() {
            Kind::Line(Line::Soft) => nil(),
            Kind::Line(Line::Space) => space(),
            Kind::Text { .. } | Kind::Space | Kind::Line(_) | Kind::Break => self.clone(),
            Kind::Seq(ds) => seq(ds.iter().map(Doc::flat)),
            Kind::Indent(d) => indent(d.flat()),
            Kind::Group { doc, .. } => doc.flat(),
            Kind::IfBroken { flat, .. } => flat.flat(),
            Kind::Fluid(d) => seq([space(), d.flat()]),
            Kind::Hang { head, tail, .. } => seq([head.flat(), tail.flat()]),
            Kind::Best(ds) => ds.first().map_or_else(nil, Doc::flat),
        }
    }
}

impl From<&str> for Doc {
    fn from(s: &str) -> Doc {
        Doc::new(Kind::Text { text: s.to_string(), width: width(s) })
    }
}

/// Columns the text takes in a terminal.
pub fn width(s: &str) -> usize {
    if s.is_ascii() { s.len() } else { s.chars().map(|c| c.width().unwrap_or(0)).sum() }
}

pub fn seq(docs: impl IntoIterator<Item = Doc>) -> Doc {
    Doc::new(Kind::Seq(docs.into_iter().collect()))
}

pub fn nil() -> Doc {
    seq([])
}

pub fn space() -> Doc {
    Doc::new(Kind::Space)
}

pub fn line(l: Line) -> Doc {
    Doc::new(Kind::Line(l))
}

/// Breaks every group around it.
pub fn expand_parent() -> Doc {
    Doc::new(Kind::Break)
}

pub fn indent(d: Doc) -> Doc {
    Doc::new(Kind::Indent(d))
}

/// Flat when it fits on the line, else its own lines break.
pub fn group(d: Doc) -> Doc {
    group_if(d, false)
}

/// A group that breaks when `expand`, whether or not it fits.
pub fn group_if(doc: Doc, expand: bool) -> Doc {
    let expand = expand || doc.breaks();
    Doc::new(Kind::Group { doc, expand })
}

pub fn if_broken(broken: Doc, flat: Doc) -> Doc {
    Doc::new(Kind::IfBroken { broken, flat })
}

pub fn fluid(d: Doc) -> Doc {
    Doc::new(Kind::Fluid(d))
}

pub fn hang(head: Doc, tail: Doc, end: Doc) -> Doc {
    Doc::new(Kind::Hang { head, tail, end })
}

pub fn best(variants: Vec<Doc>) -> Doc {
    Doc::new(Kind::Best(variants))
}

/// The document on lines of its own, indented, when the group around it breaks.
pub fn soft_block(d: Doc) -> Doc {
    seq([indent(seq([line(Line::Soft), d])), line(Line::Soft)])
}

/// As [`soft_block`], with a space at each end when flat: `{ a }`.
pub fn spaced_block(d: Doc) -> Doc {
    seq([indent(seq([line(Line::Space), d])), line(Line::Space)])
}

/// The document always on lines of its own, indented.
pub fn hard_block(d: Doc) -> Doc {
    seq([indent(seq([line(Line::Hard), d])), line(Line::Hard)])
}

/// A new line and the document indented when the group around it breaks, else a space.
pub fn indented_line(d: Doc) -> Doc {
    indent(seq([line(Line::Space), d]))
}

/// A column that nothing may stand in at the end of a line. It is measured and not printed.
pub fn free_column() -> Doc {
    Doc::new(Kind::Text { text: String::new(), width: 1 })
}

/// The items with `separator` between them.
pub fn join(items: impl IntoIterator<Item = Doc>, separator: Doc) -> Doc {
    let mut out = Vec::new();
    for item in items {
        if !out.is_empty() {
            out.push(separator.clone());
        }
        out.push(item);
    }
    seq(out)
}

/// `a, b, c`, one per line with a comma after the last when the group around it breaks.
pub fn comma_list(items: impl IntoIterator<Item = Doc>) -> Doc {
    seq([join(items, seq([",".into(), line(Line::Space)])), if_broken(",".into(), nil())])
}

/// As [`comma_list`], but as many on a line as fit.
pub fn filled(items: impl IntoIterator<Item = Doc>) -> Doc {
    let mut out: Vec<Doc> = Vec::new();
    for item in items {
        let first = out.is_empty();
        out.push(if first { item } else { seq([",".into(), group(seq([line(Line::Space), item]))]) });
    }
    out.push(if_broken(",".into(), nil()));
    seq(out)
}
