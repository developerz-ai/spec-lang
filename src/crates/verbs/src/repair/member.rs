//! A member that its type does not have: which one is meant is asked of the program, not of the spelling alone. Each
//! member of the type is put in its place, with the arguments as they stand; `xs.length()` is also tried as `xs.size`.
//! What does not check is out; of the rest those are offered with which the cases and tests that reach the declaration
//! pass.

use crate::test::{Trial, all};
use crate::{Loaded, Overlay, Project, Stopped};
use spec_lang_cache::Store;
use spec_lang_diag::{Alternative, Diag, Edit};
use spec_lang_ir::visit::{exprs_of, walk_expr};
use spec_lang_ir::{DeclRef, Expr, ExprKind, Program};
use spec_lang_syntax::Span;
use spec_lang_testing::{Allowance, Check, Config, Kind, Runner, Status};
use spec_lang_types::{Checked, Type, infer, members_of};
use std::path::PathBuf;

/// What the checks may take with one member, all together and each run. A member can make a loop without an end.
const ALLOWED: Allowance = Allowance { together: 1_000_000, each: 100_000 };

/// `x.word` or `x.word(...)`, where the type of `x` has no such member.
struct Unknown {
    decl: DeclRef,
    /// The word, and the expression it stands in: an error outside of that is another one.
    word: Span,
    whole: Span,
    /// The edits that could mend it, by the member: the one with the parentheses as they stand comes first.
    members: Vec<(String, Vec<Edit>)>,
}

/// How the program does with one member in the place.
enum Fate {
    /// An error in the same expression.
    Unfit,
    /// An error somewhere else: whether this one is right cannot be seen.
    Unclear,
    /// It checks with this edit: how many checks reach the declaration, and whether they pass.
    Fits { edit: Edit, reached: usize, green: bool },
}

/// A member that checks, and the edit that writes it.
type Way<'a> = (&'a str, &'a Edit);

impl Project {
    /// [`Project::check_known`] for whoever mends what it says: a member that does not exist is answered with the ones that
    /// do what the program asks for, and a word of a library with the `use` that brings it. It takes one check of the
    /// program for each member of the type, one reading for each library.
    pub fn check_and_advise(&self, edits: &Overlay, config: Config, store: &Store) -> Result<Loaded<Checked>, Stopped> {
        self.check_known(edits, store).map_err(|mut stopped| {
            super::call::advise(self, edits, &mut stopped);
            advise(self, edits, &mut stopped, config);
            super::library::advise(self, edits, &mut stopped);
            stopped
        })
    }
}

/// Only a program whose one mistake this is can be asked.
fn advise(project: &Project, edits: &Overlay, stopped: &mut Stopped, config: Config) {
    let Stopped::Checking { loaded, errors } = stopped else { return };
    let ([error], p) = (&mut errors[..], &loaded.program) else { return };
    let Some(unknown) = unknown(p, error) else { return };
    // `m.has(k)` as `k in m`: more than the word is wrong, and what is meant is known.
    let names_a_member = |e: &Edit| unknown.members.iter().any(|(_, edits)| edits.contains(e));
    if !error.edits.iter().all(names_a_member) {
        return;
    }
    let fate = |(_, edits_of): &(String, Vec<Edit>)| -> Fate {
        let mut last = Fate::Unfit;
        for edit in edits_of {
            last = fate(project, edits, p, &unknown, edit, config).unwrap_or(Fate::Unclear);
            if !matches!(last, Fate::Unfit) {
                break;
            }
        }
        last
    };
    let fates = Trial::each(&unknown.members, config.jobs, fate);
    if fates.iter().any(|f| matches!(f, Fate::Unclear)) {
        return;
    }
    let (mut fits, mut passes, mut checks) = (Vec::new(), Vec::new(), 0);
    for ((member, _), fate) in unknown.members.iter().zip(&fates) {
        let Fate::Fits { edit, reached, green } = fate else { continue };
        fits.push((member.as_str(), edit));
        passes.extend(green.then_some((member.as_str(), edit)));
        checks = checks.max(*reached);
    }
    say(error, &fits, &passes, checks);
}

fn say(error: &mut Diag, fits: &[Way<'_>], passes: &[Way<'_>], checks: usize) {
    let listed = |ways: &[Way<'_>]| ways.iter().map(|(m, _)| format!("`{m}`")).collect::<Vec<_>>().join(", ");
    let (those, pass, fail) = match checks {
        1 => ("the case or test that reaches this".to_string(), "passes", "fails"),
        n => (format!("the {n} cases and tests that reach this"), "pass", "do not all pass"),
    };
    let (offered, note) = match (fits, passes) {
        ([], _) => (fits, "no member of it fits here with these arguments".to_string()),
        _ if checks == 0 => {
            // Nothing says what is wanted, so a name that is known for this one still counts.
            let known = |(_, edit): &&Way<'_>| error.edits.iter().any(|e| edit.text.starts_with(&e.text));
            if let Some((known, edit)) = fits.iter().find(known) {
                let others: Vec<Way<'_>> = fits.iter().copied().filter(|(m, _)| m != known).collect();
                error.edits = vec![(*edit).clone()];
                if !others.is_empty() {
                    let of = listed(&others);
                    error.notes.push(format!("the types let {of} stand here too; no case or test says which"));
                }
                return;
            }
            (fits, format!("the types let {} stand here; no case or test says which", listed(fits)))
        }
        (_, []) => (passes, format!("the types let {} stand here, and with each {those} {fail}", listed(fits))),
        (_, [(one, _)]) => (passes, format!("with `{one}` {those} {pass}")),
        _ => (passes, format!("with each of {} {those} {pass}", listed(passes))),
    };
    error.notes.retain(|n| !n.starts_with("did you mean"));
    error.notes.push(note);
    error.edits = if let [(_, edit)] = offered { vec![(*edit).clone()] } else { Vec::new() };
    // What the types alone allow is said, not offered.
    if offered.len() > 1 && checks > 0 {
        let option = |(member, edit): &Way<'_>| Alternative {
            does: format!("`{member}`"),
            edits: vec![(*edit).clone()],
            is_guess: false,
        };
        error.alternatives = offered.iter().map(option).collect();
    }
}

