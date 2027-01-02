//! Resolved expressions, statements and patterns.
//!
//! Names are resolved: a local is [`ExprKind::Local`], a state is
//! [`ExprKind::State`], a call to a `fn`, `rule`, record or variant is
//! [`ExprKind::Call`] with its arguments already by parameter.
//! What is still dynamic, because the IR has no expression types, is member
//! access on a value: [`ExprKind::Prop`] (`x.size`, `t.status`) and
//! [`ExprKind::Method`] (`xs.filter(...)`) are looked up on the value.

use crate::date::Date;
use crate::ids::*;
use crate::name::Name;
use crate::num::{Num, Suffix, Word};
use crate::patterns::Regex;
use crate::ty::{Ty, TyArg};
use spec_lang_syntax::Span;
pub use spec_lang_syntax::ast::{CmpOp, UnOp};
use std::sync::Arc;

/// Not comparable: two spellings of one claim are two expressions.
#[derive(Clone, Debug)]
pub struct Expr {
    /// [`ExprId::NONE`] until the program is whole.
    pub id: ExprId,
    pub kind: ExprKind,
    pub span: Span,
}

impl Expr {
    /// What stands where an expression means nothing, which is told: the rest of the body is looked at all the same, and
    /// nothing is said of this one again.
    pub fn wrong(span: Span) -> Expr {
        Expr::new(ExprKind::Hole { name: String::new(), ty: None }, span)
    }

    /// Whether this is [`Self::wrong`].
    pub fn is_wrong(&self) -> bool {
        matches!(&self.kind, ExprKind::Hole { name, .. } if name.is_empty())
    }

    pub fn new(kind: ExprKind, span: Span) -> Self {
        Expr { id: ExprId::NONE, kind, span }
    }
}

/// Whether the `by` of `x ± by` is a share of the size of `x`: a percent beside what is none. `70% ± 2%` is from 68 % to
/// 72 %.
pub fn relative(x: &Expr, by: &Expr) -> bool {
    let percent = |e: &Expr| matches!(&e.kind, ExprKind::Num(n) if n.suffix == Suffix::Percent);
    percent(by) && !percent(x)
}

/// Binary operators that evaluate both sides, plus the three that short-circuit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    /// `/`: on `Int` an open choice (`E-OPEN`), see `docs/idea/28-standard-library.md`.
    Div,
    Mod,
    Pow,
    Band,
    Bor,
    Bxor,
    Shl,
    Shr,
    /// Left to right, stops when decided.
    And,
    Or,
    Implies,
}

