//! The tree of a text as one kind of node, for what asks where something stands and not what it means.

use spec_lang_syntax::Span;
use spec_lang_syntax::ast::*;

#[derive(Clone, Copy)]
pub(crate) enum Node<'a> {
    Use(&'a Use),
    Decl(&'a Decl),
    Note(&'a Note),
    Param(&'a Param),
    Arg(&'a Arg),
    Expr(&'a Expr),
    Block(&'a Block),
    Stmt(&'a Stmt),
    If(&'a IfStmt),
    Match(&'a Match),
    Arm(&'a Arm),
    /// A name, or what stands between the quotes of a text.
    Word(Span),
}

use Node as N;

impl<'a> Node<'a> {
    pub(crate) fn span(self) -> Span {
        match self {
            N::Use(x) => x.span,
            N::Decl(x) => x.span,
            N::Note(x) => x.span,
            N::Param(x) => x.span,
            N::Arg(x) => x.span,
            N::Expr(x) => x.span,
            N::Block(x) => x.span,
            N::Stmt(x) => x.span,
            N::If(x) => x.span,
            N::Match(x) => x.span,
            N::Arm(x) => x.span,
            N::Word(span) => span,
        }
    }

    /// What it is made of, in the order it is written.
    pub(crate) fn children(self) -> Vec<Node<'a>> {
        match self {
            N::Use(x) => words(&x.path),
            N::Decl(x) => decl(x),
            N::Note(x) => words(&x.path).into_iter().chain(x.args.iter().flatten().map(N::Arg)).collect(),
            N::Param(x) => {
                let notes = x.notes.iter().map(N::Note).chain([N::Word(x.name.span)]);
                notes.chain(x.ty.iter().chain(&x.default).map(N::Expr)).collect()
            }
            N::Arg(x) => x.name.iter().map(|n| N::Word(n.span)).chain([N::Expr(&x.value)]).collect(),
            N::Expr(x) => expr(x),
            N::Block(x) => x.stmts.iter().map(N::Stmt).collect(),
            N::Stmt(x) => stmt(x),
            N::If(x) => {
                let rest = x.els.iter().map(|e| match e {
                    Else::If(x) => N::If(x),
                    Else::Block(b) => N::Block(b),
                });
                [N::Expr(&x.cond), N::Block(&x.then)].into_iter().chain(rest).collect()
            }
            N::Match(x) => [N::Expr(&x.scrutinee)].into_iter().chain(x.arms.iter().map(N::Arm)).collect(),
            N::Arm(x) => vec![N::Expr(&x.pattern), value(&x.value)],
            N::Word(_) => Vec::new(),
        }
    }
}

/// What a text is made of.
pub(crate) fn of(file: &File) -> impl Iterator<Item = Node<'_>> {
    file.uses.iter().map(N::Use).chain(file.decls.iter().map(N::Decl))
}

/// Every node of a text, each before what is inside it.
pub(crate) fn walk<'a>(file: &'a File, seen: &mut dyn FnMut(Node<'a>)) {
    let mut open: Vec<Node<'a>> = of(file).collect();
    open.reverse();
    while let Some(node) = open.pop() {
        seen(node);
        open.extend(node.children().into_iter().rev());
    }
}

/// The nodes that hold byte `offset`, each inside the one before. Between two of them it is in the first.
pub(crate) fn around(file: &File, offset: u32) -> Vec<Node<'_>> {
    let holds = |node: &Node<'_>| node.span().lo <= offset && offset <= node.span().hi;
    let mut next = of(file).find(holds);
    let mut out = Vec::new();
    while let Some(node) = next {
        out.push(node);
        next = node.children().into_iter().find(holds);
    }
    out
}

fn words(path: &Path) -> Vec<Node<'_>> {
    path.segments.iter().map(|s| N::Word(s.span)).collect()
}

fn decl(x: &Decl) -> Vec<Node<'_>> {
    let mut out: Vec<Node<'_>> = x.notes.iter().map(N::Note).collect();
    out.extend(words(&x.kind));
    out.push(N::Word(x.name.span));
    out.extend(x.generics.iter().chain(&x.params).flatten().map(N::Param));
    out.extend(x.result.iter().map(|r| N::Expr(&r.ty)));
    match &x.tail {
        Tail::Semi => {}
        Tail::Children(all) => out.extend(all.iter().map(N::Decl)),
        Tail::Body(Body::Value(v)) => out.push(value(v)),
        Tail::Body(Body::Machine(b)) => out.push(N::Block(b)),
        Tail::Body(Body::Foreign { lang, symbol }) => out.extend([N::Word(lang.span), N::Word(symbol.span)]),
    }
    out
}

fn value(v: &Value) -> Node<'_> {
    match v {
        Value::Expr(e) => N::Expr(e),
        Value::Block(b) => N::Block(b),
        Value::Match(m) => N::Match(m),
    }
}

fn stmt(x: &Stmt) -> Vec<Node<'_>> {
    match &x.kind {
        StmtKind::Let { name, ty, value: v, .. } => {
            [N::Word(name.span)].into_iter().chain(ty.iter().map(N::Expr)).chain([value(v)]).collect()
        }
        StmtKind::Return(v) => v.iter().map(value).collect(),
        StmtKind::Assert(e) | StmtKind::Expr(e) => vec![N::Expr(e)],
        StmtKind::Assign { place, value: v } => vec![N::Expr(place), value(v)],
        StmtKind::For { var, iter, body } => vec![N::Word(var.span), N::Expr(iter), N::Block(body)],
        StmtKind::While { cond, body } => vec![N::Expr(cond), N::Block(body)],
        StmtKind::If(x) => vec![N::If(x)],
        StmtKind::Match(x) => vec![N::Match(x)],
    }
}

fn expr(x: &Expr) -> Vec<Node<'_>> {
    match &x.kind {
        ExprKind::Name(_) | ExprKind::Num(_) | ExprKind::Bool(_) => Vec::new(),
        ExprKind::Text(t) => {
            let end = t.raw_offset + u32::try_from(t.raw.len()).unwrap_or(0);
            vec![N::Word(Span::new(t.span.file, t.raw_offset, end))]
        }
        ExprKind::Hole(name) => vec![N::Word(name.span)],
        ExprKind::Group { args, .. } | ExprKind::List(args) => args.iter().map(N::Arg).collect(),
        ExprKind::Field(of, name) => vec![N::Expr(of), N::Word(name.span)],
        ExprKind::Call(of, args) | ExprKind::Index(of, args) => {
            [N::Expr(of)].into_iter().chain(args.iter().map(N::Arg)).collect()
        }
        ExprKind::Unary(_, a) | ExprKind::Sup(a, _) | ExprKind::Fail(a) => vec![N::Expr(a)],
        ExprKind::Binary(_, a, b) | ExprKind::Arrow(a, b) | ExprKind::Else(a, b) => vec![N::Expr(a), N::Expr(b)],
        ExprKind::Compare(a, rest) => [N::Expr(a)].into_iter().chain(rest.iter().map(|(_, b)| N::Expr(b))).collect(),
        ExprKind::Lambda(a, LambdaBody::Expr(b)) => vec![N::Expr(a), N::Expr(b)],
        ExprKind::Lambda(a, LambdaBody::Block(b)) => vec![N::Expr(a), N::Block(b)],
        ExprKind::Cond(a, b, c) => vec![N::Expr(a), N::Expr(b), N::Expr(c)],
    }
}
