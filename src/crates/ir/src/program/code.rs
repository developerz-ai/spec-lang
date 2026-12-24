//! Functions and rules: what a declaration that runs is made of.

use super::{Case, DeclInfo, EntryMove, NoteUse, Param};
use crate::entries::{Ask, Named};
use crate::expr::{ErrorRef, Expr, Failure};
use crate::ids::{EventId, FnId, RuleId};
use crate::native::Native;
use crate::ty::{Generic, Ty};
use spec_lang_syntax::Span;

/// The form of a body is its altitude (card, Altitude is the form of the body).
#[derive(Debug)]
pub enum Body {
    /// An expression, a block, or a hole.
    Define(Expr),
    /// `;`: derived, or it runs as a hole with the declaration's name.
    Declared,
    /// `machine { }`: the block, as an expression.
    Machine(Expr),
    Foreign(Foreign),
    /// `foreign engine "crash"`, in library files only: the toolchain performs it.
    Native(Native),
}

impl Body {
    /// What runs when it is called: nothing for a body that is not here.
    pub fn expr(&self) -> Option<&Expr> {
        match self {
            Body::Define(e) | Body::Machine(e) => Some(e),
            Body::Declared | Body::Foreign(_) | Body::Native(_) => None,
        }
    }

    pub fn foreign(&self) -> Option<&Foreign> {
        match self {
            Body::Foreign(f) => Some(f),
            Body::Define(_) | Body::Declared | Body::Machine(_) | Body::Native(_) => None,
        }
    }
}

/// `foreign <lang> "<symbol>"`: a body only a backend can run (card,
/// Functions: evidence starts at `assumed`). The interpreter blocks a check
/// that reaches one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Foreign {
    /// `c`, `rust`, `ts`, as written.
    pub lang: String,
    /// The text, as written: `raylib#IsKeyDown`.
    pub symbol: String,
    /// `foreign c "raylib#IsKeyDown"`.
    pub span: Span,
}

impl std::fmt::Display for Foreign {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "foreign {} \"{}\"", self.lang, self.symbol)
    }
}

/// One condition of a `@pre` or `@post`. In a `@post`, `result` is a local, and `old(e)` is what `e` was before the
/// body.
#[derive(Debug)]
pub struct Contract {
    pub cond: Expr,
    pub span: Span,
}

/// `cond else Error(data)`: one clause of a `@guard` or an `@access`. The data is evaluated only when the condition
/// does not hold.
#[derive(Debug)]
pub struct Guard {
    pub cond: Expr,
    pub error: Failure,
    pub span: Span,
}

#[derive(Debug)]
pub struct FnDecl {
    pub info: DeclInfo,
    pub generics: Vec<Generic>,
    pub params: Vec<Param>,
    pub result: Option<Ty>,
    /// `-> own T`: the caller owns what it gets.
    pub result_own: bool,
    /// Checked before `pre` when a call comes from outside: a `query`.
    pub access: Vec<Guard>,
    pub pre: Vec<Contract>,
    pub body: Body,
    pub post: Vec<Contract>,
    pub cases: Vec<Case>,
    /// `@uses(...)` as written (`keys.read`).
    pub uses: Vec<String>,
    /// `@fails(...)` as written.
    pub fails: Vec<ErrorRef>,
    /// `@on(...)`, in written order: words of a library, by which somebody outside asks it.
    pub triggers: Vec<Trigger>,
    pub budget: Budget,
    pub memo: Option<Memo>,
}

