//! The declaration tables of a lowered program. Ids are the IR's: a
//! `TypeId` here names the same type as in `spec_lang_ir::Program`.

use crate::manifest::{KindUse, Manifest, Note};
use crate::node::{Block, Expected, Expr, Place, PlaceStep, Via};
use crate::ty::{ClaimId, DTy, GenericArg, LTy};
use spec_lang_ir::LabelSet;
use spec_lang_ir::laws::Thing;
use spec_lang_ir::{
    Backoff, ConstId, EngineOp, EventId, Exhausted, FlowId, FnId, HandlerId, LawId, Level, LibFrom, Listener, Mentions,
    ModuleId, Open, Over, PretendId, RowGrant, RuleId, RuleKind, StateId, Subject, TestId, TypeId,
};
use spec_lang_syntax::{SourceMap, Span};
use spec_lang_types::Labels;
use spec_lang_world::{Automaton, Fitting};
use std::collections::BTreeSet;

/// A whole program, lowered.
#[derive(Debug)]
pub struct Lir {
    pub modules: Vec<Module>,
    /// The program's under their ids, then what is made on demand: instances of generics, declarations of core the
    /// program reaches, the kernel's.
    pub types: Vec<TypeDecl>,
    /// Every `where` claim, as a function of `self`.
    pub claims: Vec<Claim>,
    pub consts: Vec<Const>,
    pub states: Vec<State>,
    /// Every `@mmio` layout.
    pub devices: Vec<Device>,
    pub fns: Vec<Func>,
    /// Rules and tasks.
    pub rules: Vec<Rule>,
    pub events: Vec<Event>,
    pub flows: Vec<Flow>,
    pub rows: Vec<Rows>,
    /// Every `fn` with an `@access`: of the states in [`Lir::rows`] it sees what its caller may read.
    pub queries: Vec<FnId>,
    pub tests: Vec<Test>,
    pub laws: Vec<Law>,
    /// Every check, in the order and with the names `spec-lang test` uses.
    pub checks: Vec<Check>,
    /// One manifest per `app`.
    pub apps: Vec<Manifest>,
    /// Every handler of a loaded library, by `HandlerId`.
    pub handlers: Vec<Handler>,
    /// What tests run for a handler, by `PretendId`: its library's, and those a test installs.
    pub pretends: Vec<Pretend>,
    /// `None`: nothing waits and nothing reads the clock, so nothing is added for it.
    pub kernel: Option<Kernel>,
    /// Where a trace draws lengths of time from: the `Time` literals and constants of the program, and 0, ascending.
    /// Empty when the program has no `Time`.
    pub durations: Vec<i128>,
    /// One for each different text of a `re"..."`, ascending by it: the order of the indexes is the order of the values.
    pub patterns: Vec<Pattern>,
    /// Uses of kinds, for the runtimes of their libraries.
    pub kinds: Vec<KindUse>,
    /// Chains of names of strategies, what a [`Via`] names. The first is empty.
    pub vias: Vec<Vec<String>>,
    /// The built-in `Option[T] = Some(value: T) | none`.
    pub option_type: TypeId,
    /// The built-in `Result = Ok(value) | Err(error)` of trace replies.
    pub result_type: TypeId,
    /// Every library a `use` loaded, in load order: where a printer finds `real/<lang>/`.
    pub libraries: Vec<Library>,
    /// Every file read, so a printer can name `path:line` for a span.
    pub sources: SourceMap,
    /// The labels of the values a check looks at, by the place of the expression.
    pub labels: Labels,
}

impl Lir {
    /// Whether some value has a label. What a printed program says of its own checks then says no value.
    pub fn has_labels(&self) -> bool {
        let fields = |fields: &[Field]| fields.iter().any(|f| !f.labels.is_empty());
        let of_type = |t: &TypeDecl| match &t.def {
            TypeDef::Record { fields: of } => fields(of),
            TypeDef::Sum { variants } => variants.iter().any(|v| fields(&v.fields)),
            TypeDef::Alias { .. } | TypeDef::RuleSet { .. } | TypeDef::Template => false,
        };
        !self.labels.is_empty() || self.types.iter().any(|t| !t.info.labels.is_empty() || of_type(t))
    }

    /// Whether a library declares it, and not the program.
    pub fn is_of_a_library(&self, info: &Info) -> bool {
        let name = &self.modules[info.module.index()].name;
        self.libraries.iter().any(|l| l.name == *name)
    }

    /// `under`, and then `strategy`: why something that a pass makes stands where it does.
    pub fn via(&mut self, under: Via, strategy: &str) -> Via {
        let mut chain = self.vias.get(usize::from(under.0)).cloned().unwrap_or_default();
        chain.push(strategy.to_string());
        let at = self.vias.iter().position(|v| *v == chain).unwrap_or_else(|| {
            self.vias.push(chain);
            self.vias.len() - 1
        });
        // A program has as many chains as passes, never 2^16.
        Via(u16::try_from(at).unwrap_or(u16::MAX))
    }

