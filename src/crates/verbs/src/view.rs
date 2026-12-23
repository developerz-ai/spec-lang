//! `view`: reading a program. It runs none of it (`docs/idea/07-agent-loop.md`, "The verbs").

use crate::Loaded;
use crate::called;
use crate::checks::{self, Check};
use crate::edit::written;
use crate::listing::{self, listing};
use crate::reply::{Diagnostics, Reply};
use spec_lang_ident::Handle;
use spec_lang_ir::refs::decl_refs;
use spec_lang_ir::{DeclRef, Foreign, Program};
use spec_lang_view::{Inputs, diagram, pseudo};
use spec_lang_wire::{Json, Object};
use std::collections::{BTreeMap, BTreeSet};

pub use crate::listing::Listed;
pub use spec_lang_view::{DiagramKind, Format};

/// What somebody wants to see.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Question {
    /// What there is.
    All,
    /// One declaration, by its name or the end of it; what a module declares, when only a module is called so.
    Decl(String),
    Pseudo {
        module: Option<String>,
    },
    Diagram {
        kind: DiagramKind,
        format: Format,
        subject: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    Card(Card),
    /// Declarations, a line each.
    Listing(Vec<Listed>),
    /// The program in another notation.
    Text(String),
}

/// One declaration: what it says, what it leans on, what leans on it, what checks it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub decl: String,
    /// The word it is declared with: `rule`, or a kind of a library.
    pub kind: String,
    pub is_pub: bool,
    /// `todo/board.slg:47:10`.
    pub at: String,
    /// Of the source to the letter, `w:41f0...`: what an edit of it is based on.
    pub handle: Handle,
    pub why: Option<String>,
    pub source: String,
    /// The body is another language's, `c "raylib#X"`.
    pub foreign: Option<String>,
    pub names: Vec<String>,
    pub named_by: Vec<String>,
    /// Every check that reaches it, through whatever it names.
    pub checks: Vec<Check>,
    /// How many checks the program has.
    pub of: usize,
}

/// The answer, or why the program has none.
pub fn answer(loaded: &Loaded, question: &Question) -> Result<Answer, String> {
    let p = &loaded.program;
    match question {
        Question::All => Ok(Answer::Listing(listing(p, None).unwrap_or_default())),
        Question::Decl(name) => match card(p, name) {
            Ok(card) => Ok(Answer::Card(card)),
            Err(why) => listing(p, Some(name)).map(Answer::Listing).ok_or(why),
        },
        Question::Pseudo { module } => pseudo(p, module.as_deref()).map(Answer::Text).map_err(|e| e.to_string()),
        Question::Diagram { kind, format, subject } => {
            let drawn = diagram(p, *kind, subject.as_deref(), *format, Inputs::default());
            drawn.map(Answer::Text).map_err(|e| e.to_string())
        }
    }
}

impl Answer {
    pub fn reply(&self, loaded: &Loaded) -> Reply {
        let result = match self {
            Answer::Card(card) => card.json(),
            Answer::Listing(all) => Object::new().set("decls", listing::json(all)),
            Answer::Text(text) => Object::new().set("text", text),
        };
        Reply::about(loaded, "view", true, result, Diagnostics::default())
    }
}

impl Card {
    fn json(&self) -> Object {
        let check =
            |c: &Check| Object::new().set("check", &c.name).set("kind", c.kind.as_str()).set_opt("row", c.row.as_ref());
        Object::new()
            .set("decl", &self.decl)
            .set("kind", &self.kind)
            .set("pub", self.is_pub)
            .set("at", &self.at)
            .set("handle", self.handle.to_string())
            .set_opt("why", self.why.as_ref())
            .set("source", &self.source)
            .set_opt("foreign", self.foreign.as_ref())
            .set("names", &self.names)
            .set("namedBy", &self.named_by)
            .set("checks", self.checks.iter().map(check).collect::<Json>())
    }
}

/// The card of the declaration `name`; the error says that it is not one.
pub fn card(p: &Program, name: &str) -> Result<Card, String> {
    let d = called::decl(p, name)?;
    let info = p.info(d);
    let called = |d: &DeclRef| p.qualified(p.info(*d));
    let refs = decl_refs(p);
    let reach = reaching(&refs, d);
    let plan = spec_lang_testing::plan(p);
    Ok(Card {
        decl: p.qualified(info),
        kind: p.written_kind(d).to_string(),
        is_pub: info.is_pub,
        at: p.location(info.span).to_string(),
        handle: written(p.snippet(info.span)),
        why: info.why.clone(),
        source: p.snippet(info.span).to_string(),
        foreign: foreign_of(p, d).map(|f| format!("{} \"{}\"", f.lang, f.symbol)),
        names: refs.get(&d).into_iter().flatten().map(called).collect(),
        named_by: refs.iter().filter(|(_, to)| to.contains(&d)).map(|(from, _)| called(from)).collect(),
        checks: plan.iter().filter(|x| reach.contains(x)).flat_map(|x| checks::of(p, *x)).collect(),
        of: plan.iter().map(|x| checks::of(p, *x).len()).sum(),
    })
}

/// Every declaration that reaches `target` through what it names, itself included.
fn reaching(refs: &BTreeMap<DeclRef, BTreeSet<DeclRef>>, target: DeclRef) -> BTreeSet<DeclRef> {
    let mut found = BTreeSet::from([target]);
    let mut changed = true;
    while changed {
        changed = false;
        for (from, to) in refs {
            if !found.contains(from) && to.iter().any(|t| found.contains(t)) {
                found.insert(*from);
                changed = true;
            }
        }
    }
    found
}

fn foreign_of(p: &Program, d: DeclRef) -> Option<&Foreign> {
    match d {
        DeclRef::Fn(f) => p.func(f).body.foreign(),
        DeclRef::Rule(r) => p.rule(r).body.foreign(),
        _ => None,
    }
}
