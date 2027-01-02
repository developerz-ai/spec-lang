//! What each value may tell and to whom (card, Labels; `docs/idea/05-effects-and-trust.md`): `@pii` and `@secret`,
//! from the place that has the label to every value made of what is in it.
//!
//! | Module | Is |
//! |---|---|
//! | here | the whole program: bodies are read until nothing more is learned, then once more to say what is wrong |
//! | `decl` | one declaration: what its body is told, and what is learned of it |
//! | `body` `pattern` | one body: what each expression is made of, and under which conditions |
//! | `place` | what holds a value: a field, a state, a parameter, a text, and which labels it says |
//! | `flow` | the labels of one value, and the steps it took |
//! | `error` | what an error tells whoever is refused: its data and its sentence |
//! | `handed` | what goes too far in a library, told at the argument that brought it there |
//!
//! A result knows from which parameters it is made, so two calls of a `fn` do not share their labels. A parameter has the
//! labels of every argument the program gives it, written or not: that is what a body is judged and shown by.
//!
//! **Limits.** A refusal says that its condition did not hold, and with it one bit of what the condition asked: that is
//! let through. A container of a labelled type has the label as a whole, its size too. Bodies in core are not read: what
//! they give is made of all they get.

mod body;
mod decl;
mod error;
mod flow;
mod handed;
mod pattern;
mod place;

use crate::Typed;
use crate::steps::Steps;
use crate::ty::Type;
use body::Walk;
use flow::Flow;
use handed::{Handed, Inner, Leak};
use spec_lang_diag::Diag;
use spec_lang_ir::{
    ConstId, DeclRef, EngineOp, FlowDecl, FnId, HandlerId, Label, LabelSet, LawId, Param, PretendId, Program, RuleId,
    StateId, TestId, Ty, TypeDef, TypeId,
};
use spec_lang_syntax::Span;
use std::collections::BTreeMap;

/// The labels of what stands at a place of the source: an expression, a parameter, a declaration's name for its result.
/// Only what has one is in it, so of a program without labels it is empty.
#[derive(Clone, Debug, Default)]
pub struct Labels(BTreeMap<(u32, u32, u32), LabelSet>);

impl Labels {
    pub fn at(&self, span: Span) -> LabelSet {
        self.0.get(&Self::key(span)).copied().unwrap_or_default()
    }

    /// A statement that writes stands for the place it writes to.
    fn same(&mut self, stmt: Span, place: Span) {
        let set = self.at(place);
        self.add(stmt, set);
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn key(span: Span) -> (u32, u32, u32) {
        (span.file.0, span.lo, span.hi)
    }

    fn add(&mut self, span: Span, set: LabelSet) {
        if !set.is_empty() {
            let known = self.0.entry(Self::key(span)).or_default();
            *known = known.join(set);
        }
    }
}

/// The labels of every value, and each place where one goes that does not say its label.
pub(crate) fn labels(p: &Program, typed: &Typed) -> (Labels, Vec<Diag>) {
    if !p.has_labels() {
        return (Labels::default(), Vec::new());
    }
    let mut pass = Pass::new(p, typed);
    loop {
        pass.changed = false;
        pass.read_all();
        if !pass.changed {
            break;
        }
    }
    pass.last = true;
    pass.read_all();
    pass.read_errors();
    pass.blame_arguments();
    (pass.out, pass.errors)
}

/// What is known of the whole program so far. All of it only grows.
struct Pass<'p> {
    p: &'p Program,
    typed: &'p Typed,
    /// By `FnId` and `RuleId`: what each body gives, of its parameters.
    fns: Vec<Given>,
    rules: Vec<Given>,
    consts: Vec<Flow>,
    /// What any call of a function value gives it, and under which conditions.
    applied: Flow,
    /// What a run that failed leaves in `tasks.dead`: its key, and the data of its error.
    dead: Flow,
    /// The types that a `fail` or a guard refuses with, and where the first one does.
    raised: BTreeMap<TypeId, Span>,
    /// What the keys of runs are made of. `run.key` may be that of any: a task that a task calls asks of the same run.
    keys: Flow,
    /// What a record or a sum holds, its fields' fields too.
    whole: BTreeMap<TypeId, LabelSet>,
    steps: Steps,
    changed: bool,
    /// Nothing more is learned: say what is wrong, and keep what each expression has.
    last: bool,
    out: Labels,
    errors: Vec<Diag>,
    /// What the program gives to libraries, and what went too far in one.
    handed: Vec<Handed<'p>>,
    inner: Vec<Inner>,
    leaks: Vec<Leak>,
}

