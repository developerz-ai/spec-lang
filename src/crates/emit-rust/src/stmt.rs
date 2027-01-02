//! Statements, blocks, places. A `return` leaves the innermost block expression: the Rust function or closure
//! when that block is its body (`return Ok(v)`), else a labelled block (`break 'b v`).

use crate::atomic::Access;
use crate::code::{As, Code, Fx, Target, declared, of_word, uses, word};
use crate::cx::{Cx, given_anew};
use crate::names::{bare, ident};
use crate::pat::Does;
use crate::undo::{Change, Root, Step, Writes, assignable, ends_in_word, field_name, walk_into};
use spec_lang_ir::StateId;
use spec_lang_lir::node::{Block, Expected, Expr, ExprKind, Place, PlaceRoot, PlaceStep, Stmt, StmtKind};
use spec_lang_lir::{DTy, LTy, Prim, TypeDef, walk};

impl Fx<'_, '_> {
    /// A block expression's value.
    pub fn block_value(&mut self, b: &Block) -> Code {
        let mut out = Vec::new();
        let gives_stored = std::mem::take(&mut self.gives_stored);
        let gives_told = std::mem::replace(&mut self.gives_told, self.is_told);
        let text = if nested_return(&b.stmts) {
            let l = self.label();
            self.targets.push(Target::Label(l.clone()));
            let tail = self.stmts(&b.stmts, &mut out);
            self.targets.pop();
            let tail = self.tail(tail, &b.stmts, &b.ty);
            format!("{l}: {{ {} {tail} }}", out.join(" "))
        } else {
            let tail = self.stmts(&b.stmts, &mut out);
            // Alone it needs no block; but a part of something is read there, and not lent.
            if let (Some(alone), []) = (&tail, out.as_slice())
                && !(alone.place && alone.text.contains('.'))
            {
                (self.gives_stored, self.gives_told) = (gives_stored, gives_told);
                return Code { place: false, ..alone.clone() };
            }
            let tail = self.tail(tail, &b.stmts, &b.ty);
            format!("{{ {} {tail} }}", out.join(" "))
        };
        (self.gives_stored, self.gives_told) = (gives_stored, gives_told);
        guess(text, self.has_m)
    }

    /// The body of a Rust function or closure returning `R<ty>`: statements ending in `Ok(..)`.
    pub fn fn_body(&mut self, b: &Block, ty: &LTy) -> Vec<String> {
        let mut out = Vec::new();
        self.targets.push(Target::Fn);
        self.ends = true;
        let gives_told = std::mem::replace(&mut self.gives_told, true);
        let tail = self.stmts(&b.stmts, &mut out);
        self.gives_told = gives_told;
        self.targets.pop();
        match tail {
            Some(c) => out.push(crate::code::given(&c.text, ty)),
            None if stops(&b.stmts) => {}
            None if matches!(ty, LTy::Unit | LTy::Never) => out.push("Ok(())".into()),
            None => out.push(crate::code::ok(&no_value())),
        }
        out
    }

    /// The value a block ends with: its last top-level `return`, else `()`.
    fn tail(&mut self, tail: Option<Code>, stmts: &[Stmt], ty: &LTy) -> String {
        match tail {
            Some(c) => c.text,
            None if stops(stmts) => String::new(),
            None if matches!(ty, LTy::Unit | LTy::Never) => String::new(),
            None => no_value(),
        }
    }

    /// Prints statements up to the first top-level `return`, whose value it gives back.
    fn stmts(&mut self, stmts: &[Stmt], out: &mut Vec<String>) -> Option<Code> {
        let picks = self.picks.clone();
        let tail = self.placed(false, |f| f.in_scope(stmts, out));
        self.picks = picks;
        tail
    }

