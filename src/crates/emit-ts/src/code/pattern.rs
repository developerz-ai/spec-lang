//! Patterns: the tests a value must pass, in order, and what each name in the pattern reads; the arms of a `match` as
//! statements.

use super::choice::is_never;
use super::stmt::is_endless;
use super::{Code, Sink, all_of, prec};
use crate::names::string_literal;
use spec_lang_emit::Text;
use spec_lang_ir::TypeId;
use spec_lang_lir::node::{Arm, Block, Expr, ExprKind, Pat, PatStep, PathStep, Stmt, StmtArm, StmtKind};
use spec_lang_lir::program::TypeDef;
use spec_lang_lir::{LTy, Lir, Prim, walk};
use std::collections::BTreeSet;

/// A pattern on some subject.
pub(super) struct Matched {
    /// Conditions that must all hold, each read only when those before it held.
    pub tests: Vec<Text>,
    bindings: Vec<Binding>,
}

struct Binding {
    name: String,
    value: String,
    ty: LTy,
}

/// What an arm does when it is the one.
#[derive(Clone, Copy)]
enum Body<'e> {
    /// It gives a value.
    Value(&'e Expr, Sink<'e>),
    /// It runs; a `return` in it is one of the whole declaration.
    Block(&'e Block),
}

impl<'e> Body<'e> {
    /// Whether a `break` stands after it. None where the linter does not see how it ends: after a call that never comes
    /// back, a loop without an end, or branches that all leave.
    fn goes_on(self) -> Option<bool> {
        match self {
            Body::Value(_, Sink::Return) => Some(false),
            Body::Value(e, _) => (!is_never(e)).then_some(true),
            Body::Block(b) => match b.stmts.split_last() {
                Some((Stmt { kind: StmtKind::Return(_), .. }, before)) if !walk::diverges(before) => Some(false),
                Some((last, _)) if is_endless(last) => None,
                _ => (!walk::diverges(&b.stmts)).then_some(true),
            },
        }
    }

    /// What it returns last.
    fn returned(self) -> Option<&'e Expr> {
        match self {
            Body::Value(e, Sink::Return) => Some(e),
            Body::Value(..) => None,
            Body::Block(b) => returned(b),
        }
    }

    fn reads(self, name: &str) -> bool {
        match self {
            Body::Value(e, _) => walk::mentions(e, name),
            Body::Block(b) => walk::mentions(b, name),
        }
    }
}

