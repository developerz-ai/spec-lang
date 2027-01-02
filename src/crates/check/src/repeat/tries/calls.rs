//! A call in a body: of a function, of a rule or a task, whose bodies are read too, and of somebody outside.

use super::*;

impl<'p> Try<'_, 'p> {
    /// What each parameter gets, in their order.
    pub(super) fn given(&mut self, params: &'p [Param], args: &'p Args) -> Vec<Val> {
        let mut vals: Vec<Option<Val>> = vec![None; params.len()];
        for i in args.written() {
            let i = *i as usize;
            if let Some(x) = args.get(i).and_then(Option::as_ref) {
                vals[i] = Some(self.expr(x));
            }
        }
        let names: Vec<Name> = params.iter().map(|x| x.name).collect();
        self.left_out(&names, vals, |i| params[i].default.as_ref())
    }

    /// Each of `vals`, and for one that is left out its default, which is made of the others and not of what is known here.
    fn left_out(
        &mut self,
        names: &[Name],
        mut vals: Vec<Option<Val>>,
        default: impl Fn(usize) -> Option<&'p Expr>,
    ) -> Vec<Val> {
        for i in 0..vals.len() {
            if vals[i].is_none() {
                let given = names.iter().zip(&vals).filter_map(|(name, val)| Some(local(*name, val.clone()?)));
                let env = std::mem::replace(&mut self.env, given.collect());
                vals[i] = Some(default(i).map_or_else(Val::default, |x| self.expr(x)));
                self.env = env;
            }
        }
        vals.into_iter().flatten().collect()
    }

    pub(super) fn call(&mut self, e: &'p Expr, callee: Callee, args: &'p Args) -> Val {
        let p = self.p;
        match callee {
            Callee::Fn(f) => {
                let vals = self.given(&p.func(f).params, args);
                self.func(f, vals, e)
            }
            Callee::Rule(r) => {
                let d = p.rule(r);
                let vals = self.given(&d.params, args);
                match d.kind {
                    // Where its own body asks, that says more than its words.
                    RuleKind::Task if says_twice(&d.params) && !self.w.asking.contains(&r) => {
                        self.outside(e, &d.params, args, &vals)
                    }
                    RuleKind::Task => self.task(e, r, vals),
                    RuleKind::Rule => self.rule(e, r, vals),
                }
            }
            Callee::Effect(op) => {
                let params = p.effect_op(op).and_then(|o| o.params.as_deref()).unwrap_or(&[]);
                let vals = self.given(params, args);
                if says_twice(params) { self.outside(e, params, args, &vals) } else { self.operation(e, op, &vals) }
            }
            Callee::Record(t) => {
                let TypeDef::Record(fields) = &p.ty(t).def else { return Val::made(&self.all(args.iter().flatten())) };
                self.record(fields, args)
            }
            Callee::Variant(t, tag) => {
                let variant = match &p.ty(t).def {
                    TypeDef::Sum(variants) => variants.get(tag as usize),
                    _ => None,
                };
                let Some(v) = variant else { return Val::made(&self.all(args.iter().flatten())) };
                let mut val = self.record(&v.fields, args);
                if let Parts::Fields(fields) = &mut val.parts {
                    for (i, f) in v.fields.iter().enumerate() {
                        let held = fields.get(f.name.as_str()).cloned();
                        fields.extend(held.map(|x| (format!("#{i}"), x)));
                    }
                }
                val
            }
            Callee::Id | Callee::Token | Callee::Word(_) | Callee::OnType(..) => {
                Val::made(&self.all(args.iter().flatten()))
            }
        }
    }

    fn record(&mut self, fields: &'p [Field], args: &'p Args) -> Val {
        let names: Vec<Name> = fields.iter().map(|f| f.name).collect();
        let given = (0..fields.len()).map(|i| Some(self.expr(args.get(i)?.as_ref()?))).collect();
        let vals = self.left_out(&names, given, |i| fields[i].default.as_ref());
        let held: BTreeMap<String, Val> = names.iter().map(Name::to_string).zip(vals).collect();
        let made = Val::made(held.values());
        Val { parts: Parts::Fields(held), ..made }
    }

    /// An operation of a handler that says nothing of a key.
    pub(super) fn operation(&mut self, e: &'p Expr, op: Effect, given: &[Val]) -> Val {
        let at = self.at(e.span);
        let is = |what: What| Val::moving(Why { what, at, is_sure: true });
        // Each pass of a loop is given another.
        let each_pass = Hangs { by_pass: self.loops > 0, ..Hangs::default() };
        let native = self.p.effect_op(op).and_then(|d| d.native);
        if let Some(asked) = native.filter(|x| x.is_of_a_run()) {
            return match asked {
                EngineOp::RunAttempt => is(What::Attempt),
                EngineOp::RunDue if self.is_keyed && self.run.is_none() => Val::moving(Why::may(What::Due, at)),
                _ => self.run.map_or_else(Val::default, |r| is(What::Run(r))),
            };
        }
        self.one_step(at);
        match native {
            Some(EngineOp::RandomInt | EngineOp::RandomToken | EngineOp::IdFresh) => {
                let why = Why { what: What::Drawn, at, is_sure: true };
                Val::of(Hangs { moves: Some(why), chosen: Some(why), ..each_pass })
            }
            Some(EngineOp::ClockNow) => Val::of(is(What::Time).hangs.with(&each_pass)),
            Some(_) => Val::made(given),
            None => {
                let answer = Hangs::on(Why::may(What::Answer, at)).with(&each_pass);
                Val::found(Val::made(given).hangs.with(&answer))
            }
        }
    }

    /// A call that somebody outside does once for a key.
    fn outside(&mut self, e: &'p Expr, params: &'p [Param], args: &'p Args, given: &[Val]) -> Val {
        let at = self.at(e.span);
        self.needed.extend(given.iter().filter_map(|x| x.hangs.own).map(|why| why.what));
        let (mut key, mut key_let, mut key_names, mut only_asks) = (Key::None, None, None, false);
        let (mut thing, mut by_pass, mut beside) = (Vec::new(), false, None);
        let (mut place, mut is_elsewhere) = (Vec::new(), false);
        for (i, x) in params.iter().enumerate() {
            let written = args.get(i).and_then(Option::as_ref);
            // What is left out is its default, which the call says by what else it is given.
            let here = written.map_or(at, |value| self.written_at(value));
            let found = match (&x.twice, written) {
                (Some(Twice::KnownBy(None)), _) => {
                    key_let = given[i].of_let;
                    Key::Own(here, given[i].hangs.clone())
                }
                (Some(Twice::KnownBy(Some(name))), _) => {
                    beside = beside.or_else(|| another_key(&given[i], name));
                    key_let = key_let.or_else(|| given[i].entry(name)?.val.of_let);
                    self.entry_of(name, here, &given[i])
                }
                (Some(Twice::OnlyAsks(asks)), _) => {
                    only_asks |= matches!(&given[i].written, Some(Written::Variant(_, tag)) if tag == asks);
                    continue;
                }
                (None, _) if x.ty == Ty::Url => {
                    place.extend(given[i].at.or(written.map(|x| x.span)).map(|at| self.p.snippet(at)));
                    is_elsewhere |= given[i].hangs.by_pass;
                    continue;
                }
                (None, _) => {
                    thing.extend(given[i].at.or(written.map(|x| x.span)).map(|at| self.p.snippet(at)));
                    by_pass |= given[i].hangs.by_pass;
                    continue;
                }
            };
            if let (Key::Own(_, on), Some(value)) = (&found, written)
                && on.moves.is_none()
            {
                key_names = self.names_in(value);
            }
            if matches!((&key, &found), (Key::None, _) | (Key::Perhaps(..), Key::Own(..))) {
                key = found;
            }
        }
        let chosen = |of_key: bool| {
            let each = params.iter().zip(args.iter().zip(given));
            let each = each.filter(|(x, _)| matches!(&x.twice, Some(Twice::KnownBy(_))) == of_key);
            let at = |value: &'p Expr, val: &Val| val.at.unwrap_or_else(|| self.written_at(value));
            each.into_iter().find_map(|(_, (value, val))| {
                Some((at(value.as_ref()?, val), val.hangs.chosen?, val.hangs.moves.is_none()))
            })
        };
        let thing_chosen = chosen(false);
        let chosen = if key.is_open() { thing_chosen.or_else(|| chosen(true)) } else { thing_chosen };
        if let Key::Own(_, on) | Key::Perhaps(_, on) = &mut key
            && thing_chosen.is_none()
        {
            // The name of an item says nothing of a call that is not about that item.
            on.moves = on.moves.or(on.chosen);
        }
        self.one_step(e.span);
        if !only_asks && self.assumed == 0 {
            if key.is_open() {
                for (i, moved) in &self.ended {
                    self.asked[*i].moved.get_or_insert(*moved);
                }
            }
            let moved = self.moved.or(self.kept.map(Moved::Kept)).or(self.run.map(Moved::Run));
            let mut because = self.way.because.clone();
            add(&mut because, &self.cut.because);
            let is_perhaps = self.way.is_open || self.cut.under.moves.is_some();
            let before = self.before.clone();
            add(&mut self.before, &[at]);
            // A function that is kept is read as one.
            let is_in_loop = self.loops > u32::from(self.kept.is_some());
            self.asked.push(Asked {
                params,
                args,
                at,
                key,
                key_let,
                key_names,
                run: self.run,
                chosen,
                moved,
                because,
                before,
                is_perhaps,
                thing,
                by_pass,
                place,
                is_elsewhere,
                is_in_loop,
                is_kept: self.kept.is_some(),
                beside,
            });
        }
        let by_pass = self.loops > 0;
        let answer = Val::found(Hangs { by_pass, ..Hangs::on(Why::may(What::Answer, at)) });
        if let Some((_, why, _)) = thing_chosen { answer.chosen(why) } else { answer }
    }

    /// Where the names are given that `value` has in it. `None`: nobody can tell that of all of them.
    fn names_in(&self, value: &Expr) -> Option<Vec<Span>> {
        self.env.iter().filter(|x| mentions(self.p, value, x.name)).map(Local::named).collect()
    }

    /// What of `val`, which stands at `here`, is the key: its entry `name`, in any letters.
    fn entry_of(&self, name: &str, here: Span, val: &Val) -> Key {
        let Parts::Entries(entries) = &val.parts else { return Key::Perhaps(here, val.hangs.clone()) };
        let Some(own) = val.entry(name) else {
            return if entries.is_open { Key::Perhaps(here, val.hangs.clone()) } else { Key::None };
        };
        // What a function makes of it is told where that is called.
        let body = self.inside.last().map(|d| self.p.info(*d).span);
        let at = own.val.at.filter(|at| body.is_some_and(|body| body.meets(*at))).unwrap_or(here);
        if own.is_sure {
            Key::Own(at, own.val.hangs.clone())
        } else {
            Key::Perhaps(at, own.val.hangs.clone().with(&val.hangs))
        }
    }

    /// `r` may be done once for a key: what that hangs on.
    pub(super) fn keyed(&mut self, r: RuleId, given: &[Val], at: Span) -> Option<Hangs> {
        let d = self.p.rule(r);
        let key = d.idempotent.as_ref()?;
        let env = d.params.iter().zip(given).map(|(x, val)| local(x.name, val.clone())).collect();
        let (env, step) = (std::mem::replace(&mut self.env, env), self.step.replace((r, at)));
        let hangs = self.expr(key).hangs;
        (self.env, self.step) = (env, step);
        if let Some(why) = hangs.moves
            && (why.is_sure && matches!(why.what, What::Drawn | What::Time) || self.w.asking.contains(&r))
            && self.assumed == 0
        {
            self.again.push(match step {
                Some((rule, at)) => Again { rule, at, why, does: Does::Starts(r) },
                None => Again { rule: r, at: self.at(at), why, does: Does::Itself },
            });
        }
        Some(hangs)
    }

    /// Reads the body of `d`, where its parameters are `given`.
    fn body(
        &mut self,
        d: DeclRef,
        params: &'p [Param],
        given: Vec<Val>,
        body: &'p Expr,
        guards: impl Iterator<Item = &'p Expr>,
    ) -> Val {
        let env = params.iter().zip(given).map(|(x, val)| local(x.name, val)).collect();
        let env = std::mem::replace(&mut self.env, env);
        let (left, way, cut) = (self.left.take(), self.way.clone(), std::mem::take(&mut self.cut));
        self.way.under = Hangs::default();
        self.way.is_open |= cut.under.moves.is_some();
        self.way.else_because.clear();
        add(&mut self.way.because, &cut.because);
        self.inside.push(d);
        let ways = self.ways.len();
        guards.for_each(|g| self.guard(g));
        // The steps of a function are those of who calls it.
        let out = if let DeclRef::Fn(_) = d { self.expr(body) } else { self.whole(body) };
        self.inside.pop();
        self.ways.truncate(ways);
        (self.env, self.left, self.way, self.cut) = (env, left, way, cut);
        out
    }

    /// Whether `info` is of a file that the program did not write: what is told of it is told where it is called.
    fn is_far(&self, info: &DeclInfo) -> bool {
        self.p.module(info.module).library.is_some() || self.p.is_core(info)
    }

    pub(super) fn func(&mut self, f: FnId, args: Vec<Val>, e: &'p Expr) -> Val {
        let d = self.p.func(f);
        let effects = &self.w.fns[f.index()];
        let mut all = Val::made(&args).hangs;
        for state in effects.reads.iter().chain(&effects.writes) {
            all.add(&self.state(*state, e.span));
        }
        if !effects.world.is_empty() || !effects.devices.is_empty() {
            all.add(&self.unknown(e.span));
        }
        let Some(body) = d.body.expr().filter(|_| !self.inside.contains(&DeclRef::Fn(f))) else {
            // What it chooses in there nobody has seen.
            return Val::of(Hangs { chosen: all.chosen.or(all.moves), ..all }.reckoned());
        };
        // Of a number or a text that hangs on such things, what is known of it is all that there is to know.
        let is_plain = matches!(self.w.typed.ty(e), Some(Type::Bool | Type::Int(_) | Type::Text | Type::Id(_)))
            && effects.world.is_empty();
        let of_what = (f, self.behind.len(), self.loops > 0, args.iter().map(Known::of).collect::<Vec<_>>());
        if let Some((known, there)) = self.known.get(&of_what).filter(|_| is_plain) {
            // Whether it fails may hang on more than what it gives does.
            if self.handled > 0 && self.is_task() {
                self.seen.add(&all);
            }
            let why = |of: Option<Why>| all.moves.or(all.chosen).filter(|_| of.is_some());
            let (moves, chosen) = (why(known.moves), why(known.chosen));
            let answered = if known.answered.is_empty() { Vec::new() } else { all.answered };
            let hangs = Hangs { moves, chosen, answered, ..known.clone() };
            return Val { there: *there, ..Val::of(hangs) };
        }
        let from = self.from;
        if self.is_far(&d.info) {
            self.from = Some(self.at(e.span));
        }
        let out = self.body(DeclRef::Fn(f), &d.params, args, body, std::iter::empty());
        self.from = from;
        if is_plain && !self.is_out {
            self.known.insert(of_what, (out.hangs.clone(), out.there));
        }
        out
    }

    fn rule(&mut self, e: &'p Expr, r: RuleId, given: Vec<Val>) -> Val {
        let d = self.p.rule(r);
        let key = self.keyed(r, &given, e.span);
        self.one_step(e.span);
        let writes = if self.step.is_none() { self.w.causes.given(r, &given) } else { Vec::new() };
        if let ExprKind::Call { args, .. } = &e.kind {
            self.is_given(e, r, args, &given);
        }
        let again = self.again.len();
        let (from, step) = (self.from, self.step);
        self.step = step.or(Some((r, self.at(e.span))));
        if self.is_far(&d.info) {
            self.from = Some(self.at(e.span));
        }
        let guards = d.access.iter().chain(&d.guards).map(|g| &g.cond);
        let out = match d.body.expr().filter(|_| !self.inside.contains(&DeclRef::Rule(r))) {
            Some(body) => self.body(DeclRef::Rule(r), &d.params, given, body, guards),
            None => Val::of(Val::made(&given).hangs.with(&self.unknown(e.span))),
        };
        (self.from, self.step) = (from, step);
        // It is done once, or its key says itself that each try is another: `@idempotent((n, attempt))`.
        if key.as_ref().is_some_and(|x| x.moves.is_none_or(|why| why.what == What::Attempt)) {
            self.again.truncate(again);
        }
        if step.is_none() {
            self.wrote(r, e.span, writes, key.as_ref());
        }
        let Some(key) = key else { return out };
        // The first reply is kept, whatever it was made of.
        let is_kept = key.moves.is_none();
        let (moves, chosen) = (out.hangs.moves.filter(|_| !is_kept), out.hangs.chosen.filter(|_| !is_kept));
        let by_pass = out.hangs.by_pass && !is_kept;
        let (own, pick) = (out.hangs.own.filter(|_| !is_kept), out.hangs.pick.filter(|_| !is_kept));
        Val::of(Hangs { moves, chosen, by_pass, own, pick, ..out.hangs }.with(&key))
    }

    fn task(&mut self, e: &'p Expr, r: RuleId, given: Vec<Val>) -> Val {
        let d = self.p.rule(r);
        let key = self.keyed(r, &given, e.span);
        let body = d.body.expr().filter(|_| key.is_none() && !self.inside.contains(&DeclRef::Rule(r)));
        let is_assumed = d.info.assume.is_some();
        let (run, from) = (self.run, self.from);
        if d.has_own_run() {
            self.run = Some(r);
        }
        if self.is_far(&d.info) {
            self.from = Some(self.at(e.span));
        }
        self.assumed += u32::from(is_assumed);
        if key.is_some()
            && let ExprKind::Call { args, .. } = &e.kind
        {
            self.is_given(e, r, args, &given);
        }
        self.calls.push((e.span, r));
        if body.is_none() {
            self.wrote(r, e.span, self.w.causes.of(r).to_vec(), key.as_ref());
        }
        let out = self.block_of_steps(e.span, |t| {
            if t.run == Some(r) {
                t.moved = None;
            }
            let guards = d.access.iter().chain(&d.guards).map(|g| &g.cond);
            match body {
                Some(body) => t.body(DeclRef::Rule(r), &d.params, given, body, guards),
                None => Val::moving(Why::may(What::Answer, t.at(e.span))),
            }
        });
        self.assumed -= u32::from(is_assumed);
        self.calls.pop();
        (self.run, self.from) = (run, from);
        self.is_behind(e.span);
        // A run that is joined gives what it gave.
        match key {
            Some(key) if key.moves.is_none() => Val::of(key),
            _ => out,
        }
    }
}

/// Whether a call with these parameters says itself what it is when it is made twice.
fn says_twice(params: &[Param]) -> bool {
    params.iter().any(|x| x.twice.is_some())
}

/// The entry of `map` by which somebody may know a call who does not know it by `name`: `X-Request-Id`. A key of its own
/// in each try is right for one that only follows the calls, and for none that is there for asking twice.
fn another_key(map: &Val, name: &str) -> Option<(String, Option<(Span, Why)>)> {
    let Parts::Entries(entries) = &map.parts else { return None };
    let is_one = |key: &str| {
        let last = key.rsplit(['-', '_']).next().unwrap_or_default();
        !key.eq_ignore_ascii_case(name) && ["id", "key"].iter().any(|x| last.eq_ignore_ascii_case(x))
    };
    let other = entries.named.iter().find(|x| is_one(&x.name))?;
    let is_key = other.name.to_lowercase().contains("idempoten");
    Some((other.name.clone(), other.val.at.zip(other.val.hangs.moves).filter(|_| is_key)))
}