    /// The name in the source, which `show` writes: `add`, `Pair`, also of the instance `PairIntText`, and `Board.put` of
    /// a member of `Board`.
    pub fn written<'a>(&self, info: &'a Info) -> &'a str {
        let module = self.modules.get(info.module.index()).map_or(0, |m| m.name.len() + 1);
        let own = info.qualified.get(module..).unwrap_or(&info.name);
        own.split_once('[').map_or(own, |(generic, _)| generic)
    }

    /// `board.add`, `board.Board.put`: a rule as a step of a trace shows its call, behind the last part of its module.
    pub fn called(&self, rule: RuleId) -> String {
        let info = &self.rule(rule).info;
        let module = &self.modules[info.module.index()].name;
        format!("{}.{}", module.rsplit('.').next().unwrap_or(module), self.written(info))
    }

    pub fn ty(&self, id: TypeId) -> &TypeDecl {
        &self.types[id.index()]
    }

    /// Whether a value of the type may have a function in it.
    pub fn holds_function(&self, t: &LTy) -> bool {
        fn holds(lir: &Lir, t: &LTy, seen: &mut BTreeSet<TypeId>) -> bool {
            match t {
                LTy::Func(..) => true,
                LTy::Named(id) if !seen.contains(id) => {
                    seen.insert(*id);
                    match &lir.ty(*id).def {
                        TypeDef::Record { fields } => fields.iter().any(|f| holds(lir, &f.ty, seen)),
                        TypeDef::Sum { variants } => {
                            variants.iter().any(|v| v.fields.iter().any(|f| holds(lir, &f.ty, seen)))
                        }
                        TypeDef::Alias { .. } | TypeDef::RuleSet { .. } | TypeDef::Template => false,
                    }
                }
                _ => t.inside().into_iter().any(|x| holds(lir, x, seen)),
            }
        }
        holds(self, t, &mut BTreeSet::new())
    }

    pub fn claim(&self, id: ClaimId) -> &Claim {
        &self.claims[id.index()]
    }
    pub fn constant(&self, id: ConstId) -> &Const {
        &self.consts[id.index()]
    }
    pub fn state(&self, id: StateId) -> &State {
        &self.states[id.index()]
    }
    pub fn func(&self, id: FnId) -> &Func {
        &self.fns[id.index()]
    }
    pub fn rule(&self, id: RuleId) -> &Rule {
        &self.rules[id.index()]
    }
    pub fn test(&self, id: TestId) -> &Test {
        &self.tests[id.index()]
    }
    /// Whether a law is asked of traces, so that worlds and calls are drawn.
    pub fn has_traces(&self) -> bool {
        self.laws.iter().any(|l| l.trace.is_some())
    }

    pub fn law(&self, id: LawId) -> &Law {
        &self.laws[id.index()]
    }
    /// The type of the values of `id`: itself, unless it asks more of the values of another.
    pub fn values_of(&self, id: TypeId) -> TypeId {
        self.ty(id).view_of.unwrap_or(id)
    }
    pub fn event(&self, id: EventId) -> &Event {
        &self.events[id.index()]
    }
    pub fn flow(&self, id: FlowId) -> &Flow {
        &self.flows[id.index()]
    }
    pub fn handler(&self, id: HandlerId) -> &Handler {
        &self.handlers[id.index()]
    }
    /// What tests run for the handler when they install nothing else.
    pub fn pretend_of(&self, h: &Handler) -> Option<&Pretend> {
        h.pretend.map(|p| &self.pretends[p.index()])
    }

    /// The pretends that may answer for `h`: its own, and those a test names.
    pub fn answers(&self, h: HandlerId) -> Vec<&Pretend> {
        let named = |g: &Given| if let Given::Install { pretend, .. } = g { Some(*pretend) } else { None };
        let all = self.tests.iter().flat_map(|t| &t.given).chain(self.laws.iter().flat_map(|l| &l.given));
        let named = all.filter_map(named);
        let all: BTreeSet<PretendId> = named.chain(self.handler(h).pretend).collect();
        all.into_iter().map(|p| &self.pretends[p.index()]).filter(|p| p.handler == h).collect()
    }

    /// The code an operation of `h` stops with where no pretend answers: there is none (`E-UNSUPPORTED`), or a test
    /// has to name one.
    pub fn unanswered(&self, h: HandlerId) -> &'static str {
        if self.pretends.iter().any(|p| p.handler == h) { "E-NAME-AMBIG" } else { "E-UNSUPPORTED" }
    }

    /// `t` without its names and the claims on all of it.
    pub fn unclaimed<'t>(&'t self, t: &'t DTy) -> &'t DTy {
        match t {
            DTy::Where(of, _) => self.unclaimed(of),
            DTy::Named(id) if let TypeDef::Alias { of } = &self.ty(*id).def => self.unclaimed(of),
            _ => t,
        }
    }

    /// Whether a value of `t` can hold one of a [`TypeDecl::recursive`] type.
    pub fn holds_recursive(&self, t: &DTy) -> bool {
        self.holds(t, &mut BTreeSet::new())
    }

    fn holds(&self, t: &DTy, seen: &mut BTreeSet<TypeId>) -> bool {
        match t {
            DTy::Named(id) if !seen.insert(*id) => false,
            DTy::Named(id) => {
                let d = self.ty(*id);
                d.recursive
                    || match &d.def {
                        TypeDef::Alias { of } => self.holds(of, seen),
                        TypeDef::Record { fields } => fields.iter().any(|f| self.holds(&f.check, seen)),
                        TypeDef::Sum { variants } => {
                            variants.iter().flat_map(|v| &v.fields).any(|f| self.holds(&f.check, seen))
                        }
                        TypeDef::RuleSet { .. } | TypeDef::Template => false,
                    }
            }
            _ => t.inside().into_iter().any(|t| self.holds(t, seen)),
        }
    }
}

/// `re"a+"`. Two of them are equal when they are written alike, though others may stand for the same texts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pattern {
    /// Between the quotes, for `show`.
    pub text: String,
    pub automaton: Automaton,
}

/// A loaded library, and where its files and its `real/` are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Library {
    pub name: String,
    pub from: LibFrom,
}

/// One source module, `modules[0]` the built-in `core`.
#[derive(Debug)]
pub struct Module {
    pub id: ModuleId,
    pub name: String,
    pub path: String,
    /// Vocabularies it `use`s, by name; passed through, never interpreted.
    pub vocabularies: Vec<String>,
}

