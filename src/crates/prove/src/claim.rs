//! What a declaration claims at one place of it, and what is found out about it.

use spec_lang_proof::TermId;
use spec_lang_syntax::Span;

/// What has to hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// A value is of the type its place declares: ranges, lengths and `where` claims.
    Type,
    /// An operation is given what it needs: `lo <= hi` of `clamp`, an exponent from 0 up.
    Need,
    /// `@pre` of what is called.
    Pre,
    /// `@post` of the declaration.
    Post,
    /// Some arm of a `match` takes the value, or the value has the part that is read.
    Arm,
    /// `m[k]`, `xs[i]`, `xs.first`: it is there.
    Key,
    /// A divisor is not 0.
    Divisor,
    /// A number stays far inside 128 bits.
    Fits,
    /// A range that is made a list has no more numbers than one may have.
    Room,
}

impl Kind {
    pub const ALL: [Kind; 9] =
        [Kind::Type, Kind::Need, Kind::Pre, Kind::Post, Kind::Arm, Kind::Key, Kind::Divisor, Kind::Fits, Kind::Room];

    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Type => "type",
            Kind::Need => "need",
            Kind::Pre => "pre",
            Kind::Post => "post",
            Kind::Arm => "arm",
            Kind::Key => "key",
            Kind::Divisor => "divisor",
            Kind::Fits => "fits",
            Kind::Room => "room",
        }
    }

    /// What it asks for, for a person.
    pub fn asks(self) -> &'static str {
        match self {
            Kind::Type => "that a value is one of its type",
            Kind::Need => "that an operation is given what it needs",
            Kind::Pre => "that the `@pre` of what it calls holds",
            Kind::Post => "that its `@post` holds",
            Kind::Arm => "that a `match` has an arm for the value",
            Kind::Key => "that what is read is there",
            Kind::Divisor => "that a divisor is not 0",
            Kind::Fits => "that a number fits 128 bits",
            Kind::Room => "that a range which is made a list is not too long",
        }
    }

    /// Whether the program breaks a promise when it does not hold. The others say what may happen: an index that is
    /// not there and a divisor of 0 are failures a caller can handle, and an `Int` has no bound but the machine's.
    pub fn promised(self) -> bool {
        match self {
            Kind::Type | Kind::Need | Kind::Pre | Kind::Post | Kind::Arm => true,
            Kind::Key | Kind::Divisor | Kind::Fits | Kind::Room => false,
        }
    }

    /// Whether a call that breaks it is stopped, for something that a program meets with values of its own types. A number
    /// beyond 128 bits stops one too, and is no such thing.
    pub fn stops_a_call(self) -> bool {
        self.promised() || self == Kind::Room
    }
}

impl Kind {
    /// The code of a run that breaks it.
    pub fn code(self) -> &'static str {
        match self {
            Kind::Pre => "E-CLAIM-PRE",
            Kind::Post => "E-CLAIM-POST",
            Kind::Type | Kind::Need | Kind::Arm | Kind::Key | Kind::Divisor | Kind::Fits | Kind::Room => "E-CLAIM",
        }
    }
}

/// How the evaluator ends a run that breaks the claim.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum End {
    /// It stops with this code at this place, with a message that begins so.
    Stop { code: &'static str, span: Span, says: String },
    /// The operation fails with this error, which a caller may handle.
    Fail(&'static str),
    /// Of a whole declaration that is not followed where it is called: something in it stops the run, or each place that it
    /// writes has a value of its type when it is done.
    Body,
}

/// A claim that somebody else answers for: which one, by where it is owed and how a run that breaks it ends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Owed {
    /// `None`: whoever calls the declaration that is looked at.
    pub at: Option<Span>,
    pub end: End,
}

impl End {
    /// Of a result that is not of its type; `span` is of the declaration that gave it.
    pub fn of_result(span: Span) -> End {
        End::Stop { code: "E-CLAIM", span, says: "the result: ".into() }
    }

    /// Whether it stops a run with this code at this place.
    pub fn is_at(&self, with: &str, at: Span) -> bool {
        matches!(self, End::Stop { code, span, .. } if *code == with && *span == at)
    }

    /// Whether the operation fails with this error.
    pub fn is_failure(&self, error: &str) -> bool {
        matches!(self, End::Fail(name) if *name == error)
    }

    /// Whether what it says of a run that it stops begins so.
    pub fn says(&self, message: &str) -> bool {
        matches!(self, End::Stop { says, .. } if message.starts_with(says.as_str()))
    }
}

/// One claim, as the encoder found it.
#[derive(Clone, Debug)]
pub struct Claim {
    /// `f03.claims.width#Ends.lo`, `~2` behind the second of a name. No line numbers: an edit elsewhere keeps it.
    pub key: String,
    pub kind: Kind,
    /// Where it is owed.
    pub span: Span,
    pub end: End,
    /// When a run comes here.
    pub path: TermId,
    /// What holds then.
    pub goal: TermId,
    /// The members a lambda or a loop is looked at with, from the outside in: the claim is of every one.
    pub each: Vec<TermId>,
}
