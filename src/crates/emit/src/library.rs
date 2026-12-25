//! The runtimes an app's libraries have for one language: which libraries the app needs, where each one's
//! `real/<lang>/` is, what its `runtime.conf` says, and which of them runs the app. No library is known here by name.
//!
//! `runtime.conf` is `key = value` on a line, `#` starting a line that is a comment:
//!
//! | Key | Says |
//! |---|---|
//! | `entry` | the file a printed project loads the runtime by, when the language does not give it one name |
//! | `module` | what that file defines |
//! | `executable` | `note.param`: the app note whose text names the executable. A library with it can run an app |
//! | `requires` | a role some runtime of the app must provide, or a library to bring along |
//! | `provides` | a role it fills: `screen` |
//! | `link` | what the build links |
//! | `package` | a package of the language's registry and its version: `ffi 1.17.4` |
//! | `build` | a file the build runs or includes |
//! | `commands` | the trigger whose rules a shell calls, each by the text of its first argument: `cli` |
//! | `paths` | the triggers whose argument is the path that a request asks for, and `words` those of them whose other
//!   parameters stand in a query string |
//! | `callers` | the triggers of a `fn` that is given what a request carries, and says who `by` is |
//! | `waits` | the directory of what only an app needs in which something waits: a printed project has it then alone. `.`: an
//!   app that this library runs stays, whether or not something waits in it |
//! | `calls` | the directory of what only an app needs that asks somebody outside. It has what makes the calls that `serves`
//!   says; without the key the runtime itself has it |
//! | `stays` | `trigger.text`: the command of such an app that is the runtime's own, `cli.serve` |
//! | `keeps` | the app note without which nothing is kept between two runs, as somebody writes it who has no wish, with
//!   `{bin}` for the executable: `store(file(".{bin}.json"))` |
//! | `serves` | a handler of the library whose operations of kind `task` it makes in an app: `http` |
//!
//! `requires`, `provides`, `package`, `stays`, `serves` and `calls` may stand on several lines. Any other key is an error.

use crate::model::{AppModel, Ask, Callable, Needs, ParamShape, Shape, TypeIndex, Waits, rules_of};
use crate::names::kebab;
use crate::real::{CONF, Real};
use spec_lang_diag::{Diag, Severity};
use spec_lang_ir::{LibFrom, RuleKind, StateId};
use spec_lang_lir::facts::{Callee, Facts};
use spec_lang_lir::manifest::{Manifest, Named, Note, NoteValue};
use spec_lang_lir::plan;
use spec_lang_lir::{Body, Info, Lir, OutFile, StateRole};
use std::collections::{BTreeMap, BTreeSet};

const ONCE: &[&str] =
    &["entry", "module", "executable", "link", "build", "commands", "paths", "words", "callers", "waits", "keeps"];
const REPEATED: &[&str] = &["requires", "provides", "package", "stays", "serves", "calls"];

/// A library's runtime for one language.
#[derive(Clone, Debug)]
pub struct Runtime {
    pub library: String,
    real: Real,
    conf: BTreeMap<String, Vec<String>>,
}

/// What an app has in its states is gone when it ends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Forgets {
    /// Those that a rule writes which the app can reach, by their whole names.
    pub states: Vec<String>,
    /// The note on the app that would keep them: `@store(file(".tally.json"))`.
    pub kept_by: String,
}

/// What `app` forgets, printed for `lang`; `None` where it keeps its states or writes none, and where the library that
/// runs it knows no note for that: a game and a program in a pipe are not meant to keep anything.
pub fn forgets(lir: &Lir, app: &Manifest, lang: &str) -> Option<Forgets> {
    let facts = Facts::of(lir);
    Runtimes::of(lir, &facts, app, lang).ok()?.forgets(lir, &facts, app)
}

/// The runtimes of one app.
#[derive(Clone, Debug)]
pub struct Runtimes {
    /// The one that runs the app: its shape's library's, else the first that can.
    pub runner: Runtime,
    /// The others, in the order the app comes to need them.
    pub others: Vec<Runtime>,
    /// The executable's file name.
    pub executable: String,
}