impl Code<'_, '_, '_> {
    /// The pattern on `subject`, a text of the type `of` that can be read more than once. What it binds is in scope from
    /// here on, read from the subject.
    pub(super) fn pattern(&mut self, subject: &str, of: &LTy, pat: &Pat) -> Matched {
        let mut out = Matched { tests: Vec::new(), bindings: Vec::new() };
        // The calls and the failures whose parts have a type from their test on.
        let mut typed: Vec<&[PathStep]> = Vec::new();
        for step in &pat.steps {
            match step {
                PatStep::Tag { path, ty, tag } => {
                    let name = super::expr::variant_name(self.out.plan.lir, *ty, *tag);
                    let test = format!("{}.kind === {}", self.path(subject, path), string_literal(name));
                    out.tests.push(Text::new(test, prec::EQ));
                }
                PatStep::Event { path, rule } => {
                    let (test, says_types) = self.is_call(subject, pat, path, *rule);
                    out.tests.push(test);
                    typed.extend(says_types.then_some(path.as_slice()));
                }
                PatStep::Equals { path, value } => {
                    let at = Text::new(self.path(subject, path), prec::CALL);
                    if let ExprKind::Bool(is) = value.kind {
                        out.tests.push(if is { at } else { Text::new(format!("!{}", at.s), prec::UNARY) });
                        continue;
                    }
                    let value_text = self.expr(value);
                    out.tests.push(self.equal(Prim::Eq, [at, value_text], [None, Some(value)], &value.ty));
                }
                PatStep::Within { path, lo, hi, inclusive, .. } => {
                    let at = Text::new(self.path(subject, path), prec::CALL);
                    out.tests.extend(self.within(at, lo, hi, *inclusive));
                }
                PatStep::Error { path, name } => {
                    let (test, says_types) = self.is_error(subject, pat, path, name);
                    out.tests.push(test);
                    typed.extend(says_types.then_some(path.as_slice()));
                }
                PatStep::Never => out.tests.push(Text::atom("false")),
                PatStep::Bind { name, path, ty } => {
                    let at = self.path(subject, path);
                    let lir = self.out.plan.lir;
                    let has_type = path.iter().try_fold(of.clone(), |of, step| part(lir, &of, step)).is_some();
                    let is_typed = has_type || typed.iter().any(|whole| path.starts_with(whole));
                    let value = if is_typed { at } else { format!("({at} as {})", self.out.type_text(ty)) };
                    self.bind_as(name, &value, false);
                    out.bindings.push(Binding { name: name.clone(), value, ty: ty.clone() });
                }
            }
        }
        out
    }

    /// The names that `arm`, which takes every value, reads of what `scrutinee` is.
    pub(super) fn take_apart(&mut self, scrutinee: &Expr, arm: &Arm) {
        if !reads_subject(std::slice::from_ref(arm)) {
            return self.unread_subject(scrutinee);
        }
        let subject = self.subject(scrutinee);
        let matched = self.pattern(&subject, &scrutinee.ty, &arm.pat);
        for b in matched.bindings.iter().filter(|b| walk::mentions(&arm.value, &b.name)) {
            self.binding(b);
        }
    }

    fn binding(&mut self, b: &Binding) {
        let name = self.bind(&b.name);
        let ty = if self.is_circular(&b.value) { format!(": {}", self.out.type_text(&b.ty)) } else { String::new() };
        self.line(format!("const {name}{ty} = {};", b.value));
        self.learn_part(&name, &b.value);
    }

    /// `at` is in `lo..=hi`, a pattern's constants.
    fn within(&mut self, at: Text, lo: &Expr, hi: &Expr, inclusive: bool) -> Vec<Text> {
        let ends = [lo, hi].map(|end| self.expr(end));
        if *lo.ty.bare() == LTy::Int {
            let signs = [">=", if inclusive { "<=" } else { "<" }];
            let test = |(end, sign): (&Text, &str)| {
                Text::new(format!("{} {sign} {}", at.at(prec::REL), end.at(prec::REL + 1)), prec::REL)
            };
            return ends.iter().zip(signs).map(test).collect();
        }
        let of = self.out.type_value(&lo.ty);
        let [lo, hi] = ends.map(|end| end.s);
        let range = self.runtime("rangeOf", &[of, lo, hi, inclusive.to_string()]);
        vec![Text::new(format!("{}.has({})", range.s, at.s), prec::CALL)]
    }

    /// The part of a value that a pattern reached, read where the pattern held.
    pub(super) fn project(&mut self, value: &Expr, path: &[PathStep], ty: &LTy) -> Text {
        let mut at = Text::new(self.expr(value).at(prec::CALL), prec::CALL);
        let mut of = Some(value.ty.clone());
        for step in path {
            let read = Text::new(self.path(&at.s, std::slice::from_ref(step)), prec::CALL);
            of = of.and_then(|of| part(self.out.plan.lir, &of, step));
            at = match (step, &of) {
                // The condition that says so is not one TypeScript remembers.
                (PathStep::VariantField { ty, tag, index }, Some(of)) if !self.is_of_kind(&at.s, *ty, *tag) => {
                    let field = string_literal(self.out.plan.field(*ty, *tag as usize, *index as usize));
                    let of = self.out.type_text(of);
                    self.runtime(&format!("fieldOf<{of}>"), &[at.s, field])
                }
                _ => read,
            };
        }
        if of.is_some() {
            return at;
        }
        Text::new(format!("{} as {}", at.s, self.out.type_text(ty)), prec::AS)
    }

    /// The part of `subject` a path leads to.
    pub(super) fn path(&self, subject: &str, path: &[PathStep]) -> String {
        path.iter().fold(subject.to_string(), |at, step| match step {
            PathStep::VariantField { ty, tag, index } => {
                format!("{at}.{}", self.out.plan.field(*ty, *tag as usize, *index as usize))
            }
            PathStep::Field { ty, index } => format!("{at}.{}", self.out.plan.field(*ty, 0, *index as usize)),
            PathStep::ErrorData(i) => format!("{at}.data[{i}]"),
            PathStep::TupleItem(i) => format!("{at}[{i}]"),
            PathStep::EventArg { index, .. } => format!("{at}.args[{index}]"),
        })
    }

    /// The arms of a `match` as statements: each returns its value, or all are one `if` whose branches run.
    pub(super) fn match_arms(&mut self, subject: &str, of: &LTy, arms: &[Arm], sink: Sink<'_>) {
        let arms: Vec<(&Pat, Body<'_>)> = arms.iter().map(|a| (&a.pat, Body::Value(&a.value, sink))).collect();
        self.branches(subject, of, &arms);
    }

    /// The arms of a statement: one `if` whose branches are theirs.
    pub(super) fn match_blocks(&mut self, subject: &str, of: &LTy, arms: &[StmtArm]) {
        let arms: Vec<(&Pat, Body<'_>)> = arms.iter().map(|a| (&a.pat, Body::Block(&a.body))).collect();
        self.branches(subject, of, &arms);
    }

    /// `switch (shape.kind) { case "Round": .. }`. One that does what the one before it does stands with that.
    fn switch(&mut self, subject: &str, of: &LTy, arms: &[(&Pat, Body<'_>)], cases: &[Option<&str>]) {
        self.line(format!("switch ({subject}.kind) {{"));
        let mut last = String::new();
        for ((pat, body), case) in arms.iter().zip(cases) {
            if matches!(body, Body::Block(b) if case.is_none() && b.stmts.is_empty()) {
                break;
            }
            let from = self.position();
            self.locals.push();
            let matched = self.pattern(subject, of, pat);
            let before = self.known.clone();
            self.assume_pattern(subject, pat, true);
            self.run_arm(&matched, *body);
            if body.goes_on() == Some(true) {
                self.line("break;");
            }
            self.known = before;
            self.assume_pattern(subject, pat, false);
            self.locals.pop();
            let text = self.take_since(from);
            let label = case.map_or_else(|| "default:".to_string(), |c| format!("case {}:", string_literal(c)));
            if text == last {
                self.lines.pop();
                self.line(label);
                self.line(text);
            } else if text.contains("const ") || text.contains("let ") {
                self.line(format!("{label} {{\n{text}\n}}"));
                last.clear();
            } else {
                last.clone_from(&text);
                self.line(label);
                self.line(text);
            }
        }
        self.line("}");
    }

    /// The names that the arm reads, and what it does.
    fn run_arm(&mut self, matched: &Matched, body: Body<'_>) {
        self.bindings(&matched.bindings.iter().filter(|b| body.reads(&b.name)).collect::<Vec<_>>());
        match body {
            Body::Value(e, sink) => self.tail(e, sink),
            Body::Block(b) => self.stmts(&b.stmts),
        }
    }

    /// `const { next, held: known } = subject;` for several fields of one value, else a line for each name.
    fn bindings(&mut self, read: &[&Binding]) {
        let fields: Vec<(&str, &str)> = read.iter().filter_map(|b| field_of(&b.value)).collect();
        let of_one = fields.iter().all(|(of, _)| fields.first().is_some_and(|(first, _)| of == first));
        let is_circular = read.iter().any(|b| self.is_circular(&b.value));
        if read.len() < 2 || fields.len() < read.len() || !of_one || is_circular {
            return read.iter().for_each(|b| self.binding(b));
        }
        let names: Vec<String> = read
            .iter()
            .zip(&fields)
            .map(|(b, (_, field))| match self.bind(&b.name) {
                name if name == *field => name,
                name => format!("{field}: {name}"),
            })
            .collect();
        self.line(format!("const {{ {} }} = {};", names.join(", "), fields[0].0));
    }

    fn branches(&mut self, subject: &str, of: &LTy, arms: &[(&Pat, Body<'_>)]) {
        let lir = self.out.plan.lir;
        if let Some(cases) = cases(lir, arms) {
            return self.switch(subject, of, arms, &cases);
        }
        let returns = matches!(arms, [(_, Body::Value(_, Sink::Return)), ..]);
        let chain = !returns;
        let mut open = false;
        let rest = takes_the_rest(lir, arms.iter().map(|(pat, _)| *pat));
        for (i, (pat, body)) in arms.iter().enumerate() {
            self.locals.push();
            let mut matched = self.pattern(subject, of, pat);
            if rest == Some(i) {
                matched.tests.clear();
            }
            let always = matched.tests.is_empty();
            if always && open && matches!(body, Body::Block(b) if b.stmts.is_empty()) {
                self.locals.pop();
                self.line("}");
                return;
            }
            let test = all_of(std::mem::take(&mut matched.tests)).s;
            let before = self.known.clone();
            self.assume_pattern(subject, pat, true);
            match (always, open) {
                (false, false) => self.line(format!("if ({test}) {{")),
                (false, true) => self.line(format!("}} else if ({test}) {{")),
                (true, true) => self.line("} else {"),
                (true, false) => {}
            }
            open |= !always;
            self.run_arm(&matched, *body);
            self.known = before;
            self.assume_pattern(subject, pat, false);
            if open && !chain {
                self.line("}");
                open = false;
            }
            if always && !open {
                self.locals.merge();
            } else {
                self.locals.pop();
            }
            if always {
                if open {
                    self.line("}");
                }
                return;
            }
        }
        let none = format!("{}{}", if returns { "return " } else { "" }, self.runtime("noMatch", &[]).s);
        if open {
            self.line(format!("}} else {{\n{none};\n}}"));
        } else {
            self.line(format!("{none};"));
        }
    }
}

/// `subject` and `next` of `subject.next`; nothing of what is read in another way.
fn field_of(text: &str) -> Option<(&str, &str)> {
    let is_name = |s: &str| s.chars().all(|c| c.is_alphanumeric() || "_$".contains(c));
    text.rsplit_once('.').filter(|(of, field)| of.split('.').all(is_name) && is_name(field))
}

/// What a pattern asks of a value.
enum Asks<'p> {
    /// To be this one of so many: a variant of a sum, by its number, or a `Bool`.
    One {
        which: u32,
        of: usize,
        variant: Option<&'p str>,
    },
    Nothing,
    /// Anything else, or more than one thing.
    More,
}

fn asks<'p>(lir: &'p Lir, pat: &Pat) -> Asks<'p> {
    let mut tests = pat.steps.iter().filter(|s| !matches!(s, PatStep::Bind { .. }));
    match (tests.next(), tests.next()) {
        (None, _) => Asks::Nothing,
        (Some(PatStep::Tag { path, ty, tag }), None) if path.is_empty() => match &lir.ty(*ty).def {
            TypeDef::Sum { variants } => {
                let variant = Some(super::expr::variant_name(lir, *ty, *tag));
                Asks::One { which: *tag, of: variants.len(), variant }
            }
            _ => Asks::More,
        },
        (Some(PatStep::Equals { path, value }), None) if path.is_empty() => match value.kind {
            ExprKind::Bool(b) => Asks::One { which: u32::from(b), of: 2, variant: None },
            _ => Asks::More,
        },
        _ => Asks::More,
    }
}

/// The arm that needs no test: those before it take every value of each other variant, and it takes any of the last.
pub(super) fn takes_the_rest<'p>(lir: &Lir, arms: impl Iterator<Item = &'p Pat>) -> Option<usize> {
    let mut taken = BTreeSet::new();
    for (i, pat) in arms.enumerate() {
        if let Asks::One { which, of, .. } = asks(lir, pat) {
            taken.insert(which);
            if i > 0 && taken.len() == of {
                return Some(i);
            }
        }
    }
    None
}

/// The least cases of a `switch`: two are an `if` and what is left.
const CASES: usize = 3;

/// What stands behind `case` for each arm, none for `default`, where a `switch` says what the arms do: each asks for a
/// variant of its own, the last maybe for nothing, and the linter sees where each ends.
fn cases<'p>(lir: &'p Lir, arms: &[(&Pat, Body<'_>)]) -> Option<Vec<Option<&'p str>>> {
    let mut taken = BTreeSet::new();
    let mut out = Vec::with_capacity(arms.len());
    for (i, (pat, body)) in arms.iter().enumerate() {
        let is_last = i + 1 == arms.len();
        let case = match asks(lir, pat) {
            Asks::One { which, of, variant: Some(variant) }
                if taken.insert(which) && (!is_last || taken.len() == of) =>
            {
                Some(variant)
            }
            Asks::Nothing if is_last => None,
            _ => return None,
        };
        body.goes_on()?;
        if !is_last && body.returned().is_some_and(|e| ends_in_switch(lir, e)) {
            return None;
        }
        out.push(case);
    }
    (taken.len() >= CASES).then_some(out)
}

/// Whether a `switch` comes last where the rest of a function gives `e`: the linter does not see that it takes every
/// variant, and so that nothing comes after it.
fn ends_in_switch(lir: &Lir, e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Match { arms, .. } => {
            let bodies: Vec<_> = arms.iter().map(|a| (&a.pat, Body::Value(&a.value, Sink::Return))).collect();
            cases(lir, &bodies).is_some() || arms.last().is_some_and(|a| ends_in_switch(lir, &a.value))
        }
        ExprKind::If { els, .. } => ends_in_switch(lir, els),
        ExprKind::Block(b) => returned(b).is_some_and(|e| ends_in_switch(lir, e)),
        _ => false,
    }
}

/// What the last statement of a block returns.
fn returned(b: &Block) -> Option<&Expr> {
    match b.stmts.last().map(|s| &s.kind) {
        Some(StmtKind::Return(e)) => e.as_ref(),
        _ => None,
    }
}

/// The type of what a step leads to from a value of the type `of`. An argument and the reply of a traced call and the data
/// of a failure have none of their own.
pub(super) fn part(lir: &Lir, of: &LTy, step: &PathStep) -> Option<LTy> {
    let field = |ty: TypeId, tag: u32, index: u32| {
        let fields = match &lir.ty(ty).def {
            TypeDef::Record { fields } => fields,
            TypeDef::Sum { variants } => &variants.get(tag as usize)?.fields,
            TypeDef::Alias { .. } | TypeDef::RuleSet { .. } | TypeDef::Template => return None,
        };
        fields.get(index as usize).map(|f| f.ty.clone())
    };
    match (step, of) {
        (PathStep::VariantField { tag: 0, .. }, LTy::Option(of) | LTy::Outcome(of)) => Some(LTy::clone(of)),
        (PathStep::VariantField { tag: 0, .. }, LTy::Reply(_)) => None,
        (PathStep::VariantField { .. }, LTy::Outcome(_) | LTy::Reply(_)) => Some(LTy::Failure),
        (PathStep::VariantField { ty, tag, index }, _) => field(*ty, *tag, *index),
        (PathStep::Field { ty, index }, _) => field(*ty, 0, *index),
        (PathStep::TupleItem(i), LTy::Tuple(items)) => items.get(*i as usize).cloned(),
        (PathStep::TupleItem(_) | PathStep::EventArg { .. } | PathStep::ErrorData(_), _) => None,
    }
}

/// Whether an arm that can be reached tests the subject, or binds something its value reads.
pub(super) fn reads_subject(arms: &[Arm]) -> bool {
    arms.first().is_none_or(|arm| tests_or_binds(&arm.pat, Body::Value(&arm.value, Sink::Discard)))
}

/// As [`reads_subject`], of the arms of a statement.
pub(super) fn blocks_read_subject(arms: &[StmtArm]) -> bool {
    arms.first().is_none_or(|arm| tests_or_binds(&arm.pat, Body::Block(&arm.body)))
}

fn tests_or_binds(pat: &Pat, body: Body<'_>) -> bool {
    pat.steps.iter().any(|s| match s {
        PatStep::Bind { name, .. } => body.reads(name),
        _ => true,
    })
}
