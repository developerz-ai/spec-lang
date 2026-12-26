//! The program-wide decisions made once, before any file is printed: each module's file and import alias, and the
//! name of everything declared. What the program can do is not decided here: [`Facts`] says it.

use crate::machine::handler_type;
use crate::names::{camel, pascal};
use crate::pretend::unasked_class;
use crate::worlds::Worlds;
use spec_lang_emit::names::{Unique, distinct, kebab, state_names};
use spec_lang_ir::{FnId, HandlerId, LawId, ModuleId, PretendId, RuleId, StateId, TypeId};
use spec_lang_lir::facts::{Facts, Grown};
use spec_lang_lir::node::{Expr, ExprKind, StmtKind};
use spec_lang_lir::pending::UNPRINTED;
use spec_lang_lir::program::{Body, Field, Info, TypeDef};
use spec_lang_lir::{ClaimId, DTy, LTy, Lir, Prim, walk};
use std::collections::{BTreeMap, BTreeSet};

/// First parts of a module's path that the project has files or directories for, in `src/` or in `test/`.
const TAKEN_PATHS: &[&str] =
    &[PATTERNS, "runtime", "lib", "machine", "program", "main", "app", "support", "pretend", "checks", "run"];

/// Names the files of a module and of its tests use for themselves: imports, and the world a function is given. Nothing
/// a program declares gets one, and no local.
const OWN: &[&str] = &["rt", "check", "w", "_w", "World", "WorldValue", "worldType"];

/// The file of a program's patterns, and what the others import it as. Only a program that has some gives up the name.
pub const PATTERNS: &str = "patterns";

/// [`OWN`], and what else the files of this program need.
pub fn reserved(lir: &Lir) -> impl Iterator<Item = &'static str> {
    OWN.iter().copied().chain((!lir.patterns.is_empty()).then_some(PATTERNS))
}

/// Those of the files around the modules, which read a module through its alias.
const AROUND: &[&str] = &[
    "a",
    "_a",
    "answered",
    "r",
    "v",
    "fx",
    "program",
    "states",
    "pretend",
    "suite",
    "checks",
    "tests",
    "app",
    "engine",
    "kernelTable",
    "waits",
];

/// What every world, and every handler, has beside the program's own.
const WORLD_MEMBERS: &[&str] = &["fx", "save", "restore", "value", "constructor"];
const HANDLER_MEMBERS: &[&str] = &["save", "restore", "told", "copy", "constructor"];

/// Whether the runtime declares the type: core's own that its functions take and give.
pub fn of_runtime(info: &Info) -> bool {
    ["core.Option", "core.Result", "core.Rounding"].contains(&info.qualified.as_str())
}

/// One module's file.
#[derive(Debug)]
pub struct ModuleFile {
    /// `src/todo/board.ts`; empty for `core`, which has none.
    pub path: String,
    /// `test/todo/board.ts`, where its tests are.
    pub tests: String,
    /// The name other files import it under, and its tests.
    pub alias: String,
    pub tests_alias: String,
    /// Every top-level name of the file.
    pub names: BTreeSet<String>,
}

#[derive(Debug)]
pub struct Plan<'l> {
    pub lir: &'l Lir,
    /// Whether an app is printed: its libraries make the calls to the outside, which a test answers at once.
    pub is_app: bool,
    pub facts: Facts,
    pub grown: Grown,
    pub worlds: Worlds,
    modules: Vec<ModuleFile>,
    /// By qualified name: every type, `fn`, rule, constant, law and test.
    declared: BTreeMap<&'l str, String>,
    /// By qualified name: the data beside a `foreign` declaration's function.
    foreign: BTreeMap<&'l str, String>,
    /// By task: the data of its runs in `src/program.ts`.
    runs: BTreeMap<RuleId, String>,
    /// By qualified name: where the results of a `fn` with `@memo` are kept.
    kept: BTreeMap<&'l str, String>,
    /// The claims some write asks on their own, which are values of their module's file.
    claims: BTreeMap<ClaimId, String>,
    states: Vec<String>,
    /// Per type, per variant (one for a record), per field: its property.
    fields: Vec<Vec<Vec<String>>>,
    handlers: Vec<String>,
    /// Per handler, per operation: its method.
    ops: Vec<Vec<String>>,
    /// Per pretend: the class in `test/pretend.ts` that a test names.
    pretends: Vec<String>,
    /// Names in `src/program.ts`, by id.
    rules: Vec<String>,
    fns: Vec<String>,
    laws: Vec<String>,
}

