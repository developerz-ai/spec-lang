//! One change of one text: what stands at a spot is replaced, taken away, or gets something beside it. The text it
//! gives has the words it should have; `fmt` lays it out.

use super::part::{Kind, Parts};
use super::tree::File;
use spec_lang_syntax::ast::Tail;
use spec_lang_syntax::lexer::lex;
use spec_lang_syntax::token::TokenKind;
use spec_lang_syntax::{FileId, Span, ast};
use std::cmp::Reverse;
use std::ops::Range;

/// What a step is about. Parts and declarations are counted, so a step finds its spot again after every step on what
/// stands further down.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Spot {
    /// The `use` items of a file.
    Uses,
    Use(usize),
    /// A row of the declarations of a file, or of those written inside one: its end.
    Decls(Vec<usize>),
    Decl(Vec<usize>),
    /// A part of a declaration, by its place in [`Parts::parts`].
    Part(Vec<usize>, usize),
    /// A row of [`Parts::rows`], by its name: its end.
    Row(Vec<usize>, String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Act {
    Replace(String),
    Remove,
    Before(String),
    After(String),
    /// Into a row, after its last.
    Join(String),
}

#[derive(Clone, Debug)]
pub(crate) struct Step {
    /// Which edit of the request asks for it.
    pub(crate) edit: usize,
    pub(crate) file: usize,
    pub(crate) spot: Spot,
    pub(crate) act: Act,
}

/// Lines, one of its own each, or values with commas between them.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Layout {
    Lines,
    Commas,
}

impl Spot {
    /// What stands there now; for a row, the empty place behind its last.
    fn range(&self, f: &File) -> Option<Range<u32>> {
        let whole = |s: Span| s.lo..s.hi;
        Some(match self {
            Spot::Uses => {
                let end = f.ast.uses.last().map_or(0, |u| u.span.hi);
                end..end
            }
            Spot::Use(i) => whole(f.ast.uses.get(*i)?.span),
            Spot::Decls(outer) => {
                let last = siblings(f, outer)?.last().map(|d| d.span.hi);
                let end = match (last, f.decl(outer)) {
                    (Some(end), _) => end,
                    (None, Some(d)) => d.span.hi - 1,
                    (None, None) => u32::try_from(f.text.len()).ok()?,
                };
                end..end
            }
            Spot::Decl(at) => whole(f.decl(at)?.span),
            Spot::Part(at, i) => whole(Parts::of(f, f.decl(at)?).parts.get(*i)?.span),
            Spot::Row(at, name) => {
                let parts = Parts::of(f, f.decl(at)?);
                let row = parts.rows.iter().find(|r| r.name == *name)?;
                let end = row.last.map_or(row.end, |s| s.hi);
                end..end
            }
        })
    }
}

fn siblings<'f>(f: &'f File, outer: &[usize]) -> Option<&'f [ast::Decl]> {
    match f.decl(outer) {
        None => outer.is_empty().then_some(f.ast.decls.as_slice()),
        Some(d) => match &d.tail {
            Tail::Children(children) => Some(children),
            Tail::Semi | Tail::Body(_) => None,
        },
    }
}

impl Step {
    /// When it is this step's turn among those on one text: the furthest down goes first, so that none moves the spot
    /// of another. What is put before a thing goes last there, because it takes the thing's place in the count.
    pub(crate) fn turn(&self, f: &File) -> impl Ord + use<> {
        let at = self.spot.range(f).unwrap_or(0..0);
        let (point, nth) = match self.act {
            Act::After(_) | Act::Join(_) => (at.end, 0),
            Act::Replace(_) | Act::Remove => (at.start, 1),
            Act::Before(_) => (at.start, 2),
        };
        (Reverse(point), nth, Reverse(self.edit))
    }

