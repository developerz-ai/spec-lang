//! C++ names for spec-lang names: identifiers that are not keywords, a namespace and a path per module, and one
//! name per declaration, different from every other where it stands.

use spec_lang_emit::marks::is_mark;
use spec_lang_emit::names::{Unique, distinct, snake, state_names};
use spec_lang_ir::{HandlerId, ModuleId};
use spec_lang_lir::program::StateRole;
use spec_lang_lir::{Body, Field, Info, Lir, Pretend, TypeDecl, TypeDef};
use std::collections::{BTreeMap, HashSet};
use std::sync::LazyLock;

/// Words a generated identifier may not be: C++ keywords, and the names the printer itself uses.
const RESERVED: &[&str] = &[
    "alignas",
    "alignof",
    "and",
    "and_eq",
    "asm",
    "auto",
    "bitand",
    "bitor",
    "bool",
    "break",
    "case",
    "catch",
    "char",
    "char8_t",
    "char16_t",
    "char32_t",
    "class",
    "compl",
    "concept",
    "const",
    "consteval",
    "constexpr",
    "constinit",
    "const_cast",
    "continue",
    "co_await",
    "co_return",
    "co_yield",
    "decltype",
    "default",
    "delete",
    "do",
    "double",
    "dynamic_cast",
    "else",
    "enum",
    "explicit",
    "export",
    "extern",
    "false",
    "float",
    "for",
    "friend",
    "goto",
    "if",
    "inline",
    "int",
    "long",
    "mutable",
    "namespace",
    "slg_program",
    "new",
    "noexcept",
    "not",
    "not_eq",
    "nullptr",
    "operator",
    "or",
    "or_eq",
    "private",
    "protected",
    "public",
    "register",
    "reinterpret_cast",
    "requires",
    "return",
    "short",
    "signed",
    "sizeof",
    "static",
    "static_assert",
    "static_cast",
    "struct",
    "switch",
    "template",
    "this",
    "thread_local",
    "throw",
    "true",
    "try",
    "typedef",
    "typeid",
    "typename",
    "union",
    "unsigned",
    "using",
    "virtual",
    "void",
    "volatile",
    "wchar_t",
    "while",
    "xor",
    "xor_eq",
    "assert",
    "ctx",
    "rt",
    "std",
    "program",
    "foreign",
    "lib",
    "main",
    "value",
    "alt",
    "show",
    "valid",
];

/// The macros of the headers that a printed project includes: the preprocessor knows no namespaces and replaces them
/// wherever they stand, `SIGTERM` as a variant and `offsetof` as a rule. Listed by `g++ -std=c++23 -dM -E` (16, glibc)
/// over every `#include <..>` of the runtimes, without those that begin with `_`.
static MACROS: LazyLock<HashSet<&str>> = LazyLock::new(|| include_str!("macros.txt").lines().collect());

/// A name as a C++ identifier: itself, or with `_` after it when C++ or the printer owns the word. A name the lowering
/// made starts with `$`, which only some compilers take. `_1` has no letter, and is `x1_`.
pub fn ident(name: &str) -> String {
    let name = name.trim_start_matches('$');
    if RESERVED.contains(&name)
        || MACROS.contains(name)
        || name.is_empty()
        || name.contains("__")
        || name.starts_with('_')
    {
        let bare = name.trim_start_matches('_').replace("__", "_");
        format!("{}{bare}_", if bare.starts_with(char::is_alphabetic) { "" } else { "x" })
    } else {
        name.to_string()
    }
}

/// Every module's namespace sits inside this one: a module may be called
/// `access` or `time`, and the C library declares those at global scope.
const ROOT: &str = "slg_program";

/// `todo.board` as `slg_program::todo::board`.
pub fn namespace(module: &str) -> String {
    std::iter::once(ROOT.to_string()).chain(module.split('.').map(ident)).collect::<Vec<_>>().join("::")
}

/// `todo.board` as `todo/board`.
pub fn path(module: &str) -> String {
    module.split('.').map(ident).collect::<Vec<_>>().join("/")
}

/// The macro that guards a printed header: of `todo/board.hpp` it is `SLG_todo_board_HPP`. An underscore of a name is
/// `_0`, for `a.b` and `a_b` are two modules, and so are `shop` and `Shop`; no part of a path begins with a digit.
pub fn guard(header: &str) -> String {
    format!("SLG_{}_HPP", header.trim_end_matches(".hpp").replace('_', "_0").replace('/', "_"))
}

/// `todo.board.add` as `todo_board_add`.
fn flat(qualified: &str) -> String {
    let words = qualified.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|word| !word.is_empty());
    ident(&words.collect::<Vec<_>>().join("_"))
}

