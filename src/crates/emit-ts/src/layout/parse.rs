//! Statements and declarations of the printed TypeScript, by recursive descent. Anything this printer does not
//! write is an error: it means the printer wrote something wrong.

use super::token::{Kind, Token, line_of, tokens};
use super::tree::*;

pub type Parsed<T> = Result<T, String>;

pub fn module(text: &str) -> Parsed<Module<'_>> {
    let mut p = Parser { text, tokens: tokens(text)?, at: 0 };
    let mut items = Vec::new();
    loop {
        let (blank, comments) = p.comments();
        if p.token().kind == Kind::End {
            return Ok(Module { items, trailing: comments });
        }
        let node = p.stmt()?;
        items.push(Item { blank, comments, node });
    }
}

pub struct Parser<'t> {
    pub text: &'t str,
    pub tokens: Vec<Token<'t>>,
    pub at: usize,
}

impl<'t> Parser<'t> {
    // ---- tokens ------------------------------------------------------------------------------------

    pub fn token(&self) -> Token<'t> {
        self.peek(0)
    }

    /// The `n`th token from here; the end of the text for ever after it.
    pub fn peek(&self, n: usize) -> Token<'t> {
        self.tokens[(self.at + n).min(self.tokens.len() - 1)]
    }

    pub fn next(&mut self) -> Token<'t> {
        let t = self.token();
        self.at += 1;
        t
    }

    /// Whether the next token is this word or punctuation.
    pub fn is(&self, text: &str) -> bool {
        let t = self.token();
        t.text == text && matches!(t.kind, Kind::Name | Kind::Punct)
    }

    pub fn eat(&mut self, text: &str) -> bool {
        let is = self.is(text);
        self.at += usize::from(is);
        is
    }

    pub fn expect(&mut self, text: &str) -> Parsed<()> {
        if self.eat(text) { Ok(()) } else { Err(self.unexpected(&format!("`{text}`"))) }
    }

    pub fn unexpected(&self, wanted: &str) -> String {
        let t = self.token();
        let line = line_of(self.text, t.at);
        format!("line {line}: {wanted} expected before `{}`", t.text)
    }

    pub fn name(&mut self) -> Parsed<&'t str> {
        if self.token().kind == Kind::Name { Ok(self.next().text) } else { Err(self.unexpected("a name")) }
    }

    /// `a.b.c`
    pub fn path(&mut self) -> Parsed<&'t str> {
        let from = self.token().at;
        self.name()?;
        while self.is(".") {
            self.next();
            self.name()?;
        }
        Ok(&self.text[from..self.tokens[self.at - 1].end()])
    }

    /// Items up to `close`, separated by commas; one after the last is allowed.
    pub fn list<T>(&mut self, close: &str, mut item: impl FnMut(&mut Self) -> Parsed<T>) -> Parsed<Vec<T>> {
        let mut out = Vec::new();
        while !self.eat(close) {
            out.push(item(self)?);
            if !self.eat(",") {
                self.expect(close)?;
                break;
            }
        }
        Ok(out)
    }

    /// The comments here, and whether an empty line stands before them (or before what follows, without any).
    fn comments(&mut self) -> (bool, Vec<(&'t str, bool)>) {
        let blank = self.token().breaks > 1;
        let mut out = Vec::new();
        while self.token().kind == Kind::Comment {
            let text = self.next().text;
            out.push((text, self.token().breaks > 1));
        }
        (blank, out)
    }

    /// Items up to `}`, each with the comments before it.
    pub fn items<T>(&mut self, mut item: impl FnMut(&mut Self) -> Parsed<T>) -> Parsed<Vec<Item<'t, T>>> {
        let mut out = Vec::new();
        while !self.eat("}") {
            let (blank, comments) = self.comments();
            let node = item(self)?;
            out.push(Item { blank, comments, node });
        }
        Ok(out)
    }

    // ---- statements --------------------------------------------------------------------------------

    pub fn block(&mut self) -> Parsed<Block<'t>> {
        self.expect("{")?;
        self.items(Self::stmt)
    }

    fn stmt(&mut self) -> Parsed<Stmt<'t>> {
        let export = self.eat("export");
        match self.token().text {
            "import" => self.import(),
            "const" | "let" => self.variable(export),
            "function" => {
                self.next();
                let name = self.name()?;
                let sig = self.signature()?;
                Ok(Stmt::Function { export, name, sig, body: self.block()? })
            }
            "type" => {
                self.next();
                let name = self.name()?;
                self.expect("=")?;
                let ty = self.ty()?;
                self.expect(";")?;
                Ok(Stmt::Alias { export, name, ty })
            }
            "interface" => {
                self.next();
                let name = self.name()?;
                let extends = if self.eat("extends") { Some(self.ty()?) } else { None };
                self.expect("{")?;
                Ok(Stmt::Interface { export, name, extends, members: self.items(Self::member)? })
            }
            "class" => {
                self.next();
                let name = self.name()?;
                let implements = if self.eat("implements") { Some(self.ty()?) } else { None };
                self.expect("{")?;
                Ok(Stmt::Class { export, name, implements, members: self.items(Self::class_member)? })
            }
            "return" => {
                self.next();
                let value = if self.is(";") { None } else { Some(self.expr()?) };
                self.expect(";")?;
                Ok(Stmt::Return(value))
            }
            "if" => self.if_stmt(),
            "for" => {
                self.next();
                self.expect("(")?;
                self.expect("const")?;
                let name = self.name()?;
                self.expect("of")?;
                let of = self.expr()?;
                self.expect(")")?;
                Ok(Stmt::For { name, of, body: self.block()? })
            }
            "while" => {
                self.next();
                self.expect("(")?;
                let test = self.expr()?;
                self.expect(")")?;
                Ok(Stmt::While { test, body: self.block()? })
            }
            "switch" => {
                self.next();
                self.expect("(")?;
                let of = self.expr()?;
                self.expect(")")?;
                self.expect("{")?;
                let mut cases = Vec::new();
                while !self.eat("}") {
                    cases.push(self.case()?);
                }
                Ok(Stmt::Switch { of, cases })
            }
            _ => {
                let e = self.expr()?;
                self.expect(";")?;
                Ok(Stmt::Expr(e))
            }
        }
    }

    fn case(&mut self) -> Parsed<Case<'t>> {
        let value = if self.eat("default") {
            None
        } else {
            self.expect("case")?;
            Some(self.expr()?)
        };
        self.expect(":")?;
        if self.is("{") {
            return Ok(Case { value, braced: true, body: self.block()? });
        }
        let mut body = Vec::new();
        while !["case", "default", "}"].contains(&self.token().text) {
            let (blank, comments) = self.comments();
            body.push(Item { blank, comments, node: self.stmt()? });
        }
        Ok(Case { value, braced: false, body })
    }

    fn import(&mut self) -> Parsed<Stmt<'t>> {
        self.next();
        let types = self.eat("type");
        let what = if self.eat("*") {
            self.expect("as")?;
            Import::All(self.name()?)
        } else {
            self.expect("{")?;
            Import::Names(self.list("}", |p| {
                let ty = p.is("type") && p.peek(1).kind == Kind::Name;
                p.at += usize::from(ty);
                Ok((ty, p.name()?))
            })?)
        };
        self.expect("from")?;
        let from = self.next().text;
        self.expect(";")?;
        Ok(Stmt::Import { types, what, from })
    }

    fn variable(&mut self, export: bool) -> Parsed<Stmt<'t>> {
        let keyword = self.next().text;
        let name = self.primary()?;
        let ty = self.annotation()?;
        let value = if keyword == "let" && self.is(";") {
            None
        } else {
            self.expect("=")?;
            Some(self.expr()?)
        };
        self.expect(";")?;
        Ok(Stmt::Let { export, keyword, name, ty, value })
    }

    fn if_stmt(&mut self) -> Parsed<Stmt<'t>> {
        self.expect("if")?;
        self.expect("(")?;
        let test = self.expr()?;
        self.expect(")")?;
        let then = if self.is("{") { Body::Block(self.block()?) } else { Body::One(Box::new(self.stmt()?)) };
        let els = match () {
            () if !self.eat("else") => None,
            () if self.is("if") => Some(Box::new(Else::If(self.if_stmt()?))),
            () => Some(Box::new(Else::Block(self.block()?))),
        };
        Ok(Stmt::If { test, then, els })
    }

    // ---- signatures and members --------------------------------------------------------------------

    pub fn signature(&mut self) -> Parsed<Signature<'t>> {
        let params = self.params()?;
        Ok(Signature { params, result: self.annotation()? })
    }

    pub fn params(&mut self) -> Parsed<Vec<Param<'t>>> {
        self.expect("(")?;
        self.list(")", |p| {
            let readonly = p.is("readonly") && p.peek(1).kind == Kind::Name;
            p.at += usize::from(readonly);
            let name = p.name()?;
            let ty = p.annotation()?;
            let default = if p.eat("=") { Some(p.expr()?) } else { None };
            Ok(Param { readonly, name, ty, default })
        })
    }

    /// `: T`, when one is here.
    fn annotation(&mut self) -> Parsed<Option<Type<'t>>> {
        if self.eat(":") { self.ty().map(Some) } else { Ok(None) }
    }

    /// A member of an interface or an object type, and the `;` after it (the last may go without).
    pub fn member(&mut self) -> Parsed<Member<'t>> {
        let readonly = self.is("readonly") && !matches!(self.peek(1).text, ":" | "(");
        self.at += usize::from(readonly);
        let member = if self.eat("[") {
            let name = self.name()?;
            self.expect(":")?;
            let key = self.ty()?;
            self.expect("]")?;
            self.expect(":")?;
            Member::Index { readonly, name, key, ty: self.ty()? }
        } else {
            let name = self.name()?;
            if self.is("(") {
                Member::Method { name, sig: self.signature()? }
            } else {
                self.expect(":")?;
                Member::Field { readonly, name, ty: self.ty()? }
            }
        };
        if !self.eat(";") && !self.is("}") {
            return Err(self.unexpected("`;`"));
        }
        Ok(member)
    }

    fn class_member(&mut self) -> Parsed<ClassMember<'t>> {
        let name = self.name()?;
        if self.is("(") {
            let sig = self.signature()?;
            return Ok(ClassMember::Method { name, sig, body: self.block()? });
        }
        let later = self.eat("!");
        self.expect(":")?;
        let ty = self.ty()?;
        let value = if self.eat("=") { Some(self.expr()?) } else { None };
        self.expect(";")?;
        Ok(ClassMember::Field { name, later, ty, value })
    }
}
