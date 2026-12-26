//! `run`: calls and questions, tried in the interpreter from the initial world on, and what each answers and changes. It
//! is a look at the program, and no way to put it to work: nothing is kept, and the next look begins where this one did.

mod typed;
mod words;

use crate::reply::{Diagnostics, Reply};
use crate::{Loaded, Overlay, Project, Stopped, called};
use spec_lang_diag::Diag;
use spec_lang_ir::{DeclRef, ModuleId, Program};
use spec_lang_syntax::SourceMap;
use spec_lang_testing::Config;
use spec_lang_wire::{Json, Object};
use std::borrow::Borrow;
use typed::Typed;
use words::{call, split};

/// What a statement begins with that is no call and no question.
const BEGINS: [&str; 9] = ["let", "var", "assert", "if", "for", "while", "match", "return", "fail"];

/// Statements to run, and the module whose names they are read with, when their words say one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// As a test has them.
    pub text: String,
    pub module: Option<String>,
    /// How many they are.
    pub statements: usize,
}

/// One statement, and what came of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Did {
    pub text: String,
    pub answer: Option<String>,
    /// What the program says to whoever is refused so.
    pub why: Option<String>,
    pub changed: Vec<String>,
    /// The same as a step of a test that asks for this answer.
    pub step: String,
}

#[derive(Debug)]
pub struct Ran {
    /// The module whose names the statements were read with.
    pub module: String,
    pub did: Vec<Did>,
    /// Why the next one did not end.
    pub stopped: Option<Diag>,
    pub sources: SourceMap,
}

/// Why nothing ran.
#[derive(Debug)]
pub enum NotRun {
    /// The words name nothing that can be called.
    Asked(String),
    /// The statements are wrong: diagnostics about them, and them as a file.
    Typed(Vec<Diag>, SourceMap),
    Program(Box<Stopped>),
}

/// What somebody typed as statements. `buy ana`, a name and arguments as a shell gives them, is `buy(Ana);`; anything
/// else is read as a test has it, `buy(Ana); cards`. `module` says whose names they are.
pub fn read(project: &Project, words: &[&str], module: Option<&str>) -> Result<Line, NotRun> {
    let typed = &words.join(" ");
    let split = if words.len() == 1 { split(typed) } else { words.iter().map(|w| w.to_string()).collect() };
    let words: Vec<&str> = split.iter().map(String::as_str).collect();
    let program = || project.check(&Overlay::new()).map_err(|s| NotRun::Program(Box::new(s)));
    let (text, module) = match words.split_first() {
        None => return Err(NotRun::Asked("say what to run: `buy ana`, or `buy(Ana); cards`".into())),
        Some((name, args)) if is_name(name) && !BEGINS.contains(name) => {
            let loaded = program()?;
            let p = &loaded.program.prog;
            let whole = module.map_or(name.to_string(), |m| format!("{m}.{name}"));
            match called::decl(p, &whole) {
                Ok(d) if is_called(d) || args.is_empty() || Typed::read(typed).is_err() => {
                    let (text, own) = call(p, d, args).map_err(NotRun::Asked)?;
                    (text, Some(p.module(own).name.clone()))
                }
                Err(why) if args.is_empty() || Typed::read(typed).is_err() => return Err(NotRun::Asked(why)),
                _ => (typed.to_string(), module.map(str::to_string)),
            }
        }
        Some(_) => (typed.to_string(), module.map(str::to_string)),
    };
    let typed = Typed::read(&text)?;
    let end = if typed.text.ends_with([';', '}']) { "" } else { ";" };
    Ok(Line { text: typed.text.clone() + end, module, statements: typed.stmts.len() })
}

/// Run the lines, one behind the other.
pub fn run(project: &Project, lines: &[Line], config: Config) -> Result<Ran, NotRun> {
    let loaded = project.check(&Overlay::new()).map_err(|s| NotRun::Program(Box::new(s)))?;
    let p = &loaded.program.prog;
    let typed = Typed::read(&lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n"))?;
    let mut modules: Vec<&String> = lines.iter().filter_map(|l| l.module.as_ref()).collect();
    modules.dedup();
    let module = match modules.as_slice() {
        [] => typed.module(p),
        [one] => module_of(p, one),
        [one, other, ..] => Err(format!("the first is of the module {one}, a later one of {other}: run them apart")),
    };
    let module = module.map_err(NotRun::Asked)?;
    typed.without(p, p.module(module))?.run(project, &loaded, module, config)
}

/// Behind its name stand arguments, and no `==`.
fn is_called(d: DeclRef) -> bool {
    matches!(d, DeclRef::Rule(_) | DeclRef::Fn(_) | DeclRef::App(_))
}

fn is_name(word: &str) -> bool {
    !word.is_empty() && word.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.') && !word.ends_with('.')
}

fn module_of(p: &Program, name: &str) -> Result<ModuleId, String> {
    let found = called::modules(p, name);
    let only = found.iter().next().copied().filter(|_| found.len() == 1);
    only.ok_or_else(|| format!("`{name}` is no module of the program"))
}

impl Ran {
    pub fn reply(&self, loaded: &Loaded<impl Borrow<Program>>) -> Reply {
        let did = |d: &Did| {
            let head = Object::new().set("ran", &d.text).set_opt("answer", d.answer.as_ref());
            head.set_opt("why", d.why.as_ref()).set("changed", &d.changed)
        };
        let result = Object::new().set("module", &self.module).set("did", self.did.iter().map(did).collect::<Json>());
        let diagnostics = Diagnostics::of(self.stopped.as_slice(), &self.sources);
        Reply::about(loaded, "run", self.stopped.is_none(), result, diagnostics)
    }
}
