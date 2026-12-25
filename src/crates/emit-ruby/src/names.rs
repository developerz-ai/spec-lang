//! Ruby names for spec-lang names: module paths, constants, methods, members, locals. A word Ruby or the runtime
//! needs gets a trailing underscore, and then it is a name like any other: where a program declares both `end` and
//! `end_`, the second is `end__2`.

use spec_lang_emit::names::{Unique, pascal, snake, state_names, unreserved};
use spec_lang_ir::{ModuleId, TypeId};
use spec_lang_lir::{Field, Info, Lir, Param, TypeDef};
use std::collections::{BTreeMap, BTreeSet};

/// Words a Ruby local, method or keyword argument cannot be.
const KEYWORDS: &[&str] = &[
    "alias", "and", "begin", "break", "case", "class", "def", "defined", "do", "else", "elsif", "end", "ensure",
    "false", "for", "if", "in", "module", "next", "nil", "not", "or", "redo", "rescue", "retry", "return", "self",
    "super", "then", "true", "undef", "unless", "until", "when", "while", "yield",
    // The parameters of a block that names none.
    "_1", "_2", "_3", "_4", "_5", "_6", "_7", "_8", "_9",
];

/// Words Ruby reads in capitals: no constant can be called that, wherever it stands.
const CAPITAL_KEYWORDS: &[&str] = &["BEGIN", "END"];

/// Methods every Ruby object or module answers and the runtime relies on, and `it`, which in a block without parameters
/// is what the block is given.
const METHODS: &[&str] = &[
    "allocate",
    "ancestors",
    "binding",
    "class",
    "clone",
    "deconstruct",
    "define_method",
    "display",
    "dup",
    "extend",
    "freeze",
    "hash",
    "include",
    "initialize",
    "inspect",
    "it",
    "itself",
    "lambda",
    "members",
    "method",
    "methods",
    "name",
    "new",
    "object_id",
    "private",
    "proc",
    "public",
    "raise",
    "require",
    "send",
    "tap",
    "to_h",
    "to_s",
    "with",
];

/// Methods the runtime calls on every value of a sum.
const OF_VARIANTS: &[&str] = &["spec_fields", "spec_sum", "spec_tag", "variant_name"];

/// The runtime's own files under `lib/`.
const FILES: &[&str] = &["app", "libs", "patterns", "program", "spec"];

/// Constants a printed file reads: Ruby's and the runtime's. No module and no type of the program may hide one.
const CONSTANTS: &[&str] = &[
    "App",
    "Array",
    "BasicObject",
    "Binding",
    "Checks",
    "Class",
    "Comparable",
    "Data",
    "Dir",
    "Encoding",
    "Enumerable",
    "Enumerator",
    "Errno",
    "Exception",
    "File",
    "Float",
    "Hash",
    "IO",
    "Integer",
    "Kernel",
    "Libs",
    "Marshal",
    "Math",
    "Method",
    "Module",
    "Numeric",
    "Object",
    "Proc",
    "Process",
    "Random",
    "Range",
    "Rational",
    "Regexp",
    "Set",
    "Signal",
    "Spec",
    "String",
    "Struct",
    "Symbol",
    "Thread",
    "Time",
    "Warning",
];

/// What else stands at Ruby's top level (`Object.constants` of 4.0 with the libraries that a printed project requires):
/// a module that the program calls so is no new one, `Mutex` is a class, and to `Etc` it would add.
#[rustfmt::skip]
const TOP_LEVEL: &[&str] = &[
    "ARGF", "ARGV", "Addrinfo", "ArgumentError", "BasicSocket", "ClosedQueueError", "Complex", "ConditionVariable",
    "Date", "DateTime", "DidYouMean", "ENV", "EOFError", "EncodingError", "ErrorHighlight", "Etc", "FalseClass",
    "Fiber", "FiberError", "FileTest", "FileUtils", "FloatDomainError", "FrozenError", "GC", "Gem", "IOError",
    "IPSocket", "IndexError", "Interrupt", "KeyError", "LoadError", "LocalJumpError", "MatchData", "Monitor",
    "MonitorMixin", "Mutex", "NameError", "NilClass", "NoMatchingPatternError", "NoMatchingPatternKeyError",
    "NoMemoryError", "NoMethodError", "NotImplementedError", "ObjectSpace", "Pathname", "Queue", "Ractor", "RangeError",
    "RbConfig", "Refinement", "RegexpError", "Ruby", "RubyVM", "RuntimeError", "STDERR", "STDIN", "STDOUT", "ScanError",
    "ScriptError", "SecurityError", "SignalException", "SizedQueue", "Socket", "SocketError", "StandardError",
    "StopIteration", "StringIO", "StringScanner", "SyntaxError", "SyntaxSuggest", "SystemCallError", "SystemExit",
    "SystemStackError", "TCPServer", "TCPSocket", "ThreadError", "ThreadGroup", "TracePoint", "TrueClass", "TypeError",
    "UDPSocket", "UNIXServer", "UNIXSocket", "UnboundMethod", "UncaughtThrowError", "UnicodeNormalize",
    "ZeroDivisionError",
];

