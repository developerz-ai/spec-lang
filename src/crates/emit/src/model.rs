//! An app as data: what every printed manifest says, whatever the language. A printer walks an [`AppModel`] and
//! spells it; the runtimes of the app's libraries read the result.
//!
//! What crosses to a library is plain data: `Int`, a machine word, `Id`, `Bool`, `Text`, `Token`, `Time`, `Date`, `Url`,
//! `Decimal[s]`, `Money[C]`, `()`, collections, tuples, records and sums. A rule the app names or a trigger calls must take
//! and give only that; so must every state the app stores.

use crate::names::{Unique, distinct, type_word};
use spec_lang_diag::Diag;
use spec_lang_ir::num::Dim;
use spec_lang_ir::{Brand, FnId, HandlerId, RuleId, RuleKind, StateId, TypeId, dim_text};
use spec_lang_lir::facts::{Callee, Effects, Facts};
use spec_lang_lir::manifest::{Manifest, Named, Note};
use spec_lang_lir::node::{Expr, ExprKind};
use spec_lang_lir::plan::{self, Need};
use spec_lang_lir::program::{State, StateRole};
use spec_lang_lir::{Body, DTy, Extern, Field, Info, LTy, LabelKind, Lir, OpKind, Param, TypeDef};
use spec_lang_lir::{print, walk};
use std::collections::{BTreeMap, BTreeSet};

/// An index into [`AppModel::types`].
pub type TypeIndex = usize;

/// Everything a library's runtime can ask of an app.
#[derive(Clone, Debug)]
pub struct AppModel {
    pub name: String,
    pub qualified: String,
    pub module: String,
    /// `@target(rust)`.
    pub target: Option<String>,
    /// The library whose app shape it has.
    pub shape: Option<String>,
    pub notes: Vec<Note>,
    /// Every type the rest names, each once, however they name each other.
    pub types: Vec<TypeShape>,
    /// The rules the app reaches whose parameters and result are plain data, by id.
    pub rules: Vec<Callable>,
    /// The `fn`s the app names, then those a library calls to name an asset: a `fn` of one parameter, of a declared
    /// type some foreign declaration takes.
    pub fns: Vec<Callable>,
    /// Every foreign declaration of the program.
    pub externs: Vec<Foreign>,
    /// The states the app stores between its runs, by id: [`stored`].
    pub states: Vec<StateShape>,
    /// Something of the app waits, falls due or is answered once.
    pub waits: Option<Waits>,
    pub hidden: Hidden,
    pub wanted: Wanted,
    /// `rules: [...]`, then the shape's parameters.
    pub params: Vec<AppParam>,
    /// What whoever is refused is told beside the name of the error, by that name.
    pub sentences: BTreeMap<String, Sentence>,
    /// For a runtime that answers whoever asks from outside: [`AppModel::answering`].
    pub answers: Option<Answers>,
}

/// What whoever gives a command a wrong word is told, of the right ones too, by the whole name of its rule and by the
/// parameter: `Price, such as 2.50EUR`. Given by [`crate::Runtimes::model`], which knows the commands.
pub type Wanted = Vec<(String, Vec<(String, String)>)>;

/// The sentence of an error. One that stops, or is empty, is not told.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sentence {
    /// Gives it, from the data of the error in order.
    pub told: FnId,
    /// The types of that data, as a failure holds it.
    pub data: Vec<LTy>,
}

/// What somebody outside can be told of an app: schemas are JSON, of what a store writes (`schema.rs`).
#[derive(Clone, Debug)]
pub struct Answers {
    /// The errors that say more than their name, of those that a call of what the app names can end with.
    pub errors: Vec<ErrorAnswer>,
    /// What the app names, by its qualified name.
    pub calls: BTreeMap<String, Asked>,
    /// One object of the schemas that the others refer to by a name.
    pub schemas: String,
}

/// A rule or a `fn` for whoever may call it.
#[derive(Clone, Debug)]
pub struct Asked {
    /// The names of the errors that a call can end with.
    pub fails: BTreeSet<String>,
    /// The schemas of its parameters and of what it gives.
    pub params: Vec<String>,
    pub result: String,
}

/// An error whose name does not say all of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ErrorAnswer {
    pub name: String,
    /// The constant `status` of the kind that declares it, `Taken.status`.
    pub status: Option<i128>,
    /// What `fail` gives it, in order, and the schema of an object with that.
    pub data: Vec<FieldShape>,
    pub schema: String,
    /// It has a sentence: [`AppModel::sentences`].
    pub says: bool,
}

/// What the app's store keeps for the kernel, and whether the app can stay (`libs/cli/real/README.md`, What waits).
#[derive(Clone, Debug, Default)]
pub struct Waits {
    /// The states of the kernel, by id, each under its name.
    pub states: Vec<StateShape>,
    /// Something can fall due.
    pub falls: bool,
    /// The tasks of the program, as `Kernel::runs` has them.
    pub tasks: Vec<TaskShape>,
    /// What the tasks ask of somebody outside, each operation once.
    pub asks: Vec<Ask>,
    /// What a [`Shape::Journal`] can hold.
    pub journal: Journal,
}

/// An operation of kind `task`: a call to the outside, which a library's runtime makes.
#[derive(Clone, Debug)]
pub struct Ask {
    pub handler: HandlerId,
    pub op: u32,
    /// `http.call`.
    pub name: String,
    pub params: Vec<ParamShape>,
    pub result: TypeIndex,
    /// The error of a call that was lost, where it can be.
    pub fails: Option<String>,
    /// What makes it stands in the directory `calls` of its library's runtime.
    pub apart: bool,
}

/// Which directories of a library's runtime an app needs: `waits`, when something waits in it, and `calls`, when this
/// runtime makes one of its calls.
#[derive(Clone, Copy, Debug, Default)]
pub struct Needs {
    pub waits: bool,
    pub calls: bool,
}

