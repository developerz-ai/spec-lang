//! `handler`, both forms: `handler out { rule line(text: Text); }` declares operations, and
//! `handler Kept(sent: mut List[Text] = []) = { out.line(text) -> sent.push(text); }`, a pretend, says what each does
//! in a test.

use crate::error::IrError;
use crate::expr::{Block, Callee, Effect, Expr, ExprKind};
use crate::ids::*;
use crate::lower::Lowerer;
use crate::lower::core::CORE;
use crate::lower::cx::{BodyKind, Cx, R};
use crate::lower::library::form;
use crate::lower::note::clauses;
use crate::name::Name;
use crate::names::NameTarget;
use crate::native::Native;
use crate::program::*;
use crate::records::records;
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{self, ExprKind as AK, Tail, UnOp as AU};

impl Lowerer {
    /// Its name, and those of its operations with what a call of each looks like: a body may name them before their
    /// types are read.
    pub(super) fn declare_handler(&mut self, info: DeclInfo, decl: &ast::Decl) -> R<HandlerId> {
        let children: &[ast::Decl] = if let Tail::Children(c) = &decl.tail { c } else { &[] };
        if let Some(p) = decl.params.iter().flatten().next() {
            return Err(form(p.span, "a handler with operations has no parameters: its pretend has"));
        }
        let id = HandlerId(next_id(self.prog.handlers.len()));
        let mut handler = Handler { info, labels: Vec::new(), ops: Vec::new(), triggers: Vec::new(), pretend: None };
        for c in children {
            let kind = match c.kind.dotted().as_str() {
                "rule" => OpKind::Rule,
                "fn" => OpKind::Fn,
                "task" => OpKind::Task,
                "test" => OpKind::Test,
                "note" => {
                    let name = format!("{}.{}", decl.name.name, c.name.name);
                    let info = DeclInfo::new(handler.info.module, name, c.span, c.name.span);
                    let note = self.declare_note(info);
                    self.record(c.name.span, NameTarget::Decl(DeclRef::Note(note)));
                    handler.triggers.push(note);
                    continue;
                }
                other => {
                    let what =
                        format!("an operation is a rule, fn, task or test, and a trigger a note, not a `{other}`");
                    return Err(form(c.kind.span, what));
                }
            };
            if handler.ops.iter().any(|o| o.name == c.name.name) {
                return Err(form(c.name.span, format!("`{}` is declared twice", c.name.name)));
            }
            let op = Effect { handler: id, op: next_id(handler.ops.len()) };
            self.record(c.name.span, NameTarget::Op(op));
            let names = c.params.iter().flatten().map(|p| (p.name.name.clone(), p.default.is_some())).collect();
            self.sigs.insert(Callee::Effect(op), names);
            self.written.insert(Callee::Effect(op), c.params.iter().flatten().map(|p| p.span).collect());
            handler.ops.push(HandlerOp {
                name: c.name.name.clone(),
                kind,
                generics: Vec::new(),
                params: c.params.as_ref().map(|_| Vec::new()),
                result: None,
                uses: Vec::new(),
                fails: None,
                open: false,
                native: None,
                span: c.name.span,
            });
        }
        self.prog.handlers.push(handler);
        Ok(id)
    }

    /// The types of its operations, and what each may do.
    pub(super) fn handler_signature(&mut self, h: HandlerId, m: ModuleId, decl: &ast::Decl) -> R<()> {
        let children: &[ast::Decl] = if let Tail::Children(c) = &decl.tail { c } else { &[] };
        let labels = self.labels_of(&decl.notes);
        // `bell` of its own `@uses(bell.write)` is this handler, as in the `@uses` of a rule.
        for e in std::iter::once(decl).chain(children).flat_map(|d| clauses(&d.notes, "uses")) {
            if let AK::Field(of, _) = &e.kind
                && of.as_name() == Some(decl.name.name.as_str())
            {
                self.record(of.span, NameTarget::Decl(DeclRef::Handler(h)));
            }
        }
        for (i, c) in children.iter().filter(|c| c.kind.dotted() != "note").enumerate() {
            let generics = self.generics_of(c)?;
            if let Some(g) = generics.first().filter(|_| !self.core) {
                let what = "an operation has no type parameters: whoever implements it is told the types";
                return Err(IrError::error("E-KIND-FORM", g.span, what));
            }
            self.generics.clone_from(&generics);
            let op = self.operation_signature(m, c, &labels, &decl.name.name);
            self.generics.clear();
            let op = HandlerOp { generics, ..op? };
            self.prog.handlers[h.index()].ops[i] = op;
        }
        self.prog.handlers[h.index()].labels = labels;
        for (note, c) in self.triggers_in(h, decl) {
            self.note_signature(note, m, c)?;
            if !self.prog.note(note).is_trigger() {
                return Err(form(c.name.span, "a note inside a handler is a trigger: `@allows(on)`"));
            }
        }
        Ok(())
    }

