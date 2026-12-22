//! What is computed outside a world reads none: a constant, a state's initial value, a default that names no
//! parameter, and a `where` claim, which holds of a value in every world. A state or a world effect there is
//! `E-EFFECT-KIND`, written in the expression itself or reached through a `fn`. So is one in the body of a law: it would
//! read the initial world, whatever its trace does.

use crate::effects::{Effects, body, direct, does};
use spec_lang_diag::Diag;
use spec_lang_ir::visit::{claims_in, types_of, walk_expr};
use spec_lang_ir::*;
use std::collections::{BTreeMap, VecDeque};

/// `fns`: what every `fn` does, through what it calls.
pub(crate) fn check_closed(p: &Program, fns: &[Effects]) -> Vec<Diag> {
    let closed = Closed { p, fns };
    p.own().flat_map(|d| closed.decl(d)).collect()
}

struct Closed<'p> {
    p: &'p Program,
    fns: &'p [Effects],
}

/// A state or a world effect some expression reads.
struct Read {
    /// `state` or `world effect`.
    kind: &'static str,
    name: String,
    /// The `fn`s it is reached through, the one called first.
    through: Vec<FnId>,
}

impl Closed<'_> {
    fn decl(&self, d: DeclRef) -> Vec<Diag> {
        let p = self.p;
        let defaults = |params: &[Param]| {
            let closed = params.iter().filter_map(|x| x.default.as_ref()).filter(|e| !crate::mentions_local(p, e));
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
            DeclRef::Fn(f) => defaults(&p.func(f).params),
            DeclRef::Rule(r) => defaults(&p.rule(r).params),
            DeclRef::Test(t) => defaults(&p.test(t).params),
            DeclRef::Law(l) => {
                let mut out = defaults(&p.law(l).params);
                let through = "a law sees the world through its trace: `t.states.all(it.x ...)`, or `before` and `after` of `t.steps`";
                out.extend(self.reads("a law", &p.law(l).body).map(|d| d.with_note(through)));
                out
            }
            DeclRef::Event(e) => defaults(&p.event(e).params),
            DeclRef::Pretend(h) => {
                defaults(&p.pretend(h).config).into_iter().chain(defaults(&p.pretend(h).state)).collect()
            }
            DeclRef::App(_)
            | DeclRef::Flow(_)
            | DeclRef::Handler(_)
            | DeclRef::Note(_)
            | DeclRef::Kind(_)
            | DeclRef::Device(_) => Vec::new(),
        };
        let mut claims = Vec::new();
        types_of(p, d).into_iter().for_each(|t| claims_in(t, &mut claims));
        out.extend(claims.into_iter().filter_map(|c| self.reads("a claim", &p.claim(c).expr)));
        out.into_iter().map(|x| x.with_decl(p.qualified(p.info(d)))).collect()
    }

    /// The first read under `e`, as a diagnostic.
    fn reads(&self, what: &str, e: &Expr) -> Option<Diag> {
        let mut first = None;
        walk_expr(self.p, e, &mut |x| {
            if first.is_none() {
                first = self.read(x).map(|r| (x.span, r));
            }
        });
        let (span, Read { kind, name, through }) = first?;
        let fns: Vec<String> = through.iter().map(|f| format!("`{}`", self.p.func(*f).info.name)).collect();
        Some(match fns.first() {
            None => Diag::error("E-EFFECT-KIND", span, format!("{what} reads no {kind}, and `{name}` is one")),
            Some(f) => Diag::error("E-EFFECT-KIND", span, format!("{what} reads no {kind}, and {f} does"))
                .with_note(format!("{} reads `{name}`", fns.join(" calls "))),
        })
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
        let state = e.reads.iter().next().map(|s| ("state", self.p.qualified(&self.p.state(*s).info)));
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
            let decl = self.p.func(f);
            let own = body(self.p, &decl.body, &decl.uses);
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
