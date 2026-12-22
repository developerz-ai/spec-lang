//! `test`, its `@given` world and the `@cases` rows of a `test` or a `fn`.

use super::params::prefix_at;
use crate::error::IrError;
use crate::expr::{Place, PlaceRoot};
use crate::ids::*;
use crate::lower::Lowerer;
use crate::lower::cx::{BodyKind, Cx, R};
use crate::lower::note::clauses;
use crate::lower::scope::Binding;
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
        let mut given = Vec::new();
        for (i, e) in clauses(&decl.notes, "given").enumerate() {
            given.push(self.lower_given(m, e, &given).map_err(|e| e.with_at(format!("given[{i}]")))?);
        }
        let sig: Vec<(String, bool)> =
            decl.params.iter().flatten().map(|p| (p.name.name.clone(), p.default.is_some())).collect();
        let cases = self.lower_cases(m, &sig, decl)?;
        let mut cx = self.params_cx(m, BodyKind::Test, &decl.params);
        let body = match &decl.tail {
            Tail::Body(ast::Body::Value(ast::Value::Block(b))) => {
                self.lower_block(&mut cx, b).map_err(|e| prefix_at(e, "body"))?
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

    /// One item of a `@given`, behind those `before` it.
    fn lower_given(&mut self, m: ModuleId, a: &ast::Expr, before: &[Given]) -> R<Given> {
        let cx = Cx::new(m, BodyKind::Value);
        let (named, args) = match &a.kind {
            AK::Call(callee, args) => (&**callee, Some(args.as_slice())),
            _ => (a, None),
        };
        if let Some(pretend) = self.pretend_named(m, named)? {
            return self.lower_install(m, pretend, args, a.span, before);
        }
        match &a.kind {
            AK::Arrow(place, value) => match self.binding_of(&cx, place) {
                Some(Ok(Binding::Decl(DeclRef::State(state)))) => {
                    let owner = self.prog.state(state).info.module;
                    if owner != m {
                        let owner = self.prog.module(owner).name.clone();
                        return Err(IrError::error(
                            "E-STATE-FOREIGN",
                            place.span,
                            format!("`@given` sets only its own module's state; this one belongs to {owner}"),
                        )
                        .with_note(format!(
                            "name a test of {owner} that builds this world: `@given({}.<test>)`",
                            owner.rsplit('.').next().unwrap_or("")
                        )));
                    }
                    let same = |g: &Given| matches!(g, Given::Place { place, .. } if matches!(place.root, PlaceRoot::State(s) if s == state));
                    if before.iter().any(same) {
                        let what = format!("`{}` is given twice", self.prog.state(state).info.name);
                        return Err(IrError::error("E-NOTE-ARG", place.span, what));
                    }
                    let value = self.lower_expr(&mut Cx::new(m, BodyKind::Value), value)?;
                    let place = Place { root: PlaceRoot::State(state), path: Vec::new(), span: place.span };
                    Ok(Given::Place { place, value, span: a.span })
                }
                Some(Err(d)) => Err(d),
                _ => Err(IrError::unsupported(a.span, format!("the `@given` item `{}`", self.prog.snippet(a.span)))),
            },
            _ => match self.binding_of(&cx, a) {
                Some(Ok(Binding::Decl(DeclRef::Test(test)))) => {
                    match before.iter().find(|g| matches!(g, Given::Test { .. })) {
                        Some(_) => Err(IrError::unsupported(
                            a.span,
                            "a second test in `@given`: a world that two tests end in",
                        )),
                        None => Ok(Given::Test { test, span: a.span }),
                    }
                }
                Some(Err(d)) => Err(d),
                _ => Err(IrError::unsupported(
                    a.span,
                    format!("the `@given` item `{}` (handlers are not implemented)", self.prog.snippet(a.span)),
                )),
            },
        }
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
        self.prog.pretend(h).config.iter().map(|p| (p.name.clone(), p.default.is_some())).collect()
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
            let bound = self.bind_with(&mut cx, sig, &inputs, input.span).map_err(|e| e.with_at(at.clone()))?;
            let expect = self.lower_expect(&mut cx, expected).map_err(|e| e.with_at(at))?;
            out.push(Case { args: bound, expect, span: case.span });
        }
        Ok(out)
    }
}
