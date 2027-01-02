//! Names, values and expressions in plain words. What has no plain words here is quoted as it is written: a paraphrase
//! somebody made up would be believed.

use spec_lang_engine::display::show;
use spec_lang_engine::{Env, Event, Failure, Interp, Source, Value};
use spec_lang_ir::shape::open;
use spec_lang_ir::visit::{exprs_of, walk_expr};
use spec_lang_ir::*;
use spec_lang_types::Checked;

/// `set_limit` is `set limit`, `LastOwner` is `last owner`.
pub(crate) fn words(name: &str) -> String {
    let mut out = String::new();
    let mut before = ' ';
    for c in name.chars() {
        if c == '_' || c == '.' {
            out.push(' ');
        } else if c.is_uppercase() && (before.is_lowercase() || before.is_ascii_digit()) {
            out.push(' ');
            out.extend(c.to_lowercase());
        } else {
            out.extend(c.to_lowercase());
        }
        before = c;
    }
    out.trim().to_string()
}

/// One of what `name` has many of: `orders` is `order`.
pub(crate) fn one_of(name: &str) -> String {
    let all = words(name);
    let ends = |ends: &[&str]| ends.iter().any(|end| all.ends_with(end));
    if let Some(stem) = all.strip_suffix("ies") {
        format!("{stem}y")
    } else if ends(&["sses", "xes", "ches", "shes"]) {
        all[..all.len() - 2].to_string()
    } else if ends(&["s"]) && !ends(&["ss", "us", "is"]) {
        all[..all.len() - 1].to_string()
    } else {
        all
    }
}

/// What somebody does who calls the rule `name`: `accepts`, `sets limit`; `marks done`, where it says what is so then.
fn does(name: &str) -> String {
    // `seats.refill` is what a use of a kind or a type has: `refills seats`.
    if let Some((owner, name)) = name.rsplit_once('.') {
        let (does, owner) = (does(name), words(owner));
        return if does.ends_with('"') { format!("{does} to {owner}") } else { format!("{does} {owner}") };
    }
    let all = words(name);
    let (verb, rest) =
        all.split_once(' ').map_or((all.as_str(), String::new()), |(verb, rest)| (verb, format!(" {rest}")));
    if (verb.ends_with("ed") && !verb.ends_with("eed"))
        || ["done", "paid", "sent", "sold", "lost", "gone", "held"].contains(&verb)
    {
        return format!("marks {all}");
    }
    // No verb: nobody mores.
    if ["more", "less", "up", "down", "next", "back"].contains(&verb) {
        return format!("does \"{all}\"");
    }
    let vowel = |c: char| "aeiou".contains(c);
    let sibilant = ["s", "x", "z", "ch", "sh", "o"].iter().any(|end| verb.ends_with(end));
    let verb = match verb.strip_suffix('y') {
        Some(stem) if !stem.ends_with(vowel) => format!("{stem}ies"),
        _ if sibilant => format!("{verb}es"),
        _ => format!("{verb}s"),
    };
    verb + &rest
}

