//! Typed indexes into the tables of a [`crate::Program`].

macro_rules! id {
    ($($(#[$doc:meta])* $name:ident),* $(,)?) => {$(
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(pub u32);

        impl $name {
            pub fn index(self) -> usize {
                self.0 as usize
            }
        }
    )*};
}

id! {
    /// A module: one `.slg` file, or the built-in core module.
    ModuleId,
    /// A `type` declaration, or a built-in type such as `Option`.
    TypeId,
    /// A `const`.
    ConstId,
    /// A `state`: one place of the world.
    StateId,
    /// A `fn`.
    FnId,
    /// A `rule` or a `task`: [`crate::RuleDecl::kind`] says which.
    RuleId,
    /// A `test`.
    TestId,
    /// A `law`.
    LawId,
    /// An `app`.
    AppId,
    /// A lambda expression; the table lets values refer to code by id.
    LambdaId,
    /// A `handler h { operations }`: a library's, the core's or a program's own.
    HandlerId,
    /// An `event`.
    EventId,
    /// A `flow`.
    FlowId,
    /// A `handler H(state) = { arms }`: what a test runs for a handler.
    PretendId,
    /// A `note`: a library's, the core's or a program's own.
    NoteId,
    /// A `kind`.
    KindId,
    /// An `@mmio` layout: one device of the world.
    DeviceId,
    /// One use of a kind, or of a note with a template ([`crate::Expansion`]).
    ExpansionId,
    /// A `where` claim, an index into [`crate::Program::claims`].
    ClaimId,
    /// An expression, an index into what is learned about each one.
    ExprId,
}

impl ExprId {
    /// Before numbering. Never in a finished program.
    pub const NONE: ExprId = ExprId(u32::MAX);
}

/// Any declaration. A task is a `Rule`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum DeclRef {
    Type(TypeId),
    Const(ConstId),
    State(StateId),
    Fn(FnId),
    Rule(RuleId),
    Test(TestId),
    Law(LawId),
    App(AppId),
    Event(EventId),
    Flow(FlowId),
    Handler(HandlerId),
    Pretend(PretendId),
    Note(NoteId),
    Kind(KindId),
    Device(DeviceId),
}

impl DeclRef {
    /// The kind a source declares it with, but for a task, which only its declaration tells from a rule
    /// ([`crate::Program::kind_of`]).
    pub(crate) fn kind(self) -> &'static str {
        match self {
            DeclRef::Type(_) => "type",
            DeclRef::Const(_) => "const",
            DeclRef::State(_) => "state",
            DeclRef::Fn(_) => "fn",
            DeclRef::Rule(_) => "rule",
            DeclRef::Test(_) => "test",
            DeclRef::Law(_) => "law",
            DeclRef::App(_) => "app",
            DeclRef::Event(_) => "event",
            DeclRef::Flow(_) => "flow",
            DeclRef::Handler(_) | DeclRef::Pretend(_) => "handler",
            DeclRef::Note(_) => "note",
            DeclRef::Kind(_) => "kind",
            DeclRef::Device(_) => "layout",
        }
    }
}

/// Convert a table length to an id index.
pub(crate) fn next_id(len: usize) -> u32 {
    u32::try_from(len).unwrap_or(u32::MAX)
}