/// What is known of a `fn` or a rule.
#[derive(Clone, Default)]
struct Given {
    /// What each parameter gets, from every call in the program and from what is written on it.
    params: Vec<Flow>,
    /// The conditions it is called under.
    under: Flow,
    /// Each parameter's default, of the parameters before it.
    defaults: Vec<Flow>,
    result: Flow,
    /// What is in each parameter when it is done: the place that a `mut` one is lent gets it.
    left: Vec<Flow>,
}

/// `known` with `more` in it; whether that is new.
fn grow(known: &mut Flow, more: Flow) -> bool {
    let joined = known.join(more);
    let new = joined != *known;
    *known = joined;
    new
}

impl<'p> Pass<'p> {
    fn new(p: &'p Program, typed: &'p Typed) -> Self {
        let mut pass = Pass {
            p,
            typed,
            fns: Vec::new(),
            rules: Vec::new(),
            consts: vec![Flow::NONE; p.consts.len()],
            applied: Flow::NONE,
            dead: Flow::NONE,
            raised: BTreeMap::new(),
            keys: Flow::NONE,
            whole: BTreeMap::new(),
            steps: Steps::default(),
            changed: false,
            last: false,
            out: Labels::default(),
            errors: Vec::new(),
            handed: Vec::new(),
            inner: Vec::new(),
            leaks: Vec::new(),
        };
        pass.fns = p.fns.iter().map(|f| pass.given(&f.params)).collect();
        pass.rules = p.rules.iter().map(|r| pass.given(&r.params)).collect();
        pass
    }

    fn given(&mut self, params: &[Param]) -> Given {
        let given = params.iter().map(|x| self.param(x)).collect();
        let none = vec![Flow::NONE; params.len()];
        Given { params: given, defaults: none.clone(), left: none, ..Given::default() }
    }

    /// Reads every body, in the order of the declarations.
    fn read_all(&mut self) {
        let p = self.p;
        (0..).zip(&p.consts).for_each(|(i, _)| Walk::constant(self, ConstId(i)));
        (0..).zip(&p.states).for_each(|(i, _)| Walk::state(self, StateId(i)));
        (0..).zip(&p.fns).for_each(|(i, _)| Walk::func(self, FnId(i)));
        (0..).zip(&p.rules).for_each(|(i, _)| Walk::rule(self, RuleId(i)));
        (0..).zip(&p.pretends).for_each(|(i, _)| Walk::pretend(self, PretendId(i)));
        (0..).zip(&p.tests).for_each(|(i, _)| Walk::test(self, TestId(i)));
        (0..).zip(&p.laws).for_each(|(i, _)| Walk::law(self, LawId(i)));
        self.read_claims();
        p.flows.iter().for_each(|f| self.read_edges(f));
    }

    /// A subject of an `@edge` is asked about the caller, and about the record that moves.
    fn read_edges(&mut self, flow: &'p FlowDecl) {
        let p = self.p;
        let mut row = Flow::NONE;
        for (i, s) in (0..).zip(&p.states) {
            let mut held = Vec::new();
            spec_lang_ir::visit::named_types(&s.ty, &mut held);
            if held.contains(&flow.record) {
                row = row.join(self.state(StateId(i)));
            }
        }
        for (via, by) in flow.edges.iter().filter_map(|e| Some((e.via?, e.by?))) {
            let caller = p.rule(via).params.iter().position(|x| x.name == "by");
            let caller = caller.map_or(Flow::NONE, |i| self.rules[via.index()].params[i]);
            Walk::new(self, None).give(DeclRef::Fn(by.f), &[caller, row]);
        }
    }