/// What every declaration has.
#[derive(Clone, Debug)]
pub struct Info {
    pub module: ModuleId,
    /// What a printer calls it. An instance has one that no source has: `PairIntText`.
    pub name: String,
    /// `module.name`, of an instance `shop.Pair[Int, Text]`.
    pub qualified: String,
    pub is_pub: bool,
    pub why: Option<String>,
    pub span: Span,
    /// The arguments of an instance of a generic declaration: `Tree[Int]`.
    pub args: Vec<GenericArg>,
    /// `@place(x)`.
    pub place: Option<String>,
    /// Why, where `@assume` admits it.
    pub assume: Option<String>,
    /// The notes of libraries a runtime reads.
    pub notes: Vec<Note>,
    /// Of what a state holds, of what a function, a rule or a test gives, of every value of a type.
    pub labels: Vec<LabelKind>,
    pub via: Via,
}

/// What a value may not reach (card, Labels).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LabelKind {
    Pii,
    Secret,
    Readers,
}

/// What stands where a value with these labels would, for a reader.
pub fn hole(labels: &[LabelKind]) -> Option<&'static str> {
    set_of(labels).hole()
}

pub fn set_of(labels: &[LabelKind]) -> LabelSet {
    let has = |kind| labels.contains(&kind);
    LabelSet { pii: has(LabelKind::Pii), secret: has(LabelKind::Secret) }
}

/// As a program keeps them.
pub(crate) fn kinds(set: LabelSet) -> Vec<LabelKind> {
    [(set.pii, LabelKind::Pii), (set.secret, LabelKind::Secret)]
        .into_iter()
        .filter_map(|(has, k)| has.then_some(k))
        .collect()
}

impl LabelKind {
    pub fn as_str(self) -> &'static str {
        match self {
            LabelKind::Pii => "pii",
            LabelKind::Secret => "secret",
            LabelKind::Readers => "readers",
        }
    }
}

#[derive(Debug)]
pub struct TypeDecl {
    pub info: Info,
    /// `Option` and `Result`: declared by the language, not the program.
    pub builtin: bool,
    /// A record or a sum that can hold a value of its own type: a generator
    /// counts how deep it is inside one (`README.md`, Generation).
    pub recursive: bool,
    /// Of a layout some of whose parts say how large others are.
    pub layout: Option<Layout>,
    /// Of `Page[Score]`, where `Score` has a claim: `Page[Int]`, whose values are those of this one. It stands only in a
    /// [`DTy`], where its fields say what is asked and what is drawn; a printer declares no type for it.
    pub view_of: Option<TypeId>,
    /// Of an error, what it says to whoever is refused: a `fn` of its fields, in their order, that gives a `Text` and reads
    /// nothing else.
    pub sentence: Option<FnId>,
    pub def: TypeDef,
}

/// What whoever draws a record of a layout has to know of it: the lowering asks of one that is made or changed whether
/// it comes to what it says. How the parts stand as bytes is in its two functions, `encode` and `decode`.
#[derive(Clone, Debug)]
pub struct Layout {
    /// The bytes that the parts in `open` share; `None`: as many as they come to.
    pub room: Option<u64>,
    /// The fields whose size another says, by their indexes, in order.
    pub open: Vec<(u32, Open)>,
}

impl Layout {
    /// Where the size of the field `i` comes from; `None`: it is of one size.
    pub fn of(&self, i: u32) -> Option<Open> {
        self.open.iter().find(|(field, _)| *field == i).map(|(_, open)| *open)
    }

    /// What one more of what the field `i` counts takes, all that it counts together; `None` where it counts nothing.
    pub fn counts(&self, i: u32) -> Option<u64> {
        let each = self.open.iter().filter_map(|(_, open)| match open {
            Open::Counted { count, each } if *count == i => Some(*each),
            _ => None,
        });
        each.reduce(u64::saturating_add)
    }
}

impl TypeDecl {
    /// A generic declaration, which a printer passes over: its instances are declarations of their own.
    pub fn is_generic(&self) -> bool {
        matches!(self.def, TypeDef::Template)
    }
}

impl Func {
    /// As [`TypeDecl::is_generic`].
    pub fn is_generic(&self) -> bool {
        matches!(self.body, Body::Template)
    }
}

impl Rule {
    /// As [`TypeDecl::is_generic`].
    pub fn is_generic(&self) -> bool {
        matches!(self.body, Body::Template)
    }
}

#[derive(Debug)]
pub enum TypeDef {
    /// `type Title = Text where is_title(self)`: no runtime form of its own;
    /// a value of it is a value of `of` that conforms.
    Alias {
        of: DTy,
    },
    Record {
        fields: Vec<Field>,
    },
    Sum {
        variants: Vec<Variant>,
    },
    /// `type Change = a | b;`: a set of rules, the type of their events.
    RuleSet {
        rules: Vec<RuleId>,
    },
    /// A generic declaration: its instances follow under other ids. A printer prints nothing.
    Template,
}

#[derive(Debug)]
pub struct Field {
    pub name: String,
    pub ty: LTy,
    pub check: DTy,
    /// A closed expression evaluated when the field is not given.
    pub default: Option<Expr>,
    pub labels: Vec<LabelKind>,
}

#[derive(Debug)]
pub struct Variant {
    pub name: String,
    pub fields: Vec<Field>,
    /// How many constructors are nested in its smallest value: 1 without
    /// fields, `1 + the highest field` with them, where a number or a text
    /// is 0 and a collection, its empty one, 1.
    pub height: u32,
}

/// A claim `T where p`: a `Bool` function of `self`. Conforming runs the base
/// check first, then the claim: true holds; false, a failure or a non-`Bool`
/// does not.
#[derive(Debug)]
pub struct Claim {
    pub module: ModuleId,
    pub self_ty: LTy,
    pub body: Expr,
    /// The claim as written, for messages.
    pub text: String,
    /// The texts that the type with this claim leaves, as far as patterns and a size say it: what a draw of the type
    /// walks. `None`: no pattern says anything of it.
    pub texts: Option<Fitting>,
}

