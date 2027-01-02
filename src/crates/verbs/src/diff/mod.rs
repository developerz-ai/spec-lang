//! What two programs do differently: for each declaration that says something else, the smallest input or the shortest
//! run on which old and new answer differently.
//!
//! | Module | Holds |
//! |---|---|
//! | `pair` | which declaration is which, also after a rename |
//! | `carry` | a value of one program as a value of the other |
//! | `ask` | one question put to both, and whether the answers are alike |
//! | `look`, `values` | which questions are tried |
//! | `smaller` | the smallest question that tells the two apart |
//! | `answer` | what each answers, in its own values |
//! | `one` | one question to a program and the same with a change in a body, for `ask` |
//! | `promises` | what a declaration says it may write, use and fail with |
//! | `retell` | what is different as given, when and then, with the test that says it |
//! | `sides` | the two programs somebody names: a folder, a file, a commit |
//! | `tell` | the answer as text, Markdown and JSON |
//!
//! It never says that two declarations do the same. It says how many runs saw no difference.

mod alike;
mod answer;
mod ask;
mod carry;
mod limits;
mod look;
mod one;
mod pair;
mod promises;
mod retell;
mod sides;
mod smaller;
mod tell;
mod values;

pub use alike::Guess;
pub(crate) use alike::alike;
pub(crate) use answer::{Answer, Called, Left, Place};
pub(crate) use carry::recalled;
pub(crate) use one::{Parted, parting};
pub(crate) use pair::Pairs;
pub use pair::Which;
pub(crate) use promises::{Done, wider};
pub use retell::Retold;
pub use sides::{NoSides, Sides, sides};
pub(crate) use tell::{code, plain};

use crate::Loaded;
use crate::gave::{Kind, breaks_off, lets_in, shuts_out};
use crate::pin::Pinned;
use crate::test::Trial;
use ask::{Duo, params_of};
use limits::{Limits, limits, of_one, of_types, probes};
use look::{Found, Looked, SHOWN, callable, look, study, trace};
use smaller::smallest;
use spec_lang_diag::Diag;
use spec_lang_engine::display::{show, show_as, show_state, show_ty};
use spec_lang_ident::DeclEntry;
use spec_lang_ir::*;
use spec_lang_testing::Config;
use spec_lang_types::Checked;
use spec_lang_world::Weight;
use spec_lang_world::parallel::{RunResult, Tally, decide};
use std::collections::{BTreeMap, BTreeSet};

/// What two programs do differently, and how hard anybody looked.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Difference {
    /// Those that say something else, in the order of the new program.
    pub changed: Vec<Compared>,
    /// Those that say what they said and answer differently all the same, for something they lean on.
    pub through: Vec<Compared>,
    /// The others that lean on something that changed: they showed no difference.
    pub leaning: Vec<Compared>,
    /// Name before, name now.
    pub renamed: Vec<(String, String)>,
    pub new: Vec<Named>,
    pub gone: Vec<Named>,
    /// What changed and something that leans on it was asked: so it was compared, also where nobody can ask it by itself.
    pub asked: BTreeSet<String>,
    /// Of whole programs: how many traces of how many calls ran on both.
    pub traces: (u32, u32),
    pub seed: u64,
    /// After [`Difference::retell`]: how many witnesses have no story.
    pub untold: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Named {
    pub decl: String,
    /// The word it is declared with, `counter` for a use of that kind.
    pub kind: String,
    /// `todo/board.slg:47:10`.
    pub at: String,
}

/// One declaration of both programs, and what came of asking both the same.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Compared {
    pub is: Named,
    /// What it leans on that changed, when it did not itself.
    pub through: Vec<String>,
    /// Fields, variants and parameters that are new, gone or taken to be renamed, and what it promises that it did not
    /// before, or no more: what it may write, what else it uses, and how it may fail.
    pub shape: Vec<String>,
    pub witnesses: Vec<Witness>,
    pub runs: u32,
    /// How many of the runs said nothing, and why the first did not: a value the other program has no place for, a
    /// `foreign` body.
    pub silent: u32,
    pub why: Option<String>,
    /// What is written otherwise and has no value that could be compared: the default of a field or a parameter.
    pub unknown: Vec<String>,
    /// The limits that only one of the two texts has: a run that comes there is seldom drawn.
    pub(crate) limits: Vec<i128>,
    /// They part by a state or a field that only one of the two has, and nobody is let in or refused by it.
    pub(crate) beyond: bool,
}

