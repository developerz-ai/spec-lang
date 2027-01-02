//! Commands from the manifest: each rule with `@on(cli("name"))`, its parameters derived as the `cli` card says
//! (a parameter without a default is positional; `Bool` a switch; `Option[T]` a flag taking a value once; a
//! `Set[T]` with a default a repeatable flag; any other default a flag taking a value once), help, and parsing in
//! the order of the todo POC's contract, section 2.

use crate::rt::app::{App, Decl, Rule};
use crate::rt::data::{Data, Shape, Ty};
use crate::rt::int;
use crate::rt::program::Program;
use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Positional,
    Switch,
    /// A value, at most once; `wrap` when the parameter is an `Option` (the value is `Some`).
    Single {
        wrap: bool,
    },
    /// A value, repeatable; repeats collapse.
    Repeat,
}

#[derive(Debug)]
pub struct Arg {
    pub name: &'static str,
    pub kind: Kind,
    /// The type of one value given on the command line.
    pub ty: &'static Ty,
    /// What a word that is none is told: `Price, such as 2.50EUR`.
    pub wanted: &'static str,
}

#[derive(Debug)]
pub struct Command<P: 'static> {
    pub name: &'static str,
    pub rule: &'static Rule<P>,
    /// One per parameter of the rule, in order.
    pub args: Vec<Arg>,
    /// A parameter has a label, so a word that is wrong is told by its place: it may be the value of that one.
    pub hides: bool,
}

/// Every command, in the order the app names its rules.
pub fn commands<P: Program>(app: &'static App<P>) -> Vec<Command<P>> {
    let mut out = Vec::new();
    for d in app.param("rules") {
        let Decl::Rule(i) = d else { continue };
        let Some(rule) = app.rules.get(*i) else { continue };
        let Some(name) = rule.triggers.iter().find(|t| t.name == "cli").and_then(|t| t.text("command")) else {
            continue;
        };
        let wanted =
            app.wanted.iter().find(|(called, _)| *called == rule.qualified).map_or(&[][..], |(_, words)| words);
        let args = rule
            .params
            .iter()
            .map(|p| {
                let (kind, ty) = match (&p.ty.shape, p.has_default) {
                    (_, false) => (Kind::Positional, p.ty),
                    (Shape::Bool, true) => (Kind::Switch, p.ty),
                    (Shape::Option(t), true) => (Kind::Single { wrap: true }, *t),
                    (Shape::Set(t), true) => (Kind::Repeat, *t),
                    (_, true) => (Kind::Single { wrap: false }, p.ty),
                };
                let wanted = wanted.iter().find(|(name, _)| *name == p.name).map_or(ty.name, |(_, words)| words);
                Arg { name: p.name, kind, ty, wanted }
            })
            .collect();
        let hides = app.hidden.of(rule.qualified).iter().any(|name| rule.params.iter().any(|p| p.name == *name));
        out.push(Command { name, rule, args, hides });
    }
    out
}

/// Each variant of a sum without data with its word: its name in lower case, or the name itself where two are the same in
/// lower case. Of any other type none.
fn words(ty: &Ty) -> Vec<(&'static str, String)> {
    let Shape::Sum(variants) = &ty.shape else { return Vec::new() };
    if variants.iter().any(|(_, fields)| !fields.is_empty()) {
        return Vec::new();
    }
    let mut spelt: BTreeMap<String, usize> = BTreeMap::new();
    for (n, _) in *variants {
        *spelt.entry(n.to_lowercase()).or_default() += 1;
    }
    let word = |n: &str| Some(n.to_lowercase()).filter(|low| spelt[low] == 1).unwrap_or_else(|| n.to_string());
    variants.iter().map(|(n, _)| (*n, word(n))).collect()
}

/// A value's placeholder in help: the words of a sum without data that are of the type, else its name in lower case.
fn placeholder(ty: &'static Ty) -> String {
    let words: Vec<String> = words(ty).into_iter().map(|(_, word)| word).filter(|w| value(ty, w).is_some()).collect();
    if words.is_empty() { format!("<{}>", ty.name.to_lowercase()) } else { words.join("|") }
}