    fn in_scope(&mut self, stmts: &[Stmt], out: &mut Vec<String>) -> Option<Code> {
        let ends = std::mem::take(&mut self.ends);
        let mut lets = Vec::new();
        let mut tail = None;
        for (i, s) in stmts.iter().enumerate() {
            if let StmtKind::Let { name, .. } = &s.kind {
                let from = out.len();
                self.stmt(s, &stmts[i + 1..], out);
                let n = ident(name);
                let head = format!("let {n}:");
                if let Some(i) = (from..out.len()).find(|i| out[*i].starts_with(&head)) {
                    lets.push((i, n));
                }
                continue;
            }
            if let StmtKind::Return(v) = &s.kind {
                let c = match v {
                    Some(e) => self.given_back(e),
                    None => Code::lit("()"),
                };
                out.extend(c.pre.iter().cloned());
                tail = Some(c);
                break;
            }
            if let Some(c) = self.answered(&stmts[i..]) {
                out.extend(c.pre.iter().cloned());
                tail = Some(c);
                break;
            }
            self.ends = ends && i + 1 == stmts.len() && stops(&stmts[i..]);
            self.stmt(s, &stmts[i + 1..], out);
        }
        // A local nothing reads is declared so.
        for (i, n) in lets {
            let read = out[i + 1..].iter().any(|l| uses(l, &n)) || tail.as_ref().is_some_and(|c| uses(&c.text, &n));
            if !read && n != "_" {
                out[i] = out[i].replacen(&format!("let {n}:"), &format!("let _{}:", bare(&n)), 1);
            }
        }
        tail
    }

    /// The value of a `return`, as the function gives it.
    pub fn given_back(&mut self, e: &Expr) -> Code {
        let c = self.placed(self.gives_told, |f| f.value(e));
        if self.gives_stored { self.stored(c, &e.ty) } else { c }
    }

    /// Statements inside others: a `return` among them leaves what they stand in.
    pub fn nested(&mut self, b: &Block) -> String {
        let mut out = Vec::new();
        let ends = self.ends;
        if let Some(c) = self.stmts(&b.stmts, &mut out) {
            out.push(if ends { crate::code::ok(&c.text) } else { self.ret(&c.text) });
        }
        out.join(" ")
    }

    fn ret(&self, v: &str) -> String {
        match self.targets.last() {
            // A block there reads like the one that is left.
            Some(Target::Label(l)) if v.starts_with('{') => format!("break {l} ({v});"),
            Some(Target::Label(l)) => format!("break {l} {v};"),
            _ => format!("return {};", crate::code::ok(v)),
        }
    }

