//! The checks of before that are gone or another, and what the program does with them.

use super::kept::{Goes, Kept, Old};
use super::more::Asked;
use super::short::{apart, line};
use super::texts::said;
use super::weaker::{Finder, on_a_line};
use crate::diff::{Named, Turn, Which};
use spec_lang_ident::Clause;
use spec_lang_ir::{DeclRef, Expr};
use spec_lang_syntax::Span;

/// Why a check of before is asked.
pub(super) enum Asks {
    /// It is gone.
    Gone(Named),
    /// It is another one now; what it was and is; whether all it asked for is asked for still.
    Another { is: Named, texts: [String; 2], whole: bool },
    /// Rows of its table are gone: each by its place there, with its text.
    Rows(Named, Vec<(usize, String)>),
}

impl Finder<'_> {
    /// The rows of a table.
    pub(super) fn rows(&mut self, is: &Named, refs: [DeclRef; 2]) {
        let is_row = |note: &str| note == "cases";
        let (mut gone, mut new) = self.apart(refs, &is_row);
        // A row that asks the same and expects something else asks as much as it did.
        gone.retain(|(row, was)| {
            let same = new
                .iter()
                .position(|(c, _)| self.has_one_input(refs, [row.span, c.span]) && self.is_closed(Which::New, c.span));
            let same = same.filter(|_| self.is_closed(Which::Old, row.span));
            let now = same.map(|i| new.remove(i).1);
            self.found.answers.extend(now.iter().map(|now| (is.clone(), format!("the row `{was}` is `{now}` now"))));
            now.is_none()
        });
        if !new.is_empty() {
            let count = if new.len() == 1 { "a row is".into() } else { format!("{} rows are", new.len()) };
            self.found.stronger.push((is.clone(), format!("{count} new")));
        }
        if gone.is_empty() {
            return;
        }
        let p = self.pairs.program(Which::Old);
        let table = |which: Which, d: DeclRef| -> Vec<Clause> {
            let all = self.pairs.index(which).clauses(self.pairs.program(which), d);
            all.into_iter().filter(|c| is_row(&c.note)).collect()
        };
        let all = table(Which::Old, refs[0]);
        let place = |c: &Clause| all.iter().position(|x| x.span == c.span).unwrap_or_default();
        let rows = gone.iter().map(|(c, text)| (place(c), text.clone())).collect();
        let texts: Vec<&str> = all.iter().map(|c| p.snippet(c.span)).collect();
        let old = Old {
            to: is.decl.clone(),
            text: format!("@cases({})", texts.join(", ")),
            name: is.decl.clone(),
            goes: if table(Which::New, refs[1]).is_empty() { Goes::In } else { Goes::Over },
        };
        self.asked.push((old, Asks::Rows(is.clone(), rows)));
    }

    /// Whether two rows of a table, each at its place, ask of one input. What one leaves out is asked with its default.
    fn has_one_input(&self, [a, b]: [DeclRef; 2], [was, now]: [Span; 2]) -> bool {
        let args = |which: Which, d: DeclRef, at: Span| {
            let p = self.pairs.program(which);
            let rows = match d {
                DeclRef::Fn(f) => &p.func(f).cases,
                DeclRef::Test(t) => &p.test(t).cases,
                _ => return None,
            };
            rows.iter().find(|row| at.lo <= row.span.lo && row.span.hi <= at.hi).map(|row| &row.args[..])
        };
        let (Some(was), Some(now)) = (args(Which::Old, a, was), args(Which::New, b, now)) else { return false };
        let at = |args: &[Option<Expr>], i: usize| args.get(i)?.as_ref().map(|e| e.span);
        (0..was.len().max(now.len())).all(|i| match (at(was, i), at(now, i)) {
            (Some(was), Some(now)) => self.is_same(was, now),
            (was, now) => was == now,
        })
    }

    /// A law or a test that says something else.
    pub(super) fn another(&mut self, is: Named, refs @ [a, b]: [DeclRef; 2]) {
        if self.is_of_one_template(refs) {
            return;
        }
        let [p, q] = [self.pairs.program(Which::Old), self.pairs.program(Which::New)];
        let mut texts = [said(p, a), said(q, b)];
        if texts[0] == texts[1] {
            // What differs stands in its notes, or behind what is shown.
            texts = [(p, a), (q, b)].map(|(p, d)| on_a_line(p.snippet(p.info(d).span)));
        }
        let asks = self.asks(refs);
        if asks == Asked::Other {
            let [was, now] = apart(texts.each_ref().map(String::as_str));
            let how = format!("asks the same and expects something else\nit was `{was}`\nand is `{now}`");
            self.found.answers.push((is, how));
            return;
        }
        if asks == Asked::Less && self.is_in_others(a) {
            self.found
                .same
                .push((is, "each step and `assert` that it had stands behind the same steps in another test".into()));
            return;
        }
        let elsewhere = self.elsewhere(p.info(a).span, q.info(b).span).filter(|_| texts[0] == texts[1]);
        if let Some([was, now]) = elsewhere {
            // Put into the new program as it stands, it would ask the other one too.
            self.at(is).what.push(format!("it reads as it did, and asks `{now}` now where it asked `{was}`"));
            return;
        }
        let module = is.decl.strip_suffix(q.info(b).name.as_str()).unwrap_or_default();
        let old = Old {
            to: is.decl.clone(),
            text: p.snippet(p.info(a).span).to_string(),
            name: format!("{module}{}", p.info(a).name),
            goes: Goes::Over,
        };
        self.asked.push((old, Asks::Another { is, texts, whole: asks == Asked::More }));
    }

    /// What only the old program has, but for what was held against something under another name.
    pub(super) fn gone(&mut self, was_held: &dyn Fn(&str) -> bool) {
        let p = self.pairs.program(Which::Old);
        let gone: Vec<DeclRef> = p.own().filter(|d| self.pairs.there(Which::Old, *d).is_none()).collect();
        for d in gone {
            let Some(is) = self.named(Which::Old, d).filter(|is| !was_held(&is.decl)) else { continue };
            if let DeclRef::Law(_) | DeclRef::Test(_) = d {
                if self.is_in_others(d) {
                    let how =
                        "it is gone, and each step and `assert` of it stands behind the same steps in another test";
                    self.found.same.push((is, how.into()));
                    continue;
                }
                let info = p.info(d);
                let old = Old {
                    to: p.module(info.module).name.clone(),
                    text: p.snippet(info.span).to_string(),
                    name: is.decl.clone(),
                    goes: Goes::In,
                };
                self.asked.push((old, Asks::Gone(is)));
                continue;
            }
            let held = self.held(d);
            let is_public = matches!(d, DeclRef::Fn(_) | DeclRef::Rule(_)) && p.info(d).is_pub;
            if held.is_empty() && !is_public && !matches!(d, DeclRef::Flow(_)) {
                // Whoever named it is another one now, and is compared; an `app`, a listener and a timer nobody had to name.
                let ran = match d {
                    DeclRef::App(_) => true,
                    DeclRef::Fn(f) => !p.func(f).triggers.is_empty(),
                    DeclRef::Rule(r) => !p.rule(r).triggers.is_empty(),
                    _ => false,
                };
                self.found.uncompared.extend(ran.then(|| (is, "it is gone, and ran without being named".into())));
                continue;
            }
            let with = if held.is_empty() { String::new() } else { format!(", and with it {}", held.join(", ")) };
            let there = self.at(is);
            (there.gone, there.what) = (true, vec![format!("it is gone{with}")]);
        }
    }

    /// What the program does with a check of before.
    pub(super) fn answered(&mut self, asks: Asks, kept: &[Kept]) {
        let first = kept.iter().find(|k| !matches!(k, Kept::Holds)).unwrap_or(&Kept::Holds);
        match asks {
            Asks::Gone(is) => {
                let there = self.at(is);
                there.gone = true;
                there.what.push("it is gone".into());
                there.what.extend(because(first));
            }
            Asks::Another { is, texts: [was, now], whole } => {
                let witnesses = self.compared.get(is.decl.as_str()).map(|c| c.witnesses.as_slice()).unwrap_or_default();
                let turned = |turn: Turn| witnesses.iter().filter(move |w| w.turn() == Some(turn));
                if whole && matches!(first, Kept::Holds) {
                    self.found.stronger.push((is, "it asks for all it did".into()));
                    return;
                }
                let shown: Vec<_> = turned(Turn::LetsIn).cloned().collect();
                // Not to have seen what it lets by is no proof that there is nothing.
                let refuses_more = shown.is_empty().then(|| turned(Turn::ShutsOut).next()).flatten();
                let refuses_more =
                    refuses_more.map(|w| format!("it refuses more: {}; no run shows that it refuses less", line(w)));
                let there = self.at(is);
                there.shown = shown;
                let [was, now] = apart([&was, &now]);
                there.what.push(format!("it was `{was}`"));
                there.what.push(format!("and is `{now}`"));
                there.what.extend(refuses_more);
                there.what.extend(because(first));
            }
            Asks::Rows(is, rows) => {
                let there = self.at(is);
                for (i, row) in rows {
                    there.what.push(format!("the row `{row}` is gone"));
                    // One that does not load has one answer for all its rows.
                    there.what.extend(because(kept.get(i).unwrap_or(first)));
                }
            }
        }
    }
}

/// What the program does with a check that is not there any more, in words.
fn because(kept: &Kept) -> Vec<String> {
    match kept {
        Kept::Holds => vec!["the program still does what it asked for, as far as was looked".into()],
        Kept::Unfit(why) => vec![format!("nobody can ask it of the program as it is: {why}")],
        Kept::Broken(d) => {
            let mut out = vec![format!("the program does not do it any more: {}", d.message)];
            if let (Some(expected), Some(found)) = (&d.expected, &d.found) {
                out.push(format!("it asked for {expected}, and there is {found}"));
            }
            out.extend(d.input.iter().map(|input| format!("on {input}")));
            out.extend(
                d.counterexample
                    .iter()
                    .filter(|c| !c.trace.is_empty())
                    .map(|c| format!("after {}", c.trace.join("; "))),
            );
            out
        }
    }
}