/// A local variable, a parameter or a keyword argument, before it is made different from the others. The LIR marks
/// the locals it makes itself with a `$`, which in Ruby would be a variable of the whole program.
pub(crate) fn local(name: &str) -> String {
    let name = name.trim_start_matches('$');
    if name == "self" {
        return "this".into();
    }
    let lowered = match name.chars().next() {
        Some(c) if c.is_uppercase() => format!("{}{}_", c.to_lowercase(), &name[c.len_utf8()..]),
        _ => name.to_string(),
    };
    unreserved(lowered, KEYWORDS)
}

/// A constant, before it is made different from the others: none of `taken`.
fn constant(name: &str, taken: &[&str]) -> String {
    unreserved(unreserved(pascal(name), CAPITAL_KEYWORDS), taken)
}

/// A module method: a `fn`, a rule, a law, a test, a const, a state's reader and writer.
fn method(name: &str) -> String {
    unreserved(local(name), METHODS)
}

/// A qualified name as one word: `todo.board` is `todo_board`, `live(ring.Slot)` is `live_ring_Slot`.
fn member(qualified: &str) -> String {
    qualified.trim_end_matches(')').replace(['.', '('], "_")
}

/// The parameters of one declaration, as its signature and its calls by keyword name them.
pub(crate) fn params<'a>(params: impl IntoIterator<Item = &'a Param>) -> Vec<String> {
    let mut names = Unique::new("_");
    params.into_iter().map(|p| names.take(&local(&p.name))).collect()
}

/// The members of one record or one variant. A value has no `name` of its own, so a field may be called that.
fn members(fields: &[Field]) -> Vec<String> {
    let spell = |n: &str| if n == "name" { n.to_string() } else { unreserved(method(n), OF_VARIANTS) };
    let mut names = Unique::new("_");
    fields.iter().map(|f| names.take(&spell(&f.name))).collect()
}

/// A module of the program.
#[derive(Debug, Default)]
struct Module {
    /// `["Todo", "Board"]`.
    path: Vec<String>,
    /// `todo/board`: its file under `lib/` and under `test/checks/`.
    file: String,
    /// `TodoBoardChecks`, the module that holds its checks.
    checks: String,
    /// Its methods, by the name in the program.
    methods: BTreeMap<String, String>,
}

#[derive(Debug, Default)]
struct Type {
    /// Its constant inside its module.
    name: String,
    /// Per variant its constant inside the sum; empty for anything else.
    variants: Vec<String>,
    /// The members of a record, or per variant those of its class.
    members: Vec<Vec<String>>,
}

/// The Ruby names of every module, declaration, field and state of a program.
#[derive(Debug)]
pub(crate) struct Names {
    modules: Vec<Module>,
    types: Vec<Type>,
    /// Per state: its member of the world.
    pub(crate) world: Vec<String>,
    /// Every constant path the program defines, `Todo::Board::Task`.
    taken: BTreeSet<String>,
}