    /// The claims of every place whose values have a label: what they call gets the value.
    fn read_claims(&mut self) {
        let p = self.p;
        let mut asked: Vec<(&Ty, Flow)> = Vec::new();
        for d in &p.types {
            match &d.def {
                TypeDef::Record(fields) => fields.iter().for_each(|f| asked.push((&f.ty, self.field(f)))),
                TypeDef::Sum(variants) => {
                    variants.iter().flat_map(|v| &v.fields).for_each(|f| asked.push((&f.ty, self.field(f))));
                }
                TypeDef::Alias(_) | TypeDef::Rules(_) => {}
            }
        }
        for (i, d) in (0..).zip(&p.states) {
            asked.push((&d.ty, self.state(StateId(i))));
        }
        for (d, given) in p
            .fns
            .iter()
            .map(|f| &f.params)
            .chain(p.rules.iter().map(|r| &r.params))
            .zip(self.fns.iter().chain(&self.rules))
        {
            asked.extend(d.iter().map(|x| &x.ty).zip(given.params.iter().copied()));
        }
        for (ty, flow) in asked.into_iter().filter(|(_, flow)| *flow != Flow::NONE) {
            Walk::claims(self, ty, flow);
        }
    }

    /// The `fn` or the rule as it is known; `None` for what has no body of its own to read.
    fn known(&mut self, d: DeclRef) -> Option<&mut Given> {
        match d {
            DeclRef::Fn(f) => self.fns.get_mut(f.index()),
            DeclRef::Rule(r) => self.rules.get_mut(r.index()),
            _ => None,
        }
    }

    /// `flow` in a body of `d`, with what the program gives its parameters.
    fn settled(&mut self, d: Option<DeclRef>, flow: Flow) -> Flow {
        match d.and_then(|d| self.known(d)) {
            Some(known) => flow.called(&known.params, known.under),
            None => flow.called(&[], Flow::NONE),
        }
    }

    /// Keeps what `flow`, of a body of `d`, has at `at`.
    fn note(&mut self, d: Option<DeclRef>, at: Span, flow: Flow) {
        if self.last {
            let set = self.settled(d, flow).set();
            self.out.add(at, set);
        }
    }

    /// The labels of all that is in a value of type `t`, however deep: whoever prints or compares it reads every part. There
    /// is no arm for the rest: what is in a new type somebody has to say here.
    fn whole(&mut self, t: &Type) -> LabelSet {
        let own = match t {
            // One value and no part, which has the labels of where it came from.
            Type::Unit
            | Type::Bool
            | Type::Text
            | Type::Bytes
            | Type::Time
            | Type::Regex
            | Type::Url
            | Type::Date
            | Type::Token
            | Type::Data
            | Type::Int(_)
            | Type::Word(_)
            | Type::Decimal(..)
            | Type::Float(_)
            | Type::Brand(_)
            | Type::Size(_)
            | Type::Never
            | Type::Error => LabelSet::NONE,
            // An `Id[Run]` says which run, and has nothing of it.
            Type::Id(_) => return LabelSet::NONE,
            // The caller knows: `Flow::inside`.
            Type::Param(_) => LabelSet::NONE,
            // Their items.
            Type::Option(_)
            | Type::List(_)
            | Type::Set(_)
            | Type::Map(..)
            | Type::Tuple(_)
            | Type::Group(_)
            | Type::RangeOf(_)
            | Type::Func(..)
            | Type::Atomic(_)
            | Type::Array(..) => LabelSet::NONE,
            Type::Named(id, _) => self.whole_type(*id),
            // Which error it is nobody knows before it is asked: it may be any that something is refused with.
            Type::Failure | Type::Result(_) => self.any_error(),
            Type::Event(rules) => self.given_to(rules),
            Type::Reply(rules) => self.given_by(rules),
            Type::Step(rules) | Type::Trace(rules) => {
                self.given_to(rules).join(self.given_by(rules)).join(self.any_state())
            }
            Type::World(_) => self.any_state(),
            // Nobody knows.
            Type::Var(_) => LabelSet { pii: true, secret: true },
        };
        t.inside().into_iter().fold(own, |out, x| out.join(self.whole(x)))
    }

