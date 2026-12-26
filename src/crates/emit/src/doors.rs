//! What is wrong with what an app lets the outside call, told by its declarations alone: the triggers of what it names, and
//! who takes a caller. `spec-lang build` asks it of the lowered program and `spec-lang test` of the checked one, where no
//! body is looked at and nothing is lowered; so both say it in the same words.

use crate::library::{Places, Runtime, runtime};
use crate::model::Callable;
use spec_lang_diag::Diag;
use spec_lang_ir::{AppDecl, DeclRef, Program, RuleId, Trigger};
use spec_lang_lir::manifest::{Named, Note, NoteValue};
use spec_lang_syntax::Span;
use std::collections::{BTreeMap, BTreeSet};

/// The parameter that nobody who asks can say.
pub(crate) const CALLER: &str = "by";

/// Something that the app names.
pub(crate) struct Door {
    name: String,
    qualified: String,
    span: Span,
    /// `None` for a `fn`.
    rule: Option<RuleId>,
    triggers: Vec<Note>,
    takes_a_caller: bool,
}

impl Door {
    pub(crate) fn of(c: &Callable) -> Door {
        Door {
            name: c.info.name.clone(),
            qualified: c.info.qualified.clone(),
            span: c.info.span,
            rule: if let Named::Rule(r) = c.decl { Some(r) } else { None },
            triggers: c.triggers.clone(),
            takes_a_caller: c.params.iter().any(|p| p.name == CALLER),
        }
    }

    /// `None` for what is neither, or has a trigger that a build refuses by itself.
    fn declared(p: &Program, d: DeclRef) -> Option<Door> {
        let params = match d {
            DeclRef::Rule(r) => &p.rule(r).params,
            DeclRef::Fn(f) => &p.func(f).params,
            _ => return None,
        };
        let words = p.triggers(d).iter().filter_map(|t| match t {
            Trigger::Word { word, timer: None } => Some(spec_lang_lir::note(word)),
            Trigger::Word { .. } | Trigger::Event { .. } => None,
        });
        let info = p.info(d);
        Some(Door {
            name: info.name.clone(),
            qualified: p.qualified(info),
            span: info.span,
            rule: if let DeclRef::Rule(r) = d { Some(r) } else { None },
            triggers: words.collect::<Result<_, _>>().ok()?,
            takes_a_caller: params.iter().any(|x| x.name == CALLER),
        })
    }

    fn refuse(&self, what: String) -> Diag {
        Diag::unsupported(self.span, what).with_decl(&self.qualified)
    }
}

/// Whether somebody at a shell calls by the trigger.
pub(crate) fn is_command(runtimes: &[&Runtime], n: &Note) -> bool {
    runtimes.iter().any(|r| r.library == n.library && r.get("commands") == Some(&n.name))
}

/// What a build refuses of these. `stays` says that the app has commands of its own.
pub(crate) fn refused(runtimes: &[&Runtime], stays: bool, doors: &[Door]) -> Vec<Diag> {
    let mut out = twice(runtimes, doors);
    if stays {
        out.extend(own(runtimes, doors));
    }
    out.extend(runtimes.iter().flat_map(|r| unsaid(runtimes, r, doors)));
    out
}

/// Two rules with one command, of which nobody could call the second.
fn twice(runtimes: &[&Runtime], doors: &[Door]) -> Vec<Diag> {
    let mut rules: Vec<&Door> = doors.iter().filter(|d| d.rule.is_some()).collect();
    rules.sort_by_key(|d| d.rule);
    let mut known: BTreeMap<&str, &Door> = BTreeMap::new();
    let mut out = Vec::new();
    for d in rules {
        for command in d.triggers.iter().filter(|n| is_command(runtimes, n)).filter_map(text) {
            if let Some(first) = known.get(command) {
                let what =
                    format!("a second rule with the command `{command}`, which is that of `{}`", first.qualified);
                out.push(d.refuse(what));
            } else {
                known.insert(command, d);
            }
        }
    }
    out
}