impl<'l> Plan<'l> {
    pub fn new(lir: &'l Lir, is_app: bool) -> Self {
        let mut members = WORLD_MEMBERS.to_vec();
        members.extend(lir.kernel.is_some().then_some("engine"));
        let mut plan = Plan {
            lir,
            is_app,
            facts: Facts::of(lir),
            grown: Grown::of(lir),
            worlds: Worlds::of(lir),
            modules: Vec::new(),
            declared: BTreeMap::new(),
            foreign: BTreeMap::new(),
            runs: BTreeMap::new(),
            kept: BTreeMap::new(),
            claims: BTreeMap::new(),
            states: state_names(lir, "", |n| member(camel(n), &members)),
            fields: lir.types.iter().map(|t| fields_of(&t.def)).collect(),
            handlers: unique(lir.handlers.iter().map(|h| camel(&h.name))),
            ops: lir.handlers.iter().map(|h| methods(h.ops.iter().map(|o| o.name.as_str()))).collect(),
            pretends: pretends(lir),
            rules: Vec::new(),
            fns: Vec::new(),
            laws: Vec::new(),
        };
        let asked = claims_asked(lir);
        // `ab_c` and `abC` are two modules, and spelled alike as a file.
        let mut paths = Unique::new("-");
        for m in &lir.modules {
            let names = plan.name_module(m.id, &asked);
            let path = paths.take(&module_path(&m.name));
            plan.modules.push(ModuleFile {
                path: format!("src/{path}.ts"),
                tests: format!("test/{path}.ts"),
                alias: String::new(),
                tests_alias: String::new(),
                names,
            });
        }
        let mut around = plan.name_aliases();
        plan.name_tests();
        let mut info = |i: &Info, kind: &str| around.take(&(camel(&i.qualified) + kind));
        plan.rules = lir.rules.iter().map(|r| info(&r.info, "Rule")).collect();
        plan.fns = lir.fns.iter().map(|f| info(&f.info, "Fn")).collect();
        let tasks = lir.kernel.iter().flat_map(|k| &k.runs).map(|r| (r.task, &lir.rule(r.task).info));
        plan.runs = tasks.map(|(task, i)| (task, info(i, "Runs"))).collect();
        plan.laws = lir.laws.iter().map(|l| info(&l.info, "Law")).collect();
        plan
    }

    /// Names everything a module declares, each different from the others of its file; every name of the file.
    fn name_module(&mut self, m: ModuleId, asked: &BTreeSet<ClaimId>) -> BTreeSet<String> {
        let lir = self.lir;
        let own = |i: &&'l Info| i.module == m;
        let types: Vec<&Info> = lir.types.iter().map(|t| &t.info).filter(|i| own(i) && !of_runtime(i)).collect();
        let fns = lir.fns.iter().map(|f| &f.info);
        let rules = lir.rules.iter().map(|r| &r.info);
        let consts = lir.consts.iter().map(|c| &c.info);
        let laws = lir.laws.iter().map(|l| &l.info);
        let values: Vec<&Info> = fns.chain(rules).chain(consts).chain(laws).filter(own).collect();

        let mut file = Unique::new("");
        reserved(lir).for_each(|n| file.reserve(n));
        let mut names = BTreeSet::new();
        for (infos, spell) in [(types, pascal as fn(&str) -> String), (values, camel)] {
            for (info, name) in infos.iter().zip(distinct(infos.iter().copied(), "", spell)) {
                let name = file.take(&name);
                names.insert(name.clone());
                self.declared.insert(&info.qualified, name);
            }
        }
        let mut more = |wanted: String| {
            let name = file.take(&wanted);
            names.insert(name.clone());
            name
        };
        let bodies = lir.fns.iter().map(|f| (&f.info, &f.body)).chain(lir.rules.iter().map(|r| (&r.info, &r.body)));
        for (info, body) in bodies.filter(|(i, _)| i.module == m) {
            if matches!(body, Body::Extern(_)) {
                self.foreign
                    .insert(&info.qualified, more(format!("{}Foreign", self.declared[info.qualified.as_str()])));
            }
        }
        for f in lir.fns.iter().filter(|f| f.info.module == m && f.memo.is_some()) {
            let info = &f.info;
            self.kept.insert(&info.qualified, more(format!("{}Kept", self.declared[info.qualified.as_str()])));
        }
        for c in asked.iter().filter(|c| lir.claim(**c).module == m) {
            self.claims.insert(*c, more(claim_word(lir, *c)));
        }
        names
    }

