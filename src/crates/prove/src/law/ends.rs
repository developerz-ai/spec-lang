//! Whether every call of some rules ends in a step. A run that is stopped, by a broken promise, a `?hole` or a loop
//! without end, makes none, so nothing that is shown of steps is shown of it; `test` is red there, or blocked.

use super::Lack;
use super::aside::at;
use crate::claim::Kind;
use crate::draw::Decl;
use crate::run::{self, Level, Options, Report, Ruling};
use crate::unasked::{self, Unasked};
use crate::words;
use spec_lang_ir::{Program, RuleId};
use spec_lang_lir::facts::{Callee, Facts};
use spec_lang_lir::node::StmtKind;
use spec_lang_lir::{Body, Lir, walk};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Ends<'a> {
    prog: &'a Program,
    lir: &'a Lir,
    facts: &'a Facts,
    options: Options,
    /// What callers owe that nobody rules on.
    unasked: Vec<Unasked>,
    /// Of each declaration that was looked at the first promise that is not proven.
    open: BTreeMap<Decl, Option<Lack>>,
}

impl<'a> Ends<'a> {
    /// `known`: the declarations that were ruled on before. The others are when they are needed.
    pub fn new(prog: &'a Program, lir: &'a Lir, facts: &'a Facts, known: &[Report], options: Options) -> Self {
        let open = known.iter().map(|r| (r.decl, promise_open(prog, lir, r))).collect();
        Ends { prog, lir, facts, options, unasked: unasked::all(prog, lir, facts), open }
    }

    /// Why a call of one of these may end in no step; `None` when each ends in one.
    pub fn not_shown(&mut self, rules: &BTreeSet<RuleId>) -> Option<Lack> {
        for &r in rules {
            if self.facts.callee(Callee::Rule(r)).blocks {
                return Some(Lack {
                    why: format!("one of `{}` can come to a `?hole` or a `foreign` body", self.name(Decl::Rule(r))),
                    helps: "a hole can be filled; what a `foreign` body does nobody can prove".into(),
                });
            }
        }
        for owes in &self.unasked {
            if let Some(&r) = rules.iter().find(|r| unasked::comes_to(self.facts, **r, owes.by)) {
                let (r, of) = (self.name(Decl::Rule(r)), self.name(owes.of));
                let why =
                    format!("one of `{r}` may be stopped: nobody rules on what `{of}` is owed, {}", owes.piece.says());
                return Some(Lack { why, helps: "nobody can prove that today: who calls there has no report".into() });
            }
        }
        let calls = rules.iter().filter(|r| self.facts.callee(Callee::Rule(**r)).stops);
        let calls = calls.flat_map(|&r| {
            let own = Callee::Rule(r);
            self.facts.callee(own).calls.iter().copied().chain([own]).map(move |c| (c, r))
        });
        // Each with the first of the rules that comes to it.
        let mut decls: BTreeMap<Decl, RuleId> = BTreeMap::new();
        for (c, r) in calls {
            let d = match c {
                // What is ruled of a `fn` is ruled of its copies too.
                Callee::Fn(f) => Decl::Fn(f).origin(self.lir),
                Callee::Rule(r) => Decl::Rule(r),
                // A constant is there before any call, and a claim that is stopped is one that does not hold.
                Callee::Const(_) | Callee::Claim(_) => continue,
            };
            decls.entry(d).or_insert(r);
        }
        if let Some((&d, &r)) = decls.iter().find(|(d, _)| self.may_go_on(**d)) {
            let (by, name) = (self.name(Decl::Rule(r)), self.name(d));
            return Some(Lack {
                why: format!("nothing shows that each call of `{by}` ends: `{name}` calls itself or has a `while`"),
                helps: "a `for` over a list or a range ends by itself; of anything else nobody can show it today"
                    .into(),
            });
        }
        // What such a rule does the first time is looked at in the rule itself, and what one asks that is called for somebody
        // in whoever calls it.
        let is_a_part = |r: RuleId| self.lir.rule(r).first_of.is_some() || self.lir.rule(r).on_behalf.is_some();
        decls.retain(|d, _| !matches!(d, Decl::Rule(r) if is_a_part(*r)));
        let new: Vec<Decl> = decls.keys().filter(|d| !self.open.contains_key(d)).copied().collect();
        if !new.is_empty() {
            match run::prove(self.prog, self.lir, &new, self.options) {
                Ok(reports) => {
                    let all = reports.iter().map(|r| (r.decl, promise_open(self.prog, self.lir, r)));
                    self.open.extend(all.collect::<Vec<_>>());
                }
                Err(d) => return Some(Lack { why: d.message.to_string(), helps: String::new() }),
            }
        }
        let (r, open) = decls.iter().find_map(|(d, r)| Some((*r, self.open.get(d).cloned().flatten()?)))?;
        Some(Lack { why: format!("one of `{}` may be stopped: {}", self.name(Decl::Rule(r)), open.why), ..open })
    }