/// What the entries of a journal are read by (`libs/cli/real/README.md`, What waits). Empty in a program no task of which
/// waits in the middle of its attempt.
#[derive(Clone, Debug, Default)]
pub struct Journal {
    /// By the number of a site, which is that of its variant of `Kernel::entry`: `None` where no run waits that has it.
    pub sites: Vec<Option<Site>>,
    /// The errors that have data, by name.
    pub errors: Vec<ErrorShape>,
}

#[derive(Clone, Debug)]
pub struct Site {
    /// `parcels.bring#2`: the task whose text it is in, and its number there.
    pub name: String,
    pub gives: TypeIndex,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ErrorShape {
    pub name: String,
    /// Whether it is declared with a record: its data has names then, else places.
    pub is_named: bool,
    pub fields: Vec<FieldShape>,
}

/// What a store says of a task beside its runs.
#[derive(Clone, Debug)]
pub struct TaskShape {
    pub task: RuleId,
    /// Its runs, by key.
    pub runs: StateId,
    /// The hash of what a pass over a run evaluates by itself ([`print::pass_hash`]).
    /// A run finishes on the body it began with.
    pub body: String,
}

/// A declared type a library can meet.
#[derive(Clone, Debug)]
pub struct TypeShape {
    pub declared: DTy,
    /// Its name in the program (`Title`), or how it is written: `List[Task]`. For messages.
    pub shown: String,
    /// For whoever has to send a value of it, its aliases taken apart: `Text where self.size > 0`, `Open | Paid`.
    pub wanted: String,
    /// Words for a name, different for each type: `list_task`.
    pub word: String,
    /// Its form under aliases and claims.
    pub shape: Shape,
    /// The least and the greatest value, when it is an `Int` in a range.
    pub bounds: Option<(i128, i128)>,
    /// Every value of the form is one of the type: no check to print.
    pub trivial: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shape {
    Unit,
    Bool,
    Int,
    Text,
    Time,
    /// A `Date` or a `Url`: a shell and a store have its text, as a literal writes it.
    Word,
    Option(TypeIndex),
    List(TypeIndex),
    Set(TypeIndex),
    Map(TypeIndex, TypeIndex),
    Tuple(Vec<TypeIndex>),
    /// What the steps of a run gave: [`Waits::journal`].
    Journal,
    Record {
        ty: TypeId,
        fields: Vec<FieldShape>,
    },
    Sum {
        ty: TypeId,
        variants: Vec<VariantShape>,
    },
}

/// What has a label, itself or in a part of it: a runtime writes it into the store and nowhere else.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hidden {
    /// A state that the app stores.
    pub world: bool,
    /// Of a rule of the app or a `fn` that it names, by its whole name: the parameters, and `reply` for what it gives. A
    /// rule that only a task or a timer leads to is not here: nobody outside calls it, and no line is written of it.
    pub calls: BTreeMap<String, Vec<String>>,
}

impl Hidden {
    pub fn of(lir: &Lir, facts: &Facts, app: &Manifest) -> Hidden {
        let labelled = |labels: &[LabelKind], d: &DTy| !labels.is_empty() || has_label(lir, d, &mut BTreeSet::new());
        let of_call = |called: &Named| {
            let (info, params, result) = match called {
                Named::Rule(r) => (&lir.rule(*r).info, &lir.rule(*r).params, &lir.rule(*r).result),
                Named::Fn(f) => (&lir.func(*f).info, &lir.func(*f).params, &lir.func(*f).result),
                _ => return None,
            };
            let params = params.iter().filter(|p| labelled(&p.labels, &p.check)).map(|p| p.name.clone());
            let reply = declared(result).is_some_and(|d| labelled(&info.labels, &d)).then(|| "reply".to_string());
            let names: Vec<String> = params.chain(reply).collect();
            (!names.is_empty()).then(|| (info.qualified.clone(), names))
        };
        let rules = app.rules.iter().map(|r| Named::Rule(*r));
        let called: Vec<Named> = rules.chain(app.params.iter().flat_map(|p| &p.decls).copied()).collect();
        Hidden {
            world: stored(lir, facts, app)
                .iter()
                .any(|(s, _)| labelled(&lir.state(*s).info.labels, &lir.state(*s).check)),
            calls: called.iter().filter_map(of_call).collect(),
        }
    }