#[derive(Clone, Debug)]
pub enum ExprKind {
    // ---- literals ----
    Unit,
    Bool(bool),
    /// A whole number without a suffix.
    Int(i128),
    /// Any other number: `0.5`, `10ms`, `4KiB`, `19.99USD`, `1u64`.
    Num(Num),
    /// A text with escapes processed and no interpolation.
    Text(String),
    /// `"a {x} b"`.
    Interp(Vec<InterpPart>),
    /// `b".."`, `re".."`, `url".."`, `date".."`.
    Lit(Lit),
    // ---- names ----
    /// A parameter, `let`/`var`, `for` variable, pattern binding, lambda
    /// parameter, `it`, or `self` in a claim.
    Local(Name),
    Const(ConstId),
    /// Reads the state's current value.
    State(StateId),
    /// A variant with no fields used as a value (`Open`, `none`).
    Variant {
        ty: TypeId,
        tag: u32,
    },
    /// A value parameter of the generic declaration, read as an `Int`: `n` in `type Bitmap[n: Int]`.
    Generic(u32),
    /// `?name`: runs until reached, then the test is blocked. With the type the source gives it.
    Hole {
        name: String,
        ty: Option<Ty>,
    },
    // ---- calls ----
    /// A call whose callee is known.
    Call {
        callee: Callee,
        /// The type arguments written: `first[Task](xs)`.
        targs: Vec<TyArg>,
        args: Args,
    },
    /// A call of a value (a lambda held in a local).
    CallValue {
        callee: Box<Expr>,
        args: Vec<Expr>,
    },
    /// `recv.name(args)`: a member of a type, looked up on the value.
    Method {
        recv: Box<Expr>,
        name: Name,
        args: Vec<Arg>,
    },
    /// `recv.name`: a record field, a member without parentheses (`size`, `keys`,
    /// `steps`, ...), a state of a world, or an argument of an event.
    Prop {
        recv: Box<Expr>,
        name: Name,
    },
    /// `recv[key]`: fails `Missing` when absent.
    Index {
        recv: Box<Expr>,
        key: Box<Expr>,
    },
    /// `recv.with(f: v, ...)`.
    With {
        recv: Box<Expr>,
        fields: Vec<(Name, Expr)>,
    },
    /// An operation of a library's handler read as a value, without a call:
    /// `out.text`, a test handler.
    EffectRead(Effect),
    /// `try_call(f(x))`: what the call replies, a failure too. Its operand is a [`ExprKind::Call`].
    TryCall(Box<Expr>),
    /// What stands left of an `implies` in a law: false where it fails. It binds what it holds.
    Premise(Box<Expr>),
    Lambda(LambdaId),
    // ---- operators ----
    Unary(UnOp, Box<Expr>),
    Binary(BinOp, Box<Expr>, Box<Expr>),
    /// `a < b <= c`: every link holds; stops at the first that does not.
    Compare(Box<Expr>, Vec<(CmpOp, Expr)>),
    /// `value.is(pattern)`.
    Is {
        value: Box<Expr>,
        pattern: Box<Pattern>,
        /// The names the pattern gives a value, in scope where this holds.
        binds: Vec<String>,
    },
    Range {
        lo: Box<Expr>,
        hi: Box<Expr>,
        inclusive: bool,
    },
    /// `x ± by`: a range, from `x - by` to `x + by`; [`relative`] says when `by` is a share of `x`.
    Around {
        x: Box<Expr>,
        by: Box<Expr>,
    },
    // ---- collections ----
    Tuple(Vec<Expr>),
    List(Vec<Expr>),
    /// `Set(a, b)`.
    SetOf(Vec<Expr>),
    /// `Map(k -> v, ...)`.
    MapOf(Vec<(Expr, Expr)>),
    /// `Array(fill: x)`: as many as the type says.
    ArrayFill(Box<Expr>),
    // ---- control ----
    /// `if c then a else b`.
    If {
        cond: Box<Expr>,
        then: Box<Expr>,
        els: Box<Expr>,
    },
    /// `value else fallback`: a failure of `value` gives `fallback`. Whether a `none` does too, the types say.
    Else {
        value: Box<Expr>,
        fallback: Box<Expr>,
    },
    Fail(Failure),
    Match {
        scrutinee: Box<Expr>,
        arms: Vec<Arm>,
    },
    /// A block used as a value: its value is its `return`.
    Block(Block),
    /// `old(e)`, in a `@post`: what `e` is before the body.
    Old(Box<Expr>),
    // ---- the world ----
    /// `placed.emit(order)`: a statement of a `rule`.
    Emit {
        event: EventId,
        args: Args,
    },
    /// `ship.start(order)`: in a `rule`, a `task` or a test.
    Start {
        task: RuleId,
        args: Args,
    },
    /// `all(a: f(x), b: g(y))`, in a `task`: a tuple, or with names a value read by them.
    All {
        branches: Vec<Branch>,
    },
    /// `race(f(x), timeout(30s))`, in a `task`.
    Race {
        branches: Vec<Branch>,
        timeout: Option<Box<Expr>>,
    },
    /// `t.eventually(p)`, `t.within(d, p)`, on the trace in the local `trace`, from the step or the world in the local
    /// `here`, else from the start.
    Liveness {
        trace: Name,
        here: Option<Name>,
        within: Option<Box<Expr>>,
        pred: Box<Expr>,
    },
    // ---- machine altitude ----
    /// `ref p`, `mut p`: an argument.
    Borrow {
        mutable: bool,
        place: Place,
    },
    /// A use of a local that owns its value.
    Take {
        name: Name,
        how: Take,
    },
    /// A plain value becoming owned: the `return` of a result `own T`.
    Mint {
        ty: TypeId,
        value: Box<Expr>,
    },
    /// `p.load(o)`, `p.store(x, o)`, `p.replace_if(old, new, o)`, `p.fetch_add(n, o)`.
    Atomic {
        place: Place,
        op: AtomicOp,
        args: Vec<Expr>,
        order: Order,
    },
    /// `Uart.data.read()`, `Uart.data.write(x)`.
    Device {
        device: DeviceId,
        /// Index in the fields of its layout.
        field: u32,
        op: DevOp,
        value: Option<Box<Expr>>,
    },
    /// `Uart.writes`, in a test: every write so far, the register's name and the value.
    DeviceWrites(DeviceId),
    /// `s.live(Frame)`: the owned values of a type in a world, ascending.
    LiveValues {
        world: Box<Expr>,
        ty: TypeId,
    },
}

/// A literal with a prefix, read and checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lit {
    Bytes(Vec<u8>),
    Regex(Arc<Regex>),
    Url(String),
    Date(Date),
}

