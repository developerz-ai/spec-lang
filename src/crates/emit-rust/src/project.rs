//! The Cargo project: one file per module, the machine, the checks, the generators and checks of declared types,
//! the runtime, `Cargo.toml`, `bin/test`. Every Rust file is parsed and printed by `prettyplease`, so a printer
//! bug is an error here and not in rustc.

use crate::cx::{Cx, Mode};
use crate::decls::{needs_new, new_m};
use crate::names::{bare, ident};
use proc_macro2::{Delimiter, TokenStream, TokenTree};
use spec_lang_diag::Diag;
use spec_lang_emit::marks::Lines;
use spec_lang_emit::{Project, Runtimes, provenance};
use spec_lang_ir::{FnId, ModuleId, RuleId, TypeId};
use spec_lang_lir::facts::Callee;
use spec_lang_lir::{Field, LTy, Lir, OutFile, TypeDef};
use std::collections::{BTreeMap, BTreeSet};
use syn::visit::{self, Visit};

/// The runtime that every program needs: a module of one program's, a crate of a batch's.
const RUNTIME: &[(&str, &str)] = &[
    ("mod.rs", include_str!("../runtime/rt/mod.rs")),
    ("app.rs", include_str!("../runtime/rt/app.rs")),
    ("budget.rs", include_str!("../runtime/rt/budget.rs")),
    ("close.rs", include_str!("../runtime/rt/close.rs")),
    ("data.rs", include_str!("../runtime/rt/data.rs")),
    ("digest.rs", include_str!("../runtime/rt/digest.rs")),
    ("draw.rs", include_str!("../runtime/rt/draw.rs")),
    ("expect.rs", include_str!("../runtime/rt/expect.rs")),
    ("fun.rs", include_str!("../runtime/rt/fun.rs")),
    ("int.rs", include_str!("../runtime/rt/int.rs")),
    ("law.rs", include_str!("../runtime/rt/law.rs")),
    ("list.rs", include_str!("../runtime/rt/list.rs")),
    ("program.rs", include_str!("../runtime/rt/program.rs")),
    ("report.rs", include_str!("../runtime/rt/report.rs")),
    ("rng.rs", include_str!("../runtime/rt/rng.rs")),
    ("runner.rs", include_str!("../runtime/rt/runner.rs")),
    ("show.rs", include_str!("../runtime/rt/show.rs")),
    ("text.rs", include_str!("../runtime/rt/text.rs")),
    ("trace.rs", include_str!("../runtime/rt/trace.rs")),
    ("undo.rs", include_str!("../runtime/rt/undo.rs")),
];

/// What only some programs use: a type of values each, what their arithmetic leans on, a mark. `mod.rs` names every one.
const FAMILIES: &[(&str, &str)] = &[
    ("ahead", include_str!("../runtime/rt/ahead.rs")),
    ("array", include_str!("../runtime/rt/array.rs")),
    ("asks", include_str!("../runtime/rt/asks.rs")),
    ("atomic", include_str!("../runtime/rt/atomic.rs")),
    ("bytes", include_str!("../runtime/rt/bytes.rs")),
    ("chance", include_str!("../runtime/rt/chance.rs")),
    ("choice", include_str!("../runtime/rt/choice.rs")),
    ("contract", include_str!("../runtime/rt/contract.rs")),
    ("date", include_str!("../runtime/rt/date.rs")),
    ("decimal", include_str!("../runtime/rt/decimal.rs")),
    ("draw_amount", include_str!("../runtime/rt/draw_amount.rs")),
    ("draw_bytes", include_str!("../runtime/rt/draw_bytes.rs")),
    ("draw_date", include_str!("../runtime/rt/draw_date.rs")),
    ("draw_float", include_str!("../runtime/rt/draw_float.rs")),
    ("draw_text", include_str!("../runtime/rt/draw_text.rs")),
    ("draw_time", include_str!("../runtime/rt/draw_time.rs")),
    ("draw_url", include_str!("../runtime/rt/draw_url.rs")),
    ("exact", include_str!("../runtime/rt/exact.rs")),
    ("faults", include_str!("../runtime/rt/faults.rs")),
    ("float", include_str!("../runtime/rt/float.rs")),
    ("follows", include_str!("../runtime/rt/follows.rs")),
    ("id", include_str!("../runtime/rt/id.rs")),
    ("interval", include_str!("../runtime/rt/interval.rs")),
    ("live", include_str!("../runtime/rt/live.rs")),
    ("memo", include_str!("../runtime/rt/memo.rs")),
    ("owned", include_str!("../runtime/rt/owned.rs")),
    ("pair", include_str!("../runtime/rt/pair.rs")),
    ("pattern", include_str!("../runtime/rt/pattern.rs")),
    ("rate", include_str!("../runtime/rt/rate.rs")),
    ("rounding", include_str!("../runtime/rt/rounding.rs")),
    ("task", include_str!("../runtime/rt/task.rs")),
    ("time", include_str!("../runtime/rt/time.rs")),
    ("token", include_str!("../runtime/rt/token.rs")),
    ("url", include_str!("../runtime/rt/url.rs")),
    ("wide", include_str!("../runtime/rt/wide.rs")),
    ("word", include_str!("../runtime/rt/word.rs")),
    ("world", include_str!("../runtime/rt/world.rs")),
];