#[derive(Debug)]
pub struct Const {
    pub info: Info,
    pub ty: LTy,
    /// The written type: checked by `spec-lang test`'s check stage, not at run time.
    pub declared: Option<DTy>,
    pub value: Expr,
}

/// `@access(owner -> all, admin -> read)` on a state, a `Map` to a record: who may do what with each of its rows. After
/// `expand` every write of one asks.
#[derive(Clone, Debug)]
pub struct Rows {
    pub state: StateId,
    pub grants: Vec<RowGrant>,
}

/// A device: two states, for no check reaches a chip.
#[derive(Clone, Debug)]
pub struct Device {
    /// Its registers, a record.
    pub registers: StateId,
    /// What was written so far, each write the name of its register and the number. No part of a world.
    pub writes: StateId,
    /// The registers that can be read. Before each call of a trace the device may have changed any of them.
    pub readable: Vec<u32>,
}

#[derive(Debug)]
pub struct State {
    pub info: Info,
    pub ty: LTy,
    /// Every initial value and every write is checked against it.
    pub check: DTy,
    /// `None`: starts empty (`Map()`, `Set()`, `[]` or `none`).
    pub init: Option<Expr>,
    pub role: StateRole,
    /// What a read may miss, when the state is `Replicated[T, c]` with `c` below `linear`.
    pub level: Option<Level>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StateRole {
    Program,
    /// Commits and rolls back like the others, and is no part of a world anybody looks at: not for `==`, `show`, the
    /// digest, `t.states`, nor for a drawn world.
    Kernel,
    /// An `@mmio` layout: a record of registers. A part of a world.
    Device,
    /// The owned values of a type, a `List` kept ascending. A part of a world.
    Ledger(TypeId),
}

#[derive(Clone, Debug)]
pub struct Param {
    pub name: String,
    pub ty: LTy,
    pub check: DTy,
    /// Evaluated when the argument is absent, with the earlier parameters in scope.
    pub default: Option<Expr>,
    pub labels: Vec<LabelKind>,
    /// The optimiser showed that every caller gives a value that conforms: no check at entry.
    pub trusted: bool,
    /// Of `own T`: the ledger of `T`. A trace takes the argument from there, for nobody hands on what nobody owns.
    pub owned: Option<StateId>,
}

/// The body of a `fn` or rule.
#[derive(Debug)]
pub enum Body {
    Expr(Expr),
    /// `machine { }`: ownership is checked and gone. A target may keep widths, the order of accesses, and that nothing
    /// is allocated.
    Machine(Expr),
    /// `foreign <lang> "<library>#<symbol>"`: an external call the LIR names
    /// and never runs. The evaluator blocks a check that reaches it (`B-FOREIGN`).
    Extern(Extern),
    /// Of a generic declaration: its instances have the body. A printer prints nothing.
    Template,
}

impl Body {
    /// What runs, when the program says it.
    pub fn expr(&self) -> Option<&Expr> {
        match self {
            Body::Expr(e) | Body::Machine(e) => Some(e),
            Body::Extern(_) | Body::Template => None,
        }
    }