    /// One statement; `rest` is what comes after it in its block.
    fn stmt(&mut self, s: &Stmt, rest: &[Stmt], out: &mut Vec<String>) {
        let ends = std::mem::take(&mut self.ends);
        if let StmtKind::Assign { place, .. } | StmtKind::Mutate { place, .. } = &s.kind
            && let PlaceRoot::Local(name) = &place.root
        {
            self.written.push(ident(name));
        }
        match &s.kind {
            StmtKind::Let { name, value, .. } if self.is_picked(name, value, rest) => {
                let c = self.picked(value);
                out.extend(c.pre.iter().cloned());
                let LTy::List(item) = &value.ty else { return };
                out.push(format!("let {}: Vec<&{}> = {};", ident(name), self.ty(item), c.text));
                self.picks.insert(ident(name));
            }
            StmtKind::Let { name, ty, check, value, .. } => {
                self.picks.remove(&ident(name));
                let c = self.told(value);
                out.extend(c.pre.iter().cloned());
                if matches!(ty, LTy::Never) {
                    out.push(format!("{};", c.text));
                    return;
                }
                let n = ident(name);
                let mt = if walk::locals(rest).written.contains(name) { "mut " } else { "" };
                out.push(format!("let {mt}{n}: {} = {};", self.ty(ty), c.text));
                if let Some(d) = check {
                    out.extend(self.check(d, &n, &format!("`{name}`")));
                }
            }
            StmtKind::Assign { place, value } => {
                let v = self.told(value);
                self.assign(place, v, out);
            }
            StmtKind::Mutate { place, op, args, was } => match Access::of(*op) {
                Some(access) => self.step(place, access, args, was.as_deref(), out),
                None => self.mutate(place, *op, args, out),
            },
            StmtKind::Expr(e) => {
                let c = self.expr(e);
                out.extend(c.pre.iter().cloned());
                if c.text == "()" {
                    return;
                }
                if ends && c.text.starts_with("return ") {
                    out.push(crate::code::ok(&c.text));
                } else if matches!(e.ty, LTy::Unit | LTy::Never) || c.text.ends_with('?') {
                    out.push(format!("{};", c.text));
                } else {
                    out.push(format!("let _ = {};", c.text));
                }
            }
            StmtKind::Return(v) => {
                let c = match v {
                    Some(e) => self.placed(self.gives_told, |f| f.value(e)),
                    None => Code::lit("()"),
                };
                out.extend(c.pre.iter().cloned());
                out.push(self.ret(&c.text));
            }
            StmtKind::Assert(e) => {
                let c = self.value(e);
                out.extend(c.pre.iter().cloned());
                out.push(format!("rt::assert({})?;", c.text));
            }
            StmtKind::For { var, iter, body, .. } => {
                let is_picked = self.holds_picks(iter);
                let c = self.untyped(iter);
                out.extend(c.pre.iter().cloned());
                let n = ident(var);
                // The items of what stays as it is while the loop runs are lent, each to its turn.
                if let LTy::List(item) | LTy::Set(item) = &iter.ty
                    && c.place
                    && !c.m
                    && stays(iter, body)
                {
                    let is_lent = !self.cx.copy(item) && !given_anew(body).contains(var);
                    let around = self.lent.clone();
                    if is_lent {
                        self.lent.insert(n.clone(), As::Whole)
                    } else {
                        self.lent.remove(&n)
                    };
                    let body = self.nested(body);
                    self.lent = around;
                    let one = declared(&n, &body);
                    let (one, own) = match (is_lent || !uses(&body, &n), self.cx.copy(item)) {
                        (true, _) => (one, String::new()),
                        (_, true) => (format!("&{one}"), String::new()),
                        _ => (one, format!("let {n} = {n}.to_owned();")),
                    };
                    let items = if is_picked { format!("{}.iter().copied()", c.receiver()) } else { c.reference() };
                    out.push(format!("for {one} in {items} {{ {own} {body} }}"));
                    return;
                }
                // A state's list that the body leaves as it is: each item is copied in its turn, and never the list.
                if let LTy::List(item) = &iter.ty
                    && self.is_left_alone(iter, body)
                {
                    let body = self.nested(body);
                    let at = self.tmp();
                    let own = if self.cx.copy(item) { "copied" } else { "cloned" };
                    let one = declared(&n, &body);
                    out.push(format!("let mut {at} = 0;"));
                    let next = format!("{}.get({at}).{own}()", c.receiver());
                    out.push(format!("while let Some({one}) = {next} {{ {at} += 1; {body} }}"));
                    return;
                }
                let body = self.nested(body);
                let items = crate::prim::array(&c.text).unwrap_or_else(|| c.taken());
                out.push(format!("for {} in {items} {{ {body} }}", declared(&n, &body)));
            }
            StmtKind::While { cond, body } => {
                let head = match cond.kind {
                    ExprKind::Bool(true) => "loop".to_string(),
                    _ => format!("while {}", self.value(cond).seal()),
                };
                let body = self.nested(body);
                out.push(format!("{head} {{ rt::budget::turn()?; {body} }}"));
            }
            StmtKind::If { cond, then, els } => {
                // `if a { if b { .. } }` is one question, and so is a third in it.
                let (mut asked, mut then) = (vec![cond], then);
                while let (None, [Stmt { kind: StmtKind::If { cond, then: inner, els: None }, .. }]) =
                    (els, &then.stmts[..])
                    && self.value(cond).pre.is_empty()
                {
                    asked.push(cond);
                    then = inner;
                }
                if asked.len() > 1 {
                    let c = self.all(&asked);
                    out.extend(c.pre.iter().cloned());
                    out.push(format!("if {} {{ {} }}", c.text, self.nested(then)));
                    return;
                }
                // An empty first branch leaves the opposite question and the second one.
                let (c, then, els) = match els {
                    Some(b) if then.stmts.is_empty() => (self.opposite(cond), b, &None),
                    _ => (self.condition(cond), then, els),
                };
                out.extend(c.pre.iter().cloned());
                self.ends = ends;
                let t = self.nested(then);
                match els {
                    Some(b) => {
                        self.ends = ends;
                        let f = self.nested(b);
                        let f = if b.stmts.len() == 1 && f.starts_with("if ") { f } else { format!("{{ {f} }}") };
                        out.push(format!("if {} {{ {t} }} else {f}", c.text));
                    }
                    None => out.push(format!("if {} {{ {t} }}", c.text)),
                }
            }
            StmtKind::Match { scrutinee, arms } => {
                let does = |b| if ends { Does::End(b) } else { Does::Run(b) };
                let arms: Vec<_> = arms.iter().map(|a| (&a.pat, does(&a.body))).collect();
                let c = self.arms(scrutinee, &arms);
                out.extend(c.pre);
                out.push(c.text);
            }
            StmtKind::Expect { subject, expect } => {
                let sub = self.shown_value(subject);
                let got = self.tmp();
                out.push(format!("let {got} = rt::settle({})?;", crate::code::caught(&sub)));
                match expect {
                    Expected::Value(e) => {
                        let w = self.told(e);
                        out.extend(w.pre.iter().cloned());
                        out.push(format!("rt::expect_value({got}, {})?;", w.text));
                    }
                    Expected::Fail { name, args } => {
                        let items = args.iter().map(|a| self.shown_value(a)).collect();
                        let (pre, items) = self.args(items, false);
                        out.extend(pre);
                        let data: Vec<String> = items.iter().map(|c| format!("{}.show()", c.receiver())).collect();
                        out.push(format!("rt::expect_fail({got}, {name:?}, vec![{}])?;", data.join(", ")));
                    }
                }
            }
        }
    }

