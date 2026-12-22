//! The operations a library's handler declares, and `pretend.slg`: what each does in a test.

use super::words::{form, labels_of, only_notes};
use crate::error::IrError;
use crate::expr::{Block, Expr, ExprKind};
use crate::ids::*;
use crate::lower::Lowerer;
use crate::lower::cx::{BodyKind, Cx, R};
use crate::native::Native;
use crate::program::*;
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{self, ExprKind as AK, Tail, UnOp as AU};
use std::collections::BTreeMap;

impl Lowerer {
    /// `handler out { rule line(text: Text); test text -> Text; }`, or `handler screen;`.
    pub(super) fn handler_decl(&mut self, info: DeclInfo, d: &ast::Decl) -> R<Handler> {
        only_notes(d, &["why", "uses"])?;
        let labels = labels_of(d, &self.prog.sources);
        let children: &[ast::Decl] = match &d.tail {
            Tail::Semi => &[],
            Tail::Children(c) => c,
            Tail::Body(_) => {
                return Err(form(d.span, "a vocabulary's handler declares operations; its pretend is in pretend.slg"));
            }
        };
        let mut ops = Vec::new();
        for c in children {
            only_notes(c, &["why", "uses"])?;
            let kind = match c.kind.dotted().as_str() {
                "rule" => OpKind::Rule,
                "fn" => OpKind::Fn,
                "test" => OpKind::Test,
                other => return Err(form(c.kind.span, format!("an operation is a rule, fn or test, not a `{other}`"))),
            };
            let native = match &c.tail {
                Tail::Semi => None,
                Tail::Body(ast::Body::Foreign { lang, symbol }) if self.core => {
                    match self.foreign_body(lang, symbol)? {
                        Body::Native(Native::Engine(op)) => Some(op),
                        _ => return Err(form(c.span, "an operation of core is performed by the engine")),
                    }
                }
                Tail::Children(_) | Tail::Body(_) => {
                    return Err(form(c.span, "an operation has no body here: the pretend and the runtime give one"));
                }
            };
            let generics = self.generics_of(c)?;
            if let Some(g) = generics.first().filter(|_| !self.core) {
                return Err(IrError::unsupported(g.span, "generic parameters"));
            }
            self.generics.clone_from(&generics);
            let uses = labels_of(c, &self.prog.sources);
            if let Some(u) = uses.iter().find(|u| !labels.contains(u)) {
                return Err(form(c.name.span, format!("`{u}` is not an effect of handler `{}`", d.name.name)));
            }
            let params = match &c.params {
                None => None,
                Some(ps) => {
                    let mut out = Vec::new();
                    for p in ps {
                        let ty = p.ty.as_ref().ok_or_else(|| form(p.span, "an operation's parameter needs a type"))?;
                        let ty = self.lower_ty(ModuleId(0), ty)?;
                        let default = match &p.default {
                            Some(d) if self.core => {
                                Some(self.lower_expr(&mut Cx::new(ModuleId(0), BodyKind::Value), d)?)
                            }
                            _ => None,
                        };
                        out.push(Param {
                            name: p.name.name.clone(),
                            mode: Mode::Val,
                            ty,
                            default,
                            labels: Vec::new(),
                            span: p.span,
                        });
                    }
                    Some(out)
                }
            };
            let result = match &c.result {
                Some(r) => Some(self.lower_ty(ModuleId(0), &r.ty)?),
                None => None,
            };
            ops.push(HandlerOp {
                name: c.name.name.clone(),
                kind,
                generics,
                params,
                result,
                uses,
                fails: None,
                open: false,
                native,
                span: c.name.span,
            });
            self.generics.clear();
        }
        Ok(Handler { info, labels, ops, triggers: Vec::new(), pretend: None })
    }

