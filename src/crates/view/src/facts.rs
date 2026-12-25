//! What every projection reads off the IR: the declarations by qualified
//! name, and for each one what it calls, reads, writes, constructs and names.
//!
//! Nothing here runs a rule. A read or write is one that is written in the
//! body (or in a `fn` or `rule` the body calls), so the sets are what the
//! declaration can touch, not what one run does touch.

use spec_lang_ir::refs::{self, Phase, RefKind};
use spec_lang_ir::{
    Block, DeclRef, Expect, Expr, Place, PlaceRoot, PlaceStep, Program, Stmt, StmtKind, Ty, TyText, TypeDef, TypeId,
};
use spec_lang_syntax::Span;
use std::collections::{BTreeSet, HashMap};

use crate::text;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Type,
    Const,
    State,
    Fn,
    Rule,
    Test,
    Law,
    App,
    Event,
    Flow,
    Handler,
    Note,
    Kind,
    Device,
}

impl Kind {
    /// In the order they are listed.
    pub const ALL: [Kind; 14] = [
        Kind::Type,
        Kind::Const,
        Kind::State,
        Kind::Fn,
        Kind::Rule,
        Kind::Test,
        Kind::Law,
        Kind::App,
        Kind::Event,
        Kind::Flow,
        Kind::Handler,
        Kind::Note,
        Kind::Kind,
        Kind::Device,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Type => "type",
            Kind::Const => "const",
            Kind::State => "state",
            Kind::Fn => "fn",
            Kind::Rule => "rule",
            Kind::Test => "test",
            Kind::Law => "law",
            Kind::App => "app",
            Kind::Event => "event",
            Kind::Flow => "flow",
            Kind::Handler => "handler",
            Kind::Note => "note",
            Kind::Kind => "kind",
            Kind::Device => "device",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Target {
    /// An index into [`Facts::decls`].
    Decl(usize),
    /// A library handler's operation (`out.line`, `out.text`): the world outside.
    Out,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Ref {
    pub kind: RefKind,
    pub to: Target,
    pub phase: Phase,
}

#[derive(Debug)]
pub struct Decl {
    pub r: DeclRef,
    pub kind: Kind,
    /// Dotted module name.
    pub module: String,
    pub name: String,
    /// `module.name`.
    pub qname: String,
    /// `qname` as an identifier, unique among declarations.
    pub id: String,
    pub is_pub: bool,
    pub why: Option<String>,
    pub span: Span,
    /// Every reference written in it, in source order, each once; none to the core library.
    pub refs: Vec<Ref>,
}

/// The state a declaration can touch, through everything it calls.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Touch {
    /// States read anywhere (indexes into [`Facts::decls`]).
    pub reads: BTreeSet<usize>,
    /// States read by `@guard` clauses: all a refused call reads.
    pub guard_reads: BTreeSet<usize>,
    pub writes: BTreeSet<usize>,
    /// Requests the outside effect `out.line`.
    pub out: bool,
}

#[derive(Debug)]
pub struct Facts<'p> {
    pub p: &'p Program,
    pub decls: Vec<Decl>,
    index: HashMap<DeclRef, usize>,
    unique: Vec<bool>,
}

fn kind_of(r: DeclRef) -> Kind {
    match r {
        DeclRef::Type(_) => Kind::Type,
        DeclRef::Const(_) => Kind::Const,
        DeclRef::State(_) => Kind::State,
        DeclRef::Fn(_) => Kind::Fn,
        DeclRef::Rule(_) => Kind::Rule,
        DeclRef::Test(_) => Kind::Test,
        DeclRef::Law(_) => Kind::Law,
        DeclRef::App(_) => Kind::App,
        DeclRef::Event(_) => Kind::Event,
        DeclRef::Flow(_) => Kind::Flow,
        DeclRef::Handler(_) | DeclRef::Pretend(_) => Kind::Handler,
        DeclRef::Note(_) => Kind::Note,
        DeclRef::Kind(_) => Kind::Kind,
        DeclRef::Device(_) => Kind::Device,
    }
}

impl<'p> Facts<'p> {
    /// Read every declaration of every module with a file, in module then source order.
    pub fn of(p: &'p Program) -> Self {
        let mut decls = Vec::new();
        let mut index = HashMap::new();
        let mut ids = text::Ids::new();
        for m in p.modules.iter().filter(|m| !m.path.is_empty()) {
            for &r in &m.decls {
                let i = p.info(r);
                let qname = format!("{}.{}", m.name, i.name);
                index.insert(r, decls.len());
                decls.push(Decl {
                    r,
                    kind: kind_of(r),
                    module: m.name.clone(),
                    name: i.name.clone(),
                    id: ids.fresh(&qname),
                    qname,
                    is_pub: i.is_pub,
                    why: i.why.clone(),
                    span: i.span,
                    refs: Vec::new(),
                });
            }
        }
        let unique = decls.iter().map(|d| decls.iter().filter(|o| o.name == d.name).count() == 1).collect();
        let mut facts = Facts { p, decls, index, unique };
        for i in 0..facts.decls.len() {
            let refs = refs::refs_of(p, facts.decls[i].r).into_iter().filter_map(|r| {
                let to = match r.to {
                    refs::Target::Decl(d) => Target::Decl(facts.index_of(d)?),
                    refs::Target::Out => Target::Out,
                };
                Some(Ref { kind: r.kind, to, phase: r.phase })
            });
            facts.decls[i].refs = refs.collect();
        }
        facts
    }