impl Runtime {
    /// The value of a key of `runtime.conf` that stands once.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.all(key).next()
    }

    /// Every value of a key, in order.
    pub fn all(&self, key: &str) -> impl Iterator<Item = &str> {
        self.conf.get(key).into_iter().flatten().map(String::as_str)
    }

    /// The names behind a key that takes several, `paths = http.get http.post`.
    pub(crate) fn list(&self, key: &str) -> impl Iterator<Item = &str> {
        self.get(key).unwrap_or("").split_whitespace()
    }

    /// The file of its directory `waits` with this name, from the root of the runtime.
    pub fn of_waits(&self, file: &str) -> Option<String> {
        self.get("waits").map(|dir| if dir == "." { file.to_string() } else { format!("{dir}/{file}") })
    }

    /// The file with this name in the first directory of what makes the calls to the outside, from the root of the runtime.
    pub fn of_calls(&self, file: &str) -> String {
        self.get("calls").map_or_else(|| file.to_string(), |dir| format!("{dir}/{file}"))
    }

    /// Where it is, for a message.
    pub fn place(&self) -> String {
        self.real.place()
    }

    /// Its files, under `into` (empty: the project's root), in path order. Not `runtime.conf`, a `README.md` or a
    /// dotfile: those are the directory's own. Of its directories `waits` and `calls` those that are needed.
    pub fn files(&self, into: &str, needs: Needs) -> Result<Vec<OutFile>, Diag> {
        let mut out = self.real.files().map_err(|e| unreadable(&self.real, &e))?;
        for (key, _) in [("waits", needs.waits), ("calls", needs.calls)].into_iter().filter(|(_, has)| !has) {
            let is_in = |f: &OutFile, dir: &str| f.path.strip_prefix(dir).is_some_and(|rest| rest.starts_with('/'));
            out.retain(|f| !self.all(key).any(|dir| is_in(f, dir)));
        }
        if !into.is_empty() {
            out.iter_mut().for_each(|f| f.path = format!("{into}/{}", f.path));
        }
        Ok(out)
    }

    fn fills(&self, role: &str) -> bool {
        self.library == role || self.all("provides").any(|p| p == role)
    }
}

impl Runtimes {
    /// The runtimes for `lang` (`rust`, `ts`) of every library the app needs: its shape's, its notes', its rules'
    /// triggers', the handlers' its program performs, the ones its program's `foreign` declarations name, and what
    /// those require.
    pub fn of(lir: &Lir, facts: &Facts, app: &Manifest, lang: &str) -> Result<Runtimes, Vec<Diag>> {
        let mut errors = Vec::new();
        let mut all: Vec<Runtime> = Vec::new();
        for library in needed(lir, facts, app, &mut errors) {
            match find(lir, &library, lang) {
                Some(real) => read(app, &library, real).map_or_else(|d| errors.push(d), |r| all.push(r)),
                None => {
                    let place = format!("libs/{library}/real/{lang}/{CONF}");
                    errors.push(refuse(app, format!("library `{library}` has no runtime for {lang} ({place})")));
                }
            }
        }
        // What a runtime requires can require more.
        let mut next = 0;
        while let Some(r) = all.get(next) {
            next += 1;
            for role in r.all("requires").map(String::from).collect::<Vec<_>>() {
                if all.iter().any(|r| r.fills(&role)) {
                    continue;
                }
                match find(lir, &role, lang) {
                    Some(real) => read(app, &role, real).map_or_else(|d| errors.push(d), |r| all.push(r)),
                    None => errors.push(refuse(app, format!("none of its libraries provides `{role}` for {lang}"))),
                }
            }
        }
        if !errors.is_empty() {
            return Err(errors);
        }
        // One that builds on another which could run it too does what that does, and more.
        let is_built_on =
            |r: &Runtime| all.iter().any(|o| o.get("executable").is_some() && o.all("requires").any(|x| r.fills(x)));
        let runs = |r: &Runtime| match &app.shape {
            Some(shape) => r.library == *shape,
            None => r.get("executable").is_some() && !is_built_on(r),
        };
        let Some(runner) = all.iter().position(runs) else {
            return Err(vec![refuse(app, format!("it uses no library whose {lang} runtime runs an app"))]);
        };
        let runner = all.remove(runner);
        let executable = executable(app, &runner).map_err(|d| vec![d])?;
        Ok(Runtimes { runner, others: all, executable })
    }