    pub(crate) fn expr_mut(&mut self) -> Option<&mut Expr> {
        match self {
            Body::Expr(e) | Body::Machine(e) => Some(e),
            Body::Extern(_) | Body::Template => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Extern {
    /// `c`, `rust`, ... as written.
    pub lang: String,
    /// The part before `#` (`raylib`); empty when the symbol has no `#`.
    pub library: String,
    /// The part after `#` (`DrawCube`).
    pub symbol: String,
    /// The world effects it performs, from `@uses` (`screen.write`).
    pub effects: Vec<String>,
}

/// `@pre`, `@post`: true, or the call stops `E-CLAIM-PRE` or `E-CLAIM-POST` at `span`. Never a refusal.
#[derive(Clone, Debug)]
pub struct Contract {
    pub cond: Expr,
    pub span: Span,
    /// The condition as written, for messages.
    pub text: String,
}

/// What a call may cost.
#[derive(Clone, Debug, Default)]
pub struct Budget {
    pub within: Option<Within>,
    /// `@alloc(none)`.
    pub no_alloc: bool,
}

/// `@within(20us)` `@within(0.5ms, per: 10_000)` `@within(30s, over: stop)`, in nanoseconds.
#[derive(Clone, Copy, Debug)]
pub struct Within {
    pub limit: i128,
    /// So many calls take no longer than that together; without it each one. A task has none.
    pub per: Option<i128>,
    pub over: Over,
}

/// A `fn`. Prologue: fill defaults in order (earlier parameters in scope), `conform` every parameter in order, `guards`,
/// `pre`, and `olds` as locals. Then the body, `conform` of the result, and `post` with the local `result`.
#[derive(Debug)]
pub struct Func {
    pub info: Info,
    pub params: Vec<Param>,
    pub result: LTy,
    pub result_check: Option<DTy>,
    /// Whatever the body gives comes from where it was held to `result_check` already, so a printer leaves the check out
    /// ([`Func::asks`]). The evaluator keeps it.
    pub result_trusted: bool,
    /// Who may ask.
    pub guards: Vec<Guard>,
    pub pre: Vec<Contract>,
    pub body: Body,
    pub post: Vec<Contract>,
    /// What each `old(e)` of `post` is: the name of the local, and its value before the body.
    pub olds: Vec<(String, Expr)>,
    /// `@uses` as written.
    pub uses: Vec<String>,
    /// `@on(...)`: how somebody outside asks it, for a library's runtime.
    pub triggers: Vec<Note>,
    pub budget: Budget,
    /// `@memo(n)`: how many results are kept.
    pub memo: Option<u64>,
    /// It is a `fn` once more, over the rows that whoever asks may read.
    pub copy_of: Option<CopyOf>,
    /// It gives the rows of this state that its caller may read, each under its key.
    pub view_of: Option<StateId>,
}

/// Of a copy that `expand` makes: it promises what the `fn` in the text does, and of a state it sees some of the rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CopyOf {
    pub func: FnId,
    /// Who asks: a `fn` with an `@access` that comes to it, the first where there are more.
    pub asks: FnId,
    /// The first parameters are the rows of these states, each as the `fn` beside it gives them to a caller.
    pub views: Vec<(StateId, FnId)>,
}

impl Func {
    /// What a result has to be checked against.
    pub fn asks(&self) -> Option<&DTy> {
        self.result_check.as_ref().filter(|_| !self.result_trusted)
    }
}

impl Rule {
    /// As [`Func::asks`].
    pub fn asks(&self) -> Option<&DTy> {
        self.result_check.as_ref().filter(|_| !self.result_trusted)
    }
}

/// A rule: a world transition. Prologue: defaults and `conform` as a `fn`; the guards of kind `Access`; `replay`; those
/// of kind `Edge`; `pre`; the guards of kind `Guard`; `olds`. A guard that is false, or fails while it is evaluated,
/// fails with its error. Then the body, `conform` of the result, and `post`. Called from outside a rule it
/// is atomic: on any failure the world and the effects it buffered are
/// restored; on success the buffered effects are sent. Called inside a rule
/// it joins that rule's step.
#[derive(Debug)]
pub struct Rule {
    pub info: Info,
    pub params: Vec<Param>,
    pub result: LTy,
    pub result_check: Option<DTy>,
    /// As [`Func::result_trusted`].
    pub result_trusted: bool,
    pub kind: RuleKind,
    /// In the order they run.
    pub guards: Vec<Guard>,
    /// `@idempotent(key)`.
    pub replay: Option<Replay>,
    pub pre: Vec<Contract>,
    pub body: Body,
    pub post: Vec<Contract>,
    /// As [`Func::olds`].
    pub olds: Vec<(String, Expr)>,
    pub uses: Vec<String>,
    /// `@on(...)` as data: `cli("add")`. An event has the rule among its listeners, and a timer is the kernel's.
    pub triggers: Vec<Note>,
    pub budget: Budget,
    /// What makes it a task.
    pub task: Option<Task>,
    /// The rule with `@idempotent` whose guards, contracts and body this one has. It runs where no reply is kept yet.
    pub first_of: Option<RuleId>,
    /// The rule that this one calls for whoever its first parameter is, or the task whose steps it has. In a trace a call
    /// of it is one of that rule, by the other arguments.
    pub on_behalf: Option<RuleId>,
    /// What its `Edge` guards ask about. `expand` takes it: a write that moves a record from there is asked no more.
    pub asked: Vec<Asked>,
}

/// A place that somebody is asked about before a body runs, by keys that are the same in it.
#[derive(Clone, Debug)]
pub struct Asked {
    pub state: StateId,
    /// To the flow's field.
    pub path: Vec<PlaceStep>,
    /// The variants out of which the rule has an edge that this move may take.
    pub from: Vec<u32>,
}

impl Rule {
    /// Whether it promises something of its runs, a key, tries or a budget that ends one: then it has a run whoever calls
    /// it. The steps of any other task are steps of the one that calls it.
    pub fn has_own_run(&self) -> bool {
        let ends = self.budget.within.is_some_and(|w| w.over != Over::Report);
        let tries = self.task.as_ref().is_some_and(|t| !t.retry.is_empty());
        self.kind == RuleKind::Task && (self.replay.is_some() || tries || ends)
    }

    /// The guards that are asked before `pre`, which are access and the edges of flows, and those behind it.
    pub fn around_pre(&self) -> (&[Guard], &[Guard]) {
        let late = |g: &Guard| g.kind == GuardKind::Guard;
        self.guards.split_at(self.guards.iter().position(late).unwrap_or(self.guards.len()))
    }
}

#[derive(Clone, Debug)]
pub struct Guard {
    pub cond: Expr,
    pub error: Refusal,
    pub kind: GuardKind,
    pub span: Span,
    pub via: Via,
}

/// What a guard that does not hold fails with: `Closed(at: now())`.
#[derive(Clone, Debug)]
pub struct Refusal {
    pub name: String,
    /// The record its data has, when the error is declared with one.
    pub ty: Option<TypeId>,
    pub args: Vec<Expr>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuardKind {
    /// `@access`.
    Access,
    /// Who may take the edge of a flow the body certainly tries.
    Edge,
    /// `@guard`.
    Guard,
}

impl GuardKind {
    pub fn as_str(self) -> &'static str {
        match self {
            GuardKind::Access => "access",
            GuardKind::Edge => "edge",
            GuardKind::Guard => "guard",
        }
    }
}

/// `@idempotent(key)`: the first reply under a key is the reply of every later call; the same key with other arguments
/// fails `KeyReused`. Of a task: a key has one run. `expand` makes tables and rules of it.
#[derive(Debug)]
pub struct Replay {
    pub key: Expr,
}

/// What a task says of its runs. `expand` makes tables and rules of it.
#[derive(Debug)]
pub struct Task {
    pub retry: Vec<Retry>,
}

/// `@retry(5, on: Unreachable, backoff: exponential, exhausted: give_up)`: the first that names the error applies.
#[derive(Clone, Debug)]
pub struct Retry {
    /// All attempts, the first included.
    pub tries: u32,
    pub on: Option<String>,
    pub backoff: Backoff,
    pub exhausted: Option<Exhausted>,
}

/// `event placed(order: Order);`.
#[derive(Debug)]
pub struct Event {
    pub info: Info,
    pub params: Vec<Param>,
    /// In the order they run in.
    pub listeners: Vec<Listener>,
}

/// `flow Life(at: Task.status);`: only these moves of the field are legal.
#[derive(Debug)]
pub struct Flow {
    pub info: Info,
    /// One type, or of a generic type each that the program has with some arguments.
    pub records: Vec<TypeId>,
    pub field: u32,
    pub edges: Vec<Edge>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edge {
    /// Tags of the sum.
    pub from: u32,
    pub to: u32,
    /// The rule that may take it.
    pub via: Option<RuleId>,
    /// Who may.
    pub by: Option<Subject>,
    /// It is taken by itself this many nanoseconds after the place took `from`.
    pub after: Option<i128>,
    pub span: Span,
}

/// What waits and what falls due, as ordinary states, functions and rules of a module `kernel`, which `expand` makes: so
/// commit, rollback and stores need nothing of their own for them. This says which is which, to a runtime that performs
/// what comes next (`README.md`, In the LIR).
#[derive(Debug)]
pub struct Kernel {
    /// `Time`.
    pub now: StateId,
    /// The record `Counters(commits, starts, ids, seed, words)`.
    pub counters: StateId,
    /// `List[Queued(commit, item)]`.
    pub queue: StateId,
    /// The type of an item, a sum.
    pub item: TypeId,
    /// What variant `i` of an item waits for.
    pub waits: Vec<Wait>,
    /// `fn () -> List[Turn]`: what may run now. Variant 0 is an item of the queue, `(number)`; variant `i + 1` a run of
    /// `runs[i]`, `(number, key)`.
    pub ready: FnId,
    /// `fn (turn: Turn) -> Text`: whose turn that is, by the whole name of the rule.
    pub who: FnId,
    /// `fn () -> Int`: how much is under way, deliveries that wait and runs that have not ended.
    pub unfinished: FnId,
    /// `rule (number: Int) -> Queued`: takes this one out of the queue.
    pub take: RuleId,
    /// `fn () -> List[Due(at: Time, what: What)]`: what falls due, the first first.
    pub due: FnId,
    /// What variant `i` of a `What` is.
    pub falls: Vec<Fall>,
    pub timers: Vec<Timer>,
    /// `rule (to: Time)`: sets `now`; each timer is due next at its first time after it.
    pub set: RuleId,
    /// `rule ()`: what is still under way is gone, the queue and the runs that live. A trace begins with it.
    pub forget: RuleId,
    /// `core.crash()`: the call that a crash is in a trace. Only when a law names it.
    pub crash: Option<RuleId>,
    /// One per task.
    pub runs: Vec<TaskRuns>,
    /// What a step gave: one variant for each site, `(gave: Outcome)`, and the last, `(at: Time)`, when a block began. Before
    /// that one, where a task can wait for a run, `Waits(site: Int, on: Waited)`: the call at that site waits for it.
    pub entry: TypeId,
    /// Where site `i` is: the task that has it, and its number among those of that task, its guards before its body.
    pub sites: Vec<(RuleId, u32)>,
    /// One per state that holds places of a flow with an edge that has `after`.
    pub since: Vec<Since>,
    /// What is at hand of the queue and of the runs, where anybody can wait in them.
    pub index: Option<Index>,
}

/// What a store does not say. `states` follow from the queue and the tables of runs: every rule that writes to those keeps
/// them, and no store has them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Index {
    pub states: Vec<StateId>,
    /// `rule ()`: makes them again. A timer that the store does not know is due at its first time after `now`, and one that
    /// the program does not have is gone. Who has read a store calls it before anything else.
    pub again: RuleId,
    /// `rule (commit, listener)`: something was put at the end of the queue.
    pub came: Option<RuleId>,
}

impl Kernel {
    /// Whether all that `r` does is to keep the index.
    pub fn keeps_index(&self, r: RuleId) -> bool {
        let of_runs = self.runs.iter().flat_map(|t| [t.indexed, t.dropped]);
        of_runs.chain(self.index.iter().map(|i| i.came)).any(|kept| kept == Some(r))
    }

    /// Whether this state follows from others.
    pub fn is_index(&self, s: StateId) -> bool {
        self.index.as_ref().is_some_and(|i| i.states.contains(&s))
    }
}

/// Who an item of the queue calls. Its fields are the arguments of the parameters that `given` names, in order; any
/// other parameter takes its default.
#[derive(Clone, Debug)]
pub struct Wait {
    /// `None`: a call that a run left behind.
    pub event: Option<EventId>,
    pub rule: RuleId,
    pub given: Vec<bool>,
}

/// Something that falls due.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fall {
    /// `timers[i]`; without fields.
    Timer(u32),
    /// The rule of a deadline: its arguments are the fields.
    Deadline(RuleId),
    /// A run of `runs[i]` whose backoff is over: `(number, key)`.
    Wake(u32),
}

/// `rule` is called, or started when it is a task, after `fired`, a rule without parameters that says when it is due next.
#[derive(Clone, Debug)]
pub struct Timer {
    pub rule: RuleId,
    /// What a store calls it, `remind.ring every(1s)`: its rule, and its trigger with the values of the arguments.
    pub name: String,
    pub fired: RuleId,
    /// What `fired` asks: when it is due next after the local `after`. The evaluator asks it a second time; `None` for a
    /// timer of core, which counts from the beginning of time.
    pub next: Option<Expr>,
    /// A call of `rule` that changes nothing changes nothing at a later time either, in the same states: it asks no
    /// handler, the clock and chance among them.
    pub timeless: bool,
}

/// The runs of a task, by key, and what takes one from its start to its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TaskRuns {
    pub task: RuleId,
    /// `Map[key, Run(number, key, args, attempt, tries, began, sleeps, journal, end)]`, with `end` one of
    /// `Live | Well(reply) | Failed`; then `due`, when it was started, where there are `facts`; and `waits`, where the task
    /// can wait for a run: for which it does.
    pub runs: StateId,
    /// `Map[number, key]`: its runs that have not ended, where `runs` keeps the others too (`@idempotent`).
    pub live: Option<StateId>,
    /// `rule (key)`: this run was written, so its place in [`Kernel::index`] is another.
    pub indexed: Option<RuleId>,
    /// `rule (key)`: the journal of this run is about to be emptied, so it waits for nobody.
    pub dropped: Option<RuleId>,
    /// `rule (the task's parameters) -> Started`: `Began(key) | Joined(key) | Known(reply)`.
    pub start: RuleId,
    /// `rule (key)`: the attempt begins now.
    pub began: RuleId,
    /// `fn (key, path: List[Int]) -> Option[Entry]`: what the step at `path` gave.
    pub noted: FnId,
    /// `rule (key, path, entry)`.
    pub note: RuleId,
    /// `rule (key)`: it sleeps no more, and waits for nobody.
    pub wake: RuleId,
    /// `rule (key, reply)`: the run ended well.
    pub well: RuleId,
    /// `rule (key, error, shown, direct) -> Bool`: an attempt failed. True: so did the run.
    pub failed: RuleId,
    /// `fn (key) -> Facts(attempt: Int, due: Time, key: Text)`: what `run.attempt`, `run.due` and `run.key` give in a body
    /// whose steps are of this run. Only in a program where a body asks.
    pub facts: Option<FnId>,
    /// Of a task that others call, and that has a run of its own then.
    pub called: Option<Called>,
    /// `rule (key, on: List[Waited], until: Option[Time]) -> Bool`: a pass came to where it can only wait, for these runs, and
    /// until then at most. True: nothing is left that could end one of them. Of a task that can come to it.
    pub hold: Option<RuleId>,
    /// Of a task that asks the outside, in a program with an app: a test has each reply at once, an app between two turns.
    pub asks: Option<Asks>,
}

/// What stands between a run and those that wait for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Called {
    /// `fn (site: Int, key) -> Entry`: what a journal has at a call until that run has ended, `Waits(site, on)`.
    pub waits: FnId,
    /// `rule (key, gave: Outcome)`: the run ended so. That stands where a journal had it wait, and who waited goes on.
    pub ended: RuleId,
}