    pub fn index_of(&self, r: DeclRef) -> Option<usize> {
        self.index.get(&r).copied()
    }

    /// The bare name where no other declaration has it, else the qualified name.
    pub fn short(&self, i: usize) -> &str {
        let d = &self.decls[i];
        if self.unique[i] { &d.name } else { &d.qname }
    }

    /// The bare name of the declaration `r`, or its qualified name when the bare one is shared.
    pub fn short_of(&self, r: DeclRef) -> String {
        match self.index_of(r) {
            Some(i) => self.short(i).to_string(),
            None => self.p.info(r).name.clone(),
        }
    }

    /// Module names with a file, in program order.
    pub fn modules(&self) -> Vec<&'p str> {
        self.p.modules.iter().filter(|m| !m.path.is_empty()).map(|m| m.name.as_str()).collect()
    }

    /// Find a declaration by qualified name, by a dotted suffix of it
    /// (`board.done`), or by bare name. `Err` lists the candidates when
    /// several match and is empty when none does.
    pub fn find(&self, name: &str) -> Result<usize, Vec<String>> {
        if let Some(i) = self.decls.iter().position(|d| d.qname == name) {
            return Ok(i);
        }
        let suffix = format!(".{name}");
        let hits: Vec<usize> = (0..self.decls.len()).filter(|&i| self.decls[i].qname.ends_with(&suffix)).collect();
        match hits.as_slice() {
            [one] => Ok(*one),
            many => Err(many.iter().map(|&i| self.decls[i].qname.clone()).collect()),
        }
    }

    /// `todo/model.slg:12`: the file by module name, so no local path is printed.
    pub fn location(&self, i: usize) -> String {
        let d = &self.decls[i];
        format!("{}:{}", module_file(&d.module), self.p.location(d.span).line)
    }

    /// A span's source on one line.
    pub fn src(&self, span: Span) -> String {
        text::one_line(self.p.snippet(span))
    }

    /// The state a declaration can touch, following calls of `fn`s and `rule`s.
    pub fn touch(&self, i: usize) -> Touch {
        let mut t = Touch::default();
        let mut seen = BTreeSet::new();
        self.touch_into(i, false, &mut seen, &mut t);
        let mut g = Touch::default();
        let mut seen = BTreeSet::new();
        self.touch_into(i, true, &mut seen, &mut g);
        t.guard_reads = g.reads;
        t
    }

    fn touch_into(&self, i: usize, guards_only: bool, seen: &mut BTreeSet<usize>, t: &mut Touch) {
        if !seen.insert(i) {
            return;
        }
        for r in &self.decls[i].refs {
            let is_guard = matches!(r.phase, Phase::Access | Phase::Guard);
            if r.phase == Phase::Cases || r.phase == Phase::Signature || (guards_only && !is_guard) {
                continue;
            }
            match (r.kind, r.to) {
                (RefKind::Reads, Target::Decl(s)) if self.decls[s].kind == Kind::State => {
                    t.reads.insert(s);
                }
                (RefKind::Writes, Target::Decl(s)) => {
                    t.writes.insert(s);
                }
                (RefKind::Emits, Target::Out) => t.out = true,
                (RefKind::Calls, Target::Decl(c)) => self.touch_into(c, false, seen, t),
                _ => {}
            }
        }
    }

    /// A type as it is written, names resolved to their declarations.
    pub fn ty_text(&self, ty: &Ty) -> String {
        TyText { p: self.p, name: &|d| self.short_of(d), claim: &text::one_line }.ty(ty)
    }