    /// Every runtime, the runner first.
    pub fn all(&self) -> impl Iterator<Item = &Runtime> {
        std::iter::once(&self.runner).chain(&self.others)
    }

    /// Whether an app of its runner stays though nothing waits in it.
    pub fn stays(&self) -> bool {
        self.runner.get("waits") == Some(".")
    }

    /// The app as its runtimes read it.
    pub fn model(&self, lir: &Lir, facts: &Facts, app: &Manifest) -> Result<AppModel, Vec<Diag>> {
        let answers = self.all().any(|r| r.get("paths").is_some());
        let mut model = if answers { AppModel::answering(lir, facts, app) } else { AppModel::of(lir, facts, app) }?;
        self.takes(lir, facts, app, &model)?;
        if self.stays() {
            model.waits.get_or_insert_default();
        }
        for ask in model.waits.iter_mut().flat_map(|w| &mut w.asks) {
            ask.apart = self.maker(lir, ask).is_some_and(|r| r.get("calls").is_some());
        }
        Ok(model)
    }

    /// Refuses what the app cannot have of its runtimes.
    pub fn takes(&self, lir: &Lir, facts: &Facts, app: &Manifest, model: &AppModel) -> Result<(), Vec<Diag>> {
        let mut refused: Vec<Diag> = self.all().flat_map(|r| commands(r, app, model)).collect();
        refused.extend(self.all().flat_map(|r| crate::paths::refused(r, app, model)));
        if let Some(waits) = &model.waits {
            refused.extend(self.takes_waits(lir, facts, app, waits));
        }
        if self.stays() || model.waits.as_ref().is_some_and(|w| w.falls) {
            refused.extend(self.own_command(lir, app));
        }
        if refused.is_empty() { Ok(()) } else { Err(refused) }
    }

    /// What an app in which something waits cannot have of its runner.
    fn takes_waits(&self, lir: &Lir, facts: &Facts, app: &Manifest, waits: &Waits) -> Vec<Diag> {
        if self.runner.get("waits").is_none() {
            let what = format!(
                "an app in which something waits, falls due or is answered once: the runtime of `{}` calls a rule and ends",
                self.runner.library
            );
            return vec![Diag::unsupported(app.span, what).with_decl(&app.qualified)];
        }
        let mut refused = self.unkept_tasks(lir, facts, app);
        for ask in waits.asks.iter().filter(|ask| self.maker(lir, ask).is_none()) {
            let library = &lir.handler(ask.handler).library;
            let what = format!("`{}` in an app: the runtime of `{library}` makes no call to the outside", ask.name);
            refused.push(Diag::unsupported(app.span, what).with_decl(&app.qualified));
        }
        refused
    }

    /// The runtime that makes this call to the outside.
    pub fn maker(&self, lir: &Lir, ask: &Ask) -> Option<&Runtime> {
        let of = lir.handler(ask.handler);
        self.all().find(|r| r.library == of.library && r.all("serves").any(|handler| handler == of.name))
    }

    /// The runtimes that make calls of this app by what stands in their directory `calls`, in the order of their names.
    pub fn apart(&self, lir: &Lir, app: &AppModel) -> Vec<&Runtime> {
        let asks = app.waits.iter().flat_map(|w| &w.asks).filter(|ask| ask.apart);
        let by_name = asks.filter_map(|ask| self.maker(lir, ask)).map(|r| (r.library.as_str(), r));
        by_name.collect::<BTreeMap<_, _>>().into_values().collect()
    }

