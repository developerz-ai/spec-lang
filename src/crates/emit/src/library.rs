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

use crate::doors::{self, Door, is_command};
use crate::model::{AppModel, Ask, Callable, Needs, ParamShape, Shape, TypeIndex, Waits, Wanted, rules_of};
use crate::names::kebab;
use crate::real::{CONF, Real};
use spec_lang_diag::{Diag, Severity};
use spec_lang_ir::{LibFrom, RuleId, RuleKind, StandIn, StateId};
use spec_lang_lir::facts::{Callee, Facts};
use spec_lang_lir::manifest::{Manifest, Named, Note, NoteValue};
use spec_lang_lir::plan;
use spec_lang_lir::{Body, Info, LTy, Lir, OutFile, StateRole};
use std::collections::{BTreeMap, BTreeSet};

const ONCE: &[&str] = &[
    "entry",
    "module",
    "executable",
    "link",
    "build",
    "commands",
    "paths",
    "words",
    "callers",
    "waits",
    "keeps",
    "starts",
];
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

/// What whoever runs an app has to know of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Manual {
    /// The file that somebody starts: `book-shelf`. `None` for an app that cannot be printed.
    pub executable: Option<String>,
    /// `None` where it keeps its states or writes none, and where the library that runs it knows no note for that: a game
    /// and a program in a pipe are not meant to keep anything.
    pub forgets: Option<Forgets>,
    /// The command by which one listens whose library answers requests: `serve`.
    pub serves: Option<String>,
    /// The timers that no app of the program names, by their whole names: they run nowhere.
    pub idle: Vec<String>,
    /// The commands whose reply nobody sees, by the whole names of their rules.
    pub unheard: Vec<String>,
}

impl Manual {
    /// Of `app`, printed for `lang`.
    pub fn of(lir: &Lir, app: &Manifest, lang: &str) -> Manual {
        let facts = Facts::of(lir);
        Runtimes::of(lir, &facts, app, lang).map_or_else(
            |_| Manual::default(),
            |r| Manual {
                forgets: r.forgets(lir, &facts, app),
                serves: r.serves().map(String::from),
                idle: Manual::idle(lir),
                unheard: r.unheard(lir, app).into_iter().map(|r| lir.rule(r).info.qualified.clone()).collect(),
                executable: Some(r.executable),
            },
        )
    }

    fn idle(lir: &Lir) -> Vec<String> {
        let timers: BTreeSet<RuleId> = lir.kernel.iter().flat_map(|k| &k.timers).map(|t| t.rule).collect();
        let of_none = timers.into_iter().filter(|r| !lir.apps.iter().any(|app| app.names(*r)));
        of_none.map(|r| lir.rule(r).info.qualified.clone()).collect()
    }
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

