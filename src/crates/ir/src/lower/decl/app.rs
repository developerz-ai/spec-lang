//! `app`: its rules, or the shape and notes one of its module's libraries declares.

use crate::error::IrError;
use crate::ids::*;
use crate::lower::Lowerer;
use crate::lower::cx::{BodyKind, Cx, R};
use crate::lower::note::{clauses, dotted};
use crate::lower::scope::Binding;
use crate::program::*;
use spec_lang_syntax::ast::{self, ExprKind as AK};

impl Lowerer {
    pub(super) fn declare_app(&mut self, info: DeclInfo) -> DeclRef {
        self.prog.apps.push(AppDecl {
            info,
            rules: Vec::new(),
            target: None,
            notes: Vec::new(),
            shape: None,
            fields: Vec::new(),
        });
        DeclRef::App(AppId(next_id(self.prog.apps.len() - 1)))
    }

    /// Pass 6 for an app: `rules: [...]`, and the parameters of the shape of one of the module's libraries.
    pub(super) fn app_signature(&mut self, a: AppId, m: ModuleId, decl: &ast::Decl) -> R<()> {
        let params = decl.params.as_deref().unwrap_or(&[]);
        let shapes = self.shapes_of(m);
        // The one whose parameters it gives; when it gives those of none, the only one that asks for any.
        let given = |s: &&AppShape| s.params.iter().any(|x| params.iter().any(|p| p.name.name == x.name));
        let asks = |s: &&AppShape| s.params.iter().any(|x| x.required);
        let mut chosen: Vec<&AppShape> = shapes.iter().filter(given).collect();
        if chosen.is_empty() {
            chosen = shapes.iter().filter(asks).collect();
        }
        let shape = match chosen.as_slice() {
            [] => None,
            [one] => Some(*one),
            many => {
                let from = many.iter().map(|s| format!("`{}`", s.library)).collect::<Vec<_>>().join(" and ");
                let what = format!("an app with the shapes of {from}");
                return Err(
                    IrError::error("E-KIND-FORM", decl.name.span, what).with_note("one app has one shape: declare two")
                );
            }
        };
        let mut seen: Vec<&str> = Vec::new();
        let mut fields: Vec<AppField> = Vec::new();
        for p in params {
            let name = p.name.name.as_str();
            if seen.contains(&name) {
                return Err(IrError::error("E-TYPE-ARITY", p.span, format!("`{name}` is given twice")));
            }
            seen.push(name);
            if let Some(n) = p.notes.first() {
                return Err(IrError::error("E-NOTE-PLACE", n.span, "no note belongs on a parameter of an app"));
            }
            if let Some(d) = &p.default {
                let what = format!("`{name}` is given one value: `{name}: ..`");
                return Err(IrError::error("E-KIND-FORM", d.span, what));
            }
            let asked = shape.and_then(|s| s.params.iter().find(|x| x.name == name));
            match asked {
                Some(asked) => fields.push(self.app_field(m, p, asked)?),
                None if name == "rules" => self.prog.apps[a.index()].rules = self.app_rules(m, p)?,
                None => {
                    let whose = shape.map_or("an".to_string(), |s| format!("a {}", s.library));
                    let known = shape.into_iter().flat_map(|s| &s.params).map(|x| x.name.as_str()).chain(["rules"]);
                    let what = format!("{whose} app has no parameter `{name}`");
                    return Err(IrError::error("E-TYPE-ARITY", p.span, what)
                        .with_expected(known.collect::<Vec<_>>().join(", "), name));
                }
            }
        }
        let Some(shape) = shape else { return Ok(()) };
        let missing: Vec<&str> =
            shape.params.iter().filter(|x| x.required).map(|x| x.name.as_str()).filter(|x| !seen.contains(x)).collect();
        if !missing.is_empty() {
            let (all, missing) = (shape.params.iter().map(|x| x.name.as_str()), missing.join(", "));
            let what = format!("a {} app needs {missing}", shape.library);
            return Err(IrError::error("E-TYPE-ARITY", decl.name.span, what)
                .with_expected(all.collect::<Vec<_>>().join(", "), format!("no {missing}")));
        }
        fields.sort_by_key(|f| shape.params.iter().position(|x| x.name == f.name));
        let app = &mut self.prog.apps[a.index()];
        app.fields = fields;
        app.shape = Some(shape.library.clone());
        Ok(())
    }

