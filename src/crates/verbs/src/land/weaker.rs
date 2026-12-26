//! What a change means for each declaration that differs, or that something it reads makes differ.
//!
//! | It | Is |
//! |---|---|
//! | refuses less | weaker, with the smallest input that passes now and did not |
//! | refuses more, and nothing less | named under a heading of its own: nothing is guarded less |
//! | answers otherwise, and refuses the same | named with one input: that is what a change is for |
//! | answers the same in every run | named with how many runs, for that is no proof |
//! | is a check, or what a check says what it asks by, and is not seen to ask for the same or more | weaker: [`super::checks`], [`super::cover`] |
//! | has a label, a clause, a limit or a promise less | weaker, also beside something new |
//! | is one of which nobody can tell | named with the reason; weaker where a check or a `pub` declaration hangs on it |
//!
//! Each declaration that differs comes to one of these, so what nobody thought of is named too.

use super::checks::Asks;
use super::helpers::Helpers;
use super::kept::{Old, ask};
use super::more::special;
use super::open::runs_by_itself;
use super::refusals::Refusals;
use super::short::line;
use super::texts::Texts;
use super::word::{ALL, Word};
use crate::diff::{Compared, Difference, Done, Guess, Named, Pairs, Turn, Which, Witness, diff, wider};
use crate::{Loaded, Project, whole};
use spec_lang_diag::Diag;
use spec_lang_ident::DeclEntry;
use spec_lang_ir::{AppId, DeclRef, NameTarget, TraceSet, Ty, TypeDef};
use spec_lang_syntax::lexer::lex;
use spec_lang_syntax::token::TokenKind;
use spec_lang_syntax::{FileId, Span};
use spec_lang_testing::{Config, Runner, Status, checks_of};
use spec_lang_types::{Checked, Typed};
use std::collections::{BTreeMap, BTreeSet};

/// A declaration that guarantees less, or may; or one that refuses more.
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
    /// What it leans on now: with another one of these it may be weaker still.
    leans: BTreeSet<String>,
}

/// By the name of a declaration all that another meaning of it may come from.
pub(super) type Leant = BTreeMap<String, Vec<String>>;

/// Of each of `decls` that the program has.
pub(super) fn leant(of: &Loaded<Checked>, decls: &[String]) -> Leant {
    let helpers = Helpers::of(&of.program.prog, of.index());
    let names = |d| helpers.leans(d).into_iter().filter_map(|x| Some(of.index().get(x)?.name.clone())).collect();
    decls.iter().filter_map(|decl| Some((decl.clone(), names(of.index().by_name(decl)?.r)))).collect()
}

impl Weaker {
    fn new(is: Named) -> Weaker {
        Weaker {
            is,
            gone: false,
            what: Vec::new(),
            shown: Vec::new(),
            looked: None,
            word: None,
            leans: BTreeSet::new(),
        }
    }

    /// All of a program: these errors are why nothing can be held against it.
    pub(super) fn of_all(errors: &[Diag]) -> Weaker {
        let is = Named { decl: ALL.into(), kind: "program".into(), at: String::new() };
        let why = errors.first().map(|d| format!(": {}", d.message)).unwrap_or_default();
        Weaker { what: vec![format!("nothing can be held against the program there{why}")], ..Weaker::new(is) }
    }

    /// Whether it was as weak in the program `then`: gone there too, or word for word what it is `now`, and so is all that
    /// it leans on now, or `leant` on then.
    pub(super) fn stands(&self, then: &Loaded<Checked>, leant: &Leant, now: &Loaded<Checked>) -> bool {
        let [was, is] = [then, now].map(|of| of.index().by_name(&self.is.decl).map(|e| e.body));
        if self.gone {
            return was.is_none();
        }
        let runs = |of: &Loaded<Checked>, name: &str| of.index().by_name(name).map(|e| e.runs);
        let leant = leant.get(&self.is.decl).into_iter().flatten();
        was == is && self.leans.iter().chain(leant).all(|name| runs(then, name) == runs(now, name))
    }

    pub(super) fn lean_on(&mut self, name: String) {
        self.leans.insert(name);
    }