/// The C++ name of every declaration and every part of one. A name C++ or the printer owns gets `_` after it, and a
/// program may have declared that one too: so every place where names meet has its own [`Unique`].
#[derive(Debug)]
pub struct Names {
    pub types: Vec<String>,
    pub consts: Vec<String>,
    pub fns: Vec<String>,
    pub rules: Vec<String>,
    /// Per alias with a check: the function that is it. An alias is no type of its own, so `valid` cannot find it.
    pub valid: Vec<String>,
    /// Per type, per variant (one entry for a record): each field.
    pub fields: Vec<Vec<Vec<String>>>,
    /// Per sum: each variant.
    pub variants: Vec<Vec<String>>,
    /// Per sum: the function that reads a field some variants have, by the field's own name.
    pub accessors: Vec<BTreeMap<String, String>>,
    /// Per state: its field in `program::World`.
    pub states: Vec<String>,
    /// Per rule: its number in `program::rule`.
    pub rule_numbers: Vec<String>,
    /// Per test: the end of the names of its functions.
    pub tests: Vec<String>,
    pub handlers: Vec<HandlerNames>,
    pub foreign: Foreign,
    /// Per module: the names its namespace has.
    spaces: Vec<Unique>,
}

/// The names around one handler.
#[derive(Debug)]
pub struct HandlerNames {
    pub class: String,
    /// In `program::Machine`.
    pub field: String,
    pub ops: Vec<String>,
    /// Those that may answer for it, as [`Lir::answers`] gives them.
    pub pretends: Vec<PretendNames>,
}

/// A pretend: its class, and the members with what it was told and with its state.
#[derive(Debug)]
pub struct PretendNames {
    pub class: String,
    pub told: Vec<String>,
    pub state: Vec<String>,
    /// Of each record among these, by its number, what it began with.
    pub first: Vec<(usize, String)>,
}

/// What `program::Machine` has beside the handlers.
const MACHINE: &[&str] = &[
    "assign",
    "atomic",
    "between",
    "erase",
    "insert",
    "insert_at",
    "kernel",
    "push",
    "put",
    "remove_at",
    "take_over",
    "use",
    "world",
];
/// And in a program in which something waits: the members of `rt::Waiting` and `rt::Tasks`.
const WAITING: &[&str] = &[
    "advance",
    "answer",
    "asked",
    "at",
    "begin",
    "call",
    "called",
    "comes_due",
    "commit",
    "committed",
    "conflict",
    "counters",
    "deliver",
    "direct",
    "do_first",
    "drain",
    "drop",
    "due",
    "duplicate",
    "fall",
    "fire",
    "forget",
    "go_on",
    "happened",
    "here",
    "inlined",
    "inside",
    "lane",
    "may_step",
    "now",
    "passed",
    "passing",
    "perform",
    "pick",
    "ready",
    "run",
    "seed",
    "seed_world",
    "send",
    "set_counters",
    "set_now",
    "set_time",
    "settle",
    "stand",
    "start",
    "take",
    "task",
    "what_is_due",
];

impl Names {
    pub fn of(lir: &Lir) -> Names {
        let mut names = Names {
            types: vec![String::new(); lir.types.len()],
            consts: vec![String::new(); lir.consts.len()],
            fns: vec![String::new(); lir.fns.len()],
            rules: vec![String::new(); lir.rules.len()],
            valid: vec![String::new(); lir.types.len()],
            fields: Vec::new(),
            variants: Vec::new(),
            accessors: Vec::new(),
            states: state_names(lir, "", |n| {
                // The ledger of a type is called `live(shop.Slot)`.
                let name = flat(n);
                // What the runtime adds to a world.
                if name == "moment" { name + "_" } else { name }
            }),
            rule_numbers: numbered(lir.rules.iter().map(|r| &r.info)),
            tests: numbered(lir.tests.iter().map(|t| &t.info)),
            handlers: handlers(lir),
            foreign: Foreign::of(lir),
            spaces: Vec::new(),
        };
        for m in &lir.modules {
            names.module(lir, m);
        }
        for (d, own) in lir.types.iter().zip(&names.types) {
            let mut parts = Unique::new("");
            // A struct's member cannot have the struct's name.
            parts.reserve(own.as_str());
            let (fields, variants, accessors) = match &d.def {
                TypeDef::Record { fields } => (vec![fields_of(fields)], Vec::new(), BTreeMap::new()),
                TypeDef::Sum { variants } => {
                    let own = variants.iter().map(|v| parts.take(&ident(&v.name))).collect();
                    let mut accessors = BTreeMap::new();
                    for f in variants.iter().flat_map(|v| &v.fields) {
                        accessors.entry(f.name.clone()).or_insert_with(|| parts.take(&ident(&f.name)));
                    }
                    (variants.iter().map(|v| fields_of(&v.fields)).collect(), own, accessors)
                }
                TypeDef::Alias { .. } | TypeDef::RuleSet { .. } | TypeDef::Template => Default::default(),
            };
            names.fields.push(fields);
            names.variants.push(variants);
            names.accessors.push(accessors);
        }
        // What is in a value of a view is named by the type that the value has.
        for (i, of) in (0..).zip(&lir.types).filter_map(|(i, d)| Some((i, d.view_of?.index()))) {
            names.fields[i] = names.fields[of].clone();
            names.variants[i] = names.variants[of].clone();
        }
        names
    }