/// Something both programs were asked, and answered differently.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Witness {
    /// The pretends that answer in place of those that do so unasked: `bell.Broken(3)`.
    pub given: Vec<String>,
    /// The calls that lead there from the initial world.
    pub after: Vec<String>,
    /// The time when it is asked, where that is not the beginning: `31d`.
    pub now: Option<String>,
    /// The states that are not as at the beginning, when it is asked.
    pub world: Vec<(String, String)>,
    /// The world was drawn: nobody looked for calls that lead there.
    pub drawn: bool,
    /// Of a law: the calls of the trace.
    pub trace: Vec<String>,
    /// `refund(1, days: 31)`; a value, of a type; empty for what is simply there.
    pub asks: String,
    /// The same as the old program writes it, where that is not alike.
    pub was: Option<String>,
    pub old: String,
    pub new: String,
    /// What of the world, and of what was sent, is different after it.
    pub differs: Vec<(String, String, String)>,
    /// What each program answers as a test of its own.
    pub(crate) pinned: [Option<Pinned>; 2],
    /// The kinds of the two answers, where a refusal says something of what is guaranteed.
    pub(crate) kinds: Option<[Kind; 2]>,
    /// After [`Difference::retell`].
    pub story: Option<Retold>,
}

/// How a refusal is not what it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Turn {
    /// What was refused passes; a law that was broken holds.
    LetsIn,
    /// What passed is refused.
    ShutsOut,
}

impl Witness {
    /// Whether it had an answer, and comes to a body now that nobody here can run.
    pub(crate) fn breaks_off(&self) -> bool {
        self.kinds.as_ref().is_some_and(breaks_off)
    }

    /// Whether who was refused gets no further than the types now.
    pub(crate) fn is_not_taken(&self) -> bool {
        self.kinds.as_ref().is_some_and(|[old, new]| old.refuses() && *new == Kind::NotTaken)
    }

    pub(crate) fn turn(&self) -> Option<Turn> {
        let kinds = self.kinds.as_ref()?;
        match () {
            () if lets_in(kinds) => Some(Turn::LetsIn),
            () if shuts_out(kinds) => Some(Turn::ShutsOut),
            () => None,
        }
    }
}

/// A declaration to look at.
struct Item<'a> {
    refs: [DeclRef; 2],
    entry: &'a DeclEntry,
    /// Its own text is another one.
    changed: bool,
    /// Only its `@cases` are others.
    cases_only: bool,
    through: Vec<String>,
}

/// Compare two programs that check. `only` are declarations of the new one; without any, all of them. The answer is a
/// function of the two and of `config`, whatever its `jobs`.
pub fn diff(
    old: &Loaded<Checked>,
    new: &Loaded<Checked>,
    only: &[DeclRef],
    config: Config,
) -> Result<Difference, Diag> {
    let pairs = Pairs::guessing([&old.program.prog, &new.program.prog], old.index(), new.index());
    between(&pairs, [old, new], only, config)
}

/// The same of what only checks use. It is asked in any world, also in one that the laws rule out: to find those is what
/// it is there for.
pub(crate) fn diff_in_any_world(
    old: &Loaded<Checked>,
    new: &Loaded<Checked>,
    only: &[DeclRef],
    config: Config,
) -> Result<Difference, Diag> {
    let pairs = Pairs::guessing([&old.program.prog, &new.program.prog], old.index(), new.index());
    between(&pairs.in_any_world(), [old, new], only, config)
}