/// What an app needs of a run while calls of it are out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Asks {
    /// `fn (key) -> Text`: the key as `tasks.dead` has it.
    pub said: FnId,
    /// `rule (key, until: Option[Time])`: it sleeps until then, or no more. Of a task with a `race` that has a timeout.
    pub sleep: Option<RuleId>,
}

/// `stays(value of state, now)` is what `since` holds when `state` is written from outside every rule: each place took its
/// variant now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Since {
    pub state: StateId,
    pub since: StateId,
    pub stays: FnId,
}

#[derive(Debug)]
pub struct Test {
    pub info: Info,
    /// Generated from their declared types when the test is a property.
    pub params: Vec<Param>,
    /// What its body returns, `()` when it returns nothing: the type of the
    /// value a `@cases` row expects.
    pub result: LTy,
    pub result_check: Option<DTy>,
    pub given: Vec<Given>,
    pub body: Block,
    /// What the draws of a property lean on; empty for a test without parameters.
    pub mentions: Mentions,
}

/// One `@given` item, applied left to right to the initial world.
#[derive(Debug)]
pub enum Given {
    /// Evaluate in no scope, then write as [`Place`] says.
    Place { place: Place, value: Expr },
    /// The end world of another test (run once, remembered).
    Test(TestId),
    /// The same behind another item. Each name of `takes` is what the state holds at that end; `call`, of a rule of the
    /// kernel and part of no commit, puts it over the world that stands. It fails where an item before says otherwise:
    /// `E-WORLD`. Made by `expand`.
    Join { test: TestId, takes: Vec<(String, StateId)>, call: Expr },
    /// A call, and what it changes.
    Do(Expr),
    /// Another pretend of a handler, with its configuration: `None` for a parameter that takes its default.
    Install { pretend: PretendId, args: Vec<Option<Expr>> },
}