    /// `handler PretendOut(sent: mut List[Text] = []) = { out.line(text) -> sent.push(text); ... }`.
    pub(super) fn pretends(&mut self, m: ModuleId, file: &ast::File) -> R<()> {
        if let Some(u) = file.uses.first() {
            return Err(form(u.span, "a pretend uses nothing: it implements its own library's handlers"));
        }
        for d in &file.decls {
            if d.kind.dotted() != "handler" {
                return Err(form(d.kind.span, "pretend.slg declares handlers only"));
            }
            only_notes(d, &["why"])?;
            let Tail::Body(ast::Body::Value(ast::Value::Block(block))) = &d.tail else {
                return Err(form(d.span, "a pretend handler's body is `{ op -> reply; ... }`"));
            };
            let mut cx = Cx::new(ModuleId(0), BodyKind::Fn);
            let mut state = Vec::new();
            for p in d.params.iter().flatten() {
                let ty = match p.ty.as_ref().map(|t| &t.kind) {
                    Some(AK::Unary(AU::Mut, inner)) => self.lower_ty(ModuleId(0), inner)?,
                    Some(_) | None => {
                        return Err(form(p.span, "a pretend's state is `name: mut Type = start`"));
                    }
                };
                let start = p.default.as_ref().ok_or_else(|| form(p.span, "a pretend's state needs a start value"))?;
                let default = Some(self.lower_expr(&mut Cx::new(ModuleId(0), BodyKind::Value), start)?);
                self.bind_local(&mut cx, &p.name.name, true, p.name.span)?;
                cx.type_last(&ty);
                state.push(Param {
                    name: p.name.name.clone(),
                    mode: Mode::Val,
                    ty,
                    default,
                    labels: Vec::new(),
                    span: p.span,
                });
            }
            let mut target: Option<HandlerId> = None;
            let mut arms: BTreeMap<usize, PretendArm> = BTreeMap::new();
            for s in &block.stmts {
                let ast::StmtKind::Expr(ast::Expr { kind: AK::Arrow(lhs, rhs), .. }) = &s.kind else {
                    return Err(form(s.span, "a pretend arm is `handler.op(params) -> reply;`"));
                };
                let (callee, params) = match &lhs.kind {
                    AK::Call(c, args) => (&**c, Some(args.as_slice())),
                    _ => (&**lhs, None),
                };
                let AK::Field(h, op) = &callee.kind else {
                    return Err(form(lhs.span, "a pretend arm names `handler.op`"));
                };
                let own = &self.prog.module(m).words.handlers;
                let hid = own.iter().copied().find(|id| h.as_name() == Some(&self.prog.handler(*id).info.name));
                let hid = hid.ok_or_else(|| form(h.span, "a pretend implements a handler of its own library"))?;
                if target.is_some_and(|t| t != hid) {
                    return Err(form(h.span, "one pretend handler implements one handler"));
                }
                target = Some(hid);
                let handler = self.prog.handler(hid);
                let i = handler.ops.iter().position(|o| o.name == op.name).ok_or_else(|| {
                    form(op.span, format!("handler `{}` has no operation `{}`", handler.info.name, op.name))
                })?;
                let (kind, arity) = (handler.ops[i].kind, handler.ops[i].params.as_ref().map(Vec::len));
                let names: Vec<(String, Span)> = match params {
                    Some(ps) => ps
                        .iter()
                        .map(|a| Some((a.value.as_name().filter(|_| a.name.is_none())?.to_string(), a.value.span)))
                        .collect::<Option<_>>()
                        .ok_or_else(|| form(lhs.span, "a pretend arm binds names: `out.line(text)`"))?,
                    None => Vec::new(),
                };
                if arity != params.map(|_| names.len()) {
                    return Err(form(lhs.span, format!("`{}` binds {} parameter(s)", op.name, arity.unwrap_or(0))));
                }
                let mark = cx.mark();
                cx.body = if kind == OpKind::Rule { BodyKind::Rule } else { BodyKind::Fn };
                let body = names
                    .iter()
                    .try_for_each(|(n, word)| self.bind_local(&mut cx, n, false, *word))
                    .and_then(|()| self.arm_body(&mut cx, kind, rhs));
                cx.pop_to(mark);
                let params = names.into_iter().map(|(n, _)| n).collect();
                arms.insert(i, PretendArm { params, body: body?, span: s.span });
            }
            let Some(hid) = target else { return Err(form(d.span, "a pretend handler with no arm")) };
            let n = self.prog.handler(hid).ops.len();
            let arms = (0..n).map(|i| arms.remove(&i)).collect();
            let info = DeclInfo::new(m, &d.name.name, d.span, d.name.span);
            let id = PretendId(next_id(self.prog.pretends.len()));
            self.prog.pretends.push(Pretend { info, handler: hid, config: Vec::new(), state, arms });
            if self.prog.handlers[hid.index()].pretend.replace(id).is_some() {
                return Err(form(d.name.span, "a handler has one pretend"));
            }
        }
        Ok(())
    }

    /// A `rule` operation's reply is a statement (`sent.push(text)`); any other's is a value.
    fn arm_body(&mut self, cx: &mut Cx, kind: OpKind, rhs: &ast::Expr) -> R<Expr> {
        if kind != OpKind::Rule {
            return self.lower_expr(cx, rhs);
        }
        let stmt = ast::Stmt { kind: ast::StmtKind::Expr(rhs.clone()), span: rhs.span };
        let s = self.lower_stmt(cx, &stmt)?;
        Ok(Expr::new(ExprKind::Block(Block { stmts: vec![s], span: rhs.span }), rhs.span))
    }
}