    /// The files of one of them that this app needs, under `into`.
    pub fn files(&self, lir: &Lir, of: &Runtime, into: &str, app: &AppModel) -> Result<Vec<OutFile>, Diag> {
        let calls = self.apart(lir, app).iter().any(|r| r.library == of.library);
        of.files(into, Needs { waits: app.waits.is_some(), calls })
    }

    /// The one that runs the app says it: a game that also writes lines is still a game.
    fn forgets(&self, lir: &Lir, facts: &Facts, app: &Manifest) -> Option<Forgets> {
        let keeps = self.runner.get("keeps").filter(|keeps| !is_noted(app, keeps))?;
        let written: BTreeSet<StateId> =
            rules_of(lir, facts, app).flat_map(|r| &facts.callee(Callee::Rule(r)).writes).copied().collect();
        let own = written.into_iter().map(|s| lir.state(s)).filter(|s| s.role != StateRole::Kernel);
        let states: Vec<String> = own.map(|s| s.info.qualified.clone()).collect();
        let kept_by = format!("@{}", keeps.replace("{bin}", &self.executable));
        (!states.is_empty()).then_some(Forgets { states, kept_by })
    }

    /// A task of an app that keeps nothing.
    fn unkept_tasks(&self, lir: &Lir, facts: &Facts, app: &Manifest) -> Vec<Diag> {
        let keeps: Vec<&str> = self.all().filter_map(|r| r.get("keeps")).collect();
        if keeps.is_empty() || keeps.iter().any(|keeps| is_noted(app, keeps)) {
            return Vec::new();
        }
        let what = "a task in an app that keeps nothing: a kill would lose which of its steps were done";
        let task = |c: Callee| if let Callee::Rule(r) = c { Some(lir.rule(r)) } else { None };
        let tasks = plan::reached(lir, facts, app).into_iter().filter_map(task).filter(|r| r.kind == RuleKind::Task);
        tasks.map(|r| Diag::unsupported(r.info.span, what).with_decl(&r.info.qualified)).collect()
    }

    /// A rule whose command an app that stays has itself: `@on(cli("serve"))`.
    fn own_command(&self, lir: &Lir, app: &Manifest) -> Vec<Diag> {
        let own: Vec<(&str, &str)> =
            self.all().flat_map(|r| r.all("stays")).filter_map(|s| s.split_once('.')).collect();
        let is_own = |n: &Note, (trigger, own): (&str, &str)| {
            let text = n.args.first().map(|a| &a.value);
            n.name == trigger && matches!(text, Some(NoteValue::Text(t)) if t == own)
        };
        let mut taken = Vec::new();
        for r in app.rules.iter().map(|r| lir.rule(*r)) {
            for (trigger, own) in own.iter().filter(|own| r.triggers.iter().any(|n| is_own(n, **own))) {
                let what = format!("the command `{own}`, which an app has itself that stays: `{trigger}(\"{own}\")`");
                taken.push(Diag::unsupported(r.info.span, what).with_decl(&r.info.qualified));
            }
        }
        taken
    }

    /// The runtime that fills a role: its library is called that, or it `provides` it.
    pub fn provider(&self, role: &str) -> Option<&Runtime> {
        self.all().find(|r| r.fills(role))
    }
}

/// Whether the app has the note that a runtime's `keeps` writes, whatever its argument.
fn is_noted(app: &Manifest, keeps: &str) -> bool {
    app.notes.iter().any(|n| keeps.split('(').next() == Some(&n.name))
}