    /// `rules: [a.b, c]`: what the app exposes, whatever its shape.
    fn app_rules(&mut self, m: ModuleId, p: &ast::Param) -> R<Vec<RuleId>> {
        let Some(AK::List(items)) = p.ty.as_ref().map(|t| &t.kind) else {
            let what = "`rules:` takes a list of rules: `rules: [a.b, c]`";
            return Err(IrError::error("E-TYPE-MISMATCH", p.span, what));
        };
        let cx = Cx::new(m, BodyKind::Value);
        let one = |it: &ast::Arg| match self.binding_of(&cx, &it.value) {
            Some(Ok(Binding::Decl(DeclRef::Rule(r)))) => Ok(r),
            Some(Err(d)) => Err(d),
            _ => Err(IrError::error("E-NAME-KIND", it.span, "not a rule")),
        };
        items.iter().map(one).collect()
    }

    /// `tick: world.step`, or `pages: [home, about]` where the shape takes a list.
    fn app_field(&mut self, m: ModuleId, p: &ast::Param, asked: &ShapeParam) -> R<AppField> {
        let kind = asked.kinds.join(" or ");
        let bad = |span, found: String| {
            let what = if asked.many { format!("a list of {kind}s") } else { format!("a {kind}") };
            Err(IrError::error("E-NAME-KIND", span, format!("`{}` names {what}", p.name.name))
                .with_expected(what, found))
        };
        let Some(value) = &p.ty else { return bad(p.span, "nothing".into()) };
        let named: Vec<&ast::Expr> = match &value.kind {
            AK::List(items) if asked.many && items.iter().all(|a| a.name.is_none()) => {
                items.iter().map(|a| &a.value).collect()
            }
            AK::List(_) => return bad(p.span, self.prog.snippet(value.span).to_string()),
            _ if asked.many => return bad(p.span, self.prog.snippet(value.span).to_string()),
            _ => vec![value],
        };
        let mut cx = Cx::new(m, BodyKind::Value);
        let mut decls = Vec::new();
        // `databases: [database]`: what a use of that kind declares.
        let is = |lw: &Self, d: DeclRef| {
            let of = lw.prog.expansion(d).filter(|x| x.decl() == Some(d)).and_then(|x| x.of);
            of.is_some_and(|kind| asked.words.contains(&kind)) || asked.kinds.iter().any(|k| k == lw.prog.kind_of(d))
        };
        for e in named {
            let d = match self.binding_of(&cx, e) {
                Some(Ok(Binding::Decl(d))) if is(self, d) => d,
                Some(Err(e)) => return Err(e),
                // A name that resolves to nothing says so, with its suggestion.
                None => match self.lower_expr(&mut cx, e) {
                    Err(e) if e.code == "E-NAME-UNKNOWN" => return Err(e),
                    _ => return bad(p.span, self.prog.snippet(e.span).to_string()),
                },
                _ => return bad(p.span, self.prog.snippet(e.span).to_string()),
            };
            decls.push(d);
        }
        Ok(AppField { name: p.name.name.clone(), decls, span: p.span })
    }

    /// Pass 7 for an app: `@target`. Its other notes are of libraries.
    pub(super) fn app_target(&mut self, a: AppId, decl: &ast::Decl) -> R<()> {
        self.prog.apps[a.index()].target = clauses(&decl.notes, "target").next().and_then(dotted);
        Ok(())
    }

    /// Pass 8: a field whose shape parameter carries `@on(t)` names a rule with trigger `t`.
    pub(crate) fn check_app_triggers(&mut self) {
        let mut errors = Vec::new();
        for app in &self.prog.apps {
            let library = app.shape.as_deref().and_then(|l| self.prog.library(l));
            let Some(shape) = library.and_then(|l| self.prog.words(l).app.as_ref()) else { continue };
            for p in &shape.params {
                let (Some(t), Some(DeclRef::Rule(r))) = (&p.trigger, app.field(&p.name)) else { continue };
                let rule = self.prog.rule(r);
                if rule.triggers.iter().filter_map(Trigger::word).any(|x| x.name == *t && x.library == shape.library) {
                    continue;
                }
                errors.push(
                    IrError::error(
                        "E-APP-TRIGGER",
                        app.info.name_span,
                        format!(
                            "`{}: {}` names a rule without `@on({t}(..))`",
                            p.name,
                            self.prog.qualified(&rule.info)
                        ),
                    )
                    .in_decl(&self.prog.qualified(&app.info))
                    .with_at(p.name.clone())
                    .with_expected(format!("@on({t}(..))"), "no trigger"),
                );
            }
        }
        self.errors.extend(errors);
    }
}
