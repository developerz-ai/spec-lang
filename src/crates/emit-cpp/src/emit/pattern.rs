//! Patterns: steps run in order against the scrutinee; the first failing test is no match.

use super::conform::between;
use super::{Code, Declared, Fx, Ret};
use crate::names::string_literal;
use spec_lang_lir::node::*;
use spec_lang_lir::{LTy, TypeDef, walk};
use std::fmt::Write;

/// The static type at the end of a path: known, or a value whose type the pattern states.
enum At {
    Known(LTy),
    Dyn,
}

/// What a pattern asks of a value, then the names it gives to parts of one that is so. A test asks the parts themselves,
/// so all of them come first.
#[derive(Default)]
struct Steps {
    tests: Vec<Code>,
    binds: Vec<String>,
}

impl Steps {
    /// Whether the pattern takes every value.
    fn is_total(&self) -> bool {
        self.tests.is_empty()
    }

    fn holds(&self) -> Code {
        match self.tests.as_slice() {
            [] => Code::atom("true"),
            [one] => one.clone(),
            many => Code::new(many.iter().map(|t| t.at(5)).collect::<Vec<_>>().join(" && "), 4),
        }
    }
}

/// What an arm does: gives a value, or runs statements.
#[derive(Clone, Copy)]
enum Does<'e> {
    Value(&'e Expr),
    Block(&'e Block),
}

/// The arms of a `match`, of either kind.
type Arms<'e> = Vec<(&'e Pat, Does<'e>)>;

impl<'g, 'a> Fx<'g, 'a> {
    /// The part of the scrutinee a path of `pat` names.
    fn path(&mut self, scrut: &Code, ty: &LTy, pat: &Pat, path: &[PathStep]) -> (Code, At) {
        let mut cur = scrut.clone();
        let mut at = At::Known(ty.clone());
        for (i, step) in path.iter().enumerate() {
            let whole = cur.at(16);
            (cur, at) = match (step, &at) {
                (PathStep::VariantField { .. }, At::Known(LTy::Option(t))) => {
                    (Code::new(format!("*{whole}"), 15), At::Known((**t).clone()))
                }
                (PathStep::VariantField { tag, .. }, At::Known(LTy::Reply(_) | LTy::Outcome(_)))
                    if *tag == spec_lang_ir::ERR_TAG =>
                {
                    (Code::atom(format!("{whole}.failure()")), At::Known(LTy::Failure))
                }
                (PathStep::VariantField { .. }, At::Known(LTy::Outcome(t))) => {
                    (Code::atom(format!("{whole}.value()")), At::Known((**t).clone()))
                }
                (PathStep::VariantField { .. }, At::Known(LTy::Reply(rules))) => {
                    let mut results = rules.iter().map(|r| &self.g.lir.rule(*r).result);
                    match results.next() {
                        Some(first) if results.all(|r| r == first) => {
                            let value = format!("{whole}.value().as<{}>()", self.g.ty(first));
                            (Code::atom(value), At::Known(first.clone()))
                        }
                        _ => (Code::atom(format!("{whole}.value()")), At::Dyn),
                    }
                }
                (PathStep::VariantField { ty, tag, index }, At::Known(_)) => {
                    let f = &self.g.fields(*ty, Some(*tag))[*index as usize];
                    let alt = format!("std::get<{}>({whole}.alt)", self.g.variant_name(*ty, *tag));
                    (Code::atom(self.g.field(&alt, *ty, Some(*tag), *index)), At::Known(f.ty.clone()))
                }
                (PathStep::Field { ty, index }, At::Known(_)) => {
                    let f = &self.g.fields(*ty, None)[*index as usize];
                    (Code::atom(self.g.field(&whole, *ty, None, *index)), At::Known(f.ty.clone()))
                }
                (PathStep::TupleItem(i), At::Known(LTy::Tuple(ts))) => {
                    (Code::atom(format!("std::get<{i}>({})", cur.at(2))), At::Known(ts[*i as usize].clone()))
                }
                (PathStep::EventArg { rule, index }, _) => {
                    let t = self.g.lir.rule(*rule).params[*index as usize].ty.clone();
                    (Code::atom(format!("{whole}.args.at({index}).as<{}>()", self.g.ty(&t))), At::Known(t))
                }
                (PathStep::ErrorData(index), _) => {
                    let datum = format!("{whole}.data.at({index})");
                    match self.error_data(pat, &path[..i], *index) {
                        Some(t) => (Code::atom(format!("{datum}.as<{}>()", self.g.ty(&t))), At::Known(t)),
                        None => (Code::atom(datum), At::Dyn),
                    }
                }
                _ => {
                    self.g.unsupported(self.span, "a pattern into a value whose type is not known");
                    (cur, At::Dyn)
                }
            };
        }
        (cur, at)
    }

    /// The type of a datum of the error that `pat` names at `path`: what the pattern asks for there, or that of the field
    /// in a record so called. Two modules may each declare one: this module's comes first.
    fn error_data(&self, pat: &Pat, path: &[PathStep], index: u32) -> Option<LTy> {
        let lir = self.g.lir;
        let asked = pat.steps.iter().find_map(|s| {
            let (at, ty) = match s {
                PatStep::Bind { path, ty, .. } => (path, ty.clone()),
                PatStep::Equals { path, value } => (path, value.ty.clone()),
                PatStep::Tag { path, ty, .. } if !lir.ty(*ty).builtin => (path, LTy::Named(*ty)),
                _ => return None,
            };
            let there = at.split_last().is_some_and(|(last, of)| *last == PathStep::ErrorData(index) && of == path);
            there.then_some(ty)
        });
        if asked.is_some() {
            return asked;
        }
        let error = pat.steps.iter().find_map(|s| match s {
            PatStep::Error { path: at, name } if at.as_slice() == path => Some(name),
            _ => None,
        })?;
        let declared = lir.types.iter().filter(|t| t.info.name == *error).filter_map(|t| match &t.def {
            TypeDef::Record { fields } => Some((t.info.span.file, &fields.get(index as usize)?.ty)),
            _ => None,
        });
        let declared: Vec<_> = declared.collect();
        let (_, first) = declared.first()?;
        let own = declared.iter().find(|(file, _)| *file == self.span.file);
        let only = declared.iter().all(|(_, ty)| ty == first).then_some(*first);
        own.map(|(_, ty)| *ty).or(only).cloned()
    }

    fn steps(&mut self, scrut: &Code, ty: &LTy, pat: &Pat) -> Steps {
        let mut out = Steps::default();
        for s in &pat.steps {
            match s {
                PatStep::Tag { path, ty: sum, tag } => {
                    let (cur, at) = self.path(scrut, ty, pat, path);
                    let whole = cur.at(16);
                    let yes = |test: String| {
                        if *tag == 0 { Code::atom(test) } else { Code::new(format!("!{test}"), 15) }
                    };
                    out.tests.push(match at {
                        At::Known(LTy::Option(_)) => yes(format!("{whole}.has_value()")),
                        At::Known(LTy::Reply(_) | LTy::Outcome(_)) => yes(format!("{whole}.ok()")),
                        At::Known(_) if self.g.is_enum(*sum) => {
                            Code::new(format!("{} == {}", cur.at(10), self.g.variant_name(*sum, *tag)), 8)
                        }
                        At::Known(_) => {
                            let variant = self.g.variant_name(*sum, *tag);
                            Code::atom(format!("std::holds_alternative<{variant}>({whole}.alt)"))
                        }
                        At::Dyn => {
                            self.g.unsupported(self.span, "a variant pattern on a value whose type is not known");
                            Code::atom("false")
                        }
                    });
                }
                PatStep::Event { path, rule } => {
                    let (cur, _) = self.path(scrut, ty, pat, path);
                    out.tests.push(Code::new(format!("{}.rule == {}", cur.at(16), self.g.rule_const(*rule)), 8));
                }
                PatStep::Equals { path, value } => {
                    let cur = self.part(scrut, ty, pat, path, &value.ty);
                    // A name that this pattern binds is not there yet: it stands for the part it will name.
                    self.push_scope();
                    let read = walk::locals(value).read;
                    for step in &pat.steps {
                        if let PatStep::Bind { name, path, ty: bound } = step
                            && read.contains(name)
                        {
                            let part = self.part(scrut, ty, pat, path, bound);
                            self.bind(name, &part.at(16));
                        }
                    }
                    let value = self.expr(value);
                    self.pop_scope();
                    out.tests.push(Code::new(format!("{} == {}", cur.at(10), value.at(10)), 8));
                }
                PatStep::Error { path, name } => {
                    let cur = self.part(scrut, ty, pat, path, &LTy::Failure);
                    out.tests.push(Code::new(format!("{}.name == {}", cur.at(16), string_literal(name)), 8));
                }
                PatStep::Within { path, lo, hi, inclusive, .. } => {
                    let cur = self.part(scrut, ty, pat, path, &lo.ty);
                    let (lo, hi) = (self.expr(lo), self.expr(hi));
                    out.tests.push(between(&cur.at(10), &lo, &hi, *inclusive));
                }
                PatStep::Never => out.tests.push(Code::atom("false")),
                PatStep::Bind { name, path, ty: bound } => {
                    let cur = self.part(scrut, ty, pat, path, bound);
                    let Declared { mark, name, .. } = self.declare(name);
                    out.binds.push(format!("{mark}const auto {name} = {};\n", cur.at(2)));
                }
            }
        }
        out
    }

    /// The part of the scrutinee a path names, of a type the pattern states.
    fn part(&mut self, scrut: &Code, ty: &LTy, pat: &Pat, path: &[PathStep], stated: &LTy) -> Code {
        match self.path(scrut, ty, pat, path) {
            (cur, At::Known(_)) => cur,
            (cur, At::Dyn) => Code::atom(format!("{}.as<{}>()", cur.at(16), self.g.ty(stated))),
        }
    }

    /// The scrutinee as something a pattern can name more than once: itself when it is a place, else a copy. When no
    /// pattern is `read` it has no name, and is evaluated only for how it can end and what it does.
    fn scrutinee(&mut self, e: &Expr, read: bool, out: &mut String) -> Code {
        if !read {
            let fx = self.g.facts.expr(e);
            if !fx.is_total() || fx.changes() {
                self.discard(e, out);
            }
            return Code::atom("");
        }
        if is_place(e) {
            return self.expr(e);
        }
        let name = self.fresh("subject");
        let _ = writeln!(out, "const auto {name} = {};", self.expr(e).at(2));
        Code::atom(name)
    }

    /// `x.is(pattern)`. What it binds is read where the pattern held, through [`ExprKind::Project`].
    pub fn is(&mut self, value: &Expr, pat: &Pat) -> Code {
        let mut pre = String::new();
        self.push_scope();
        let scrut = self.scrutinee(value, looks(pat), &mut pre);
        let steps = self.steps(&scrut, &value.ty, pat);
        self.pop_scope();
        if pre.is_empty() {
            return steps.holds();
        }
        Code::atom(format!("[&]() -> bool {{\n{pre}return {};\n}}()", steps.holds().s))
    }

    /// The part of a value that a pattern has reached.
    pub fn project(&mut self, value: &Expr, path: &[PathStep]) -> Code {
        let whole = self.expr(value);
        self.path(&whole, &value.ty, &Pat::default(), path).0
    }

    /// A match as statements: the first arm whose pattern matches. `tail`: its value is the body's.
    pub fn match_(&mut self, scrutinee: &Expr, arms: &[Arm], out: &mut String, ret: Ret, tail: bool) {
        let does: Arms<'_> = arms.iter().map(|a| (&a.pat, Does::Value(&a.value))).collect();
        if !tail {
            // As a statement the arms' values are dropped and control goes on after the match.
            let leaves = arms.iter().any(|a| match &a.value.kind {
                ExprKind::Block(b) => walk::returns(&b.stmts),
                _ => false,
            });
            if leaves {
                let mut body = String::new();
                self.match_(scrutinee, arms, &mut body, Ret::Void, true);
                let _ = writeln!(out, "[&] {{\n{body}}}();");
            } else {
                self.chain(scrutinee, &does, out, Ret::Void);
            }
            return;
        }
        let scrut = self.scrutinee(scrutinee, looks_at_any(&does), out);
        if self.switch(&scrut, scrutinee, &does, out, ret, true) {
            return;
        }
        for arm in arms {
            self.push_scope();
            let steps = self.steps(&scrut, &scrutinee.ty, &arm.pat);
            let braces = !steps.is_total() || !steps.binds.is_empty();
            if braces {
                let test = if steps.is_total() { String::new() } else { format!("if ({}) ", steps.holds().s) };
                let _ = writeln!(out, "{test}{{");
            }
            out.push_str(&steps.binds.concat());
            self.arm(&arm.value, out, ret);
            if braces {
                out.push_str("}\n");
            }
            self.pop_scope();
            if steps.is_total() {
                return;
            }
        }
        let _ = writeln!(out, "rt::no_arm();");
    }

    /// A `match` whose arms are statements: a `return` in one leaves the function the match is in.
    pub fn match_statements(&mut self, scrutinee: &Expr, arms: &[StmtArm], out: &mut String, ret: Ret) {
        let does: Arms<'_> = arms.iter().map(|a| (&a.pat, Does::Block(&a.body))).collect();
        self.chain(scrutinee, &does, out, ret);
    }

    /// An arm's value at the end of a body: after it, nothing else of the match runs.
    fn arm(&mut self, value: &Expr, out: &mut String, ret: Ret) {
        self.tail(value, out, ret);
        let returned = match &value.kind {
            ExprKind::Block(b) => walk::diverges(&b.stmts),
            _ => matches!(value.ty, LTy::Never),
        };
        if ret == Ret::Void && !returned {
            out.push_str("return;\n");
        }
    }

    /// An arm after which control goes on behind the match.
    fn step(&mut self, does: Does<'_>, out: &mut String, ret: Ret) {
        match does {
            Does::Value(value) => self.tail(value, out, Ret::Void),
            Does::Block(block) => self.nested(block, out, ret),
        }
    }

    /// A match on an `enum class` whose arms each name one variant, the last perhaps none: a `switch`.
    fn switch(
        &mut self,
        scrut: &Code,
        scrutinee: &Expr,
        arms: &Arms<'_>,
        out: &mut String,
        ret: Ret,
        tail: bool,
    ) -> bool {
        let LTy::Named(sum) = &scrutinee.ty else { return false };
        if !self.g.is_enum(*sum) {
            return false;
        }
        let mut cases = Vec::new();
        for (i, (pat, _)) in arms.iter().enumerate() {
            match pat.steps.as_slice() {
                [PatStep::Tag { path, tag, .. }] if path.is_empty() => cases.push(Some(*tag)),
                [] if i + 1 == arms.len() => cases.push(None),
                _ => return false,
            }
        }
        if cases.iter().all(Option::is_none) {
            return false;
        }
        let mut seen: Vec<u32> = Vec::new();
        for tag in cases.iter().flatten() {
            if seen.contains(tag) {
                return false;
            }
            seen.push(*tag);
        }
        let _ = writeln!(out, "switch ({}) {{", scrut.s);
        for ((_, does), case) in arms.iter().zip(&cases) {
            match case {
                Some(tag) => {
                    let _ = writeln!(out, "case {}: {{", self.g.variant_name(*sum, *tag));
                }
                None => out.push_str("default: {\n"),
            }
            self.push_scope();
            match does {
                Does::Value(value) if tail => self.arm(value, out, ret),
                _ => {
                    self.step(*does, out, ret);
                    if !matches!(does, Does::Block(b) if walk::diverges(&b.stmts)) {
                        out.push_str("break;\n");
                    }
                }
            }
            self.pop_scope();
            out.push_str("}\n");
        }
        let TypeDef::Sum { variants } = &self.g.lir.ty(*sum).def else { return true };
        let covered = cases.contains(&None) || seen.len() == variants.len();
        if !covered && !tail {
            let _ = writeln!(out, "default:\nrt::no_arm();");
        }
        out.push_str("}\n");
        if tail && !cases.contains(&None) {
            let _ = writeln!(out, "rt::no_arm();");
        }
        true
    }

    /// A statement match as `if / else if`.
    fn chain(&mut self, scrutinee: &Expr, arms: &Arms<'_>, out: &mut String, ret: Ret) {
        let scrut = self.scrutinee(scrutinee, looks_at_any(arms), out);
        if self.switch(&scrut, scrutinee, arms, out, ret, false) {
            return;
        }
        let mut total = false;
        for (i, (pat, does)) in arms.iter().enumerate() {
            self.push_scope();
            let steps = self.steps(&scrut, &scrutinee.ty, pat);
            total = steps.is_total();
            if total && i > 0 && matches!(does, Does::Block(b) if b.stmts.is_empty()) {
                self.pop_scope();
                break;
            }
            let before = if i == 0 { "" } else { "} else " };
            let test = if total { String::new() } else { format!("if ({}) ", steps.holds().s) };
            let _ = writeln!(out, "{before}{test}{{");
            out.push_str(&steps.binds.concat());
            self.step(*does, out, ret);
            self.pop_scope();
            if total {
                break;
            }
        }
        if !total {
            let _ = writeln!(out, "}} else {{\nrt::no_arm();");
        }
        out.push_str("}\n");
    }
}

/// Whether matching the pattern reads the value.
fn looks(p: &Pat) -> bool {
    p.steps.iter().any(|s| !matches!(s, PatStep::Never))
}

/// Whether finding the arm reads the value: one does before an arm that takes everything, or there is no such arm and
/// the value is named in what stops the match.
fn looks_at_any(arms: &Arms<'_>) -> bool {
    let reached = arms.iter().position(|(pat, _)| pat.steps.is_empty());
    reached.is_none_or(|end| arms[..end].iter().any(|(pat, _)| looks(pat)))
}

/// Whether an expression names a value that stays where it is: reading it twice costs nothing and changes nothing.
pub fn is_place(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Local(_) | ExprKind::State(_) | ExprKind::Const(_) => true,
        ExprKind::Field { recv, .. } | ExprKind::WorldState { recv, .. } => is_place(recv),
        ExprKind::Prim { op, args, .. } => {
            matches!(
                op,
                spec_lang_lir::Prim::StepEvent
                    | spec_lang_lir::Prim::StepReply
                    | spec_lang_lir::Prim::StepBefore
                    | spec_lang_lir::Prim::StepAfter
                    | spec_lang_lir::Prim::TraceSteps
                    | spec_lang_lir::Prim::TraceStates
            ) && args.first().is_some_and(is_place)
        }
        _ => false,
    }
}