fn between(
    pairs: &Pairs<'_>,
    [old, new]: [&Loaded<Checked>; 2],
    only: &[DeclRef],
    config: Config,
) -> Result<Difference, Diag> {
    let checked = [&old.program, &new.program];
    // Whoever cannot begin has no answer to anything.
    let config = Config { digests: false, verdict_only: true, ..config };
    let alone = Config { jobs: 1, ..config };
    Duo::of(pairs, checked, alone)?;
    let is_asked = |d: &DeclRef| only.is_empty() || only.contains(d);
    let items = items(pairs, &is_asked);
    let compared = Trial::each(&items, config.jobs, |item| {
        let duo = Duo::of(pairs, checked, alone);
        duo.map_or_else(
            |d| Compared::not(named(pairs, Which::New, item.entry), d.message),
            |mut duo| compare(&mut duo, item, alone),
        )
    });
    let mut out = Difference { seed: config.seed, ..Difference::default() };
    let mut leaning = Vec::new();
    for (item, mut compared) in items.iter().zip(compared) {
        let then = pairs.guessed.iter().find(|g| g.now == item.entry.name);
        if compared.was_asked() || !compared.witnesses.is_empty() {
            let was = pairs.indexes[0].get(item.refs[0]);
            out.asked.extend(was.into_iter().flat_map(|was| leans_on(pairs, was, item.entry)));
        }
        compared.shape.splice(..0, then.map(|g| format!("it is taken to be `{}` under another name", g.then)));
        if item.changed { &mut out.changed } else { &mut leaning }.push(compared);
    }
    if !items.is_empty() {
        out.traces = (config.traces, config.steps);
        let place = |d: DeclRef| items.iter().position(|item| item.refs[1] == d);
        let mut of: Vec<&mut Compared> = Vec::new();
        let (mut changed, mut others) = (out.changed.iter_mut(), leaning.iter_mut());
        for item in &items {
            of.extend(if item.changed { changed.next() } else { others.next() });
        }
        // Where a witness begins at the beginning, another run says no more.
        let is_wanted = |d| place(d).and_then(|i| of.get(i)).is_some_and(|c| c.witnesses.iter().all(|w| w.drawn));
        for (d, w) in runs(pairs, checked, &items, &is_wanted, config) {
            if let Some(there) = place(d).and_then(|i| of.get_mut(i)) {
                there.witnesses.retain(|x| (&x.old, &x.new) != (&w.old, &w.new));
                there.witnesses.insert(0, w);
                (there.runs, there.why) = (there.runs + 1, None);
            }
        }
    }
    let (told, rest): (Vec<Compared>, Vec<Compared>) = leaning.into_iter().partition(|c| !c.witnesses.is_empty());
    (out.through, out.leaning) = (told, rest);
    let entries = |w: Which| pairs.indexes[w.i()].decls.iter();
    let alone = |w: Which| {
        let only_here = entries(w).filter(|e| pairs.there(w, e.r).is_none() && (w == Which::Old || is_asked(&e.r)));
        only_here.map(|e| named(pairs, w, e)).collect::<Vec<_>>()
    };
    (out.gone, out.new) = (alone(Which::Old), alone(Which::New));
    out.renamed = entries(Which::New)
        .filter(|e| is_asked(&e.r))
        .filter_map(|e| Some((pairs.indexes[0].get(pairs.there(Which::New, e.r)?)?.name.clone(), e.name.clone())))
        .filter(|(from, to)| from != to)
        .collect();
    Ok(out)
}

pub(crate) fn named(pairs: &Pairs<'_>, which: Which, e: &DeclEntry) -> Named {
    let p = pairs.program(which);
    let kind = if p.is_part(e.r) { p.kind_of(e.r) } else { p.written_kind(e.r) };
    Named { decl: e.name.clone(), kind: kind.to_string(), at: p.location(p.info(e.r).span).to_string() }
}