    /// The type under claims and aliases: `Title` gives `Text`, `Task` stays `Task`.
    pub fn underlying<'a>(&'a self, ty: &'a Ty) -> &'a Ty {
        let mut t = ty.strip_claims();
        for _ in 0..64 {
            match t {
                Ty::Named(id, _) => match &self.p.ty(*id).def {
                    TypeDef::Alias(inner) => t = inner.strip_claims(),
                    _ => return t,
                },
                _ => return t,
            }
        }
        t
    }

    /// The sum type a type is, if it is one.
    pub fn sum_of(&self, ty: &Ty) -> Option<TypeId> {
        match self.underlying(ty) {
            Ty::Named(id, _) if matches!(self.p.ty(*id).def, TypeDef::Sum(_)) => Some(*id),
            _ => None,
        }
    }

    /// The record type a type is, if it is one.
    pub fn record_of(&self, ty: &Ty) -> Option<TypeId> {
        match self.underlying(ty) {
            Ty::Named(id, _) if matches!(self.p.ty(*id).def, TypeDef::Record(_)) => Some(*id),
            _ => None,
        }
    }

    pub fn variant_name(&self, ty: TypeId, tag: u32) -> String {
        match &self.p.ty(ty).def {
            TypeDef::Sum(vs) => vs.get(tag as usize).map_or_else(|| format!("#{tag}"), |v| v.name.clone()),
            _ => format!("#{tag}"),
        }
    }

    /// The type of the value a place holds: the state's type, then one step per
    /// index or field. `None` where the IR does not say (a local, a dynamic step).
    pub fn place_ty(&self, place: &Place) -> Option<&Ty> {
        let PlaceRoot::State(s) = &place.root else {
            return None;
        };
        let mut ty = &self.p.state(*s).ty;
        for step in &place.path {
            ty = match (step, self.underlying(ty)) {
                (PlaceStep::Index(_), Ty::Map(_, v)) => v,
                (PlaceStep::Index(_), Ty::List(t)) => t,
                (PlaceStep::Field(f), Ty::Named(id, _)) => match &self.p.ty(*id).def {
                    TypeDef::Record(fields) => &fields.iter().find(|x| &x.name == f)?.ty,
                    _ => return None,
                },
                _ => return None,
            };
        }
        Some(ty)
    }
}

/// `todo.model` is `todo/model.slg`.
pub fn module_file(module: &str) -> String {
    format!("{}.slg", module.replace('.', "/"))
}

/// Every statement of a block, nested blocks included, in source order.
pub fn each_stmt<'a>(b: &'a Block, out: &mut Vec<&'a Stmt>) {
    for s in &b.stmts {
        out.push(s);
        match &s.kind {
            StmtKind::For { body, .. } | StmtKind::While { body, .. } => each_stmt(body, out),
            StmtKind::If { then, els, .. } => {
                each_stmt(then, out);
                els.iter().for_each(|e| each_stmt(e, out));
            }
            StmtKind::Match { arms, .. } => arms.iter().for_each(|a| each_stmt(&a.body, out)),
            StmtKind::Let { .. }
            | StmtKind::Assign { .. }
            | StmtKind::Mutate { .. }
            | StmtKind::MemberCall { .. }
            | StmtKind::Expr(_)
            | StmtKind::Return(_)
            | StmtKind::Assert(_)
            | StmtKind::Expect { .. } => {}
        }
    }
}

/// The expressions a statement holds directly (not those of nested blocks).
pub fn stmt_exprs<'a>(s: &'a Stmt, out: &mut Vec<&'a Expr>) {
    match &s.kind {
        StmtKind::Let { value, .. } => out.push(value),
        StmtKind::Assign { place, value } => {
            place_exprs(place, out);
            out.push(value);
        }
        StmtKind::Mutate { place, args, .. } => {
            place_exprs(place, out);
            out.extend(args);
        }
        StmtKind::MemberCall { place, args, .. } => {
            place_exprs(place, out);
            out.extend(args.iter().map(|a| &a.value));
        }
        StmtKind::Expr(e) | StmtKind::Assert(e) | StmtKind::Match { scrutinee: e, .. } => out.push(e),
        StmtKind::Return(e) => out.extend(e),
        StmtKind::For { iter: e, .. } | StmtKind::While { cond: e, .. } | StmtKind::If { cond: e, .. } => out.push(e),
        StmtKind::Expect { subject, expect } => {
            out.push(subject);
            match expect {
                Expect::Value(v) => out.push(v),
                Expect::Fail(f) => out.extend(f.args.iter().flatten()),
            }
        }
    }
}

fn place_exprs<'a>(place: &'a Place, out: &mut Vec<&'a Expr>) {
    for step in &place.path {
        if let PlaceStep::Index(key) = step {
            out.push(key);
        }
    }
}