/// These families and those that files naming `rt::<family>::` need, with what the families themselves lean on.
fn families<'t>(needed: &[&'static str], files: impl Iterator<Item = &'t str>) -> BTreeSet<&'static str> {
    let named = |text: &str, path: &str| {
        let of = |(name, _): &&(&'static str, &str)| text.contains(&format!("{path}::{name}::"));
        FAMILIES.iter().filter(of).map(|(name, _)| *name).collect::<Vec<_>>()
    };
    let mut open: Vec<&'static str> = files.flat_map(|text| named(text, "rt")).chain(needed.iter().copied()).collect();
    let mut out = BTreeSet::new();
    while let Some(name) = open.pop() {
        if out.insert(name) {
            open.extend(FAMILIES.iter().filter(|(n, _)| *n == name).flat_map(|(_, text)| named(text, "super")));
        }
    }
    out
}

/// The runtime with these families, each file by its path: `mod.rs` has no line for another.
fn runtime(families: &BTreeSet<&str>) -> Vec<(String, String)> {
    let absent = |line: &&str| {
        let of = |(name, _): &(&str, &str)| *line == format!("pub mod {name};") && !families.contains(name);
        FAMILIES.iter().any(of) || families.is_empty() && *line == USED
    };
    let kept = |path: &str, text: &str| match path {
        "mod.rs" => {
            let lines: String = text.lines().filter(|l| !absent(l)).map(|l| format!("{l}\n")).collect();
            lines.replace("\n\n\n", "\n\n")
        }
        _ => text.to_string(),
    };
    let base = RUNTIME.iter().map(|(path, text)| ((*path).to_string(), kept(path, text)));
    let more = FAMILIES.iter().filter(|(name, _)| families.contains(name));
    base.chain(more.map(|(name, text)| (format!("{name}.rs"), (*text).to_string()))).collect()
}

/// The line of `mod.rs` before its families.
const USED: &str = "// A program has those of these that it uses.";

/// The runtime with every family, for programs that share it.
pub fn whole_runtime() -> Vec<(String, String)> {
    runtime(&FAMILIES.iter().map(|(name, _)| *name).collect())
}

/// Names a file may use, and where they come from. A module of the program has names of its own, which `ident` keeps
/// apart from those it is given (`imported`).
const IMPORTS: &[(&str, &[&str])] = &[
    ("crate::rt", &["Failure", "Fun", "Int", "Never", "Opt", "R", "Range", "Show"]),
    ("crate::machine", &["Machine"]),
    ("crate::rt::draw", &["Mentions", "Seen"]),
    ("crate::rt::program", &["Body", "Check", "Claim", "Given", "LawBody", "LawDecl", "Program", "TestDecl", "What"]),
    ("crate::machine", &["Draw", "Event", "Trace", "World"]),
    ("crate::seen", &["Typed"]),
    ("crate::rt::data", &["AsData", "Data", "Shape", "Ty"]),
    (
        "crate::rt::app",
        &[
            "Answers",
            "App",
            "AppParam",
            "Asked",
            "Decl",
            "ErrorInfo",
            "Extern",
            "Func",
            "Hidden",
            "Note",
            "NoteArg",
            "NoteValue",
            "Param",
            "Read",
            "Rule",
            "State",
        ],
    ),
    ("std::collections", &["BTreeMap", "BTreeSet"]),
];

/// Whether the file `own` (empty: a module of the program) is given names of `path`.
fn imported(path: &str, names: &[&str], own: &str) -> bool {
    match path {
        "crate::rt::app" | "crate::rt::data" => own == "crate::manifest",
        "crate::rt" | "std::collections" => true,
        _ => path != own && (!own.is_empty() || names == ["Machine"]),
    }
}

/// The names that code finds by an import: not a field, nor the end of a path, nor a variant where its `enum` declares it.
/// A call of `.show()` finds `Show`, one of `.to_data()` finds `AsData`.
fn names_used(code: TokenStream, in_enum: bool, out: &mut BTreeSet<String>) {
    let (mut before, mut last, mut enum_named) = (' ', ' ', false);
    for token in code {
        let mut now = 'x';
        match token {
            TokenTree::Punct(p) => now = p.as_char(),
            TokenTree::Ident(name) => {
                let name = name.to_string();
                // After `::` or `.`, but not after the `..` of a range or of `..rest`.
                let of_another = (before, last) == (':', ':') || (last == '.' && before != '.');
                let declared = in_enum && matches!(last, ' ' | ',' | ']');
                let asks = match name.as_str() {
                    "show" => Some("Show"),
                    "to_data" => Some("AsData"),
                    _ => None,
                };
                out.extend(asks.filter(|_| last == '.').map(str::to_string));
                enum_named |= name == "enum";
                if !of_another && !declared {
                    out.insert(name);
                }
            }
            TokenTree::Group(g) => {
                let variants = enum_named && g.delimiter() == Delimiter::Brace;
                enum_named &= !variants;
                now = if g.delimiter() == Delimiter::Bracket { ']' } else { 'x' };
                names_used(g.stream(), variants, out);
            }
            TokenTree::Literal(_) => {}
        }
        (before, last) = (last, now);
    }
}

/// The types that a file declares: a task `check` is a type `Check` there, whatever the runtime has by that name.
fn types_declared(code: TokenStream) -> Vec<String> {
    let mut out = Vec::new();
    let mut is_named = false;
    for token in code {
        let word = if let TokenTree::Ident(word) = token { word.to_string() } else { String::new() };
        if is_named {
            out.push(word.clone());
        }
        is_named = matches!(word.as_str(), "struct" | "enum" | "trait" | "type");
    }
    out
}

/// `use` lines for the names a file's body uses; `spoken` are the program's own.
fn imports(used: &BTreeSet<String>, own: &str, spoken: &BTreeSet<String>) -> String {
    let mut out = Vec::new();
    for (path, names) in IMPORTS.iter().filter(|(path, names)| imported(path, names, own)) {
        let module = *path == "crate::rt" && used.contains("rt");
        let here = names.iter().copied().filter(|n| used.contains(*n));
        let list: Vec<&str> = module.then_some("self").into_iter().chain(here).collect();
        match list.as_slice() {
            [] => {}
            ["self"] => out.push(format!("use {path};")),
            [one] => out.push(format!("use {path}::{one};")),
            many => out.push(format!("use {path}::{{{}}};", many.join(", "))),
        }
    }
    let values = crate::value::TYPES.iter().filter(|(name, _)| !spoken.contains(*name) && used.contains(*name));
    out.extend(values.map(|(name, file)| format!("use crate::rt::{file}::{name};")));
    out.join("\n")
}

/// A blank line between items: prettyplease prints none.
fn spaced(text: &str) -> String {
    let grouped = |l: &str| l.starts_with("use ") || l.starts_with("pub mod ") || l.starts_with("//!");
    let mut out: Vec<&str> = Vec::new();
    for line in text.lines() {
        let starts = !line.is_empty() && !line.starts_with([' ', '}', ')', ']']);
        if starts && let Some(prev) = out.last().copied() {
            let ends = prev.starts_with('}')
                || prev.starts_with("//!")
                || (!prev.starts_with(' ') && prev.ends_with(';'))
                || prev.ends_with("];")
                || prev.ends_with("};");
            let together = (grouped(prev) && grouped(line) && prev.starts_with("//!") == line.starts_with("//!"))
                || (prev.starts_with("///") || prev.starts_with("#["));
            if ends && !together {
                out.push("");
            }
        }
        out.push(line);
    }
    let mut text = out.join("\n");
    text.push('\n');
    text
}

/// A fault of the printer itself: what it wrote cannot be used.
fn broken(path: &str, why: impl std::fmt::Display) -> Diag {
    Diag::load(format!("the Rust printer wrote {path}, {why}"))
}

/// The files of one program and which of their lines come from which declaration.
#[derive(Debug, Default)]
pub struct Printed {
    pub project: Project,
    lines: Vec<(String, Vec<Lines>)>,
    /// How complex its most complex type is.
    complexity: usize,
    /// When the runtime is among them, `src/rt/`: the families it has though no file may name them.
    own_runtime: Option<&'static [&'static str]>,
}

