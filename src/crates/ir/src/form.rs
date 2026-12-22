//! What messages call a form of a body, so that every stage that does not take one refuses it by the same name.

use crate::expr::{Callee, ExprKind, Pattern, PlaceRoot, StmtKind};

impl ExprKind {
    pub fn form(&self) -> &'static str {
        match self {
            ExprKind::Num(_) => "a number that is not whole or has a suffix",
            ExprKind::Quant(..) => "a unit on a number",
            ExprKind::Lit(_) => "a literal with a prefix",
            ExprKind::Generic(_) => "a value parameter of a type",
            ExprKind::TryCall(_) => "`try_call`",
            ExprKind::Around { .. } => "`±`",
            ExprKind::ArrayFill(_) => "`Array(fill: ..)`",
            ExprKind::Old(_) => "`old`",
            ExprKind::Emit { .. } => "`emit`",
            ExprKind::Start { .. } => "`start`",
            ExprKind::All { .. } => "`all`",
            ExprKind::Race { .. } => "`race`",
            ExprKind::Liveness { .. } => "`eventually` and `within`",
            ExprKind::Borrow { .. } => "`ref` and `mut`",
            ExprKind::Take { .. } => "a use of an owned value",
            ExprKind::Mint { .. } => "a value that becomes owned",
            ExprKind::Atomic { .. } => "an atomic operation",
            ExprKind::Device { .. } => "a register of a device",
            ExprKind::DeviceWrites(_) => "the writes of a device",
            ExprKind::LiveValues { .. } => "`live`",
            ExprKind::Call { callee, .. } => callee.form(),
            ExprKind::Unit
            | ExprKind::Bool(_)
            | ExprKind::Int(_)
            | ExprKind::Text(_)
            | ExprKind::Interp(_)
            | ExprKind::Local(_)
            | ExprKind::Const(_)
            | ExprKind::State(_)
            | ExprKind::Variant { .. }
            | ExprKind::Hole { .. }
            | ExprKind::CallValue { .. }
            | ExprKind::Method { .. }
            | ExprKind::Prop { .. }
            | ExprKind::Index { .. }
            | ExprKind::With { .. }
            | ExprKind::EffectRead(_)
            | ExprKind::Lambda(_)
            | ExprKind::Unary(..)
            | ExprKind::Binary(..)
            | ExprKind::Compare(..)
            | ExprKind::Is { .. }
            | ExprKind::Range { .. }
            | ExprKind::Tuple(_)
            | ExprKind::List(_)
            | ExprKind::SetOf(_)
            | ExprKind::MapOf(_)
            | ExprKind::If { .. }
            | ExprKind::Else { .. }
            | ExprKind::Fail(_)
            | ExprKind::Match { .. }
            | ExprKind::Block(_) => "an expression",
        }
    }
}

impl Callee {
    pub fn form(self) -> &'static str {
        match self {
            Callee::Id => "`Id(..)`",
            Callee::Token => "`Token(..)`",
            Callee::Word(_) => "a conversion to a machine word",
            Callee::OnType(..) => "a member called on a type",
            Callee::Fn(_) | Callee::Rule(_) | Callee::Record(_) | Callee::Variant(..) | Callee::Effect(_) => "a call",
        }
    }
}

impl StmtKind {
    pub fn form(&self) -> &'static str {
        match self {
            StmtKind::MemberCall { .. } => "a member that changes a place",
            StmtKind::Match { .. } => "a `match` that is a statement",
            StmtKind::Let { .. }
            | StmtKind::Assign { .. }
            | StmtKind::Mutate { .. }
            | StmtKind::Expr(_)
            | StmtKind::Return(_)
            | StmtKind::Assert(_)
            | StmtKind::For { .. }
            | StmtKind::While { .. }
            | StmtKind::If { .. }
            | StmtKind::Expect { .. } => "a statement",
        }
    }
}

impl Pattern {
    pub fn form(&self) -> &'static str {
        match self {
            Pattern::Record { .. } => "a pattern of a record",
            Pattern::Range { .. } => "a pattern that is a range",
            Pattern::Wild
            | Pattern::Bind(_)
            | Pattern::Value(_)
            | Pattern::Variant { .. }
            | Pattern::Tuple(..)
            | Pattern::Failure { .. }
            | Pattern::Call { .. } => "a pattern",
        }
    }
}

impl PlaceRoot {
    pub fn form(&self) -> &'static str {
        match self {
            PlaceRoot::Device(_) => "a register of a device",
            PlaceRoot::State(_) | PlaceRoot::Local { .. } => "a place",
        }
    }
}
