//! What is done more than once in a try: a loop, and a function that a member of a list is given for each of its items.

use super::*;

/// So often a loop is read until nothing more is found in it. Then all that it changes is unknown.
const ROUNDS: usize = 6;

impl<'p> Try<'_, 'p> {
    /// A loop at `at`, whose passes `first` decides and then what `pass` gives, which reads one of them. It changes
    /// `assigned`.
    pub(super) fn passes(
        &mut self,
        at: Span,
        first: Hangs,
        assigned: &BTreeSet<Name>,
        pass: &mut dyn FnMut(&mut Self) -> Hangs,
    ) {
        let (asked, again) = (self.asked.len(), self.again.len());
        let mut cond = first;
        self.loops += 1;
        for round in 0.. {
            // What a pass finds there was left by the one before, and which one that was hangs on the passes.
            for x in self.env.iter_mut().filter(|x| assigned.contains(&x.name)) {
                x.val = x.val.part();
                x.val.hangs.add(&cond.asked());
                x.val.hangs.by_pass = true;
                x.val.found = Found::Made;
                (x.written, x.given) = (None, None);
            }
            if round == ROUNDS {
                let unknown = self.unknown(at);
                self.env.iter_mut().filter(|x| assigned.contains(&x.name)).for_each(|x| x.val.hangs.add(&unknown));
                cond.add(&unknown);
            }
            let cut = self.cut.clone();
            let fork = self.fork();
            let (next, end) = self.arm(&fork, &cond, &mut *pass);
            let is_known = next.is_in(&cond)
                && end.env.iter().zip(&fork.env).all(|((then, _), (now, _))| then.hangs.is_in(&now.hangs))
                && self.cut.under.is_in(&cut.under)
                && self.cut.because.len() == cut.because.len()
                && end.before.len() == fork.before.len();
            if is_known || round == ROUNDS || self.is_out {
                self.loops -= 1;
                return self.behind(at, &cond, fork, end, asked);
            }
            // Once more, with what this one has left.
            self.asked.truncate(asked);
            self.again.truncate(again);
            self.ended.retain(|(i, _)| *i < asked);
            for ((x, (now, _)), (then, _)) in self.env.iter_mut().zip(&fork.env).zip(&end.env) {
                x.val.hangs = now.hangs.clone().with(&then.hangs);
            }
            (self.steps, self.moved, self.before) = (fork.steps, fork.moved, end.before);
            cond.add(&next);
        }
    }

    /// Goes on behind the loop.
    fn behind(&mut self, at: Span, cond: &Hangs, fork: Fork, pass: Arm, asked: usize) {
        let of_passes = || cond.moves.filter(|_| pass.first.is_some()).map(|why| Moved::Pass(self.at(at), why));
        let moved = pass.moved.or_else(of_passes);
        // The next pass begins with what this one has moved.
        for x in &mut self.asked[asked..] {
            x.moved = x.moved.or(moved);
        }
        for (i, x) in self.env.iter_mut().enumerate() {
            if pass.env[i].1 != fork.env[i].1 {
                x.val = Val::either(cond, vec![fork.env[i].0.clone(), pass.env[i].0.clone()]);
                x.version = pass.env[i].1;
            }
        }
        self.steps = Count { is_exact: fork.steps.is_exact && pass.steps == NONE, ..fork.steps };
        self.first = self.first.or(pass.first);
        (self.before, self.ended) = (pass.before, pass.ended);
        self.moved = fork.moved.or(moved);
    }

    /// What a pass over `items` is about. An item that is a number, a text or an id says itself which one it is, in
    /// whatever order it comes; the number of an item says that of none, and of a record nobody knows but by its ids.
    pub(super) fn item_of(&self, items: &Val, name: Name, over: &'p Expr, body: &'p Block) -> Val {
        let Some(why) = items.hangs.moves.or(items.hangs.chosen) else { return Val::default().each_pass() };
        if why.is_sure {
            return items.part().chosen(why).each_pass();
        }
        match self.w.typed.ty(over) {
            Some(Type::RangeOf(_)) => {
                let mut read = Read::default();
                walk_block(self.p, body, &mut |x| read.exprs.push(x));
                walk_stmts_in_block(self.p, body, &mut |s| read.stored.extend(stored(s)));
                let one = match used_as_a_place(self.p, name, &read, &mut BTreeSet::new()) {
                    Some(at) => Val::moving(Why::may(What::Place, self.at(at))).chosen(why),
                    None => item(why),
                };
                one.each_pass()
            }
            Some(Type::List(of) | Type::Set(of) | Type::Array(of, _)) => {
                self.known_by_itself(Some(of), items, why).each_pass()
            }
            _ => items.part().chosen(why).each_pass(),
        }
    }

    /// One of type `ty` out of `whole`, which may give another for `why`: where it is told from the others by what it is, it
    /// is the same wherever it is named.
    pub(super) fn known_by_itself(&self, ty: Option<&Type>, whole: &Val, why: Why) -> Val {
        let part = || {
            let spot = whole.whole.clone().map(|x| Spot { of: Of::Item, ..x }).or_else(|| whole.spot.clone());
            let mut one = Val { spot: spot.clone(), whole: None, ..whole.part().chosen(why) };
            // That one of them was put in or taken out does not make another of this one.
            one.hangs.own = None;
            if self.is_record(ty) { self.own_record(one, why.at) } else { self.own_value(one, spot, why.at) }
        };
        let fields = |held: Vec<(String, Val)>| Val { parts: Parts::Fields(held.into_iter().collect()), ..part() };
        let of = |ty: &Type, found: Found| self.known_by_itself(Some(ty), &Val { found, ..whole.part() }, why);
        match (ty, whole.found) {
            (None, _) | (_, Found::Made) => part(),
            (Some(Type::Id(_)), _) => item(why),
            (Some(Type::Int(_) | Type::Word(_) | Type::Text | Type::Date | Type::Url), Found::Items) => item(why),
            // `find` and `get` give one or none.
            (Some(Type::Option(ty)), found) => {
                let one = of(ty, found);
                match one.parts.clone() {
                    Parts::Fields(mut held) => {
                        held.insert("#0".into(), one.clone());
                        Val { parts: Parts::Fields(held), ..one }
                    }
                    _ => one,
                }
            }
            (Some(Type::Named(t, held)), Found::Entries) if *t == self.p.core.ids.entry => {
                let held = held.iter().zip([("key", Found::Items), ("value", Found::Values)]);
                let one = |(ty, (name, found)): (&TypeArg, (&str, Found))| match ty {
                    TypeArg::Ty(ty) => Some((name.to_string(), of(ty, found))),
                    TypeArg::Dim(_) => None,
                };
                fields(held.filter_map(one).collect())
            }
            (Some(Type::Tuple(of_each)), found) => {
                fields((0..of_each.len()).map(|i| (format!("#{i}"), of(&of_each[i], found))).collect())
            }
            (Some(Type::Named(t, _)), found) => match &self.p.ty(*t).def {
                TypeDef::Record(held) => {
                    let ids = held.iter().filter(|f| matches!(f.ty, Ty::Id(_)));
                    fields(ids.map(|f| (f.name.to_string(), item(why))).collect())
                }
                TypeDef::Sum(variants) if found == Found::Items && variants.iter().all(|x| x.fields.is_empty()) => {
                    item(why)
                }
                _ => part(),
            },
            _ => part(),
        }
    }

    /// A function that is made here and called nobody knows when, or once for each item of a list: `over` says of which and
    /// where that is written, and what an item is.
    pub(super) fn lambda(&mut self, id: LambdaId, over: Option<(&Val, Span, Val)>) -> Val {
        let l = self.p.lambda(id);
        let has_steps = self.has_steps(&l.body);
        let at = over.as_ref().map_or(l.span, |(_, at, _)| *at);
        let (cond, given) = match over {
            Some((over, _, item)) => (Hangs { answered: Vec::new(), ..over.hangs.clone() }, item),
            // What it gives hangs on what it is given, and that is told by whoever calls it.
            None if !has_steps => (Hangs::default(), Val::default()),
            None => (self.unknown(l.span), Val::of(self.unknown(l.span))),
        };
        let mark = self.env.len();
        let mut out = Val::default();
        let assigned = if let LambdaBody::Block(b) = &l.body { assigned(self.p, b) } else { BTreeSet::new() };
        self.passes(at, cond.clone(), &assigned, &mut |t| {
            t.env.extend(l.params.iter().map(|name| local(*name, given.clone())));
            out = match &l.body {
                LambdaBody::Expr(x) => t.expr(x),
                LambdaBody::Block(b) => t.value_of(b),
            };
            cond.clone()
        });
        self.env.truncate(mark);
        out.part()
    }

    /// A function that is kept, in a `let` or in data or by whoever it is given to: it may be called once, or never, or often.
    pub(super) fn kept(&mut self, id: LambdaId) -> Val {
        let outer = self.kept.replace(self.p.lambda(id).span);
        let out = self.lambda(id, None);
        self.kept = outer;
        out
    }

    /// Whether something in it is a step of a task.
    fn has_steps(&self, body: &'p LambdaBody) -> bool {
        let mut found = false;
        let mut look = |x: &'p Expr| {
            found |= match &x.kind {
                ExprKind::Call { callee: Callee::Fn(f), .. } => !self.w.fns[f.index()].world.is_empty(),
                ExprKind::Call { callee: Callee::Rule(_) | Callee::Effect(_), .. }
                | ExprKind::EffectRead(_)
                | ExprKind::Start { .. }
                | ExprKind::All { .. }
                | ExprKind::Race { .. } => true,
                _ => false,
            }
        };
        match body {
            LambdaBody::Expr(x) => walk_expr(self.p, x, &mut look),
            LambdaBody::Block(b) => walk_block(self.p, b, &mut look),
        }
        found
    }
}