/// `a`, `a and b`, `a, b and c`.
pub(crate) fn listed(all: &[String]) -> String {
    match all {
        [] => String::new(),
        [one] => one.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// The items of a list that is not empty.
fn in_order(all: &[String]) -> String {
    if let [one] = all { format!("only {one}") } else { format!("{}, in this order", listed(all)) }
}

/// Text as it is written, for what has no words.
pub(super) fn quoted(text: &str) -> String {
    format!("`{}`", text.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// What a law calls a moment of the trace it speaks of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Moment {
    /// `t.states.all(s => ..)`: a world.
    World,
    /// `t.steps.all(s => ..)`: a step, with a world before and one after.
    Step,
}

/// Parameters whose name says no more than the number does.
const NUMBERS: [&str; 5] = ["no", "id", "n", "nr", "number"];

/// Whether a value says by itself what the parameter `name` is: `user 2` for `user`, and an id for a single letter.
fn says_it(name: &str, v: &str) -> bool {
    let of = v.split_once(' ').filter(|(_, no)| no.bytes().all(|b| b.is_ascii_digit())).map(|(of, _)| of);
    let name = words(name);
    v == name || of.is_some_and(|of| of == name || name.len() == 1)
}

/// `day 3`, but `user 2` for a `user`.
fn named((name, v): (&str, String)) -> String {
    if says_it(name, &v) { v } else { format!("{} {v}", words(name)) }
}

/// `, to bob, with today and priority high`: what is called today is what is given for it.
fn with<'a>(args: impl Iterator<Item = (&'a str, String)>) -> String {
    let joins = |param: &str| ["to", "from", "into", "at", "in", "on", "by", "for", "of", "until"].contains(&param);
    let (joined, others): (Vec<_>, Vec<_>) = args.partition(|(param, _)| joins(param));
    let joined = joined.into_iter().map(|x| format!(", {}", named(x))).collect::<String>();
    let others: Vec<String> = others.into_iter().map(named).collect();
    if others.is_empty() { joined } else { format!("{joined}, with {}", listed(&others)) }
}

/// One program in words.
#[derive(Clone, Copy)]
pub(super) struct English<'p> {
    pub(super) program: &'p Checked,
    pub(super) p: &'p Program,
    /// The name of the moment that is spoken of.
    pub(super) moment: Option<(&'p str, Moment)>,
}

impl<'p> English<'p> {
    pub(super) fn of(program: &'p Checked) -> Self {
        English { program, p: &program.prog, moment: None }
    }

    /// Who does what: `ana accepts "t1"`, `somebody adds "milk", with priority high`. The caller is the parameter `by`.
    /// A number alone does not say what it counts: `user 1 promotes org 1, with user 2`.
    fn act(&self, rule: RuleId, args: Vec<(&str, String)>) -> String {
        let name = &self.p.rule(rule).info.name;
        let acts = |param: &str| param == "by" && !self.is_amount(rule);
        let (by, others): (Vec<_>, Vec<_>) = args.into_iter().partition(|(param, _)| acts(param));
        let who = by.into_iter().next().map_or_else(|| "somebody".to_string(), |(_, who)| who);
        let mut others = others.into_iter();
        let is_told = |param: &str, v: &str| !v.starts_with(|c: char| c.is_ascii_digit()) || NUMBERS.contains(&param);
        let first =
            others.next().map(|(param, v)| if is_told(param, &v) { v } else { format!("{} {v}", words(param)) });
        let first = first.map(|first| format!(" {first}")).unwrap_or_default();
        format!("{who} {}{first}{}", does(name), with(others))
    }

    /// A call as it is written: constants by their names.
    pub(super) fn call(&self, r: RuleId, args: &Args) -> String {
        let rule = self.p.rule(r);
        let given = rule.params.iter().zip(args.iter()).filter_map(|(x, a)| {
            let a = a.as_ref()?;
            let has_name = matches!(a.kind, ExprKind::Const(_) | ExprKind::Local(_));
            Some((x.name.as_str(), if has_name { self.expr(a) } else { self.who(r, x, self.expr_of(&x.ty, a)) }))
        });
        self.act(r, given.collect())
    }

    /// Whether the `by` of a rule says how much and not who: nobody counts with a caller.
    fn is_amount(&self, rule: RuleId) -> bool {
        let is_by = |x: &Expr| matches!(&x.kind, ExprKind::Local(name) if *name == "by");
        let mut counts = false;
        for e in exprs_of(self.p, DeclRef::Rule(rule)) {
            walk_expr(self.p, e, &mut |x| {
                if let ExprKind::Binary(BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod, a, b) = &x.kind
                {
                    counts |= is_by(a) || is_by(b);
                }
            });
        }
        counts
    }

    /// `user 4`: whoever acts and has no name goes by the type.
    fn who(&self, rule: RuleId, x: &Param, v: String) -> String {
        match &x.ty {
            _ if x.name != "by" || self.is_amount(rule) => v,
            // An id says itself what it is of.
            Ty::Id(_) => v,
            Ty::Named(t, _) => format!("{} {v}", self.of_type(*t)),
            _ => format!("caller {v}"),
        }
    }

    /// A step that nobody called: `ring runs by itself`.
    pub(super) fn by_itself(&self, e: &Event) -> String {
        let Source::Rule(r) = e.source else { return self.event(e) };
        let rule = self.p.rule(r);
        let given = rule.params.iter().zip(&e.args).map(|(x, v)| (x.name.as_str(), self.given_to(x, v)));
        format!("{} runs by itself{}", words(&rule.info.name), with(given))
    }

    /// A call that was made.
    pub(super) fn event(&self, e: &Event) -> String {
        match e.source {
            Source::Rule(r) => {
                let rule = self.p.rule(r);
                let given = rule.params.iter().zip(&e.args);
                let given = given.map(|(x, v)| (x.name.as_str(), self.who(r, x, self.given_to(x, v))));
                self.act(r, given.collect())
            }
            Source::Deadline { flow, .. } => format!("the time of {} runs out", words(&self.p.flow(flow).info.name)),
        }
    }

    /// By the name of the error and its data, for one that has no sentence.
    pub(super) fn refused(&self, name: &str, data: &[String]) -> String {
        let with = if data.is_empty() { String::new() } else { format!(" ({})", data.join(", ")) };
        format!("it is refused: {}{with}", words(name))
    }

    pub(super) fn passed(&self, nanos: i128) -> String {
        format!("{} pass", self.value(&Value::Time(nanos)))
    }

    pub(super) fn failure(&self, f: &Failure) -> String {
        let fields: &[Field] = match f.ty.map(|t| &self.p.ty(t).def) {
            Some(TypeDef::Record(fields)) => fields,
            _ => &[],
        };
        self.sentence(f).unwrap_or_else(|| self.refused(&f.name, &self.each(fields, &f.data)))
    }

    /// The refusal that a check expects. Its data can hang on what the check did before, and then it is told as written.
    pub(super) fn expected(&self, f: &spec_lang_ir::Failure) -> String {
        let is_fixed = f.args.iter().flatten().all(|a| self.is_fixed(a));
        let raise = || Interp::new(self.program).and_then(|mut it| it.failure(&mut Env::default(), f)).ok();
        let raised = is_fixed.then(raise).flatten();
        let data = || f.args.iter().flatten().map(|a| self.expr(a)).collect::<Vec<_>>();
        raised.and_then(|raised| self.sentence(&raised)).unwrap_or_else(|| self.refused(&f.error.name, &data()))
    }

    /// Whether it is the same in any world: it reads no state, and calls nobody who may.
    fn is_fixed(&self, e: &Expr) -> bool {
        let mut is_fixed = true;
        walk_expr(self.p, e, &mut |x| {
            is_fixed &= match &x.kind {
                ExprKind::State(_) | ExprKind::EffectRead(_) | ExprKind::CallValue { .. } => false,
                ExprKind::Call { callee, .. } => !matches!(callee, Callee::Fn(_) | Callee::Rule(_) | Callee::Effect(_)),
                _ => true,
            };
        });
        is_fixed
    }

    /// What the program says to whoever is refused so.
    fn sentence(&self, f: &Failure) -> Option<String> {
        let sentence = Interp::new(self.program).ok()?.sentence(f)?;
        Some(format!("it is refused: {sentence}"))
    }

    /// What one of a type is called: `user` for a `UserId`.
    fn of_type(&self, t: TypeId) -> String {
        let name = words(&self.p.ty(t).info.name);
        name.strip_suffix(" id").unwrap_or(&name).to_string()
    }

    /// A value from where these labels are, as [`Self::value`]: of a labelled one only that it is.
    pub(super) fn value_as(&self, labels: LabelSet, v: &Value) -> String {
        self.hidden(labels).unwrap_or_else(|| self.value(v))
    }

    fn hidden(&self, labels: LabelSet) -> Option<String> {
        match labels {
            LabelSet { secret: true, .. } => Some("a secret".into()),
            LabelSet { pii: true, .. } => Some("a private value".into()),
            LabelSet::NONE => None,
        }
    }

    /// A value in a place of the type `ty` with these labels on it.
    fn placed(&self, on: &[Label], ty: &Ty, v: &Value) -> String {
        self.hidden(self.p.labels_of(on, ty)).unwrap_or_else(|| self.typed(Some(ty), v))
    }

    /// The argument for `x`.
    pub(super) fn given_to(&self, x: &Param, v: &Value) -> String {
        self.hidden(self.p.labels_of_param(x)).unwrap_or_else(|| self.typed(Some(&x.ty), v))
    }

    /// The value of each of these fields.
    fn each(&self, fields: &[Field], xs: &[Value]) -> Vec<String> {
        let one = |(i, x): (usize, &Value)| match fields.get(i) {
            Some(f) => self.placed(&f.labels, &f.ty, x),
            None => self.value(x),
        };
        xs.iter().enumerate().map(one).collect()
    }

    /// The labels of the type of a record or a variant.
    fn type_of(&self, t: TypeId) -> LabelSet {
        LabelSet::of(&self.p.ty(t).info.labels)
    }

    /// A value as somebody says it.
    pub(super) fn value(&self, v: &Value) -> String {
        self.typed(None, v)
    }

    /// The same of a value whose type is known: an id goes by what it is of, `user 1`.
    pub(super) fn typed(&self, ty: Option<&Ty>, v: &Value) -> String {
        let ty = ty.map(|ty| open(self.p, ty).0);
        let ty = ty.as_deref();
        let item = ty.and_then(|ty| if let Ty::Set(x) | Ty::Option(x) = ty { Some(&**x) } else { ty.item() });
        let all = |xs: &mut dyn Iterator<Item = &Value>| xs.map(|x| self.typed(item, x)).collect::<Vec<_>>();
        match v {
            Value::Id(n) => format!("{} {n}", if let Some(Ty::Id(of)) = ty { self.brand(of) } else { "id".into() }),
            Value::Unit => "nothing".into(),
            Value::Bool(b) => if *b { "true" } else { "false" }.into(),
            Value::List(xs) if xs.is_empty() => "empty".into(),
            Value::Set(xs) if xs.is_empty() => "empty".into(),
            Value::Map(xs) if xs.is_empty() => "empty".into(),
            Value::List(xs) => in_order(&all(&mut xs.iter())),
            Value::Set(xs) => format!("exactly {}", listed(&all(&mut xs.iter()))),
            Value::Map(xs) => {
                let key = ty.and_then(Ty::key);
                let each = xs.iter().map(|(k, x)| format!("{}: {}", self.typed(key, k), self.typed(item, x)));
                format!("[{}]", each.collect::<Vec<_>>().join("; "))
            }
            Value::Record(t, _) | Value::Variant(t, ..) if !self.type_of(*t).is_empty() => {
                self.value_as(self.type_of(*t), v)
            }
            Value::Record(t, xs) => match &self.p.ty(*t).def {
                TypeDef::Record(fields) => held(&self.p.ty(*t).info.name, fields, self.each(fields, xs)),
                _ => quoted(&show(self.p, v)),
            },
            Value::Variant(t, tag, xs) if *t == self.p.option_type => {
                if *tag == NONE_TAG {
                    "nothing".into()
                } else {
                    listed(&all(&mut xs.iter()))
                }
            }
            Value::Variant(t, tag, xs) => match &self.p.ty(*t).def {
                TypeDef::Sum(vs) => vs
                    .get(*tag as usize)
                    .map_or_else(|| quoted(&show(self.p, v)), |v| held(&v.name, &v.fields, self.each(&v.fields, xs))),
                _ => quoted(&show(self.p, v)),
            },
            Value::Failure(f) => self.failure(f),
            v => show(self.p, v),
        }
    }

    fn brand(&self, of: &Brand) -> String {
        match of {
            Brand::Type(t) => self.of_type(*t),
            Brand::Name(name) => words(name),
            Brand::Param(_) => "id".into(),
        }
    }

    /// `Id(1)` where one of the type `ty` stands.
    fn expr_of(&self, ty: &Ty, e: &Expr) -> String {
        let id = if let ExprKind::Call { callee: Callee::Id, args, .. } = &e.kind { args.first() } else { None };
        match (ty, id) {
            (Ty::Id(of), Some(Some(no))) => format!("{} {}", self.brand(of), self.expr(no)),
            _ => self.expr(e),
        }
    }

    /// The entry of a state under a key that was made.
    pub(super) fn entry_of(&self, state: StateId, key: &Value) -> String {
        self.entry(state, &self.typed(self.p.state(state).ty.key(), key))
    }

    /// The entry of a state under a key as it is written.
    pub(super) fn entry_at(&self, state: StateId, key: &Expr) -> String {
        let of = self.p.state(state).ty.key();
        self.entry(state, &of.map_or_else(|| self.expr(key), |ty| self.expr_of(ty, key)))
    }

    /// The entry `key` of a state: `order 1`.
    fn entry(&self, state: StateId, key: &str) -> String {
        let one = one_of(&self.p.state(state).info.name);
        // `seat (org 1, user 2)` says already what it is.
        let says_so = key.strip_prefix(one.as_str()).is_some_and(|rest| rest.starts_with(' '));
        if says_so { key.to_string() } else { format!("{one} {key}") }
    }

    /// `order 1 has day 3 and paid true`, `order 1 is gone`.
    pub(super) fn is(&self, what: &str, v: &Expr) -> String {
        if let ExprKind::Call { callee: Callee::Record(t), args, .. } = &v.kind
            && let TypeDef::Record(fields) = &self.p.ty(*t).def
        {
            let each = self.given(fields.iter().map(|f| f.name.as_str()).collect(), args);
            if !each.is_empty() {
                return has(what, each);
            }
        }
        format!("{what} is {}", self.expr(v))
    }

    /// [`Self::is`] of a value.
    pub(super) fn is_now(&self, what: &str, is: &str, ty: Option<&Ty>, v: &Value) -> String {
        if let Value::Record(t, xs) = v
            && let TypeDef::Record(fields) = &self.p.ty(*t).def
            && !xs.is_empty()
            && self.type_of(*t).is_empty()
        {
            return has(what, fields.iter().map(|f| f.name.as_str()).zip(self.each(fields, xs)).collect());
        }
        format!("{what} {is} {}", self.typed(ty, v))
    }

    /// Of an expression that is a world at the moment spoken of: when that is.
    fn when(&self, e: &Expr) -> Option<&'static str> {
        let (name, moment) = self.moment?;
        let is_it = |e: &Expr| matches!(&e.kind, ExprKind::Local(n) if n == name);
        match (&e.kind, moment) {
            (ExprKind::Local(_), Moment::World) if is_it(e) => Some(""),
            (ExprKind::Prop { recv, name }, Moment::Step) if is_it(recv) => match name.as_str() {
                "before" => Some(" before"),
                "after" => Some(" after"),
                _ => None,
            },
            _ => None,
        }
    }

    /// Whether this is the moment itself, or its step: only what a world holds has words.
    fn is_moment(&self, e: &Expr) -> bool {
        self.when(e).is_some() || matches!((&e.kind, self.moment), (ExprKind::Local(n), Some((name, _))) if n == name)
    }

    /// An expression inside another: in brackets where the words alone would not say what belongs together.
    fn part(&self, e: &Expr) -> String {
        let is_open = match &e.kind {
            ExprKind::Binary(..) => true,
            ExprKind::Method { name, .. } => name == "all" || name == "any",
            _ => false,
        };
        match self.said(e) {
            Some(text) if is_open => format!("({text})"),
            Some(text) => text,
            None => quoted(self.p.snippet(e.span)),
        }
    }

    /// The left of an operator that goes from left to right: the same operator there needs no brackets.
    fn left(&self, op: BinOp, e: &Expr) -> String {
        match &e.kind {
            ExprKind::Premise(holds) => self.left(op, holds),
            ExprKind::Binary(same, ..) if *same == op => self.expr(e),
            _ => self.part(e),
        }
    }

    /// What an expression says: `the number of orders`, `order 1 is paid`.
    pub(super) fn expr(&self, e: &Expr) -> String {
        self.said(e).unwrap_or_else(|| quoted(self.p.snippet(e.span)))
    }

    fn said(&self, e: &Expr) -> Option<String> {
        let p = self.p;
        let all = |xs: &[Expr]| xs.iter().map(|x| self.expr(x)).collect::<Vec<_>>();
        Some(match &e.kind {
            ExprKind::Unit => "nothing".into(),
            ExprKind::Bool(b) => b.to_string(),
            ExprKind::Int(n) => n.to_string(),
            ExprKind::Num(_) | ExprKind::Text(_) | ExprKind::Lit(_) => p.snippet(e.span).to_string(),
            ExprKind::Local(_) if self.is_moment(e) => return None,
            ExprKind::Local(name) => words(name),
            ExprKind::Const(c) => words(&p.constant(*c).info.name),
            ExprKind::State(s) => words(&p.state(*s).info.name),
            ExprKind::Variant { ty, tag } if *ty == p.option_type && *tag == NONE_TAG => "nothing".into(),
            ExprKind::Variant { ty, tag } => words(&self.variant(*ty, *tag)?.name),
            ExprKind::Unary(UnOp::Neg, x) => format!("-{}", self.said(x)?),
            ExprKind::Unary(UnOp::Not, x) => match &x.kind {
                ExprKind::Compare(a, rest) => match &rest[..] {
                    [(CmpOp::In, b)] => format!("{} is not in {}", self.expr(a), self.expr(b)),
                    _ => format!("it is not so that {}", self.expr(x)),
                },
                _ => format!("it is not so that {}", self.part(x)),
            },
            ExprKind::Binary(op, a, b) => {
                let (a, b) = (self.left(*op, a), self.part(b));
                match op {
                    BinOp::And => format!("{a}, and {b}"),
                    BinOp::Or => format!("{a}, or {b}"),
                    BinOp::Implies => format!("if {a}, then {b}"),
                    BinOp::Add => format!("{a} + {b}"),
                    BinOp::Sub => format!("{a} - {b}"),
                    BinOp::Mul => format!("{a} times {b}"),
                    _ => return None,
                }
            }
            ExprKind::Compare(a, rest) if let Some(both) = self.of_two_claims(a, rest) => both,
            ExprKind::Compare(first, rest) => {
                let mut left = self.part(first);
                let mut links = Vec::new();
                for (op, right) in rest {
                    let right = self.part(right);
                    links.push(format!("{left} {} {right}", compared(*op)));
                    left = right;
                }
                links.join(", and ")
            }
            ExprKind::Prop { recv, name } => match self.when(recv) {
                Some(when) if self.is_state(name) => format!("{}{when}", words(name)),
                _ if self.is_moment(recv) || self.is_moment(e) => return None,
                _ if name == "size" && self.holds_many(recv) => format!("the number of {}", self.part(recv)),
                _ => format!("the {} of {}", words(name), self.part(recv)),
            },
            ExprKind::Index { recv, key } => match &recv.kind {
                ExprKind::State(s) if matches!(self.p.state(*s).ty.key(), Some(Ty::Id(_))) => self.entry_at(*s, key),
                ExprKind::State(s) => self.entry(*s, &self.part(key)),
                ExprKind::Prop { recv: moment, name } if self.is_state(name) && self.when(moment).is_some() => {
                    format!("{} {}{}", one_of(name), self.part(key), self.when(moment).unwrap_or_default())
                }
                _ if self.is_moment(recv) => return None,
                _ => format!("{} of {}", self.part(key), self.part(recv)),
            },
            ExprKind::Method { recv, name, args } if name == "all" || name == "any" => {
                let [Arg { value, .. }] = &args[..] else { return None };
                let ExprKind::Lambda(l) = &value.kind else { return None };
                let l = p.lambda(*l);
                let ([param], LambdaBody::Expr(body)) = (&l.params[..], &l.body) else { return None };
                if param == "it" {
                    return None;
                }
                let of = if name == "all" { "every" } else { "some" };
                format!("for {of} {} in {}: {}", words(param), self.part(recv), self.expr(body))
            }
            ExprKind::Method { recv, name, args } if name == "sum" && args.is_empty() => {
                format!("the sum of {}", self.part(recv))
            }
            ExprKind::EffectRead(x) => format!("what {} shows", words(&p.effect_name(*x)).replace(" text", "")),
            ExprKind::Is { value, pattern, .. } => match &**pattern {
                Pattern::Variant { ty, tag, args, .. } if args.iter().all(|a| matches!(a.pattern, Pattern::Wild)) => {
                    format!("{} is {}", self.expr(value), words(&self.variant(*ty, *tag)?.name))
                }
                _ => return None,
            },
            ExprKind::Tuple(xs) => format!("({})", all(xs).join(", ")),
            ExprKind::List(xs) if xs.is_empty() => "empty".into(),
            ExprKind::List(xs) => in_order(&all(xs)),
            ExprKind::SetOf(xs) if xs.is_empty() => "empty".into(),
            ExprKind::SetOf(xs) => format!("exactly {}", listed(&all(xs))),
            ExprKind::MapOf(xs) if xs.is_empty() => "empty".into(),
            ExprKind::MapOf(xs) => {
                let each = xs.iter().map(|(k, v)| format!("{}: {}", self.expr(k), self.expr(v)));
                format!("[{}]", each.collect::<Vec<_>>().join("; "))
            }
            ExprKind::Range { lo, hi, inclusive } => {
                let end = if *inclusive { "to" } else { "up to, but without," };
                format!("{} {end} {}", self.expr(lo), self.expr(hi))
            }
            ExprKind::Call { callee, args, .. } => self.called(callee, args)?,
            _ => return None,
        })
    }

    /// `(paid == all) == (lost < 5)`: whether one is so is compared with whether the other is, and `is` says that of things.
    fn of_two_claims(&self, a: &Expr, rest: &[(CmpOp, Expr)]) -> Option<String> {
        let [(op @ (CmpOp::Eq | CmpOp::Ne), b)] = rest else { return None };
        let is_claim = |e: &Expr| match &e.kind {
            ExprKind::Compare(..) | ExprKind::Is { .. } | ExprKind::Unary(UnOp::Not, _) => true,
            ExprKind::Binary(op, ..) => matches!(op, BinOp::And | BinOp::Or | BinOp::Implies),
            ExprKind::Method { name, .. } => name == "all" || name == "any",
            _ => false,
        };
        let holds = match (&a.kind, &b.kind) {
            (ExprKind::Bool(holds), _) if is_claim(b) => Some((b, *holds)),
            (_, ExprKind::Bool(holds)) if is_claim(a) => Some((a, *holds)),
            _ => None,
        };
        if let Some((claim, holds)) = holds {
            let is_so = holds == (*op == CmpOp::Eq);
            return Some(if is_so { self.expr(claim) } else { format!("it is not so that {}", self.part(claim)) });
        }
        let both = if *op == CmpOp::Eq { "exactly when" } else { "or else, and never both," };
        (is_claim(a) || is_claim(b)).then(|| format!("{} {both} {}", self.part(a), self.part(b)))
    }

    fn called(&self, callee: &Callee, args: &Args) -> Option<String> {
        let p = self.p;
        let holds = |name: &str, fields: &[Field]| {
            bracketed(name, self.given(fields.iter().map(|f| f.name.as_str()).collect(), args))
        };
        Some(match callee {
            Callee::Rule(r) => self.call(*r, args),
            Callee::Fn(f) => {
                let f = p.func(*f);
                let given = f.params.iter().zip(args.iter());
                let each = given.filter_map(|(x, a)| Some((x.name.as_str(), self.expr_of(&x.ty, a.as_ref()?))));
                bracketed(&f.info.name, each.collect())
            }
            Callee::Record(t) => match &p.ty(*t).def {
                TypeDef::Record(fields) => holds(&p.ty(*t).info.name, fields),
                _ => return None,
            },
            Callee::Id => format!("id {}", self.expr(args.first()?.as_ref()?)),
            Callee::Variant(t, _) if *t == p.option_type => self.given(vec!["value"], args).pop()?.1,
            Callee::Variant(t, tag) => {
                let v = self.variant(*t, *tag)?;
                holds(&v.name, &v.fields)
            }
            _ => return None,
        })
    }

    /// The arguments that are written, by name.
    fn given<'n>(&self, names: Vec<&'n str>, args: &Args) -> Vec<(&'n str, String)> {
        names.into_iter().zip(args.iter()).filter_map(|(name, a)| Some((name, self.expr(a.as_ref()?)))).collect()
    }

    fn variant(&self, t: TypeId, tag: u32) -> Option<&Variant> {
        if let TypeDef::Sum(vs) = &self.p.ty(t).def { vs.get(tag as usize) } else { None }
    }

    /// Whether this is a state, as it is or at a moment, that holds entries: its size is their number.
    fn holds_many(&self, e: &Expr) -> bool {
        let is_many = |s: &StateDecl| matches!(s.ty, Ty::Map(..) | Ty::Set(..) | Ty::List(..));
        match &e.kind {
            ExprKind::State(s) => is_many(self.p.state(*s)),
            ExprKind::Prop { recv, name } if self.when(recv).is_some() => {
                self.p.states.iter().filter(|s| s.info.name == *name).all(is_many)
            }
            _ => false,
        }
    }

    fn is_state(&self, name: &str) -> bool {
        self.p.states.iter().any(|s| s.info.name == name)
    }

    /// The values of a type: `from 1 to 9`, `any title`.
    pub(super) fn any(&self, ty: &Ty) -> String {
        match ty {
            Ty::Int => "any whole number".into(),
            Ty::Text => "any text".into(),
            Ty::Bool => "true or false".into(),
            Ty::Named(t, _) => format!("any {}", words(&self.p.ty(*t).info.name)),
            Ty::Id(of) => format!("any {} id", self.brand(of)),
            Ty::Option(inner) => format!("{} or nothing", self.any(inner)),
            ty => match ty {
                Ty::Range(r) if r.base == Ty::Int && r.whole().is_ok() => {
                    let (lo, hi) = r.whole().unwrap_or_default();
                    format!("anything from {lo} to {}", if r.inclusive { hi } else { hi - 1 })
                }
                ty => format!("any {}", quoted(&spec_lang_engine::display::show_ty(self.p, ty))),
            },
        }
    }
}

/// `order (day 3, paid true)`: by name, so that nothing depends on the order.
fn bracketed(name: &str, each: Vec<(&str, String)>) -> String {
    let each: Vec<String> = each.into_iter().map(named).collect();
    if each.is_empty() { words(name) } else { format!("{} ({})", words(name), each.join(", ")) }
}

fn held(name: &str, fields: &[Field], values: Vec<String>) -> String {
    bracketed(name, fields.iter().map(|f| f.name.as_str()).zip(values).collect())
}

fn has(what: &str, each: Vec<(&str, String)>) -> String {
    let each: Vec<String> = each.into_iter().map(named).collect();
    format!("{what} has {}", listed(&each))
}

fn compared(op: CmpOp) -> &'static str {
    match op {
        CmpOp::Eq => "is",
        CmpOp::Ne => "is not",
        CmpOp::Lt => "is less than",
        CmpOp::Le => "is at most",
        CmpOp::Gt => "is more than",
        CmpOp::Ge => "is at least",
        CmpOp::In => "is in",
    }
}
