//! Patterns: the tests a value must pass, in order, and what each name in the pattern reads; the arms of a `match` as
//! statements.

use super::{Code, Sink, all_of, prec};
use crate::names::string_literal;
use spec_lang_emit::Text;
use spec_lang_lir::node::{Arm, Pat, PatStep, PathStep};
use spec_lang_lir::pending::UNPRINTED;
use spec_lang_lir::{Prim, walk};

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

impl Code<'_, '_, '_> {
    /// The pattern on `subject`, a text that can be read more than once. What it binds is in scope from here on, read
    /// from the subject.
    pub(super) fn pattern(&mut self, subject: &str, pat: &Pat) -> Matched {
        let mut out = Matched { tests: Vec::new(), bindings: Vec::new() };
        for step in &pat.steps {
            match step {
                PatStep::Tag { path, ty, tag } => {
                    let name = super::expr::variant_name(self.out.plan.lir, *ty, *tag);
                    let test = format!("{}.kind === {}", self.path(subject, path), string_literal(name));
                    out.tests.push(Text::new(test, prec::EQ));
                }
                PatStep::Event { path, rule } => {
                    let id = string_literal(&self.out.plan.lir.rule(*rule).info.qualified);
                    out.tests.push(Text::new(format!("{}.rule.id === {id}", self.path(subject, path)), prec::EQ));
                }
                PatStep::Equals { path, value } => {
                    let at = Text::new(self.path(subject, path), prec::CALL);
                    let value_text = self.expr(value);
                    out.tests.push(self.equal(Prim::Eq, [at, value_text], [None, Some(value)], &value.ty));
                }
                PatStep::Error { .. } | PatStep::Within { .. } => out.tests.push(Text::atom(UNPRINTED)),
                PatStep::Never => out.tests.push(Text::atom("false")),
                PatStep::Bind { name, path, ty } => {
                    let at = self.path(subject, path);
                    // A traced call's arguments have no type of their own.
                    let is_argument = path.iter().any(|s| matches!(s, PathStep::EventArg { .. }));
                    let value = if is_argument { format!("({at} as {})", self.out.type_text(ty)) } else { at };
                    self.bind_as(name, &value, false);
                    out.bindings.push(Binding { name: name.clone(), value });
                }
            }
        }
        out
    }

    /// The part of `subject` a path leads to.
    pub(super) fn path(&self, subject: &str, path: &[PathStep]) -> String {
        path.iter().fold(subject.to_string(), |at, step| match step {
            PathStep::VariantField { ty, tag, index } => {
                format!("{at}.{}", self.out.plan.field(*ty, *tag as usize, *index as usize))
            }
            PathStep::Field { .. } | PathStep::ErrorData(_) => UNPRINTED.to_string(),
            PathStep::TupleItem(i) => format!("{at}[{i}]"),
            PathStep::EventArg { index, .. } => format!("{at}.args[{index}]"),
        })
    }

    /// The arms of a `match` as statements: each returns its value, or all are one `if` whose branches run.
    pub(super) fn match_arms(&mut self, subject: &str, arms: &[Arm], sink: Sink) {
        let chain = sink == Sink::Discard;
        let mut open = false;
        for arm in arms {
            self.locals.push();
            let matched = self.pattern(subject, &arm.pat);
            let always = matched.tests.is_empty();
            let test = all_of(matched.tests).s;
            let before = self.known.clone();
            self.assume_pattern(subject, &arm.pat, true);
            match (always, open) {
                (false, false) => self.line(format!("if ({test}) {{")),
                (false, true) => self.line(format!("}} else if ({test}) {{")),
                (true, true) => self.line("} else {"),
                (true, false) => {}
            }
            open |= !always;
            for b in matched.bindings.iter().filter(|b| walk::mentions(&arm.value, &b.name)) {
                let name = self.bind(&b.name);
                self.line(format!("const {name} = {};", b.value));
            }
            self.tail(&arm.value, sink);
            self.known = before;
            self.assume_pattern(subject, &arm.pat, false);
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
        let none = format!("{}{}", sink.returns(), self.runtime("noMatch", &[]).s);
        if open {
            self.line(format!("}} else {{\n{none};\n}}"));
        } else {
            self.line(format!("{none};"));
        }
    }
}

/// Whether an arm that can be reached tests the subject, or binds something its value reads.
pub(super) fn reads_subject(arms: &[Arm]) -> bool {
    let is_bind = |s: &PatStep| matches!(s, PatStep::Bind { .. });
    let read = |arm: &Arm| {
        arm.pat.steps.iter().any(|s| matches!(s, PatStep::Bind { name, .. } if walk::mentions(&arm.value, name)))
    };
    arms.first().is_none_or(|arm| !arm.pat.steps.iter().all(is_bind) || read(arm))
}
