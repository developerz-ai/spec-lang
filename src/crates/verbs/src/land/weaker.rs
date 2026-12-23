//! What a program guarantees less than it did, or what nobody can say it guarantees still.
//!
//! | Of | Weaker is |
//! |---|---|
//! | a rule, a `fn`, a type, a state | an input that was refused and passes now, or the other way round; a parameter of another type; a clause of one of [`NOTES`] that is not what it was, or gone; a body that is `foreign` now |
//! | a law | it is gone, or says something else and nothing shows that it says more |
//! | a test, a row of `@cases` | it is gone, or does not ask for all it asked for |
//! | a flow | an `@edge` that is new, another or gone |
//! | a pretend | it answers otherwise: what tests say stands on it |
//! | any of them that is new or another | it asks for nothing (`E-VACUOUS`), or has a branch for an example (`E-SPECIAL`) |
//!
//! What cannot be decided counts as weaker: it costs a word, and not a guarantee.

use super::kept::{Goes, Kept, Old, ask};
use super::word::{ALL, Word};
use crate::diff::{Compared, Difference, Named, Pairs, Turn, Which, Witness, retyped};
use crate::{Loaded, Project};
use spec_lang_diag::Diag;
use spec_lang_ident::{Clause, DeclEntry};
use spec_lang_ir::{DeclRef, Program};
use spec_lang_testing::{Config, checks_of};
use spec_lang_types::Checked;
use std::collections::BTreeMap;

/// The notes that guarantee something, but `@cases`, and whether one that is new takes something from somebody.
const NOTES: [(&str, bool); 12] = [
    ("access", true),
    ("guard", true),
    ("pre", true),
    ("edge", true),
    ("assume", true),
    ("post", false),
    ("within", false),
    ("alloc", false),
    ("idempotent", false),
    ("pii", false),
    ("secret", false),
    ("tenant", false),
];

/// The most letters of a declaration that are shown.
const SHOWN: usize = 160;

/// A declaration that guarantees less, or may.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Weaker {
    /// As it is called now; one that is gone, as it was.
    pub is: Named,
    pub gone: bool,
    /// What is not as it was, a line each.
    pub what: Vec<String>,
    /// The smallest inputs that pass now and did not, then those that did and do not.
    pub shown: Vec<Witness>,
    /// How hard anybody looked, where nothing is shown.
    pub looked: Option<String>,
    pub word: Option<Word>,
}

impl Weaker {
    fn new(is: Named) -> Weaker {
        Weaker { is, gone: false, what: Vec::new(), shown: Vec::new(), looked: None, word: None }
    }

    /// All of a program: these errors are why nothing can be held against it.
    pub(super) fn of_all(errors: &[Diag]) -> Weaker {
        let is = Named { decl: ALL.into(), kind: "program".into(), at: String::new() };
        let why = errors.first().map(|d| format!(": {}", d.message)).unwrap_or_default();
        Weaker { what: vec![format!("nothing can be held against the program there{why}")], ..Weaker::new(is) }
    }

    /// Whether a word about `name` is about this one: a word about a module is about all that is gone from it.
    pub(super) fn is_named(&self, name: &str) -> bool {
        let inside = self.is.decl.strip_prefix(name).is_some_and(|rest| rest.starts_with('.'));
        self.is.decl == name || self.gone && inside
    }
}

pub(super) struct Found {
    pub(super) weaker: Vec<Weaker>,
    pub(super) stronger: Vec<(Named, String)>,
}

/// What `new` guarantees less than `old`. `warnings` are those of its checks, and `difference` what `diff` finds.
pub(super) fn find(
    old: &Loaded<Checked>,
    new: &Loaded<Checked>,
    project: &Project,
    difference: &Difference,
    warnings: &[Diag],
    config: Config,
) -> Found {
    let pairs = Pairs::of([&old.program.prog, &new.program.prog], old.index(), new.index());
    let compared = difference.changed.iter().chain(&difference.through).map(|c| (c.is.decl.as_str(), c)).collect();
    let mut finder =
        Finder { pairs, compared, asked: Vec::new(), found: Found { weaker: Vec::new(), stronger: Vec::new() } };
    finder.changed();
    finder.gone();
    finder.added(warnings);
    let asked = std::mem::take(&mut finder.asked);
    let (olds, asks): (Vec<Old>, Vec<Asks>) = asked.into_iter().unzip();
    for (asks, kept) in asks.into_iter().zip(ask(project, &olds, config)) {
        finder.answered(asks, &kept);
    }
    finder.found
}