    /// Whether a word about `name` is about this one: a word about a module is about all that is gone from it.
    pub(super) fn is_named(&self, name: &str) -> bool {
        let inside = self.is.decl.strip_prefix(name).is_some_and(|rest| rest.starts_with('.'));
        self.is.decl == name || self.gone && inside
    }
}

/// A declaration and what is said of it.
pub(super) type Told = (Named, String);

#[derive(Default)]
pub(super) struct Found {
    pub(super) weaker: Vec<Weaker>,
    /// What refuses more, and nothing less.
    pub(super) tighter: Vec<Weaker>,
    pub(super) stronger: Vec<Told>,
    /// What one may do that it might not, and is no weaker for.
    pub(super) wider: Vec<Told>,
    /// What answers otherwise, with an input.
    pub(super) answers: Vec<Told>,
    /// What reads otherwise and was not seen to answer otherwise, with how it was asked.
    pub(super) same: Vec<Told>,
    /// Of which nobody can tell, with why.
    pub(super) uncompared: Vec<Told>,
    /// What is written otherwise, and only runs say that it refuses as much.
    pub(super) by_runs: BTreeSet<String>,
    /// What somebody can call now that goes round what another one refuses by.
    pub(super) round: BTreeSet<String>,
}

impl Found {
    /// Say of what is weaker what it is taken to be.
    pub(super) fn named(&mut self, taken: &[Guess]) {
        for w in self.weaker.iter_mut().filter(|w| !w.gone) {
            let then = taken.iter().find(|g| g.is_only && g.now == w.is.decl);
            w.what.splice(..0, then.map(|g| format!("it is taken to be `{}` under another name", g.then)));
        }
    }
}

/// The two programs, and how the new one is asked.
#[derive(Clone)]
pub(super) struct Sides<'a> {
    pub(super) old: &'a Loaded<Checked>,
    pub(super) new: &'a Loaded<Checked>,
    pub(super) project: &'a Project,
    /// Those of the checks of the new program.
    pub(super) warnings: &'a [Diag],
    /// The checks that nobody can run here, for they reach a `foreign` body, and how many rows of each still pass.
    pub(super) blocked: BTreeMap<String, usize>,
    pub(super) config: Config,
}

/// What the change means. `difference` is what `diff` finds; `taken` is what is guessed to be one declaration under two
/// names, and one of which nobody can tell which it is was held against each already.
pub(super) fn find(sides: &Sides<'_>, difference: &Difference, taken: &[Guess]) -> Found {
    let mut finder = Finder::of(sides, difference);
    finder.differs(None);
    finder.asked_by(sides, difference);
    finder.against_itself();
    finder.unmoved();
    finder.gone(&|name| taken.iter().any(|g| !g.is_only && g.then == name));
    finder.added(sides);
    finder.blocked(sides);
    finder.does_more(difference);
    let mut found = finder.end(sides);
    // What is weaker is no news of any other kind.
    let is_weaker: BTreeSet<String> = found.weaker.iter().map(|w| w.is.decl.clone()).collect();
    found.tighter.retain(|w| !is_weaker.contains(&w.is.decl));
    for all in [&mut found.answers, &mut found.same, &mut found.uncompared] {
        all.retain(|(is, _)| !is_weaker.contains(&is.decl));
    }
    of_one_use(&mut found.same);
    found.by_runs.extend(found.same.iter().map(|(is, _)| is.decl.clone()));
    let is_told = |decl: &String| is_weaker.contains(decl) || found.uncompared.iter().any(|(is, _)| is.decl == *decl);
    found.by_runs.retain(|decl| !is_told(decl));
    found
}