#[derive(Debug)]
pub struct Law {
    pub info: Info,
    pub params: Vec<Param>,
    /// Which parameter is the trace. `None`: the law is over values, and asks nothing of a world.
    pub trace: Option<usize>,
    /// Which parameter is a second trace, of the same rules and from the same start: the law compares two runs. In
    /// neither does anything happen but calls.
    pub beside: Option<usize>,
    /// The world that every trace starts from, items applied as those of a [`Test`]. Empty: the starts are drawn.
    pub given: Vec<Given>,
    /// The rules the trace calls. After `expand`, neither one of a timer nor one that listens to an event which the
    /// trace emits: those run when their time or their event comes.
    pub traced: Vec<RuleId>,
    /// Of the rules the law names, those of timers: the only ones that fire in its trace. Made by `expand`.
    pub fires: Vec<RuleId>,
    /// The rules that may build a reached start world: those of the traced rules' modules that a caller of the program
    /// reaches (`spec_lang_ir::laws::start_rules`); none for a law with a `given`. After `expand`, no task, no rule of a timer and none that listens to
    /// an event the program emits.
    pub start_rules: Vec<RuleId>,
    /// Whether the law, when it holds of a trace, holds of every prefix of it. Any other law is judged on each prefix.
    pub whole_decides: bool,
    /// The laws whose `false` on a drawn world keeps a trace of this one from starting there, in the order they are
    /// asked. This one is among them when it is assumed before each step (`spec_lang_ir::laws::narrowing`).
    pub starts_under: Vec<LawId>,
    /// Whether a stored world must meet it.
    pub binds_stored: bool,
    /// `traced`, then everything those can cause: what a step can be of.
    pub caused: Vec<RuleId>,
    /// The edges of flows with `after` that are taken by themselves in its trace, by their place in the flow.
    pub deadlines: Vec<(FlowId, u32)>,
    /// `crash` is among what it traces.
    pub crash: bool,
    /// Of the rules the law names, those that lead to a call to the outside: a task that they cause makes one. Where there
    /// is one the law is asked of traces with planned faults too (`README.md`, Planned faults).
    pub calls_out: Vec<RuleId>,
    /// Time passes in its trace.
    pub timed: bool,
    /// What its rules are about, by the types of their parameters that key a state: a close trace stays with a few of each
    /// (`spec_lang_ir::laws::things`).
    pub things: Vec<Thing>,
    /// It says `eventually` or `within`: what comes after the last step of its trace counts too.
    pub ahead: bool,
    /// The longest `within`, in nanoseconds; `None` where it says `eventually` too, or a length that only a trace gives.
    pub horizon: Option<i128>,
    /// It says `within`: time passes in its traces only while nothing waits (`spec_lang_ir::laws::is_prompt`).
    pub prompt: bool,
    pub body: Expr,
    /// What the draws of its traces lean on.
    pub mentions: Mentions,
}

