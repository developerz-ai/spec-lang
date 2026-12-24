//! Whose rows a value is made of (card, Labels; `docs/decisions/018-a-tenant-is-checked-never-filtered.md`): a record with
//! `@tenant(owner)` is of whoever that field names, and what is made of it goes to them alone.
//!
//! | Module | Is |
//! |---|---|
//! | here | the whole program: each declaration behind those it calls |
//! | `term` | what a value is, where that can be said, and what is known of terms |
//! | `flow` | whose rows a value is made of |
//! | `decl` | all that a declaration has, in the order in which a call comes to it |
//! | `body` `branch` | one body: its statements, and what comes together behind a branch and a loop |
//! | `expr` `pattern` `read` | the value of an expression, and what is read of a place |
//! | `member` | collections: which rows a filter leaves |
//! | `place` | writes, and what else takes a value away from who may have it |
//! | `held` | what a type asks of a value that goes where only its own may be |
//! | `call` | what is known of a call from what is known of its body |
//! | `caller` | who a declaration answers, and whose rows they may have |
//! | `say` | what is said of a row that goes too far, and the edit that leaves it out |
//!
//! **The claim.** Take a call by somebody, and two worlds that differ only in rows which are not theirs. It replies the
//! same in both, or fails with the same error; it leaves the same in every row of theirs and in every place that is
//! nobody's; and what it sends out is the same. Rows come out of a state of them, and each step keeps whose they are:
//!
//! * a value is made of all that it was computed from, and of what decided that it was: `if`, a loop, an entry that is there;
//! * a condition that is false for every row of somebody else is made of the rows it can hold for. So `filter(it.owner ==
//!   by)` leaves the rows of `by`, whatever else it asks;
//! * a place of a row takes what is made of rows of the same tenant, and any other place takes nothing made of rows.
//!
//! Whatever ends a call tells that it did: a refusal, a contract, a claim of a type, a number that is none.
//!
//! What cannot be shown is refused. **Limits.** Time and size are not looked at, and so is not what stops at the engine's
//! own bounds: a run that takes too long, an `Int` of more than 128 bits. What a test or a law sees is the author's. The `@access` of a state filters what a `fn` reads, and is no reason here: the same line in a
//! rule reads every row.

mod body;
mod branch;
mod call;
mod caller;
mod decl;
mod expr;
mod flow;
mod held;
mod member;
mod pattern;
mod place;
mod read;
mod say;
mod term;

use crate::Typed;
use crate::steps::Steps;
use crate::ty::{Type, erase};
use body::Walk;
use call::Known;
use caller::Answers;
use spec_lang_diag::Diag;
use spec_lang_ir::refs::{RefKind, Target, refs_of};
use spec_lang_ir::{DeclRef, FnId, Program, RuleId, StateId, Subject, TypeDef, TypeId, Who, next_id};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use term::ByName;

/// The records whose field says the same of the same callers: a row of one may be made of a row of another.
pub(super) type Group = usize;

struct Tenancy {
    /// The type of the field.
    of: Type,
    /// `of: orgs_of`.
    theirs: Option<FnId>,
    /// The first record of it, which messages name.
    ty: TypeId,
}

/// What a state holds of rows.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Holds {
    /// A `Map` to them.
    Rows(TypeId),
    /// It is one.
    Row(TypeId),
    /// Rows of these stand somewhere in it: what is read of it may be of any. Of none, it is a place like any other.
    Among(BTreeSet<Group>),
}

/// Each place where a row goes to somebody it is not of.
pub(crate) fn tenants(p: &Program, typed: &Typed) -> Vec<Diag> {
    if p.types.iter().all(|t| t.tenant.is_none()) {
        return Vec::new();
    }
    let mut pass = match Pass::new(p, typed) {
        Ok(pass) => pass,
        Err(errors) => return errors,
    };
    let order = in_order(p);
    loop {
        pass.changed = false;
        order.iter().for_each(|group| pass.learn(group));
        if !pass.changed {
            break;
        }
    }
    pass.last = true;
    for d in order.iter().flatten() {
        Walk::read(&mut pass, *d);
    }
    pass.errors.sort_by_key(|e| e.span.map(|s| (s.file, s.lo)));
    pass.errors
}