    /// The labels of all that is in a place which holds a `ty` and has these on it.
    fn whole_place(&mut self, on: &[Label], ty: &Ty) -> LabelSet {
        let mut named = Vec::new();
        spec_lang_ir::visit::named_types(ty, &mut named);
        named.into_iter().fold(self.p.labels_of(on, ty), |out, t| out.join(self.whole_type(t)))
    }

    fn any_error(&mut self) -> LabelSet {
        let errors: Vec<TypeId> = self.raised.keys().copied().collect();
        errors.into_iter().fold(LabelSet::NONE, |out, t| out.join(self.whole_type(t)))
    }

    fn any_state(&mut self) -> LabelSet {
        let p = self.p;
        p.states.iter().fold(LabelSet::NONE, |out, s| out.join(self.whole_place(&s.info.labels, &s.ty)))
    }

    fn given_to(&mut self, rules: &[RuleId]) -> LabelSet {
        let p = self.p;
        let params = rules.iter().flat_map(|r| &p.rule(*r).params);
        params.fold(LabelSet::NONE, |out, x| out.join(self.whole_place(&x.labels, &x.ty)))
    }

    fn given_by(&mut self, rules: &[RuleId]) -> LabelSet {
        let (p, typed) = (self.p, self.typed);
        rules.iter().fold(self.any_error(), |out, r| {
            let known = &self.rules[r.index()];
            let out = out.join(known.result.called(&known.params, Flow::NONE).set());
            let inferred = typed.results.get(&DeclRef::Rule(*r)).map(|t| self.whole(t)).unwrap_or_default();
            let written = p.rule(*r).result.as_ref().map(|ty| self.whole_place(&[], ty)).unwrap_or_default();
            out.join(inferred).join(written)
        })
    }

    fn whole_type(&mut self, t: TypeId) -> LabelSet {
        if let Some(known) = self.whole.get(&t) {
            return *known;
        }
        let p = self.p;
        let (mut out, mut todo, mut seen) = (LabelSet::NONE, vec![t], vec![t]);
        while let Some(t) = todo.pop() {
            let d = p.ty(t);
            out = out.join(LabelSet::of(&d.info.labels));
            let fields: Vec<_> = match &d.def {
                TypeDef::Record(fields) => fields.iter().collect(),
                TypeDef::Sum(variants) => variants.iter().flat_map(|v| &v.fields).collect(),
                TypeDef::Alias(_) | TypeDef::Rules(_) => Vec::new(),
            };
            let mut named = Vec::new();
            for f in fields {
                out = out.join(p.labels_of(&f.labels, &f.ty));
                spec_lang_ir::visit::named_types(&f.ty, &mut named);
            }
            if let TypeDef::Alias(of) = &d.def {
                spec_lang_ir::visit::named_types(of, &mut named);
            }
            for n in named {
                if !seen.contains(&n) {
                    seen.push(n);
                    todo.push(n);
                }
            }
        }
        self.whole.insert(t, out);
        out
    }

    /// What the operation of a handler gives.
    fn answer(&mut self, handler: HandlerId, op: u32) -> Flow {
        let Some(op) = self.p.handler(handler).ops.get(op as usize) else { return Flow::NONE };
        let of_runs = match op.native {
            Some(EngineOp::TasksDead) => self.dead,
            Some(EngineOp::RunKey) => self.keys,
            _ => Flow::NONE,
        };
        op.result.as_ref().map_or(of_runs, |ty| of_runs.join(self.typed_as(ty, op.span)))
    }
}
