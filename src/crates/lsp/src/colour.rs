//! What each name of a document is, by what it means: the syntax alone cannot tell a state from a constant, or a call
//! of a rule from one of a `fn`.

use crate::nodes::{self, Node};
use crate::view::View;
use spec_lang_ir::{DeclRef, ExprKind, NameTarget, OpKind, Stmt, StmtKind};
use spec_lang_syntax::{Span, ast};
use spec_lang_types::Member;
use spec_lang_verbs::names::{Slot, expressions_in, slots_in, statements_in};
use spec_lang_wire::{Json, Object};
use std::collections::{BTreeMap, BTreeSet};

/// The types of the protocol that are used, in the order of the legend.
const TYPES: [&str; 11] = [
    "namespace",
    "type",
    "enumMember",
    "variable",
    "parameter",
    "property",
    "function",
    "method",
    "event",
    "decorator",
    "keyword",
];

/// The modifiers, each a bit. `static` is a state: a place that outlives the call. `modification` stands on a word that
/// writes, and on the name of what changes the world: a rule or a task.
const MODIFIERS: [&str; 5] = ["declaration", "readonly", "static", "modification", "defaultLibrary"];
const DECLARATION: u32 = 1;
const READONLY: u32 = 1 << 1;
const STATIC: u32 = 1 << 2;
const MODIFICATION: u32 = 1 << 3;
const LIBRARY: u32 = 1 << 4;

