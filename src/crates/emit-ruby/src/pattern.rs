//! `match` and `.is(...)`: a compiled pattern's tests become one Ruby condition, its bindings assignments.

use crate::code::{self, ATOM};
use crate::expr::repeatable;
use crate::gen_::{Fx, R};
use crate::stmt::assign;
use spec_lang_emit::Text;
use spec_lang_lir::node::*;
use spec_lang_lir::{LTy, TypeDef, walk};
use std::collections::BTreeSet;

/// One arm as Ruby: the condition (none: it always matches), then what to bind.
struct Tests {
    cond: Option<String>,
    binds: Vec<String>,
}

impl Fx<'_> {
    /// The value at `path` of the scrutinee.
    pub(crate) fn access(&self, subject: &str, path: &[PathStep]) -> String {
        let mut out = subject.to_string();
        for step in path {
            match step {
                PathStep::VariantField { ty, tag, index } => {
                    out.push_str(&format!(".{}", self.member(*ty, Some(*tag), *index)));
                }
                PathStep::Field { ty, index } => out.push_str(&format!(".{}", self.member(*ty, None, *index))),
                PathStep::ErrorData(index) => out.push_str(&format!(".data[{index}]")),
                PathStep::TupleItem(i) => out.push_str(&format!("[{i}]")),
                PathStep::EventArg { index, .. } => out.push_str(&format!(".args[{index}]")),
            }
        }
        out
    }

    /// Whether the variant is one value (no fields) or a class of values.
    fn variant_is_class(&self, ty: spec_lang_ir::TypeId, tag: u32) -> bool {
        let lir = self.g.lir;
        if ty == lir.option_type {
            return tag == spec_lang_ir::SOME_TAG;
        }
        if ty == lir.result_type {
            return true;
        }
        match &lir.ty(ty).def {
            TypeDef::Sum { variants } => variants.get(tag as usize).is_some_and(|v| !v.fields.is_empty()),
            _ => false,
        }
    }

    fn tag_test(&self, value: &str, ty: spec_lang_ir::TypeId, tag: u32) -> String {
        let variant = self.variant_ref(ty, tag);
        if self.variant_is_class(ty, tag) {
            format!("{value}.is_a?({variant})")
        } else {
            format!("{value} == {variant}")
        }
    }

    /// The steps of a pattern against `subject`. The bindings that `read` names, and those the pattern compares with,
    /// are made in the current scope.
    fn tests(&mut self, pat: &Pat, subject: &str, read: &BTreeSet<String>) -> R<Tests> {
        let bound: Vec<&str> = pat
            .steps
            .iter()
            .filter_map(|s| if let PatStep::Bind { name, .. } = s { Some(name.as_str()) } else { None })
            .collect();
        // A value compared against may name an earlier binding of the same pattern: then they bind on the way.
        let mut compared = BTreeSet::new();
        for step in &pat.steps {
            if let PatStep::Equals { value, .. } = step {
                compared.extend(walk::locals(value).read.into_iter().filter(|n| bound.contains(&n.as_str())));
            }
        }
        let entangled = !compared.is_empty();
        let mut conds = Vec::new();
        let mut binds = Vec::new();
        for step in &pat.steps {
            match step {
                PatStep::Tag { path, ty, tag } => conds.push(self.tag_test(&self.access(subject, path), *ty, *tag)),
                PatStep::Event { path, rule } => {
                    let name = code::string(&self.g.lir.rule(*rule).info.qualified);
                    conds.push(format!("{}.call_of?({name})", self.access(subject, path)));
                }
                PatStep::Equals { path, value } => {
                    let v = self.expr(value)?;
                    conds.push(format!("{} == {}", self.access(subject, path), v.at(code::CMP)));
                }
                PatStep::Error { path, name } => {
                    conds.push(format!("{}.name == {}", self.access(subject, path), code::string(name)));
                }
                PatStep::Within { path, lo, hi, inclusive, by } => {
                    let range = self.range(lo, hi, *inclusive)?;
                    let item = Text::atom(self.access(subject, path));
                    conds.push(self.prim_of(*by, vec![range, item], false)?.at(code::AND));
                }
                PatStep::Never => conds.push("false".into()),
                PatStep::Bind { name, .. } if !compared.contains(name) && !read.contains(name) => {}
                PatStep::Bind { name, path, .. } => {
                    let at = self.access(subject, path);
                    let ruby = self.bind(name, false, true);
                    if entangled {
                        conds.push(format!("({ruby} = {at}; true)"));
                    } else {
                        binds.push(assign(&ruby, &at));
                    }
                }
            }
        }
        Ok(Tests { cond: if conds.is_empty() { None } else { Some(conds.join(" && ")) }, binds })
    }

    /// `x.is(pattern)`.
    pub(crate) fn is(&mut self, value: &Expr, pat: &Pat) -> R<Text> {
        let v = self.expr(value)?;
        let once = pat.steps.len() <= 1 || matches!(value.kind, ExprKind::Local(_));
        let subject = if once { v.at(ATOM) } else { self.fresh("subject") };
        let tests = self.scoped(|fx| fx.tests(pat, &subject, &BTreeSet::new()))?;
        let Some(cond) = tests.cond else {
            // Whatever the value is, it is evaluated: it may end first.
            return Ok(Text::atom(if repeatable(value) { "true".into() } else { format!("(_ = {}; true)", v.s) }));
        };
        Ok(match (once, pat.steps.len()) {
            (true, 1) => Text::new(cond.clone(), if cond.contains(" == ") { code::EQ } else { ATOM }),
            (true, _) => Text::new(cond, code::AND),
            (false, _) => Text::atom(format!("({subject} = {}; {cond})", v.s)),
        })
    }

    /// The `when` of an arm when the whole `match` can be a `case`: one test of the scrutinee itself against a
    /// variant or a literal (`None`: the arm always matches).
    fn when_of(&self, pat: &Pat) -> Option<Option<String>> {
        let mut tests = pat.steps.iter().filter(|s| !matches!(s, PatStep::Bind { .. }));
        let when = match (tests.next(), tests.next()) {
            (None, _) => None,
            (Some(PatStep::Tag { path, ty, tag }), None) if path.is_empty() => Some(self.variant_ref(*ty, *tag)),
            (Some(PatStep::Equals { path, value }), None) if path.is_empty() => match &value.kind {
                ExprKind::Int(n) => Some(n.to_string()),
                ExprKind::Text(t) => Some(code::string(t)),
                ExprKind::Bool(b) => Some(b.to_string()),
                ExprKind::Variant { ty, tag } => Some(self.variant_ref(*ty, *tag)),
                _ => return None,
            },
            _ => return None,
        };
        Some(when)
    }

    /// Whether the arms name every variant of the scrutinee's sum, each by one test.
    fn exhaustive(&self, scrutinee: &Expr, pats: &[&Pat]) -> bool {
        let count = match &scrutinee.ty {
            LTy::Option(_) | LTy::Outcome(_) => 2,
            LTy::Named(t) => match &self.g.lir.ty(*t).def {
                TypeDef::Sum { variants } => variants.len(),
                _ => return false,
            },
            _ => return false,
        };
        let mut tags: Vec<u32> = pats
            .iter()
            .filter_map(|p| match p.steps.iter().find(|s| !matches!(s, PatStep::Bind { .. })) {
                Some(PatStep::Tag { path, tag, .. }) if path.is_empty() => Some(*tag),
                _ => None,
            })
            .collect();
        tags.sort_unstable();
        tags.dedup();
        tags.len() == count
    }

    /// A `match`: the first arm whose pattern matches. `value` asks for the arm's value.
    pub(crate) fn match_lines(&mut self, scrutinee: &Expr, arms: &[Arm], value: bool) -> R<Vec<String>> {
        let pats: Vec<&Pat> = arms.iter().map(|a| &a.pat).collect();
        self.arms(
            scrutinee,
            &pats,
            |i| walk::locals(&arms[i].value).read,
            |fx, i| {
                let mut body = if value { fx.value_lines(&arms[i].value)? } else { fx.effect_lines(&arms[i].value)? };
                if value && body.is_empty() {
                    body.push("nil".into());
                }
                Ok(body)
            },
        )
    }

    /// A `match` whose arms are statements.
    pub(crate) fn match_stmts(&mut self, scrutinee: &Expr, arms: &[StmtArm]) -> R<Vec<String>> {
        let pats: Vec<&Pat> = arms.iter().map(|a| &a.pat).collect();
        self.arms(scrutinee, &pats, |i| walk::locals(&arms[i].body.stmts[..]).read, |fx, i| fx.stmts(&arms[i].body))
    }

    /// The arms of a `match` in order. `read` gives the names that arm `i` reads, `body` its lines.
    fn arms(
        &mut self,
        scrutinee: &Expr,
        pats: &[&Pat],
        read: impl Fn(usize) -> BTreeSet<String>,
        body: impl Fn(&mut Self, usize) -> R<Vec<String>>,
    ) -> R<Vec<String>> {
        let (subject, held) = match &scrutinee.kind {
            ExprKind::Local(n) => (self.lookup(n, scrutinee.span)?, None),
            _ => {
                let v = self.expr(scrutinee)?.s;
                (self.fresh("subject"), Some(v))
            }
        };
        let whens: Option<Vec<Option<String>>> = pats.iter().map(|p| self.when_of(p)).collect();
        let none = format!(
            "Spec.stop!(\"E-RUNTIME\", \"no arm matches #{{Spec.said({})}}\")",
            self.show(subject.clone(), &scrutinee.ty)
        );
        let mut branches: Vec<(Option<String>, Vec<String>)> = Vec::new();
        let (mut looked_at, mut closed) = (false, false);
        for (i, pat) in pats.iter().enumerate() {
            let (cond, body) = self.scoped(|fx| {
                let t = fx.tests(pat, &subject, &read(i))?;
                looked_at |= t.cond.is_some() || !t.binds.is_empty();
                let mut lines = t.binds;
                lines.extend(body(fx, i)?);
                Ok((t.cond, lines))
            })?;
            let cond = match &whens {
                Some(w) => w.get(i).cloned().flatten(),
                None => cond,
            };
            let always = cond.is_none();
            // Statements may do nothing for the rest: then there is no `else`.
            if always && body.is_empty() && !branches.is_empty() {
                closed = true;
                break;
            }
            branches.push((cond, body));
            if always {
                break; // later arms are never reached
            }
        }
        closed |= branches.last().is_some_and(|(c, _)| c.is_none()) || self.exhaustive(scrutinee, pats);
        if !closed {
            branches.push((None, vec![none]));
        }
        // A scrutinee no arm looks at is evaluated all the same: it may end first. Of a local that says that it is read.
        let mut lines: Vec<String> = match &held {
            Some(v) => vec![assign(if looked_at { &subject } else { "_" }, v)],
            None if looked_at => Vec::new(),
            None => vec![assign("_", &subject)],
        };
        if let [(None, body)] = branches.as_slice() {
            lines.extend(body.iter().cloned());
            return Ok(lines);
        }
        lines.push(if whens.is_some() { case_text(&subject, &branches) } else { chain_text(&branches) });
        Ok(lines)
    }
}