/// The help text: one line per command; `own` are the commands that no rule of the program is.
pub fn help<P>(bin: &str, commands: &[Command<P>], own: &[&str]) -> String {
    let mut s = format!("usage: {bin} <command> [args]\n\ncommands:\n");
    for c in commands {
        s.push_str("  ");
        s.push_str(c.name);
        for a in &c.args {
            match a.kind {
                Kind::Positional => s.push_str(&format!(" <{}>", a.name)),
                Kind::Switch => s.push_str(&format!(" [--{}]", a.name)),
                Kind::Single { .. } => s.push_str(&format!(" [--{} {}]", a.name, placeholder(a.ty))),
                Kind::Repeat => s.push_str(&format!(" [--{} {}]...", a.name, placeholder(a.ty))),
            }
        }
        s.push('\n');
    }
    own.iter().for_each(|name| s.push_str(&format!("  {name}\n")));
    s
}

/// One word as a value of `ty`, its claim checked: `Int` from digits, `Text` as given, `Bool` as `true`/`false`, a `Time`,
/// a `Date` and a `Url` as in a literal, a sum without data by a variant's name or its word.
pub fn value(ty: &'static Ty, word: &str) -> Option<Data> {
    let d = match &ty.shape {
        Shape::Int => Data::Int(int::read(word)?),
        Shape::Text => Data::Text(word.to_string()),
        Shape::Time(read) => read(word)?,
        Shape::Bool => match word {
            "true" => Data::Bool(true),
            "false" => Data::Bool(false),
            _ => return None,
        },
        Shape::Sum(_) => {
            let words = words(ty);
            let named = words.iter().find(|(n, _)| *n == word);
            Data::Variant(named.or_else(|| words.iter().find(|(_, w)| w == word))?.0, Vec::new())
        }
        _ => return None,
    };
    (ty.admits)(&d).then_some(d)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Usage {
    NotUnicode(usize),
    UnknownCommand(String),
    /// The first argument is one: told so where a parameter of some command has a label.
    NoCommand,
    UnknownFlag(String),
    /// Their places among the arguments, the command being the first.
    UnknownFlagAt(usize),
    UnexpectedAt(usize),
    GivenTwice(String),
    NeedsValue(String),
    FlagNotA(String, &'static str),
    Unexpected(String),
    PositionalNotA(String, &'static str),
    Missing(String),
}

impl fmt::Display for Usage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Usage::NotUnicode(i) => write!(f, "argument {i}: not UTF-8"),
            Usage::UnknownCommand(c) => write!(f, "unknown command \"{c}\""),
            Usage::NoCommand => write!(f, "argument 1: unknown command"),
            Usage::UnknownFlag(a) => write!(f, "unknown flag {a}"),
            Usage::UnknownFlagAt(i) => write!(f, "argument {i}: unknown flag"),
            Usage::UnexpectedAt(i) => write!(f, "argument {i}: unexpected"),
            Usage::GivenTwice(n) => write!(f, "--{n} given twice"),
            Usage::NeedsValue(n) => write!(f, "--{n} needs a value"),
            Usage::FlagNotA(n, t) => write!(f, "--{n}: not a {t}"),
            Usage::Unexpected(a) => write!(f, "unexpected argument \"{a}\""),
            Usage::PositionalNotA(n, t) => write!(f, "<{n}>: not a {t}"),
            Usage::Missing(n) => write!(f, "missing <{n}>"),
        }
    }
}