impl Printed {
    /// A Rust file, parsed and printed; `body` holds the marks `cx` has given since the last one.
    fn rust(&mut self, cx: &mut Cx<'_>, path: &str, header: &str, own: &str, body: &str) -> Result<(), Diag> {
        let code = cx.marks.take(body).map_err(|why| broken(path, why))?.text;
        let tokens: TokenStream = code.parse().map_err(|why| broken(path, why))?;
        let mut used = BTreeSet::new();
        names_used(tokens.clone(), false, &mut used);
        types_declared(tokens).iter().for_each(|own| {
            used.remove(own);
        });
        // `pub use rt;` names the crate itself.
        if !code.contains("rt::") {
            used.remove("rt");
        }
        let raw = format!("{header}\n{}\n\n{body}\n", imports(&used, own, &cx.spoken));
        let taken = std::mem::take(&mut cx.marks).take(&raw).map_err(|why| broken(path, why))?;
        let file = syn::parse_file(&taken.text).map_err(|e| {
            let at = e.span().start();
            let line = taken.text.lines().nth(at.line.saturating_sub(1)).unwrap_or("");
            let near: String = line.chars().skip(at.column.saturating_sub(120)).take(240).collect();
            broken(path, format!("which does not parse: {e} at {}:{}: {near}", at.line, at.column))
        })?;
        self.complexity = self.complexity.max(complexity(&file));
        let text = spaced(&prettyplease::unparse(&file));
        let lines = taken.place(&text).map_err(|why| broken(path, why))?;
        self.lines.push((path.to_string(), lines));
        self.project.text(path, text);
        Ok(())
    }