impl Law {
    /// The parameters beside the traces.
    pub fn others(&self) -> impl Iterator<Item = &Param> {
        let is_trace = |i| Some(i) == self.trace || Some(i) == self.beside;
        self.params.iter().enumerate().filter(move |(i, _)| !is_trace(*i)).map(|(_, p)| p)
    }

    /// Nothing happens in its traces but calls: no time passes, nothing is caused and nothing stops the process.
    pub fn only_calls(&self) -> bool {
        !self.crash && !self.timed && self.deadlines.is_empty() && self.fires.is_empty() && self.caused == self.traced
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckKind {
    Case,
    Test,
    Property,
    Law,
}

impl CheckKind {
    pub fn as_str(self) -> &'static str {
        match self {
            CheckKind::Case => "case",
            CheckKind::Test => "test",
            CheckKind::Property => "property",
            CheckKind::Law => "law",
        }
    }
}

/// One check, named as `spec-lang test` names it: the declaration, and for a
/// `@cases` row ` case[i]`.
#[derive(Debug)]
pub struct Check {
    pub name: String,
    pub module: String,
    pub kind: CheckKind,
    /// The declaration, qualified.
    pub decl: String,
    pub what: CheckWhat,
}

#[derive(Debug)]
pub enum CheckWhat {
    /// One `@cases` row: run the target with the arguments (`None`: the
    /// default) and compare its value or refusal with what is expected.
    Case {
        target: CaseTarget,
        args: Vec<Option<Expr>>,
        expect: Expected,
    },
    /// A test without parameters: its `@given` world, then its steps.
    Test(TestId),
    /// A test with parameters, run with generated arguments.
    Property(TestId),
    Law(spec_lang_ir::LawId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaseTarget {
    Fn(FnId),
    /// A parameterised test with `@cases`: the row's values are its parameters.
    Test(TestId),
}

/// A library handler: a group of operations a library's runtime performs
/// (`out.line`), and what tests run instead (its pretend).
#[derive(Debug)]
pub struct Handler {
    pub name: String,
    /// Who declares it: a library, or a module of the program by its whole name.
    pub library: String,
    /// The effect labels it adds (`out.write`).
    pub labels: Vec<String>,
    pub ops: Vec<HandlerOp>,
    pub pretend: Option<PretendId>,
}

/// Who may use an operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpKind {
    /// Called by rules: it changes the world outside.
    Rule,
    /// Called by any body.
    Fn,
    /// Read by tests only.
    Test,
    /// Called by tasks: it changes the world outside and may be lost.
    Task,
}

impl OpKind {
    pub fn as_str(self) -> &'static str {
        match self {
            OpKind::Rule => "rule",
            OpKind::Fn => "fn",
            OpKind::Test => "test",
            OpKind::Task => "task",
        }
    }
}

#[derive(Debug)]
pub struct HandlerOp {
    pub name: String,
    pub kind: OpKind,
    /// `None`: read as a value (`out.text`).
    pub params: Option<Vec<Param>>,
    pub result: LTy,
    pub uses: Vec<String>,
    /// What a call that is lost fails with.
    pub fails: Option<String>,
    /// It takes any argument (`Data`).
    pub open: bool,
    /// Performed by the kernel.
    pub native: Option<EngineOp>,
    /// Where its library declares it.
    pub span: Span,
}

/// What tests run for a handler: configuration (evaluated where a test installs it), state (locals the arms may change,
/// kept between calls, committed and rolled back with the world, fresh in every test), and one arm per operation.
#[derive(Debug)]
pub struct Pretend {
    pub name: String,
    pub span: Span,
    pub handler: HandlerId,
    pub config: Vec<Param>,
    pub state: Vec<Param>,
    /// Of each of these whether it is a record, which only the test reads: it begins anew where a test starts from another,
    /// and the others go on.
    pub records: Vec<bool>,
    /// Per operation, in the handler's order; `None`: not implemented
    /// (reaching it stops `E-UNSUPPORTED`).
    pub arms: Vec<Option<PretendArm>>,
}

/// An arm: the operation's arguments `conform` to its parameters, are
/// bound to these names beside the configuration and the state, and the body runs; the state's
/// locals as they end are the new state; the body's value is the reply.
#[derive(Debug)]
pub struct PretendArm {
    pub params: Vec<(String, LTy)>,
    pub body: Expr,
}