    /// Whether one step takes away what another works on or stands by.
    pub(crate) fn clashes(&self, other: &Step, f: &File) -> bool {
        let taken = |s: &Step| matches!(s.act, Act::Replace(_) | Act::Remove);
        let (Some(a), Some(b)) = (self.spot.range(f), other.spot.range(f)) else { return true };
        let gone = |x: &Step, y: &Step| x.act == Act::Remove && x.spot == y.spot && matches!(y.act, Act::Before(_));
        // The end of a row whose last thing is taken is behind the thing, not in it.
        let within =
            |taken: &Range<u32>, r: &Range<u32>| taken.start <= r.start && r.end <= taken.end && r.start < taken.end;
        match (taken(self), taken(other)) {
            (true, true) => a.start < b.end && b.start < a.end,
            (true, false) => gone(self, other) || self.spot != other.spot && within(&a, &b),
            (false, true) => other.clashes(self, f),
            (false, false) => false,
        }
    }

    /// The text with the step made; `None` when its spot is not there.
    pub(crate) fn made(&self, f: &File) -> Option<String> {
        match &self.spot {
            Spot::Uses => {
                let Act::Join(new) = &self.act else { return None };
                Some(match (f.ast.uses.last(), f.ast.decls.first()) {
                    (Some(last), _) => after_line(f, last.span, new),
                    (None, Some(first)) => before_line(f, first.span, new),
                    (None, None) => insert_line(&f.text, f.text.len(), new),
                })
            }
            Spot::Use(i) => {
                let span = f.ast.uses.get(*i)?.span;
                (self.act == Act::Remove).then(|| cut(&f.text, span.lo as usize..tail(f, span.hi)))
            }
            Spot::Decls(outer) => {
                let Act::Join(new) = &self.act else { return None };
                let end = self.spot.range(f)?.end as usize;
                Some(match siblings(f, outer)?.last() {
                    Some(last) => after_line(f, last.span, new),
                    None => insert_line(&f.text, end, new),
                })
            }
            Spot::Decl(at) => self.on(f, f.decl(at)?.span, Layout::Lines),
            Spot::Part(at, i) => {
                let d = f.decl(at)?;
                let parts = Parts::of(f, d);
                let part = parts.parts.get(*i)?;
                match part.kind {
                    Kind::Body | Kind::Note | Kind::Stmt | Kind::Arm => self.on(f, part.span, Layout::Lines),
                    Kind::Param => self.on(f, part.span, Layout::Commas),
                    Kind::Arg => {
                        let note = d.notes.iter().find(|n| n.span.lo <= part.span.lo && part.span.hi <= n.span.hi)?;
                        // A note without its last value says nothing.
                        let only = note.args.iter().flatten().count() == 1;
                        let span = if only && self.act == Act::Remove { note.span } else { part.span };
                        self.on(f, span, if span == note.span { Layout::Lines } else { Layout::Commas })
                    }
                }
            }
            Spot::Row(at, name) => {
                let Act::Join(new) = &self.act else { return None };
                let parts = Parts::of(f, f.decl(at)?);
                let row = parts.rows.iter().find(|r| r.name == *name)?;
                let layout = if matches!(row.kind, Kind::Arg | Kind::Param) { Layout::Commas } else { Layout::Lines };
                Some(match (row.last, layout) {
                    (Some(last), Layout::Lines) => after_line(f, last, new),
                    (Some(last), Layout::Commas) => after_comma(f, last, new),
                    (None, _) => insert_line(&f.text, row.end as usize, new),
                })
            }
        }
    }

    fn on(&self, f: &File, span: Span, layout: Layout) -> Option<String> {
        let (lo, hi) = (span.lo as usize, span.hi as usize);
        Some(match (&self.act, layout) {
            (Act::Replace(new), _) => {
                // A text that brings a comment of its own above it brings the one for the thing.
                let from = if new.starts_with("//") { lead(f, span) } else { lo };
                put(&f.text, from..hi, new)
            }
            (Act::Remove, Layout::Lines) => cut(&f.text, lead(f, span)..tail(f, span.hi)),
            (Act::Remove, Layout::Commas) => match f.comma(span.hi) {
                Some(comma) => cut(&f.text, lead(f, span)..tail(f, comma.hi)),
                None => cut(&f.text, comma_before(f, lo).unwrap_or_else(|| lead(f, span))..hi),
            },
            (Act::Before(new), Layout::Lines) => before_line(f, span, new),
            (Act::Before(new), Layout::Commas) => put(&f.text, lead(f, span)..lead(f, span), &format!("{new}\n,\n")),
            (Act::After(new), Layout::Lines) => after_line(f, span, new),
            (Act::After(new), Layout::Commas) => after_comma(f, span, new),
            (Act::Join(_), _) => return None,
        })
    }
}