impl Names {
    pub(crate) fn new(lir: &Lir) -> Self {
        // The constants inside each module of the project, by its path; the top level has the empty one.
        let mut inside: BTreeMap<Vec<String>, Unique> = BTreeMap::new();
        let mut paths: BTreeMap<Vec<&str>, Vec<String>> = BTreeMap::new();
        let mut files = Unique::new("_");
        let mut checks = Unique::new("");
        let mut modules = Vec::new();
        for m in &lir.modules {
            let written: Vec<&str> = m.name.split('.').collect();
            let mut path = Vec::new();
            for (i, part) in written.iter().enumerate() {
                path = paths
                    .entry(written[..=i].to_vec())
                    .or_insert_with(|| {
                        let siblings = inside.entry(path.clone()).or_insert_with(|| Unique::new(""));
                        let there = if path.is_empty() { TOP_LEVEL } else { &[] };
                        path.push(siblings.take(&unreserved(constant(part, CONSTANTS), there)));
                        path.clone()
                    })
                    .clone();
            }
            // `__` has no word that a file could be called by.
            let file = |part: &&str| Some(snake(part)).filter(|name| !name.is_empty()).unwrap_or_else(|| "x".into());
            let mut parts: Vec<String> = written.iter().map(file).collect();
            if let Some(first) = parts.first_mut() {
                *first = unreserved(std::mem::take(first), FILES);
            }
            modules.push(Module {
                file: files.take(&parts.join("/")),
                checks: checks.take(&format!("{}Checks", path.join(""))),
                methods: BTreeMap::new(),
                path,
            });
        }
        let mut methods: Vec<Unique> = modules.iter().map(|_| Unique::new("_")).collect();
        for info in called(lir) {
            let m = info.module.index();
            modules[m].methods.entry(info.name.clone()).or_insert_with(|| methods[m].take(&method(&info.name)));
        }
        let mut types = Vec::new();
        for t in &lir.types {
            let path = modules[t.info.module.index()].path.clone();
            let siblings = inside.entry(path).or_insert_with(|| Unique::new(""));
            let name = siblings.take(&constant(&t.info.name, CONSTANTS));
            types.push(match &t.def {
                TypeDef::Record { fields } => Type { name, variants: Vec::new(), members: vec![members(fields)] },
                TypeDef::Sum { variants } => {
                    let mut names = Unique::new("");
                    Type {
                        name,
                        variants: variants.iter().map(|v| names.take(&constant(&v.name, &["Spec"]))).collect(),
                        members: variants.iter().map(|v| members(&v.fields)).collect(),
                    }
                }
                TypeDef::Alias { .. } | TypeDef::RuleSet { .. } | TypeDef::Template => Type { name, ..Type::default() },
            });
        }
        let mut taken = BTreeSet::new();
        for m in &modules {
            taken.extend((1..=m.path.len()).map(|i| m.path[..i].join("::")));
        }
        for (t, d) in types.iter().zip(&lir.types) {
            let path = format!("{}::{}", modules[d.info.module.index()].path.join("::"), t.name);
            taken.extend(t.variants.iter().map(|v| format!("{path}::{v}")));
            taken.insert(path);
        }
        Names { modules, types, world: state_names(lir, "_", |n| method(&member(n))), taken }
    }

    pub(crate) fn module(&self, m: ModuleId) -> &[String] {
        &self.modules[m.index()].path
    }

    pub(crate) fn file(&self, m: ModuleId) -> &str {
        &self.modules[m.index()].file
    }

    pub(crate) fn checks(&self, m: ModuleId) -> &str {
        &self.modules[m.index()].checks
    }

    pub(crate) fn is_checks(&self, name: &str) -> bool {
        self.modules.iter().any(|m| m.checks == name)
    }

    /// The method of a `fn`, a rule, a law, a test, a const or a state.
    pub(crate) fn method(&self, info: &Info) -> &str {
        &self.modules[info.module.index()].methods[&info.name]
    }

    /// Whether module `m` has a method called that.
    pub(crate) fn is_method(&self, m: ModuleId, name: &str) -> bool {
        self.modules[m.index()].methods.values().any(|method| method == name)
    }

    pub(crate) fn type_const(&self, t: TypeId) -> &str {
        &self.types[t.index()].name
    }

    pub(crate) fn variant_const(&self, t: TypeId, tag: u32) -> &str {
        &self.types[t.index()].variants[tag as usize]
    }

    /// The members of a record (`tag` none) or of a variant.
    pub(crate) fn members(&self, t: TypeId, tag: Option<u32>) -> &[String] {
        &self.types[t.index()].members[tag.unwrap_or(0) as usize]
    }

    /// `path` as written from inside module `from` (`None`: from the top level). Ruby looks a constant up in
    /// every enclosing module first, so a path whose first part another enclosing module also defines is rooted.
    pub(crate) fn path_from(&self, from: Option<&[String]>, path: &[String], rooted: bool) -> String {
        let joined = path.join("::");
        let Some(first) = path.first() else { return joined };
        let shadowed = from.is_some_and(|scope| {
            (1..=scope.len()).any(|i| self.taken.contains(&format!("{}::{first}", scope[..i].join("::"))))
        });
        if rooted || shadowed { format!("::{joined}") } else { joined }
    }
}

/// Every declaration that is a method of its module.
pub(crate) fn called(lir: &Lir) -> impl Iterator<Item = &Info> {
    let consts = lir.consts.iter().map(|d| &d.info);
    let states = lir.states.iter().map(|d| &d.info);
    let fns = lir.fns.iter().map(|d| &d.info);
    let rules = lir.rules.iter().map(|d| &d.info);
    let laws = lir.laws.iter().map(|d| &d.info);
    let tests = lir.tests.iter().map(|d| &d.info);
    consts.chain(states).chain(fns).chain(rules).chain(laws).chain(tests)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_ruby_can_take() {
        assert_eq!(local("end"), "end_");
        assert_eq!(local("self"), "this");
        assert_eq!(local("Left"), "left_");
        assert_eq!(method("hash"), "hash_");
        assert_eq!((method("it"), local("it")), ("it_".into(), "it".into()));
        assert_eq!((local("_1"), local("_10")), ("_1_".into(), "_10".into()));
        assert_eq!(["END", "End", "_1", "__"].map(|n| constant(n, &[])), ["END_", "End", "X1", "X"]);
    }
}