/// Two rules with one command, of which nobody could call the second, and a parameter that a shell has no words for.
fn commands(runtime: &Runtime, app: &Manifest, model: &AppModel) -> Vec<Diag> {
    let Some(trigger) = runtime.get("commands") else { return Vec::new() };
    let is_command = |n: &&Note| n.library == runtime.library && n.name == trigger;
    let name = |n: &Note| if let NoteValue::Text(t) = &n.args.first()?.value { Some(t.clone()) } else { None };
    let named = model.rules.iter().filter(|c| matches!(c.decl, Named::Rule(r) if app.rules.contains(&r)));
    let mut known: BTreeMap<String, &Callable> = BTreeMap::new();
    let mut refused = Vec::new();
    for c in named {
        let commands: Vec<String> = c.triggers.iter().filter(is_command).filter_map(name).collect();
        let mut no = |what: String| {
            refused.push(Diag::unsupported(c.info.span, what).with_decl(&c.info.qualified));
        };
        for p in c.params.iter().filter(|p| !commands.is_empty() && !is_said(model, p)) {
            let shown = &model.types[p.ty].shown;
            no(format!("the parameter `{}` of a command, a `{shown}`: a shell has no word for one", p.name));
        }
        for command in commands {
            if let Some(first) = known.get(&command) {
                no(format!("a second rule with the command `{command}`, which is that of `{}`", first.info.qualified));
            } else {
                known.insert(command, c);
            }
        }
    }
    refused
}

/// Whether a shell can say the parameter: one word, or a flag with one; a set is a flag that may stand again.
fn is_said(model: &AppModel, p: &ParamShape) -> bool {
    let is_word = |t: TypeIndex| match &model.types[t].shape {
        Shape::Bool | Shape::Int | Shape::Text | Shape::Time | Shape::Word => true,
        Shape::Sum { variants, .. } => variants.iter().all(|v| v.fields.is_empty()),
        _ => false,
    };
    match model.types[p.ty].shape {
        Shape::Option(of) | Shape::Set(of) if p.has_default => is_word(of),
        _ => is_word(p.ty),
    }
}

/// Whether `name` is a module of the program, which may declare words as a library does.
fn is_module(lir: &Lir, name: &str) -> bool {
    lir.modules.iter().any(|m| m.name == name) && lir.libraries.iter().all(|l| l.name != name)
}

fn refuse(app: &Manifest, why: String) -> Diag {
    Diag::unsupported(app.span, format!("app {}: {why}", app.name)).with_decl(app.qualified.clone())
}

fn unreadable(real: &Real, e: &std::io::Error) -> Diag {
    Diag::load(format!("{}: {e}", real.place()))
}

/// The libraries an app needs, each once, in this order: shape, notes, triggers, handlers, foreign declarations. The
/// last two are of the whole program, not of what the app reaches: a printed project holds all of it.
fn needed(lir: &Lir, facts: &Facts, app: &Manifest, errors: &mut Vec<Diag>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |library: &str| {
        if !out.iter().any(|l| l == library) {
            out.push(library.to_string());
        }
    };
    app.shape.iter().for_each(|s| add(s));
    // A note of the program's own is data.
    app.notes.iter().filter(|n| !is_module(lir, &n.library)).for_each(|n| add(&n.library));
    let asked = app.params.iter().flat_map(|p| &p.decls).filter_map(|d| match d {
        Named::Fn(f) => Some(&lir.func(*f).triggers),
        _ => None,
    });
    let called = app.rules.iter().map(|r| &lir.rule(*r).triggers);
    let triggers = called.chain(asked).flatten().map(|t| (&t.library, &t.name));
    let ops = facts.rules.iter().chain(&facts.fns).flat_map(|fx| &fx.ops).map(|(h, _)| lir.handler(*h));
    let mut without = BTreeSet::new();
    for (library, word) in triggers.chain(ops.map(|h| (&h.library, &h.name))) {
        if !is_module(lir, library) {
            add(library);
        } else if without.insert((library, word)) {
            errors.push(refuse(app, format!("`{word}` of module `{library}`: only a library brings a runtime")));
        }
    }
    let rules = lir.rules.iter().map(|r| (&r.info, &r.body));
    for (info, body) in rules.chain(lir.fns.iter().map(|f| (&f.info, &f.body))) {
        match body {
            Body::Extern(x) if x.library.is_empty() => errors.push(without_library(info, &x.symbol)),
            Body::Extern(x) => add(&x.library),
            Body::Expr(_) | Body::Machine(_) | Body::Template => {}
        }
    }
    out
}