    /// Everything a module declares is in one namespace, with the namespaces of the modules under it.
    fn module(&mut self, lir: &Lir, m: &spec_lang_lir::Module) {
        let under: Vec<String> = lir
            .modules
            .iter()
            .filter_map(|o| Some(ident(o.name.strip_prefix(&m.name)?.strip_prefix('.')?.split('.').next()?)))
            .collect();
        let types = self.types.iter_mut().zip(&lir.types).filter(|(_, d)| !d.builtin).map(|(n, d)| (n, &d.info));
        let consts = self.consts.iter_mut().zip(lir.consts.iter().map(|d| &d.info));
        let fns = self.fns.iter_mut().zip(lir.fns.iter().map(|d| &d.info));
        let rules = self.rules.iter_mut().zip(lir.rules.iter().map(|d| &d.info));
        let mut slots: Vec<(&mut String, &Info)> =
            types.chain(consts).chain(fns).chain(rules).filter(|(_, i)| i.module == m.id).collect();
        let spelled = distinct(slots.iter().map(|(_, i)| *i), "", |n| {
            let name = flat(n);
            if under.contains(&name) { name + "_" } else { name }
        });
        let mut all = Unique::new("");
        under.iter().chain(&spelled).for_each(|n| all.reserve(n.as_str()));
        slots.iter_mut().zip(spelled).for_each(|((slot, _), name)| **slot = name);
        for ((name, own), d) in self.valid.iter_mut().zip(&self.types).zip(&lir.types) {
            if d.info.module == m.id && is_another_name(d) {
                *name = all.take(&format!("valid_{}", snake(own)));
            }
        }
        self.spaces.push(all);
    }

    /// A name for a function of the printer's own in the namespace of a module.
    pub fn helper(&mut self, m: ModuleId, name: &str) -> String {
        self.spaces[m.index()].take(&ident(&snake(name)))
    }
}

/// Whether C++ has no type of its own for it: an alias, and a view, which has the values of another and asks more of them.
pub fn is_another_name(d: &TypeDecl) -> bool {
    matches!(d.def, TypeDef::Alias { .. }) || d.view_of.is_some()
}

/// Qualified names as one word each: `a.b_c` and `a.b.c` are two.
fn numbered<'a>(infos: impl Iterator<Item = &'a Info>) -> Vec<String> {
    let mut all = Unique::new("_");
    infos.map(|i| all.take(&flat(&i.qualified))).collect()
}

fn fields_of(fields: &[Field]) -> Vec<String> {
    different(fields.iter().map(|f| f.name.as_str()))
}

/// Names that stand together: the fields of a record, the parameters of a declaration.
pub fn different<'a>(names: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut all = Unique::new("");
    names.map(|n| all.take(&ident(n))).collect()
}