/// What to look at: all that is written differently, every `fn` and rule that leans on it, and every type and state that
/// claims something by it. What a use of a kind
/// stands for is written nowhere but in the use, so each part of it leans on that.
fn items<'a>(pairs: &'a Pairs<'_>, is_asked: &dyn Fn(&DeclRef) -> bool) -> Vec<Item<'a>> {
    let [old, new] = &pairs.indexes;
    let mut out = Vec::new();
    for entry in &new.decls {
        let there = pairs.there(Which::New, entry.r).and_then(|d| old.get(d));
        let Some(was) = there.filter(|_| is_asked(&entry.r)) else { continue };
        let differs = was.body != entry.body;
        let p = pairs.program(Which::New);
        let of = p.expansion(entry.r).filter(|_| differs && p.is_part(entry.r));
        let changed = differs && of.is_none();
        let through = match (of, entry.r) {
            (Some(of), _) => vec![format!("{}.{}", p.module(of.module).name, of.name)],
            (None, DeclRef::Fn(_) | DeclRef::Rule(_)) if !changed => leans_on(pairs, was, entry),
            (None, DeclRef::Type(_) | DeclRef::State(_)) if !changed => claims_by(pairs, [was.r, entry.r]),
            _ => Vec::new(),
        };
        if changed || !through.is_empty() {
            let cases_only = changed && was.runs == entry.runs;
            out.push(Item { refs: [was.r, entry.r], entry, changed, cases_only, through });
        }
    }
    out
}

/// The names of the `fn`s and constants that a type or a state names, for what it claims of its values, and that are not
/// alike. A type in it answers for itself.
fn claims_by(pairs: &Pairs<'_>, refs: [DeclRef; 2]) -> Vec<String> {
    let of = |which: Which| {
        let (p, mut open, mut seen) = (pairs.program(which), vec![refs[which.i()]], BTreeSet::new());
        while let Some(d) = open.pop() {
            let named = refs::refs_of(p, d).into_iter().filter_map(|r| match r.to {
                refs::Target::Decl(to @ (DeclRef::Fn(_) | DeclRef::Const(_))) => Some(to),
                _ => None,
            });
            open.extend(named.filter(|to| seen.insert(*to)));
        }
        let entries = seen.into_iter().filter_map(|d| pairs.index(which).get(d));
        entries.map(|e| (e.id.as_str(), e)).collect::<BTreeMap<_, _>>()
    };
    let [old, new] = Which::BOTH.map(of);
    let differ = new.iter().filter(|(id, e)| old.get(*id).map(|was| was.runs) != Some(e.runs));
    differ.map(|(_, e)| e.name.clone()).collect()
}

/// The names of what two declarations lean on, but themselves, that is not alike.
fn leans_on(pairs: &Pairs<'_>, was: &DeclEntry, now: &DeclEntry) -> Vec<String> {
    let [old, new] = &pairs.indexes;
    let old: BTreeMap<&str, &DeclEntry> = old.reached(&[was.r]).into_iter().map(|e| (e.id.as_str(), e)).collect();
    let new: BTreeMap<&str, &DeclEntry> = new.reached(&[now.r]).into_iter().map(|e| (e.id.as_str(), e)).collect();
    let ids: BTreeSet<&str> = old.keys().chain(new.keys()).copied().collect();
    let differ = ids.into_iter().filter(|id| old.get(id).map(|e| e.runs) != new.get(id).map(|e| e.runs));
    differ.filter_map(|id| Some(new.get(id).or_else(|| old.get(id))?.name.clone())).collect()
}

impl Compared {
    fn new(is: Named) -> Compared {
        let (through, shape, witnesses) = (Vec::new(), Vec::new(), Vec::new());
        Compared {
            is,
            through,
            shape,
            witnesses,
            runs: 0,
            silent: 0,
            why: None,
            unknown: Vec::new(),
            limits: Vec::new(),
            beyond: false,
        }
    }

    /// One that nobody can ask anything.
    fn not(is: Named, why: impl Into<String>) -> Compared {
        Compared { why: Some(why.into()), ..Compared::new(is) }
    }

    /// Whether some question was put to both.
    pub fn was_asked(&self) -> bool {
        self.runs > self.silent
    }
}

fn compare(duo: &mut Duo<'_>, item: &Item<'_>, config: Config) -> Compared {
    let mut compared = answers(duo, item, config);
    if item.changed && !item.cases_only {
        let (differ, unknown) = defaults(duo, item.refs);
        compared.witnesses.extend(differ);
        compared.unknown = unknown;
    }
    if !item.cases_only {
        compared.limits.extend(of_one(&limits(duo, item.refs)));
    }
    compared
}

