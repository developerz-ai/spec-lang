//! One call made in an interpreter, and how it ended: what whoever asks a program something of their own works with.

use spec_lang_diag::{Diag, Limit, Severity};
use spec_lang_engine::display::{is_said, show, show_as};
use spec_lang_engine::{Failure, Halt, Interp, Outcome, Value};
use spec_lang_ir::*;
use spec_lang_types::Checked;
use std::rc::Rc;

/// The evaluation steps one call may take.
pub(crate) const EACH: u64 = 200_000;

/// How much may follow one call before nobody waits for its end.
const SETTLED: usize = 100;

/// What the codes of a broken `@pre` or `@post`, and of a value outside of its type, begin with, and that of a false
/// `assert` in a body.
const CLAIMS: [&str; 2] = ["E-CLAIM", "F-TEST"];

fn is_claim(code: &str) -> bool {
    CLAIMS.iter().any(|claim| code.starts_with(claim))
}

/// How a call ended.
#[derive(Clone, Debug)]
pub(crate) enum Gave {
    Ok(Value),
    Refused(Rc<Failure>),
    /// It stopped with an error, at a hole or at a foreign body.
    Stopped(Box<Diag>),
    /// It took more than its steps.
    NoEnd,
    /// The arguments are not of its types.
    NotTaken(Box<Diag>),
    /// A law holds, or does not.
    Says(bool),
}

/// [`Gave`] without its values: two calls that differ in it show different things.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Kind {
    Ok,
    Refused(String),
    Says(bool),
    NotTaken,
    Stopped(&'static str),
    NoEnd,
}

/// Whether what was refused before passes.
pub(crate) fn lets_in([old, new]: &[Kind; 2]) -> bool {
    old.refuses() && new.passes()
}

/// Whether what passed before is refused.
pub(crate) fn shuts_out([old, new]: &[Kind; 2]) -> bool {
    old.passes() && new.refuses()
}

/// Whether what gave an answer comes now to a body that nobody here can run: a `foreign` one, or a hole.
pub(crate) fn breaks_off([old, new]: &[Kind; 2]) -> bool {
    let is_blocked = |kind: &Kind| matches!(kind, Kind::Stopped("B-FOREIGN" | "F-BLOCKED"));
    !is_blocked(old) && is_blocked(new)
}

impl Kind {
    pub(crate) fn passes(&self) -> bool {
        matches!(self, Kind::Ok | Kind::Says(true))
    }

    /// A broken `@pre` or `@post` and a false `assert` are errors, for nobody handles them; they refuse what they stop all
    /// the same.
    pub(crate) fn refuses(&self) -> bool {
        match self {
            Kind::Refused(_) | Kind::NotTaken | Kind::Says(false) => true,
            Kind::Stopped(code) => is_claim(code),
            Kind::Ok | Kind::Says(true) | Kind::NoEnd => false,
        }
    }
}

impl Gave {
    pub(crate) fn kind(&self) -> Kind {
        match self {
            Gave::Ok(_) => Kind::Ok,
            Gave::Refused(f) => Kind::Refused(f.name.clone()),
            Gave::Stopped(d) => Kind::Stopped(d.code),
            Gave::NoEnd => Kind::NoEnd,
            Gave::NotTaken(_) => Kind::NotTaken,
            Gave::Says(holds) => Kind::Says(*holds),
        }
    }

    /// Whether it says nothing of a program: only a backend runs it, or nobody has written it.
    pub(crate) fn is_silent(&self) -> bool {
        matches!(self, Gave::Stopped(_) | Gave::NoEnd | Gave::NotTaken(_))
    }

    pub(crate) fn breaks_a_claim(&self) -> bool {
        matches!(self, Gave::Stopped(d) if is_claim(d.code))
    }

    /// Whether [`Self::text`] says all of the value.
    pub(crate) fn is_said(&self, p: &Program, labels: LabelSet) -> bool {
        match self {
            Gave::Ok(v) => is_said(p, labels, v),
            Gave::Refused(f) => is_said(p, LabelSet::NONE, &Value::Failure(f.clone())),
            _ => true,
        }
    }

    /// The answer in the words of the program that gave it; its value has these labels.
    pub(crate) fn text(&self, p: &Program, labels: LabelSet) -> String {
        match self {
            Gave::Ok(Value::Unit) => "ok".into(),
            Gave::Ok(v) => show_as(p, labels, v),
            Gave::Refused(f) => show(p, &Value::Failure(f.clone())),
            Gave::Says(true) => "holds".into(),
            Gave::Says(false) => "is false".into(),
            Gave::NoEnd => format!("no end within {EACH} steps"),
            Gave::NotTaken(d) => format!("not allowed: {}", d.message),
            Gave::Stopped(d) => format!("stops: {}", d.message),
        }
    }
}