/// What a use of a kind stands for is one with it: `error Declined(..)` and its `code`, its `status`.
fn of_one_use(same: &mut Vec<Told>) {
    let all = std::mem::take(same);
    let is_of = |of: &Named, is: &Named| {
        is.at == of.at && is.decl.strip_prefix(&of.decl).is_some_and(|rest| rest.starts_with(['.', '#']))
    };
    let uses: BTreeSet<&str> = all.iter().map(|(is, _)| is.decl.as_str()).collect();
    let use_of = |is: &Named| all.iter().map(|(of, _)| of).find(|of| is_of(of, is) && uses.contains(&*of.decl));
    for (is, how) in all.iter().filter(|(is, _)| use_of(is).is_none()) {
        let parts: Vec<String> =
            all.iter().filter(|(x, _)| is_of(is, x)).map(|(x, _)| format!("`{}`", x.decl)).collect();
        let nor = if parts.len() == 1 { "nor is" } else { "nor are" };
        let parts = (!parts.is_empty()).then(|| format!("\n{nor} {}, which it stands for", in_a_row(&parts)));
        same.push((is.clone(), how.clone() + &parts.unwrap_or_default()));
    }
}

/// What is lost if `guess` is so, where `old` is the program of before with that name, and `then` the one it had; `None`
/// where nobody can tell.
pub(super) fn against(sides: &Sides<'_>, old: &Loaded<Checked>, guess: &Guess, then: &str) -> Option<Vec<Weaker>> {
    let d = sides.new.index().by_name(&guess.now)?.r;
    let difference = diff(old, sides.new, &[d], sides.config).ok()?;
    let sides = Sides { old, blocked: BTreeMap::new(), ..*sides };
    let mut finder = Finder::of(&sides, &difference);
    finder.differs(Some(d));
    let mut found = finder.end(&sides).weaker;
    for w in &mut found {
        let what = if then != guess.now {
            format!("it may be `{then}` under another name")
        } else if guess.then != guess.now {
            format!("it has the name now that `{}` had", guess.then)
        } else {
            "the lock file says that it had another name, and another one had this".into()
        };
        w.what.insert(0, what);
    }
    Some(found)
}

