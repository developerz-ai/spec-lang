//! Expressions and types of the printed TypeScript.

use super::parse::{Parsed, Parser};
use super::token::Kind;
use super::tree::*;

/// How tightly an operator binds, looser first; the order of the JavaScript grammar. Looser than all are `? :`,
/// arrows and assignments; tighter are calls and fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Prec {
    Or,
    And,
    Equality,
    /// `<` and its like, and `as`.
    Relation,
    Shift,
    Sum,
    Product,
    Unary,
}

/// How tightly a binary operator binds.
pub fn binding(op: &str) -> Option<Prec> {
    Some(match op {
        "||" => Prec::Or,
        "&&" => Prec::And,
        "===" | "!==" => Prec::Equality,
        "<" | "<=" | ">" | ">=" => Prec::Relation,
        "<<" | ">>" => Prec::Shift,
        "+" | "-" => Prec::Sum,
        "*" | "/" => Prec::Product,
        _ => return None,
    })
}

fn atom(kind: Kind, text: &str) -> Option<Atom> {
    Some(match (kind, text) {
        (Kind::Name, "this") => Atom::This,
        (Kind::Name, "null") => Atom::Null,
        (Kind::Name, "true" | "false") => Atom::Bool,
        (Kind::Name, _) => Atom::Name,
        (Kind::Number, _) => Atom::Number,
        (Kind::BigInt, _) => Atom::BigInt,
        (Kind::Text, _) => Atom::Text,
        _ => return None,
    })
}

/// `left op right`; `a && (b && c)` is the row `a && b && c`, as it is for `||`.
fn joined<'t>(op: &'t str, left: Expr<'t>, right: Expr<'t>) -> Expr<'t> {
    match right {
        Expr::Binary { op: inner, left: a, right: b } if inner == op && matches!(op, "&&" | "||") => {
            joined(op, joined(op, left, *a), *b)
        }
        right => Expr::Binary { op, left: Box::new(left), right: Box::new(right) },
    }
}