/// One call of `all` or `race`.
#[derive(Clone, Debug)]
pub struct Branch {
    pub name: Option<String>,
    pub value: Expr,
    pub span: Span,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Take {
    /// To another owner.
    Move,
    /// Its end: a function that takes `own T` apart.
    Consume(TypeId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AtomicOp {
    Load,
    Store,
    ReplaceIf,
    FetchAdd,
}

/// How far an atomic operation orders the ones around it, in the order of core's `type Ordering`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    Relaxed,
    Acquire,
    Release,
    Seq,
}

impl Order {
    /// As a program writes it.
    pub fn word(self) -> &'static str {
        match self {
            Order::Relaxed => "relaxed",
            Order::Acquire => "acquire",
            Order::Release => "release",
            Order::Seq => "seq",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DevOp {
    Read,
    Write,
}

/// The arguments of a call by parameter: a slice with `None` where the parameter's default applies.
#[derive(Clone, Debug, Default)]
pub struct Args {
    slots: Vec<Option<Expr>>,
    written: Vec<u32>,
}

impl Args {
    /// None yet, for `n` parameters.
    pub(crate) fn none(n: usize) -> Self {
        Args { slots: vec![None; n], written: Vec::new() }
    }

    /// Each for the parameter at its place.
    pub(crate) fn positional(args: Vec<Expr>) -> Self {
        let mut out = Args::none(args.len());
        args.into_iter().enumerate().for_each(|(i, a)| out.give(i, a));
        out
    }

    /// Those of a call of `n` parameters, each with the parameter it is for, in the order written.
    pub fn given(n: usize, args: impl IntoIterator<Item = (usize, Expr)>) -> Self {
        let mut out = Args::none(n);
        args.into_iter().for_each(|(i, a)| out.give(i, a));
        out
    }

    /// The argument written next, for parameter `i`.
    pub(crate) fn give(&mut self, i: usize, arg: Expr) {
        self.slots[i] = Some(arg);
        self.written.push(next_id(i));
    }

    /// The parameters that have an argument, in the order the source writes them.
    pub fn written(&self) -> &[u32] {
        &self.written
    }

    pub(crate) fn iter_mut(&mut self) -> impl Iterator<Item = &mut Expr> {
        self.slots.iter_mut().flatten()
    }
}

impl std::ops::Deref for Args {
    type Target = [Option<Expr>];

    fn deref(&self) -> &[Option<Expr>] {
        &self.slots
    }
}

/// A part of an interpolated text.
#[derive(Clone, Debug)]
pub enum InterpPart {
    Lit(String),
    Expr(Expr),
}

/// The target of a [`ExprKind::Call`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Callee {
    Fn(FnId),
    /// A rule; in a task or a test also a task.
    Rule(RuleId),
    /// A record type's constructor.
    Record(TypeId),
    /// A sum variant's constructor (`Some(x)`, `Held(by, until)`).
    Variant(TypeId, u32),
    /// An operation of a library's handler: `out.line(text)`.
    Effect(Effect),
    /// `Id(1)`, in tests and constants.
    Id,
    /// `Token("t1")`, in tests and constants.
    Token,
    /// `u8(n)`: `n` fits, or the claim is broken.
    Word(Word),
    /// `u8.wrap(n)`, `u32.of_bytes(b, e)`: a member called on the type's name.
    OnType(Word, OnType),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OnType {
    Wrap,
    OfBytes,
}

impl OnType {
    pub fn name(self) -> &'static str {
        match self {
            OnType::Wrap => "wrap",
            OnType::OfBytes => "of_bytes",
        }
    }
}

/// An operation of a library's handler ([`crate::Program::effect_op`]);
/// [`crate::Program::effect_name`] gives it as written (`out.line`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Effect {
    pub handler: HandlerId,
    /// Its index in the handler's operations.
    pub op: u32,
}

/// An argument of a dynamic call.
#[derive(Clone, Debug)]
pub struct Arg {
    pub name: Option<String>,
    pub value: Expr,
    /// The name included.
    pub span: Span,
}

/// An error by name.
#[derive(Clone, Debug)]
pub struct ErrorRef {
    pub name: String,
    /// The record type of that name, whose fields are the error's data. `None`: the name declares itself, and its data
    /// is what is written.
    pub ty: Option<TypeId>,
    pub span: Span,
}

/// `fail Taken` or `fail Taken(n, until: t)`. With a type, its fields are the parameters. What a step or a row expects by
/// the name alone has no arguments, whatever the type.
#[derive(Clone, Debug)]
pub struct Failure {
    pub error: ErrorRef,
    pub args: Args,
}

#[derive(Clone, Debug)]
pub struct Block {
    pub stmts: Vec<Stmt>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum StmtKind {
    Let {
        name: Name,
        mutable: bool,
        ty: Option<Ty>,
        value: Expr,
    },
    /// `place = value`.
    Assign {
        place: Place,
        value: Expr,
    },
    /// `place.push(x)`, `place.insert(...)`, `place.remove(k)`: a statement
    /// that changes a place and returns nothing.
    Mutate {
        place: Place,
        op: MutOp,
        args: Vec<Expr>,
    },
    /// `b.clear(i);` where the member's first parameter is `mut`, and `xs.push(x);` where a declared type has a `push`:
    /// until the types say which. Behind them it is there only where a mistake hides that.
    MemberCall {
        place: Place,
        name: String,
        args: Vec<Arg>,
    },
    Expr(Expr),
    Return(Option<Expr>),
    Assert(Expr),
    For {
        var: Name,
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
    /// A `match` that stands as a statement: a `return` in an arm leaves the declaration.
    Match {
        scrutinee: Expr,
        arms: Vec<StmtArm>,
    },
    /// In a test: `subject -> value;` or `subject -> fail E;`.
    Expect {
        subject: Expr,
        expect: Expect,
    },
}

#[derive(Clone, Debug)]
pub struct StmtArm {
    pub pattern: Pattern,
    pub body: Block,
    /// Which arm of the source it is: each side of `0 | 1 => ..` is one here.
    pub of: usize,
    pub span: Span,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MutOp {
    Push,
    Insert,
    Remove,
}

/// What a test step or a case expects.
#[derive(Clone, Debug)]
pub enum Expect {
    Value(Expr),
    Fail(Failure),
}

/// A place a statement writes: a state or a `var`, then fields and indexes.
#[derive(Clone, Debug)]
pub struct Place {
    pub root: PlaceRoot,
    pub path: Vec<PlaceStep>,
    pub span: Span,
}

impl Place {
    /// The state it is, or is in.
    pub fn state(&self) -> Option<StateId> {
        if let PlaceRoot::State(s) = self.root { Some(s) } else { None }
    }
}

#[derive(Clone, Debug)]
pub enum PlaceRoot {
    State(StateId),
    /// A `var`, and the type written on it: every write keeps it.
    Local {
        name: Name,
        ty: Option<Ty>,
    },
    /// `Uart.data = 65;` in a test: a register, set from the device's side.
    Device(DeviceId),
}

#[derive(Clone, Debug)]
pub enum PlaceStep {
    Field(Name),
    Index(Expr),
}

/// `x => body`, `(a, b) => body`, or an argument that mentions `it`.
#[derive(Clone, Debug)]
pub struct Lambda {
    pub params: Vec<Name>,
    pub body: LambdaBody,
    pub module: ModuleId,
    /// What stands before the `=>`; of an argument that mentions `it`, all of it.
    pub head: Span,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum LambdaBody {
    Expr(Expr),
    Block(Block),
}

#[derive(Clone, Debug)]
pub struct Arm {
    pub pattern: Pattern,
    pub value: Expr,
    /// Which arm of the source it is: each side of `0 | 1 => ..` is one here.
    pub of: usize,
    pub span: Span,
}

/// Patterns of `match` and `.is(...)`.
#[derive(Clone, Debug)]
pub enum Pattern {
    /// `_`.
    Wild,
    /// A name not in scope: binds it.
    Bind(Name, Span),
    /// A literal, or a name in scope: compares equal.
    Value(Expr),
    /// `Held(by, _)`, `Some(x)`, `Open`, and a trace reply's `Ok(v)`, `Err(_)`.
    Variant {
        ty: TypeId,
        tag: u32,
        args: Vec<PatArg>,
        span: Span,
    },
    /// `Point(x: 0)`: of a record type.
    Record {
        ty: TypeId,
        args: Vec<PatArg>,
        span: Span,
    },
    Tuple(Vec<Pattern>, Span),
    /// `1..=5`.
    Range {
        lo: Num,
        hi: Num,
        inclusive: bool,
        span: Span,
    },
    /// `NotHeld` or `Taken(by)` in `Err(..)`: the error of that name, whatever its data where none is written.
    Failure {
        error: ErrorRef,
        args: Vec<PatArg>,
        span: Span,
    },
    /// An event in a trace: `board.clear()`. Arguments not written match anything.
    Call {
        rule: RuleId,
        args: Vec<PatArg>,
        span: Span,
    },
}

#[derive(Clone, Debug)]
pub struct PatArg {
    pub name: Option<String>,
    pub pattern: Pattern,
}