    /// An alias is the last part of the module's path, longer where two modules would share one. Gives the names no other
    /// value of the files around the modules may have.
    fn name_aliases(&mut self) -> Unique {
        let mut taken = Unique::new("");
        reserved(self.lir).chain(AROUND.iter().copied()).for_each(|n| taken.reserve(n));
        self.modules.iter().flat_map(|m| &m.names).for_each(|n| taken.reserve(n));
        for (m, file) in self.lir.modules.iter().zip(&mut self.modules) {
            let parts: Vec<&str> = m.name.split('.').collect();
            let suffixes = (0..parts.len()).rev().map(|k| camel(&parts[k..].join(".")));
            let whole = camel(&m.name);
            let free = suffixes.into_iter().find(|a| !taken.is_taken(a)).unwrap_or(whole);
            file.alias = taken.take(&free);
        }
        self.modules.iter_mut().for_each(|file| file.tests_alias = taken.take(&format!("{}Tests", file.alias)));
        taken
    }

    /// Names every test, each different from the others of its module and from what their file imports.
    fn name_tests(&mut self) {
        for m in &self.lir.modules {
            let mut file = Unique::new("");
            reserved(self.lir).for_each(|n| file.reserve(n));
            self.modules.iter().for_each(|m| file.reserve(&m.alias));
            let tests: Vec<&Info> = self.lir.tests.iter().map(|t| &t.info).filter(|i| i.module == m.id).collect();
            for (info, name) in tests.iter().zip(distinct(tests.iter().copied(), "", camel)) {
                self.declared.insert(&info.qualified, file.take(&name));
            }
        }
    }

    // ---- names ----

    pub fn module(&self, m: ModuleId) -> &ModuleFile {
        &self.modules[m.index()]
    }

    /// `todo.board (todo/board.slg)`.
    pub fn source(&self, m: ModuleId) -> String {
        let module = &self.lir.modules[m.index()];
        if module.path.is_empty() {
            return format!("{}, which no source has: the compiler made it", module.name);
        }
        format!("{} ({}.slg)", module.name, module.name.replace('.', "/"))
    }

