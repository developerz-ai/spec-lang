//! A test as given, when and then, one line a step. It is read off the text and not run, so that a constant goes by its
//! name: `ana`, not `1`.

use super::english::{English, listed, words};
use super::{Line, Word};
use spec_lang_ir::*;
use std::collections::BTreeSet;

pub(super) struct Scene<'p> {
    english: English<'p>,
    lines: Vec<Line>,
    /// The tests that are told already: `@given` may name one twice.
    told: BTreeSet<TestId>,
    /// The rules somebody calls, in the order of the story.
    pub(super) rules: Vec<RuleId>,
    /// The step of the test's body that is being told; `None` in a parent.
    at: Option<usize>,
}

impl<'p> Scene<'p> {
    pub(super) fn of(p: &'p Program, t: TestId) -> Scene<'p> {
        let mut scene =
            Scene { english: English::of(p), lines: Vec::new(), told: BTreeSet::new(), rules: Vec::new(), at: None };
        scene.test(t, 0, true);
        scene
    }

    pub(super) fn lines(self) -> (Vec<Line>, Vec<RuleId>) {
        (self.lines, self.rules)
    }

    fn say(&mut self, depth: usize, word: Word, text: String) {
        self.lines.push(Line { depth, word, text, step: self.at });
    }

    fn test(&mut self, t: TestId, depth: usize, own: bool) {
        self.told.insert(t);
        let p = self.english.p;
        let test = p.test(t);
        for g in &test.given {
            match g {
                Given::Test { test, .. } => {
                    self.say(depth, Word::Given, format!("what \"{}\" ends with", words(&p.test(*test).info.name)));
                    if !self.told.contains(test) {
                        self.test(*test, depth + 1, false);
                    }
                }
                Given::Place { place, value, .. } => self.place(depth, place, value),
                Given::Do { call, .. } => {
                    let text = self.outside(call);
                    self.say(depth, Word::Given, text);
                }
                Given::Install { span, .. } => {
                    self.say(depth, Word::Given, format!("`{}`", one_line(p.snippet(*span))))
                }
            }
        }
        for (i, s) in test.body.stmts.iter().enumerate() {
            self.at = own.then_some(i);
            self.stmt(depth, s);
        }
        self.at = None;
    }

    /// `orders -> Map(1 -> ..)`: a line for each entry.
    fn place(&mut self, depth: usize, place: &Place, value: &Expr) {
        let e = self.english;
        if let (PlaceRoot::State(s), [], ExprKind::MapOf(entries)) = (&place.root, &place.path[..], &value.kind)
            && !entries.is_empty()
        {
            for (k, v) in entries {
                self.say(depth, Word::Given, e.is(&e.entry(*s, &e.expr(k)), v));
            }
            return;
        }
        let name = match (&place.root, &place.path[..]) {
            (PlaceRoot::State(s), []) => words(&e.p.state(*s).info.name),
            (PlaceRoot::State(s), [PlaceStep::Index(key)]) => e.entry(*s, &e.expr(key)),
            _ => format!("`{}`", one_line(e.p.snippet(place.span))),
        };
        self.say(depth, Word::Given, e.is(&name, value));
    }

    /// What a test does to the world outside: `clock.advance(6d)`.
    fn outside(&self, call: &Expr) -> String {
        let e = self.english;
        if let ExprKind::Call { callee: Callee::Effect(op), args, .. } = &call.kind {
            let given: Vec<String> = args.iter().flatten().map(|a| e.expr(a)).collect();
            let first = given.first().cloned().unwrap_or_default();
            return match e.p.effect_name(*op).as_str() {
                "clock.advance" => format!("{first} pass"),
                "clock.at" => format!("the time is {first}"),
                name => format!("{}: {}", words(name), listed(&given)),
            };
        }
        e.expr(call)
    }

    fn block(&mut self, depth: usize, b: &Block) {
        b.stmts.iter().for_each(|s| self.stmt(depth, s));
    }

    fn stmt(&mut self, depth: usize, s: &Stmt) {
        let e = self.english;
        match &s.kind {
            StmtKind::Expect { subject, expect } => match self.calls(subject) {
                Some(call) => {
                    self.say(depth, Word::When, call);
                    let gives = match expect {
                        Expect::Value(v) => match &v.kind {
                            ExprKind::Unit => "it is done".into(),
                            _ => format!("it gives {}", e.expr(v)),
                        },
                        Expect::Fail(f) => self.refusal(f),
                    };
                    self.say(depth, Word::Then, gives);
                }
                None => {
                    let text = match expect {
                        Expect::Value(v) => format!("{} is {}", e.expr(subject), e.expr(v)),
                        Expect::Fail(f) => format!("nobody can say {}: {}", e.expr(subject), words(&f.error.name)),
                    };
                    self.say(depth, Word::Then, text);
                }
            },
            StmtKind::Expr(x) => {
                let text = self.calls(x).unwrap_or_else(|| self.outside(x));
                self.say(depth, Word::When, text);
            }
            StmtKind::Let { name, value, .. } => match self.calls(value) {
                Some(call) => {
                    self.say(depth, Word::When, format!("{call}, and what it gives is called {}", words(name)))
                }
                None => self.say(depth, Word::Where, format!("{} is {}", words(name), e.expr(value))),
            },
            // What another test makes sure of is that one's story.
            StmtKind::Assert(_) if self.at.is_none() => {}
            StmtKind::Assert(x) => self.say(depth, Word::Then, e.expr(x)),
            StmtKind::Return(Some(x)) => self.say(depth, Word::Then, format!("the result is {}", e.expr(x))),
            StmtKind::Return(None) => self.say(depth, Word::Then, "that is all".into()),
            StmtKind::For { var, iter, body } => {
                self.say(depth, Word::Each, format!("{} in {}", words(var), e.expr(iter)));
                self.block(depth + 1, body);
            }
            StmtKind::If { cond, then, els } => {
                self.say(depth, Word::If, e.expr(cond));
                self.block(depth + 1, then);
                if let Some(els) = els {
                    self.say(depth, Word::If, "not".into());
                    self.block(depth + 1, els);
                }
            }
            StmtKind::Assign { .. }
            | StmtKind::Mutate { .. }
            | StmtKind::MemberCall { .. }
            | StmtKind::While { .. }
            | StmtKind::Match { .. } => {
                let text = format!("`{}`", one_line(e.p.snippet(s.span).trim_end_matches(';')));
                self.say(depth, Word::When, text);
            }
        }
    }

    /// The call of a rule in words.
    fn calls(&mut self, x: &Expr) -> Option<String> {
        let ExprKind::Call { callee: Callee::Rule(r), args, .. } = &x.kind else { return None };
        if !self.rules.contains(r) {
            self.rules.push(*r);
        }
        Some(self.english.call(*r, args))
    }

    fn refusal(&self, f: &Failure) -> String {
        let data: Vec<String> = f.args.iter().flatten().map(|a| self.english.expr(a)).collect();
        self.english.refused(&f.error.name, &data)
    }
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
