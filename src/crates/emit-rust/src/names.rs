//! Rust names for the LIR's declarations. A name of the program becomes another only by [`ident`], which never makes
//! two into one; names the printer makes up itself (`BoardNameHolds`, an event's variant) are told apart where they
//! stand, by `spec_lang_emit::names`.

use spec_lang_emit::names::{Unique, distinct, pascal, screaming, snake, state_names, value_word};
use spec_lang_ir::{ConstId, HandlerId, ModuleId, RuleId, StateId, TypeId};
use spec_lang_lir::node::{Expr, ExprKind};
use spec_lang_lir::{ClaimId, DTy, Info, LTy, Lir, Prim, TypeDecl, TypeDef};
use std::collections::BTreeMap;

const KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "dyn", "else", "enum", "extern", "false", "fn", "for", "gen",
    "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "static", "struct",
    "trait", "true", "type", "unsafe", "use", "where", "while", "abstract", "become", "box", "do", "final", "macro",
    "override", "priv", "try", "typeof", "unsized", "virtual", "yield",
];

/// Names the printer uses in every body (the machine, the runtime), what a printed file imports, and what cannot be a
/// raw identifier.
const RESERVED: &[&str] = &[
    "m", "rt", "rng", "pools", "crate", "self", "super", "Self", "core", "std", "BTreeMap", "BTreeSet", "Failure",
    "Fun", "Int", "Machine", "Never", "Opt", "R", "Range", "Show",
];

/// Files at the root of a printed project: a module of the program has another name. (`rt` is reserved everywhere.)
const ROOT: &[&str] =
    &["bin", "checks", "conform", "draw", "lib", "libs", "machine", "main", "manifest", "patterns", "units"];

/// Values of Rust's own that every body names.
const VALUES: &[&str] = &["Err", "None", "Ok", "Some"];

/// Rust's own types that a printed module names: a type of the program has another name, a variant may share it.
const TYPES: &[&str] = &["Box", "Option", "Result", "String", "Vec"];

/// The name with one `_` more when it is one of `ours`, whatever `_` it already ends with: `m` is `m_`, `m_` is `m__`.
/// So no name of the program is one of `ours`, and no two become one.
fn apart(name: &str, ours: impl Fn(&str) -> bool) -> String {
    if ours(name.trim_end_matches('_')) { format!("{name}_") } else { name.to_string() }
}

/// `tmp1`, `tmp_left`: a value the printer or the lowering binds.
fn is_temporary(name: &str) -> bool {
    let rest = name.strip_prefix("tmp");
    rest.is_some_and(|r| r.starts_with('_') || !r.is_empty() && r.chars().all(|c| c.is_ascii_digit()))
}

/// The Rust identifier of a name of the program: keywords raw, `$left` (a temporary of the lowering) as `tmp_left`.
pub fn ident(name: &str) -> String {
    if let Some(temporary) = name.strip_prefix('$') {
        return format!("tmp_{temporary}");
    }
    raw(apart(name, |n| RESERVED.contains(&n) || VALUES.contains(&n) || is_temporary(n)))
}

/// Whether it is the language's six ways to round, which the runtime has.
pub fn is_rounding(t: &TypeDecl) -> bool {
    t.info.qualified == "core.Rounding"
}

/// A variant's identifier: it stands only behind its enum's name.
fn variant(name: &str) -> String {
    raw(apart(&pascal(name), |n| RESERVED.contains(&n)))
}

fn raw(name: String) -> String {
    if KEYWORDS.contains(&name.as_str()) { format!("r#{name}") } else { name }
}

/// An identifier as part of a longer one: without `r#`.
pub fn bare(ident: &str) -> &str {
    ident.trim_start_matches("r#")
}

#[derive(Debug)]
pub struct Names {
    /// Module path segments, by `ModuleId`.
    modules: Vec<Vec<String>>,
    types: Vec<String>,
    /// Per type, its variants.
    variants: Vec<Vec<String>>,
    consts: Vec<String>,
    claims: Vec<String>,
    /// World field per state.
    states: Vec<String>,
    /// Event variant per rule.
    events: Vec<String>,
    /// Reply payload variants, by result type.
    outs: BTreeMap<LTy, String>,
    /// Per handler, its field of the machine and its operations' functions.
    handlers: Vec<(String, Vec<String>)>,
}

/// Whether a constant is a literal, printed as a Rust `const`.
pub fn is_literal(lir: &Lir, c: ConstId) -> bool {
    let c = lir.constant(c);
    match &c.value.kind {
        ExprKind::Int(_) | ExprKind::Float(_) => c.ty != LTy::Regex,
        ExprKind::Bool(_) => true,
        ExprKind::Text(_) => c.ty == LTy::Text,
        ExprKind::Prim { op, args, .. } => negative(*op, args, &c.ty).is_some(),
        _ => false,
    }
}

/// The number that a `-` before a literal makes.
pub fn negative(op: Prim, args: &[Expr], ty: &LTy) -> Option<i128> {
    match (op, args) {
        (Prim::IntNeg, [Expr { kind: ExprKind::Int(n), ty: LTy::Int, .. }]) if *ty == LTy::Int => n.checked_neg(),
        _ => None,
    }
}