    /// Every module whose file is printed, in id order: `core` only where the runtime does not declare all of it.
    pub fn modules(&self) -> impl Iterator<Item = ModuleId> + '_ {
        let core = self.lir.modules.first().filter(|m| self.declares(m.id)).map(|m| m.id);
        core.into_iter().chain(self.lir.modules.iter().skip(1).map(|m| m.id))
    }

    fn declares(&self, m: ModuleId) -> bool {
        let lir = self.lir;
        let types = lir.types.iter().map(|t| &t.info).filter(|i| !of_runtime(i));
        let consts = lir.consts.iter().map(|c| &c.info);
        let rules = lir.rules.iter().map(|r| &r.info);
        let mut all = types.chain(consts).chain(rules).chain(lir.fns.iter().map(|f| &f.info));
        all.any(|i| i.module == m)
    }

    /// The name of a type, `fn`, rule, constant, law or test in its file.
    pub fn name(&self, info: &Info) -> &str {
        self.declared.get(info.qualified.as_str()).map_or("", String::as_str)
    }

    pub fn foreign(&self, info: &Info) -> &str {
        self.foreign.get(info.qualified.as_str()).map_or("", String::as_str)
    }

    pub fn runs(&self, task: RuleId) -> &str {
        self.runs.get(&task).map_or("", String::as_str)
    }

    /// Where the results of a `fn` with `@memo` are kept.
    pub fn kept(&self, info: &Info) -> Option<&str> {
        self.kept.get(info.qualified.as_str()).map(String::as_str)
    }

    /// The claim's own value, when some write asks it apart from its type.
    pub fn claim(&self, c: ClaimId) -> Option<&str> {
        self.claims.get(&c).map(String::as_str)
    }

    pub fn state(&self, s: StateId) -> &str {
        &self.states[s.index()]
    }

    pub fn handler(&self, h: HandlerId) -> &str {
        &self.handlers[h.index()]
    }

    pub fn op(&self, h: HandlerId, op: usize) -> &str {
        self.ops[h.index()].get(op).map_or("", String::as_str)
    }

    pub fn pretend(&self, p: PretendId) -> &str {
        &self.pretends[p.index()]
    }

    /// The property of field `index` of variant `tag` (0 for a record) of `ty`.
    pub fn field(&self, ty: TypeId, tag: usize, index: usize) -> &str {
        // The runtime declares `Option` and `Result`.
        if ty == self.lir.option_type || ty == self.lir.result_type && tag == 0 {
            return "value";
        }
        if ty == self.lir.result_type {
            return "error";
        }
        self.fields[ty.index()].get(tag).and_then(|v| v.get(index)).map_or("", String::as_str)
    }

    /// What a field of a record is called here, by its name in the program.
    pub fn field_named(&self, ty: &LTy, name: &str) -> &str {
        let LTy::Named(id) = ty else { return UNPRINTED };
        let TypeDef::Record { fields } = &self.lir.ty(*id).def else { return UNPRINTED };
        fields.iter().position(|f| f.name == name).map_or(UNPRINTED, |i| self.field(*id, 0, i))
    }

    pub fn fields(&self, ty: TypeId, tag: usize) -> &[String] {
        self.fields[ty.index()].get(tag).map_or(&[], Vec::as_slice)
    }

    pub fn rule_info(&self, r: RuleId) -> &str {
        &self.rules[r.index()]
    }

    pub fn fn_info(&self, f: FnId) -> &str {
        &self.fns[f.index()]
    }

    pub fn law_info(&self, l: LawId) -> &str {
        &self.laws[l.index()]
    }
}

fn unique(names: impl Iterator<Item = String>) -> Vec<String> {
    let mut taken = Unique::new("");
    names.map(|n| taken.take(&n)).collect()
}

/// `PostKept` for the pretend `Kept` of the handler `post`: no handler's type, nor the class of the one that answers for it
/// unasked.
fn pretends(lir: &Lir) -> Vec<String> {
    let mut taken = Unique::new("");
    for h in &lir.handlers {
        taken.reserve(handler_type(&h.name));
        taken.reserve(unasked_class(&h.name));
    }
    lir.pretends.iter().map(|p| taken.take(&(pascal(&lir.handler(p.handler).name) + &pascal(&p.name)))).collect()
}

/// The name, with `_` after it when the class it is a member of has one of its own.
fn member(name: String, own: &[&str]) -> String {
    spec_lang_emit::names::unreserved(name, own)
}

fn methods<'a>(ops: impl Iterator<Item = &'a str>) -> Vec<String> {
    unique(ops.map(|o| member(camel(o), HANDLER_MEMBERS)))
}