    fn name(&self, d: Decl) -> &'a str {
        words::whole_name(d.info(self.lir))
    }

    /// It calls itself, or it has a loop that its condition ends.
    fn may_go_on(&self, d: Decl) -> bool {
        let callee = match d {
            Decl::Fn(f) => Callee::Fn(f),
            Decl::Rule(r) => Callee::Rule(r),
        };
        let mut loops = false;
        if let Body::Expr(e) = d.body(self.lir) {
            walk::stmts(e, &mut |s| loops = loops || matches!(s.kind, StmtKind::While { .. }));
        }
        loops || self.facts.is_recursive(callee)
    }
}

/// What may stop a run of the declaration: a promise that is not proven, or a piece that nobody looked into.
fn promise_open(prog: &Program, lir: &Lir, r: &Report) -> Option<Lack> {
    // What the LIR made stands nowhere in the text: what it was made for does.
    let made_for = words::made_for(lir, r.decl.info(lir));
    let within = match made_for {
        Some((kind, of)) => at(prog, &format!("what the compiler makes for the {kind} `{}`", of.qualified), of.span),
        None => format!("`{}`", words::whole_name(r.decl.info(lir))),
    };
    if !(r.audit.wrong.is_empty() && r.unsound.is_empty() && r.refused.is_empty()) {
        let helps = "that is a mistake of spec-lang, and says nothing of the program".into();
        return Some(Lack { why: format!("the terms of {within} are not what it does"), helps });
    }
    if let Some(piece) = r.not_seen.first() {
        let what = piece.span.filter(|_| made_for.is_none()).map_or(piece.says(), |span| at(prog, &piece.says(), span));
        return Some(Lack { why: format!("in {within} nobody looks into {what}"), helps: piece.helps().into() });
    }
    let is_open = |c: &&Ruling| c.kind.stops_a_call() && !matches!(c.level, Level::Proven { .. });
    let c = r.claims.iter().find(is_open)?;
    let because = match &c.level {
        Level::Unknown { why, .. } => format!(": {why}"),
        Level::Refuted(k) => format!(": {} breaks it", k.call),
        Level::Proven { .. } => String::new(),
    };
    Some(if made_for.is_some() {
        let asks = match (made_for, c.kind) {
            (Some(("flow", _)), Kind::Arm) => "that the `match` over its states has an arm for each",
            (_, kind) => kind.asks(),
        };
        let helps = "nobody can prove that today: no run is drawn of what the compiler makes".into();
        Lack { why: format!("in {within} it stays open {asks}{because}"), helps }
    } else {
        let asks = at(prog, c.kind.asks(), c.span);
        let of = r.decl.info(lir).module;
        let is_of_a_library = prog.modules.iter().any(|m| m.id == of && m.library.is_some());
        let helps = if is_of_a_library {
            "nobody can prove that from here: it stands in a library".into()
        } else {
            format!("prove that first: `spec-lang prove {}` has it alone", r.name)
        };
        Lack { why: format!("in {within} it is not proven {asks}{because}"), helps }
    })
}