impl<'t> Parser<'t> {
    pub fn expr(&mut self) -> Parsed<Expr<'t>> {
        if self.is_arrow() {
            return self.arrow();
        }
        let left = self.binary(Prec::Or)?;
        if self.eat("?") {
            let then = Box::new(self.expr()?);
            self.expect(":")?;
            return Ok(Expr::Cond { test: Box::new(left), then, els: Box::new(self.expr()?) });
        }
        if self.eat("=") {
            return Ok(Expr::Assign { left: Box::new(left), right: Box::new(self.expr()?) });
        }
        Ok(left)
    }

    /// Whether a `(` here opens the parameters of an arrow: its `)` is followed by `=>`, or by a result type,
    /// which only a list that is no expression can have before it.
    fn is_arrow(&self) -> bool {
        if !self.is("(") {
            return false;
        }
        match self.tokens.get(self.token().close + 1).map(|t| t.text) {
            Some("=>") => true,
            Some(":") => self.is_params(),
            _ => false,
        }
    }

    /// Whether a `(` here is followed by nothing or by a parameter and its type.
    fn is_params(&self) -> bool {
        self.peek(1).text == ")" || (self.peek(1).kind == Kind::Name && self.peek(2).text == ":")
    }

    fn arrow(&mut self) -> Parsed<Expr<'t>> {
        let sig = Box::new(self.signature()?);
        self.expect("=>")?;
        let body = if self.is("{") { ArrowBody::Block(self.block()?) } else { ArrowBody::Expr(self.expr()?) };
        Ok(Expr::Arrow { sig, body: Box::new(body), shown: false })
    }

    /// Operators that bind at least as tightly as `min`, left to right.
    fn binary(&mut self, min: Prec) -> Parsed<Expr<'t>> {
        let mut left = self.unary()?;
        loop {
            if min <= Prec::Relation && self.is("as") {
                self.next();
                left = Expr::As { value: Box::new(left), ty: Box::new(self.ty()?) };
                continue;
            }
            let op = self.operator();
            let Some(prec) = binding(op).filter(|p| *p >= min) else { return Ok(left) };
            self.next();
            if prec == Prec::Shift {
                self.next();
            }
            let tighter = match prec {
                Prec::Or => Prec::And,
                Prec::And => Prec::Equality,
                Prec::Equality => Prec::Relation,
                Prec::Relation => Prec::Shift,
                Prec::Shift => Prec::Sum,
                Prec::Sum => Prec::Product,
                _ => Prec::Unary,
            };
            let right = self.binary(tighter)?;
            left = joined(op, left, right);
        }
    }

    /// The operator here. The two signs of a shift are two tokens, for `>>` also closes two lists of types.
    fn operator(&self) -> &'t str {
        let (token, next) = (self.token(), self.peek(1));
        match (token.text, next.text) {
            ("<", "<") if token.end() == next.at => "<<",
            (">", ">") if token.end() == next.at => ">>",
            (text, _) if token.kind == Kind::Punct => text,
            _ => "",
        }
    }

    fn unary(&mut self) -> Parsed<Expr<'t>> {
        if self.is("!") || self.is("-") {
            let op = self.next().text;
            return Ok(Expr::Unary { op, arg: Box::new(self.unary()?) });
        }
        if self.is("new") {
            self.next();
            let mut callee = Expr::Atom(Atom::Name, self.name()?);
            while self.eat(".") {
                callee = Expr::Field { object: Box::new(callee), name: self.name()? };
            }
            let types = self.type_args()?;
            self.expect("(")?;
            let args = self.list(")", Self::argument)?;
            return self.postfix(Expr::New { callee: Box::new(callee), types, args });
        }
        let e = self.primary()?;
        self.postfix(e)
    }

    /// The fields, indices and calls after `e`.
    fn postfix(&mut self, mut e: Expr<'t>) -> Parsed<Expr<'t>> {
        loop {
            let object = Box::new(e);
            // `f<T>(x)` is written without a space before its `<`, a comparison with one.
            let generic = self.is("<") && self.at > 0 && self.token().at == self.tokens[self.at - 1].end();
            e = if generic || self.is("(") {
                let types = self.type_args()?;
                self.expect("(")?;
                Expr::Call { callee: object, types, args: self.list(")", Self::argument)? }
            } else if self.eat(".") {
                Expr::Field { object, name: self.name()? }
            } else if self.eat("[") {
                let index = Box::new(self.expr()?);
                self.expect("]")?;
                Expr::Index { object, index }
            } else {
                return Ok(*object);
            };
        }
    }

    fn argument(&mut self) -> Parsed<Expr<'t>> {
        if self.eat("...") { Ok(Expr::Spread(Box::new(self.expr()?))) } else { self.expr() }
    }

    pub fn primary(&mut self) -> Parsed<Expr<'t>> {
        let token = self.token();
        if let Some(a) = atom(token.kind, token.text) {
            self.next();
            return Ok(Expr::Atom(a, token.text));
        }
        match token.text {
            "(" => {
                self.next();
                let e = self.expr()?;
                self.expect(")")?;
                Ok(e)
            }
            "[" => {
                self.next();
                Ok(Expr::Array(self.list("]", Self::argument)?))
            }
            "{" => {
                self.next();
                let open = self.token().breaks > 0;
                Ok(Expr::Object { open, props: self.list("}", Self::prop)? })
            }
            "`" => self.template(),
            _ => Err(self.unexpected("an expression")),
        }
    }

    fn template(&mut self) -> Parsed<Expr<'t>> {
        self.expect("`")?;
        let mut pieces = Vec::new();
        loop {
            pieces.push(Piece::Raw(self.next().text));
            if self.eat("`") {
                return Ok(Expr::Template(pieces));
            }
            self.expect("${")?;
            let mut shown = self.expr()?;
            shown.mark_shown();
            pieces.push(Piece::Show(shown));
            self.expect("}")?;
        }
    }

    fn prop(&mut self) -> Parsed<Prop<'t>> {
        if self.eat("...") {
            return Ok(Prop::Spread(self.expr()?));
        }
        let name = self.next().text;
        if self.eat(":") { Ok(Prop::Pair { name, value: self.expr()? }) } else { Ok(Prop::Short(name)) }
    }

    // ---- types -------------------------------------------------------------------------------------

    fn type_args(&mut self) -> Parsed<Vec<Type<'t>>> {
        if self.eat("<") { self.list(">", Self::ty) } else { Ok(Vec::new()) }
    }

    pub fn ty(&mut self) -> Parsed<Type<'t>> {
        self.eat("|");
        let first = self.operand_type()?;
        if !self.is("|") {
            return Ok(first);
        }
        let mut of = vec![first];
        while self.eat("|") {
            of.push(self.operand_type()?);
        }
        // `(A | B) | C` is one union.
        let of = of.into_iter().flat_map(|t| if let Type::Union(inner) = t { inner } else { vec![t] });
        Ok(Type::Union(of.collect()))
    }

    fn operand_type(&mut self) -> Parsed<Type<'t>> {
        if self.is("readonly") {
            let op = self.next().text;
            return Ok(Type::Prefixed(op, Box::new(self.operand_type()?)));
        }
        let mut ty = self.primary_type()?;
        while self.eat("[") {
            ty = if self.eat("]") {
                Type::Array(Box::new(ty))
            } else {
                let index = Box::new(self.ty()?);
                self.expect("]")?;
                Type::Indexed(Box::new(ty), index)
            };
        }
        Ok(ty)
    }

    fn primary_type(&mut self) -> Parsed<Type<'t>> {
        let token = self.token();
        match (token.kind, token.text) {
            (Kind::Name, "typeof") => {
                self.next();
                Ok(Type::Prefixed(token.text, Box::new(Type::Word(Atom::Name, self.path()?))))
            }
            (Kind::Name, _) if atom(token.kind, token.text) == Some(Atom::Name) => {
                let name = self.path()?;
                let args = self.type_args()?;
                Ok(if args.is_empty() { Type::Word(Atom::Name, name) } else { Type::Generic { name, args } })
            }
            (Kind::Punct, "(") if self.is_params() => {
                let params = self.params()?;
                self.expect("=>")?;
                Ok(Type::Function(Box::new(Signature { params, result: Some(self.ty()?) })))
            }
            (Kind::Punct, "(") => {
                self.next();
                let ty = self.ty()?;
                self.expect(")")?;
                Ok(ty)
            }
            (Kind::Punct, "[") => {
                self.next();
                Ok(Type::Tuple(self.list("]", Self::ty)?))
            }
            (Kind::Punct, "{") => {
                self.next();
                let open = self.token().breaks > 0;
                Ok(Type::Object { open, members: self.items(Self::member)? })
            }
            _ => {
                let a = atom(token.kind, token.text).ok_or_else(|| self.unexpected("a type"))?;
                self.next();
                Ok(Type::Word(a, token.text))
            }
        }
    }
}