/// The property of each field, by variant. Variants that have a field in common have its property in common: `f.class_`
/// is read without knowing which one `f` is.
fn fields_of(def: &TypeDef) -> Vec<Vec<String>> {
    let (variants, own): (Vec<&[Field]>, &[&str]) = match def {
        TypeDef::Record { fields } => (vec![fields], &[]),
        TypeDef::Sum { variants } => (variants.iter().map(|v| v.fields.as_slice()).collect(), &["kind"]),
        TypeDef::Alias { .. } | TypeDef::RuleSet { .. } | TypeDef::Template => return Vec::new(),
    };
    let mut taken = Unique::new("");
    let mut props = BTreeMap::new();
    let mut prop = |f: &Field| -> String {
        let made = props.entry(f.name.clone()).or_insert_with(|| taken.take(&member(camel(&f.name), own)));
        made.clone()
    };
    variants.into_iter().map(|fields| fields.iter().map(&mut prop).collect()).collect()
}

/// `todo.board` as `todo/board`.
fn module_path(name: &str) -> String {
    let mut parts: Vec<String> = name.split('.').map(kebab).collect();
    if let Some(first) = parts.first_mut()
        && TAKEN_PATHS.contains(&first.as_str())
    {
        first.push_str("-module");
    }
    parts.join("/")
}

/// The claims a write asks without the rest of their type: those around the place, and those on the value an
/// operation changes in place ([`changed_claims`]).
fn claims_asked(lir: &Lir) -> BTreeSet<ClaimId> {
    let mut out = BTreeSet::new();
    let mut write = |s: &spec_lang_lir::node::Stmt| match &s.kind {
        StmtKind::Assign { place, .. } => out.extend(place.around.iter().map(|(_, c)| *c)),
        StmtKind::Mutate { place, .. } => {
            out.extend(place.around.iter().map(|(_, c)| *c));
            out.extend(place.check.iter().flat_map(|d| changed_claims(lir, d).0));
        }
        _ => {}
    };
    lir.tests.iter().for_each(|t| walk::stmts(&t.body, &mut write));
    // Every other statement is in a block some expression holds.
    walk::program_exprs(lir, &mut |e| {
        if matches!(e.kind, ExprKind::Block(_) | ExprKind::Lambda(_)) {
            walk::stmts(e, &mut write);
        }
    });
    out
}

/// `spanClaim` for the claim of `type Span = Raw where ...`; `claim` for one written elsewhere.
fn claim_word(lir: &Lir, c: ClaimId) -> String {
    let of_type = lir.types.iter().find(|t| match &t.def {
        TypeDef::Alias { of } => own_claims(of).contains(&c),
        TypeDef::Record { .. } | TypeDef::Sum { .. } | TypeDef::RuleSet { .. } | TypeDef::Template => false,
    });
    of_type.map_or_else(|| "claim".to_string(), |t| camel(&t.info.name) + "Claim")
}

/// The claims written on the type itself, innermost first.
fn own_claims(d: &DTy) -> Vec<ClaimId> {
    match d {
        DTy::Where(base, c) => {
            let mut claims = own_claims(base);
            claims.push(*c);
            claims
        }
        _ => Vec::new(),
    }
}

/// The claims on a value as a whole, innermost first, and its type without them: what a change of one item leaves to
/// ask, besides that item.
pub fn changed_claims<'d>(lir: &'d Lir, d: &'d DTy) -> (Vec<ClaimId>, &'d DTy) {
    match d {
        DTy::Where(base, c) => {
            let (mut claims, base) = changed_claims(lir, base);
            claims.push(*c);
            (claims, base)
        }
        DTy::Named(t) => match &lir.ty(*t).def {
            TypeDef::Alias { of } => changed_claims(lir, of),
            TypeDef::Record { .. } | TypeDef::Sum { .. } | TypeDef::RuleSet { .. } | TypeDef::Template => {
                (Vec::new(), d)
            }
        },
        _ => (Vec::new(), d),
    }
}

/// A literal a constant can hold without computing anything.
pub fn is_literal(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Bool(_) | ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Text(_) | ExprKind::Unit => true,
        ExprKind::Prim { op: Prim::IntNeg, args, .. } => {
            matches!(args.as_slice(), [Expr { kind: ExprKind::Int(_), .. }])
        }
        _ => false,
    }
}