fn without_library(info: &Info, symbol: &str) -> Diag {
    let what = format!("the foreign symbol `{symbol}` in an app: name its library, `\"<library>#{symbol}\"`");
    Diag::unsupported(info.span, what).with_decl(info.qualified.clone())
}

/// The runtime of a library: of one that `use` found, where it found it; of one that a runtime requires, beside those
/// that were found or in the toolchain.
fn find(lir: &Lir, library: &str, lang: &str) -> Option<Real> {
    if let Some(found) = lir.libraries.iter().find(|l| l.name == library) {
        return Real::of(&found.from, library, lang);
    }
    let beside = lir.libraries.iter().filter_map(|l| match &l.from {
        LibFrom::Dir(dir) => Some(LibFrom::Dir(dir.parent()?.join(library))),
        LibFrom::Bundled => None,
    });
    beside.chain([LibFrom::Bundled]).find_map(|from| Real::of(&from, library, lang))
}

fn read(app: &Manifest, library: &str, real: Real) -> Result<Runtime, Diag> {
    let text = real.conf().map_err(|e| unreadable(&real, &e))?;
    let conf = parse(&text).map_err(|(line, why)| {
        let at = format!("{}/{CONF}:{line}: {why}", real.place());
        Diag::new(Severity::Error, "E-UNSUPPORTED", at).with_decl(app.qualified.clone())
    })?;
    Ok(Runtime { library: library.to_string(), real, conf })
}

/// The keys of a `runtime.conf`, or the line that is wrong and why.
fn parse(text: &str) -> Result<BTreeMap<String, Vec<String>>, (usize, String)> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (n, line) in (1..).zip(text.lines().map(str::trim)) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = line.split_once('=').map(|(k, v)| (k.trim(), v.trim())).unwrap_or((line, ""));
        if !ONCE.contains(&key) && !REPEATED.contains(&key) {
            return Err((n, format!("unknown key `{key}`")));
        }
        if value.is_empty() {
            return Err((n, format!("`{key}` has no value")));
        }
        let values = out.entry(key.to_string()).or_default();
        if ONCE.contains(&key) && !values.is_empty() {
            return Err((n, format!("`{key}` stands twice")));
        }
        values.push(value.to_string());
    }
    Ok(out)
}

/// The text of the app note the runner's `executable` names; without that note, the app's name in kebab case.
fn executable(app: &Manifest, runner: &Runtime) -> Result<String, Diag> {
    let named = runner.get("executable").and_then(|spec| {
        let (note, param) = spec.split_once('.')?;
        let note = app.notes.iter().find(|n| n.name == note)?;
        match &note.args.iter().find(|a| a.param == param)?.value {
            NoteValue::Text(t) => Some(t.clone()),
            NoteValue::Int(_)
            | NoteValue::Quantity { .. }
            | NoteValue::Variant { .. }
            | NoteValue::Bool(_)
            | NoteValue::Name(_)
            | NoteValue::List(_)
            | NoteValue::Expr(_) => None,
        }
    });
    let name = named.unwrap_or_else(|| kebab(&app.name));
    let plain = |c: char| c.is_ascii_alphanumeric() || "._-".contains(c);
    if name.is_empty() || !name.chars().all(plain) || name.starts_with(['-', '.']) {
        return Err(refuse(app, format!("an executable named {name:?}: letters, digits, `.`, `_` and `-` only")));
    }
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_conf_has_known_keys_with_values_each_once_unless_it_may_repeat() {
        let conf = parse("# what\n\nentry = mod.rs\npackage = a 1\n  package = b 2\n").expect("a conf");
        assert_eq!((conf["entry"].as_slice(), conf["package"].len()), (["mod.rs".to_string()].as_slice(), 2));
        for (text, line, why) in [
            ("\ngem = ffi", 2, "unknown key `gem`"),
            ("entry", 1, "`entry` has no value"),
            ("link = a\nlink = b", 2, "`link` stands twice"),
        ] {
            assert_eq!(parse(text), Err((line, why.to_string())), "{text:?}");
        }
    }
}