    /// The triggers it declares, with their trees.
    fn triggers_in<'t>(&self, h: HandlerId, decl: &'t ast::Decl) -> Vec<(NoteId, &'t ast::Decl)> {
        let children: &[ast::Decl] = if let Tail::Children(c) = &decl.tail { c } else { &[] };
        let notes = children.iter().filter(|c| c.kind.dotted() == "note");
        self.prog.handler(h).triggers.iter().copied().zip(notes).collect()
    }

    pub(super) fn trigger_meanings(&mut self, h: HandlerId, m: ModuleId, decl: &ast::Decl) -> R<()> {
        self.triggers_in(h, decl).into_iter().try_for_each(|(note, c)| self.note_meaning(note, m, c))
    }

    /// The notes of its triggers. Those of its operations are read with their types.
    pub(super) fn handler_body(&mut self, h: HandlerId, decl: &ast::Decl) -> R<()> {
        self.triggers_in(h, decl).into_iter().try_for_each(|(note, c)| self.read_notes(DeclRef::Note(note), "note", c))
    }

    fn operation_signature(&mut self, m: ModuleId, c: &ast::Decl, labels: &[String], of: &str) -> R<HandlerOp> {
        self.check_notes(m, "operation", &c.notes)?;
        let kind = match c.kind.dotted().as_str() {
            "rule" => OpKind::Rule,
            "fn" => OpKind::Fn,
            "task" => OpKind::Task,
            _ => OpKind::Test,
        };
        let native = match &c.tail {
            Tail::Semi => None,
            Tail::Body(ast::Body::Foreign { lang, symbol }) => match self.foreign_body(m, lang, symbol)? {
                Body::Native(Native::Engine(op)) => Some(op),
                _ => return Err(form(c.span, "an operation without a pretend is performed by the engine")),
            },
            Tail::Children(_) | Tail::Body(_) => {
                return Err(form(c.span, "an operation has no body here: the pretend and the runtime give one"));
            }
        };
        let uses = self.labels_of(&c.notes);
        if let Some(u) = uses.iter().find(|u| !labels.contains(u)) {
            return Err(form(c.name.span, format!("`{u}` is not an effect of handler `{of}`")));
        }
        let errors: Vec<&ast::Expr> = clauses(&c.notes, "fails").collect();
        let fails = match errors.as_slice() {
            [] => None,
            [one] if kind == OpKind::Task => match one.as_name() {
                Some(name) => Some(name.to_string()),
                None => return Err(form(one.span, "the error of a call that is lost is a name")),
            },
            [one, ..] => return Err(form(one.span, "only the call of a `task` can be lost, with one error")),
        };
        let params = if c.params.is_some() { Some(self.lower_params(m, c)?) } else { None };
        if let Some(p) = params.iter().flatten().find(|p| p.mode != Mode::Val) {
            return Err(form(p.span, "an operation takes values: what is outside the program is lent no place of it"));
        }
        let result = self.lower_result(m, c)?;
        if let (OpKind::Rule, Some(r)) = (kind, &c.result) {
            return Err(form(r.ty.span, "a `rule` operation is sent, not answered: one with a reply is a `task`"));
        }
        let (name, span) = (c.name.name.clone(), c.name.span);
        Ok(HandlerOp { name, kind, generics: Vec::new(), params, result, uses, fails, open: false, native, span })
    }

    /// `@uses(out.write)` on a handler or an operation, as written.
    fn labels_of(&self, notes: &[ast::Note]) -> Vec<String> {
        clauses(notes, "uses").map(|e| self.prog.snippet(e.span).to_string()).collect()
    }

    pub(super) fn declare_pretend(&mut self, info: DeclInfo) -> PretendId {
        let (config, state, records, arms) = Default::default();
        let pretend = Pretend { info, handler: HandlerId(0), config, state, records, arms };
        self.prog.pretends.push(pretend);
        PretendId(next_id(self.prog.pretends.len() - 1))
    }

    /// Which handler it stands for, and its parameters.
    pub(super) fn pretend_signature(&mut self, id: PretendId, m: ModuleId, decl: &ast::Decl) -> R<()> {
        let arms = arms_of(decl)?;
        let Some(first) = arms.first() else {
            return Err(form(decl.span, "a pretend without an arm stands for nothing"));
        };
        let handler = self.pretended(m, first.handler)?;
        let (mut config, mut state) = (Vec::new(), Vec::new());
        let mut cx = Cx::new(m, BodyKind::Value);
        for p in decl.params.iter().flatten() {
            let labels = self.labels_on(m, "parameter", p)?;
            let (ty, of) = match p.ty.as_ref().map(|t| (&t.kind, t)) {
                Some((AK::Unary(AU::Mut, inner), _)) => (self.lower_ty(m, inner)?, &mut state),
                Some((_, ty)) => (self.lower_ty(m, ty)?, &mut config),
                None => {
                    let what = "a pretend's parameter is what it is told, `name: Type`, or its state, `name: mut Type = start`";
                    return Err(form(p.span, what));
                }
            };
            let default = match &p.default {
                Some(d) => Some(self.lower_default(&mut cx, d)?),
                None => None,
            };
            self.bind_local(&mut cx, &p.name.name, false, p.name.span)?;
            let (name, by_default) = (Name::new(&p.name.name), LabelSet::NONE);
            of.push(Param { name, mode: Mode::Val, ty, default, labels, by_default, twice: None, span: p.span });
        }
        if let Some(p) = state.iter().find(|p| p.default.is_none()) {
            return Err(form(p.span, "a pretend's state needs a start value"));
        }
        let pretend = &mut self.prog.pretends[id.index()];
        (pretend.handler, pretend.config, pretend.state) = (handler, config, state);
        Ok(())
    }

    /// Which pretend answers where no test names one: the one that could, whatever the order they are declared in. Of
    /// two none does.
    pub(crate) fn own_pretends(&mut self) {
        for i in 0..self.prog.handlers.len() {
            let own = match self.prog.ready_pretends(HandlerId(next_id(i))).as_slice() {
                [one] => Some(*one),
                _ => None,
            };
            self.prog.handlers[i].pretend = own;
        }
    }

    /// The handler that `word`, the `out` of an arm `out.line(text) -> ..`, names.
    fn pretended(&self, m: ModuleId, word: &ast::Expr) -> R<HandlerId> {
        let name = word.as_name().ok_or_else(|| form(word.span, "a pretend arm names `handler.op`"))?;
        if let Some(h) = self.visible_handler(m, name, word.span)? {
            return Ok(h);
        }
        let core = &self.prog.module(CORE).words.handlers;
        if core.iter().any(|h| self.prog.handler(*h).info.name == name) {
            let what = format!("`{name}` is of the language, and no program answers for it");
            return Err(IrError::error("E-NAME-KIND", word.span, what).with_note(
                "a test steers it by what it offers: `clock.advance(1min)`, `random.seed(7)`, `net.drop(1)`",
            ));
        }
        let of = self.open_handlers().map(|h| &self.prog.handler(h).info).find(|i| i.name == name);
        let hint = of.map(|i| format!(": it comes from {}", self.use_of(i))).unwrap_or_default();
        Err(IrError::error("E-NAME-UNKNOWN", word.span, format!("no handler `{name}` here{hint}")))
    }

    /// What it does for each operation it knows.
    pub(super) fn pretend_body(&mut self, id: PretendId, m: ModuleId, decl: &ast::Decl) -> R<()> {
        let hid = self.prog.pretend(id).handler;
        let mut arms: Vec<Option<PretendArm>> = Vec::new();
        arms.resize_with(self.prog.handler(hid).ops.len(), || None);
        let mut cx = Cx::new(m, BodyKind::Fn);
        for p in decl.params.iter().flatten() {
            let state = self.prog.pretend(id).state.iter().find(|s| s.name == p.name.name).map(|s| s.ty.clone());
            self.push_local(&mut cx, &p.name.name, state.is_some(), p.name.span);
            state.iter().for_each(|ty| cx.type_last(ty));
        }
        for Arm { handler, op, params, reply, span } in arms_of(decl)? {
            if self.pretended(m, handler)? != hid {
                return Err(form(handler.span, "one pretend stands for one handler"));
            }
            self.record(handler.span, NameTarget::Decl(DeclRef::Handler(hid)));
            let i = self.operation(hid, op)?;
            let known = &self.prog.handler(hid).ops[i];
            let (acts, arity) = (known.result.is_none(), known.params.as_ref().map(Vec::len));
            if arms[i].is_some() {
                return Err(form(span, format!("`{}` has an arm already", op.name)));
            }
            if known.native.is_some() {
                return Err(form(op.span, format!("the engine performs `{}`: no pretend does", op.name)));
            }
            let names = match params {
                Some(params) => {
                    let one = |a: &ast::Arg| {
                        Some((a.value.as_name().filter(|_| a.name.is_none())?.to_string(), a.value.span))
                    };
                    let names: Option<Vec<(String, Span)>> = params.iter().map(one).collect();
                    names.ok_or_else(|| form(span, "a pretend arm binds names: `out.line(text)`"))?
                }
                None => Vec::new(),
            };
            if arity != params.map(<[_]>::len) {
                let takes =
                    arity.map_or("is read, without parentheses".to_string(), |n| format!("binds {n} parameter(s)"));
                return Err(form(span, format!("`{}` {takes}", op.name)));
            }
            let mark = cx.mark();
            cx.body = if acts { BodyKind::Arm } else { BodyKind::Fn };
            let body = names
                .iter()
                .map(|(n, word)| self.bind_local(&mut cx, n, false, *word))
                .collect::<R<Vec<Name>>>()
                .and_then(|params| Ok((params, self.arm_body(&mut cx, acts, reply)?)));
            cx.pop_to(mark);
            let (params, body) = body?;
            arms[i] = Some(PretendArm { params, body, span });
        }
        self.prog.pretends[id.index()].arms = arms;
        let records = records(&self.prog, self.prog.pretend(id));
        self.prog.pretends[id.index()].records = records;
        Ok(())
    }

    /// What answers an operation is a value. One that gives nothing `acts`: a statement, `sent.push(text)`.
    fn arm_body(&mut self, cx: &mut Cx, acts: bool, reply: &ast::Expr) -> R<Expr> {
        if !acts {
            return self.lower_expr(cx, reply);
        }
        let stmt = ast::Stmt { kind: ast::StmtKind::Expr(reply.clone()), span: reply.span };
        let s = self.lower_stmt(cx, &stmt)?;
        Ok(Expr::new(ExprKind::Block(Block { stmts: vec![s], span: reply.span }), reply.span))
    }
}