    /// A value bound to a temporary unless simple.
    pub fn bind(&mut self, c: Code, out: &mut Vec<String>) -> String {
        out.extend(c.pre.iter().cloned());
        if c.simple && !c.m {
            return c.text;
        }
        let t = self.tmp();
        out.push(format!("let {t} = {};", c.text));
        t
    }

    pub fn keys(&mut self, place: &Place, out: &mut Vec<String>) -> Vec<String> {
        walk::keys(place)
            .map(|e| {
                let c = self.value(e);
                self.bind(c, out)
            })
            .collect()
    }

    /// The value for a write, then the place's keys. `alone`: nothing but the write needs the value, so it stands in
    /// the write itself, unless something between the two has to happen after it.
    fn value_and_keys(
        &mut self,
        place: &Place,
        change: Change,
        v: Code,
        alone: bool,
        out: &mut Vec<String>,
    ) -> (String, Vec<String>) {
        let keys: Vec<Code> = walk::keys(place).map(|e| self.value(e)).collect();
        let plain = keys.iter().all(|k| k.simple && !k.m && k.pre.is_empty()) && self.unchecked(place.key.as_ref());
        // `m.set_x(..)` has the machine: its arguments may read it, not change it. Of a local the way to an item has it.
        let free = match self.root_of(place) {
            Ok(_) => !borrows_machine(&v.text),
            Err(local) => !lends_an_item(place, change) || !uses(&v.text, &ident(local)),
        };
        let value = if alone && plain && free {
            out.extend(v.pre.iter().cloned());
            v.text
        } else {
            self.bind(v, out)
        };
        (value, keys.into_iter().map(|k| self.bind(k, out)).collect())
    }

    pub fn assign(&mut self, place: &Place, v: Code, out: &mut Vec<String>) {
        if let ([], PlaceRoot::Local(n), true) = (place.path.as_slice(), &place.root, self.unchecked(place.asks())) {
            out.extend(v.pre.iter().cloned());
            // No `+=` is written for a `Float` of the runtime.
            let is_float = *place.ty.bare() == LTy::Float;
            out.push(if is_float { format!("{} = {};", ident(n), v.text) } else { assigned(&ident(n), &v.text) });
            return;
        }
        let alone = place.around.is_empty() && self.unchecked(place.asks());
        let (value, keys) = self.value_and_keys(place, Change::Set, v, alone, out);
        self.store(place, &keys, &value, out);
    }

    fn unchecked(&self, d: Option<&DTy>) -> bool {
        d.is_none_or(|d| self.cx.trivial(d))
    }

    /// An operation on the collection at a place: in place when nothing but the item it adds needs a check, else on
    /// a copy that is checked and stored whole.
    fn mutate(&mut self, place: &Place, op: Prim, args: &[Expr], out: &mut Vec<String>) {
        if let ([a], Some(change)) = (args, self.in_place(place, op)) {
            let v = self.told(a);
            let check = place.check.as_ref().and_then(|d| self.added(d, change));
            // `remove(&x)` looks at a value that stands for itself.
            let stands = v.atomic || !matches!(change, Change::Take | Change::Remove);
            let (value, keys) = self.value_and_keys(place, change, v, check.is_none() && stands, out);
            if let Some(d) = check {
                out.extend(self.check(&d, &value, &format!("a write to {}", self.place_name(place))));
            }
            self.write(place, &keys, change, &value, out);
            return;
        }
        let mut vals = Vec::new();
        for a in args {
            let c = self.value(a);
            vals.push((self.bind(c, out), a.ty.clone()));
        }
        let keys = self.keys(place, out);
        let cur = self.tmp();
        out.push(format!("let {cur} = {};", self.owned(self.read(place, &keys), &place.ty).text));
        let mut items = vec![(Code { place: true, copy: self.cx.copy(&place.ty), ..Code::lit(cur) }, place.ty.clone())];
        items.extend(
            vals.into_iter().map(|(t, ty)| (Code { place: true, copy: self.cx.copy(&ty), ..Code::lit(t) }, ty)),
        );
        let new = self.prim_on(op, items, &place.ty);
        let v = self.tmp();
        out.extend(new.pre.iter().cloned());
        out.push(format!("let {v} = {};", new.text));
        self.store(place, &keys, &v, out);
    }