fn handlers(lir: &Lir) -> Vec<HandlerNames> {
    let mut classes = Unique::new("");
    let kernel = lir.states.iter().any(|s| s.role == StateRole::Kernel);
    ["World", "Machine", "rule"].into_iter().chain(kernel.then_some("Kernel")).for_each(|n| classes.reserve(n));
    let mut fields = Unique::new("");
    let waiting = if kernel { WAITING } else { &[] };
    MACHINE.iter().chain(waiting).for_each(|n| fields.reserve(*n));
    lir.handlers
        .iter()
        .enumerate()
        .map(|(i, h)| {
            let mut letters = h.name.chars();
            let class: String = letters.next().into_iter().flat_map(char::to_uppercase).chain(letters).collect();
            let class = classes.take(&ident(&class));
            let answers = lir.answers(HandlerId(i as u32));
            let theirs: Vec<String> = answers.iter().map(|p| classes.take(&ident(&p.name))).collect();
            let mut members = Unique::new("");
            theirs
                .iter()
                .map(String::as_str)
                .chain([class.as_str(), "clone", "goes_on", "same"])
                .for_each(|n| members.reserve(n));
            let ops = h.ops.iter().map(|o| members.take(&ident(&o.name))).collect();
            let of = |(p, class): (&&Pretend, String)| {
                let mut members = members.clone();
                ["next", "other", "that"].into_iter().for_each(|n| members.reserve(n));
                let state = p.state.iter().map(|s| members.take(&ident(&s.name))).collect();
                let records = p.state.iter().zip(&p.records).enumerate().filter(|(_, (_, is_record))| **is_record);
                let first =
                    records.map(|(i, (s, _))| (i, members.take(&format!("{}_at_first", ident(&s.name))))).collect();
                // A parameter of the constructor has the name itself.
                let told = p.config.iter().map(|c| members.take(&format!("{}_", ident(&c.name)))).collect();
                PretendNames { class, told, state, first }
            };
            let pretends = answers.iter().zip(theirs).map(of).collect();
            HandlerNames { class, field: fields.take(&ident(&h.name)), ops, pretends }
        })
        .collect()
}

/// The names of foreign declarations. A library and a symbol can be more than a C++ name: `train.py`, `Time.now`.
#[derive(Debug, Default)]
pub struct Foreign {
    /// Per library, the namespace of its functions. That of no library is the outer one.
    pub libraries: BTreeMap<String, String>,
    /// Per library and symbol, the function in that namespace.
    pub symbols: BTreeMap<(String, String), String>,
}

impl Foreign {
    fn of(lir: &Lir) -> Foreign {
        let plain = |text: &str| {
            let name = text.replace(|c: char| !c.is_ascii_alphanumeric() && c != '_', "_");
            ident(&if name.starts_with(|c: char| c.is_ascii_digit()) { format!("n{name}") } else { name })
        };
        let bodies = lir.fns.iter().map(|f| &f.body).chain(lir.rules.iter().map(|r| &r.body));
        let mut out = Foreign::default();
        // The functions of no library stand beside the namespaces of the others.
        let mut taken: BTreeMap<&str, Unique> = BTreeMap::new();
        for body in bodies {
            let Body::Extern(x) = body else { continue };
            let mut new = |of, text| taken.entry(of).or_insert_with(|| Unique::new("")).take(&plain(text));
            if !x.library.is_empty() {
                out.libraries.entry(x.library.clone()).or_insert_with(|| new("", &x.library));
            }
            let symbol = (x.library.clone(), x.symbol.clone());
            out.symbols.entry(symbol).or_insert_with(|| new(&x.library, &x.symbol));
        }
        out
    }
}

/// Text as `//` lines. A character that would end the line, join the next one to it or turn the text round is shown
/// as one that cannot be.
pub fn comment(text: &str) -> String {
    let refused = |c: char| {
        is_mark(c) || c == '\r' || ('\u{202A}'..='\u{202E}').contains(&c) || ('\u{2066}'..='\u{2069}').contains(&c)
    };
    let safe: String = text.chars().map(|c| if refused(c) { char::REPLACEMENT_CHARACTER } else { c }).collect();
    safe.split('\n').map(|l| format!("// {}{}\n", l, if l.trim_end().ends_with('\\') { "." } else { "" })).collect()
}

/// A Text as a C++ string literal body with its quotes: printable text raw, the rest escaped.
pub fn string_literal(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            '?' => out.push_str("\\?"),
            c if (c as u32) < 0x20 || c as u32 == 0x7F => out.push_str(&format!("\\{:03o}", c as u32)),
            c if (c as u32) < 0x7F => out.push(c),
            // Raw UTF-8 for what a reader can see; the rest by its bytes, so no editor changes it.
            c if c.is_alphanumeric() || (!c.is_whitespace() && !c.is_control() && (c as u32) < 0x2000) => out.push(c),
            c if c as u32 >= 0x1_0000 || (0x2E80..0xD800).contains(&(c as u32)) => out.push(c),
            c => {
                let mut buf = [0u8; 4];
                for b in c.encode_utf8(&mut buf).bytes() {
                    out.push_str(&format!("\\{b:03o}"));
                }
            }
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_name_is_a_word_or_a_macro_or_begins_with_a_digit() {
        let names = ["next", "class", "SIGTERM", "offsetof", "errno", "ctx", "_a", "a__b", "_1", "__", "$left"];
        let taken = ["next", "class_", "SIGTERM_", "offsetof_", "errno_", "ctx_", "a_", "a_b_", "x1_", "x_", "left"];
        assert_eq!(names.map(ident), taken);
    }
}