/// What a field or a parameter is that nobody gives, where that is another value now; and those of which nobody can tell.
fn defaults(duo: &Duo<'_>, refs: [DeclRef; 2]) -> (Vec<Witness>, Vec<String>) {
    let [(parts, was), (parts_now, now)] = [0, 1].map(|i| givens(duo.pairs.programs[i], refs[i]));
    let value = |w: Which, e: &Expr| duo.interp(w).ok()?.eval_closed(e).ok();
    let (mut differ, mut unknown) = (Vec::new(), Vec::new());
    for (i, j) in pair::matched(&parts, &parts_now) {
        let (Some(a), Some(b)) = (was[i], now[j]) else { continue };
        let name = parts_now[j].name;
        match there(duo, refs, &[value(Which::Old, a), value(Which::New, b)], &format!("without `{name}`")) {
            Ok(witnesses) => differ.extend(witnesses),
            Err(_)
                if duo.pairs.program(Which::Old).snippet(a.span) == duo.pairs.program(Which::New).snippet(b.span) => {}
            Err(_) => unknown.push(format!("the default of `{name}`")),
        }
    }
    (differ, unknown)
}

/// The fields of a record or the parameters, and what each is when nobody gives it.
fn givens(p: &Program, d: DeclRef) -> (Vec<pair::Part<'_>>, Vec<Option<&Expr>>) {
    if let DeclRef::Type(t) = d
        && let TypeDef::Record(all) = &p.ty(t).def
    {
        return (pair::fields(p, all), all.iter().map(|f| f.default.as_ref()).collect());
    }
    let all: Vec<&Param> = params_of(p, d).into_iter().flatten().collect();
    (pair::params(p, &all), all.iter().map(|x| x.default.as_ref()).collect())
}

fn answers(duo: &mut Duo<'_>, item: &Item<'_>, config: Config) -> Compared {
    let is = named(duo.pairs, Which::New, item.entry);
    let [p, q] = duo.pairs.programs;
    let compared = match (item.refs[0], item.refs[1]) {
        _ if item.cases_only => Compared::not(is, "only its `@cases` are others: `test` runs them"),
        (DeclRef::Law(a), DeclRef::Law(b)) if !(p.law(a).given.is_empty() && q.law(b).given.is_empty()) => {
            Compared::not(is, "it speaks only of what follows from its `@given`: `test` says what it finds")
        }
        (DeclRef::Fn(_) | DeclRef::Rule(_) | DeclRef::Law(_), _) => asked(duo, item, is, config),
        (DeclRef::Type(a), DeclRef::Type(b)) => {
            study(duo, [&item.refs[..1], &item.refs[1..]]);
            if !(p.ty(a).generics.is_empty() && q.ty(b).generics.is_empty()) {
                return Compared::not(is, "it has type parameters, so it has no values of its own");
            }
            let types = [Ty::Named(a, Vec::new()), Ty::Named(b, Vec::new())];
            Compared {
                shape: duo.shapes.said(a, b),
                ..taken(duo, types.each_ref(), &limits(duo, item.refs), is, item.refs, config)
            }
        }
        (DeclRef::Const(a), DeclRef::Const(b)) => {
            let of = |w: Which, e: &Expr| duo.interp(w).ok()?.eval_closed(e).ok();
            let values = [of(Which::Old, &p.constant(a).value), of(Which::New, &q.constant(b).value)];
            match there(duo, [DeclRef::Const(a), DeclRef::Const(b)], &values, "is ") {
                Ok(witnesses) => Compared { witnesses, runs: 1, ..Compared::new(is) },
                Err(why) => Compared::not(is, why),
            }
        }
        (DeclRef::State(a), DeclRef::State(b)) => {
            let at_first = |w: Which, s: StateId| duo.interp(w).ok()?.world.states.get(s.index()).cloned();
            let begins = there(
                duo,
                [DeclRef::State(a), DeclRef::State(b)],
                &[at_first(Which::Old, a), at_first(Which::New, b)],
                "begins as ",
            );
            study(duo, [&item.refs[..1], &item.refs[1..]]);
            let (a, b) = (p.state(a), q.state(b));
            let mut compared = taken(duo, [&a.ty, &b.ty], &of_types(duo, [&a.ty, &b.ty]), is, item.refs, config);
            compared.runs += 1;
            compared.witnesses.splice(0..0, begins.unwrap_or_default());
            compared
        }
        (DeclRef::Test(_), _) => Compared::not(is, "`test` says what it finds"),
        _ => {
            let why = format!("no {} answers by itself: what leans on it is compared", is.kind);
            Compared::not(is, why)
        }
    };
    Compared { through: item.through.clone(), ..compared }
}