    /// The change `op` makes at the place without looking at the rest of the collection. The items already there are
    /// of their type, unless a claim says more of the whole or reads what may have changed since. An added item is
    /// checked before a lookup on the way could fail, so such a place has none.
    pub fn in_place(&self, place: &Place, op: Prim) -> Option<Change> {
        let change = Change::of(op)?;
        let alone = match &place.check {
            Some(d) if !self.cx.trivial(d) => {
                !self.cx.dty_m(d)
                    && self.whole(d).is_some()
                    && (self.added(d, change).is_none() || walk::keys(place).next().is_none())
            }
            _ => true,
        };
        (alone && place.around.is_empty()).then_some(change)
    }

    /// A collection's declared type through its aliases, when no claim is on the whole of it.
    fn whole<'d>(&self, d: &'d DTy) -> Option<&'d DTy>
    where
        Self: 'd,
    {
        match d {
            DTy::Named(t) => match &self.cx.lir.ty(*t).def {
                TypeDef::Alias { of } => self.whole(of),
                _ => None,
            },
            DTy::List(_) | DTy::Set(_) | DTy::Map(..) => Some(d),
            _ => None,
        }
    }

    /// The declared type an item added by `change` to a collection of type `d` must meet.
    fn added(&self, d: &DTy, change: Change) -> Option<DTy> {
        match (self.whole(d)?, change) {
            (DTy::List(x), Change::Push) | (DTy::Set(x), Change::Insert) if !self.cx.trivial(x) => Some((**x).clone()),
            _ => None,
        }
    }

    fn place_name(&self, place: &Place) -> String {
        match &place.root {
            PlaceRoot::State(s) => self.cx.lir.state(*s).info.qualified.clone(),
            PlaceRoot::Local(n) => n.clone(),
        }
    }

    /// Writes `value` at the place, its keys already evaluated: the value and the key are checked against their
    /// types; then, where a type around the place has a claim, that part is changed apart, held against its claims
    /// and stored whole; else the value is written in place.
    fn store(&mut self, place: &Place, keys: &[String], value: &str, out: &mut Vec<String>) {
        let what = format!("a write to {}", self.place_name(place));
        if let Some(d) = place.asks() {
            out.extend(self.check(d, value, &what));
        }
        if let (Some(d), Some(k)) = (&place.key, keys.last()) {
            out.extend(self.check(d, k, &what));
        }
        let Some(outermost) = place.around.iter().map(|(depth, _)| *depth as usize).min() else {
            self.write(place, keys, Change::Set, value, out);
            return;
        };
        let (to_part, inside) = place.path.split_at(outermost);
        let whole = Place { path: to_part.to_vec(), ..place.clone() };
        let (part_keys, inner_keys) = keys.split_at(walk::keys(&whole).count());
        let part = self.tmp();
        out.push(format!("let mut {part} = {};", self.read(&whole, part_keys).taken()));
        let steps: Vec<Step> = inside.iter().map(Step::of).collect();
        out.push(self.write_local(&part, &steps, inner_keys, Change::Set, value));
        for (depth, claim) in &place.around {
            let to_claimed = Place { path: inside[..*depth as usize - outermost].to_vec(), ..place.clone() };
            let claimed = self.read_from(&part, &to_claimed, inner_keys);
            let claimed = if self.cx.is_claim_lent(*claim) { claimed.reference() } else { claimed.taken() };
            let (module, name) = (self.cx.lir.claim(*claim).module, self.cx.names.claim(*claim));
            let path = self.cx.names.path(self.module, module, name);
            let m = if self.cx.claim_m(*claim) { "m, " } else { "" };
            out.push(format!("rt::claim(rt::holds({path}({m}{claimed}))?, {what:?})?;"));
        }
        self.write(&whole, part_keys, Change::Set, &part, out);
    }

    /// The write itself: the machine's method for it, or the local's place.
    fn write(&mut self, place: &Place, keys: &[String], change: Change, value: &str, out: &mut Vec<String>) {
        let path: Vec<Step> = place.path.iter().map(Step::of).collect();
        out.push(match self.root_of(place) {
            Err(local) => self.write_local(&ident(local), &path, keys, change, value),
            Ok(root) => {
                let kept = as_kept(self.cx, &path, value);
                let (method, fails) = Writes::method(self.cx, root, path, change);
                let args: Vec<&str> = keys.iter().map(String::as_str).chain([kept.as_str()]).collect();
                format!("m.{method}({}){};", args.join(", "), if fails { "?" } else { "" })
            }
        });
    }

    /// What a write to the place changes: a part of the machine, or a local.
    fn root_of<'p>(&self, place: &'p Place) -> Result<Root, &'p str> {
        match &place.root {
            PlaceRoot::State(s) => Ok(Root::State(*s)),
            PlaceRoot::Local(n) => {
                let kept = self.kept.as_ref().filter(|(local, _)| local == n);
                kept.map(|(_, root)| root.clone()).ok_or(n.as_str())
            }
        }
    }

    /// Whether the value is a state, or a part of one, that nothing in the loop's body can write.
    fn is_left_alone(&self, iter: &Expr, body: &Block) -> bool {
        state_of(iter).is_some_and(|s| !self.cx.facts.block(body).writes.contains(&s))
    }

    fn write_local(&self, root: &str, path: &[Step], keys: &[String], change: Change, value: &str) -> String {
        let (at, _) = walk_into(self.cx, root, path, keys);
        match (change, path.split_last()) {
            (Change::Set, Some((Step::Key, to_map))) => {
                let (map, _) = walk_into(self.cx, root, to_map, keys);
                format!("{map}.insert({}, {value});", keys.last().map_or("", String::as_str))
            }
            (Change::Set, last) => {
                let boxed = matches!(last, Some((Step::Field(ty, i), _)) if self.cx.is_boxed(*ty, None, *i));
                let place = assignable(self.cx, root, path, keys);
                let value = as_kept(self.cx, path, value);
                // A local record moved out of cannot be written behind its pointer: the pointer is made again.
                if boxed { format!("{at} = Box::new({value});") } else { format!("{place} = {value};") }
            }
            (Change::Push, _) => format!("{at}.push({value});"),
            (Change::Insert, _) => format!("{at}.insert({value});"),
            (Change::Take | Change::Remove, _) => {
                // A parameter is lent already, and by nothing that is changed here.
                let lent = value.strip_suffix(".to_owned()").filter(|n| self.lent.get(*n) == Some(&As::Slice));
                lent.map_or_else(|| format!("{at}.remove(&{value});"), |n| format!("{at}.remove({n});"))
            }
            // A step of its own: `Fx::step`.
            (Change::Atomic(_), _) => String::new(),
        }
    }

    /// The place as an expression, keys already evaluated: a missing key or index fails `Missing`.
    fn read(&self, place: &Place, keys: &[String]) -> Code {
        let root = match &place.root {
            PlaceRoot::State(s) => format!("m.{}", self.cx.state(*s)),
            PlaceRoot::Local(n) => ident(n),
        };
        self.read_from(&root, place, keys)
    }

    /// The place that its path leads to from `root`.
    fn read_from(&self, root: &str, place: &Place, keys: &[String]) -> Code {
        let mut cur = Code { place: true, ..Code::lit(root) };
        let mut keys = keys.iter();
        for step in &place.path {
            let (atomic, text) = match step {
                PlaceStep::Field { ty, index } => {
                    let field = format!("{}.{}", cur.receiver(), field_name(self.cx, *ty, *index));
                    if self.cx.is_word(*ty, *index) {
                        cur = Code { copy: true, ..Code::val(of_word(&field)) };
                        continue;
                    }
                    (true, if self.cx.is_boxed(*ty, None, *index) { format!("(*{field})") } else { field })
                }
                PlaceStep::MapKey(_) => {
                    let key = keys.next().map_or("", String::as_str);
                    (false, format!("*rt::list::map_at({}, &{key})?", cur.reference()))
                }
                PlaceStep::ListIndex(_) | PlaceStep::ArrayIndex(_) => {
                    let family = if matches!(step, PlaceStep::ArrayIndex(_)) { "array" } else { "list" };
                    let index = keys.next().map_or("", String::as_str);
                    (false, format!("*rt::{family}::at({}, {index})?", cur.reference()))
                }
            };
            cur = Code { text, atomic, ..cur };
        }
        cur
    }
}

