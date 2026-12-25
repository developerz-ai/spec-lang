//! The part of TypeScript this printer writes, as a tree. Parentheses are not in it: the layout puts back those
//! the tree needs.

/// An item of a list written one per line, with what stands before it.
#[derive(Debug)]
pub struct Item<'t, T> {
    /// An empty line stands before it (before its comments, when it has any).
    pub blank: bool,
    /// Each comment, and whether an empty line follows it.
    pub comments: Vec<(&'t str, bool)>,
    pub node: T,
}

#[derive(Debug)]
pub struct Module<'t> {
    pub items: Vec<Item<'t, Stmt<'t>>>,
    /// Comments after the last statement.
    pub trailing: Vec<(&'t str, bool)>,
}

#[derive(Debug)]
pub enum Stmt<'t> {
    /// `import [type] <what> from "...";`
    Import {
        types: bool,
        what: Import<'t>,
        from: &'t str,
    },
    /// `const` or `let`; `name` may be a pattern: `{ a, b }`. Only a `let` may go without a value.
    Let {
        export: bool,
        keyword: &'t str,
        name: Expr<'t>,
        ty: Option<Type<'t>>,
        value: Option<Expr<'t>>,
    },
    Return(Option<Expr<'t>>),
    Expr(Expr<'t>),
    If {
        test: Expr<'t>,
        then: Body<'t>,
        /// Another `If`, or a block.
        els: Option<Box<Else<'t>>>,
    },
    For {
        name: &'t str,
        of: Expr<'t>,
        body: Block<'t>,
    },
    While {
        test: Expr<'t>,
        body: Block<'t>,
    },
    Switch {
        of: Expr<'t>,
        cases: Vec<Case<'t>>,
    },
    Function {
        export: bool,
        name: &'t str,
        sig: Signature<'t>,
        body: Block<'t>,
    },
    Alias {
        export: bool,
        name: &'t str,
        ty: Type<'t>,
    },
    Interface {
        export: bool,
        name: &'t str,
        extends: Option<Type<'t>>,
        members: Vec<Item<'t, Member<'t>>>,
    },
    Class {
        export: bool,
        name: &'t str,
        implements: Option<Type<'t>>,
        members: Vec<Item<'t, ClassMember<'t>>>,
    },
}

#[derive(Debug)]
pub enum Import<'t> {
    /// `* as name`
    All(&'t str),
    /// `{ a, type b }`: whether each is only a type.
    Names(Vec<(bool, &'t str)>),
}

pub type Block<'t> = Vec<Item<'t, Stmt<'t>>>;

#[derive(Debug)]
pub enum Body<'t> {
    Block(Block<'t>),
    One(Box<Stmt<'t>>),
}

#[derive(Debug)]
pub enum Else<'t> {
    If(Stmt<'t>),
    Block(Block<'t>),
}

/// `case "Red":`, or `default:` without a value, and what stands behind it: nothing where it shares the next one's.
#[derive(Debug)]
pub struct Case<'t> {
    pub value: Option<Expr<'t>>,
    /// Between braces.
    pub braced: bool,
    pub body: Block<'t>,
}

#[derive(Debug)]
pub struct Signature<'t> {
    pub params: Vec<Param<'t>>,
    pub result: Option<Type<'t>>,
}

#[derive(Debug)]
pub struct Param<'t> {
    pub readonly: bool,
    pub name: &'t str,
    pub ty: Option<Type<'t>>,
    pub default: Option<Expr<'t>>,
}

/// A member of an interface or of an object type.
#[derive(Debug)]
pub enum Member<'t> {
    Field {
        readonly: bool,
        name: &'t str,
        ty: Type<'t>,
    },
    Method {
        name: &'t str,
        sig: Signature<'t>,
    },
    /// `readonly [name: string]: T`
    Index {
        readonly: bool,
        name: &'t str,
        key: Type<'t>,
        ty: Type<'t>,
    },
}

#[derive(Debug)]
pub enum ClassMember<'t> {
    /// `later`: `name!: T;`, which somebody else gives a value.
    Field {
        name: &'t str,
        later: bool,
        ty: Type<'t>,
        value: Option<Expr<'t>>,
    },
    Method {
        name: &'t str,
        sig: Signature<'t>,
        body: Block<'t>,
    },
}