    /// Every file, `provenance.json` among them.
    pub fn finish(mut self) -> Result<Vec<OutFile>, Vec<Diag>> {
        if let Some(needed) = self.own_runtime {
            let named = families(needed, self.project.files().filter_map(|f| std::str::from_utf8(&f.bytes).ok()));
            runtime(&named).into_iter().for_each(|(path, text)| self.project.text(format!("src/rt/{path}"), text));
        }
        self.project.add(provenance::file(self.lines.iter().map(|(path, lines)| (path.as_str(), lines.as_slice()))));
        self.project.finish()
    }
}

/// Every module of the program, by its Rust path. Of `core` a program has functions and rules when something waits, and
/// the instances of its generic types.
fn module_tree(cx: &Cx<'_>) -> BTreeMap<Vec<String>, Option<ModuleId>> {
    let mut tree: BTreeMap<Vec<String>, Option<ModuleId>> = BTreeMap::new();
    let instances = cx.lir.types.iter().map(|t| &t.info).filter(|i| !i.args.is_empty());
    let of_core = cx.lir.fns.iter().map(|f| &f.info).chain(cx.lir.rules.iter().map(|r| &r.info)).chain(instances);
    let has_core = of_core.into_iter().any(|i| i.module.index() == 0);
    for m in cx.lir.modules.iter().skip(usize::from(!has_core)) {
        let segs = cx.names.module(m.id).to_vec();
        for i in 1..segs.len() {
            tree.entry(segs[..i].to_vec()).or_insert(None);
        }
        tree.insert(segs, Some(m.id));
    }
    tree
}

/// Where a printed program finds the runtime.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Runtime {
    /// `src/rt/`, a module of its own.
    Module,
    /// The crate `rt` beside it, which several programs share.
    Crate,
}

/// The line that declares a module where its file is looked for: Rust finds none by itself for a name beyond ASCII.
fn declared(segs: &[String], is_leaf: bool) -> String {
    let name = segs.last().map_or("", String::as_str);
    let at = if name.is_ascii() {
        String::new()
    } else {
        format!("#[path = \"{name}{}\"]\n", if is_leaf { ".rs" } else { "/mod.rs" })
    };
    format!("{at}pub mod {name};")
}