    pub fn is_empty(&self) -> bool {
        !self.world && self.calls.is_empty()
    }
}

/// Whether a type has a label, or a part of its values.
fn has_label(lir: &Lir, d: &DTy, seen: &mut BTreeSet<TypeId>) -> bool {
    match d {
        DTy::Named(t) if !seen.insert(*t) => false,
        DTy::Named(t) => {
            let ty = lir.ty(*t);
            let mut of =
                |fields: &[Field]| fields.iter().any(|f| !f.labels.is_empty() || has_label(lir, &f.check, seen));
            let parts = match &ty.def {
                TypeDef::Alias { of } => has_label(lir, of, seen),
                TypeDef::Record { fields } => of(fields),
                TypeDef::Sum { variants } => variants.iter().any(|v| of(&v.fields)),
                TypeDef::RuleSet { .. } | TypeDef::Template => false,
            };
            parts || !ty.info.labels.is_empty()
        }
        _ => d.inside().into_iter().any(|d| has_label(lir, d, seen)),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldShape {
    pub name: String,
    pub ty: TypeIndex,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VariantShape {
    pub name: String,
    pub fields: Vec<FieldShape>,
}

/// A rule or a `fn` a library can call with plain data.
#[derive(Clone, Debug)]
pub struct Callable {
    pub decl: Named,
    pub info: Info,
    pub params: Vec<ParamShape>,
    pub result: TypeIndex,
    /// `@on(...)`.
    pub triggers: Vec<Note>,
    /// `@uses` as written: for a message, never to decide something. What it does is in the next two.
    pub uses: Vec<String>,
    /// The names of the errors that a call can end with.
    pub fails: BTreeSet<String>,
    /// The states a call can read and write, itself or through anything it calls.
    pub reads: BTreeSet<StateId>,
    pub writes: BTreeSet<StateId>,
    /// A call needs the world or a handler. Always true of a rule.
    pub needs_machine: bool,
    pub foreign: Option<Extern>,
}

impl Callable {
    pub fn is_fn(&self) -> bool {
        matches!(self.decl, Named::Fn(_))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParamShape {
    pub name: String,
    pub ty: TypeIndex,
    /// The call may leave it out.
    pub has_default: bool,
}

/// A `foreign` declaration: what a library's runtime implements.
#[derive(Clone, Debug)]
pub struct Foreign {
    pub decl: Named,
    pub body: Extern,
    pub params: Vec<ParamShape>,
    pub result: TypeIndex,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StateShape {
    pub id: StateId,
    pub key: String,
    pub qualified: String,
    pub ty: TypeIndex,
}

/// The states an app stores between its runs, by id, each with its key: those of the modules that hold a rule the app
/// can reach, listeners included. Only a rule of its own module writes a state, so in a run of the app every other keeps
/// its initial value. The kernel's are not among them.
/// A key is the state's name, or its whole path when that name is another stored state's or one of [`OWN`].
pub fn stored(lir: &Lir, facts: &Facts, app: &Manifest) -> Vec<(StateId, String)> {
    let modules: BTreeSet<_> = rules_of(lir, facts, app).map(|r| lir.rule(r).info.module).collect();
    let kept = |s: &State| s.role != StateRole::Kernel && modules.contains(&s.info.module);
    let states: Vec<_> = (0..).zip(&lir.states).filter(|(_, s)| kept(s)).collect();
    let keys = distinct(states.iter().map(|(_, s)| &s.info), "_", str::to_string);
    let whole = |key: String, info: &Info| if OWN.contains(&key.as_str()) { info.qualified.clone() } else { key };
    states.iter().zip(keys).map(|((i, s), key)| (StateId(*i), whole(key, &s.info))).collect()
}

/// Every rule that runs in the app.
pub(crate) fn rules_of(lir: &Lir, facts: &Facts, app: &Manifest) -> impl Iterator<Item = RuleId> {
    plan::reached(lir, facts, app).into_iter().filter_map(|c| if let Callee::Rule(r) = c { Some(r) } else { None })
}

/// The keys a store keeps for itself: the version of its form, and what waits.
const OWN: [&str; 2] = ["version", "kernel"];

/// A parameter of the app and the declarations it names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppParam {
    pub name: String,
    pub decls: Vec<CallableIndex>,
}

/// An index into [`AppModel::rules`] or [`AppModel::fns`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallableIndex {
    Rule(usize),
    Fn(usize),
}

impl AppModel {
    pub fn of(lir: &Lir, facts: &Facts, app: &Manifest) -> Result<AppModel, Vec<Diag>> {
        Self::build(lir, facts, app, false)
    }

    /// For a runtime that tells whoever calls what an error says beside its name.
    pub fn answering(lir: &Lir, facts: &Facts, app: &Manifest) -> Result<AppModel, Vec<Diag>> {
        Self::build(lir, facts, app, true)
    }

    /// The rules and `fn`s that the app names, each once.
    pub fn named(&self) -> Vec<&Callable> {
        let mut out: Vec<&Callable> = Vec::new();
        for d in self.params.iter().flat_map(|p| &p.decls) {
            let c = match d {
                CallableIndex::Rule(i) => self.rules.get(*i),
                CallableIndex::Fn(i) => self.fns.get(*i),
            };
            out.extend(c.filter(|c| out.iter().all(|o| o.decl != c.decl)));
        }
        out
    }

    fn build(lir: &Lir, facts: &Facts, app: &Manifest, answers: bool) -> Result<AppModel, Vec<Diag>> {
        let mut b = Builder { lir, facts, types: Vec::new(), index: BTreeMap::new(), words: Unique::new("_") };
        let mut errors = Vec::new();
        let named: Vec<Named> = app.params.iter().flat_map(|p| &p.decls).copied().collect();

        let mut rules = Vec::new();
        for id in &app.rules {
            match b.rule(*id) {
                Some(c) => rules.push(c),
                None if app.names(*id) => errors.push(not_data(&lir.rule(*id).info, "a rule an app calls")),
                // Only another rule calls it.
                None => {}
            }
        }
        let externs = b.externs(&mut errors);
        let mut fns: Vec<Callable> = Vec::new();
        for id in fns_of(lir, &named) {
            match b.func(id) {
                Some(c) => fns.push(c),
                None if named.contains(&Named::Fn(id)) => {
                    errors.push(not_data(&lir.func(id).info, "a `fn` an app calls"));
                }
                None => {}
            }
        }
        let mut states = Vec::new();
        for (id, key) in stored(lir, facts, app) {
            let s = lir.state(id);
            match b.ty(&s.check) {
                Some(ty) => states.push(StateShape { id, key, qualified: s.info.qualified.clone(), ty }),
                None => errors.push(not_data(&s.info, "a state an app stores")),
            }
        }
        let waits = plays(lir, facts, app).then(|| b.waits(app, &mut errors));
        let called: Vec<&Callable> = rules.iter().chain(&fns).filter(|c| named.contains(&c.decl)).collect();
        let raised = crate::errors::raised(lir, facts, app);
        let sentences = crate::errors::sentences(lir, &raised, &called, &mut errors);
        let answers = answers.then(|| crate::errors::answers(&mut b, &raised, called, &mut errors));
        errors.dedup();
        if !errors.is_empty() {
            return Err(errors);
        }
        let place = |d: &Named| match d {
            Named::Rule(_) => rules.iter().position(|c| c.decl == *d).map(CallableIndex::Rule),
            Named::Fn(_) => fns.iter().position(|c| c.decl == *d).map(CallableIndex::Fn),
            // No library calls one.
            Named::Type(_) | Named::Const(_) | Named::State(_) | Named::Event(_) | Named::Flow(_) => None,
        };
        let params = app
            .params
            .iter()
            .map(|p| AppParam { name: p.name.clone(), decls: p.decls.iter().filter_map(place).collect() })
            .collect();
        Ok(AppModel {
            name: app.name.clone(),
            qualified: app.qualified.clone(),
            module: app.module.clone(),
            target: app.target.clone(),
            shape: app.shape.clone(),
            notes: app.notes.clone(),
            types: b.types,
            rules,
            fns,
            externs,
            states,
            waits,
            hidden: Hidden::of(lir, facts, app),
            wanted: Wanted::default(),
            params,
            sentences,
            answers,
        })
    }
}

/// The `fn`s of the model: the named ones in the order the app names them, then the ones that take an asset.
fn fns_of(lir: &Lir, named: &[Named]) -> Vec<FnId> {
    let mut out: Vec<FnId> = Vec::new();
    for d in named {
        match d {
            Named::Fn(f) if !out.contains(f) => out.push(*f),
            Named::Fn(_) | Named::Rule(_) => {}
            Named::Type(_) | Named::Const(_) | Named::State(_) | Named::Event(_) | Named::Flow(_) => {}
        }
    }
    let of_rules = lir.rules.iter().map(|r| (&r.body, &r.params));
    let foreign_types: Vec<&DTy> = of_rules
        .chain(lir.fns.iter().map(|f| (&f.body, &f.params)))
        .filter(|(body, _)| matches!(body, Body::Extern(_)))
        .flat_map(|(_, params)| params.iter().map(|p| &p.check))
        .filter(|d| matches!(d, DTy::Named(_)))
        .collect();
    for (i, f) in (0..).zip(&lir.fns) {
        let of_asset = matches!(f.params.as_slice(), [p] if foreign_types.contains(&&p.check));
        if of_asset && matches!(f.body, Body::Expr(_)) && !out.contains(&FnId(i)) {
            out.push(FnId(i));
        }
    }
    out
}

/// Whether the app needs more of a runtime than to call a rule: something of it waits, falls due, reads the clock, takes
/// from chance, or keeps replies.
fn plays(lir: &Lir, facts: &Facts, app: &Manifest) -> bool {
    let kernel = |s: &StateId| lir.state(*s).role == StateRole::Kernel;
    let touches = |c: Callee| facts.callee(c).reads.iter().chain(&facts.callee(c).writes).any(kernel);
    let stored: BTreeSet<StateId> = stored(lir, facts, app).into_iter().map(|(s, _)| s).collect();
    let deadline = lir.kernel.iter().flat_map(|k| &k.since).any(|s| stored.contains(&s.state));
    // A timer that writes what the app stores, whether the app names it or not.
    let timers = lir.kernel.iter().flat_map(|k| &k.timers);
    let timer =
        timers.into_iter().any(|t| facts.callee(Callee::Rule(t.rule)).writes.iter().any(|s| stored.contains(s)));
    let asked = plan::needs(lir, Some(app));
    deadline
        || timer
        || asked.iter().any(|a| a.need == Need::Kernel)
        || plan::reached(lir, facts, app).into_iter().any(touches)
}

fn not_data(info: &Info, what: &str) -> Diag {
    let what = format!("{what} whose type is not plain data: `{}`", info.qualified);
    Diag::unsupported(info.span, what).with_decl(info.qualified.clone())
}

pub(crate) struct Builder<'a> {
    pub(crate) lir: &'a Lir,
    facts: &'a Facts,
    pub(crate) types: Vec<TypeShape>,
    index: BTreeMap<DTy, TypeIndex>,
    words: Unique,
}

impl Builder<'_> {
    fn rule(&mut self, id: RuleId) -> Option<Callable> {
        let r = self.lir.rule(id);
        let (params, result) = self.signature(&r.params, &r.result, r.result_check.as_ref())?;
        Some(Callable {
            triggers: r.triggers.clone(),
            needs_machine: true,
            ..self.callable(Named::Rule(id), &r.info, params, result, &r.uses, &r.body)
        })
    }

    fn func(&mut self, id: FnId) -> Option<Callable> {
        let f = self.lir.func(id);
        let (params, result) = self.signature(&f.params, &f.result, f.result_check.as_ref())?;
        Some(Callable {
            triggers: f.triggers.clone(),
            ..self.callable(Named::Fn(id), &f.info, params, result, &f.uses, &f.body)
        })
    }

    fn callable(
        &self,
        decl: Named,
        info: &Info,
        params: Vec<ParamShape>,
        result: TypeIndex,
        uses: &[String],
        body: &Body,
    ) -> Callable {
        let nothing = Effects::default();
        let fx = match decl {
            Named::Rule(r) => self.facts.callee(Callee::Rule(r)),
            Named::Fn(f) => self.facts.callee(Callee::Fn(f)),
            // Nobody calls one.
            Named::Type(_) | Named::Const(_) | Named::State(_) | Named::Event(_) | Named::Flow(_) => &nothing,
        };
        Callable {
            decl,
            info: info.clone(),
            params,
            result,
            triggers: Vec::new(),
            uses: uses.to_vec(),
            fails: fx.fails.clone(),
            reads: fx.reads.clone(),
            writes: fx.writes.clone(),
            needs_machine: fx.needs_machine(),
            foreign: match body {
                Body::Extern(x) => Some(x.clone()),
                Body::Expr(_) | Body::Machine(_) | Body::Template => None,
            },
        }
    }

    fn externs(&mut self, errors: &mut Vec<Diag>) -> Vec<Foreign> {
        let lir = self.lir;
        let rules = (0..).zip(&lir.rules).map(|(i, r)| {
            (Named::Rule(RuleId(i)), &r.info, &r.body, r.params.as_slice(), &r.result, r.result_check.as_ref())
        });
        let fns = (0..).zip(&lir.fns).map(|(i, f)| {
            (Named::Fn(FnId(i)), &f.info, &f.body, f.params.as_slice(), &f.result, f.result_check.as_ref())
        });
        let mut out = Vec::new();
        for (decl, info, body, params, result, check) in rules.chain(fns) {
            let Body::Extern(x) = body else { continue };
            match self.signature(params, result, check) {
                Some((params, result)) => out.push(Foreign { decl, body: x.clone(), params, result }),
                None => errors.push(not_data(info, "a foreign declaration in an app")),
            }
        }
        out
    }

    /// The kernel's states, and what of the program an app that waits cannot have.
    fn waits(&mut self, app: &Manifest, errors: &mut Vec<Diag>) -> Waits {
        let lir = self.lir;
        let runs: BTreeSet<RuleId> = rules_of(lir, self.facts, app).collect();
        let mut refuse = |r: RuleId, what: &str| {
            let info = &lir.rule(r).info;
            errors.push(Diag::unsupported(info.span, what).with_decl(&info.qualified));
        };
        for r in runs.iter().filter(|r| lir.rule(**r).kind == RuleKind::Task) {
            // One with a library's trigger is a command where the app names it, and nobody says what it answers while its
            // run waits.
            if app.names(*r) && !lir.rule(*r).triggers.is_empty() {
                refuse(*r, "a task that a command calls: let a rule start it");
            }
        }
        // Such a run waits longer than a turn, and a journal in the store has no entry for that.
        let waiting = lir.kernel.iter().flat_map(|k| &k.runs).filter(|t| t.hold.is_some()).map(|t| t.task);
        for r in waiting.filter(|r| runs.contains(r)) {
            refuse(r, "a task that waits for the run of another: a store has no form for it");
        }
        let timers = lir.kernel.iter().flat_map(|k| &k.timers).map(|t| t.rule);
        for r in timers.filter(|r| !app.names(*r)) {
            refuse(r, &format!("a timer that the app `{}` does not name: its times would pass unseen", app.name));
        }
        let pausing: Vec<Pass> = runs.iter().filter_map(|r| Pass::of(lir, *r)).filter(|p| !p.asks.is_empty()).collect();
        let asks = self.asks(pausing.iter().flat_map(|p| &p.asks).copied().collect(), errors);
        let journal = self.journal(pausing.into_iter().flat_map(|p| p.tasks).collect(), errors);
        let mut states = Vec::new();
        let follows = |id: &StateId| lir.kernel.as_ref().is_some_and(|k| k.is_index(*id));
        let kept = |(id, s): &(StateId, &State)| s.role == StateRole::Kernel && !follows(id);
        for (id, s) in (0..).map(StateId).zip(&lir.states).filter(kept) {
            let (key, qualified) = (s.info.name.clone(), s.info.qualified.clone());
            match declared(&s.ty).and_then(|d| self.ty(&d)) {
                Some(ty) => states.push(StateShape { id, key, qualified, ty }),
                None => errors.push(not_data(&s.info, "what an app keeps for later")),
            }
        }
        let tasks = lir.kernel.iter().flat_map(|k| &k.runs);
        let tasks = tasks.map(|r| TaskShape { task: r.task, runs: r.runs, body: print::pass_hash(lir, r) }).collect();
        Waits { states, falls: lir.kernel.as_ref().is_some_and(|k| !k.falls.is_empty()), tasks, asks, journal }
    }

    /// These operations of somebody outside, in the order of the handlers.
    fn asks(&mut self, ops: BTreeSet<(HandlerId, u32)>, errors: &mut Vec<Diag>) -> Vec<Ask> {
        let lir = self.lir;
        let mut out = Vec::new();
        for (handler, op) in ops {
            let of = lir.handler(handler);
            let o = &of.ops[op as usize];
            let name = format!("{}.{}", of.name, o.name);
            match self.signature(o.params.as_deref().unwrap_or_default(), &o.result, None) {
                Some((params, result)) => {
                    out.push(Ask { handler, op, name, params, result, fails: o.fails.clone(), apart: false });
                }
                None => errors
                    .push(Diag::unsupported(o.span, format!("`{name}` in an app: a type of it is not plain data"))),
            }
        }
        out
    }

    /// `pausing`: the tasks whose steps are of a run that can wait for the outside.
    fn journal(&mut self, pausing: BTreeSet<RuleId>, errors: &mut Vec<Diag>) -> Journal {
        let lir = self.lir;
        let Some(kernel) = lir.kernel.as_ref().filter(|_| !pausing.is_empty()) else { return Journal::default() };
        let TypeDef::Sum { variants } = &lir.ty(kernel.entry).def else { return Journal::default() };
        let mut sites: Vec<Option<Site>> = Vec::new();
        sites.resize_with(variants.len(), || None);
        for task in pausing {
            let info = &lir.rule(task).info;
            of_pass(lir.rule(task), &mut |e| {
                let (ExprKind::Step { site, .. }
                | ExprKind::Look { site, .. }
                | ExprKind::All { site, .. }
                | ExprKind::Race { site, .. }) = &e.kind
                else {
                    return;
                };
                match declared(&e.ty).and_then(|d| self.ty(&d)) {
                    Some(gives) => {
                        let (task, number) = kernel.sites[*site as usize];
                        let name = format!("{}#{number}", lir.rule(task).info.qualified);
                        sites[*site as usize] = Some(Site { name, gives });
                    }
                    None => {
                        let what = "a step whose value is not plain data, in a task of an app that calls the outside";
                        errors.push(Diag::unsupported(e.span, what).with_decl(&info.qualified));
                    }
                }
            });
        }
        Journal { sites, errors: self.errors(errors) }
    }

    /// Every error of the program that has data: a rule that a step calls fails with it.
    fn errors(&mut self, wrong: &mut Vec<Diag>) -> Vec<ErrorShape> {
        let lir = self.lir;
        let mut found: Vec<(&String, Option<TypeId>, &Vec<Expr>)> = Vec::new();
        walk::program_exprs(lir, &mut |e| {
            if let ExprKind::Fail { name, ty, args } = &e.kind {
                found.push((name, *ty, args));
            }
        });
        found.extend(lir.rules.iter().flat_map(|r| &r.guards).map(|g| (&g.error.name, g.error.ty, &g.error.args)));
        let mut out: BTreeMap<&String, ErrorShape> = BTreeMap::new();
        for (name, ty, args) in found {
            // One without data goes by its name alone.
            let Some(first) = args.first() else { continue };
            let fields = match ty.map(|t| &lir.ty(t).def) {
                Some(TypeDef::Record { fields }) => self.fields(fields),
                _ => {
                    let one = |(i, a): (usize, &Expr)| {
                        Some(FieldShape { name: i.to_string(), ty: declared(&a.ty).and_then(|d| self.ty(&d))? })
                    };
                    args.iter().enumerate().map(one).collect()
                }
            };
            let what = format!("the error `{name}` in an app whose tasks call the outside");
            let Some(fields) = fields else {
                wrong.push(Diag::unsupported(first.span, format!("{what}: its data is not plain data")));
                continue;
            };
            let shape = ErrorShape { name: name.clone(), is_named: ty.is_some(), fields };
            if out.get(name).is_some_and(|known| *known != shape) {
                wrong
                    .push(Diag::unsupported(first.span, format!("{what}: it has other data elsewhere, so declare it")));
            }
            out.insert(name, shape);
        }
        out.into_values().collect()
    }

    /// Whether every value of the type is plain data.
    fn is_data(&self, d: &DTy) -> bool {
        is_data(self.lir, d, &mut BTreeSet::new())
    }

    /// The parameters and the result, `None` when one is not plain data.
    fn signature(&mut self, ps: &[Param], result: &LTy, check: Option<&DTy>) -> Option<(Vec<ParamShape>, TypeIndex)> {
        let of_value = declared(result);
        let result = check.or(of_value.as_ref())?;
        if !ps.iter().map(|p| &p.check).chain([result]).all(|d| self.is_data(d)) {
            return None;
        }
        let shape = |b: &mut Self, p: &Param| {
            Some(ParamShape { name: p.name.clone(), ty: b.ty(&p.check)?, has_default: p.default.is_some() })
        };
        let params = ps.iter().map(|p| shape(self, p)).collect::<Option<_>>()?;
        Some((params, self.ty(result)?))
    }

    /// The type's place in the table, `None` when it is not plain data.
    pub(crate) fn ty(&mut self, d: &DTy) -> Option<TypeIndex> {
        // One type is one place, also where the kernel keeps a value of it.
        if let DTy::Unchecked(of) = d
            && !is_journal(self.lir, of)
            && let Some(d) = declared(of)
        {
            return self.ty(&d);
        }
        if let Some(i) = self.index.get(d) {
            return Some(*i);
        }
        if !self.is_data(d) {
            return None;
        }
        let i = self.types.len();
        self.index.insert(d.clone(), i);
        let word = self.words.take(&type_word(self.lir, d));
        self.types.push(TypeShape {
            declared: d.clone(),
            shown: shown(self.lir, d),
            wanted: wanted(self.lir, d),
            word,
            // In its place before what it holds, which can be itself.
            shape: Shape::Unit,
            bounds: bounds(self.lir, d),
            trivial: self.facts.check_is_trivial(d),
        });
        let shape = self.shape(d)?;
        self.types[i].shape = shape;
        Some(i)
    }

    fn shape(&mut self, d: &DTy) -> Option<Shape> {
        let lir = self.lir;
        Some(match d {
            DTy::Unit => Shape::Unit,
            DTy::Bool => Shape::Bool,
            DTy::Int | DTy::Range { .. } | DTy::Word(_) | DTy::Id(_) => Shape::Int,
            DTy::Text | DTy::Token => Shape::Text,
            DTy::Time => Shape::Time,
            DTy::Date | DTy::Url | DTy::Decimal { .. } => Shape::Word,
            DTy::Qty(of, unit) if is_money(of, unit) => Shape::Word,
            DTy::Unchecked(of) if is_journal(lir, of) => Shape::Journal,
            DTy::Unchecked(_) => return None,
            DTy::Where(base, _) | DTy::Len { of: base, .. } => self.shape(base)?,
            DTy::Option(x) => Shape::Option(self.ty(x)?),
            DTy::List(x) => Shape::List(self.ty(x)?),
            DTy::Set(x) => Shape::Set(self.ty(x)?),
            DTy::Map(k, v) => Shape::Map(self.ty(k)?, self.ty(v)?),
            DTy::Tuple(xs) => Shape::Tuple(xs.iter().map(|x| self.ty(x)).collect::<Option<_>>()?),
            DTy::Trace(_) => return None,
            // No runtime has a shape for these: `spec_lang_lir::pending` refuses a program with one.
            DTy::Exact
            | DTy::Regex
            | DTy::Float
            | DTy::Bytes
            | DTy::Data
            | DTy::Array(..)
            | DTy::Atomic(_)
            | DTy::Qty(..)
            | DTy::Between { .. }
            | DTy::FloatRange { .. }
            | DTy::Func(..) => return None,
            DTy::Named(t) => match &lir.ty(*t).def {
                TypeDef::Alias { of } => self.shape(of)?,
                TypeDef::Record { fields } => Shape::Record { ty: lir.values_of(*t), fields: self.fields(fields)? },
                TypeDef::Sum { variants } => {
                    let variant = |b: &mut Self, v: &spec_lang_lir::Variant| {
                        Some(VariantShape { name: v.name.clone(), fields: b.fields(&v.fields)? })
                    };
                    let variants = variants.iter().map(|v| variant(self, v)).collect::<Option<_>>()?;
                    Shape::Sum { ty: lir.values_of(*t), variants }
                }
                TypeDef::RuleSet { .. } | TypeDef::Template => return None,
            },
        })
    }

    fn fields(&mut self, fields: &[spec_lang_lir::Field]) -> Option<Vec<FieldShape>> {
        fields.iter().map(|f| Some(FieldShape { name: f.name.clone(), ty: self.ty(&f.check)? })).collect()
    }
}

/// What a pass over a run of a task evaluates by itself: its guards and its body, and those of the tasks that it calls.
#[derive(Default)]
struct Pass {
    tasks: BTreeSet<RuleId>,
    /// The operations of somebody outside that it can come to.
    asks: BTreeSet<(HandlerId, u32)>,
}

impl Pass {
    /// `None` for a rule that is no task.
    fn of(lir: &Lir, task: RuleId) -> Option<Pass> {
        let is_task = |r: RuleId| lir.rule(r).kind == RuleKind::Task;
        let mut pass = Pass::default();
        let mut next = if is_task(task) { vec![task] } else { return None };
        while let Some(t) = next.pop() {
            if pass.tasks.insert(t) {
                of_pass(lir.rule(t), &mut |e| match e.kind {
                    ExprKind::CallRule { rule, .. } if is_task(rule) => next.push(rule),
                    ExprKind::Effect { handler, op, .. }
                        if lir.handler(handler).ops[op as usize].kind == OpKind::Task =>
                    {
                        pass.asks.insert((handler, op));
                    }
                    _ => {}
                });
            }
        }
        Some(pass)
    }
}

fn of_pass<'a>(task: &'a spec_lang_lir::Rule, f: &mut dyn FnMut(&'a Expr)) {
    task.guards.iter().map(|g| &g.cond).chain(task.body.expr()).for_each(|e| walk::exprs(e, f));
}

/// `Map[List[Int], Entry]`.
fn is_journal(lir: &Lir, t: &LTy) -> bool {
    matches!((t, &lir.kernel), (LTy::Map(_, entry), Some(k)) if **entry == LTy::Named(k.entry))
}

/// `Money[USD]`: an amount in one currency.
fn is_money(of: &DTy, unit: &Dim) -> bool {
    matches!(of, DTy::Decimal { .. }) && unit.currency().is_some()
}

/// Whether every value of the type is plain data: no event and no trace inside.
fn is_data(lir: &Lir, d: &DTy, seen: &mut BTreeSet<TypeId>) -> bool {
    match d {
        DTy::Unit | DTy::Bool | DTy::Int | DTy::Text | DTy::Time | DTy::Date | DTy::Url => true,
        DTy::Range { .. } | DTy::Word(_) | DTy::Id(_) | DTy::Token | DTy::Decimal { .. } => true,
        DTy::Qty(of, unit) => is_money(of, unit),
        DTy::Unchecked(of) => is_journal(lir, of) || declared(of).is_some_and(|d| is_data(lir, &d, seen)),
        DTy::Trace(_) => false,
        // Not until a [`Shape`] says how a library sees one.
        DTy::Exact
        | DTy::Regex
        | DTy::Float
        | DTy::Bytes
        | DTy::Data
        | DTy::Array(..)
        | DTy::Atomic(_)
        | DTy::Between { .. }
        | DTy::FloatRange { .. }
        | DTy::Func(..) => false,
        DTy::Option(x) | DTy::List(x) | DTy::Set(x) => is_data(lir, x, seen),
        DTy::Where(x, _) | DTy::Len { of: x, .. } => is_data(lir, x, seen),
        DTy::Map(k, v) => is_data(lir, k, seen) && is_data(lir, v, seen),
        DTy::Tuple(xs) => xs.iter().all(|x| is_data(lir, x, seen)),
        DTy::Named(t) if !seen.insert(*t) => true,
        DTy::Named(t) => {
            let d = lir.ty(*t);
            match &d.def {
                _ if d.builtin => false,
                TypeDef::Alias { of } => is_data(lir, of, seen),
                TypeDef::Record { fields } => fields.iter().all(|f| is_data(lir, &f.check, seen)),
                TypeDef::Sum { variants } => {
                    variants.iter().flat_map(|v| &v.fields).all(|f| is_data(lir, &f.check, seen))
                }
                TypeDef::RuleSet { .. } | TypeDef::Template => false,
            }
        }
    }
}

/// The declared type that says no more than an expression's type, for a result nobody wrote one for. `None`: not data.
pub fn declared(t: &LTy) -> Option<DTy> {
    let one = |t: &LTy| declared(t).map(Box::new);
    Some(match t {
        // A call that never gives a value gives no wrong one.
        LTy::Unit | LTy::Never => DTy::Unit,
        LTy::Bool => DTy::Bool,
        LTy::Int => DTy::Int,
        LTy::Text => DTy::Text,
        LTy::Time => DTy::Time,
        LTy::Decimal { scale } => DTy::Decimal { scale: *scale },
        LTy::Exact => DTy::Exact,
        LTy::Word(w) => DTy::Word(*w),
        LTy::Id(of) => DTy::Id(of.clone()),
        LTy::Date => DTy::Date,
        LTy::Url => DTy::Url,
        LTy::Token => DTy::Token,
        LTy::Regex => DTy::Regex,
        LTy::Float => DTy::Float,
        LTy::Bytes => DTy::Bytes,
        LTy::Data => DTy::Data,
        LTy::Qty(x, unit) => DTy::Qty(one(x)?, unit.clone()),
        LTy::Named(id) => DTy::Named(*id),
        LTy::Option(x) => DTy::Option(one(x)?),
        LTy::List(x) => DTy::List(one(x)?),
        LTy::Array(x, n) => DTy::Array(one(x)?, *n),
        LTy::Atomic(x) => DTy::Atomic(one(x)?),
        LTy::Set(x) => DTy::Set(one(x)?),
        LTy::Map(k, v) => DTy::Map(one(k)?, one(v)?),
        LTy::Tuple(xs) => DTy::Tuple(xs.iter().map(declared).collect::<Option<_>>()?),
        LTy::Outcome(_)
        | LTy::Range(_)
        | LTy::Func(..)
        | LTy::Event(_)
        | LTy::Reply(_)
        | LTy::Failure
        | LTy::Step(_)
        | LTy::World
        | LTy::Trace(_) => return None,
    })
}

/// The least and the greatest value of a range, under aliases and claims.
fn bounds(lir: &Lir, d: &DTy) -> Option<(i128, i128)> {
    match d {
        DTy::Range { lo, hi, inclusive } => Some((*lo, if *inclusive { *hi } else { hi.saturating_sub(1) })),
        DTy::Where(base, _) => bounds(lir, base),
        DTy::Named(t) => match &lir.ty(*t).def {
            TypeDef::Alias { of } => bounds(lir, of),
            TypeDef::Record { .. } | TypeDef::Sum { .. } | TypeDef::RuleSet { .. } | TypeDef::Template => None,
        },
        DTy::Time
        | DTy::Decimal { .. }
        | DTy::Exact
        | DTy::Word(_)
        | DTy::Id(_)
        | DTy::Date
        | DTy::Url
        | DTy::Token
        | DTy::Regex
        | DTy::Float
        | DTy::Bytes
        | DTy::Data
        | DTy::Qty(..)
        | DTy::Between { .. }
        | DTy::FloatRange { .. }
        | DTy::Len { .. }
        | DTy::Func(..)
        | DTy::Unit
        | DTy::Bool
        | DTy::Int
        | DTy::Text
        | DTy::Option(_)
        | DTy::List(_)
        | DTy::Array(..)
        | DTy::Atomic(_)
        | DTy::Set(_)
        | DTy::Map(..)
        | DTy::Tuple(_)
        | DTy::Trace(_)
        | DTy::Unchecked(_) => None,
    }
}

/// [`TypeShape::wanted`].
fn wanted(lir: &Lir, d: &DTy) -> String {
    let one = |d: &DTy| wanted(lir, d);
    match d {
        DTy::Named(t) => match &lir.ty(*t).def {
            TypeDef::Alias { of } => one(of),
            TypeDef::Sum { variants } if variants.iter().all(|v| v.fields.is_empty()) => {
                variants.iter().map(|v| v.name.as_str()).collect::<Vec<_>>().join(" | ")
            }
            _ => shown(lir, d),
        },
        DTy::Where(base, claim) => format!("{} where {}", one(base), lir.claim(*claim).text),
        DTy::Len { of, lo, hi } if lo == hi => format!("{}[{lo}]", one(of)),
        DTy::Len { of, lo, hi } => format!("{}[{lo}..={hi}]", one(of)),
        DTy::Option(x) => format!("Option[{}]", one(x)),
        DTy::List(x) => format!("List[{}]", one(x)),
        DTy::Set(x) => format!("Set[{}]", one(x)),
        DTy::Map(k, v) => format!("Map[{}, {}]", one(k), one(v)),
        DTy::Tuple(xs) => format!("({})", xs.iter().map(one).collect::<Vec<_>>().join(", ")),
        _ => shown(lir, d),
    }
}

/// A declared type as the program writes it: `List[Task]`, `1..=5`, `Text where self.size > 0`.
pub fn shown(lir: &Lir, d: &DTy) -> String {
    let one = |d: &DTy| shown(lir, d);
    match d {
        DTy::Unit => "()".into(),
        DTy::Bool => "Bool".into(),
        DTy::Int => "Int".into(),
        DTy::Text => "Text".into(),
        DTy::Time => "Time".into(),
        DTy::Decimal { scale } => format!("Decimal[{scale}]"),
        DTy::Exact => "Decimal".into(),
        DTy::Word(w) => w.name().into(),
        DTy::Id(Brand::Type(t)) => format!("Id[{}]", lir.written(&lir.ty(*t).info)),
        DTy::Id(Brand::Name(name)) => format!("Id[{name}]"),
        DTy::Id(Brand::Param(i)) => format!("Id[_{i}]"),
        DTy::Date => "Date".into(),
        DTy::Url => "Url".into(),
        DTy::Token => "Token".into(),
        DTy::Regex => "Regex".into(),
        DTy::Float => "Float".into(),
        DTy::Bytes => "Bytes".into(),
        DTy::Data => "Data".into(),
        DTy::Qty(of, unit) if is_money(of, unit) => format!("Money[{}]", dim_text(unit)),
        DTy::Qty(x, unit) => format!("{}[{}]", one(x), dim_text(unit)),
        DTy::Named(t) => {
            let info = &lir.ty(*t).info;
            let args = info.qualified.find('[').and_then(|at| info.qualified.get(at..)).unwrap_or("");
            format!("{}{args}", lir.written(info))
        }
        DTy::Option(x) => format!("Option[{}]", one(x)),
        DTy::List(x) => format!("List[{}]", one(x)),
        DTy::Array(x, n) => format!("Array[{}, {n}]", one(x)),
        DTy::Atomic(x) => format!("Atomic[{}]", one(x)),
        DTy::Set(x) => format!("Set[{}]", one(x)),
        DTy::Map(k, v) => format!("Map[{}, {}]", one(k), one(v)),
        DTy::Tuple(xs) => format!("({})", xs.iter().map(one).collect::<Vec<_>>().join(", ")),
        DTy::Range { lo, hi, inclusive } => format!("{lo}{}{hi}", if *inclusive { "..=" } else { "..<" }),
        DTy::Between { of, lo, hi, inclusive } => {
            format!("{}({lo}{}{hi})", one(of), if *inclusive { "..=" } else { "..<" })
        }
        DTy::FloatRange { of, lo, hi, inclusive } => {
            format!("{}({lo}{}{hi})", one(of), if *inclusive { "..=" } else { "..<" })
        }
        DTy::Len { of, lo, hi } if lo == hi => format!("{}[{lo}]", one(of)),
        DTy::Len { of, lo, hi } => format!("{}[{lo}..={hi}]", one(of)),
        DTy::Func(..) => "a function".into(),
        DTy::Unchecked(_) => "a value of the kernel".into(),
        DTy::Where(base, claim) => format!("{} where {}", one(base), lir.claim(*claim).text),
        DTy::Trace(rules) => {
            let rules: Vec<&str> = rules.iter().map(|r| lir.rule(*r).info.name.as_str()).collect();
            format!("Trace[{}]", rules.join(" | "))
        }
    }
}
