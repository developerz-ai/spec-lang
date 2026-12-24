//! Expressions, statements, places and patterns of the LIR. Every
//! expression carries its [`LTy`]; every name is resolved; every library
//! operation is a [`Prim`]. `README.md` gives each node's evaluation order.

use crate::prim::Prim;
use crate::ty::{ClaimId, DTy, LTy};
use spec_lang_ir::num::F64;
use spec_lang_ir::{ConstId, EngineOp, EventId, FnId, HandlerId, RuleId, StateId, TypeId};
use spec_lang_syntax::Span;

#[derive(Clone, Debug)]
pub struct Expr {
    pub kind: ExprKind,
    pub ty: LTy,
    pub span: Span,
    pub via: Via,
}

/// Why something differs from the source: an index into [`crate::Lir::vias`]. 0: it does not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Via(pub u16);

/// `&&`, `||`, `implies`: left to right, stop when decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Logic {
    And,
    Or,
    Implies,
}

impl Logic {
    pub fn name(self) -> &'static str {
        match self {
            Logic::And => "and",
            Logic::Or => "or",
            Logic::Implies => "implies",
        }
    }
}

#[derive(Clone, Debug)]
pub enum ExprKind {
    Unit,
    Bool(bool),
    /// A literal of `Int` or of any type stored as one.
    Int(i128),
    Float(F64),
    Text(String),
    Bytes(Vec<u8>),
    /// `"a {x} b"`: literal parts, and values shown with `show` (`README.md`).
    Interp(Vec<Part>),
    Local(String),
    /// A constant: evaluated once, on first use, in no scope.
    Const(ConstId),
    /// The state's current value.
    State(StateId),
    /// A sum variant without fields, as a value.
    Variant {
        ty: TypeId,
        tag: u32,
    },
    /// `Some(x)`.
    Some(Box<Expr>),
    /// `none`.
    None,
    /// A checked constructor of a record (`tag` none) or a sum variant. `None`
    /// arguments take the field's default. Order: the given arguments left to
    /// right, then per field in order: its default if not given (evaluated in
    /// no scope), then `conform` to the field's declared type.
    Construct {
        ty: TypeId,
        tag: Option<u32>,
        args: Vec<Option<Expr>>,
    },
    /// A `fn` call: arguments left to right; then the callee's prologue.
    CallFn {
        func: FnId,
        args: Vec<Option<Expr>>,
    },
    /// A rule call. From a test (outside any rule) it is one atomic step;
    /// inside a rule it joins the caller's step.
    CallRule {
        rule: RuleId,
        args: Vec<Option<Expr>>,
    },
    /// `placed.emit(order)`. `expand` makes a rule call of it.
    Emit {
        event: EventId,
        args: Vec<Option<Expr>>,
    },
    /// `ship.start(order)`: the same.
    Start {
        task: RuleId,
        args: Vec<Option<Expr>>,
    },
    /// A call of a library handler's operation (`out.line(text)`): the
    /// runtime of the library performs it. In tests, the handler's pretend
    /// ([`crate::Handler`]) runs it; its state commits and rolls back with
    /// the world.
    Effect {
        handler: HandlerId,
        op: u32,
        name: String,
        args: Vec<Expr>,
    },
    /// An operation read as a value, without a call: the test handler `out.text`.
    EffectRead {
        handler: HandlerId,
        op: u32,
        name: String,
    },
    Prim {
        op: Prim,
        args: Vec<Expr>,
        /// The optimiser showed that the result of an `int.*` stays inside 128 bits.
        fits: bool,
        /// The check stage saw that the divisor is no 0 (`Typed::divides`).
        divides: bool,
    },
    Lambda(Box<Lambda>),
    /// Call a function value.
    CallLambda {
        callee: Box<Expr>,
        args: Vec<Expr>,
    },
    /// A record's field by position.
    Field {
        recv: Box<Expr>,
        ty: TypeId,
        index: u32,
        name: String,
    },
    /// A field of a sum value by name: its position in each variant, `None`
    /// where the variant has no such field (stops E-TYPE-MISMATCH there).
    VariantField {
        recv: Box<Expr>,
        ty: TypeId,
        name: String,
        by_tag: Vec<Option<u32>>,
    },
    /// `w.tasks` on a world.
    WorldState {
        recv: Box<Expr>,
        state: StateId,
    },
    /// `s.event.no`: an argument of a traced call by name; its position per
    /// rule, `None` where the rule has no such parameter (stops E-TYPE-MISMATCH).
    EventArg {
        recv: Box<Expr>,
        name: String,
        by_rule: Vec<(RuleId, Option<u32>)>,
    },
    /// `r.with(f: v)`: a copy with fields changed, each checked by `conform`.
    With {
        recv: Box<Expr>,
        ty: TypeId,
        changes: Vec<(u32, Expr)>,
    },
    /// `x.is(pattern)`: bindings do not escape.
    Is {
        value: Box<Expr>,
        pat: Pat,
    },
    If {
        cond: Box<Expr>,
        then: Box<Expr>,
        els: Box<Expr>,
    },
    Logic {
        op: Logic,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    /// `a < b <= c`: each link evaluates its right side only when every
    /// earlier link held; false at the first that does not. A link is
    /// `op(left, right)`, except `x in c`, which is `op(c, x)`
    /// ([`Prim::is_containment`]).
    Compare {
        first: Box<Expr>,
        links: Vec<(Prim, Expr)>,
    },
    /// `value else fallback`: a failure of `value` gives `fallback`. With
    /// `unwrap` (the value is an `Option` and the source allows it), `none`
    /// gives `fallback` too and `Some(v)` gives `v`.
    Else {
        value: Box<Expr>,
        fallback: Box<Expr>,
        unwrap: bool,
    },
    /// `fail Name(data)`: arguments left to right, then the failure.
    Fail {
        name: String,
        /// The record its data has, when the error is declared with one.
        ty: Option<TypeId>,
        args: Vec<Expr>,
    },
    /// `try_call(x)`: `Ok(value)` or `Err(failure)`, the writes of a call that failed undone. A stop is not caught.
    TryCall(Box<Expr>),
    /// Arms in order; the first whose pattern matches. No arm: stops E-RUNTIME.
    Match {
        scrutinee: Box<Expr>,
        arms: Vec<Arm>,
    },
    /// A block as a value: its `return`, or `()` when it ends without one.
    Block(Block),
    /// `?name`: reaching it blocks the check (`F-BLOCKED`).
    Hole(String),
    Tuple(Vec<Expr>),
    List(Vec<Expr>),
    SetOf(Vec<Expr>),
    /// Entries left to right; a later equal key replaces an earlier one.
    MapOf(Vec<(Expr, Expr)>),
    Range {
        lo: Box<Expr>,
        hi: Box<Expr>,
        inclusive: bool,
    },
    /// The same stored number or text under this node's type: `x.int` of a `u8`, `u8(n)`. Into a `Word`, a value outside
    /// its range stops E-CLAIM. Never of a collection.
    Cast(Box<Expr>),
    /// The part of `value` a pattern reached: what a name bound by `.is(..)` stands for. Only where the pattern held.
    Project {
        value: Box<Expr>,
        path: Vec<PathStep>,
    },
    /// One step of a task: replayed from the journal of its run, or done once and written there. `site` is the variant of
    /// [`crate::Kernel::entry`] that holds what it gave. Like `Look`, and `site` of the two below, made by `expand`.
    Step {
        site: u32,
        call: Box<Expr>,
    },
    /// A call of a task that has a run of its own: a step that ends when that run does. `start` calls the rule that starts
    /// it, or finds it; the journal has what the end of the run gave, and until then for which run this one waits.
    Await {
        site: u32,
        task: RuleId,
        start: Box<Expr>,
    },
    /// A read of state in the body of a task: journalled, so that a replay takes the same branches. Not a step.
    Look {
        site: u32,
        value: Box<Expr>,
    },
    /// `all(..)`: branch i runs under the step prefix `[site, i]`; a tuple of what they give.
    All {
        site: u32,
        branches: Vec<Expr>,
    },
    /// `race(..)`: the same, and the first that succeeds is the value.
    Race {
        site: u32,
        branches: Vec<Expr>,
        timeout: Option<Box<Expr>>,
    },
    /// An operation of core: `clock.advance(d)`, `tasks.drain()`, `random.token()`. The kernel performs it.
    Engine {
        op: EngineOp,
        args: Vec<Expr>,
    },
    /// `t.within(d, p)`, `t.eventually(p)`, from `here`: a step, a world, or the start of the trace.
    Liveness {
        trace: Box<Expr>,
        here: Option<Box<Expr>>,
        within: Option<Box<Expr>>,
        pred: Box<Expr>,
    },
    /// A value as `Data`, with its type for `show`.
    ToData(Box<Expr>),
    /// `Data` as a value of a type; one that does not conform fails `BadData`.
    FromData {
        value: Box<Expr>,
        to: DTy,
    },
    /// One pass over a collection, for a chain of `list.*`. Only the optimiser makes it.
    Iter {
        source: Box<Expr>,
        stages: Vec<Stage>,
        sink: Sink,
    },
}

/// What happens to each item on its way. Each holds a function of the item, or a number.
#[derive(Clone, Debug)]
pub enum Stage {
    Filter(Expr),
    Map(Expr),
    FlatMap(Expr),
    Take(Expr),
}

impl Stage {
    pub fn expr(&self) -> &Expr {
        match self {
            Stage::Filter(e) | Stage::Map(e) | Stage::FlatMap(e) | Stage::Take(e) => e,
        }
    }