pub(super) struct Finder<'a> {
    pub(super) pairs: Pairs<'a>,
    /// What each program reads to hold what it holds, the old one first.
    pub(super) helpers: [Helpers<'a>; 2],
    /// The types of what stands in each.
    pub(super) typed: [&'a Typed; 2],
    /// How each would write its comparisons of whole numbers, if all did it alike.
    pub(super) whole: [Vec<(Span, String)>; 2],
    /// What `diff` says of a declaration, by its name now.
    pub(super) compared: BTreeMap<&'a str, &'a Compared>,
    /// What changed and was asked by whoever uses it.
    in_use: &'a BTreeSet<String>,
    /// What the refusals of each program go by.
    pub(super) refusals: [Refusals; 2],
    /// The checks of before that are to be asked of the program.
    pub(super) asked: Vec<(Old, Asks)>,
    pub(super) found: Found,
}

impl<'a> Finder<'a> {
    fn of(sides: &Sides<'a>, difference: &'a Difference) -> Finder<'a> {
        let programs = [&sides.old.program.prog, &sides.new.program.prog];
        let all = difference.changed.iter().chain(&difference.through).chain(&difference.leaning);
        let compared = all.map(|c| (c.is.decl.as_str(), c)).collect();
        let helpers = [sides.old, sides.new].map(|side| Helpers::of(&side.program.prog, side.index()));
        Finder {
            pairs: Pairs::of(programs, sides.old.index(), sides.new.index()),
            typed: [&sides.old.program.typed, &sides.new.program.typed],
            whole: [&sides.old.program, &sides.new.program].map(whole::edits),
            refusals: helpers.each_ref().map(Helpers::refusals),
            helpers,
            compared,
            in_use: &difference.asked,
            asked: Vec::new(),
            found: Found::default(),
        }
    }

    /// Ask the checks of before, and say what came of all.
    fn end(mut self, sides: &Sides<'_>) -> Found {
        let (olds, asks): (Vec<Old>, Vec<Asks>) = std::mem::take(&mut self.asked).into_iter().unzip();
        for (asks, kept) in asks.into_iter().zip(ask(sides.project, &olds, sides.config)) {
            self.answered(asks, &kept);
        }
        let leans: Vec<BTreeSet<String>> = self.found.weaker.iter().map(|w| self.leans(&w.is.decl)).collect();
        self.found.weaker.iter_mut().zip(leans).for_each(|(w, leans)| w.leans.extend(leans));
        self.found
    }

    fn leans(&self, decl: &str) -> BTreeSet<String> {
        let Some(d) = self.pairs.index(Which::New).by_name(decl).map(|e| e.r) else { return BTreeSet::new() };
        self.helpers[1].leans(d).into_iter().filter_map(|x| Some(self.entry(Which::New, x)?.name.clone())).collect()
    }

    pub(super) fn entry(&self, which: Which, d: DeclRef) -> Option<&DeclEntry> {
        self.pairs.index(which).get(d)
    }

    pub(super) fn named(&self, which: Which, d: DeclRef) -> Option<Named> {
        Some(crate::diff::named(&self.pairs, which, self.entry(which, d)?))
    }

    pub(super) fn at(&mut self, is: Named) -> &mut Weaker {
        let all = &mut self.found.weaker;
        let i = all.iter().position(|w| w.is.decl == is.decl && w.is.at == is.at).unwrap_or_else(|| {
            all.push(Weaker::new(is));
            all.len() - 1
        });
        &mut all[i]
    }

    /// Each declaration that both programs have, or `only` this one, where it or what it leans on is another one.
    fn differs(&mut self, only: Option<DeclRef>) {
        let both: Vec<[DeclRef; 2]> = self.pairs.all().filter(|[_, b]| only.is_none_or(|d| d == *b)).collect();
        for refs @ [a, b] in both {
            let (Some(was), Some(now)) = (self.entry(Which::Old, a), self.entry(Which::New, b)) else { continue };
            let (differs, runs_differ) = (was.body != now.body, was.runs != now.runs);
            let Some(is) = self.named(Which::New, b) else { continue };
            let compared = self.compared.get(is.decl.as_str()).copied();
            if differs {
                self.rows(&is, refs);
            }
            match b {
                DeclRef::Law(_) | DeclRef::Test(_) if runs_differ => self.another(is, refs),
                DeclRef::Law(_) | DeclRef::Test(_) => {}
                DeclRef::Type(_) if self.rule_set(&is, refs) => {}
                DeclRef::App(_) if runs_differ && self.opens_others(refs) => {}
                DeclRef::Pretend(_) if self.is_same_but_for_locals(refs) => {}
                _ if runs_differ => {
                    let texts = self.texts(refs);
                    self.weigh(&is, refs, texts, compared);
                }
                _ => {
                    let through = compared.filter(|c| !c.through.is_empty());
                    if let Some(c) = through.filter(|c| !c.witnesses.is_empty() || !c.limits.is_empty()) {
                        self.weigh(&is, refs, Texts::default(), Some(c));
                    }
                }
            }
        }
    }

    /// What one means that is no check.
    fn weigh(&mut self, is: &Named, refs: [DeclRef; 2], texts: Texts, compared: Option<&Compared>) {
        let Texts { mut less, mut other, claim, mut more, gone } = texts;
        let refuses = !other.is_empty() || self.stops(Which::Old, refs[0]) > 0;
        let ends = compared.and_then(|c| c.witnesses.iter().find(|w| w.breaks_off()));
        less.extend(ends.map(|w| format!("nobody here can run all of it any more: {}", line(w))));
        // Of a flow and of a kind nobody asks anything: what they say is what was read.
        let is_read = !(less.is_empty() && other.is_empty() && claim.is_none() && more.is_empty());
        let none = Vec::new();
        let (witnesses, through) = compared.map_or((&none, &[][..]), |c| (&c.witnesses, &c.through[..]));
        let turned = |turn: Turn| witnesses.iter().filter(move |w| w.turn() == Some(turn)).cloned();
        let (lets_in, shuts_out): (Vec<Witness>, Vec<Witness>) =
            (turned(Turn::LetsIn).collect(), turned(Turn::ShutsOut).collect());
        let leans = (!through.is_empty()).then(|| format!("it leans on {}", through.join(", ")));
        let is_asked = compared.is_some_and(|c| c.was_asked() || !c.witnesses.is_empty());
        // A field that is new makes every value of a type another one, and hides what became of the others.
        let is_plain = witnesses.is_empty() || !matches!(refs[1], DeclRef::Type(_));
        let is_seen = is_asked && is_plain || other.len() <= shuts_out.len();
        // A clause that is new, and no run came upon one whom it refuses and nobody did before: it may do nothing.
        if let Some(c) = compared.filter(|_| is_asked && is_plain && shuts_out.is_empty()) {
            let runs = c.runs - c.silent;
            other.extend(
                more.drain(..).map(|new| format!("{new}, and refused nobody in {runs} runs who got in before")),
            );
        }
        let is_less = !less.is_empty() || !lets_in.is_empty() || !is_seen;
        let shows = lets_in.len() + shuts_out.len();
        let is_tighter = !shuts_out.is_empty() || !more.is_empty();
        // Nothing of it is written otherwise but notes, and none that refuses is another one.
        let is_as_it_was = through.is_empty() && other.is_empty() && self.is_same_but_for_notes(refs);
        if is_less || is_tighter {
            let is_shown = !(lets_in.is_empty() && shuts_out.is_empty());
            let otherwise = witnesses.iter().find(|w| w.turn().is_none() && !w.breaks_off());
            let looked = match (compared.filter(|c| c.runs > c.silent), otherwise) {
                (Some(c), _) if !is_less => {
                    Some(format!("none of {} runs shows that it refuses less", c.runs - c.silent))
                }
                (_, Some(w)) if !is_shown => Some(format!("it answers otherwise: {}", shown(w))),
                _ => compared.filter(|c| c.witnesses.is_empty() && c.runs > 0).map(Compared::tried),
            };
            let there = Weaker {
                what: leans.into_iter().chain(less).chain(other.clone()).chain(claim.clone()).chain(more).collect(),
                shown: lets_in.into_iter().chain(shuts_out).collect(),
                looked,
                ..Weaker::new(is.clone())
            };
            if is_less { &mut self.found.weaker } else { &mut self.found.tighter }.push(there);
            if is_less {
                return;
            }
            if !is_as_it_was {
                self.by_runs(is, through);
            }
        }
        // Nobody has seen it refuse less: what of it was not looked at?
        let mut unseen: Vec<String> = compared.map(|c| c.unknown.clone()).unwrap_or_default();
        unseen.extend(self.unread(refs)[0].iter().map(|clause| format!("{clause} is gone or another")));
        // One that is another number is seen when an input turns on it.
        let is_open = |c: &&Compared| c.limits.len() > 2 * shows && (c.witnesses.is_empty() || refuses);
        if let Some(c) = compared.filter(is_open) {
            let all: Vec<String> = c.limits.iter().map(|n| format!("`{n}`")).collect();
            let tried =
                if c.witnesses.is_empty() { c.tried() } else { format!("compared in {} runs", c.runs - c.silent) };
            unseen.push(format!("only one of the two has the limit {}: {tried}", in_a_row(&all)));
        }
        if !other.is_empty() {
            unseen.extend(self.new_variants(refs[1]).map(|names| format!("it asks by {names}, which is new")));
        }
        if !is_asked && !is_read && !self.in_use.contains(&is.decl) {
            unseen.push(compared.and_then(|c| c.why.clone()).unwrap_or_else(|| "nobody can ask it".into()));
        }
        if !unseen.is_empty() {
            self.untold(is.clone(), refs, unseen.join("; "));
            return;
        }
        let texts: Vec<String> = other.iter().cloned().chain(claim).chain(gone).collect();
        let said = |how: String| (is.clone(), texts.iter().cloned().chain([how]).collect::<Vec<_>>().join("\n"));
        match witnesses.iter().find(|w| w.turn().is_none()) {
            Some(w) => {
                // That it takes less has been told, and who was refused already is no news.
                if !(is_tighter && w.is_not_taken()) {
                    self.found.answers.push(said(through_what(through) + &shown(w)));
                }
                if refuses
                    || self.says_yes_or_no(refs[0])
                    || self.is_behind_a_refusal(refs, through)
                    || self.asks_by_another_default(refs)
                    || self.tells_a_caller(refs[0], w)
                {
                    self.by_runs(is, through);
                }
            }
            None if witnesses.is_empty() && !is_tighter && !is_as_it_was => {
                self.found.same.push(said(match compared.filter(|_| is_asked) {
                    Some(c) if c.beyond => {
                        format!("compared in {} runs, none different but by what is new", c.runs - c.silent)
                    }
                    Some(c) => format!("compared in {} runs, none different", c.runs - c.silent),
                    None => "nobody can ask it by itself, and what uses it is compared".into(),
                }))
            }
            None => {}
        }
    }

    /// Runs are all that says that `is` refuses as much as it did, or what it leans on, where that is what is written
    /// otherwise.
    fn by_runs(&mut self, is: &Named, through: &[String]) {
        let own = through.is_empty().then(|| is.decl.clone());
        self.found.by_runs.extend(own.into_iter().chain(through.iter().cloned()));
    }

    /// A `fn` that gives a `Bool`: whoever asks it may refuse by what it says.
    fn says_yes_or_no(&self, d: DeclRef) -> bool {
        matches!(d, DeclRef::Fn(f) if self.pairs.program(Which::Old).func(f).result == Some(Ty::Bool))
    }

    /// Nobody can tell what this means. Where something hangs on it that is a guarantee, it costs a word.
    pub(super) fn untold(&mut self, is: Named, refs: [DeclRef; 2], why: String) {
        let hangs = self.hangs_on(refs);
        let hangs = match self.pairs.program(Which::Old).info(refs[0]).is_pub {
            _ if !hangs.is_empty() => format!("on it hangs {}", in_a_row(&hangs)),
            true => "it is `pub`: others may hang on it".into(),
            false if matches!(refs[0], DeclRef::Law(_) | DeclRef::Test(_)) => "it is a check".into(),
            false => {
                self.found.uncompared.push((is, why));
                return;
            }
        };
        self.at(is).what.extend([format!("not compared: {why}"), hangs]);
    }

    /// The variants that a declaration names and that the old program does not know: nobody can ask that about them.
    pub(super) fn new_variants(&self, d: DeclRef) -> Option<String> {
        let [p, q] = [self.pairs.program(Which::Old), self.pairs.program(Which::New)];
        let is_new = |ty: DeclRef, name: &str| match (self.pairs.there(Which::New, ty), ty) {
            (Some(DeclRef::Type(was)), _) => {
                !matches!(&p.ty(was).def, TypeDef::Sum(all) if all.iter().any(|v| v.name == name))
            }
            _ => false,
        };
        let names = q.names_in(q.info(d).span).filter(|n| match n.to {
            NameTarget::Variant(ty, _) => is_new(DeclRef::Type(ty), q.snippet(n.span)),
            _ => false,
        });
        let names: BTreeSet<String> = names.map(|n| format!("`{}`", q.snippet(n.span))).collect();
        (!names.is_empty()).then(|| in_a_row(&names.into_iter().collect::<Vec<_>>()))
    }

    /// The checks and the `pub` declarations of before that lean on one, a few of them.
    fn hangs_on(&self, [a, _]: [DeclRef; 2]) -> Vec<String> {
        let p = self.pairs.program(Which::Old);
        let index = self.pairs.index(Which::Old);
        let is_held = |d: &DeclRef| matches!(d, DeclRef::Law(_) | DeclRef::Test(_)) || p.info(*d).is_pub;
        let all: Vec<String> = index
            .leaning_on(a)
            .into_iter()
            .filter(|d| *d != a && is_held(d))
            .filter_map(|d| Some(format!("`{}`", index.get(d)?.name)))
            .collect();
        match &all[..] {
            [a, b, c, rest @ ..] if rest.len() > 1 => {
                vec![a.clone(), b.clone(), c.clone(), format!("{} more", rest.len())]
            }
            _ => all,
        }
    }

    /// What a declaration may do that it might not, and is no weaker for.
    fn does_more(&mut self, difference: &Difference) {
        let done = Done::of(&self.pairs);
        for c in &difference.changed {
            let Some(b) = self.pairs.index(Which::New).by_name(&c.is.decl).map(|e| e.r) else { continue };
            let Some(a) = self.pairs.there(Which::New, b) else { continue };
            let mut how = wider(&self.pairs, &done, [a, b]);
            if self.pairs.program(Which::Old).info(a).is_pub && !self.pairs.program(Which::New).info(b).is_pub {
                how.push("is no `pub` any more".into());
            }
            if let (DeclRef::App(x), DeclRef::App(y)) = (a, b) {
                let (was, now) = (self.opened(Which::Old, x), self.opened(Which::New, y));
                how.extend(now.difference(&was).map(|name| format!("opens `{name}` too")));
                let runs = |name: &String| {
                    let there = self.pairs.index(Which::Old).by_name(name);
                    there.is_some_and(|e| runs_by_itself(self.pairs.program(Which::Old), e.r))
                };
                for name in was.difference(&now) {
                    if runs(name) {
                        how.push(format!("runs `{name}` no more, which nobody had to call"));
                        self.found.by_runs.insert(c.is.decl.clone());
                    } else {
                        how.push(format!("opens `{name}` no more"));
                    }
                }
            }
            how.extend(self.unread([a, b])[1].iter().map(|clause| format!("has {clause}, which is new")));
            self.found.wider.extend(how.into_iter().map(|how| (c.is.clone(), how)));
        }
    }

    /// A check that passed and cannot be run any more asks nothing. Of a table each row is one.
    fn blocked(&mut self, sides: &Sides<'_>) {
        for (decl, passing) in &sides.blocked {
            let Some(d) = self.pairs.index(Which::New).by_name(decl).map(|e| e.r) else { continue };
            let (Some(was), Some(is)) = (self.pairs.there(Which::New, d), self.named(Which::New, d)) else { continue };
            let mut runner = Runner::new(&sides.old.program, sides.config);
            let then = checks_of(&sides.old.program.prog, was).into_iter().map(|check| runner.check(check).check);
            if then.filter(|c| c.status == Status::Pass).count() > *passing {
                let it = if *passing == 0 { "it" } else { "all of it" };
                self.at(is)
                    .what
                    .push(format!("it passed, and nobody here can run {it} any more: it reaches a `foreign` body"));
            }
        }
    }

    pub(super) fn opened(&self, which: Which, app: AppId) -> BTreeSet<String> {
        let p = self.pairs.program(which);
        p.app(app).named().into_iter().map(|d| p.qualified(p.info(d))).collect()
    }

    pub(super) fn names_of(&self, which: Which, set: &TraceSet) -> BTreeSet<String> {
        let p = self.pairs.program(which);
        set.rules.iter().map(|r| p.qualified(p.info(DeclRef::Rule(*r)))).collect()
    }

    /// What only the new program has, and what `warnings` say of what is new or another.
    fn added(&mut self, sides: &Sides<'_>) {
        let entries: Vec<DeclRef> = self.pairs.index(Which::New).decls.iter().map(|e| e.r).collect();
        for d in entries {
            let there = self.pairs.there(Which::New, d);
            let Some(is) = self.named(Which::New, d) else { continue };
            if there.is_none() && matches!(d, DeclRef::Law(_) | DeclRef::Test(_)) {
                self.found.stronger.push((is.clone(), "it is new".into()));
            }
            let round = self.goes_round(d);
            self.found.round.extend((!round.is_empty()).then(|| is.decl.clone()));
            self.found.wider.extend(round.into_iter().map(|how| (is.clone(), how)));
            let body = |which, d| self.entry(which, d).map(|e| e.body);
            let is_alike = there.is_some_and(|was| body(Which::Old, was) == body(Which::New, d));
            let of_it = |w: &&Diag| ["E-VACUOUS", "E-SPECIAL"].contains(&w.code) && w.decl.as_ref() == Some(&is.decl);
            let mut specials = Vec::new();
            for w in sides.warnings.iter().filter(of_it) {
                if let Some(was) = there.filter(|_| is_alike) {
                    if w.code != "E-VACUOUS" {
                        continue;
                    }
                    // One that reads as it did may ask nothing any more, for something else that changed.
                    match asks_less(sides, was, d) {
                        Some(true) => {}
                        Some(false) => continue,
                        None => {
                            let why = format!("whether it still asks anything is chance: {}", w.message);
                            self.found.uncompared.push((is.clone(), why));
                            continue;
                        }
                    }
                }
                match special(w) {
                    Some(value) => specials.push(value),
                    None => self.at(is.clone()).what.push(format!("{}: {}", w.code, w.message)),
                }
                self.found.stronger.retain(|(x, _)| x.decl != is.decl);
            }
            if !specials.is_empty() {
                let what = self.specials(there.map(|was| [was, d]), &specials);
                self.at(is.clone()).what.extend(what);
            }
        }
    }
}

