//! Layout: what may become a line break, and the printer that decides.
//!
//! A [`Doc`] is a text with its possible line breaks. A [`Doc::Group`] stays
//! on one line when all of it fits, and breaks all of its own lines when it
//! does not: a list is on one line or has one item per line, never between.
//! Every decision looks ahead at most one line, so printing takes time in
//! proportion to the text.

use std::borrow::Cow;

/// Columns a line may have. Only what has no break in it is longer: a text, a comment.
pub(super) const WIDTH: usize = 100;
/// Columns per level.
pub(super) const STEP: usize = 2;

#[derive(Debug)]
pub(super) enum Doc<'a> {
    Text(Cow<'a, str>),
    /// A comment. It ends its line; one of its own line also starts one.
    Comment {
        text: &'a str,
        own_line: bool,
    },
    /// A space, but not at the start of a line.
    Space,
    /// A space, or a line break where the group breaks.
    Line,
    /// Nothing, or a line break where the group breaks.
    Soft,
    /// A line break.
    Hard,
    /// A line break and one empty line.
    Blank,
    /// The comma after the last item, where the group breaks.
    LastComma,
    Seq(Vec<Doc<'a>>),
    Indent(Box<Doc<'a>>),
    Group {
        doc: Box<Doc<'a>>,
        breaks: bool,
    },
    /// Short items, as many to a line as fit.
    Fill(Vec<Doc<'a>>),
    Hang(Box<Hang<'a>>),
}

/// What follows an `=`, a `=>` or an operator: on the same line, or on the next, one level in.
#[derive(Debug)]
pub(super) struct Hang<'a> {
    doc: Doc<'a>,
    breaks: bool,
    first: First,
}

/// Where a [`Hang`] that does not fit on its line goes.
#[derive(Clone, Copy, Debug)]
pub(super) enum First {
    /// To the next line when all of it fits there. If not, and it ends in
    /// brackets (`opens`), it stays and the brackets break.
    NextLine { opens: bool },
    /// It stays and its brackets break: a list, which grows a line at a time.
    Brackets,
    /// It stays when its first piece fits, and its other pieces line up one level in.
    Chain,
}

impl<'a> Doc<'a> {
    pub(super) fn text(s: impl Into<Cow<'a, str>>) -> Self {
        Doc::Text(s.into())
    }

    pub(super) fn indent(self) -> Self {
        Doc::Indent(Box::new(self))
    }

    pub(super) fn group(self) -> Self {
        let breaks = self.breaks();
        Doc::Group { doc: Box::new(self), breaks }
    }

    /// A group that breaks however short it is.
    pub(super) fn open_group(self) -> Self {
        Doc::Group { doc: Box::new(self), breaks: true }
    }

    /// Breaks into lines of its own, behind an indent or not.
    pub(super) fn is_group(&self) -> bool {
        match self {
            Doc::Group { .. } => true,
            Doc::Indent(doc) => doc.is_group(),
            _ => false,
        }
    }

    /// What a group holds, to break with the group around it.
    pub(super) fn ungroup(self) -> Self {
        match self {
            Doc::Group { doc, .. } => *doc,
            Doc::Indent(doc) => doc.ungroup().indent(),
            doc => doc,
        }
    }

    fn inside(&self) -> &Self {
        match self {
            Doc::Group { doc, .. } => doc,
            doc => doc,
        }
    }

    pub(super) fn hang(self, first: First) -> Self {
        let breaks = self.breaks();
        Doc::Hang(Box::new(Hang { doc: self, breaks, first }))
    }

    /// Holds a line break that no width takes away.
    pub(super) fn breaks(&self) -> bool {
        match self {
            Doc::Comment { .. } | Doc::Hard | Doc::Blank => true,
            Doc::Text(_) | Doc::Space | Doc::Line | Doc::Soft | Doc::LastComma => false,
            Doc::Seq(docs) | Doc::Fill(docs) => docs.iter().any(Doc::breaks),
            Doc::Indent(doc) => doc.breaks(),
            Doc::Group { breaks, .. } => *breaks,
            Doc::Hang(h) => h.breaks,
        }
    }

    /// Its columns when it is on one line.
    pub(super) fn width(&self) -> usize {
        match self {
            Doc::Text(t) => t.chars().count(),
            Doc::Space | Doc::Line => 1,
            Doc::Comment { .. } | Doc::Soft | Doc::Hard | Doc::Blank | Doc::LastComma => 0,
            Doc::Seq(docs) => docs.iter().map(Doc::width).sum(),
            Doc::Fill(docs) => docs.iter().map(|d| d.width() + 1).sum::<usize>().saturating_sub(1),
            Doc::Indent(doc) | Doc::Group { doc, .. } => doc.width(),
            Doc::Hang(h) => 1 + h.doc.width(),
        }
    }
}

impl<'a> From<Vec<Doc<'a>>> for Doc<'a> {
    fn from(docs: Vec<Doc<'a>>) -> Self {
        Doc::Seq(docs)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Flat,
    Broken,
    /// Only measured, never printed: broken, and the groups in it are not.
    Outline,
}

/// Print `doc`, which ends with a line break.
pub(super) fn print(doc: &Doc) -> String {
    let mut p =
        Printer { out: String::new(), column: 0, line: 0, margin: 0, fresh: true, space: false, notes: Vec::new() };
    p.print(doc);
    p.align()
}

/// A comment after code on its line: where it starts in the output.
struct Trailing {
    line: usize,
    margin: usize,
    column: usize,
    at: usize,
}

struct Printer {
    out: String,
    column: usize,
    line: usize,
    /// White space the line starts with, written before its first text.
    margin: usize,
    /// Nothing is on the line yet.
    fresh: bool,
    /// A space comes before the next text on the line. `column` counts it.
    space: bool,
    notes: Vec<Trailing>,
}

type Todo<'d, 'a> = Vec<(usize, Mode, &'d Doc<'a>)>;

impl Printer {
    fn print(&mut self, doc: &Doc) {
        let mut todo: Todo = vec![(0, Mode::Broken, doc)];
        while let Some((margin, mode, doc)) = todo.pop() {
            match doc {
                Doc::Text(t) => self.text(t),
                Doc::Comment { text, own_line } => self.comment(text, *own_line, margin),
                Doc::Space => self.space(),
                Doc::Line if mode == Mode::Flat => self.space(),
                Doc::Soft | Doc::LastComma if mode == Mode::Flat => {}
                Doc::Line | Doc::Soft | Doc::Hard => self.line_break(margin),
                Doc::Blank => {
                    self.line_break(margin);
                    self.out.push('\n');
                    self.line += 1;
                }
                Doc::LastComma => self.text(","),
                Doc::Seq(docs) => todo.extend(docs.iter().rev().map(|d| (margin, mode, d))),
                Doc::Indent(doc) => todo.push((margin + STEP, mode, doc)),
                Doc::Group { doc, breaks } => {
                    let flat = mode == Mode::Flat || !breaks && self.fits(self.column, &[(Mode::Flat, doc)], &todo);
                    todo.push((margin, if flat { Mode::Flat } else { Mode::Broken }, doc));
                }
                Doc::Fill(items) => self.fill(items, margin, mode, &mut todo),
                Doc::Hang(hang) => {
                    let (margin, mode) = self.hang(hang, margin, mode, &todo);
                    todo.push((margin, mode, &hang.doc));
                }
            }
        }
    }

    /// Go to where `hang` starts; its margin, and whether it is on one line.
    fn hang(&mut self, hang: &Hang, margin: usize, mode: Mode, todo: &Todo) -> (usize, Mode) {
        let inner = margin + STEP;
        let flat = [(Mode::Flat, &hang.doc)];
        if self.fresh {
            // A comment ended the line this would have stayed on.
            self.line_break(inner);
            let fits = !hang.breaks && self.fits(inner, &flat, todo);
            return (inner, if fits { Mode::Flat } else { Mode::Broken });
        }
        let here = self.column + 1;
        if mode == Mode::Flat || !hang.breaks && self.fits(here, &flat, todo) {
            self.space();
            return (margin, Mode::Flat);
        }
        let (stays_at, start) = match hang.first {
            First::NextLine { .. } if !hang.breaks && self.fits(inner, &flat, todo) => {
                self.line_break(inner);
                return (inner, Mode::Flat);
            }
            First::NextLine { .. } | First::Brackets => (margin, (Mode::Broken, &hang.doc)),
            First::Chain => (inner, (Mode::Outline, hang.doc.inside())),
        };
        let never = matches!(hang.first, First::NextLine { opens: false });
        if !never && self.fits(here, &[start], todo) {
            self.space();
            return (stays_at, Mode::Broken);
        }
        self.line_break(inner);
        (inner, Mode::Broken)
    }

    fn fill<'d, 'a>(&mut self, items: &'d [Doc<'a>], margin: usize, mode: Mode, todo: &mut Todo<'d, 'a>) {
        let Some((first, rest)) = items.split_first() else { return };
        // Whether each item goes on the line depends only on widths: decide them all now.
        let mut column = if self.fresh { margin } else { self.column } + first.width();
        let mut steps = vec![(margin, Mode::Flat, first)];
        for item in rest {
            // One column for the comma that may follow the last one.
            let fits = column + 1 + item.width() < WIDTH;
            let sep = if mode == Mode::Flat || fits { &Doc::Line } else { &Doc::Hard };
            column = if matches!(sep, Doc::Line) { column + 1 } else { margin } + item.width();
            steps.push((margin, Mode::Flat, sep));
            steps.push((margin, Mode::Flat, item));
        }
        todo.extend(steps.into_iter().rev());
    }

    /// Whether `docs` at `column`, and what follows them up to the next possible line break, end within the width.
    fn fits(&self, column: usize, docs: &[(Mode, &Doc)], todo: &Todo) -> bool {
        let mut left = WIDTH.checked_sub(column);
        let mut next: Vec<(Mode, &Doc)> = docs.iter().rev().copied().collect();
        let mut after = todo.iter().rev().map(|&(_, mode, doc)| (mode, doc));
        while let Some(room) = left {
            let Some((mode, doc)) = next.pop().or_else(|| after.next()) else { return true };
            match doc {
                Doc::Comment { .. } | Doc::Hard | Doc::Blank => return true,
                Doc::Line | Doc::Soft | Doc::Hang(_) if mode != Mode::Flat => return true,
                Doc::Text(t) => left = room.checked_sub(t.chars().count()),
                Doc::Space | Doc::Line => left = room.checked_sub(1),
                Doc::Soft => {}
                Doc::LastComma => left = room.checked_sub(usize::from(mode != Mode::Flat)),
                Doc::Seq(docs) => next.extend(docs.iter().rev().map(|d| (mode, d))),
                Doc::Group { doc, .. } if mode == Mode::Outline => next.push((Mode::Flat, doc)),
                Doc::Indent(doc) | Doc::Group { doc, .. } => next.push((mode, doc)),
                Doc::Fill(items) => match items.first() {
                    Some(first) if mode != Mode::Flat => return first.width() <= room,
                    _ => left = room.checked_sub(doc.width()),
                },
                Doc::Hang(hang) => {
                    left = room.checked_sub(1);
                    next.push((mode, &hang.doc));
                }
            }
        }
        false
    }

    fn text(&mut self, t: &str) {
        if self.fresh {
            self.out.extend(std::iter::repeat_n(' ', self.margin));
            self.column = self.margin;
            self.fresh = false;
        }
        if std::mem::take(&mut self.space) {
            self.out.push(' ');
        }
        self.out.push_str(t);
        self.column += t.chars().count();
    }

    fn space(&mut self) {
        if !self.fresh && !self.space {
            self.space = true;
            self.column += 1;
        }
    }

    fn line_break(&mut self, margin: usize) {
        if !self.fresh {
            self.out.push('\n');
            self.line += 1;
            self.fresh = true;
        }
        self.space = false;
        self.margin = margin;
        self.column = margin;
    }

    fn comment(&mut self, text: &str, own_line: bool, margin: usize) {
        if own_line || self.fresh {
            self.line_break(margin);
        } else {
            self.space();
            self.notes.push(Trailing { line: self.line, margin: self.margin, column: self.column, at: self.out.len() });
        }
        self.text(text);
        self.line_break(margin);
    }

    /// Comments after code on neighbouring lines of one block start at one column.
    fn align(self) -> String {
        let mut out = String::with_capacity(self.out.len());
        let mut at = 0;
        let mut notes = self.notes.as_slice();
        while let Some(first) = notes.first() {
            let neighbours =
                notes.iter().zip(first.line..).take_while(|(n, line)| n.line == *line && n.margin == first.margin);
            let (run, rest) = notes.split_at(neighbours.count());
            let column = run.iter().map(|n| n.column).max().unwrap_or(0);
            for n in run {
                out.push_str(self.out.get(at..n.at).unwrap_or(""));
                out.extend(std::iter::repeat_n(' ', column - n.column));
                at = n.at;
            }
            notes = rest;
        }
        out.push_str(self.out.get(at..).unwrap_or(""));
        out
    }
}