/// The name of an item of a list that may have others then, for `why`.
fn item(why: Why) -> Val {
    Val::default().chosen(why)
}

/// All expressions of a body, and those of them that it puts into a state.
#[derive(Default)]
struct Read<'e> {
    exprs: Vec<&'e Expr>,
    stored: Vec<&'e Expr>,
}

fn stored(s: &Stmt) -> Option<&Expr> {
    match &s.kind {
        StmtKind::Assign { place, value } => place.state().map(|_| value),
        _ => None,
    }
}

/// Where a body does more with the number `name` than to name something by it: in a text, in what a call outside is given
/// or in what is put into a state. What a function, a rule or a task does with it that gets it is looked at there, each of them once.
fn used_as_a_place(p: &Program, name: Name, read: &Read<'_>, seen: &mut BTreeSet<(DeclRef, Name)>) -> Option<Span> {
    fn is_it(e: &Expr, name: Name) -> bool {
        matches!(&e.kind, ExprKind::Local(of) if *of == name)
    }
    fn sums<'e>(e: &'e Expr, name: Name, out: &mut Vec<&'e Expr>) {
        match &e.kind {
            ExprKind::Local(_) if is_it(e, name) => out.push(e),
            ExprKind::Binary(_, a, b) => [a, b].into_iter().for_each(|x| sums(x, name, out)),
            _ => {}
        }
    }
    let mut names = Vec::new();
    read.stored.iter().for_each(|x| sums(x, name, &mut names));
    for x in &read.exprs {
        let (called, params, body, args) = match &x.kind {
            ExprKind::Interp(parts) => {
                let values = parts.iter().filter_map(|x| if let InterpPart::Expr(x) = x { Some(x) } else { None });
                values.for_each(|x| sums(x, name, &mut names));
                continue;
            }
            ExprKind::Call { callee: Callee::Effect(_), args, .. } => {
                args.iter().flatten().for_each(|x| sums(x, name, &mut names));
                continue;
            }
            ExprKind::Call { callee: Callee::Rule(r), args, .. } | ExprKind::Start { task: r, args } => {
                (DeclRef::Rule(*r), &p.rule(*r).params, &p.rule(*r).body, args)
            }
            ExprKind::Call { callee: Callee::Fn(f), args, .. } => {
                (DeclRef::Fn(*f), &p.func(*f).params, &p.func(*f).body, args)
            }
            _ => continue,
        };
        for (param, arg) in params.iter().zip(args.iter()).filter_map(|(param, arg)| Some((param, arg.as_ref()?))) {
            let known = names.len();
            sums(arg, name, &mut names);
            if names.len() == known || !seen.insert((called, param.name)) {
                continue;
            }
            let mut inside = Read::default();
            if let Some(body) = body.expr() {
                walk_expr(p, body, &mut |x| inside.exprs.push(x));
                walk_stmts_in_expr(p, body, &mut |s| inside.stored.extend(stored(s)));
            }
            if used_as_a_place(p, param.name, &inside, seen).is_some() {
                return Some(arg.span);
            }
        }
    }
    let is_name = |x: &Expr| names.iter().any(|known| std::ptr::eq(*known, x));
    read.exprs.iter().find(|x| is_it(x, name) && !is_name(x)).map(|x| x.span)
}
