//! The parts of a value that TypeScript has no type for: the arguments of a traced call and the data of a failure. One
//! that a pattern only binds is read as its type. Where a pattern goes further into one, the test of the whole says the
//! types of all: `rt.isError<readonly [rt.Option<bigint>]>(e, "Taken") && e.data[0].kind === "Some"`.

use super::{Code, prec};
use crate::names::string_literal;
use spec_lang_emit::Text;
use spec_lang_ir::{ModuleId, RuleId};
use spec_lang_lir::node::{Pat, PatStep, PathStep};
use spec_lang_lir::program::TypeDef;
use spec_lang_lir::{LTy, Lir};

impl Code<'_, '_, '_> {
    /// The value at `path` is a call of `rule`; and whether the test says the types of its arguments.
    pub(super) fn is_call(&mut self, subject: &str, pat: &Pat, path: &[PathStep], rule: RuleId) -> (Text, bool) {
        let rule = self.out.plan.lir.rule(rule);
        let at = self.path(subject, path);
        let id = string_literal(&rule.info.qualified);
        if !goes_into_a_part(pat, path) {
            return (Text::new(format!("{at}.rule.id === {id}"), prec::EQ), false);
        }
        let types: Vec<&LTy> = rule.params.iter().map(|p| &p.ty).collect();
        (self.says("isCall", &types, &at, &id), true)
    }

    /// The value at `path` is a failure called `name`; and whether the test says the types of its data.
    pub(super) fn is_error(&mut self, subject: &str, pat: &Pat, path: &[PathStep], name: &str) -> (Text, bool) {
        let at = self.path(subject, path);
        let name_text = string_literal(name);
        let named = record_of(self.out.plan.lir, self.out.module, pat, path, name);
        match named.filter(|_| goes_into_a_part(pat, path)) {
            Some(types) => (self.says("isError", &types, &at, &name_text), true),
            None => (Text::new(format!("{at}.name === {name_text}"), prec::EQ), false),
        }
    }

    fn says(&mut self, name: &str, types: &[&LTy], at: &str, of: &str) -> Text {
        let types: Vec<String> = types.iter().map(|t| self.out.type_text(t)).collect();
        self.runtime(&format!("{name}<readonly [{}]>", types.join(", ")), &[at.to_string(), of.to_string()])
    }
}

/// Whether the pattern asks a part of what stands at `path` for more than its value as a whole.
fn goes_into_a_part(pat: &Pat, path: &[PathStep]) -> bool {
    pat.steps.iter().any(|step| match step {
        // An equality is one with a value of any type.
        PatStep::Bind { path: p, .. } | PatStep::Equals { path: p, .. } => {
            p.len() > path.len() + 1 && p.starts_with(path)
        }
        PatStep::Tag { path: p, .. }
        | PatStep::Within { path: p, .. }
        | PatStep::Event { path: p, .. }
        | PatStep::Error { path: p, .. } => p.len() > path.len() && p.starts_with(path),
        PatStep::Never => false,
    })
}

/// The types of the data of the error `name` at `path`: those of a record so called. Two modules may each have one; that
/// all the pattern asks for has its type there tells which, and where both would do it is the one of the pattern's module.
fn record_of<'l>(
    lir: &'l Lir,
    own: Option<ModuleId>,
    pat: &Pat,
    path: &[PathStep],
    name: &str,
) -> Option<Vec<&'l LTy>> {
    let named = lir.types.iter().filter(|t| t.info.name == name);
    let records = named.filter_map(|t| match &t.def {
        TypeDef::Record { fields } => Some((t.info.module, fields.iter().map(|f| &f.ty).collect::<Vec<_>>())),
        _ => None,
    });
    let fitting = records.filter(|(_, types)| pat.steps.iter().all(|step| fits(lir, step, path, types)));
    fitting.min_by_key(|(module, _)| Some(*module) != own).map(|(_, types)| types)
}

/// Whether a step into the data of the failure at `path` finds there what it asks for, when the data has these types.
fn fits(lir: &Lir, step: &PatStep, path: &[PathStep], types: &[&LTy]) -> bool {
    let found = |p: &[PathStep]| {
        let [PathStep::ErrorData(i), rest @ ..] = p.strip_prefix(path)? else { return None };
        let datum = types.get(*i as usize).map(|t| LTy::clone(t))?;
        rest.iter().try_fold(datum, |of, step| super::pattern::part(lir, &of, step))
    };
    let is_inside = |p: &[PathStep]| p.len() > path.len() && p.starts_with(path);
    match step {
        PatStep::Bind { path: p, ty, .. } => !is_inside(p) || found(p).as_ref() == Some(ty),
        PatStep::Equals { path: p, value } => !is_inside(p) || found(p).as_ref() == Some(&value.ty),
        PatStep::Within { path: p, lo, .. } => !is_inside(p) || found(p).as_ref() == Some(&lo.ty),
        PatStep::Tag { path: p, ty, .. } => {
            !is_inside(p)
                || match found(p) {
                    Some(LTy::Named(of)) => of == *ty,
                    Some(LTy::Option(_)) => *ty == lir.option_type,
                    Some(LTy::Outcome(_) | LTy::Reply(_)) => *ty == lir.result_type,
                    _ => false,
                }
        }
        PatStep::Event { .. } | PatStep::Error { .. } | PatStep::Never => true,
    }
}