/// The names in one module of what the printer gives a name of its own: constants, a literal's `MAX_SEATS` and the
/// function `move_table` of any other, and claims (`board_name_holds`), apart from each other and from every declaration
/// there.
fn made_up(lir: &Lir, module: ModuleId, consts: &mut [String], claims: &mut [String]) {
    let here = |i: &&Info| i.module == module;
    let mut taken = Unique::new("_");
    let functions = lir.fns.iter().map(|f| &f.info).chain(lir.rules.iter().map(|r| &r.info));
    let checks = lir.tests.iter().map(|t| &t.info).chain(lir.laws.iter().map(|l| &l.info));
    functions.chain(checks).filter(here).for_each(|i| taken.reserve(ident(&i.name)));

    let own: Vec<(usize, &Info)> = lir.consts.iter().map(|c| &c.info).enumerate().filter(|(_, i)| here(i)).collect();
    let (literal, computed): (Vec<_>, Vec<_>) = own.into_iter().partition(|(i, _)| is_literal(lir, ConstId(*i as u32)));
    let functions = distinct(computed.iter().map(|(_, info)| *info), "_", |n| ident(&snake(n)));
    for ((i, _), name) in computed.iter().zip(functions) {
        consts[*i] = taken.take(&name);
    }
    let spelled = distinct(literal.iter().map(|(_, info)| *info), "_", |n| ident(&screaming(n)));
    for ((i, _), name) in literal.iter().zip(spelled) {
        consts[*i] = taken.take(&name);
    }
    for i in (0..lir.claims.len()).filter(|i| lir.claims[*i].module == module) {
        let of_alias = lir.types.iter().find(|t| {
            t.info.module == module
                && matches!(&t.def, TypeDef::Alias { of: DTy::Where(_, x) } if *x == ClaimId(i as u32))
        });
        let name = of_alias.map_or_else(|| format!("claim{i}"), |t| format!("{}_holds", snake(&t.info.name)));
        claims[i] = taken.take(&ident(&name));
    }
}

impl Names {
    pub fn new(lir: &Lir) -> Self {
        let module = |name: &str| name.split('.').map(|s| apart(&ident(s), |n| ROOT.contains(&n))).collect();
        let types = lir.types.iter().map(|t| ident(&apart(&t.info.name, |n| TYPES.contains(&n)))).collect();
        let variants = lir.types.iter().map(|t| match &t.def {
            // The runtime's own (`Cx::rounding`).
            TypeDef::Sum { variants } if is_rounding(t) => {
                variants.iter().map(|v| spec_lang_emit::names::pascal(&v.name)).collect()
            }
            TypeDef::Sum { variants } => {
                let mut taken = Unique::new("_");
                variants.iter().map(|v| taken.take(&variant(&v.name))).collect()
            }
            TypeDef::Record { .. } | TypeDef::Alias { .. } | TypeDef::RuleSet { .. } | TypeDef::Template => Vec::new(),
        });
        let (mut consts, mut claims) = (vec![String::new(); lir.consts.len()], vec![String::new(); lir.claims.len()]);
        lir.modules.iter().for_each(|m| made_up(lir, m.id, &mut consts, &mut claims));

        let mut outs = BTreeMap::new();
        let mut taken = Unique::new("");
        for r in &lir.rules {
            outs.entry(r.result.clone()).or_insert_with(|| taken.take(&pascal(&value_word(lir, &r.result))));
        }
        let (mut fields, mut operations) = (Unique::new("_"), Unique::new("_"));
        let handlers = lir.handlers.iter().map(|h| {
            let ops = h.ops.iter().map(|o| operations.take(&ident(&format!("{}_{}", h.name, o.name)))).collect();
            (fields.take(&ident(&h.name)), ops)
        });
        Names {
            modules: lir.modules.iter().map(|m| module(&m.name)).collect(),
            types,
            variants: variants.collect(),
            consts,
            claims,
            states: state_names(lir, "_", |n| ident(&n.replace('.', "_"))),
            events: distinct(lir.rules.iter().map(|r| &r.info), "", variant),
            outs,
            handlers: handlers.collect(),
        }
    }

    pub fn module(&self, m: ModuleId) -> &[String] {
        &self.modules[m.index()]
    }

    /// The path of `item` of module `of`, written from module `from` (`None`: the crate root's files).
    pub fn path(&self, from: Option<ModuleId>, of: ModuleId, item: &str) -> String {
        if from == Some(of) {
            return item.to_string();
        }
        format!("crate::{}::{item}", self.modules[of.index()].join("::"))
    }

    pub fn ty(&self, t: TypeId) -> &str {
        &self.types[t.index()]
    }

    pub fn variant(&self, t: TypeId, tag: u32) -> &str {
        self.variants[t.index()].get(tag as usize).map_or("Unknown", String::as_str)
    }

    pub fn constant(&self, c: ConstId) -> &str {
        &self.consts[c.index()]
    }

    pub fn claim(&self, c: ClaimId) -> &str {
        &self.claims[c.index()]
    }

    pub fn state(&self, s: StateId) -> &str {
        &self.states[s.index()]
    }

    pub fn event(&self, r: RuleId) -> &str {
        &self.events[r.index()]
    }

    /// The machine's field for a handler's pretend state.
    pub fn handler(&self, h: HandlerId) -> &str {
        &self.handlers[h.index()].0
    }

    /// The function that performs an operation.
    pub fn op(&self, h: HandlerId, op: u32) -> &str {
        self.handlers[h.index()].1.get(op as usize).map_or("unknown", String::as_str)
    }

    pub fn out(&self, t: &LTy) -> Option<&str> {
        self.outs.get(t).map(String::as_str)
    }

    pub fn outs(&self) -> impl Iterator<Item = (&LTy, &String)> {
        self.outs.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_of_the_program_is_never_the_printers_nor_anothers() {
        let written = ["m", "m_", "m__", "tmp1", "tmp1_", "tmp_left", "type", "type_", "self", "self_", "n", "tmpfile"];
        let printed: Vec<String> = written.iter().map(|n| ident(n)).collect();
        assert_eq!(
            printed,
            ["m_", "m__", "m___", "tmp1_", "tmp1__", "tmp_left_", "r#type", "type_", "self_", "self__", "n", "tmpfile"]
        );
        assert_eq!(ident("$left"), "tmp_left");
    }
}