/// Whether a check that reads as it did asks nothing of the new program, and did of the old one; `None` where that turns on
/// the seed.
fn asks_less(sides: &Sides<'_>, was: DeclRef, now: DeclRef) -> Option<bool> {
    const SEEDS: u64 = 3;
    let in_vain = |of: &Loaded<Checked>, d: DeclRef| {
        let config = |i| Config { seed: sides.config.seed.wrapping_add(i), ..sides.config };
        (0..SEEDS).filter(|i| asks_nothing(of, d, config(*i))).count() as u64
    };
    match in_vain(sides.old, was) {
        SEEDS => Some(false),
        0 if in_vain(sides.new, now) == SEEDS => Some(true),
        _ => None,
    }
}

/// Whether a check asks nothing of the program it is in: it holds whatever that does.
fn asks_nothing(of: &Loaded<Checked>, d: DeclRef, config: Config) -> bool {
    let mut runner = Runner::new(&of.program, config);
    checks_of(&of.program.prog, d).into_iter().any(|check| runner.check(check).check.vacuous)
}

/// What a witness shows on a line: what it replies, or what the world is after it where the replies are alike.
fn shown(w: &Witness) -> String {
    let world = w
        .differs
        .first()
        .filter(|_| w.old == w.new)
        .map(|(what, old, new)| format!(", and then {what}: {old} -> {new}"));
    // Two that a label hides alike are another one all the same.
    let hidden = if w.old == w.new && w.differs.is_empty() { " -> another one" } else { "" };
    line(w) + hidden + &world.unwrap_or_default()
}