impl FnDecl {
    /// One without parameters or notes: what is declared before its signature is read.
    pub(crate) fn new(info: DeclInfo) -> Self {
        FnDecl {
            info,
            generics: Vec::new(),
            params: Vec::new(),
            result: None,
            result_own: false,
            access: Vec::new(),
            pre: Vec::new(),
            body: Body::Declared,
            post: Vec::new(),
            cases: Vec::new(),
            uses: Vec::new(),
            fails: Vec::new(),
            triggers: Vec::new(),
            budget: Budget::default(),
            memo: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleKind {
    /// One commit: all of its writes or none.
    Rule,
    /// Steps, each done once: what a stop interrupts goes on from there (card, Rules and effects).
    Task,
}

impl RuleKind {
    pub fn as_str(self) -> &'static str {
        match self {
            RuleKind::Rule => "rule",
            RuleKind::Task => "task",
        }
    }
}

/// A rule or a task. A call goes through its fields in this order: `params`, `access`, `idempotent`, the subjects of
/// `entry_moves`, `pre`, `guards`, `body`, `post`. The first that does not hold ends it, and nothing after it runs.
#[derive(Debug)]
pub struct RuleDecl {
    pub info: DeclInfo,
    pub kind: RuleKind,
    pub generics: Vec<Generic>,
    pub params: Vec<Param>,
    pub result: Option<Ty>,
    /// `-> own T`: the caller owns what it gets.
    pub result_own: bool,
    /// Every `@access` clause, in written order. One without an `else` fails `NotFound`.
    pub access: Vec<Guard>,
    /// `@idempotent(key)`: a second call with this key gets the first one's reply.
    pub idempotent: Option<Expr>,
    pub pre: Vec<Contract>,
    /// Every `@guard` clause, in written order.
    pub guards: Vec<Guard>,
    pub body: Body,
    pub post: Vec<Contract>,
    /// `@uses(...)` as written (`tasks.write`, `tasks[no].write`).
    pub uses: Vec<String>,
    /// Those of `uses` that name an entry.
    pub entries: Vec<Named>,
    /// The writes whose entry the text does not tell: a run asks whether `entries` names it.
    pub asks: Vec<Ask>,
    /// `@fails(...)` as written.
    pub fails: Vec<ErrorRef>,
    /// `@on(...)`, in written order.
    pub triggers: Vec<Trigger>,
    /// Of a task, in written order: the first that names the error applies.
    pub retry: Vec<Retry>,
    pub budget: Budget,
    pub entry_moves: Vec<EntryMove>,
}

impl RuleDecl {
    /// `uses` without the keys: `tasks.write`.
    pub fn labels(&self) -> Vec<String> {
        let label = |u: &String| self.entries.iter().find(|n| n.text == *u).map_or(u, |n| &n.label).clone();
        self.uses.iter().map(label).collect()
    }

    /// One without parameters or notes: what is declared before its signature is read.
    pub(crate) fn new(info: DeclInfo, kind: RuleKind) -> Self {
        RuleDecl {
            info,
            kind,
            generics: Vec::new(),
            params: Vec::new(),
            result: None,
            result_own: false,
            access: Vec::new(),
            idempotent: None,
            pre: Vec::new(),
            guards: Vec::new(),
            body: Body::Declared,
            post: Vec::new(),
            uses: Vec::new(),
            entries: Vec::new(),
            asks: Vec::new(),
            fails: Vec::new(),
            triggers: Vec::new(),
            retry: Vec::new(),
            budget: Budget::default(),
            entry_moves: Vec::new(),
        }
    }

    /// Whether it promises something of its runs, a key, tries or a budget that ends one: then a task that calls it waits
    /// for a run of it. The steps of any other are steps of who calls it.
    pub fn has_own_run(&self) -> bool {
        let ends = self.budget.within.as_ref().is_some_and(|w| w.over != Over::Report);
        self.kind == RuleKind::Task && (self.idempotent.is_some() || !self.retry.is_empty() || ends)
    }

    /// Every clause of `@access` and of `@guard` with the name of its note, in the order they are asked.
    pub fn clauses(&self) -> impl Iterator<Item = (&'static str, &Guard)> {
        let named = |note, of: &'static str| std::iter::repeat(of).zip(note);
        named(&self.access, "access").chain(named(&self.guards, "guard"))
    }
}

/// What calls a rule or a task, or asks a `fn`, from outside: `@on(...)`.
#[derive(Clone, Debug)]
pub enum Trigger {
    Event {
        event: EventId,
        span: Span,
    },
    /// A trigger of a library or of the core: `cli("add")`, `every(6h)`. With `timer`, it falls due by itself.
    Word {
        word: NoteUse,
        timer: Option<Timer>,
    },
}

/// `next(after, args..)` is the first due time later than `after`.
#[derive(Clone, Debug)]
pub struct Timer {
    pub next: FnId,
    pub args: Vec<Expr>,
}

impl Trigger {
    /// The expressions it holds.
    pub fn exprs(&self) -> impl Iterator<Item = &Expr> {
        let (word, timer) = match self {
            Trigger::Event { .. } => (None, None),
            Trigger::Word { word, timer } => (Some(word), timer.as_ref()),
        };
        word.into_iter().flat_map(NoteUse::exprs).chain(timer.into_iter().flat_map(|t| &t.args))
    }

    /// When it falls due by itself.
    pub fn timer(&self) -> Option<&Timer> {
        match self {
            Trigger::Word { timer, .. } => timer.as_ref(),
            Trigger::Event { .. } => None,
        }
    }

    /// The word of a library, unless it is an event.
    pub fn word(&self) -> Option<&NoteUse> {
        match self {
            Trigger::Word { word, .. } => Some(word),
            Trigger::Event { .. } => None,
        }
    }
}

/// What a call may cost.
#[derive(Clone, Debug, Default)]
pub struct Budget {
    pub within: Option<Within>,
    /// `@alloc(none)`, where it is written.
    pub no_alloc: Option<Span>,
}

/// `@within(20us)` `@within(0.5ms, per: 10_000)` `@within(30s, over: stop)`, in nanoseconds.
#[derive(Clone, Debug)]
pub struct Within {
    pub limit: i128,
    /// So many calls take no longer than that together; without it each one.
    pub per: Option<i128>,
    pub over: Over,
    pub span: Span,
}

/// What happens to a call that takes longer than its `@within`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Over {
    #[default]
    Report,
    Stop,
    Refuse,
}

/// `@memo(size: 1000)`: the last results are kept, the oldest leaves first.
#[derive(Clone, Copy, Debug)]
pub struct Memo {
    pub size: u64,
    pub span: Span,
}

/// `@retry(5, on: Unreachable, backoff: exponential, exhausted: give_up)`.
#[derive(Clone, Debug)]
pub struct Retry {
    /// All attempts, the first included.
    pub tries: u32,
    pub on: Option<ErrorRef>,
    pub backoff: Backoff,
    pub exhausted: Option<Exhausted>,
    pub span: Span,
}

/// How long a task waits before it runs again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backoff {
    None,
    /// Nanoseconds.
    Fixed(i128),
    Exponential,
}

/// The rule that runs as its own commit after the last try. `args[i]`: the task's parameter given to its parameter `i`,
/// `None` where that takes its default.
#[derive(Clone, Debug)]
pub struct Exhausted {
    pub rule: RuleId,
    pub args: Vec<Option<u32>>,
    pub span: Span,
}