/// A `fn`, a rule or a law.
fn asked(duo: &mut Duo<'_>, item: &Item<'_>, is: Named, config: Config) -> Compared {
    let [p, q] = duo.pairs.programs;
    let of = |p: &Program, d: DeclRef| match d {
        DeclRef::Fn(f) => (p.func(f).body.foreign().is_some(), !p.func(f).generics.is_empty()),
        DeclRef::Rule(r) => (p.rule(r).body.foreign().is_some(), !p.rule(r).generics.is_empty()),
        _ => (false, false),
    };
    let ((foreign, generic), (foreign_now, generic_now)) = (of(p, item.refs[0]), of(q, item.refs[1]));
    let mut shape = match (params_of(p, item.refs[0]), params_of(q, item.refs[1])) {
        (Some(a), Some(b)) => params_said(p, a, q, b),
        _ => Vec::new(),
    };
    shape.extend(promises::said(duo.pairs, item.refs));
    if foreign || foreign_now {
        return Compared { shape, ..Compared::not(is, "its body is `foreign`: only a backend runs it") };
    }
    if generic || generic_now {
        return Compared { shape, ..Compared::not(is, "it has type parameters: nobody says of which types") };
    }
    let Looked { found, runs, silent, why, beyond } = look(duo, item.refs, &item.entry.id, SHOWN, config);
    let mut out = Compared { shape, runs, silent, why, beyond, ..Compared::new(is) };
    out.witnesses = found.iter().map(|f| witness(duo, f)).collect();
    allowed(duo, item, &mut out, config);
    out
}

/// What a parameter whose type is another one takes now and did not, or the other way round, where no call has shown it.
fn allowed(duo: &Duo<'_>, item: &Item<'_>, out: &mut Compared, config: Config) {
    let [p, q] = duo.pairs.programs;
    let params = [params_of(p, item.refs[0]), params_of(q, item.refs[1])].map(Option::unwrap_or_default);
    let [old, new] = [(p, params[0]), (q, params[1])].map(|(p, all)| pair::params(p, &all.iter().collect::<Vec<_>>()));
    for (i, j) in pair::matched(&old, &new).into_iter().filter(|(i, j)| old[*i].ty != new[*j].ty) {
        let types = [&params[0][i].ty, &params[1][j].ty];
        let limits = of_types(duo, types);
        let found = taken(duo, types, &limits, out.is.clone(), item.refs, config);
        let turned: Vec<Witness> = found.witnesses.into_iter().filter(|w| w.turn().is_some()).collect();
        if turned.is_empty() {
            out.limits.extend(of_one(&limits));
        }
        for w in turned {
            if !out.witnesses.iter().any(|x| x.turn() == w.turn()) {
                out.witnesses.push(Witness { asks: format!("`{}` as {}", new[j].name, w.asks), ..w });
            }
        }
    }
}

fn params_said(p: &Program, old: &[Param], q: &Program, new: &[Param]) -> Vec<String> {
    let (old, new): (Vec<&Param>, Vec<&Param>) = (old.iter().collect(), new.iter().collect());
    carry::said("parameter", &pair::params(p, &old), &pair::params(q, &new))
}

/// The result of a `fn` or a rule that has another type now, in words, where the one it had promised something of it.
pub(crate) fn promised_less(pairs: &Pairs<'_>, [a, b]: [DeclRef; 2]) -> Option<String> {
    let [p, q] = pairs.programs;
    let result = |p: &Program, d: DeclRef| match d {
        DeclRef::Fn(f) => p.func(f).result.clone(),
        DeclRef::Rule(r) => p.rule(r).result.clone(),
        _ => None,
    };
    // One whose type is only called otherwise promises the same.
    let [was, now] = [pairs.index(Which::Old).get(a)?, pairs.index(Which::New).get(b)?];
    let promised = result(p, a).filter(|ty| was.iface != now.iface && is_refined(p, ty)).map(|ty| show_ty(p, &ty))?;
    let now = result(q, b).map_or("of no type that is said".into(), |ty| show_ty(q, &ty));
    (promised != now).then(|| format!("its result is {now}, it was {promised}"))
}