/// Where a thing starts with the comments right above it: they are about it.
pub(crate) fn lead(f: &File, span: Span) -> usize {
    let mut at = span.lo;
    for c in f.ast.comments.iter().rev().filter(|c| c.span.hi <= span.lo) {
        let between = f.text.get(c.span.hi as usize..at as usize).unwrap_or("");
        if !c.own_line || !between.trim().is_empty() || between.matches('\n').count() != 1 {
            break;
        }
        at = c.span.lo;
    }
    at as usize
}

/// Where a thing that ends at byte `hi` ends with the comment behind it on its line.
pub(crate) fn tail(f: &File, hi: u32) -> usize {
    let next = f.ast.comments.iter().find(|c| c.span.lo >= hi);
    let behind = next.filter(|c| {
        let between = f.text.get(hi as usize..c.span.lo as usize).unwrap_or("\n");
        !c.own_line && !between.contains('\n') && between.trim().is_empty()
    });
    behind.map_or(hi, |c| c.span.hi) as usize
}

/// Whether a comment is the last thing of a text, so that what follows needs a line of its own.
pub(crate) fn ends_in_comment(text: &str) -> bool {
    let last = lex(FileId(0), text).into_iter().rfind(|t| t.kind != TokenKind::Eof);
    let end = last.map_or(0, |t| t.span.hi as usize);
    text.get(end..).is_some_and(|rest| !rest.trim().is_empty())
}

/// Where the last comma before byte `lo` starts, when only comments stand between.
fn comma_before(f: &File, lo: usize) -> Option<usize> {
    let mut end = lo;
    loop {
        let before = f.text.get(..end)?.trim_end();
        match f.ast.comments.iter().find(|c| c.span.hi as usize == before.len()) {
            Some(c) => end = c.span.lo as usize,
            None => return before.ends_with(',').then(|| before.len() - 1),
        }
    }
}

fn after_line(f: &File, span: Span, new: &str) -> String {
    insert_line(&f.text, tail(f, span.hi), new)
}

fn before_line(f: &File, span: Span, new: &str) -> String {
    insert_line(&f.text, lead(f, span), new)
}

fn after_comma(f: &File, span: Span, new: &str) -> String {
    match f.comma(span.hi) {
        Some(comma) => {
            let at = tail(f, comma.hi);
            put(&f.text, at..at, &format!("\n{new}\n,"))
        }
        None => put(&f.text, span.hi as usize..span.hi as usize, &format!(",\n{new}\n")),
    }
}

/// `new` on lines of its own at byte `at`, without an empty line that nobody asked for.
fn insert_line(text: &str, at: usize, new: &str) -> String {
    let (before, after) = (text.get(..at).unwrap_or(text), text.get(at..).unwrap_or(""));
    let starts = before.rsplit('\n').next().is_none_or(|line| line.trim().is_empty());
    let ends = after.split('\n').next().is_some_and(|line| line.trim().is_empty()) && after.contains('\n');
    format!("{before}{}{new}{}{after}", if starts { "" } else { "\n" }, if ends { "" } else { "\n" })
}

/// `new` for a range. A comment at its end must not swallow what follows.
fn put(text: &str, at: Range<usize>, new: &str) -> String {
    let (before, after) = (text.get(..at.start).unwrap_or(""), text.get(at.end..).unwrap_or(""));
    let comment = ends_in_comment(new) && !after.starts_with('\n');
    format!("{before}{new}{}{after}", if comment { "\n" } else { "" })
}

/// The text without a range; the line it leaves empty goes too.
fn cut(text: &str, at: Range<usize>) -> String {
    let (before, after) = (text.get(..at.start).unwrap_or(""), text.get(at.end..).unwrap_or(""));
    let line = before.rfind('\n').map_or(0, |i| i + 1);
    match after.split_once('\n') {
        Some((rest, next)) if before[line..].trim().is_empty() && rest.trim().is_empty() => {
            format!("{}{next}", &before[..line])
        }
        _ => format!("{before}{after}"),
    }
}
