//! What is said where the next try of a task asks somebody outside under another key, or may, and the ways out.
//!
//! Whoever is asked knows a call by its key: one of the program's own, by the word of a library for a parameter
//! (`@known_by` of `libs/vocab`), or that of the app, which is the number of the step among those of the try. No key is
//! written here for the author: only they know which other apps and stores ask at the same place.

use super::next::{What, Why};
use super::tries::{Again, Asked, Does, Key, Moved, Try};
use super::{Named, name};
use crate::effects::Effects;
use spec_lang_diag::{Diag, Edit};
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use spec_lang_types::{Type, erase};

/// A task whose steps may be done again.
pub(super) struct Repeated<'a> {
    pub(super) p: &'a Program,
    pub(super) rules: &'a [Effects],
    pub(super) task: &'a RuleDecl,
    /// By `@retry`. Else it has a key and no `@retry`: whoever starts it after it failed begins another try.
    pub(super) tries: Option<u32>,
    /// What it calls, by itself or in a task that it calls.
    pub(super) steps: &'a Named,
}

impl Repeated<'_> {
    /// Each call that is made once more in the same try under another key, or for another thing under the same.
    pub(super) fn in_one_try(&self, found: &Try<'_, '_>) -> Vec<Diag> {
        let mut out: Vec<Diag> = Vec::new();
        for x in &found.asked {
            // One of the two has no key of its own, or both have, and not the same.
            let has_none = |y: &&Asked<'_>| !matches!(y.key, Key::Own(..));
            let open = found.asks_again(x).and_then(|y| Some(([x, y].into_iter().find(has_none)?, y)));
            let Some((at, before)) = open.or_else(|| Some((x, found.asks_under_another_key(x)?))) else { continue };
            if !out.iter().any(|d| d.span == Some(at.at)) {
                out.push(self.asked_twice(at, x, before));
            }
        }
        let is_said = |x: &Asked<'_>| out.iter().any(|d| d.span == Some(x.at));
        let one_key = found.asked.iter().filter(|x| !is_said(x));
        let one_key: Vec<Diag> = one_key.filter_map(|x| Some(self.one_key(x, found.has_the_key_of(x)?))).collect();
        out.extend(one_key);
        out
    }

    /// Each call that the next try makes under another key, or for another thing under the same, or of which nobody knows
    /// that it does not. `out` has what is said of it already.
    pub(super) fn in_the_next_try(&self, found: &Try<'_, '_>, out: &mut Vec<Diag>) {
        let twice: Vec<Option<Span>> = out.iter().map(|d| d.span).collect();
        out.extend(found.asked.iter().filter(|x| !twice.contains(&Some(x.at))).filter_map(|x| {
            match (&x.key, x.moved) {
                (Key::None, _) if let Some((_, Some((at, why)))) = &x.beside => {
                    Some(self.other_key(x, *at, *why, false))
                }
                (Key::Own(at, on) | Key::Perhaps(at, on), _) if on.moves.is_some() => {
                    on.moves.map(|why| self.other_key(x, *at, why, found.asks_again(x).is_none()))
                }
                (Key::None | Key::Perhaps(..), Some(moved)) => Some(self.other_number(x, moved)),
                (Key::None | Key::Perhaps(..), None) => x.chosen.map(|chosen| self.other_thing(x, chosen)),
                _ => None,
            }
        }));
    }

    /// `@retry` does a step again whose key, or whose entry, is another then, or what it is given.
    pub(super) fn step(&self, again: &Again) -> Diag {
        let (p, step) = (self.p, name(self.p, again.rule));
        let what = match again.does {
            Does::Itself if again.why.is_sure => "it has another key, so it is done again".into(),
            Does::Itself => "it may have another key, and then it is done again".into(),
            Does::Starts(task) => format!("it may start another run of `{}`", name(p, task)),
            Does::Writes(state) => format!("it writes another entry of `{}`", p.state(state).info.name),
            Does::MovedOn { .. } => format!("`{}` is another", self.short(again.why.at)),
            Does::Turns { is_either } => return self.turns(again, is_either),
            Does::Undone(before, state) => return self.undone(again, before, state),
        };
        let what =
            format!("{} does `{step}` again, and the second time {what}: {}", self.who(), self.reason(again.why));
        let mut d = Diag::error("E-OPEN", again.at, what).with_decl(p.qualified(&self.task.info));
        let way = match (again.does, again.why.what) {
            (Does::MovedOn { is_needed }, What::State(s)) => {
                d = d.about("E-OPEN/retry-booked-twice");
                self.moved_on(s, is_needed)
            }
            _ => self.once(again.why, false),
        };
        let d = d.with_alternative(format!("once for all tries: {way}"), Vec::new());
        self.on_purpose(d.with_alternative("once for each try", Vec::new()))
    }

    /// How a step is given the same in each try that hangs on `state`, which it or a later one writes. `is_needed`: a call
    /// before it is asked with that, and what is booked before that call stands there where it fails for good.
    fn moved_on(&self, state: StateId, is_needed: bool) -> String {
        let (by, of) = (self.key_of_the_run(), self.state(state));
        match erase(self.p, &self.p.state(state).ty, &[]) {
            _ if !is_needed => {
                format!(
                    "in the place of this step one rule with {by} reads `{of}`, writes what follows and returns that"
                )
            }
            // Two runs that only read it would have the same number.
            Type::Int(_) => format!(
                "before the call that needs it a rule with {by} counts `{of}` on and returns it, so each run has a number of its own, used or not"
            ),
            _ => format!(
                "before the call that needs it a rule with {by} reads `{of}` alone and returns it; this step stays behind the call"
            ),
        }
    }

    /// The next try goes another way than the one that did `again`.
    fn turns(&self, again: &Again, is_either: bool) -> Diag {
        let (p, step, on) = (self.p, name(self.p, again.rule), self.short(again.why.at));
        let what = if is_either { "both ways may be done" } else { "what is behind it here may never be done" };
        let what = format!(
            "{} may go another way: `{step}` changes `{on}`, which has decided for this one, so {what}",
            self.next_of()
        );
        let d = Diag::error("E-OPEN", again.at, what).with_decl(p.qualified(&self.task.info));
        let kept = format!(
            "a rule with {} reads what decides and returns it: that reply is kept, and each try goes the same way",
            self.key_of_the_run()
        );
        let d = if is_either {
            d.with_alternative(kept, Vec::new())
        } else {
            let last = d.with_alternative("what may fail is done first, and then this step", Vec::new());
            let marked = "where all tries fail, what this step wrote stays until somebody starts it again";
            last.with_alternative(format!("where this step has to come first, {kept}; {marked}"), Vec::new())
        };
        self.on_purpose(d.about("E-OPEN/retry-goes-another-way"))
    }

    /// The next try does `first` again and `again` not, which has a key.
    fn undone(&self, again: &Again, first: RuleId, state: StateId) -> Diag {
        let (p, step, before) = (self.p, name(self.p, again.rule), name(self.p, first));
        let is_keyed = p.rule(first).idempotent.is_some();
        let what = format!(
            "`{before}` has {}, so {} writes `{}` again; `{step}` has one{}, so it is not done again, and what it wrote is lost",
            if is_keyed { "another key in each try" } else { "no key" },
            self.next_of(),
            self.state(state),
            if is_keyed { " that stays" } else { "" }
        );
        let d = Diag::error("E-OPEN", again.at, what).with_decl(p.qualified(&self.task.info));
        let d = d.about("E-OPEN/retry-set-back");
        if is_keyed {
            let once = format!("once for all tries: `{before}` has a key that stays too, without `run.attempt`");
            return self.on_purpose(d.with_alternative(once, Vec::new()));
        }
        // Where it is called for two things in one run, a key that names one of them would keep the other.
        let mut names: Vec<&str> = p.rule(first).params.iter().map(|x| x.name.as_str()).collect();
        let run = self.task.idempotent.as_ref().map_or("run", |key| p.snippet(key.span));
        if !names.contains(&run) {
            names.push(run);
        }
        let names = if let [one] = names[..] { one.to_string() } else { format!("({})", names.join(", ")) };
        let once = format!(
            "once for all tries: `{before}` has a key too, of the run and of all else that it is given, `@idempotent({names})`"
        );
        self.on_purpose(d.with_alternative(once, Vec::new()))
    }

    /// By what a rule knows the run.
    fn key_of_the_run(&self) -> String {
        match &self.task.idempotent {
            Some(key) => format!("`@idempotent({})`", self.p.snippet(key.span)),
            None => "`@idempotent(run)`, given `run.key`,".into(),
        }
    }

    /// Who does the steps again.
    pub(super) fn who(&self) -> String {
        if self.tries.is_some() { "`@retry`".into() } else { self.next_of() }
    }

    /// More than is read of one task.
    pub(super) fn too_large(&self) -> Diag {
        let what = format!(
            "it cannot be told whether {} asks under the same keys: `{}` is too large to be read whole, with all that it calls",
            self.next_of(),
            self.task.info.name
        );
        let d = Diag::error("E-OPEN", self.task.info.name_span, what).with_decl(self.p.qualified(&self.task.info));
        self.on_purpose(d.with_alternative("a task for each part of it, which a rule starts", Vec::new()))
    }

    /// Which try finds it another.
    fn next(&self, why: Why) -> String {
        match self.tries {
            Some(n) if why.is_sure && why.what != What::Time => format!("each of {n} tries"),
            _ => self.next_of(),
        }
    }

    fn next_of(&self) -> String {
        if self.tries.is_some() {
            "the next try".into()
        } else {
            format!("a start of `{}` after a failure", self.task.info.name)
        }
    }

    /// The text at `at`, of a call over several lines its name.
    fn short(&self, at: Span) -> String {
        let text = self.p.snippet(at);
        let name = text.split_once('(').map(|(name, _)| format!("{name}(..)"));
        if text.contains('\n') { name.unwrap_or_else(|| "..".into()) } else { text.into() }
    }

    /// Why it is another.
    fn reason(&self, why: Why) -> String {
        let p = self.p;
        let text = self.short(why.at);
        match why.what {
            What::Drawn => format!("`{text}` is drawn again"),
            What::Time => format!("the time of `{text}` has moved on"),
            What::Attempt => format!("`{text}` counts the tries"),
            What::Answer => format!("`{text}` may be answered otherwise"),
            What::Due => {
                format!("`{text}` is another where `{}` is started again after a failure", self.task.info.name)
            }
            What::State(s) => self.changed(s),
            What::Run(r) => format!("each begins another run of `{}`, which has no `@idempotent`", name(p, r)),
            What::Place => format!("`{text}` is the place of an item, and another one may stand there then"),
            What::Unknown => format!("what `{text}` is then does not follow from the text"),
        }
    }

    /// Why it may choose another one.
    fn chooses(&self, why: Why) -> String {
        let text = self.short(why.at);
        match why.what {
            What::Drawn => format!("`{text}` is drawn again"),
            _ => format!("`{text}` may give another then ({})", self.reason(why)),
        }
    }

    /// Who changes `state`: a step of the task, before all others.
    fn changed(&self, state: StateId) -> String {
        let writes = |r: &RuleId| self.rules[r.index()].writes.contains(&state);
        let step = self.steps.iter().map(|(r, _)| *r).find(writes);
        let by = step.or_else(|| (0..self.p.rules.len() as u32).map(RuleId).find(writes));
        let state = self.state(state);
        match by {
            Some(r) => format!("`{}` may change `{state}` in between", name(self.p, r)),
            None => format!("`{state}` changes with the time"),
        }
    }

    fn state(&self, state: StateId) -> &str {
        &self.p.state(state).info.name
    }

    /// The program gives a key that is none.
    fn other_key(&self, asked: &Asked<'_>, at: Span, why: Why, is_once: bool) -> Diag {
        let p = self.p;
        let (next, reason) = (self.next(why), self.reason(why));
        let what = match (why.what, &asked.key) {
            (_, Key::Perhaps(..)) => {
                format!("it cannot be told whether {} gives a key, and the same: {reason}", self.next_of())
            }
            (What::Unknown, _) => format!("it cannot be told whether {next} has the same key: {reason}"),
            _ if why.is_sure => format!("{next} has another key, so whoever is asked does it again: {reason}"),
            _ => format!("{next} may have another key, so whoever is asked may do it again: {reason}"),
        };
        let mut d = Diag::error("E-OPEN", at, what).with_decl(p.qualified(&self.task.info));
        for way in self.ways_to_a_key(asked, why) {
            d = d.with_alternative(way, Vec::new());
        }
        // The app's own key is right where the number is the same, and where it is of the same thing.
        let is_of_the_try = matches!(why.what, What::Drawn | What::Time | What::Attempt) && is_once;
        let is_right = |x: &&Asked<'_>| is_of_the_try && x.moved.is_none() && x.chosen.is_none();
        if let Some(gone) = Some(asked).filter(is_right).and_then(|x| self.without(x)) {
            d = d.with_alternative("no key: the app gives the call one that is the same in each try", vec![gone]);
        }
        if !at.meets(why.at) {
            d = d.with_note(format!("`{}` stands at {}", self.short(why.at), p.location(why.at)));
        }
        match why.what {
            What::Time if self.task.idempotent.is_none() => {
                d = d.with_note("`run.due` of `use jobs;` is when the run was started, in each try");
            }
            _ => {}
        }
        self.on_purpose(d.with_note(self.names(asked)).about(page(why)))
    }

    /// What makes a key that is the same in each try, where `why` says what the one of now hangs on.
    fn ways_to_a_key(&self, asked: &Asked<'_>, why: Why) -> Vec<String> {
        let of_arguments = "a key of the arguments, the same in each try".to_string();
        let once = self.once(why, asked.is_in_loop);
        match why.what {
            What::State(_) if asked.is_in_loop => {
                let by_ids = "a loop over the ids, and a key that names each by its id, and the month too where the same one comes again each month";
                self.kept(why, true).into_iter().chain([by_ids.into(), self.one_each()]).collect()
            }
            What::Place => vec!["a loop over the items, and a key that names each by what it is".into()],
            // A task with a key of its own cannot be waited for in an app.
            What::Run(_) | What::Attempt | What::Unknown => vec![of_arguments],
            What::Answer if self.task.idempotent.is_some() => vec![of_arguments],
            _ if self.task.idempotent.is_some() => vec![once, of_arguments],
            _ => vec![of_arguments, once],
        }
    }

    /// What gives a call without a key the same number in each try, or a key.
    fn ways_to_a_number(&self, asked: &Asked<'_>, moved: Moved) -> Vec<String> {
        let task = &self.task.info.name;
        let own = "a key of its own, made of the arguments".to_string();
        match moved {
            Moved::Step(_, why) => match self.kept(why, asked.is_in_loop) {
                Some(kept) => vec![kept, own],
                None if matches!(why.what, What::State(_)) => vec![own, self.once(why, asked.is_in_loop)],
                None if self.task.idempotent.is_some() => {
                    vec![own, "the choice is made in the rule that is the step, which is then done in each try".into()]
                }
                None => {
                    vec![own, format!("the choice is made before `{task}` is started, or in the rule that is the step")]
                }
            },
            Moved::Pass(..) if !asked.is_in_loop => {
                vec![own, format!("the loop in a task of its own, at whose end a rule starts `{task}`")]
            }
            Moved::Pass(_, Why { what: What::Answer | What::Time, .. }) => {
                vec![own, "one call and no loop: `@retry` asks again under the same key".into()]
            }
            Moved::Pass(..) => vec![own, self.one_each()],
            Moved::Run(_) => vec![own],
            Moved::Kept(_) => vec![own, "the call in the task itself, where it is done".into()],
        }
    }

    fn one_each(&self) -> String {
        let task = &self.task.info.name;
        format!("a task for each item in place of `{task}`: a rule starts it, and gives it what names the item")
    }

    /// How what hangs on `why` is the same in each try.
    fn once(&self, why: Why, is_in_loop: bool) -> String {
        let task = &self.task.info.name;
        self.kept(why, is_in_loop).unwrap_or_else(|| match why.what {
            What::State(s) => {
                format!("`{}` is read before `{task}` is started, and what it says given to it", self.state(s))
            }
            What::Drawn => {
                "a rule for this alone, with `@idempotent(..)` of all that names it, draws it and returns it".into()
            }
            _ => format!("it is asked before `{task}` is started, and given to it"),
        })
    }

    /// Of a task with a key: what it is given has to be the same in each start too, or the start is refused. So the first
    /// answer is kept, as the reply to that key.
    fn kept(&self, why: Why, is_in_loop: bool) -> Option<String> {
        let by = match &self.task.idempotent {
            Some(_) if is_in_loop => "`@idempotent(..)` of all that names it".into(),
            Some(key) => format!("`@idempotent({})`", self.p.snippet(key.span)),
            None => return None,
        };
        let (who, does) = match why.what {
            What::State(s) => ("rule", format!("reads `{}`", self.state(s))),
            What::Drawn => ("rule for this alone", "draws it".into()),
            What::Time | What::Due => ("rule", "asks for the time".into()),
            _ => return None,
        };
        Some(format!(
            "a {who} with {by} {does} and returns it: that reply is kept, the same in each try and each start"
        ))
    }

    /// The app gives it one, which is that of another step in the next try.
    fn other_number(&self, asked: &Asked<'_>, moved: Moved) -> Diag {
        const BY: &str = "the app sends the number of the step as the key";
        let next = self.next_of();
        let (what, reason) = match moved {
            Moved::Step(at, why) => {
                let step = self.short(at);
                let what = match why.what {
                    What::Unknown => format!(
                        "it cannot be told whether {next} asks under the same key: {BY}, and `{step}` may be no step of each try"
                    ),
                    _ if at == asked.at => format!(
                        "{next} may ask for something else under the key of this, so one of them is not done: {BY}, and this is not asked in each try"
                    ),
                    _ => format!(
                        "{next} may ask under another key, so it may be done twice or not at all: {BY}, and `{step}` is not done in each try"
                    ),
                };
                (what, Some(why))
            }
            Moved::Pass(over, why) => {
                let over = self.short(over);
                let what = format!(
                    "{next} may ask for one thing under the key of another: {BY}, and `{over}` may be another then"
                );
                (what, Some(why))
            }
            Moved::Run(r) => {
                let run = name(self.p, r);
                let what = format!(
                    "each try asks under another key: it begins another run of `{run}`, and the app makes the key of that"
                );
                (what, None)
            }
            Moved::Kept(at) => {
                let what = format!(
                    "it cannot be told whether {next} asks under the same key: {BY}, and when and how often `{}` is called does not follow from the text",
                    self.short(at)
                );
                (what, None)
            }
        };
        let mut d = Diag::error("E-OPEN", asked.at, what).with_decl(self.p.qualified(&self.task.info));
        for way in self.ways_to_a_number(asked, moved) {
            d = d.with_alternative(way, Vec::new());
        }
        if let Some(why) = reason {
            d = d.with_note(format!("{} ({})", self.reason(why), self.p.location(why.at))).about(page(why));
        }
        if let Key::Perhaps(at, _) = &asked.key {
            d = d.with_note(format!("whether `{}` has a key does not follow from the text", self.short(*at)));
        }
        self.on_purpose(self.beside(asked, d.with_note(self.names(asked))))
    }

    /// The app gives it the key of before, and what it is asked for may be another.
    fn other_thing(&self, asked: &Asked<'_>, (at, why, is_named): (Span, Why, bool)) -> Diag {
        let p = self.p;
        let next = self.next_of();
        let what = format!(
            "{next} may ask for another one under the same key, and then whoever is asked answers for the first: the app sends the number of the step as the key, and {}",
            self.chooses(why)
        );
        let mut d = Diag::error("E-OPEN", at, what).with_decl(p.qualified(&self.task.info));
        let once = match why.what {
            What::State(_) if self.task.idempotent.is_none() => {
                format!("it is chosen before `{}` is started, and given to it", self.task.info.name)
            }
            _ => self.once(why, asked.is_in_loop),
        };
        d = d.with_alternative(once, Vec::new());
        // Of a number that is counted on a key would be another too.
        if is_named {
            d = d.with_alternative("a key of its own that names what is asked for", Vec::new());
        }
        self.on_purpose(self.beside(asked, d.with_note(self.names(asked))))
    }

    /// `x` is asked for the want of an answer to `before`, and `at`, one of them, has the key of the app.
    fn asked_twice(&self, at: &Asked<'_>, x: &Asked<'_>, before: &Asked<'_>) -> Diag {
        let p = self.p;
        let is_same = x.asks_for_the_same(before);
        let does = if is_same {
            "asks again under another key, so it may be done twice in one try"
        } else {
            "asks for something else: without a key of its own each is known by its number among the steps, and one may be taken for the other"
        };
        let what = if x.at == before.at && !x.is_in_loop {
            format!("where this had no good answer, the call after it {does}")
        } else if x.at == before.at {
            format!("where a pass of the loop has no good answer, the next one {does}")
        } else if at.at == x.at {
            format!("where `{}` ({}) has no good answer, this {does}", self.short(before.at), p.location(before.at))
        } else {
            format!("where this has no good answer, `{}` ({}) {does}", self.short(x.at), p.location(x.at))
        };
        let mut d = Diag::error("E-OPEN", at.at, what).with_decl(p.qualified(&self.task.info));
        if is_same {
            let is_own = matches!(at.key, Key::Own(..));
            let one_key = if is_own { "one key for both" } else { "a key of its own for both, and the same one" };
            d = d.with_alternative(one_key, Vec::new());
            d = d.with_alternative("one call, and `@retry` asks again under the same key", Vec::new());
            if !is_own {
                d = d.with_note("without a key of its own a call is known by its number among the steps");
            }
        } else {
            d = d.with_alternative("a key of its own for each of the two", Vec::new());
        }
        self.on_purpose(self.beside(at, d.with_note(self.names(at))))
    }

    /// `x` has the key of `before`, and asks for something else.
    fn one_key(&self, x: &Asked<'_>, before: &Asked<'_>) -> Diag {
        let p = self.p;
        let (what, other) = if x.at == before.at {
            (
                "each pass of the loop asks for something else under the same key, so whoever is asked does the first alone".into(),
                "a key that names the item",
            )
        } else {
            let first = format!("`{}` ({})", self.short(before.at), p.location(before.at));
            (
                format!(
                    "this asks for something else than {first} under the same key, so whoever is asked does the first alone"
                ),
                "a key for each of them",
            )
        };
        let mut d = Diag::error("E-OPEN", x.at, what).with_decl(p.qualified(&self.task.info));
        d = d.with_alternative(other, Vec::new());
        self.on_purpose(d.with_note(self.names(x)))
    }

    /// What a key has to say, for nobody checks that it does.
    fn names(&self, asked: &Asked<'_>) -> String {
        let task = &self.task.info.name;
        let of = match &self.task.idempotent {
            Some(key) => format!("`{}`", self.p.snippet(key.span)),
            None => format!("the run, which no argument of `{task}` names without `@idempotent(..)`"),
        };
        let item = if asked.is_in_loop { ", the item and not its place" } else { "" };
        format!(
            "a key of your own has to name all that makes this call another than any other, and nobody checks that: your app, the call, {of}{item}"
        )
    }

    /// Of a call whose key may stand under another name.
    fn beside(&self, asked: &Asked<'_>, d: Diag) -> Diag {
        match &asked.beside {
            Some((other, _)) => d.with_note(format!(
                "the app sends its own key beside `{other}`: where whoever is asked knows the call by that one, \
                 `@assume(..)` with this reason is right"
            )),
            None => d,
        }
    }

    fn on_purpose(&self, d: Diag) -> Diag {
        let d = if d.about.is_some() { d } else { d.about("E-OPEN/retry-under-another-key") };
        d.with_note(format!(
            "is it right each time? `@assume(\"why that is right\")` on `{}` says so, and every report lists it",
            self.task.info.name
        ))
    }

    /// The edit that takes the key out of a call that would have one of the app.
    fn without(&self, asked: &Asked<'_>) -> Option<Edit> {
        let p = self.p;
        for (i, x) in asked.params.iter().enumerate() {
            let Some(Twice::KnownBy(Some(entry))) = &x.twice else { continue };
            let Some(Expr { kind: ExprKind::MapOf(pairs), span, .. }) = asked.args.get(i).and_then(Option::as_ref)
            else {
                continue;
            };
            let is_it = |(k, _): &(Expr, Expr)| p.snippet(k.span).trim_matches('"').eq_ignore_ascii_case(entry);
            let at = pairs.iter().position(is_it)?;
            let gone = match (at.checked_sub(1).map(|i| &pairs[i]), pairs.get(at + 1)) {
                (Some((_, before)), _) => Span { lo: before.span.hi, hi: pairs[at].1.span.hi, ..*span },
                (None, Some((next, _))) => Span { lo: pairs[at].0.span.lo, hi: next.span.lo, ..*span },
                (None, None) => {
                    let place = asked.args.written().iter().position(|w| *w as usize == i)?;
                    let before = asked.args.written().get(place.checked_sub(1)?)?;
                    let before = asked.args.get(*before as usize)?.as_ref()?;
                    Span { lo: before.span.hi, ..*span }
                }
            };
            return Some(Edit { span: gone, text: String::new() });
        }
        None
    }
}

/// The page that shows the way out: that of programs which may be right, where nobody but others changes what is read.
fn page(why: Why) -> &'static str {
    let may_be_right = matches!(why.what, What::State(_)) || why.what == What::Drawn && !why.is_sure;
    if may_be_right { "E-OPEN/retry-refused-though-right" } else { "E-OPEN/retry-under-another-key" }
}