/// Whether nothing in the loop's body changes what it goes over: a local's part, or a constant's.
fn stays(iter: &Expr, body: &Block) -> bool {
    match &iter.kind {
        ExprKind::Field { recv, .. } => stays(recv, body),
        ExprKind::Local(n) => !walk::assigned(body).contains(n),
        ExprKind::Const(_) => true,
        _ => false,
    }
}

/// The value as the place at the end of the path keeps it.
fn as_kept(cx: &Cx<'_>, path: &[Step], value: &str) -> String {
    if ends_in_word(cx, path) { word(value) } else { value.to_string() }
}

/// The state that the value is, or is a part of.
fn state_of(e: &Expr) -> Option<StateId> {
    match &e.kind {
        ExprKind::State(s) => Some(*s),
        ExprKind::Field { recv, .. } => state_of(recv),
        _ => None,
    }
}

/// Whether the write calls a method of what it finds in a collection, `rt::item(&mut xs, 0)?.push(..)`, so that nothing in
/// the call can read the collection. An assignment works out its right side first.
fn lends_an_item(place: &Place, change: Change) -> bool {
    let to = match (change, place.path.split_last()) {
        (Change::Set, Some((PlaceStep::MapKey(_), to_map))) => to_map,
        (Change::Set, _) => return false,
        _ => &place.path[..],
    };
    to.iter().any(|step| !matches!(step, PlaceStep::Field { .. }))
}

