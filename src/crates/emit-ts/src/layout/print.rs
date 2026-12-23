//! Prints a document in lines of at most `width` columns, where its groups allow it.

use super::doc::{Doc, Kind, Line};

/// Spaces per level of indentation.
pub const INDENT: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    /// Lines that need not break are spaces or nothing.
    Flat,
    Broken,
}

#[derive(Clone, Debug)]
struct Cmd {
    indent: usize,
    mode: Mode,
    doc: Doc,
}

pub fn print(doc: &Doc, width: usize) -> String {
    let mut p = Printer {
        out: String::new(),
        column: 0,
        indent: 0,
        space: false,
        measured: false,
        width,
        todo: vec![Cmd { indent: 0, mode: Mode::Broken, doc: doc.clone() }],
    };
    while let Some(cmd) = p.todo.pop() {
        p.step(cmd);
    }
    p.out
}

struct Printer {
    out: String,
    /// Columns written on this line; 0 until its first text, whose indentation is `indent`.
    column: usize,
    indent: usize,
    /// A space is due before the next text on this line.
    space: bool,
    /// What is being printed flat was measured since the last new line, so the groups in it need no measuring.
    measured: bool,
    width: usize,
    /// What is left to print, last first.
    todo: Vec<Cmd>,
}

impl Printer {
    fn step(&mut self, Cmd { indent, mode, doc }: Cmd) {
        let flat = mode == Mode::Flat && self.measured;
        match doc.kind() {
            Kind::Text { text, width } => self.text(text, *width),
            Kind::Space => self.space = self.column > 0,
            Kind::Break => {}
            Kind::Line(l) => match (mode, l) {
                (Mode::Flat, Line::Soft) => {}
                (Mode::Flat, Line::Space) => self.space = self.column > 0,
                _ => self.new_line(indent, *l == Line::Blank),
            },
            Kind::Seq(ds) => self.todo.extend(ds.iter().rev().map(|d| Cmd { indent, mode, doc: d.clone() })),
            Kind::Indent(d) => self.todo.push(Cmd { indent: indent + 1, mode, doc: d.clone() }),
            Kind::Group { doc, expand } => {
                let mode = self.choose(doc, *expand, flat);
                self.todo.push(Cmd { indent, mode, doc: doc.clone() });
            }
            Kind::Hang { head, tail, end } => {
                let start = self.todo.len();
                self.todo.push(Cmd { indent, mode, doc: tail.clone() });
                let chosen = self.choose(head, head.breaks(), flat);
                if chosen == Mode::Broken {
                    self.todo.truncate(start);
                    self.todo.push(Cmd { indent, mode, doc: end.clone() });
                    self.todo.push(Cmd { indent: indent + 1, mode, doc: tail.clone() });
                }
                self.todo.push(Cmd { indent, mode: chosen, doc: head.clone() });
            }
            Kind::IfBroken { broken, flat } => {
                let doc = if mode == Mode::Broken { broken } else { flat };
                self.todo.push(Cmd { indent, mode, doc: doc.clone() });
            }
            Kind::Fluid(d) => {
                self.todo.push(Cmd { indent, mode, doc: d.clone() });
                if flat || self.fits(&super::doc::space()) {
                    self.measured = true;
                    self.space = self.column > 0;
                } else {
                    self.todo.pop();
                    self.new_line(indent + 1, false);
                    self.todo.push(Cmd { indent: indent + 1, mode, doc: d.clone() });
                }
            }
            Kind::Best(variants) => {
                let Some((last, others)) = variants.split_last() else { return };
                if flat {
                    self.todo.push(Cmd { indent, mode, doc: others.first().unwrap_or(last).clone() });
                    return;
                }
                self.measured = true;
                let chosen = others.iter().find(|v| self.fits(v));
                self.todo.push(match chosen {
                    Some(v) => Cmd { indent, mode: Mode::Flat, doc: v.clone() },
                    None => Cmd { indent, mode: Mode::Broken, doc: last.clone() },
                });
            }
        }
    }

    /// How a group is printed: broken when it must be, flat when that was measured or fits.
    fn choose(&mut self, doc: &Doc, expand: bool, flat: bool) -> Mode {
        if expand {
            return Mode::Broken;
        }
        if flat {
            return Mode::Flat;
        }
        self.measured = true;
        if self.fits(doc) { Mode::Flat } else { Mode::Broken }
    }

    fn text(&mut self, text: &str, width: usize) {
        if self.column == 0 {
            self.column = self.indent * INDENT;
            self.out.extend(std::iter::repeat_n(' ', self.column));
        }
        if std::mem::take(&mut self.space) {
            self.out.push(' ');
            self.column += 1;
        }
        self.out.push_str(text);
        self.column += width;
    }

    fn new_line(&mut self, indent: usize, blank: bool) {
        if !self.out.is_empty() && !self.out.ends_with('\n') {
            self.out.push('\n');
        }
        if blank && !self.out.ends_with("\n\n") {
            self.out.push('\n');
        }
        self.column = 0;
        self.indent = indent;
        self.space = false;
        self.measured = false;
    }

    /// Whether `doc`, flat, and what follows it up to the next line that may break, fit on the current line.
    fn fits(&self, doc: &Doc) -> bool {
        let mut column = if self.column == 0 { self.indent * INDENT } else { self.column };
        let mut space = self.space;
        let mut inner: Vec<(Mode, &Doc)> = vec![(Mode::Flat, doc)];
        let mut after = self.todo.iter().rev();
        loop {
            let Some((mode, doc)) = inner.pop().or_else(|| after.next().map(|c| (c.mode, &c.doc))) else {
                return true;
            };
            match doc.kind() {
                Kind::Text { width, .. } => {
                    column += width + usize::from(std::mem::take(&mut space));
                    if column > self.width {
                        return false;
                    }
                }
                Kind::Space => space = column > 0,
                Kind::Break => {}
                Kind::Line(l) => match (mode, l) {
                    (Mode::Flat, Line::Soft) => {}
                    (Mode::Flat, Line::Space) => space = true,
                    _ => return true,
                },
                Kind::Seq(ds) => inner.extend(ds.iter().rev().map(|d| (mode, d))),
                Kind::Indent(d) => inner.push((mode, d)),
                Kind::Group { doc, expand } => inner.push((if *expand { Mode::Broken } else { mode }, doc)),
                Kind::IfBroken { broken, flat } => inner.push((mode, if mode == Mode::Broken { broken } else { flat })),
                Kind::Fluid(_) if mode == Mode::Broken => return true,
                Kind::Fluid(d) => {
                    space = true;
                    inner.push((mode, d));
                }
                Kind::Hang { head, tail, .. } => {
                    inner.push((mode, tail));
                    inner.push((if head.breaks() { Mode::Broken } else { mode }, head));
                }
                Kind::Best(variants) => {
                    let variant = if mode == Mode::Flat { variants.first() } else { variants.last() };
                    inner.extend(variant.map(|v| (mode, v)));
                }
            }
        }
    }
}
