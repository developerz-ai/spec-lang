//! `test`, its `@given` world and the `@cases` rows of a `test` or a `fn`.

use super::params::prefix_at;
use crate::error::IrError;
use crate::expr::{Callee, ExprKind, Place, PlaceRoot, PlaceStep};
use crate::ids::*;
use crate::lower::Lowerer;
use crate::lower::cx::{BodyKind, Cx, R};
use crate::lower::note::clauses;
use crate::lower::scope::Binding;
use crate::name::Name;
use crate::program::*;
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{self, ExprKind as AK, Tail};

impl Lowerer {
    pub(super) fn declare_test(&mut self, info: DeclInfo) -> DeclRef {
        let body = crate::expr::Block { stmts: Vec::new(), span: info.span };
        self.prog.tests.push(TestDecl {
            info,
            params: Vec::new(),
            result: None,
            given: Vec::new(),
            cases: Vec::new(),
            body,
        });
        DeclRef::Test(TestId(next_id(self.prog.tests.len() - 1)))
    }

    pub(super) fn test_signature(&mut self, t: TestId, m: ModuleId, decl: &ast::Decl) -> R<()> {
        let params = self.lower_params(m, decl)?;
        let result = self.lower_result(m, decl)?;
        let x = &mut self.prog.tests[t.index()];
        x.params = params;
        x.result = result;
        Ok(())
    }

    pub(super) fn test_body(&mut self, t: TestId, m: ModuleId, decl: &ast::Decl) -> R<()> {
        let given = self.lower_givens(m, decl);
        let given = self.or(given, None, Vec::new)?;
        let sig: Vec<(String, bool)> =
            decl.params.iter().flatten().map(|p| (p.name.name.clone(), p.default.is_some())).collect();
        let cases = self.lower_cases(m, &sig, decl);
        let cases = self.or(cases, None, Vec::new)?;
        let mut cx = self.params_cx(m, BodyKind::Test, &decl.params, &self.prog.test(t).params);
        let body = match &decl.tail {
            Tail::Body(ast::Body::Value(ast::Value::Block(b))) => {
                self.placed(|e| prefix_at(e, "body"), |lw| lw.lower_block(&mut cx, b))?
            }
            _ => {
                return Err(IrError::error("E-TYPE-MISMATCH", decl.span, "a test body is a block: `test t = { ... }`"));
            }
        };
        let x = &mut self.prog.tests[t.index()];
        x.given = given;
        x.cases = cases;
        x.body = body;
        Ok(())
    }

    /// The items of the `@given` of a test or a law.
    pub(super) fn lower_givens(&mut self, m: ModuleId, decl: &ast::Decl) -> R<Vec<Given>> {
        let mut given = Vec::new();
        for (i, e) in clauses(&decl.notes, "given").enumerate() {
            let at = |e: IrError| e.with_at(format!("given[{i}]"));
            given.push(self.placed(at, |lw| lw.lower_given(m, e, &given))?);
        }
        Ok(given)
    }

    /// One item of a `@given`, behind those `before` it.
    fn lower_given(&mut self, m: ModuleId, a: &ast::Expr, before: &[Given]) -> R<Given> {
        let cx = Cx::new(m, BodyKind::Value);
        let (named, args) = match &a.kind {
            AK::Call(callee, args) => (&**callee, Some(args.as_slice())),
            _ => (a, None),
        };
        // Before the module `http` is asked, which does not have what its handler does.
        if let (AK::Field(handler, op), Some(_)) = (&named.kind, args)
            && self.effect_of(&Cx::new(m, BodyKind::Test), handler, op, true, a.span)?.is_some()
        {
            return self.given_call(m, a);
        }
        if let Some(pretend) = self.pretend_named(m, named)? {
            return self.lower_install(m, pretend, args, a.span, before);
        }
        match &a.kind {
            AK::Arrow(place, value) => {
                let Some(place) = self.given_place(&mut Cx::new(m, BodyKind::Value), place)? else {
                    let what = "an item of `@given` is a test, a place of a state with its value, or a pretend";
                    return Err(IrError::error("E-NOTE-ARG", a.span, what)
                        .with_expected("`stock -> 3`, `an_earlier_test` or `Late(by: 3)`", self.prog.snippet(a.span)));
                };
                // A part of a state may refine what an item before it gave; the whole of it would undo that.
                let state = place.state();
                let same = |g: &Given| matches!(g, Given::Place { place: p, .. } if p.state() == state);
                if place.path.is_empty() && before.iter().any(same) {
                    let what = format!("`{}` is given twice", self.prog.snippet(place.span));
                    return Err(IrError::error("E-NOTE-ARG", place.span, what));
                }
                let value = self.lower_expr(&mut Cx::new(m, BodyKind::Value), value)?;
                Ok(Given::Place { place, value, span: a.span })
            }
            _ => match self.binding_of(&cx, a) {
                Some(Ok(Binding::Decl(DeclRef::Test(test)))) => Ok(Given::Test { test, span: a.span }),
                Some(Err(d)) => Err(d),
                _ => self.given_call(m, a),
            },
        }
    }