/// Whether the text needs the machine to itself, so that it cannot stand in a call of one of the machine's methods.
fn borrows_machine(text: &str) -> bool {
    uses(&text.replace("m.world.", "").replace("m.kernel.", ""), "m")
}

/// Whether control never comes to the end of the statements: only a `return` leaves `while true`.
fn stops(list: &[Stmt]) -> bool {
    list.iter().any(|s| match &s.kind {
        StmtKind::While { cond, .. } => matches!(cond.kind, ExprKind::Bool(true)),
        StmtKind::If { then, els: Some(els), .. } => stops(&then.stmts) && stops(&els.stmts),
        StmtKind::Match { arms, .. } => !arms.is_empty() && arms.iter().all(|a| stops(&a.body.stmts)),
        _ => walk::diverges(std::slice::from_ref(s)),
    })
}

/// `n = value;`, or `n += 1;` when the value is `n + 1`.
fn assigned(n: &str, value: &str) -> String {
    let sign = match syn::parse_str(value) {
        Ok(syn::Expr::Binary(b)) => match b.op {
            syn::BinOp::Add(_) => "+",
            syn::BinOp::Sub(_) => "-",
            syn::BinOp::Mul(_) => "*",
            _ => return format!("{n} = {value};"),
        },
        _ => return format!("{n} = {value};"),
    };
    let first = value.strip_prefix(&format!("{n} {sign} "));
    let last = value.strip_suffix(&format!(" {sign} {n}")).filter(|_| sign != "-");
    // `n + 1 - k` ends with another sign, and what is before `+ n` may too.
    let whole = |rest: &&str| !matches!(syn::parse_str(rest), Ok(syn::Expr::Binary(_)));
    match first.filter(whole).or(last.filter(whole)) {
        Some(other) => format!("{n} {sign}= {other};"),
        None => format!("{n} = {value};"),
    }
}

fn no_value() -> String {
    "return Err(rt::stop(\"E-RUNTIME\", \"the block ended without a value\"))".into()
}

/// Whether the text of a printed block touches `m` or can halt, read from the text itself.
fn guess(text: String, has_m: bool) -> Code {
    let m = has_m && (text.contains("m.") || text.contains("(m") || text.contains(" m,") || text.contains("m)"));
    let fail = text.contains('?') || text.contains("Err(");
    Code { m, fail, ..Code::val(text) }
}

/// A `return` inside an `if`, `for` or `while` of these statements (not inside a nested block expression).
fn nested_return(stmts: &[Stmt]) -> bool {
    stmts.iter().any(|s| !matches!(s.kind, StmtKind::Return(_)) && walk::returns(std::slice::from_ref(s)))
}
