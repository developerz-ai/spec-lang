//! What is computed outside a world reads none: a constant, a state's initial value, a default that names no
//! parameter, when a timer rings next, a `where` claim, which holds of a value in every world, and the sentence of an
//! error, which is told after the refusal took its writes back. A state or a world effect there is `E-EFFECT-KIND`,
//! written in the expression itself or reached through a `fn`. So is one in the body of a law: it would read the initial
//! world, whatever its trace does.

use crate::effects::{Effects, direct, does, of_core, of_fn};
use spec_lang_diag::Diag;
use spec_lang_ir::visit::{claims_in, types_of, walk_expr};
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use spec_lang_types::{Over, Worlds, written_args};
use std::collections::{BTreeMap, VecDeque};

/// `fns`: what every `fn` does, through what it calls.
pub(crate) fn check_closed(p: &Program, fns: &[Effects]) -> Vec<Diag> {
    let closed = Closed { p, fns };
    p.own().flat_map(|d| closed.decl(d)).collect()
}

const TIMER: &str = "a timer";
const INSTEAD: &str = "a ring that is set stays where it is, whatever changes: let it ring as often as it ever may, `@on(every(1h))`, and let its rule ask the state whether it is time";

const SENTENCE: &str = "the sentence of an error";
const AS_DATA: &str = "it is made of the data of the error alone, and says the same whenever somebody reads it: let the error have the value as a field, and give it where it fails";

const THROUGH: &str =
    "a law sees the world through its trace: `t.states.all(it.x ...)`, or `before` and `after` of `t.steps`";

struct Closed<'p> {
    p: &'p Program,
    fns: &'p [Effects],
}

const STATE: &str = "state";

/// A state or a world effect some expression reads.
struct Read {
    /// `state` or `world effect`.
    kind: &'static str,
    name: String,
    /// The `fn`s it is reached through, the one called first.
    through: Vec<FnId>,
}

/// Whether a default is computed from another argument, or is a function, whose body runs when it is called.
fn runs_with_the_call(p: &Program, params: &[Param], default: &Expr) -> bool {
    let mut named = false;
    walk_expr(p, default, &mut |x| {
        named |= matches!(&x.kind, ExprKind::Local(n) if params.iter().any(|q| q.name == *n));
    });
    named || matches!(default.kind, ExprKind::Lambda { .. })
}