struct Finder<'a> {
    pairs: Pairs<'a>,
    /// What `diff` says of a declaration, by its name now.
    compared: BTreeMap<&'a str, &'a Compared>,
    /// The checks of before that are to be asked of the program.
    asked: Vec<(Old, Asks)>,
    found: Found,
}

/// Why a check of before is asked.
enum Asks {
    /// It is gone.
    Gone(Named),
    /// It is another one now; what it was and is; whether all it asked for is asked for still.
    Another { is: Named, texts: [String; 2], whole: bool },
    /// Rows of its table are gone: each by its place there, with its text.
    Rows(Named, Vec<(usize, String)>),
}

/// A clause, and its text on one line.
type Told = (Clause, String);

impl<'a> Finder<'a> {
    fn entry(&self, which: Which, d: DeclRef) -> Option<&DeclEntry> {
        self.pairs.index(which).get(d)
    }

    fn named(&self, which: Which, d: DeclRef) -> Option<Named> {
        Some(crate::diff::named(&self.pairs, which, self.entry(which, d)?))
    }

    fn at(&mut self, is: Named) -> &mut Weaker {
        let all = &mut self.found.weaker;
        let i = all.iter().position(|w| w.is.decl == is.decl && w.is.at == is.at).unwrap_or_else(|| {
            all.push(Weaker::new(is));
            all.len() - 1
        });
        &mut all[i]
    }

    /// What both programs have.
    fn changed(&mut self) {
        let both: Vec<[DeclRef; 2]> = self.pairs.all().collect();
        for [a, b] in both {
            let (Some(was), Some(now)) = (self.entry(Which::Old, a), self.entry(Which::New, b)) else { continue };
            let (differs, runs_differ) = (was.body != now.body, was.runs != now.runs);
            let Some(is) = self.named(Which::New, b) else { continue };
            match b {
                DeclRef::Law(_) | DeclRef::Test(_) if runs_differ => self.another(is, [a, b]),
                DeclRef::Law(_) => {}
                _ => {
                    self.turned(&is, b);
                    if differs {
                        self.clauses(&is, [a, b]);
                        self.rows(&is, [a, b]);
                    }
                }
            }
        }
    }

    /// What is refused otherwise.
    fn turned(&mut self, is: &Named, d: DeclRef) {
        let Some(compared) = self.compared.get(is.decl.as_str()).copied() else { return };
        let is_one = |turn: Turn| compared.witnesses.iter().filter(move |w| w.turn() == Some(turn)).cloned();
        let shown: Vec<Witness> = is_one(Turn::LetsIn).chain(is_one(Turn::ShutsOut)).collect();
        // Fields and variants that are new or gone are `shape`: what else a type says is what it takes.
        let undecided = matches!(d, DeclRef::Type(_))
            && compared.through.is_empty()
            && compared.shape.is_empty()
            && compared.witnesses.is_empty();
        if shown.is_empty() && !undecided {
            return;
        }
        let there = self.at(is.clone());
        if !compared.through.is_empty() {
            there.what.push(format!("it leans on {}", compared.through.join(", ")));
        } else if undecided {
            there.what.push("it says something else".into());
            there.looked = Some(compared.tried());
        }
        there.shown = shown;
    }