struct Pass<'p> {
    p: &'p Program,
    typed: &'p Typed,
    groups: Vec<Tenancy>,
    by_name: Rc<ByName>,
    /// The group of each record that has one, and the field that says whose it is.
    of: BTreeMap<TypeId, (Group, u32)>,
    states: Vec<Holds>,
    /// The records that stand somewhere in each state.
    held: Vec<BTreeSet<TypeId>>,
    /// The states of rows where each stands under the `id` it has, by the field that is: no write is seen to do otherwise.
    keyed: BTreeMap<StateId, u32>,
    /// By declaration: what is known of a call of it.
    known: BTreeMap<DeclRef, Rc<Known>>,
    /// Whose rows any call of a function value may give it, and each parameter of a declaration may get.
    applied: BTreeSet<Group>,
    given: BTreeMap<(DeclRef, usize), BTreeSet<Group>>,
    answers: BTreeMap<DeclRef, Answers>,
    steps: Steps,
    changed: bool,
    /// Nothing more is learned: say what is wrong.
    last: bool,
    errors: Vec<Diag>,
}

impl<'p> Pass<'p> {
    fn new(p: &'p Program, typed: &'p Typed) -> Result<Self, Vec<Diag>> {
        let mut pass = Pass {
            p,
            typed,
            groups: Vec::new(),
            by_name: Rc::new(ByName::of(p)),
            of: BTreeMap::new(),
            states: Vec::new(),
            held: p.states.iter().map(|s| held_in(p, &erase(p, &s.ty, &[]))).collect(),
            keyed: BTreeMap::new(),
            known: BTreeMap::new(),
            applied: BTreeSet::new(),
            given: BTreeMap::new(),
            answers: BTreeMap::new(),
            steps: Steps::default(),
            changed: false,
            last: false,
            errors: Vec::new(),
        };
        // By name, for the first of a group is the one that messages name.
        let mut types: Vec<_> = p.types.iter().enumerate().collect();
        types.sort_by_key(|(i, _)| pass.by_name.types[*i]);
        for (i, t) in types {
            let (Some(tenant), TypeDef::Record(fields)) = (t.tenant, &t.def) else { continue };
            let Some(field) = fields.get(tenant.field as usize) else { continue };
            let (ty, of) = (TypeId(next_id(i)), erase(p, &field.ty, &[]));
            if let Some(f) = tenant.of
                && let Err(d) = caller::gives_theirs(p, f, &of, tenant.span)
            {
                pass.errors.push(*d);
                continue;
            }
            let same = |g: &Tenancy| g.of == of && g.theirs == tenant.of;
            let group = pass.groups.iter().position(same).unwrap_or_else(|| {
                pass.groups.push(Tenancy { of: of.clone(), theirs: tenant.of, ty });
                pass.groups.len() - 1
            });
            pass.of.insert(ty, (group, tenant.field));
        }
        if !pass.errors.is_empty() {
            return Err(pass.errors);
        }
        for s in &p.states {
            let ty = erase(p, &s.ty, &[]);
            let holds = pass.holds(&ty);
            if let (Holds::Rows(row), Type::Map(key, _)) = (&holds, &ty)
                && s.init.is_none()
                && let TypeDef::Record(fields) = &p.ty(*row).def
                && let Some(id) = fields.iter().position(|f| f.name == "id" && erase(p, &f.ty, &[]) == **key)
            {
                pass.keyed.insert(StateId(next_id(pass.states.len())), next_id(id));
            }
            pass.states.push(holds);
        }
        let decls = p.own().filter(|d| matches!(d, DeclRef::Fn(_) | DeclRef::Rule(_)));
        pass.answers = decls.map(|d| (d, Answers::of(&pass, d))).collect();
        Ok(pass)
    }

    fn holds(&self, ty: &Type) -> Holds {
        let row = |t: &Type| match t {
            Type::Named(t, _) if self.of.contains_key(t) => Some(*t),
            _ => None,
        };
        match ty {
            Type::Map(k, v) if self.groups_in(k).is_empty() && row(v).is_some() => {
                row(v).map_or_else(|| Holds::Among(self.groups_in(ty)), Holds::Rows)
            }
            _ => row(ty).map_or_else(|| Holds::Among(self.groups_in(ty)), Holds::Row),
        }
    }

    /// The groups of all the rows that a value of type `t` can have in it.
    fn groups_in(&self, t: &Type) -> BTreeSet<Group> {
        held_in(self.p, t).iter().filter_map(|t| self.of.get(t)).map(|(group, _)| *group).collect()
    }

    /// Reads the declarations of `these`, which call each other, until nothing more is learned of any.
    fn learn(&mut self, these: &[DeclRef]) {
        let round = |pass: &mut Self| {
            let mut new = false;
            for d in these {
                let mut known = Walk::read(pass, *d);
                let before = pass.known.get(d);
                if let Some(before) = before {
                    known.add(before);
                }
                if before.is_none_or(|b| **b != known) {
                    new = true;
                    pass.known.insert(*d, Rc::new(known));
                }
            }
            new
        };
        while round(self) && calls_itself(self.p, these) {}
    }
}