type Colour = (&'static str, u32);

pub(crate) fn legend() -> Object {
    Object::new().set("tokenTypes", Json::from_iter(TYPES)).set("tokenModifiers", Json::from_iter(MODIFIERS))
}

/// `textDocument/semanticTokens/full`: the names. Their data is five numbers each, counted from the one before.
pub(crate) fn tokens(v: &View<'_>) -> Json {
    let mut data: Vec<Json> = Vec::new();
    let mut last = (0, 0);
    let mut end = 0;
    for (span, (kind, modifiers)) in names(v) {
        let Some((lo, hi)) = v.now(span).filter(|(lo, _)| *lo >= end) else { continue };
        let (at, until) = (v.lines.place(lo), v.lines.place(hi));
        let Some(number) = TYPES.iter().position(|t| *t == kind).filter(|_| at.0 == until.0 && at.1 < until.1) else {
            continue;
        };
        let column = if at.0 == last.0 { at.1 - last.1 } else { at.1 };
        data.extend([at.0 - last.0, column, until.1 - at.1, number].map(Json::from));
        data.push(modifiers.into());
        (last, end) = (at, hi);
    }
    Object::new().set("data", data).into()
}

/// The names of a file in their order, each with what it is.
fn names(v: &View<'_>) -> impl Iterator<Item = (Span, Colour)> {
    let p = v.p;
    let mut out: BTreeMap<u32, (Span, Colour)> = BTreeMap::new();
    let mut add = |span: Span, colour: Colour| {
        out.entry(span.lo).or_insert((span, colour));
    };
    let writes = written(v);
    let Binds { params, mutable } = Binds::of(v);
    for (slot, word) in slots_in(p, v.file) {
        let kind = if matches!(slot, Slot::Param(..)) { "parameter" } else { "property" };
        add(word, (kind, DECLARATION | READONLY));
    }
    let whole = Span::new(v.file, 0, u32::MAX);
    for n in p.names_in(whole) {
        let (kind, mut modifiers) = match n.to {
            NameTarget::Decl(d) => {
                let info = p.info(d);
                let (kind, modifiers) = declared(d);
                let library = if p.module(info.module).library.is_some() || p.is_core(info) { LIBRARY } else { 0 };
                (kind, modifiers | library | if info.name_span == n.span { DECLARATION } else { 0 })
            }
            NameTarget::Variant(..) => ("enumMember", READONLY),
            NameTarget::Module(_) => ("namespace", 0),
            NameTarget::Op(e) => {
                let changes = p.effect_op(e).is_some_and(|op| op.kind == OpKind::Rule);
                ("method", LIBRARY | if changes { MODIFICATION } else { 0 })
            }
            NameTarget::Local(bound) => {
                let is_param = params.contains(&bound.lo);
                let is_var = mutable.contains(&bound.lo);
                let binds = if bound == n.span { DECLARATION } else { 0 };
                (if is_param { "parameter" } else { "variable" }, binds | if is_var { 0 } else { READONLY })
            }
        };
        if writes.contains(&n.span.lo) {
            modifiers = modifiers & !READONLY | MODIFICATION;
        }
        add(n.span, (kind, modifiers));
    }
    for e in expressions_in(p, v.file) {
        let (ExprKind::Prop { recv, name } | ExprKind::Method { recv, name, .. }) = &e.kind else { continue };
        let colour = match v.typed.member(e) {
            Some(Member::Field { .. } | Member::VariantField { .. } | Member::GroupItem(_)) => ("property", READONLY),
            Some(Member::EventArg { .. }) => ("parameter", READONLY),
            Some(Member::Decl(_)) => ("method", 0),
            Some(Member::Core(_)) if matches!(e.kind, ExprKind::Method { .. }) => ("method", LIBRARY),
            Some(Member::Core(_) | Member::Trace) => ("property", READONLY | LIBRARY),
            // A state is among the names.
            Some(Member::WorldState(_)) | None => continue,
        };
        if let Some(word) = word_behind(v, recv.span, name) {
            add(word, colour);
        }
    }
    out.into_values()
}

/// Where the words stand that a statement of the file writes through: `tasks` of `tasks[no] = task;`.
pub(crate) fn written(v: &View<'_>) -> BTreeSet<u32> {
    let place = |s: &Stmt| match &s.kind {
        StmtKind::Assign { place, .. } | StmtKind::Mutate { place, .. } | StmtKind::MemberCall { place, .. } => {
            Some(place.span.lo)
        }
        _ => None,
    };
    statements_in(v.p, v.file).filter_map(place).collect()
}

/// Where the names stand that the parameters of a file declare, and those that a `var` binds.
#[derive(Default)]
struct Binds {
    params: BTreeSet<u32>,
    mutable: BTreeSet<u32>,
}

impl Binds {
    fn of(v: &View<'_>) -> Binds {
        let mut out = Binds::default();
        nodes::walk(v.tree, &mut |node| match node {
            Node::Param(x) => {
                out.params.insert(x.name.span.lo);
            }
            Node::Stmt(ast::Stmt { kind: ast::StmtKind::Let { mutable: true, name, .. }, .. }) => {
                out.mutable.insert(name.span.lo);
            }
            _ => {}
        });
        out
    }
}

/// The word `name` behind a value and its dot.
fn word_behind(v: &View<'_>, value: Span, name: &str) -> Option<Span> {
    let text = v.p.sources.get(v.file)?.text.get(value.hi as usize..)?;
    let is_part = |c: char| c.is_alphanumeric() || c == '_';
    // The value may stand in brackets, which are no part of it.
    let at = text.find(is_part)?;
    let lo = value.hi + u32::try_from(at).ok()?;
    let word = Span::new(value.file, lo, lo + u32::try_from(name.len()).ok()?);
    (v.p.snippet(word) == name).then_some(word)
}

fn declared(d: DeclRef) -> Colour {
    match d {
        DeclRef::Type(_) | DeclRef::Flow(_) | DeclRef::App(_) => ("type", 0),
        DeclRef::Const(_) => ("variable", READONLY),
        DeclRef::State(_) => ("variable", STATIC),
        DeclRef::Fn(_) | DeclRef::Test(_) | DeclRef::Law(_) => ("function", 0),
        DeclRef::Rule(_) => ("function", MODIFICATION),
        DeclRef::Event(_) => ("event", 0),
        DeclRef::Handler(_) | DeclRef::Pretend(_) | DeclRef::Device(_) => ("namespace", 0),
        DeclRef::Note(_) => ("decorator", 0),
        DeclRef::Kind(_) => ("keyword", 0),
    }
}