#[derive(Debug)]
pub enum Invocation<'c, P: 'static> {
    NoArguments,
    Help,
    /// The command and one argument per parameter, `None` for its default.
    Run(&'c Command<P>, Vec<Option<Data>>),
}

/// Steps 1 to 5 of the contract; the first problem met is the one reported.
pub fn parse<P>(arguments: Vec<OsString>, commands: &[Command<P>]) -> Result<Invocation<'_, P>, Usage> {
    if arguments.is_empty() {
        return Ok(Invocation::NoArguments);
    }
    if arguments.iter().take_while(|a| a.as_os_str() != OsStr::new("--")).any(|a| a == "--help" || a == "-h") {
        return Ok(Invocation::Help);
    }
    let mut words = Vec::with_capacity(arguments.len());
    for (i, a) in arguments.into_iter().enumerate() {
        words.push(a.into_string().map_err(|_| Usage::NotUnicode(i + 1))?);
    }
    let mut words = words.into_iter().zip(1..);
    let Some((name, _)) = words.next() else { return Ok(Invocation::NoArguments) };
    let Some(command) = commands.iter().find(|c| c.name == name) else {
        // Whoever leaves the command out says a value first.
        return Err(if commands.iter().any(|c| c.hides) { Usage::NoCommand } else { Usage::UnknownCommand(name) });
    };
    let mut values: Vec<Option<Data>> = vec![None; command.args.len()];
    let mut repeats: Vec<Vec<Data>> = vec![Vec::new(); command.args.len()];
    let mut seen = vec![false; command.args.len()];
    let mut positionals = command.args.iter().enumerate().filter(|(_, a)| a.kind == Kind::Positional);
    let mut flags_ended = false;
    while let Some((word, at)) = words.next() {
        if !flags_ended && word == "--" {
            flags_ended = true;
            continue;
        }
        let flag = if flags_ended { None } else { word.strip_prefix("--") };
        let Some(flag) = flag else {
            let Some((i, a)) = positionals.next() else {
                return Err(if command.hides { Usage::UnexpectedAt(at) } else { Usage::Unexpected(word) });
            };
            let v = value(a.ty, &word).ok_or_else(|| Usage::PositionalNotA(a.name.into(), a.wanted))?;
            values[i] = Some(v);
            continue;
        };
        let Some((i, a)) = command.args.iter().enumerate().find(|(_, a)| a.kind != Kind::Positional && a.name == flag)
        else {
            return Err(if command.hides { Usage::UnknownFlagAt(at) } else { Usage::UnknownFlag(word) });
        };
        if a.kind == Kind::Switch {
            if seen[i] {
                return Err(Usage::GivenTwice(a.name.into()));
            }
            seen[i] = true;
            values[i] = Some(Data::Bool(true));
            continue;
        }
        // The next argument is the value, whatever it is.
        let (given, _) = words.next().ok_or_else(|| Usage::NeedsValue(a.name.into()))?;
        if a.kind != Kind::Repeat && seen[i] {
            return Err(Usage::GivenTwice(a.name.into()));
        }
        seen[i] = true;
        let v = value(a.ty, &given).ok_or_else(|| Usage::FlagNotA(a.name.into(), a.wanted))?;
        match a.kind {
            Kind::Single { wrap: true } => values[i] = Some(Data::Some(Box::new(v))),
            Kind::Repeat => {
                if !repeats[i].contains(&v) {
                    repeats[i].push(v);
                }
            }
            _ => values[i] = Some(v),
        }
    }
    if let Some((_, missing)) = positionals.next() {
        return Err(Usage::Missing(missing.name.into()));
    }
    for (i, mut r) in repeats.into_iter().enumerate() {
        if seen[i] && command.args[i].kind == Kind::Repeat {
            r.sort_by(|a, b| order(command.args[i].ty, a, b));
            values[i] = Some(Data::Set(r));
        }
    }
    Ok(Invocation::Run(command, values))
}

/// The order of a set's items, of what a word can be: numbers by value, text by code point, a sum as it is declared.
fn order(ty: &Ty, a: &Data, b: &Data) -> std::cmp::Ordering {
    let place = |d: &Data| match (d, &ty.shape) {
        (Data::Variant(name, _), Shape::Sum(variants)) => variants.iter().position(|(n, _)| n == name),
        _ => None,
    };
    match (a, b) {
        (Data::Int(x), Data::Int(y)) | (Data::Time(x), Data::Time(y)) => x.cmp(y),
        (Data::Bool(x), Data::Bool(y)) => x.cmp(y),
        (Data::Text(x), Data::Text(y)) => x.cmp(y),
        _ => place(a).cmp(&place(b)),
    }
}