/// The types with a name that a value of type `t` can have in it. An id has none: it says of nobody what is theirs.
fn held_in(p: &Program, t: &Type) -> BTreeSet<TypeId> {
    let (mut out, mut todo) = (BTreeSet::new(), vec![t.clone()]);
    while let Some(t) = todo.pop() {
        if matches!(t, Type::Id(_)) {
            continue;
        }
        todo.extend(t.inside().into_iter().cloned());
        let Type::Named(id, args) = &t else { continue };
        if !out.insert(*id) {
            continue;
        }
        let fields: Vec<_> = match &p.ty(*id).def {
            TypeDef::Record(fields) => fields.iter().collect(),
            TypeDef::Sum(variants) => variants.iter().flat_map(|v| &v.fields).collect(),
            TypeDef::Alias(_) | TypeDef::Rules(_) => Vec::new(),
        };
        todo.extend(fields.into_iter().map(|f| erase(p, &f.ty, args)));
    }
    out
}

fn calls_itself(p: &Program, these: &[DeclRef]) -> bool {
    match these {
        [one] => called(p, *one).contains(one),
        _ => true,
    }
}

/// The functions and rules that run where `d` does.
fn called(p: &Program, d: DeclRef) -> Vec<DeclRef> {
    let mut out = Vec::new();
    for r in refs_of(p, d) {
        match r.to {
            Target::Decl(to @ (DeclRef::Fn(_) | DeclRef::Rule(_))) if r.kind == RefKind::Calls => out.push(to),
            // Who may have a row of it is asked where one is read or written.
            Target::Decl(DeclRef::State(s)) => out.extend(subjects(p, s).map(|s| DeclRef::Fn(s.f))),
            Target::Decl(DeclRef::Event(e)) if r.kind == RefKind::Emits => {
                out.extend(p.event(e).listeners.iter().map(|l| DeclRef::Rule(l.rule)));
            }
            _ => {}
        }
    }
    out
}

/// The functions that say who may do what with a row of `s`, and those that say who may move what is in one.
fn subjects(p: &Program, s: StateId) -> impl Iterator<Item = Subject> {
    let held = held_in(p, &erase(p, &p.state(s).ty, &[]));
    let grants = p.state(s).access.iter().filter_map(|g| if let Who::Subject(s) = g.who { Some(s) } else { None });
    let moves = p.flows.iter().filter(move |f| held.contains(&f.record));
    grants.chain(moves.flat_map(|f| f.edges.iter().filter_map(|e| e.by)))
}

/// Every `fn` and rule of the program behind those it calls; those that call each other together.
fn in_order(p: &Program) -> Vec<Vec<DeclRef>> {
    let is_read = |d: &DeclRef| matches!(d, DeclRef::Fn(_) | DeclRef::Rule(_)) && !p.is_core(p.info(*d));
    let fns = (0..p.fns.len()).map(|i| DeclRef::Fn(FnId(next_id(i))));
    let all: Vec<DeclRef> = fns.chain((0..p.rules.len()).map(|i| DeclRef::Rule(RuleId(next_id(i))))).collect();
    let mut order = Order { p, at: BTreeMap::new(), low: BTreeMap::new(), open: Vec::new(), out: Vec::new() };
    for d in all.into_iter().filter(is_read) {
        if !order.at.contains_key(&d) {
            order.visit(d);
        }
    }
    order.out
}

/// The strongly connected parts of the calls (Tarjan), each behind those it leads to.
struct Order<'p> {
    p: &'p Program,
    at: BTreeMap<DeclRef, usize>,
    low: BTreeMap<DeclRef, usize>,
    open: Vec<DeclRef>,
    out: Vec<Vec<DeclRef>>,
}

impl Order<'_> {
    fn visit(&mut self, d: DeclRef) {
        let at = self.at.len();
        self.at.insert(d, at);
        self.open.push(d);
        let mut low = at;
        let p = self.p;
        for to in called(p, d).into_iter().filter(|d| !p.is_core(p.info(*d))) {
            match self.at.get(&to) {
                None => {
                    self.visit(to);
                    low = low.min(self.low.get(&to).copied().unwrap_or(at));
                }
                Some(seen) if self.open.contains(&to) => low = low.min(*seen),
                Some(_) => {}
            }
        }
        self.low.insert(d, low);
        if low == at {
            let first = self.open.iter().position(|x| *x == d).unwrap_or(self.open.len());
            self.out.push(self.open.split_off(first));
        }
    }
}
