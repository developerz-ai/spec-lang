//! An app's manifest as Rust data: the app, its libraries' notes, its parameters and every rule it reaches, each
//! with its parameters' types and a call from plain data. A library's runtime (`crate::libs::<name>`) reads it, for any
//! program `P`; nothing here knows a library.

use super::data::{Data, Ty};
use super::program::Program;
use super::{Failure, Int, R};

#[derive(Debug)]
pub struct App<P: Program> {
    pub name: &'static str,
    /// The file that somebody starts: `book-shelf`.
    pub executable: &'static str,
    /// What the names of its environment variables begin with: `BOOK_SHELF`.
    pub variables: &'static str,
    pub qualified: &'static str,
    pub module: &'static str,
    pub target: Option<&'static str>,
    /// The library whose app shape it has.
    pub shape: Option<&'static str>,
    /// Its libraries' notes, in written order.
    pub notes: &'static [Note],
    /// `rules: [...]`, then the shape's parameters in the shape's order.
    pub params: &'static [AppParam],
    /// The rules the app reaches whose parameters and result are plain data.
    pub rules: &'static [Rule<P>],
    /// The `fn`s its parameters name, then every `fn` of one parameter of a foreign parameter's type.
    pub fns: &'static [Func<P>],
    /// Every foreign declaration of the program.
    pub externs: &'static [Extern],
    /// The states it stores between its runs, in world order.
    pub states: &'static [State],
    pub hidden: Hidden,
    /// Of a rule that somebody calls by words, by its whole name: what is said of a wrong one for a parameter, and of the right
    /// ones, `("price", "Price, such as 2.50EUR")`.
    pub wanted: &'static [(&'static str, &'static [(&'static str, &'static str)])],
    /// Operations of handlers read as values (`out.text`).
    pub reads: &'static [Read<P>],
    /// What the program has for whoever is refused so, made of the data of the error; none where it has nothing to say.
    pub sentence: fn(&Failure) -> Option<String>,
    /// For a library that answers whoever asks from outside.
    pub answers: Option<&'static Answers>,
    /// Those states of a world as data; and a world with them from data, `None` when the data is not of their types.
    pub world_data: fn(&P::World) -> Data,
    pub data_world: fn(P::World, &Data) -> Option<P::World>,
}

/// What has a label, itself or in a part of it: a library writes it into the store and nowhere else.
#[derive(Debug)]
pub struct Hidden {
    /// A state that it stores.
    pub world: bool,
    /// Of a rule or a `fn`, by its whole name: the parameters, and `reply` for what it gives.
    pub calls: &'static [(&'static str, &'static [&'static str])],
}

impl Hidden {
    /// What of this declaration has a label.
    pub fn of(&self, qualified: &str) -> &'static [&'static str] {
        self.calls.iter().find(|(called, _)| *called == qualified).map_or(&[][..], |(_, names)| names)
    }
}

/// A note or trigger: `@bin("todo")`, `cli("add")`, `tick(60Hz)`.
#[derive(Debug)]
pub struct Note {
    pub library: &'static str,
    pub name: &'static str,
    pub args: &'static [NoteArg],
}

#[derive(Debug)]
pub struct NoteArg {
    pub param: &'static str,
    pub value: NoteValue,
}