/// A field, `Cash.cents`, or a parameter.
pub(crate) struct Slot {
    pub(crate) name: String,
    /// `@pii`.
    pub(crate) labels: Vec<String>,
}

/// The fields of a type, those of its variants too, or the parameters.
pub(crate) fn slots(p: &Program, d: DeclRef) -> Vec<Slot> {
    let slot = |name: String, labels: &[Label]| {
        let label = |label: &Label| match label {
            Label::Pii => "@pii".to_string(),
            Label::Secret => "@secret".to_string(),
            Label::Readers(all) => {
                let all: Vec<&str> = all.iter().map(|grant| p.snippet(grant.span)).collect();
                format!("@access({})", all.join(", "))
            }
        };
        Slot { name, labels: labels.iter().map(label).collect() }
    };
    let fields = |of: &str, all: &[Field]| -> Vec<Slot> {
        all.iter().map(|x| slot(format!("{of}{}", x.name), &x.labels)).collect()
    };
    match d {
        DeclRef::Type(t) => match &p.ty(t).def {
            TypeDef::Record(all) => fields("", all),
            TypeDef::Sum(all) => all.iter().flat_map(|v| fields(&format!("{}.", v.name), &v.fields)).collect(),
            TypeDef::Alias(_) | TypeDef::Rules(_) => Vec::new(),
        },
        _ => params_of(p, d).into_iter().flatten().map(|x| slot(x.name.to_string(), &x.labels)).collect(),
    }
}

/// A type, or what a state may hold.
fn taken(
    duo: &Duo<'_>,
    types: [&Ty; 2],
    limits: &[Limits; 2],
    is: Named,
    refs: [DeclRef; 2],
    config: Config,
) -> Compared {
    let DeclInfo { name_span: at, labels: on, .. } = duo.pairs.program(Which::New).info(refs[1]);
    let probes = probes(duo, refs, limits);
    let values::Taken { only, runs, why } = values::taken(duo, types, &probes, &is.decl, *at, config);
    let witness = |x: &values::Only| {
        let not = x.why.as_ref().map_or_else(|| "not allowed".to_string(), |why| format!("not allowed: {why}"));
        let (old, new) = if x.side == Which::Old { ("allowed".into(), not) } else { (not, "allowed".into()) };
        let labels = duo.pairs.program(x.side).labels_of(on, types[x.side.i()]);
        let kinds = if x.side == Which::Old { [Kind::Ok, Kind::NotTaken] } else { [Kind::NotTaken, Kind::Ok] };
        // A variant that is new refuses nothing that somebody asked for before.
        let kinds = (x.side == Which::Old || x.why.is_none()).then_some(kinds);
        Witness { asks: show_as(duo.pairs.program(x.side), labels, &x.v), old, new, kinds, ..Witness::default() }
    };
    let witnesses = only.iter().map(witness).collect();
    let why = if runs == 0 { why } else { None };
    Compared { witnesses, runs, why, ..Compared::new(is) }
}

/// What is simply there, on each side.
fn there(
    duo: &Duo<'_>,
    [d, e]: [DeclRef; 2],
    values: &[Option<spec_lang_engine::Value>; 2],
    asks: &str,
) -> Result<Vec<Witness>, String> {
    let [Some(a), Some(b)] = values else { return Err("its value stops with an error".into()) };
    let shared = |w: Which, v| duo.shapes.shared(w, v).map_err(|why| why.0);
    if shared(Which::Old, a)? == shared(Which::New, b)? {
        return Ok(Vec::new());
    }
    let (old, new) = (duo.standing(Which::Old, d, a), duo.standing(Which::New, e, b));
    Ok(vec![Witness { asks: asks.trim().into(), old, new, ..Witness::default() }])
}