    /// `seats[1]`: a state of this module, and the way into it. `None`: it is no state.
    fn given_place(&mut self, cx: &mut Cx, e: &ast::Expr) -> R<Option<Place>> {
        if let (Some((d, _)), AK::Field(_, name)) = (self.register_named(cx, e), &e.kind) {
            let path = vec![PlaceStep::Field(Name::new(&name.name))];
            return Ok(Some(Place { root: PlaceRoot::Device(d), path, span: e.span }));
        }
        if let Some(found) = self.binding_of(cx, e) {
            let Binding::Decl(DeclRef::State(state)) = self.scopes.as_value(found?) else { return Ok(None) };
            let owner = self.prog.state(state).info.module;
            if owner != cx.module {
                let owner = self.prog.module(owner).name.clone();
                let what = format!("`@given` sets only its own module's state; this one belongs to {owner}");
                let last = owner.rsplit('.').next().unwrap_or("");
                return Err(IrError::error("E-STATE-FOREIGN", e.span, what)
                    .with_note(format!("name a test of {owner} that builds this world: `@given({last}.<test>)`")));
            }
            return Ok(Some(Place { root: PlaceRoot::State(state), path: Vec::new(), span: e.span }));
        }
        let (within, step) = match &e.kind {
            AK::Field(within, name) => (within, PlaceStep::Field((&name.name).into())),
            AK::Index(within, args) => match args.as_slice() {
                [ast::Arg { name: None, value, .. }] => (within, PlaceStep::Index(self.lower_expr(cx, value)?)),
                _ => return Ok(None),
            },
            _ => return Ok(None),
        };
        let Some(mut place) = self.given_place(cx, within)? else { return Ok(None) };
        place.path.push(step);
        Ok(Some(Place { span: e.span, ..place }))
    }

    /// `clock.at(5s)`: a call that only tests make.
    fn given_call(&mut self, m: ModuleId, a: &ast::Expr) -> R<Given> {
        let call = self.lower_expr(&mut Cx::new(m, BodyKind::Test), a)?;
        let op = match &call.kind {
            ExprKind::Call { callee: Callee::Effect(x), .. } => self.prog.effect_op(*x).map(|o| o.kind),
            _ => None,
        };
        if op == Some(OpKind::Test) {
            return Ok(Given::Do { call, span: a.span });
        }
        let what = format!(
            "`{}` gives no world: an item is `state -> value`, a test, a handler or a call like `clock.at(5s)`",
            self.prog.snippet(a.span)
        );
        Err(IrError::error("E-NOTE-ARG", a.span, what))
    }

    /// `Slow(reply: 5s)`: a pretend, told its parameters without `mut`.
    fn lower_install(
        &mut self,
        m: ModuleId,
        pretend: PretendId,
        args: Option<&[ast::Arg]>,
        span: Span,
        before: &[Given],
    ) -> R<Given> {
        let sig = self.sigs_of_pretend(pretend);
        let Pretend { info, handler, .. } = self.prog.pretend(pretend);
        let same =
            |g: &Given| matches!(g, Given::Install { pretend, .. } if self.prog.pretend(*pretend).handler == *handler);
        if before.iter().any(same) {
            let what = format!("two pretends for `{}`: a test runs one", self.prog.handler(*handler).info.name);
            return Err(IrError::error("E-NOTE-ARG", span, what));
        }
        let Some(args) = args else {
            let what = format!("a bare name in `@given` is a test, and `{}` is a pretend: write `{0}(...)`", info.name);
            return Err(IrError::error("E-NAME-KIND", span, what));
        };
        let args = self.bind_with(&mut Cx::new(m, BodyKind::Value), &sig, args, span)?;
        Ok(Given::Install { pretend, args, span })
    }

    /// The parameters of a pretend that an argument gives: those without `mut`.
    fn sigs_of_pretend(&self, h: PretendId) -> Vec<(String, bool)> {
        self.prog.pretend(h).config.iter().map(|p| (p.name.to_string(), p.default.is_some())).collect()
    }

    /// `@cases(input -> expected, ...)`: inputs bound like a call's arguments.
    pub(super) fn lower_cases(&mut self, m: ModuleId, sig: &[(String, bool)], decl: &ast::Decl) -> R<Vec<Case>> {
        let n_params = sig.len();
        let mut out = Vec::new();
        for case in clauses(&decl.notes, "cases") {
            let at = format!("case[{}]", out.len());
            let AK::Arrow(input, expected) = &case.kind else {
                return Err(IrError::error("E-NOTE-ARG", case.span, "a case is `arguments -> expected`").with_at(at));
            };
            let mut cx = Cx::new(m, BodyKind::Value);
            let one = ast::Arg { name: None, value: (**input).clone(), span: input.span };
            let inputs: Vec<ast::Arg> = match &input.kind {
                AK::Group { args, .. } if n_params != 1 || args.iter().any(|x| x.name.is_some()) => args.clone(),
                _ => vec![one],
            };
            let at = |e: IrError| e.with_at(at.clone());
            let bound = self.placed(at, |lw| lw.bind_with(&mut cx, sig, &inputs, input.span))?;
            let expect = self.placed(at, |lw| lw.lower_expect(&mut cx, expected))?;
            out.push(Case { args: bound, expect, span: case.span });
        }
        Ok(out)
    }
}