/// The program's own files: modules, checks, machine, generators, what `more` adds, checks of declared types,
/// `lib.rs`. `more` is given the modules it adds to the crate's root.
pub fn program(
    cx: &mut Cx<'_>,
    runtime: Runtime,
    more: impl FnOnce(&mut Cx<'_>) -> Vec<Root>,
) -> Result<Printed, Vec<Diag>> {
    let lir = cx.lir;
    let mut out = Printed::default();
    let mut errors = Vec::new();
    let tree = module_tree(cx);
    let children_of = |segs: &[String]| -> Vec<Vec<String>> {
        tree.keys().filter(|k| k.len() == segs.len() + 1 && k.starts_with(segs)).cloned().collect()
    };
    let declared = |segs: &[String]| declared(segs, children_of(segs).is_empty());
    for (segs, id) in &tree {
        let children = children_of(segs);
        // A raw identifier's file has the plain name.
        let dir = segs.iter().map(|s| bare(s)).collect::<Vec<_>>().join("/");
        let path = if children.is_empty() { format!("src/{dir}.rs") } else { format!("src/{dir}/mod.rs") };
        let mods: Vec<String> = children.iter().map(|c| declared(c)).collect();
        let (header, body) = match id {
            Some(m) => (
                format!(
                    "//! Module `{}`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.",
                    lir.modules[m.index()].name
                ),
                crate::decls::module_file(cx, *m),
            ),
            None => (format!("//! Modules under `{}`.", segs.join(".")), String::new()),
        };
        errors.extend(out.rust(cx, &path, &header, "", &format!("{}\n\n{body}", mods.join("\n"))).err());
    }
    // The machine has a method per write the files before it print.
    let checks = crate::checks::file(cx);
    let waits = crate::kernel::file(cx);
    let machine = crate::machine::file(cx);
    let draw = crate::dty::gen_file(cx);
    // Kept are the values of the types that are drawn: every generator has been asked for.
    let seen = crate::seen::file(cx);
    let mut roots = vec![
        Root {
            name: "checks",
            says: "Every check of the program, as `spec-lang test` names and runs it.",
            body: Some(checks),
        },
        Root {
            name: "machine",
            says: "The world, the machine, each handler operation, events and replies of traces.",
            body: Some(machine),
        },
        Root {
            name: "draw",
            says: "A generator per declared type a property, law or trace draws from: the engine's draws.",
            body: Some(draw),
        },
        Root {
            name: "seen",
            says: "Every value a world, a call or a constant holds, by the type it stands at: what a draw takes again.",
            body: Some(seen),
        },
    ];
    if !cx.units.is_empty() {
        let says = "The units the program counts in: a number with one is of a type of its own.";
        roots.push(Root { name: "units", says, body: Some(crate::value::units_file(cx)) });
    }
    if !cx.lir.patterns.is_empty() {
        let says = "The patterns the program matches texts with.";
        roots.push(Root { name: "patterns", says, body: Some(crate::value::patterns_file(cx.lir)) });
    }
    if let Some(body) = waits {
        let says = "What the runtime asks of the program for what waits, what falls due and what is under way.";
        roots.push(Root { name: "waits", says, body: Some(body) });
    }
    roots.extend(more(cx));
    // Every file before it asks for checks of declared types.
    roots.push(Root {
        name: "conform",
        says: "Whether a value is of a declared type: ranges and `where` claims, field by field.",
        body: Some(crate::dty::conform_file(cx)),
    });
    let mut mods: Vec<String> = roots.iter().map(|r| r.name.to_string()).collect();
    for r in &roots {
        let Some(body) = &r.body else { continue };
        let own = format!("crate::{}", r.name);
        let header = format!("//! {}", r.says);
        errors.extend(out.rust(cx, &format!("src/{}.rs", r.name), &header, &own, body).err());
    }
    mods.sort();
    let mut lib: Vec<String> = mods.iter().map(|m| format!("pub mod {m};")).collect();
    lib.extend(children_of(&[]).iter().map(|c| declared(c)));
    lib.push(match runtime {
        Runtime::Module => "pub mod rt;".into(),
        Runtime::Crate => "pub use rt;".into(),
    });
    let header = "//! A spec-lang program printed as Rust by spec-lang's Rust printer: its modules, its world and machine, its checks.";
    errors.extend(out.rust(cx, "src/lib.rs", header, "", &lib.join("\n")).err());
    errors.append(&mut cx.diags);
    if !errors.is_empty() {
        return Err(errors);
    }
    // Rust's own `u8` is shown by a file that a program need not name.
    let words: &[&str] = if crate::value::has_words(cx.lir) { &["word"] } else { &[] };
    out.own_runtime = (runtime == Runtime::Module).then_some(words);
    Ok(out)
}

/// A file at the root of the crate that holds no module of the program.
#[derive(Debug)]
pub struct Root {
    pub name: &'static str,
    pub says: &'static str,
    /// `None`: the file is not printed here.
    pub body: Option<String>,
}

/// The crates of others that a runtime needs, by three files beside what needs them.
struct Crates {
    /// The lines below `[dependencies]` of `Cargo.toml`.
    dependencies: String,
    /// The package that this manifest is of, in whose place the lock gets the app's.
    package: String,
    /// `Cargo.lock`.
    lock: String,
    /// `config.toml`: how they are built, for `.cargo/config.toml`.
    config: String,
}

impl Crates {
    fn read(manifest: &str, lock: String, config: String) -> Option<Crates> {
        let (head, rest) = manifest.split_once("\n[dependencies]\n")?;
        let package = head.lines().find_map(|l| l.strip_prefix("name = \"")?.strip_suffix('"'))?;
        let dependencies = rest.split("\n[").next()?.trim_end();
        Some(Crates { dependencies: dependencies.into(), package: package.into(), lock, config })
    }

    /// The lock of a package of this name with the same dependencies. Cargo compares it by its bytes, so the packages stand
    /// in the order of their names again.
    fn lock_of(&self, package: &str) -> String {
        let own = self.lock.replacen(&format!("name = \"{}\"\n", self.package), &format!("name = \"{package}\"\n"), 1);
        let mut parts = own.trim_end().split("\n\n");
        let head = parts.next().unwrap_or_default();
        let name = |part: &&str| part.lines().nth(1).unwrap_or_default().to_string();
        let mut packages: Vec<&str> = parts.collect();
        packages.sort_by_cached_key(name);
        format!("{head}\n\n{}\n", packages.join("\n\n"))
    }
}

/// `profile`: what a release build of it takes time for.
fn cargo_toml(package: &str, bins: &[(&str, &str)], has_build: bool, crates: Option<&Crates>, profile: &str) -> String {
    let build = if has_build { "build = \"build.rs\"\n" } else { "" };
    let mut s = format!(
        "[package]\nname = \"{package}\"\nversion = \"0.1.0\"\nedition = \"2024\"\npublish = false\n{build}\n[lib]\nname = \"program\"\npath = \"src/lib.rs\"\n"
    );
    for (name, path) in bins {
        s.push_str(&format!("\n[[bin]]\nname = \"{name}\"\npath = \"{path}\"\n"));
    }
    if let Some(crates) = crates {
        s.push_str(&format!("\n[dependencies]\n{}\n", crates.dependencies));
    }
    s.push_str(&format!("\n[profile.release]\n{profile}\n\n# A printed project stands alone; it never joins an enclosing workspace.\n[workspace]\n"));
    s
}

const TEST_SCRIPT: &str = "#!/usr/bin/env bash
# Runs every check of the program: one JSON line per check. Arguments: [--shard I/N] [--seed N] [--runs N] [--traces N]
# [--steps N] [--prefix N]
set -euo pipefail
cd \"$(dirname \"$0\")/..\"
cargo build --release --quiet --target-dir target --bin checks >&2
exec target/release/checks \"$@\"
";

/// The binary that runs every check of the program in the crate `lib`.
pub fn checks_main(lib: &str, hides: bool) -> String {
    format!(
        "//! Runs every check of the program: `bin/test`.\n\nfn main() -> std::process::ExitCode {{\n    {lib}::rt::report::main::<{lib}::machine::Machine>({hides})\n}}\n"
    )
}

/// Whether the program has a function or a rule that can reach itself: its calls may nest deep.
fn recurses(cx: &Cx<'_>) -> bool {
    let fns = (0..cx.lir.fns.len()).map(|i| Callee::Fn(FnId(i as u32)));
    let rules = (0..cx.lir.rules.len()).map(|i| Callee::Rule(RuleId(i as u32)));
    fns.chain(rules).any(|c| cx.facts.is_recursive(c))
}

/// How complex the most complex type of the file is, as clippy counts: ten for each type that is not a reference, times
/// how deep it stands.
fn complexity(file: &syn::File) -> usize {
    #[derive(Default)]
    struct Count {
        deep: usize,
        score: usize,
        most: usize,
    }
    impl<'ast> Visit<'ast> for Count {
        fn visit_type(&mut self, ty: &'ast syn::Type) {
            let (each, step) = match ty {
                syn::Type::Reference(_) | syn::Type::Ptr(_) | syn::Type::Infer(_) => (1, 0),
                syn::Type::Path(_) | syn::Type::Slice(_) | syn::Type::Tuple(_) | syn::Type::Array(_) => (10, 1),
                syn::Type::FnPtr(_) => (50, 1),
                syn::Type::TraitObject(_) => (20, 1),
                _ => (0, 0),
            };
            let is_whole = self.score == 0;
            self.score += if step == 0 { each } else { each * (self.deep + 1) };
            self.deep += step;
            visit::visit_type(self, ty);
            self.deep -= step;
            if is_whole {
                self.most = self.most.max(std::mem::take(&mut self.score));
            }
        }
    }
    let mut count = Count::default();
    count.visit_file(file);
    count.most
}

/// `clippy.toml`, for a program with a function wider, a sum or a call larger, or a type more complex, than clippy lets
/// pass: its author chose so.
fn limits(cx: &Cx<'_>, complexity: usize) -> Option<String> {
    let made = |fields: &[Field]| {
        if needs_new(cx, fields) { fields.len() + usize::from(new_m(cx, fields)) } else { 0 }
    };
    let types = cx.lir.types.iter().map(|t| match &t.def {
        TypeDef::Record { fields } => made(fields),
        TypeDef::Sum { variants } => variants.iter().map(|v| made(&v.fields)).max().unwrap_or(0),
        TypeDef::Alias { .. } | TypeDef::RuleSet { .. } | TypeDef::Template => 0,
    });
    let fns = (0..).zip(&cx.lir.fns).map(|(i, f)| f.params.len() + usize::from(cx.fn_m(FnId(i))));
    let widest = types.chain(fns).chain(cx.lir.rules.iter().map(|r| r.params.len() + 1)).max().unwrap_or(0);
    let sums = (0..).zip(&cx.lir.types).filter(|(_, t)| matches!(t.def, TypeDef::Sum { .. }));
    let sums = sums.map(|(i, _)| cx.size(&LTy::Named(TypeId(i))));
    let calls = cx.lir.rules.iter().map(|r| r.params.iter().map(|p| cx.size(&p.ty)).sum());
    let largest = sums.chain(calls).chain(cx.lir.rules.iter().map(|r| cx.size(&r.result))).max().unwrap_or(0);
    let mut out = String::new();
    if widest > 7 {
        out.push_str("# The widest function of the program, the machine it may be given among its parameters.\n");
        out.push_str(&format!("too-many-arguments-threshold = {widest}\n"));
    }
    if largest > 200 {
        out.push_str("# No variant of the program's types, its calls and its results takes more bytes.\n");
        out.push_str(&format!("enum-variant-size-threshold = {largest}\n"));
    }
    if complexity > 250 {
        out.push_str("# No type that is written out in the program is more complex.\n");
        out.push_str(&format!("type-complexity-threshold = {complexity}\n"));
    }
    (!out.is_empty()).then_some(out)
}

/// The whole program's checks as a project: `bin/test`.
pub fn tests(lir: &Lir) -> Result<Vec<OutFile>, Vec<Diag>> {
    let mut cx = Cx::new(lir, Mode::Tests);
    let mut out = program(&mut cx, Runtime::Module, |_| Vec::new())?;
    out.project.text(
        "Cargo.toml",
        cargo_toml("spec-program", &[("checks", "src/bin/checks.rs")], false, None, "debug = false"),
    );
    out.project.text("src/bin/checks.rs", checks_main("program", cx.lir.has_labels()));
    out.project.script("bin/test", TEST_SCRIPT);
    limits(&cx, out.complexity).into_iter().for_each(|text| out.project.text("clippy.toml", text));
    out.finish()
}

const CHECK_SCRIPT: &str = "#!/usr/bin/env bash
# The gate of this printed app: clippy with warnings denied, the runtimes' own tests, the program's checks, the release
# build. The printer lays the code out with prettyplease, not rustfmt, so `cargo fmt --check` is not part of it.
set -euo pipefail
cd \"$(dirname \"$0\")/..\"
export CARGO_TARGET_DIR=target
cargo clippy --release --all-targets --quiet -- -D warnings
cargo test --release --quiet
bin/test >/dev/null
bin/build
";

const BUILD_SCRIPT: &str = "#!/usr/bin/env bash
# Builds the app's executable into target/release/.
set -euo pipefail
cd \"$(dirname \"$0\")/..\"
cargo build --release --quiet --target-dir target
";

/// The package's name: the executable's, when Cargo takes it for a package.
fn package(executable: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_');
    if executable.starts_with(|c: char| c.is_ascii_alphabetic()) && executable.chars().all(plain) {
        return executable.to_string();
    }
    format!("app-{}", executable.replace(|c| !plain(c), "-"))
}

/// One app's project: the program, its manifest, its libraries' runtimes, the executable and its checks.
pub fn app(lir: &Lir, name: &str) -> Result<Vec<OutFile>, Vec<Diag>> {
    let Some(manifest) = lir.apps.iter().find(|a| a.name == name) else {
        return Err(vec![Diag::load(format!("no app named {name}"))]);
    };
    let mut cx = Cx::new(lir, Mode::App);
    let libs = Runtimes::of(lir, &cx.facts, manifest, "rust")?;
    let model = libs.model(lir, &cx.facts, manifest)?;
    // Whoever answers with an error says its data too.
    let said = model.answers.iter().flat_map(|a| &a.errors).filter(|e| !e.data.is_empty());
    cx.errors.extend(said.map(|e| e.name.clone()));
    let waits = model.waits.is_some();
    if let Some(waits) = &model.waits {
        cx.asks.clone_from(&waits.asks);
        cx.errors.extend(waits.journal.errors.iter().map(|e| e.name.clone()));
    }
    let exe = &libs.executable;
    if exe == "checks" {
        let why = format!("app {name}: an executable named `checks`, as the one that runs the program's checks is");
        return Err(vec![Diag::unsupported(manifest.span, why).with_decl(manifest.qualified.clone())]);
    }
    let mut out = program(&mut cx, Runtime::Module, |cx| {
        let says = "The app's manifest: its notes, parameters and rules as data, with calls from plain data.";
        vec![
            Root { name: "manifest", says, body: Some(crate::app::manifest_file(cx, &model)) },
            Root { name: "libs", says: "", body: None },
        ]
    })?;
    let project = &mut out.project;
    let mut builds = Vec::new();
    let mut crates = None;
    for l in libs.all() {
        let module = ident(&l.library);
        let into = format!("src/libs/{}", bare(&module));
        let build = l.get("build").map(|file| format!("{into}/{file}"));
        let mut files = libs.files(lir, l, &into, &model).map_err(|d| vec![d])?;
        let mut taken = |name: &str| {
            let path = format!("{into}/{}", l.of_calls(name));
            let at = files.iter().position(|f| f.path == path)?;
            String::from_utf8(files.remove(at).bytes).ok()
        };
        if let Some(manifest) = taken("Cargo.toml") {
            let read = taken("Cargo.lock").zip(taken("config.toml"));
            let read = read.and_then(|(lock, config)| Crates::read(&manifest, lock, config));
            let what =
                || format!("{}: a Cargo.toml of its calls, but no Cargo.lock and config.toml with it", l.place());
            crates = Some(read.ok_or_else(|| vec![Diag::load(what())])?);
        }
        for mut f in files {
            if Some(&f.path) == build.as_ref() {
                f.path = format!("link/{}.rs", bare(&module));
            }
            project.add(f);
        }
        builds.extend(build.map(|_| module));
    }
    project.text("src/libs/mod.rs", crate::app::libs_file(lir, &libs, &model));
    let run = crate::app::run(&libs.runner, waits);
    let run = if recurses(&cx) { format!("program::rt::budget::with_stack(|| {run})") } else { run };
    project.text(
        "src/main.rs",
        format!(
            "//! `{exe}`: the app `{}`, run by the `{}` library's runtime.\n\nfn main() -> std::process::ExitCode {{\n    {run}\n}}\n",
            manifest.qualified, libs.runner.library,
        ),
    );
    project.text("src/bin/checks.rs", checks_main("program", cx.lir.has_labels()));
    if !builds.is_empty() {
        let mods = builds.iter().map(|l| format!("#[path = \"link/{}.rs\"]\nmod {l};\n", bare(l)));
        let calls = builds.iter().map(|l| format!("    {l}::link();\n"));
        project.text(
            "build.rs",
            format!(
                "//! Links the C libraries the app's runtimes call, each as its runtime says.\n\n{}\nfn main() {{\n{}}}\n",
                mods.collect::<String>(),
                calls.collect::<String>()
            ),
        );
    }
    let bins = [(exe.as_str(), "src/main.rs"), ("checks", "src/bin/checks.rs")];
    let profile = "codegen-units = 1\nlto = \"fat\"";
    project.text("Cargo.toml", cargo_toml(&package(exe), &bins, !builds.is_empty(), crates.as_ref(), profile));
    if let Some(crates) = &crates {
        project.text("Cargo.lock", crates.lock_of(&package(exe)));
        project.text(".cargo/config.toml", crates.config.clone());
    }
    project.script("bin/test", TEST_SCRIPT);
    project.script("bin/check", CHECK_SCRIPT);
    limits(&cx, out.complexity).into_iter().for_each(|text| project.text("clippy.toml", text));
    project.script("bin/build", BUILD_SCRIPT);
    out.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_module_beyond_ascii_says_where_its_file_is() {
        let declared = |name: &str, is_leaf| declared(&["shop".into(), name.into()], is_leaf);
        assert_eq!(declared("cart", true), "pub mod cart;");
        assert_eq!(declared("maße", true), "#[path = \"maße.rs\"]\npub mod maße;");
        assert_eq!(declared("höhe", false), "#[path = \"höhe/mod.rs\"]\npub mod höhe;");
    }
}