/// The labels of what a call of `d` gives: of its reply, and of what it leaves in the places it is lent.
pub(crate) fn labels(program: &Checked, d: DeclRef) -> LabelSet {
    let (p, reply) = (&program.prog, program.labels.at(program.prog.info(d).name_span));
    let DeclRef::Rule(r) = d else { return reply };
    let lent = p.rule(r).params.iter().filter(|x| x.mode == Mode::Mut);
    lent.fold(reply, |out, x| out.join(p.labels_of(&x.labels, &x.ty)).join(program.labels.at(x.span)))
}

/// The reply of a rule, and behind it what it left in the places it was lent: nothing else holds them here.
fn with_places(it: &mut Interp<'_>, reply: Value) -> Value {
    let left = it.take_left();
    if left.is_empty() {
        return reply;
    }
    let mut all: Vec<Value> = Some(reply).filter(|v| *v != Value::Unit).into_iter().chain(left).collect();
    if all.len() == 1 { all.remove(0) } else { Value::Tuple(Rc::from(all)) }
}

/// Make the call, `None` for a parameter that takes its default, and let everything it causes happen: a test goes on
/// only then. `None`: `to` is nothing that is called.
pub(crate) fn made(it: &mut Interp<'_>, to: DeclRef, args: Vec<Option<Value>>) -> Option<Gave> {
    let p = it.prog;
    let params = match to {
        DeclRef::Fn(f) => &p.func(f).params,
        DeclRef::Rule(r) => &p.rule(r).params,
        _ => return None,
    };
    let bound = match it.bind(p.info(to), params, args) {
        Ok(env) => params.iter().filter_map(|x| env.get(x.name).cloned()).collect::<Vec<_>>(),
        Err(Halt::Fatal(d)) if d.code == "E-CLAIM" => return Some(Gave::NotTaken(d)),
        Err(h) => return Some(halted(it, h)),
    };
    // The program made none of them: one that was drawn and then made smaller may be no value of its type any more.
    for (x, v) in params.iter().zip(&bound) {
        match it.conform_whole(v, &x.ty) {
            Ok(None) => {}
            Ok(Some(why)) => return Some(Gave::NotTaken(Box::new(Diag::error("E-CLAIM", x.span, why)))),
            Err(h) => return Some(halted(it, h)),
        }
    }
    if let DeclRef::Rule(_) = to {
        let own = params.iter().zip(&bound).filter(|(x, _)| x.mode == Mode::Own);
        for (ty, v) in own.filter_map(|(x, v)| if let Ty::Named(ty, _) = x.ty { Some((ty, v)) } else { None }) {
            // Whoever calls it owns what it hands on.
            if !it.world.live.get(&ty).is_some_and(|live| live.contains(v)) {
                it.world.owns(ty, v.clone());
            }
        }
    }
    let gave = match to {
        DeclRef::Fn(f) => it.call_fn(f, &[], bound.into_iter().map(Some).collect()).map(Gave::Ok),
        // A step of a trace only starts it: what it gives is the reply to a test.
        DeclRef::Rule(r) if p.rule(r).kind == RuleKind::Task => {
            it.rule_called(r, &[], bound.into_iter().map(Some).collect()).map(Gave::Ok)
        }
        DeclRef::Rule(r) => it.step(r, bound).map(|out| match out {
            Outcome::Ok(v) => Gave::Ok(with_places(it, v)),
            Outcome::Refused(f) => Gave::Refused(f),
        }),
        _ => return None,
    };
    let gave = gave.unwrap_or_else(|h| halted(it, h));
    for _ in 0..SETTLED {
        if gave.is_silent() || it.waiting() == 0 {
            break;
        }
        if let Err(h) = it.run_ready(0) {
            return Some(halted(it, h));
        }
    }
    Some(gave)
}

/// What a call gave that stopped.
pub(crate) fn halted(it: &Interp<'_>, h: Halt) -> Gave {
    match h {
        _ if it.steps_left() == 0 => Gave::NoEnd,
        // What costs several steps at once leaves the few that were not enough.
        Halt::Fatal(d) if d.limit == Some(Limit::Steps) => Gave::NoEnd,
        Halt::Fail(f) => Gave::Refused(f),
        Halt::Fatal(d) | Halt::Check(d) | Halt::Blocked(d) => Gave::Stopped(d),
        Halt::Paused | Halt::Held(_) | Halt::Crashed | Halt::Unknown => {
            let why = "it stopped where nothing goes on";
            Gave::Stopped(Box::new(Diag::new(Severity::Error, "E-RUNTIME", why)))
        }
    }
}
