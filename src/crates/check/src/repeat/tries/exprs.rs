//! What an expression of a body is in the next try, and which steps it takes.

use super::*;

impl<'p> Try<'_, 'p> {
    pub(super) fn all(&mut self, xs: impl IntoIterator<Item = &'p Expr>) -> Vec<Val> {
        xs.into_iter().map(|x| self.expr(x)).collect()
    }

    pub(super) fn expr(&mut self, e: &'p Expr) -> Val {
        if self.fuel == 0 {
            self.is_out = true;
            return Val::of(self.unknown(e.span));
        }
        self.fuel -= 1;
        let val = self.kind(e);
        // What is only asked about may be answered the same.
        let is_asked = matches!(self.w.typed.ty(e), Some(Type::Bool)) && !matches!(e.kind, ExprKind::Local(_));
        let val = if is_asked { Val { hangs: val.hangs.asked(), ..val } } else { val.kept() };
        let is_text = matches!(e.kind, ExprKind::Text(_) | ExprKind::Interp(_));
        let val = if is_text { Val { at: Some(e.span), ..val } } else { val };
        if self.handled > 0 && self.is_task() {
            self.seen.add(&val.hangs);
            self.slips |= !self.is_step(e) && self.w.fails.may(e);
        }
        val
    }

    /// Whether `e` itself takes a number: if it fails, it has it.
    fn is_step(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Call { callee, .. } => !matches!(callee, Callee::Fn(_)),
            ExprKind::Start { .. } | ExprKind::EffectRead(_) | ExprKind::All { .. } | ExprKind::Race { .. } => true,
            _ => false,
        }
    }

    fn kind(&mut self, e: &'p Expr) -> Val {
        let p = self.p;
        match &e.kind {
            ExprKind::Text(text) => Val::written(Written::Text(text.clone())),
            ExprKind::Variant { ty, tag } => {
                Val { is: Some(Which::Text(p.snippet(e.span).into())), ..Val::written(Written::Variant(*ty, *tag)) }
            }
            ExprKind::Int(_) => Val { is: Some(Which::Text(p.snippet(e.span).into())), ..Val::default() },
            ExprKind::Unit | ExprKind::Bool(_) | ExprKind::Num(_) | ExprKind::Lit(_) => Val::default(),
            ExprKind::Local(name) | ExprKind::Take { name, .. } => {
                let known = self.env.iter().rev().find(|x| x.name == *name);
                let named = known.map(|x| {
                    // Of a pair of pairs each would be twice as large as the one before.
                    let is = x.val.is.clone().filter(|is| !matches!(is, Which::All(_)));
                    let is = is.or_else(|| Some(Which::Name(x.named()?, x.version)));
                    Val { of_let: x.named(), is, ..x.val.clone() }
                });
                named.unwrap_or_else(|| Val::of(self.unknown(e.span)))
            }
            ExprKind::Const(c) => self.expr(&p.constant(*c).value),
            ExprKind::State(s) => {
                let behind = self.behind.len();
                let spot = Some(Spot { state: *s, fields: Vec::new(), of: Of::One, behind, entry: None });
                self.read(Val { is_bare: true, spot, ..Val::found(self.state(*s, e.span)) }, e)
            }
            ExprKind::EffectRead(op) => self.operation(e, *op, &[]),
            ExprKind::Call { callee, args, .. } => self.call(e, *callee, args),
            ExprKind::Start { task, args } => {
                let vals = self.given(&p.rule(*task).params, args);
                self.one_step(e.span);
                let key = self.keyed(*task, &vals, e.span);
                self.is_given(e, *task, args, &vals);
                if self.step.is_none() {
                    self.wrote(*task, e.span, self.w.causes.of(*task).to_vec(), key.as_ref());
                }
                Val::default()
            }
            ExprKind::With { recv, fields } => {
                let of = self.expr(recv);
                let vals = self.all(fields.iter().map(|(_, x)| x));
                let names = fields.iter().map(|(name, _)| *name);
                let changed = of.spot.is_some().then(|| of.changed.iter().flatten().copied().chain(names).collect());
                Val { changed, spot: of.spot.clone(), ..Val::made(vals.iter().chain([&of])) }
            }
            ExprKind::Interp(parts) => {
                let (mut text, mut vals) = (Some(String::new()), Vec::new());
                for part in parts {
                    let more = match part {
                        InterpPart::Lit(text) => Some(text.clone()),
                        InterpPart::Expr(x) => {
                            let val = self.expr(x);
                            let is =
                                if let Some(Written::Text(text)) = &val.written { Some(text.clone()) } else { None };
                            vals.push(val);
                            is
                        }
                    };
                    text = text.zip(more).map(|(text, more)| text + &more);
                }
                Val { written: text.map(Written::Text), ..Val::made(&vals) }
            }
            ExprKind::Method { recv, name, args } => {
                let of = self.expr(recv);
                self.member(e, (&of, recv), name, args.iter().map(|a| &a.value))
            }
            ExprKind::Prop { recv, name } => {
                let of = self.expr(recv);
                self.member(e, (&of, recv), name, std::iter::empty())
            }
            ExprKind::Index { recv, key } => {
                let (of, key) = (self.expr(recv), self.expr(key));
                self.held(&of, &key, recv, e)
            }
            ExprKind::Tuple(xs) => {
                let vals = self.all(xs);
                let made = Val::made(&vals);
                let is = vals.iter().map(|x| x.is.clone()).collect::<Option<_>>().map(Which::All);
                let fields = (0..).zip(vals).map(|(i, x): (u32, _)| (format!("#{i}"), x)).collect();
                Val { parts: Parts::Fields(fields), is, ..made }
            }
            ExprKind::MapOf(pairs) => {
                let (mut entries, mut made) = (Entries::default(), Val::default());
                for (key, value) in pairs {
                    let (key, val) = (self.expr(key), self.expr(value));
                    let val = Val { at: Some(self.written_at(value)), ..val };
                    made = Val::made([&made, &key, &val]);
                    match key.written {
                        Some(Written::Text(name)) => entries.put(name, val),
                        _ => entries.is_open = true,
                    }
                }
                Val { parts: Parts::Entries(entries), ..made }
            }
            ExprKind::If { cond, then, els } => self.on_condition(cond, Part::Expr(then), Part::Expr(els)),
            ExprKind::Match { scrutinee, arms } => {
                self.on_match(scrutinee, arms.iter().map(|a| (&a.pattern, Part::Expr(&a.value))).collect())
            }
            ExprKind::Else { value, fallback } => {
                let before = (self.steps, self.moved);
                let (val, decides, cut) = self.handled(value);
                let after = (self.steps, self.moved);
                (self.steps, self.moved) = before;
                let fork = self.fork();
                let (steps, first) = (after.0.n - before.0.n, self.first);
                let mut good = self.arm(&fork, &decides, |_| val);
                good.1.steps = Count { n: steps, is_exact: after.0.is_exact || !before.0.is_exact };
                good.1.first = first.filter(|_| steps > 0 || !after.0.is_exact);
                good.1.moved = after.1;
                let bad = self.arm_of(&fork, &decides, (true, false), |t| {
                    // Whoever failed at the first step has taken its number.
                    t.steps.n += steps.min(1);
                    t.cut_at(value.span, cut);
                    t.expr(fallback)
                });
                if bad.1.left.is_some() {
                    self.goes_on_with(&good.0, value.span);
                }
                self.one_of(fork, &decides, vec![good, bad])
            }
            ExprKind::TryCall(x) => {
                let (val, decides, cut) = self.handled(x);
                self.cut_at(x.span, cut);
                Val { parts: Parts::Fields(BTreeMap::from([("#0".into(), val)])), ..Val::of(decides) }
            }
            ExprKind::Block(b) => self.value_of(b),
            ExprKind::Fail(f) => {
                let vals = self.all(f.args.iter().flatten());
                self.left = self.left.max(Some(Left::Fails));
                Val::made(&vals)
            }
            ExprKind::All { branches } => self.beside_each_other(e.span, |t| {
                let mut fields = BTreeMap::new();
                let moved = t.moved;
                for (i, b) in branches.iter().enumerate() {
                    (t.steps, t.moved) = (NONE, moved);
                    t.ended.clear();
                    let val = t.expr(&b.value);
                    fields.insert(b.name.clone().unwrap_or_else(|| format!("#{i}")), val);
                }
                let made = Val::made(fields.values());
                Val { parts: Parts::Fields(fields), ..made }
            }),
            ExprKind::Race { branches, timeout } => self.beside_each_other(e.span, |t| {
                let first = Hangs::on(Why::may(What::Answer, t.at(e.span)));
                let fork = t.fork();
                let mut vals = vec![Val::of(first.clone())];
                for x in branches.iter().map(|b| &b.value).chain(timeout.as_deref()) {
                    t.ended.clear();
                    vals.push(t.arm(&fork, &first, |t| t.expr(x)).0);
                }
                for (x, (val, version)) in t.env.iter_mut().zip(fork.env) {
                    (x.val, x.version) = (val, version);
                }
                t.moved = fork.moved;
                Val::made(&vals)
            }),
            ExprKind::Is { value, pattern, .. } => {
                let val = self.expr(value);
                self.bind(pattern, &val);
                let there = if self.is_plain(pattern) { val.there } else { There::default() };
                Val { there: (self.finds(pattern, there), self.finds(pattern, (there.1, there.0))), ..val.part() }
            }
            ExprKind::Borrow { mutable, place } => {
                let mut out = Val::default();
                for step in &place.path {
                    if let PlaceStep::Index(key) = step {
                        out = Val::made([&out, &self.expr(key)]);
                    }
                }
                match &place.root {
                    PlaceRoot::State(s) => out.hangs.add(&self.state(*s, e.span)),
                    PlaceRoot::Local { name, .. } => {
                        let held = self.env.iter().rev().find(|x| x.name == *name).map(|x| x.val.clone());
                        out = Val::made([&out, &held.unwrap_or_else(|| Val::of(self.unknown(e.span)))]);
                    }
                    PlaceRoot::Device(_) => out.hangs.add(&self.unknown(e.span)),
                }
                if *mutable {
                    self.changes(place, &Val::of(self.unknown(e.span)));
                }
                out
            }
            ExprKind::Lambda(id) => self.kept(*id),
            ExprKind::Binary(op @ (BinOp::And | BinOp::Or | BinOp::Implies), a, b) => {
                let left = self.expr(a);
                let out = self.unless(&left, *op != BinOp::Or, b);
                let there = match op {
                    BinOp::And => (out.there.0, false),
                    BinOp::Or => (false, out.there.1),
                    _ => There::default(),
                };
                Val { there, ..out }
            }
            ExprKind::Unary(UnOp::Not, x) => {
                let val = self.expr(x);
                Val { there: (val.there.1, val.there.0), ..Val::of(val.hangs.reckoned()) }
            }
            ExprKind::Compare(first, links) => {
                // Whether there is one makes nothing of it.
                let is_none = |x: &Expr| matches!(x.kind, ExprKind::Variant { ty, .. } if ty == p.option_type);
                let is_asked = links.iter().any(|(_, x)| is_none(x));
                let mut out = self.expr(first);
                let mut there = There::default();
                for (i, (op, x)) in links.iter().enumerate() {
                    if i > 0 {
                        out = self.unless(&out, false, x);
                        there = There::default();
                        continue;
                    }
                    let val = self.expr(x);
                    there = match op {
                        CmpOp::In => (self.is_of_state(&val, x), false),
                        CmpOp::Eq if is_none(x) => (out.there.1, out.there.0),
                        CmpOp::Ne if is_none(x) => out.there,
                        _ => There::default(),
                    };
                    out = Val::made([&out, &val]);
                }
                let hangs = if is_asked { out.hangs } else { out.hangs.reckoned() };
                Val { there, hangs, ..out }
            }
            ExprKind::List(xs) => {
                let vals = self.all(xs);
                let found = if vals.iter().all(Val::is_same) { Found::Items } else { Found::Made };
                Val { found, ..Val::made(&vals) }
            }
            _ => {
                let mut parts = Vec::new();
                inside(p, e, &mut |x| parts.push(x));
                let made = Val::made(&self.all(parts));
                match &e.kind {
                    // A constant cannot say it, and a try has neither a device nor a hole.
                    ExprKind::Hole { .. } | ExprKind::Atomic { .. } | ExprKind::Device { .. } => {
                        Val::of(made.hangs.with(&self.unknown(e.span)))
                    }
                    ExprKind::Binary(..) | ExprKind::Unary(..) => Val::of(made.hangs.reckoned()),
                    _ => made,
                }
            }
        }
    }

    /// `x` behind `and` or `or`, which is read where `left` says so. Behind `and` the names that it gives stay.
    fn unless(&mut self, left: &Val, stays: bool, x: &'p Expr) -> Val {
        let fork = self.fork();
        let mark = self.env.len();
        let mut names = Vec::new();
        let read = self.arm(&fork, &left.hangs, |t| {
            let val = t.expr(x);
            names.extend(t.env.drain(mark..));
            val
        });
        let not = self.arm(&fork, &left.hangs, |_| Val::default());
        let right = read.0.part();
        // Where both hang on what a step writes, one of them says nothing of the other.
        let there = match (left.hangs.own, read.0.hangs.own) {
            (Some(_), None) => left.there,
            (None, _) => read.0.there,
            _ => There::default(),
        };
        self.one_of(fork, &left.hangs, vec![read, not]);
        if stays {
            self.env.extend(names);
        }
        Val { there, ..Val::made([left, &right]) }
    }

    pub(super) fn one_of(&mut self, fork: Fork, cond: &Hangs, arms: Vec<(Val, Arm)>) -> Val {
        let (vals, ends): (Vec<_>, Vec<_>) = arms.into_iter().unzip();
        let on = vals.into_iter().zip(&ends).filter(|(_, end)| end.left.is_none()).map(|(val, _)| val).collect();
        self.join(fork, cond, ends);
        Val::either(cond, on)
    }

    /// `x`, whose failure is no end of the try. What decides whether it fails, and, where that can be behind a number of
    /// steps that nobody knows, why.
    fn handled(&mut self, x: &'p Expr) -> (Val, Hangs, Option<Why>) {
        let seen = std::mem::take(&mut self.seen);
        let slips = std::mem::replace(&mut self.slips, false);
        let (steps, asked) = (self.steps, self.asked.len());
        let left = self.left;
        self.handled += 1;
        let val = self.expr(x);
        self.handled -= 1;
        self.left = left;
        let mut decides = self.seen.asked().with(&val.hangs.asked());
        let taken = self.steps.n - steps.n;
        let is_exact = self.steps.is_exact || !steps.is_exact;
        // Any step may be refused, for somebody was faster.
        if taken > 0 || !is_exact {
            decides.add(&Hangs::on(Why::may(What::Answer, self.at(x.span))));
        }
        let answered = self.asked[asked..].iter().map(|x| x.at).collect();
        decides.add(&Hangs { answered, ..Hangs::default() });
        let is_cut = taken > 1 || taken == 1 && self.slips || !is_exact;
        let why = Why::may(What::Answer, self.at(x.span));
        self.seen = seen.with(&decides);
        self.slips = slips;
        (val, decides, is_cut.then_some(why))
    }

    /// Steps of which nobody knows which one is done first.
    fn beside_each_other<T>(&mut self, at: Span, f: impl FnOnce(&mut Self) -> T) -> T {
        self.beside += 1;
        let out = self.block_of_steps(at, f);
        self.beside -= 1;
        out
    }

    /// What was done at `at` has failed behind a number of steps that nobody knows, for `why`.
    fn cut_at(&mut self, at: Span, why: Option<Why>) {
        if let Some(why) = why {
            self.steps.is_exact = false;
            self.moved = self.moved.or(Some(Moved::Step(self.at(at), why)));
            self.first.get_or_insert(at);
        }
    }

    /// What a block gives, whose `return` leaves nothing but it.
    pub(super) fn value_of(&mut self, b: &'p Block) -> Val {
        let (left, cut, way) = (self.left.take(), self.cut.clone(), self.way.clone());
        self.way.is_open |= cut.under.moves.is_some();
        (self.cut.under, self.way.under) = (Hangs::default(), Hangs::default());
        let (done, first) = (self.done, self.first.take());
        let (val, several) = self.given_by(b);
        let is_failure = self.left == Some(Left::Fails);
        self.left = left.max(is_failure.then_some(Left::Fails));
        // Who left it early took fewer steps.
        if let Some(under) = several.filter(|_| self.done > done) {
            self.steps.is_exact = false;
            let at = self.first.unwrap_or(b.span);
            self.moved = self.moved.or(under.moves.map(|why| Moved::Step(at, why)));
        }
        self.first = first.or(self.first);
        (self.cut, self.way) = (cut, way);
        val
    }

    /// Reads the body of the task, or of what it calls.
    pub(super) fn whole(&mut self, body: &'p Expr) -> Val {
        if let ExprKind::Block(b) = &body.kind { self.given_by(b).0 } else { self.expr(body) }
    }

    /// Reads a body, for what its `return`s give, and what decides between them if there are several.
    pub(super) fn given_by(&mut self, b: &'p Block) -> (Val, Option<Hangs>) {
        let gives = std::mem::take(&mut self.gives);
        self.block(b);
        let mut given = std::mem::replace(&mut self.gives, gives);
        if given.len() < 2 && self.left.is_some() {
            return (given.pop().map(|(val, _)| val).unwrap_or_default(), None);
        }
        let mut under = Hangs::default();
        given.iter().for_each(|(_, x)| under.add(x));
        let is_several = !given.is_empty();
        let vals = given.into_iter().map(|(val, _)| val).collect();
        (Val::either(&under, vals), is_several.then_some(under))
    }

    /// Where a value is written: that of the `let`, for its name.
    pub(super) fn written_at(&self, e: &Expr) -> Span {
        let of_let = match &e.kind {
            ExprKind::Local(name) => self.env.iter().rev().find(|x| x.name == *name).and_then(|x| x.written),
            _ => None,
        };
        of_let.unwrap_or_else(|| self.at(e.span))
    }

    /// `val`, which `e` reads out of a state. An id that stands there by itself names whatever is meant now, and a number
    /// that a step of this task writes names the next one, and not what was asked for.
    fn read(&self, val: Val, e: &Expr) -> Val {
        let ty = match self.w.typed.ty(e) {
            Some(Type::Option(of)) => Some(&**of),
            of => of,
        };
        let is_id = matches!(ty, Some(Type::Id(_)));
        // A sum of money, a time and a status name nothing.
        let is_name = match ty {
            Some(Type::Int(unit)) => unit.is_none(),
            _ => is_id || matches!(ty, Some(Type::Word(_) | Type::Text | Type::Url)),
        };
        let at = |of: Of| val.spot.clone().map(|spot| Spot { of, ..spot });
        let is_moved_on = at(Of::One).is_some_and(|spot| self.own.iter().any(|x| x.touches(&spot)));
        let whole = at(Of::All).filter(|_| ty.is_some_and(is_many));
        let looked_at = if whole.is_some() {
            whole.clone()
        } else if !self.is_record(ty) {
            val.spot.clone()
        } else {
            // Whether one stands there at all.
            at(Of::All).filter(|_| matches!(self.w.typed.ty(e), Some(Type::Option(_))))
        };
        let val = self.own_value(Val { whole, ..val }, looked_at, e.span);
        let val = if self.is_record(ty) { self.own_record(val, e.span) } else { val };
        match val.hangs.moves {
            Some(why) if is_id && val.is_bare || is_name && is_moved_on => {
                val.chosen(Why { at: self.at(e.span), ..why })
            }
            _ => val,
        }
    }

    /// Whether what is in it is looked at field by field.
    pub(super) fn is_record(&self, ty: Option<&Type>) -> bool {
        match ty {
            Some(Type::Option(of)) => self.is_record(Some(of)),
            Some(Type::Named(t, _)) => matches!(self.p.ty(*t).def, TypeDef::Record(_)),
            Some(Type::Tuple(_)) => true,
            _ => false,
        }
    }

    fn member(
        &mut self,
        e: &'p Expr,
        (of, recv): (&Val, &'p Expr),
        name: &str,
        args: impl Iterator<Item = &'p Expr>,
    ) -> Val {
        match self.w.typed.member(e) {
            Some(Member::Field { .. }) => {
                let name = Name::new(name);
                // The `value` of an entry is what stands there, and no field of it.
                let is_entry = matches!(self.w.typed.ty(recv), Some(Type::Named(t, _)) if *t == self.p.core.ids.entry);
                let val = if is_entry { of.field(name.as_str()) } else { of.its_field(name) };
                let is = val.is.clone().or_else(|| of.which_field(name, &self.w.causes.stands_by));
                return Val { is, ..self.read(val, e) };
            }
            Some(Member::VariantField { .. } | Member::GroupItem(_)) => return of.field(name),
            Some(Member::Decl(DeclRef::Fn(f))) => {
                let mut vals = vec![of.clone()];
                vals.extend(args.map(|x| self.expr(x)));
                return self.func(*f, vals, e);
            }
            _ => {}
        }
        let items = match self.w.typed.ty(recv) {
            Some(Type::List(of) | Type::Set(of) | Type::Array(of, _)) => Some(&**of),
            _ => None,
        };
        let is_many = self.w.typed.ty(recv).is_some_and(is_many);
        let args: Vec<&'p Expr> = args.collect();
        let mut vals = vec![of.part()];
        for x in &args {
            vals.push(match &x.kind {
                // One item after the other, and all of them.
                ExprKind::Lambda(l) if name == "map" => {
                    let why = of.hangs.moves.or(of.hangs.chosen);
                    let item = why.map_or_else(Val::default, |why| self.known_by_itself(items, of, why));
                    self.lambda(*l, Some((of, recv.span, item.each_pass())))
                }
                ExprKind::Lambda(l) => self.lambda(*l, None),
                _ => self.expr(x),
            });
        }
        if let ("get", [_, key]) = (name, &vals[..]) {
            let val = self.held(of, key, recv, e);
            return Val { there: (self.is_of_state(of, recv), false), ..val };
        }
        let made = Val::made(&vals);
        if name == "split" {
            return Val { found: of.found, ..made };
        }
        let Some(why) = made.hangs.moves.or(made.hangs.chosen).filter(|_| is_many) else { return made };
        let why = Why { at: self.at(e.span), ..why };
        // The items of a list that is the same in each try are what they are, whichever of them are chosen.
        let from = if of.is_same() { Found::Items } else { of.found };
        let hangs = Hangs { chosen: of.hangs.chosen, ..made.hangs.clone() };
        let all = |found: Found| Val { found, whole: of.whole.clone(), ..Val::of(hangs.clone()) };
        match name {
            "values" => all(from.min(Found::Values)),
            "entries" => all(from.min(Found::Entries)),
            "distinct" | "filter" | "keys" | "list" | "reversed" | "sort" => all(from),
            "map" => all(if vals[1..].iter().all(|x| x.hangs.moves.is_none()) { Found::Items } else { Found::Made }),
            // What the rows come to is another sum once a step has written to them.
            "sum" if of.whole.as_ref().is_some_and(|x| self.own.iter().any(|w| w.touches(x))) => {
                all(Found::Made).chosen(why)
            }
            "all" | "any" | "contains" | "flat_map" | "fold" | "group_by" | "join" | "sum" | "zip" => all(Found::Made),
            "find" if is_a_lookup(self.p, &args) && vals[1..].iter().all(Val::is_same) => made,
            "find" | "first" | "last" | "max" | "min" => {
                let one = self.known_by_itself(self.w.typed.ty(e), &Val { found: from, ..of.part() }, why);
                self.picked(one, of, e)
            }
            "drop" | "take" => all(from).chosen(why),
            // How many lines an order has is a fact of that order; how many orders there are is often the number of the next.
            "size" if of.spot.is_some() && !of.is_bare => {
                self.read(Val { spot: of.spot.clone(), ..all(Found::Made) }, e)
            }
            _ => made.chosen(why),
        }
    }

    /// Whether `val`, which `e` says, is a map or a set that is a state or a field of one.
    fn is_of_state(&self, val: &Val, e: &Expr) -> bool {
        val.is_bare && val.spot.is_some() && matches!(self.w.typed.ty(e), Some(Type::Map(..) | Type::Set(_)))
    }

    /// `one` of the items of `of`: a number is an item, and the next one is told by it.
    fn picked(&self, mut one: Val, of: &Val, e: &Expr) -> Val {
        let ty = match self.w.typed.ty(e) {
            Some(Type::Option(of)) => Some(&**of),
            of => of,
        };
        one.hangs.pick = of.hangs.own.filter(|_| matches!(ty, Some(Type::Int(_))));
        one
    }

    /// `of[key]`, or `of.get(key)`: what a map holds is looked up, and what stands at a place of a list is chosen by that.
    fn held(&self, of: &Val, key: &Val, recv: &Expr, e: &Expr) -> Val {
        if let (Parts::Entries(Entries { named, is_open: false }), Some(Written::Text(key))) = (&of.parts, &key.written)
            && let Some(Entry { val, is_sure: true, .. }) = named.iter().find(|x| x.name == *key)
        {
            return val.clone();
        }
        // What stands there hangs on the key, and on that place alone and not on all that the map holds.
        let own = key.hangs.own;
        let made = Val::made([of, key]);
        let made = Val { found: of.found, ..Val::of(Hangs { own, pick: None, ..made.hangs }) };
        match (made.hangs.moves.or(made.hangs.chosen), self.w.typed.ty(recv)) {
            (Some(why), Some(Type::List(_))) => {
                let whole = Val { found: if of.is_same() { Found::Items } else { of.found }, ..of.part() };
                let one = self.known_by_itself(self.w.typed.ty(e), &whole, Why { at: self.at(e.span), ..why });
                let one = self.picked(one, of, e);
                if key.hangs.by_pass { one.each_pass() } else { one }
            }
            _ => {
                // Of a map in a map nobody asks which one it is.
                let entry = key.is.clone().filter(|_| of.is_bare);
                let spot = of.spot.clone().map(|x| Spot { entry, ..x });
                self.read(Val { spot, ..made }, e)
            }
        }
    }
}

fn is_many(ty: &Type) -> bool {
    matches!(ty, Type::List(_) | Type::Set(_) | Type::Array(..) | Type::Map(..))
}

/// Whether the one that is looked for is the one whose field is this value: `it.id == id`.
fn is_a_lookup(p: &Program, args: &[&Expr]) -> bool {
    let [Expr { kind: ExprKind::Lambda(id), .. }] = args else { return false };
    let LambdaBody::Expr(Expr { kind: ExprKind::Compare(a, links), .. }) = &p.lambda(*id).body else { return false };
    let [(CmpOp::Eq, b)] = links.as_slice() else { return false };
    let item = &p.lambda(*id).params;
    let is_field = |e: &Expr| match &e.kind {
        ExprKind::Prop { recv, .. } => matches!(&recv.kind, ExprKind::Local(name) if item.contains(name)),
        _ => false,
    };
    let is_of_item = |e: &Expr| item.iter().any(|name| mentions(p, e, *name));
    is_field(a) && !is_of_item(b) || is_field(b) && !is_of_item(a)
}