    fn clauses(&mut self, is: &Named, [a, b]: [DeclRef; 2]) {
        let (gone, new) = self.apart([a, b], &|note| NOTES.iter().any(|(n, _)| *n == note));
        let mut what = retyped(&self.pairs, [a, b]);
        for (note, takes) in NOTES {
            let of = |all: &[Told]| -> Vec<String> {
                all.iter().filter(|(c, _)| c.note == note).map(|(_, text)| text.clone()).collect()
            };
            let (gone, new) = (of(&gone), of(&new));
            let both = gone.len().min(new.len());
            what.extend(
                gone.iter().zip(&new).map(|(was, now)| format!("{} is {} now", quoted(note, was), quoted(note, now))),
            );
            what.extend(
                gone[both..].iter().filter(|_| note != "assume").map(|was| format!("{} is gone", quoted(note, was))),
            );
            for now in &new[both..] {
                let line = format!("{} is new", quoted(note, now));
                if takes { what.push(line) } else { self.found.stronger.push((is.clone(), line)) }
            }
        }
        let foreign = |which: Which, d: DeclRef| {
            let p = self.pairs.program(which);
            match d {
                DeclRef::Fn(f) => p.func(f).body.foreign().map(ToString::to_string),
                DeclRef::Rule(r) => p.rule(r).body.foreign().map(ToString::to_string),
                _ => None,
            }
        };
        if let (None, Some(body)) = (foreign(Which::Old, a), foreign(Which::New, b)) {
            what.push(format!("its body is `{body}` now: no check here runs it"));
        }
        if matches!(b, DeclRef::Pretend(_) | DeclRef::Handler(_)) {
            what.push("it answers in tests, and says something else now".into());
        }
        if what.is_empty() {
            return;
        }
        let looked = self.compared.get(is.decl.as_str()).map(|c| c.tried());
        let there = self.at(is.clone());
        there.what.extend(what);
        there.looked = looked.filter(|_| there.shown.is_empty());
    }

    /// The clauses that only one of two declarations has, of the notes that `wanted` picks: those of before, and those
    /// of now.
    fn apart(&self, [a, b]: [DeclRef; 2], wanted: &dyn Fn(&str) -> bool) -> (Vec<Told>, Vec<Told>) {
        let of = |which: Which, d: DeclRef| {
            let p = self.pairs.program(which);
            let mut all = self.pairs.index(which).clauses(p, d);
            all.retain(|c| wanted(&c.note));
            all
        };
        let (old, new) = (of(Which::Old, a), of(Which::New, b));
        let alone = |all: &[Clause], others: &[Clause], which: Which| {
            let p = self.pairs.program(which);
            let alone = all.iter().filter(|c| !others.iter().any(|x| c.is_said_by(x)));
            alone.map(|c| (c.clone(), on_a_line(p.snippet(c.span)))).collect::<Vec<_>>()
        };
        (alone(&old, &new, Which::Old), alone(&new, &old, Which::New))
    }

    /// The rows of a table.
    fn rows(&mut self, is: &Named, [a, b]: [DeclRef; 2]) {
        let is_row = |note: &str| note == "cases";
        let (gone, new) = self.apart([a, b], &is_row);
        if !new.is_empty() {
            let count = if new.len() == 1 { "a row is".into() } else { format!("{} rows are", new.len()) };
            self.found.stronger.push((is.clone(), format!("{count} new")));
        }
        if gone.is_empty() {
            return;
        }
        let p = self.pairs.program(Which::Old);
        let all: Vec<Clause> =
            self.pairs.index(Which::Old).clauses(p, a).into_iter().filter(|c| is_row(&c.note)).collect();
        let place = |c: &Clause| all.iter().position(|x| x.span == c.span).unwrap_or_default();
        let rows = gone.iter().map(|(c, text)| (place(c), text.clone())).collect();
        let table: Vec<&str> = all.iter().map(|c| p.snippet(c.span)).collect();
        let has_one = {
            let p = self.pairs.program(Which::New);
            self.pairs.index(Which::New).clauses(p, b).iter().any(|c| is_row(&c.note))
        };
        let old = Old {
            to: is.decl.clone(),
            text: format!("@cases({})", table.join(", ")),
            name: is.decl.clone(),
            goes: if has_one { Goes::Over } else { Goes::In },
        };
        self.asked.push((old, Asks::Rows(is.clone(), rows)));
    }

    /// A law or a test that says something else.
    fn another(&mut self, is: Named, [a, b]: [DeclRef; 2]) {
        let [p, q] = [self.pairs.program(Which::Old), self.pairs.program(Which::New)];
        let texts = [said(p, a), said(q, b)];
        let whole = matches!((a, b), (DeclRef::Test(_), DeclRef::Test(_))) && is_in(p, a, q, b);
        let module = is.decl.strip_suffix(q.info(b).name.as_str()).unwrap_or_default();
        let old = Old {
            to: is.decl.clone(),
            text: p.snippet(p.info(a).span).to_string(),
            name: format!("{module}{}", p.info(a).name),
            goes: Goes::Over,
        };
        self.asked.push((old, Asks::Another { is, texts, whole }));
    }