    /// Whether an app that it runs stays, whether or not something waits in it.
    pub(crate) fn stays(&self) -> bool {
        self.get("waits") == Some(".")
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

/// Which of these runs the app: the one of its shape's library, else the first that can. One that builds on another which
/// could run it too does what that does, and more.
pub(crate) fn runner(all: &[Runtime], app: &Manifest) -> Option<usize> {
    let can = |r: &Runtime| r.get("executable").is_some();
    let is_built_on = |r: &Runtime| all.iter().any(|o| can(o) && o.all("requires").any(|x| r.fills(x)));
    all.iter().position(|r| app.shape.as_ref().map_or_else(|| can(r) && !is_built_on(r), |shape| r.library == *shape))
}

impl Runtimes {
    /// The runtimes for `lang` (`rust`, `ts`) of every library the app needs: its shape's, its notes', the triggers' of
    /// what it names, the handlers' its program performs, the ones its program's `foreign` declarations name, and what
    /// those require.
    pub fn of(lir: &Lir, facts: &Facts, app: &Manifest, lang: &str) -> Result<Runtimes, Vec<Diag>> {
        let mut errors = Vec::new();
        let mut all: Vec<Runtime> = Vec::new();
        let places = Places::of(lir.libraries.iter().map(|l| (l.name.as_str(), &l.from)));
        for library in needed(lir, facts, app, &mut errors) {
            runtime(&places, app, &library, lang).map_or_else(|d| errors.push(d), |r| all.push(r));
        }
        // What a runtime requires can require more.
        let mut next = 0;
        while let Some(r) = all.get(next) {
            next += 1;
            for role in r.all("requires").map(String::from).collect::<Vec<_>>() {
                if all.iter().any(|r| r.fills(&role)) {
                    continue;
                }
                match find(&places, &role, lang) {
                    Some(real) => read(app, &role, real).map_or_else(|d| errors.push(d), |r| all.push(r)),
                    None => errors.push(refuse(app, format!("none of its libraries provides `{role}` for {lang}"))),
                }
            }
        }
        if !errors.is_empty() {
            return Err(errors);
        }
        let Some(runner) = runner(&all, app) else {
            return Err(vec![refuse(app, format!("it uses no library whose {lang} runtime runs an app"))]);
        };
        let runner = all.remove(runner);
        let executable = executable(app, &runner).map_err(|d| vec![d])?;
        Ok(Runtimes { runner, others: all, executable })
    }

    /// Refuses an executable that has a name of `taken`, which something else has where it is put: `lib_*` are all that begin
    /// so. A Mac takes `Build` for `build`.
    pub fn is_free(&self, app: &Manifest, taken: &[&str], whose: &str) -> Result<(), Vec<Diag>> {
        let own = self.executable.to_ascii_lowercase();
        let has = |name: &&&str| {
            let name = name.to_ascii_lowercase();
            name.strip_suffix('*').map_or(own == name, |begins| own.starts_with(begins))
        };
        match taken.iter().find(has) {
            Some(name) => {
                Err(vec![refuse(app, format!("an executable named `{}`: {whose} `{name}`", self.executable))])
            }
            None => Ok(()),
        }
    }

    /// Every runtime, the runner first.
    pub fn all(&self) -> impl Iterator<Item = &Runtime> {
        std::iter::once(&self.runner).chain(&self.others)
    }

    /// What the names of its environment variables begin with. A shell sets none that has a `-` or a `.`, or begins with a
    /// digit: `_7_UP` for `7-up`.
    pub fn variables(&self) -> String {
        let name = self.executable.to_ascii_uppercase().replace(['-', '.'], "_");
        if name.starts_with(|c: char| c.is_ascii_digit()) { format!("_{name}") } else { name }
    }

    /// [`AppModel::wanted`].
    fn wanted(&self, lir: &Lir, app: &Manifest, model: &AppModel) -> Wanted {
        let of = |p: &ParamShape| {
            let declared = &model.types[value_of(model, p)].declared;
            (p.name.clone(), crate::word::wanted(lir, declared))
        };
        let commands = self.all().flat_map(|r| commands(r, app, model)).filter(|c| !c.params.is_empty());
        commands.map(|c| (c.info.qualified.clone(), c.params.iter().map(of).collect())).collect()
    }

    /// Whether an app of its runner stays though nothing waits in it.
    pub fn stays(&self) -> bool {
        self.runner.stays()
    }

    /// The command by which such an app listens.
    fn serves(&self) -> Option<&str> {
        let own = self.runner.all("stays").next().filter(|_| self.stays())?;
        own.split_once('.').map(|(_, command)| command)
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
        model.wanted = self.wanted(lir, app, &model);
        Ok(model)
    }

    /// Refuses what the app cannot have of its runtimes.
    pub fn takes(&self, lir: &Lir, facts: &Facts, app: &Manifest, model: &AppModel) -> Result<(), Vec<Diag>> {
        let runtimes: Vec<&Runtime> = self.all().collect();
        let doors: Vec<Door> = model.named().into_iter().map(Door::of).collect();
        let stays = self.stays() || model.waits.as_ref().is_some_and(|w| w.falls);
        let mut refused: Vec<Diag> = self.all().flat_map(|r| unsaid(r, app, model)).collect();
        refused.extend(doors::refused(&runtimes, stays, &doors));
        refused.extend(self.all().flat_map(|r| crate::paths::refused(r, app, model)));
        if let Some(waits) = &model.waits {
            refused.extend(self.takes_waits(lir, facts, app, waits));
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

    /// Whether a request does, which is told the reply.
    fn is_request(&self, trigger: &Note) -> bool {
        self.all().any(|r| r.library == trigger.library && r.list("paths").any(|name| name == trigger.name))
    }

    /// The commands of the app that have a reply, which a shell does not show, by their rules. Not one that a request
    /// calls too.
    pub fn unheard(&self, lir: &Lir, app: &Manifest) -> Vec<RuleId> {
        let replies = |r: &RuleId| {
            let rule = lir.rule(*r);
            let has = |is: &dyn Fn(&Note) -> bool| rule.triggers.iter().any(is);
            let runtimes: Vec<&Runtime> = self.all().collect();
            rule.result != LTy::Unit && has(&|n| is_command(&runtimes, n)) && !has(&|n| self.is_request(n))
        };
        let mut found: Vec<RuleId> = app.named_rules().filter(replies).collect();
        found.dedup();
        found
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

/// The rules that the app names and somebody at a shell calls.
fn commands<'m>(runtime: &Runtime, app: &Manifest, model: &'m AppModel) -> impl Iterator<Item = &'m Callable> {
    let trigger = runtime.get("commands");
    let is_command = move |n: &Note| n.library == runtime.library && Some(&*n.name) == trigger;
    let named = model.rules.iter().filter(|c| matches!(c.decl, Named::Rule(r) if app.names(r)));
    named.filter(move |c| c.triggers.iter().any(is_command))
}

/// A parameter that a shell has no words for.
fn unsaid(runtime: &Runtime, app: &Manifest, model: &AppModel) -> Vec<Diag> {
    let of = |c: &Callable| {
        let params = c.params.iter().filter(|p| !is_said(model, p));
        let refuse = |p: &ParamShape| {
            let shown = &model.types[p.ty].shown;
            let what = format!("the parameter `{}` of a command, a `{shown}`: a shell has no word for one", p.name);
            let refused = Diag::unsupported(c.info.span, what).with_decl(&c.info.qualified);
            way_out(model, p).into_iter().fold(refused, Diag::with_note)
        };
        params.map(refuse).collect::<Vec<_>>()
    };
    commands(runtime, app, model).flat_map(of).collect()
}

/// What a command takes in place of such a parameter.
fn way_out(model: &AppModel, p: &ParamShape) -> Option<String> {
    let shown = |t: TypeIndex| &model.types[t].shown;
    let parts = |t: TypeIndex| match &model.types[t].shape {
        Shape::Record { fields, .. } => {
            Some(fields.iter().map(|f| format!("{}: {}", f.name, shown(f.ty))).collect::<Vec<_>>().join(", "))
        }
        _ => None,
    };
    let of_each = |t: TypeIndex| {
        parts(t).map_or_else(String::new, |parts| format!(", with a parameter for each part: `{parts}`"))
    };
    let default = |value: &str| Some(format!("with a default it is a flag: `{}: {} = {value}`", p.name, shown(p.ty)));
    match &model.types[p.ty].shape {
        Shape::Option(of) if is_word(model, *of) => default("none"),
        Shape::Set(of) if is_word(model, *of) => default("Set()"),
        Shape::List(of) | Shape::Set(of) => {
            Some(format!("a rule that takes one of them is a call for each{}", of_each(*of)))
        }
        Shape::Record { .. } => parts(p.ty).map(|parts| format!("a parameter for each part has a word: `{parts}`")),
        Shape::Sum { .. } => Some("a rule for each variant, with a parameter for each part of it, has words".into()),
        _ => None,
    }
}

/// Whether a shell can say the parameter: one word, or a flag with one; a set is a flag that may stand again.
fn is_said(model: &AppModel, p: &ParamShape) -> bool {
    is_word(model, value_of(model, p))
}

/// The type of one word for the parameter: of a flag that may be left out or stand again that of its value.
fn value_of(model: &AppModel, p: &ParamShape) -> TypeIndex {
    match model.types[p.ty].shape {
        Shape::Option(of) | Shape::Set(of) if p.has_default => of,
        _ => p.ty,
    }
}

fn is_word(model: &AppModel, t: TypeIndex) -> bool {
    match &model.types[t].shape {
        Shape::Bool | Shape::Int | Shape::Text | Shape::Time | Shape::Word => true,
        Shape::Sum { variants, .. } => variants.iter().all(|v| v.fields.is_empty()),
        _ => false,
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

/// The libraries an app needs, each once, in this order: shape, notes, triggers of what it names, handlers, foreign
/// declarations. The last two are of the whole program, not of what the app reaches: a printed project holds all of it.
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
    let called = app.named_rules().map(|r| &lir.rule(r).triggers);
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

/// The libraries that have the name of one of the toolchain's and, for `lang`, another runtime.
pub fn stand_ins(lir: &Lir, lang: &str) -> Vec<StandIn> {
    // All that a build takes of it: `runtime.conf` says which files, and what it starts and links.
    let runtime = |from: &LibFrom, name: &str| -> Option<(String, Vec<_>)> {
        let real = Real::of(from, name, lang)?;
        let files = real.files().ok()?.into_iter().map(|f| (f.path, f.bytes, f.executable));
        Some((real.conf().ok()?, files.collect()))
    };
    let differs = |l: &&spec_lang_lir::Library| {
        let own = runtime(&LibFrom::Bundled, &l.name);
        l.from != LibFrom::Bundled && own.is_some() && runtime(&l.from, &l.name) != own
    };
    let all = lir.libraries.iter().filter(differs);
    all.map(|l| StandIn { name: l.name.clone(), from: l.from.path(&l.name) }).collect()
}

/// The libraries that a program uses, by name, and where each was found.
pub(crate) struct Places<'a>(Vec<(&'a str, &'a LibFrom)>);

impl<'a> Places<'a> {
    pub(crate) fn of(all: impl Iterator<Item = (&'a str, &'a LibFrom)>) -> Places<'a> {
        Places(all.collect())
    }
}

/// The runtime of a library: of one that `use` found, where it found it; of one that a runtime requires, beside those
/// that were found or in the toolchain.
fn find(places: &Places, library: &str, lang: &str) -> Option<Real> {
    if let Some((_, from)) = places.0.iter().find(|(name, _)| *name == library) {
        return Real::of(from, library, lang);
    }
    let beside = places.0.iter().filter_map(|(_, from)| match from {
        LibFrom::Dir(dir) => Some(LibFrom::Dir(dir.parent()?.join(library))),
        LibFrom::Bundled => None,
    });
    beside.chain([LibFrom::Bundled]).find_map(|from| Real::of(&from, library, lang))
}

/// The runtime of a library that the app needs.
pub(crate) fn runtime(places: &Places, app: &Manifest, library: &str, lang: &str) -> Result<Runtime, Diag> {
    let place = || format!("libs/{library}/real/{lang}/{CONF}");
    let none = || refuse(app, format!("library `{library}` has no runtime for {lang} ({})", place()));
    read(app, library, find(places, library, lang).ok_or_else(none)?)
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