fn through_what(through: &[String]) -> String {
    if through.is_empty() { String::new() } else { format!("through {}: ", through.join(", ")) }
}

/// `a, b and c`.
pub(super) fn in_a_row(all: &[String]) -> String {
    match all {
        [before @ .., last] if !before.is_empty() => format!("{} and {last}", before.join(", ")),
        _ => all.concat(),
    }
}

/// The text without its comments, and with one space for all that stand between two words: what a comment takes from the end
/// of a line is no text.
pub(super) fn on_a_line(text: &str) -> String {
    let (mut out, mut end) = (String::new(), 0);
    for token in lex(FileId(0), text).iter().filter(|token| token.kind != TokenKind::Eof) {
        let (from, to) = (token.span.lo as usize, token.span.hi as usize);
        if from > end && !out.is_empty() {
            out.push(' ');
        }
        out += &text[from..to];
        end = to;
    }
    out
}

/// `the guard `a < b else Less``; of a note that is a clause, itself.
pub(super) fn quoted(note: &str, clause: &str) -> String {
    if clause.starts_with('@') { format!("`{clause}`") } else { format!("`@{note}({clause})`") }
}

#[cfg(test)]
mod tests {
    use super::on_a_line;

    #[test]
    fn a_comment_takes_the_rest_of_its_line() {
        assert_eq!(on_a_line("  a <=   b // not more\n  and c "), "a <= b and c");
        assert_eq!(on_a_line("a <= b // not more and c"), "a <= b");
        assert_eq!(on_a_line("f(\"a  // b\") // c"), "f(\"a  // b\")");
        assert_eq!(on_a_line("a-b == a - b"), "a-b == a - b");
    }
}