#[derive(Debug)]
pub enum NoteValue {
    Int(Int),
    Text(&'static str),
    Quantity(Int, &'static str),
    Variant(&'static str, &'static [NoteArg]),
}

impl Note {
    pub fn arg(&self, param: &str) -> Option<&NoteValue> {
        self.args.iter().find(|a| a.param == param).map(|a| &a.value)
    }

    pub fn text(&self, param: &str) -> Option<&'static str> {
        match self.arg(param) {
            Some(NoteValue::Text(t)) => Some(t),
            _ => None,
        }
    }
}

#[derive(Debug)]
pub struct AppParam {
    pub name: &'static str,
    pub decls: &'static [Decl],
}

/// A declaration an app parameter names: an index into `App::rules` or `App::fns`.
#[derive(Clone, Copy, Debug)]
pub enum Decl {
    Rule(usize),
    Fn(usize),
}

#[derive(Debug)]
pub struct Param {
    pub name: &'static str,
    pub ty: &'static Ty,
    pub has_default: bool,
}

/// What somebody outside can be told of an app. Each schema is a JSON Schema, written, of what a store writes.
#[derive(Debug)]
pub struct Answers {
    /// The errors that a call can end with and that say more than their name.
    pub errors: &'static [ErrorInfo],
    /// What the app names.
    pub calls: &'static [Asked],
    /// One object of those that others refer to, `#/components/schemas/Order`.
    pub schemas: &'static str,
}

#[derive(Debug)]
pub struct ErrorInfo {
    pub name: &'static str,
    /// The constant `status` of the kind that declares it.
    pub status: Option<Int>,
    /// What `fail` gives it, in order, and the schema of an object with that.
    pub fields: &'static [(&'static str, &'static Ty)],
    pub schema: &'static str,
    /// `App::sentence` may have one for it.
    pub says: bool,
    /// The values of a failure of this name, `None` for one of another error.
    pub data: fn(&Failure) -> Option<Vec<Data>>,
}

/// A rule or a `fn` for whoever may call it.
#[derive(Debug)]
pub struct Asked {
    pub qualified: &'static str,
    /// The names of the errors that a call can end with.
    pub fails: &'static [&'static str],
    /// The schemas of its parameters and of what it gives.
    pub params: &'static [&'static str],
    pub result: &'static str,
}

#[derive(Debug)]
pub struct Rule<P> {
    pub name: &'static str,
    pub qualified: &'static str,
    /// `@why`.
    pub why: Option<&'static str>,
    pub params: &'static [Param],
    pub result: &'static Ty,
    pub triggers: &'static [Note],
    /// `@uses` as written.
    pub uses: &'static [&'static str],
    /// Whether a call can write a state, itself or through what it calls.
    pub writes: bool,
    /// One atomic step from outside: arguments in parameter order, `None` for a default.
    pub call: fn(&mut P, &[Option<&Data>]) -> R<Data>,
}

/// `foreign c "raylib#DrawCube"`.
#[derive(Debug)]
pub struct Extern {
    pub library: &'static str,
    pub symbol: &'static str,
    pub params: &'static [Param],
}

#[derive(Debug)]
pub struct Func<P> {
    pub name: &'static str,
    pub qualified: &'static str,
    /// `@why`.
    pub why: Option<&'static str>,
    pub params: &'static [Param],
    pub result: &'static Ty,
    /// How somebody outside asks it.
    pub triggers: &'static [Note],
    pub call: fn(&mut P, &[Option<&Data>]) -> R<Data>,
}

#[derive(Debug)]
pub struct State {
    /// Its name in a store.
    pub key: &'static str,
    pub qualified: &'static str,
    pub ty: &'static Ty,
}

#[derive(Debug)]
pub struct Read<P> {
    pub library: &'static str,
    pub handler: &'static str,
    pub op: &'static str,
    pub read: fn(&mut P) -> R<Data>,
}

impl<P: Program> App<P> {
    /// The first note of this name.
    pub fn note(&self, name: &str) -> Option<&Note> {
        self.notes.iter().find(|n| n.name == name)
    }

    /// The declarations an app parameter names.
    pub fn param(&self, name: &str) -> &'static [Decl] {
        self.params.iter().find(|p| p.name == name).map_or(&[], |p| p.decls)
    }

    /// A handler's read operation (`out.text`).
    pub fn read(&self, handler: &str, op: &str) -> Option<&Read<P>> {
        self.reads.iter().find(|r| r.handler == handler && r.op == op)
    }
}

/// An argument of a call as its parameter's Rust type: a missing required one stops.
pub fn arg<T: super::data::AsData>(args: &[Option<&Data>], at: usize, name: &str) -> R<T> {
    match args.get(at).copied().flatten() {
        Some(d) => T::from_data(d)
            .ok_or_else(|| super::stop("E-TYPE-MISMATCH", format!("argument `{name}` is not of its type"))),
        None => Err(super::stop("E-TYPE-ARITY", format!("missing argument `{name}`"))),
    }
}

/// An argument of a parameter with a default: `None` takes the default.
pub fn arg_or_default<T: super::data::AsData>(args: &[Option<&Data>], at: usize, name: &str) -> R<Option<T>> {
    match args.get(at).copied().flatten() {
        Some(d) => T::from_data(d)
            .map(Some)
            .ok_or_else(|| super::stop("E-TYPE-MISMATCH", format!("argument `{name}` is not of its type"))),
        None => Ok(None),
    }
}