fn case_text(subject: &str, branches: &[(Option<String>, Vec<String>)]) -> String {
    let short = branches.iter().all(|(c, b)| {
        b.len() == 1 && !b[0].contains('\n') && c.as_ref().map_or(0, String::len) + b[0].len() + 11 <= code::WIDTH
    });
    let mut out = format!("case {subject}");
    for (cond, body) in branches {
        match (cond, short) {
            (Some(c), true) => out.push_str(&format!("\nwhen {c} then {}", body[0])),
            (Some(c), false) => out.push_str(&format!("\nwhen {c}\n{}", code::indent_lines(body))),
            (None, true) => out.push_str(&format!("\nelse {}", body[0])),
            (None, false) => out.push_str(&format!("\nelse\n{}", code::indent_lines(body))),
        }
    }
    out.push_str("\nend");
    out
}

fn chain_text(branches: &[(Option<String>, Vec<String>)]) -> String {
    let Some(((first, body), rest)) = branches.split_first() else { return "nil".into() };
    let mut out = format!("if {}\n{}", first.as_deref().unwrap_or("true"), code::indent_lines(body));
    for (cond, body) in rest {
        match cond {
            Some(c) => out.push_str(&format!("\nelsif {c}\n{}", code::indent_lines(body))),
            None => out.push_str(&format!("\nelse\n{}", code::indent_lines(body))),
        }
    }
    out.push_str("\nend");
    out
}