#[derive(Debug)]
pub enum Type<'t> {
    /// A name, a keyword or a literal.
    Word(Atom, &'t str),
    /// `rt.Option<T>`
    Generic {
        name: &'t str,
        args: Vec<Type<'t>>,
    },
    /// `readonly T`, `typeof x`
    Prefixed(&'t str, Box<Type<'t>>),
    Array(Box<Type<'t>>),
    Tuple(Vec<Type<'t>>),
    Function(Box<Signature<'t>>),
    /// `open` as for an object value.
    Object {
        open: bool,
        members: Vec<Item<'t, Member<'t>>>,
    },
    Union(Vec<Type<'t>>),
    Indexed(Box<Type<'t>>, Box<Type<'t>>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Atom {
    Name,
    This,
    Null,
    Bool,
    Number,
    BigInt,
    Text,
}

#[derive(Debug)]
pub enum Expr<'t> {
    Atom(Atom, &'t str),
    Template(Vec<Piece<'t>>),
    Unary {
        op: &'t str,
        arg: Box<Expr<'t>>,
    },
    Binary {
        op: &'t str,
        left: Box<Expr<'t>>,
        right: Box<Expr<'t>>,
    },
    Cond {
        test: Box<Expr<'t>>,
        then: Box<Expr<'t>>,
        els: Box<Expr<'t>>,
    },
    Assign {
        left: Box<Expr<'t>>,
        right: Box<Expr<'t>>,
    },
    As {
        value: Box<Expr<'t>>,
        ty: Box<Type<'t>>,
    },
    Call {
        callee: Box<Expr<'t>>,
        types: Vec<Type<'t>>,
        args: Vec<Expr<'t>>,
    },
    New {
        callee: Box<Expr<'t>>,
        types: Vec<Type<'t>>,
        args: Vec<Expr<'t>>,
    },
    Field {
        object: Box<Expr<'t>>,
        name: &'t str,
    },
    Index {
        object: Box<Expr<'t>>,
        index: Box<Expr<'t>>,
    },
    Array(Vec<Expr<'t>>),
    /// `open`: its first property stands on a line of its own, which keeps every one on its own line.
    Object {
        open: bool,
        props: Vec<Prop<'t>>,
    },
    /// `shown`: see [`Expr::mark_shown`].
    Arrow {
        sig: Box<Signature<'t>>,
        body: Box<ArrowBody<'t>>,
        shown: bool,
    },
    Spread(Box<Expr<'t>>),
}

#[derive(Debug)]
pub enum Piece<'t> {
    Raw(&'t str),
    Show(Expr<'t>),
}

impl Expr<'_> {
    /// A template shows this. A function that an operand of it calls where it is written, `a === (() => { ... })()`, gets
    /// lines of its own between its parentheses there, and nowhere else.
    pub fn mark_shown(&mut self) {
        let operands = match self {
            Expr::Unary { arg: e, .. }
            | Expr::As { value: e, .. }
            | Expr::Call { callee: e, .. }
            | Expr::Field { object: e, .. }
            | Expr::Index { object: e, .. } => vec![e],
            Expr::Binary { left, right, .. } => vec![left, right],
            Expr::Cond { test, then, els } => vec![test, then, els],
            _ => Vec::new(),
        };
        for operand in operands {
            if let Expr::Call { callee, .. } = &mut **operand
                && let Expr::Arrow { shown, .. } = &mut **callee
            {
                *shown = true;
            }
        }
    }
}

#[derive(Debug)]
pub enum Prop<'t> {
    Short(&'t str),
    Pair { name: &'t str, value: Expr<'t> },
    Spread(Expr<'t>),
}

#[derive(Debug)]
pub enum ArrowBody<'t> {
    Expr(Expr<'t>),
    Block(Block<'t>),
}