impl Closed<'_> {
    fn decl(&self, d: DeclRef) -> Vec<Diag> {
        let p = self.p;
        let defaults = |params: &[Param]| {
            let closed = params.iter().filter_map(|x| x.default.as_ref()).filter(|e| !runs_with_the_call(p, params, e));
            closed.filter_map(|e| self.reads("a default", e)).collect::<Vec<_>>()
        };
        let mut out = match d {
            DeclRef::Const(c) => self.reads("a constant", &p.constant(c).value).into_iter().collect(),
            DeclRef::State(s) => p.state(s).init.iter().filter_map(|e| self.reads("an initial value", e)).collect(),
            DeclRef::Type(t) => match &p.ty(t).def {
                TypeDef::Record(fields) => {
                    let defaults = fields.iter().filter_map(|f| f.default.as_ref());
                    defaults.filter_map(|e| self.reads("a default", e)).collect()
                }
                _ => Vec::new(),
            },
            DeclRef::Fn(f) => {
                let mut out = defaults(&p.func(f).params);
                let sentence = p.error_told_by(f).and_then(|_| p.func(f).body.expr());
                // That a `fn` reads the clock or draws is said of every one, with the edit that makes it data.
                let read =
                    sentence.and_then(|e| self.first(e)).filter(|(_, r)| r.kind == STATE || !of_core(p, &r.name));
                out.extend(read.map(|(at, r)| self.says(SENTENCE, at, r).with_note(AS_DATA)));
                out
            }
            DeclRef::Rule(r) => {
                let mut out = defaults(&p.rule(r).params);
                let args = p.rule(r).triggers.iter().filter_map(Trigger::timer).flat_map(|t| &t.args);
                out.extend(args.filter_map(|e| self.reads(TIMER, e)).map(|d| d.with_note(INSTEAD)));
                out
            }
            DeclRef::Note(n) => match p.note(n).meaning {
                // A `fn` that reads the clock or draws is refused itself, whoever calls it.
                Meaning::Timer(next) => {
                    let read = self.through(next).filter(|r| r.kind == STATE || !of_core(p, &r.name));
                    let at = p.info(d).name_span;
                    read.map(|r| self.says(TIMER, at, r).with_note(INSTEAD)).into_iter().collect()
                }
                _ => Vec::new(),
            },
            DeclRef::Test(t) => defaults(&p.test(t).params),
            DeclRef::Law(l) => {
                let mut out = defaults(&p.law(l).params);
                out.extend(self.in_a_law(l));
                out
            }
            DeclRef::Event(e) => defaults(&p.event(e).params),
            DeclRef::Pretend(h) => {
                defaults(&p.pretend(h).config).into_iter().chain(defaults(&p.pretend(h).state)).collect()
            }
            DeclRef::App(_) | DeclRef::Flow(_) | DeclRef::Handler(_) | DeclRef::Kind(_) | DeclRef::Device(_) => {
                Vec::new()
            }
        };
        let mut claims = Vec::new();
        types_of(p, d).into_iter().for_each(|t| claims_in(t, &mut claims));
        out.extend(claims.into_iter().filter_map(|c| self.reads("a claim", &p.claim(c).expr)));
        out.into_iter().map(|x| x.with_decl(p.qualified(p.info(d)))).collect()
    }

    /// A law sees the world through its trace alone. What a `fn` reads for it, the `fn` can be given.
    fn in_a_law(&self, l: LawId) -> Option<Diag> {
        let law = self.p.law(l);
        let (at, read) = self.first(&law.body)?;
        let over = read.through.first().and_then(|f| Over::of(self.p, *f));
        let called = self.p.snippet(at).split('(').next().map_or(0, str::len);
        let name = Span { hi: at.lo + u32::try_from(called).unwrap_or(0), ..at };
        let (args, worlds) = (written_args(self.p, at, name), Worlds::at(self.p, &law.body, at));
        let says = over.as_ref().and_then(|over| over.says(law.info.module, worlds.as_ref(), args));
        let mut d = self.says("a law", at, read);
        match says {
            Some(says) => {
                d.edits = over.and_then(|over| over.edits_in_a_law(l, at)).unwrap_or_default();
                d.notes = vec![says];
            }
            None => d.notes.push(THROUGH.to_string()),
        }
        Some(d)
    }

    /// The first read under `e`, as a diagnostic.
    fn reads(&self, what: &str, e: &Expr) -> Option<Diag> {
        self.first(e).map(|(span, read)| self.says(what, span, read))
    }

    fn first(&self, e: &Expr) -> Option<(Span, Read)> {
        let mut first = None;
        walk_expr(self.p, e, &mut |x| {
            if first.is_none() {
                first = self.read(x).map(|r| (x.span, r));
            }
        });
        first
    }

    fn says(&self, what: &str, span: Span, Read { kind, name, through }: Read) -> Diag {
        let fns: Vec<String> = through.iter().map(|f| format!("`{}`", self.p.func(*f).info.name)).collect();
        match fns.first() {
            None => Diag::error("E-EFFECT-KIND", span, format!("{what} reads no {kind}, and `{name}` is one")),
            Some(f) => Diag::error("E-EFFECT-KIND", span, format!("{what} reads no {kind}, and {f} does"))
                .with_note(format!("{} reads `{name}`", fns.join(" calls "))),
        }
    }

    fn read(&self, x: &Expr) -> Option<Read> {
        let mut e = Effects::default();
        does(self.p, x, &mut e);
        match e.fns.first() {
            Some(f) => self.through(*f),
            // The arguments of an operation run with it, so a state they read is named first.
            None => self.own(&e, Vec::new()).and_then(|_| self.own(&direct(self.p, &[x]), Vec::new())),
        }
    }

    /// The first state or world effect `e` itself reads.
    fn own(&self, e: &Effects, through: Vec<FnId>) -> Option<Read> {
        let state = e.reads.iter().next().map(|s| (STATE, self.p.qualified(&self.p.state(*s).info)));
        let world = || e.world.iter().next().map(|w| ("world effect", w.clone()));
        state.or_else(world).map(|(kind, name)| Read { kind, name, through })
    }

    /// What a call of `f` reads, by the shortest way there.
    fn through(&self, f: FnId) -> Option<Read> {
        let clean = |f: FnId| self.fns.get(f.index()).is_none_or(|e| e.reads.is_empty() && e.world.is_empty());
        let mut came: BTreeMap<FnId, Option<FnId>> = BTreeMap::from([(f, None)]);
        let mut todo = VecDeque::from([f]);
        while let Some(f) = todo.pop_front() {
            if clean(f) {
                continue;
            }
            let own = of_fn(self.p, self.p.func(f));
            let mut path = vec![f];
            while let Some(Some(from)) = path.last().and_then(|f| came.get(f)) {
                path.push(*from);
            }
            path.reverse();
            if let Some(read) = self.own(&own, path) {
                return Some(read);
            }
            for g in own.fns {
                came.entry(g).or_insert_with(|| {
                    todo.push_back(g);
                    Some(f)
                });
            }
        }
        None
    }
}
