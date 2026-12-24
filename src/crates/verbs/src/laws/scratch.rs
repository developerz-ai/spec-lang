//! Guesses written into the program as laws, so that what is judged is the text that is offered. A guess that is no law
//! of the language is left out.

use super::forms::{Asks, Guess};
use crate::{Loaded, Overlay, Project, Stopped};
use spec_lang_cache::Store;
use spec_lang_ir::*;
use spec_lang_types::Checked;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::path::PathBuf;

/// The names that guesses give to what they speak of.
const OWN: [&str; 12] = ["t", "s", "w", "k", "j", "x", "a", "b", "made", "one", "other", "more"];

/// So often guesses that are no laws are taken out.
const ROUNDS: usize = 12;

/// The program with guesses in it.
pub(super) struct Scratch {
    /// The texts as they are then. Each begins with the text of the program: a change of that is one of these too.
    pub(super) texts: Overlay,
    pub(super) loaded: Loaded<Checked>,
    /// The law that each guess is, where it is one.
    pub(super) laws: Vec<Option<LawId>>,
}

/// The text of a law: `called` is its name, `of` the rules it traces where it does not trace all.
pub(super) fn law(p: &Program, g: &Guess, called: &str, of: Option<&BTreeSet<RuleId>>) -> Option<String> {
    let traced = |states: &BTreeSet<StateId>, only: Option<Vec<RuleId>>| -> Option<String> {
        let decls: Vec<DeclRef> = match only {
            Some(rules) => rules.into_iter().map(DeclRef::Rule).collect(),
            None => states.iter().map(|s| DeclRef::State(*s)).collect(),
        };
        let names = decls.into_iter().map(|d| p.name_in(g.home, d)).collect::<Option<Vec<_>>>()?;
        Some(format!("t: Trace[{}]", names.join(" | ")))
    };
    let of = of.map(|rules| rules.iter().copied().collect::<Vec<_>>());
    let (params, claim) = match &g.asks {
        Asks::Steps { states, only } => {
            (traced(states, of.or_else(|| only.clone()))?, format!("t.steps.all(s => {})", g.claim))
        }
        Asks::States { states } => (traced(states, of)?, format!("t.states.all(w => {})", g.claim)),
        Asks::Values { params, .. } => {
            let params: Vec<String> = params.iter().map(|(x, ty)| format!("{x}: {ty}")).collect();
            (params.join(", "), g.claim.clone())
        }
    };
    let text = format!("law {called}({params}) =\n  {claim};");
    Some(taken(p, g.home).into_iter().fold(text, |text, name| renamed(&text, name)))
}

/// Which of [`OWN`] mean something in the module already.
fn taken(p: &Program, home: ModuleId) -> Vec<&'static str> {
    let is_free = |name: &str| {
        let own = p.module(home).decls.iter().any(|d| p.info(*d).name == name);
        let used = p.module(home).uses.iter().any(|u| match u {
            UseItem::Decl { name: n, .. } => n == name,
            UseItem::Module { alias, .. } => alias == name,
            _ => false,
        });
        !own && !used
    };
    OWN.into_iter().filter(|name| !is_free(name)).collect()
}

/// `text` with another word for the local `name`: not where it is a member, and not where it names an argument.
fn renamed(text: &str, name: &str) -> String {
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let mut out = String::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let word: String = rest.chars().take_while(|c| is_word(*c)).collect();
        if word.is_empty() {
            out.push(c);
            rest = &rest[c.len_utf8()..];
            continue;
        }
        rest = &rest[word.len()..];
        let is_member = out.ends_with('.');
        // In the parameters of the law it is declared: `(t: Trace[..`, `, a: Number`.
        let is_argument = rest.starts_with(": ") && out.contains('=');
        out += &word;
        if word == name && !is_member && !is_argument {
            out.push('_');
        }
    }
    out
}

/// The file that a module is.
pub(super) fn file(project: &Project, p: &Program, home: ModuleId) -> Option<PathBuf> {
    project.path_of(&p.module(home).path)
}

/// A name for the `i`-th guess that nothing in the program has.
fn called(p: &Program, i: usize) -> String {
    let mut name = format!("guess_{i}");
    while p.own().any(|d| p.info(d).name == name) {
        name.push('_');
    }
    name
}

/// `base` with every guess as a law. `Err` says why no program came out.
pub(super) fn written(
    project: &Project,
    base: &Loaded<Checked>,
    guesses: &[Guess],
    store: &Store,
) -> Result<Scratch, String> {
    let p = &base.program.prog;
    let mut texts: Vec<Option<(String, String)>> = guesses
        .iter()
        .enumerate()
        .map(|(i, g)| {
            let name = called(p, i);
            Some((law(p, g, &name, None)?, name))
        })
        .collect();
    for _ in 0..ROUNDS {
        let mut overlay = Overlay::new();
        let mut places: BTreeMap<PathBuf, Vec<(Range<usize>, usize)>> = BTreeMap::new();
        for (i, (g, text)) in guesses.iter().zip(&texts).enumerate() {
            let (Some((text, _)), Some(path)) = (text, file(project, p, g.home)) else { continue };
            let of_file = || project.texts(&Overlay::new()).get(&path).map(|text| format!("{text}\n"));
            let Some(all) = overlay.entry(path.clone()).or_insert_with(of_file) else { continue };
            let from = all.len();
            *all += text;
            all.push('\n');
            places.entry(path).or_default().push((from..all.len(), i));
        }
        let stopped = match project.check_known(&overlay, store) {
            Ok(loaded) => {
                let q = &loaded.program.prog;
                let find = |(g, text): (&Guess, &Option<(String, String)>)| {
                    let (_, name) = text.as_ref()?;
                    let whole = format!("{}.{name}", q.module(g.home).name);
                    if let Ok(DeclRef::Law(l)) = q.find_decl(&whole) { Some(l) } else { None }
                };
                let laws = guesses.iter().zip(&texts).map(find).collect();
                return Ok(Scratch { texts: overlay, loaded, laws });
            }
            Err(stopped) => stopped,
        };
        let wrong = no_laws(project, &stopped, &places);
        if wrong.is_empty() {
            let why = stopped.errors().first().map(|d| d.message.clone()).unwrap_or_default();
            return Err(format!("the program does not take a law beside its own: {why}"));
        }
        wrong.into_iter().for_each(|i| texts[i] = None);
    }
    Err("the guesses are no laws of this program".into())
}

/// The guesses that the errors stand in.
fn no_laws(
    project: &Project,
    stopped: &Stopped,
    places: &BTreeMap<PathBuf, Vec<(Range<usize>, usize)>>,
) -> BTreeSet<usize> {
    let spans = stopped.errors().iter().filter_map(|d| d.span);
    let guess = |at: spec_lang_syntax::Span| {
        let path = project.path_of(&stopped.sources().get(at.file)?.path)?;
        places.get(&path)?.iter().find(|(text, _)| text.contains(&(at.lo as usize))).map(|(_, i)| *i)
    };
    spans.filter_map(guess).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_local_gets_another_name_and_nothing_else_does() {
        let text = "law l(k: K) = s.k.all(k => f(k, k: k) == Seat(kk, k: 1).k)";
        assert_eq!(renamed(text, "k"), "law l(k_: K) = s.k.all(k_ => f(k_, k: k_) == Seat(kk, k: 1).k)");
    }
}
