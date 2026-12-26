//! Meanings the toolchain knows by symbol: `foreign <stage> "<symbol>"`, in library files only. A library gives one its
//! name and its types; Rust knows the symbol and never the name.

/// The stage that performs it, and what it does there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Native {
    Expand(ExpandOp),
    Check(CheckOp),
    Engine(EngineOp),
}

macro_rules! ops {
    ($(#[$doc:meta])* $name:ident { $($op:ident = $symbol:literal,)* }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum $name { $($op,)* }

        impl $name {
            pub const ALL: &[$name] = &[$($name::$op,)*];

            pub fn symbol(self) -> &'static str {
                match self { $($name::$op => $symbol,)* }
            }

            fn find(symbol: &str) -> Option<$name> {
                Self::ALL.iter().copied().find(|op| op.symbol() == symbol)
            }
        }
    };
}

ops! {
    /// `foreign expand`: read while a template expands (`docs/idea/09-extending.md`).
    ExpandOp {
        When = "when",
        Each = "each",
        Requires = "requires",
        Repeats = "repeats",
        Explain = "explain",
        Writes = "writes",
        Reads = "reads",
        Bridges = "bridges",
        Given = "given",
        Path = "path",
        Layout = "layout",
        Encode = "layout.encode",
        Decode = "layout.decode",
    }
}

ops! {
    /// `foreign check`: read by a check.
    CheckOp {
        Exposed = "exposed",
        Raised = "raised",
        CallKey = "call.key",
        CallAsks = "call.asks",
        LabelReveals = "label.reveals",
    }
}

ops! {
    /// `foreign engine`: performed by the interpreter, the LIR's kernel and every runtime.
    EngineOp {
        ClockNow = "clock.now",
        ClockAt = "clock.at",
        ClockAdvance = "clock.advance",
        IdFresh = "id.fresh",
        RandomInt = "random.int",
        RandomToken = "random.token",
        RandomSeed = "random.seed",
        NetDrop = "net.drop",
        NetDuplicate = "net.duplicate",
        StoreConflict = "store.conflict",
        Crash = "crash",
        TasksDrain = "tasks.drain",
        TasksDead = "tasks.dead",
        RunAttempt = "run.attempt",
        RunDue = "run.due",
        RunKey = "run.key",
        RunConcurrency = "run.concurrency",
        RunRate = "run.rate",
        HandlerCalls = "handler.calls",
        RowsIdentity = "rows.identity",
        RowsRemoved = "rows.removed",
    }
}

impl EngineOp {
    /// Whether the interpreter performs it. A program that names another is refused where it does.
    pub fn is_performed(self) -> bool {
        use EngineOp::*;
        if self.is_of_a_run() {
            return true;
        }
        let clock = matches!(self, ClockNow | ClockAt | ClockAdvance);
        let faults = matches!(self, StoreConflict | NetDrop | NetDuplicate | Crash);
        clock || faults || matches!(self, IdFresh | RandomInt | RandomToken | RandomSeed | TasksDrain | TasksDead)
    }

    /// A fact of the run whose body asks: it is the same for as long as an attempt lasts, so reading it is no step.
    pub fn is_of_a_run(self) -> bool {
        matches!(self, EngineOp::RunAttempt | EngineOp::RunDue | EngineOp::RunKey)
    }
}

impl Native {
    /// Whether `foreign <lang>` names a stage of the toolchain.
    pub fn is_stage(lang: &str) -> bool {
        matches!(lang, "expand" | "check" | "engine")
    }

    pub fn find(stage: &str, symbol: &str) -> Option<Native> {
        match stage {
            "expand" => ExpandOp::find(symbol).map(Native::Expand),
            "check" => CheckOp::find(symbol).map(Native::Check),
            "engine" => EngineOp::find(symbol).map(Native::Engine),
            _ => None,
        }
    }

    pub fn stage(self) -> &'static str {
        match self {
            Native::Expand(_) => "expand",
            Native::Check(_) => "check",
            Native::Engine(_) => "engine",
        }
    }

    pub fn symbol(self) -> &'static str {
        match self {
            Native::Expand(op) => op.symbol(),
            Native::Check(op) => op.symbol(),
            Native::Engine(op) => op.symbol(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_symbol_finds_its_meaning_in_its_stage_only() {
        let ops = ExpandOp::ALL.iter().copied().map(Native::Expand);
        let ops = ops.chain(CheckOp::ALL.iter().copied().map(Native::Check));
        for op in ops.chain(EngineOp::ALL.iter().copied().map(Native::Engine)) {
            assert_eq!(Native::find(op.stage(), op.symbol()), Some(op));
        }
        assert_eq!(Native::find("check", "clock.now"), None);
        assert_eq!(Native::find("c", "crash"), None);
    }
}