/// A rule whose command an app that stays has itself: `@on(cli("serve"))`.
fn own(runtimes: &[&Runtime], doors: &[Door]) -> Vec<Diag> {
    let own: Vec<(&str, &str)> =
        runtimes.iter().flat_map(|r| r.all("stays")).filter_map(|s| s.split_once('.')).collect();
    let mut out = Vec::new();
    for d in doors.iter().filter(|d| d.rule.is_some()) {
        for (trigger, own) in &own {
            if d.triggers.iter().any(|n| n.name == *trigger && text(n) == Some(own)) {
                let what = format!("the command `{own}`, which an app has itself that stays: `{trigger}(\"{own}\")`");
                out.push(d.refuse(what));
            }
        }
    }
    out
}

/// Whoever takes a caller is told by something that says who it is.
fn unsaid(runtimes: &[&Runtime], runtime: &Runtime, doors: &[Door]) -> Vec<Diag> {
    let is = |key: &str, n: &Note| n.library == runtime.library && runtime.list(key).any(|name| name == n.name);
    if doors.iter().any(|d| d.triggers.iter().any(|n| is("callers", n))) {
        return Vec::new();
    }
    let asked = doors.iter().filter(|d| d.takes_a_caller && d.triggers.iter().any(|n| is("paths", n)));
    let refuse = |d: &Door| {
        let known: Vec<String> = runtime.list("callers").map(|n| format!("`@on({n}(..))`")).collect();
        let said = d.refuse(format!("a `{CALLER}`, and the app names nothing that says who it is"));
        let said = said.with_note(format!("a `fn` with {} does", known.join(" or ")));
        match d.triggers.iter().find(|n| is_command(runtimes, n)) {
            Some(command) => said.with_note(format!(
                "an app for a shell alone has no path: it names a rule with `@on({}(..))` alone, which calls `{}`",
                command.name, d.name
            )),
            None => said,
        }
    };
    asked.map(refuse).collect()
}

fn text(n: &Note) -> Option<&str> {
    if let NoteValue::Text(t) = &n.args.first()?.value { Some(t) } else { None }
}

/// What a build for `lang` refuses of an app for what it names and for the libraries of these words. What it needs beyond
/// that to say, the types of parameters, what bodies do, what a runtime requires, it says by itself.
pub fn declared(p: &Program, app: &AppDecl, lang: &str) -> Vec<Diag> {
    // What an app cannot name, a build says.
    let Ok(manifest) = spec_lang_lir::declared(p, app) else { return Vec::new() };
    let (mut named, mut seen) = (app.named(), BTreeSet::new());
    named.retain(|d| seen.insert(*d));
    let doors: Vec<Door> = named.into_iter().filter_map(|d| Door::declared(p, d)).collect();
    let of_notes = manifest.notes.iter().chain(doors.iter().flat_map(|d| &d.triggers)).map(|n| &n.library);
    let mut libraries: Vec<&String> = manifest.shape.iter().chain(of_notes).collect();
    let mut seen = BTreeSet::new();
    // A word of the program's own has no runtime.
    libraries.retain(|l| p.library(l).is_some() && seen.insert(*l));
    let places = Places::of(p.libraries.iter().map(|l| (l.name.as_str(), &l.from)));
    let (mut runtimes, mut errors) = (Vec::new(), Vec::new());
    for library in libraries {
        match runtime(&places, &manifest, library, lang) {
            Ok(r) => runtimes.push(r),
            Err(d) => errors.push(d),
        }
    }
    if !errors.is_empty() {
        return errors;
    }
    let runtimes: Vec<&Runtime> = runtimes.iter().collect();
    // As `Runtimes::of` chooses who runs it: the library of its shape, else whoever builds on the others.
    let runs = |r: &&&Runtime| app.shape.as_ref().is_none_or(|shape| r.library == *shape);
    let stays = runtimes.iter().filter(runs).any(|r| r.get("waits") == Some("."));
    refused(&runtimes, stays, &doors)
}