/// The mistake that `error` tells of, if it is one of these.
fn unknown(p: &Program, error: &Diag) -> Option<Unknown> {
    let (word, decl) = (error.span?, error.decl.as_ref()?);
    let decl = p.own().find(|d| p.qualified(p.info(*d)) == *decl)?;
    let (typed, _) = infer(p);
    let mut found: Option<(Span, &Type, Other)> = None;
    for e in exprs_of(p, decl) {
        walk_expr(p, e, &mut |e| {
            if let ExprKind::Method { recv, name, .. } | ExprKind::Prop { recv, name } = &e.kind
                && is_word_of(e, recv, word)
                && *name == p.snippet(word)
            {
                let other = match &e.kind {
                    ExprKind::Method { args, .. } if args.is_empty() => Other::Bare,
                    ExprKind::Method { .. } => Other::None,
                    _ => Other::Called,
                };
                found = typed.ty(recv).map(|t| (e.span, t, other));
            }
        });
    }
    let (whole, ty, other) = found?;
    // A law that asks a world for a `fn` was told how: none of the states is meant.
    let is_called = |d: DeclRef| {
        matches!(d, DeclRef::Fn(_) | DeclRef::Rule(_))
            && p.name_in(p.info(decl).module, d).is_some_and(|name| name == p.snippet(word))
    };
    if matches!(ty, Type::World(_)) && p.own().any(is_called) {
        return None;
    }
    let members = members_of(p, ty).into_iter().map(|m| {
        let mut edits = vec![Edit { span: word, text: m.name.clone() }];
        match other {
            Other::Bare => edits.push(Edit { span: Span { hi: whole.hi, ..word }, text: m.name.clone() }),
            Other::Called => edits.push(Edit { span: word, text: format!("{}()", m.name) }),
            Other::None => {}
        }
        (m.name, edits)
    });
    let members: Vec<(String, Vec<Edit>)> = members.collect();
    let is_other = !members.is_empty() && !members.iter().any(|(m, _)| m == p.snippet(word));
    is_other.then_some(Unknown { decl, word, whole, members })
}

/// How else a member can be written that takes nothing: `xs.size()` as `xs.size`, `t.trim` as `t.trim()`.
#[derive(Clone, Copy)]
enum Other {
    None,
    Bare,
    Called,
}

fn is_word_of(e: &Expr, recv: &Expr, word: Span) -> bool {
    word.file == e.span.file && recv.span.hi < word.lo && word.hi <= e.span.hi
}

fn fate(project: &Project, edits: &Overlay, p: &Program, of: &Unknown, edit: &Edit, config: Config) -> Option<Fate> {
    let file = p.sources.get(of.word.file)?;
    let path: PathBuf = project.path_of(&file.path)?;
    let mut text = file.text.to_string();
    text.replace_range(edit.span.lo as usize..edit.span.hi as usize, &edit.text);
    let mut changed = edits.clone();
    changed.insert(path, Some(text));
    let loaded = match project.check(&changed) {
        Ok(loaded) => loaded,
        Err(stopped) => {
            // What stands behind the word has moved.
            let hi = of.whole.hi + u32::try_from(edit.text.len()).ok()? - (edit.span.hi - edit.span.lo);
            let here = |s: Span| s.file == of.whole.file && s.lo < hi && of.whole.lo < s.hi;
            let unfit = stopped.errors().iter().any(|d| d.span.is_some_and(here));
            return Some(if unfit { Fate::Unfit } else { Fate::Unclear });
        }
    };
    let leaning = loaded.index().leaning_on(of.decl);
    let quick = all(&loaded).into_iter().filter(|c| matches!(c.kind(), Kind::Case | Kind::Test));
    let checks: Vec<Check> = quick.filter(|c| leaning.contains(&c.decl())).collect();
    let config = Config { jobs: 1, digests: false, verdict_only: true, ..config };
    let mut runner = Runner::allowed(&loaded.program, config, ALLOWED);
    let green = checks.iter().all(|c| runner.check(*c).check.status == Status::Pass);
    Some(Fate::Fits { edit: edit.clone(), reached: checks.len(), green })
}