/// `out.line(text) -> sent.push(text);`.
struct Arm<'a> {
    handler: &'a ast::Expr,
    op: &'a ast::Ident,
    /// `None`: read as a value.
    params: Option<&'a [ast::Arg]>,
    reply: &'a ast::Expr,
    span: Span,
}

fn arms_of(decl: &ast::Decl) -> R<Vec<Arm<'_>>> {
    match &decl.tail {
        Tail::Body(ast::Body::Value(ast::Value::Block(block))) => block.stmts.iter().map(arm_of).collect(),
        _ => Err(form(decl.span, "a pretend's body is `{ handler.op(params) -> reply; ... }`")),
    }
}

fn arm_of(s: &ast::Stmt) -> R<Arm<'_>> {
    let ast::StmtKind::Expr(ast::Expr { kind: AK::Arrow(asked, reply), .. }) = &s.kind else {
        return Err(form(s.span, "a pretend arm is `handler.op(params) -> reply;`"));
    };
    let (callee, params) = match &asked.kind {
        AK::Call(callee, args) => (&**callee, Some(args.as_slice())),
        _ => (&**asked, None),
    };
    let AK::Field(handler, op) = &callee.kind else {
        return Err(form(asked.span, "a pretend arm names `handler.op`"));
    };
    Ok(Arm { handler, op, params, reply, span: s.span })
}
