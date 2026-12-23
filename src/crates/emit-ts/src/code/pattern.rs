//! Patterns: the tests a value must pass, in order, and what each name in the pattern reads; the arms of a `match` as
//! statements.

use super::{Code, Sink, all_of, prec};
use crate::names::string_literal;
use spec_lang_emit::Text;
use spec_lang_ir::TypeId;
use spec_lang_lir::node::{Arm, Block, Expr, Pat, PatStep, PathStep, StmtArm};
use spec_lang_lir::program::TypeDef;
use spec_lang_lir::{LTy, Lir, Prim, walk};

/// A pattern on some subject.
pub(super) struct Matched {
    /// Conditions that must all hold, each read only when those before it held.
    pub tests: Vec<Text>,
    bindings: Vec<Binding>,
}

struct Binding {
    name: String,
    value: String,
}

/// What an arm does when it is the one.
#[derive(Clone, Copy)]
enum Body<'e> {
    /// It gives a value.
    Value(&'e Expr, Sink<'e>),
    /// It runs; a `return` in it is one of the whole declaration.
    Block(&'e Block),
}

impl Body<'_> {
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
                    out.bindings.push(Binding { name: name.clone(), value });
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
            let name = self.bind(&b.name);
            self.line(format!("const {name} = {};", b.value));
        }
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

    fn branches(&mut self, subject: &str, of: &LTy, arms: &[(&Pat, Body<'_>)]) {
        let returns = matches!(arms, [(_, Body::Value(_, Sink::Return)), ..]);
        let chain = !returns;
        let mut open = false;
        for (pat, body) in arms {
            self.locals.push();
            let matched = self.pattern(subject, of, pat);
            let always = matched.tests.is_empty();
            if always && open && matches!(body, Body::Block(b) if b.stmts.is_empty()) {
                self.locals.pop();
                self.line("}");
                return;
            }
            let test = all_of(matched.tests).s;
            let before = self.known.clone();
            self.assume_pattern(subject, pat, true);
            match (always, open) {
                (false, false) => self.line(format!("if ({test}) {{")),
                (false, true) => self.line(format!("}} else if ({test}) {{")),
                (true, true) => self.line("} else {"),
                (true, false) => {}
            }
            open |= !always;
            for b in matched.bindings.iter().filter(|b| body.reads(&b.name)) {
                let name = self.bind(&b.name);
                self.line(format!("const {name} = {};", b.value));
            }
            match body {
                Body::Value(e, sink) => self.tail(e, *sink),
                Body::Block(b) => self.stmts(&b.stmts),
            }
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

/// Whether there is a value that is not of the pattern, as far as its steps say.
pub(super) fn is_tested(pat: &Pat) -> bool {
    pat.steps.iter().any(|s| !matches!(s, PatStep::Bind { .. }))
}

fn tests_or_binds(pat: &Pat, body: Body<'_>) -> bool {
    pat.steps.iter().any(|s| match s {
        PatStep::Bind { name, .. } => body.reads(name),
        _ => true,
    })
}