fn witness(duo: &Duo<'_>, f: &Found) -> Witness {
    let side = f.case.side;
    let (asks, was) = (duo.asks_text(Which::New, &f.case), duo.asks_text(Which::Old, &f.case));
    let q = duo.pairs.program(Which::New);
    let calls = |all: &[ask::Call]| {
        let module = |d: DeclRef| {
            let there = if side == Which::New { Some(d) } else { duo.pairs.there(side, d) };
            there.and_then(|d| q.module(q.info(d).module).name.rsplit('.').next()).unwrap_or_default().to_string()
        };
        all.iter().map(|c| format!("{}.{}", module(c.to), duo.call_text(Which::New, side, c))).collect::<Vec<_>>()
    };
    let initial = duo.interp(Which::New).map(|it| it.world.states).unwrap_or_default();
    let states =
        q.states.iter().zip(f.apart.world.states.iter().zip(&initial)).filter(|(_, (v, at_first))| v != at_first);
    Witness {
        given: calls(&f.case.given),
        after: calls(&f.case.before),
        now: (f.case.now != 0).then(|| show(q, &spec_lang_engine::Value::Time(f.case.now))),
        world: states.map(|(s, (v, _))| (s.info.name.clone(), show_state(q, s, v))).collect(),
        drawn: f.case.world.is_some(),
        trace: if let ask::Asks::Law { calls: all, .. } = &f.case.asks { calls(all) } else { Vec::new() },
        was: Some(was).filter(|was| *was != asks),
        asks,
        old: duo.text(Which::Old, duo.gives(Which::Old, &f.case), &f.apart.gave[0]),
        new: duo.text(Which::New, duo.gives(Which::New, &f.case), &f.apart.gave[1]),
        differs: f.apart.differs.iter().map(|d| (d.what.clone(), d.old.clone(), d.new.clone())).collect(),
        pinned: retell::pinned(duo, f),
        kinds: Some(f.apart.kinds()),
        story: None,
    }
}

/// The rules at which traces of whole programs come apart, each with the number of the first trace that did.
#[derive(Default)]
struct Firsts(BTreeMap<DeclRef, u32>);

impl Tally for Firsts {
    fn add(&mut self, later: Self) {
        for (d, i) in later.0 {
            self.0.entry(d).and_modify(|first| *first = i.min(*first)).or_insert(i);
        }
    }
}

/// Whole programs: the same calls from the beginning on both, and for each rule at which they come apart the shortest
/// such run, if it `is_wanted`. It finds what one call from one world does not show: a rule that counts in a state only
/// one of the programs has.
fn runs(
    pairs: &Pairs<'_>,
    checked: [&Checked; 2],
    items: &[Item<'_>],
    is_wanted: &dyn Fn(DeclRef) -> bool,
    config: Config,
) -> Vec<(DeclRef, Witness)> {
    let alone = Config { jobs: 1, ..config };
    let leans = [0, 1].map(|i| items.iter().map(|item| item.refs[i]).collect::<Vec<_>>());
    let ready = || {
        let mut duo = Duo::of(pairs, checked, alone).ok()?;
        study(&mut duo, [&leans[0], &leans[1]]);
        let rules = callable(&duo, None);
        Some((duo, rules))
    };
    let one = |ready: &mut Option<(Duo<'_>, [Vec<RuleId>; 2])>, i: u32| {
        let found = ready.as_ref().and_then(|(duo, rules)| trace(duo, rules, i, alone));
        let tally = Firsts(found.into_iter().map(|(d, _)| (d, i)).collect());
        RunResult::<(), Firsts> { tally, failure: None, record: None }
    };
    let firsts = decide(config.traces, config.jobs, |()| Weight::Failed, ready, one).tally.0;
    let wanted: Vec<(DeclRef, u32)> = firsts.into_iter().filter(|(d, _)| is_wanted(*d)).collect();
    let Some((duo, rules)) = ready().filter(|_| !wanted.is_empty()) else { return Vec::new() };
    let again = |(d, i)| Some((d, smallest(&duo, trace(&duo, &rules, i, alone)?.1)));
    wanted.into_iter().filter_map(again).map(|(d, f)| (d, witness(&duo, &f))).collect()
}