    /// What only the old program has.
    fn gone(&mut self) {
        let p = self.pairs.program(Which::Old);
        let all = self.pairs.index(Which::Old).decls.iter().map(|e| e.r);
        let gone: Vec<DeclRef> = all.filter(|d| self.pairs.there(Which::Old, *d).is_none()).collect();
        for d in gone {
            let Some(is) = self.named(Which::Old, d) else { continue };
            match d {
                DeclRef::Law(_) | DeclRef::Test(_) => {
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
                DeclRef::Flow(_) => {}
                DeclRef::Fn(_) | DeclRef::Rule(_) if p.info(d).is_pub || !checks_of(p, d).is_empty() => {}
                _ => continue,
            }
            let cases = checks_of(p, d).len();
            let with = if cases == 0 { String::new() } else { format!(", and {cases} rows of `@cases` with it") };
            let there = self.at(is);
            (there.gone, there.what) = (true, vec![format!("it is gone{with}")]);
        }
    }

    /// What only the new program has, and what `warnings` say of what is new or another.
    fn added(&mut self, warnings: &[Diag]) {
        let entries: Vec<DeclRef> = self.pairs.index(Which::New).decls.iter().map(|e| e.r).collect();
        for d in entries {
            let there = self.pairs.there(Which::New, d);
            let Some(is) = self.named(Which::New, d) else { continue };
            if there.is_none() && matches!(d, DeclRef::Law(_) | DeclRef::Test(_)) {
                self.found.stronger.push((is.clone(), "it is new".into()));
            }
            let body = |which, d| self.entry(which, d).map(|e| e.body);
            if there.is_some_and(|was| body(Which::Old, was) == body(Which::New, d)) {
                continue;
            }
            let of_it = |w: &&Diag| ["E-VACUOUS", "E-SPECIAL"].contains(&w.code) && w.decl.as_ref() == Some(&is.decl);
            for w in warnings.iter().filter(of_it) {
                self.at(is.clone()).what.push(format!("{}: {}", w.code, w.message));
            }
        }
    }

    /// What the program does with a check of before.
    fn answered(&mut self, asks: Asks, kept: &[Kept]) {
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
                let says_more =
                    whole || turned(Turn::LetsIn).next().is_none() && turned(Turn::ShutsOut).next().is_some();
                if says_more && matches!(first, Kept::Holds) {
                    self.found.stronger.push((is, "it asks for all it did, and for more".into()));
                    return;
                }
                let shown = turned(Turn::LetsIn).cloned().collect();
                let there = self.at(is);
                there.shown = shown;
                there.what.push(format!("it was `{was}`"));
                there.what.push(format!("and is `{now}`"));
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

/// Whether every step of one test is a step of another that begins alike, in the same order.
fn is_in(p: &Program, a: DeclRef, q: &Program, b: DeclRef) -> bool {
    let of = |p: &Program, d: DeclRef| {
        let text = p.snippet(p.info(d).span);
        let (head, body) = text.split_once("= {")?;
        let steps = body.trim_end().strip_suffix('}')?.lines().map(on_a_line).filter(|l| !l.is_empty());
        Some((on_a_line(head), steps.collect::<Vec<_>>()))
    };
    let (Some((head, steps)), Some((now, more))) = (of(p, a), of(q, b)) else { return false };
    let mut more = more.iter();
    head == now && steps.iter().all(|step| more.any(|x| x == step))
}

/// A declaration from its name on, on one line.
fn said(p: &Program, d: DeclRef) -> String {
    let info = p.info(d);
    let text = on_a_line(p.snippet(spec_lang_syntax::Span { lo: info.name_span.lo, ..info.span }));
    match text.char_indices().nth(SHOWN) {
        Some((cut, _)) => format!("{}..", &text[..cut]),
        None => text,
    }
}

fn on_a_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `the guard `a < b else Less``; of a note that is a clause, itself.
fn quoted(note: &str, clause: &str) -> String {
    if clause.starts_with('@') { format!("`{clause}`") } else { format!("`@{note}({clause})`") }
}