    pub(crate) fn expr_mut(&mut self) -> &mut Expr {
        match self {
            Stage::Filter(e) | Stage::Map(e) | Stage::FlatMap(e) | Stage::Take(e) => e,
        }
    }
}

/// What the items that arrive become.
#[derive(Clone, Debug)]
pub enum Sink {
    List,
    Set,
    Count,
    Sum,
    Any(Box<Expr>),
    All(Box<Expr>),
    Find(Box<Expr>),
    Fold { start: Box<Expr>, f: Box<Expr> },
}

impl Sink {
    pub fn exprs(&self) -> Vec<&Expr> {
        match self {
            Sink::List | Sink::Set | Sink::Count | Sink::Sum => Vec::new(),
            Sink::Any(e) | Sink::All(e) | Sink::Find(e) => vec![e],
            Sink::Fold { start, f } => vec![start, f],
        }
    }

    pub(crate) fn exprs_mut(&mut self) -> Vec<&mut Expr> {
        match self {
            Sink::List | Sink::Set | Sink::Count | Sink::Sum => Vec::new(),
            Sink::Any(e) | Sink::All(e) | Sink::Find(e) => vec![e],
            Sink::Fold { start, f } => vec![start, f],
        }
    }
}

#[derive(Clone, Debug)]
pub enum Part {
    Lit(String),
    /// Text as it is; any other value as `show` prints it.
    Show(Expr),
}

/// A lambda. Captured locals are copied when the lambda is made.
#[derive(Clone, Debug)]
pub struct Lambda {
    pub params: Vec<(String, LTy)>,
    pub captures: Vec<(String, LTy)>,
    pub result: LTy,
    pub body: LambdaBody,
}

#[derive(Clone, Debug)]
pub enum LambdaBody {
    Expr(Expr),
    Block(Block),
}

#[derive(Clone, Debug)]
pub struct Arm {
    pub pat: Pat,
    pub value: Expr,
}

/// Statements; `ty` is what a `return` inside gives (the block's value type).
#[derive(Clone, Debug)]
pub struct Block {
    pub stmts: Vec<Stmt>,
    pub ty: LTy,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
    pub via: Via,
}

#[derive(Clone, Debug)]
pub enum StmtKind {
    /// `let`/`var`; with `check`, the value must `conform` to it.
    Let {
        name: String,
        mutable: bool,
        ty: LTy,
        check: Option<DTy>,
        value: Expr,
    },
    /// Evaluate the value, then the place's keys; then write as [`Place`]
    /// says. A map key that is the last step adds or replaces; any other
    /// missing key or index fails Missing.
    Assign {
        place: Place,
        value: Expr,
    },
    /// `place.push(x)` and the like: evaluate the arguments, read the place,
    /// apply `op` (whose first argument is the place's value), then write as
    /// [`Place`] says.
    Mutate {
        place: Place,
        op: Prim,
        args: Vec<Expr>,
        /// Of an `atomic.add`: what the place held before, for the statements behind it.
        was: Option<Box<Was>>,
    },
    Expr(Expr),
    Return(Option<Expr>),
    /// In a test: false fails the check (`F-TEST`).
    Assert(Expr),
    /// `iter` is a `List`, evaluated once before the loop.
    For {
        var: String,
        ty: LTy,
        iter: Expr,
        body: Block,
    },
    While {
        cond: Expr,
        body: Block,
    },
    If {
        cond: Expr,
        then: Block,
        els: Option<Block>,
    },
    /// Arms in order; the first whose pattern matches runs. The arms cover every value.
    Match {
        scrutinee: Expr,
        arms: Vec<StmtArm>,
    },
    /// A test step `subject -> value;` or `subject -> fail E;`.
    Expect {
        subject: Expr,
        expect: Expected,
    },
}

/// What was in a place before a change of it, found in the same step.
#[derive(Clone, Debug)]
pub struct Was {
    pub name: String,
    /// The place, read by itself: the same value to a printer whose language has one thread.
    pub read: Expr,
}

#[derive(Clone, Debug)]
pub struct StmtArm {
    pub pat: Pat,
    pub body: Block,
}

/// What a test step or a `@cases` row expects.
#[derive(Clone, Debug)]
pub enum Expected {
    Value(Expr),
    /// A refusal by name; with arguments, its data must be equal too.
    Fail {
        name: String,
        args: Vec<Expr>,
    },
}

/// A place a statement writes. A write checks, in this order, `check` and
/// `key` before it, and `around` on the value it makes; the first that is
/// broken stops E-CLAIM, and nothing is stored.
#[derive(Clone, Debug)]
pub struct Place {
    pub root: PlaceRoot,
    pub path: Vec<PlaceStep>,
    /// The type of the value at the end of the path.
    pub ty: LTy,
    /// The declared type the written value must meet. A state's place always
    /// has one; a local's only when the type leaves something to check: the
    /// type written on the `var`, or on the record field it ends in.
    pub check: Option<DTy>,
    /// What this statement writes comes from where it was held to `check` already, so a printer leaves the check out
    /// ([`Place::asks`]). The evaluator keeps it.
    pub trusted: bool,
    /// The declared type the key must meet when the path ends in a map key,
    /// which the write may add. `None`: nothing to check.
    pub key: Option<DTy>,
    /// The claims of the places around the written one: `(depth, claim)`,
    /// the claim holds of the root's new value after `depth` steps of
    /// `path`. Innermost first. Empty when no enclosing type has a claim.
    pub around: Vec<(u32, ClaimId)>,
}

#[derive(Clone, Debug)]
pub enum PlaceRoot {
    State(StateId),
    Local(String),
}

#[derive(Clone, Debug)]
pub enum PlaceStep {
    Field {
        ty: TypeId,
        index: u32,
    },
    MapKey(Expr),
    ListIndex(Expr),
    /// Of an array: outside stops E-CLAIM.
    ArrayIndex(Expr),
}

/// A pattern compiled to steps run in order against the scrutinee: the first
/// failing test means no match; bindings are made as they come.
#[derive(Clone, Debug, Default)]
pub struct Pat {
    pub steps: Vec<PatStep>,
}

impl Pat {
    /// Whether it asks nothing: every value is of it.
    pub fn takes_all(&self) -> bool {
        self.steps.iter().all(|s| matches!(s, PatStep::Bind { .. }))
    }
}

#[derive(Clone, Debug)]
pub enum PatStep {
    /// The value at `path` is this variant of `ty` (for a reply: `Ok` is
    /// tag 0, `Err` tag 1 of the built-in `Result`).
    Tag {
        path: Vec<PathStep>,
        ty: TypeId,
        tag: u32,
    },
    /// The event at `path` is a call of `rule`.
    Event {
        path: Vec<PathStep>,
        rule: RuleId,
    },
    /// The failure at `path` is the error `name`.
    Error {
        path: Vec<PathStep>,
        name: String,
    },
    /// The value at `path` equals `value` (evaluated now).
    Equals {
        path: Vec<PathStep>,
        value: Expr,
    },
    /// The value at `path` is in the range; `by` is the primitive that says so.
    Within {
        path: Vec<PathStep>,
        lo: Expr,
        hi: Expr,
        inclusive: bool,
        by: Prim,
    },
    /// Never matches (a field the variant does not have).
    Never,
    Bind {
        name: String,
        path: Vec<PathStep>,
        ty: LTy,
    },
}

/// One step from the scrutinee into its parts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PathStep {
    /// Field `index` of variant `tag` of `ty` (`Some`'s value, a reply's payload).
    VariantField {
        ty: TypeId,
        tag: u32,
        index: u32,
    },
    /// Field `index` of the record `ty`.
    Field {
        ty: TypeId,
        index: u32,
    },
    TupleItem(u32),
    /// Argument `index` of a call of `rule`.
    EventArg {
        rule: RuleId,
        index: u32,
    },
    /// Data `index` of a failure, whose name a step before this one found.
    ErrorData(u32),
}

impl Place {
    /// What a write has to be checked against.
    pub fn asks(&self) -> Option<&DTy> {
        self.check.as_ref().filter(|_| !self.trusted)
    }

    /// The state, when the place is a whole one.
    pub fn whole_state(&self) -> Option<StateId> {
        match &self.root {
            PlaceRoot::State(s) if self.path.is_empty() => Some(*s),
            PlaceRoot::State(_) | PlaceRoot::Local(_) => None,
        }
    }
}

impl Expr {
    pub fn new(kind: ExprKind, ty: LTy, span: Span) -> Self {
        Expr { kind, ty, span, via: Via::default() }
    }

    /// An operation on these values that may leave 128 bits.
    pub fn prim(op: Prim, args: Vec<Expr>, ty: LTy, span: Span) -> Self {
        Expr::new(ExprKind::Prim { op, args, fits: false, divides: false }, ty, span)
    }
}

impl Stmt {
    pub fn new(kind: StmtKind, span: Span) -> Self {
        Stmt { kind, span, via: Via::default() }
    }
}
