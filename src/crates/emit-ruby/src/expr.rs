//! Expressions. Evaluation order is the LIR's: Ruby evaluates a receiver, then its arguments left to right,
//! which is the order every node here is written in.

use crate::code::{self, AND, ATOM, LOW, OR, UNARY};
use crate::gen_::{Fx, R};
use crate::names;
use crate::prim::{is_float, may_leave};
use spec_lang_emit::Text;
use spec_lang_ir::{FnId, RuleId, TypeId};
use spec_lang_lir::node::*;
use spec_lang_lir::pending;
use spec_lang_lir::{DTy, Info, LTy, Param, Prim, TypeDef};
use spec_lang_syntax::Span;

impl Fx<'_> {
    pub(crate) fn expr(&mut self, e: &Expr) -> R<Text> {
        Ok(match &e.kind {
            ExprKind::Unit => Text::atom("nil"),
            ExprKind::Bool(b) => Text::atom(b.to_string()),
            // An index into the program's patterns.
            ExprKind::Int(n) if e.ty == LTy::Regex => Text::atom(format!("Spec::Patterns.at({n})")),
            ExprKind::Int(n) if *n < 0 => Text::new(n.to_string(), UNARY),
            ExprKind::Int(n) => Text::atom(code::int(*n)),
            ExprKind::Text(t) => Text::atom(code::string(t)),
            ExprKind::Float(x) if x.get() < 0.0 => Text::new(code::float(*x), UNARY),
            ExprKind::Float(x) => Text::atom(code::float(*x)),
            ExprKind::Bytes(all) => Text::atom(code::bytes(all)),
            ExprKind::Interp(parts) => self.interp(parts)?,
            ExprKind::Local(n) => Text::atom(self.lookup(n, e.span)?),
            ExprKind::Const(c) => Text::atom(self.callee(&self.g.lir.constant(*c).info, false)),
            ExprKind::State(s) => Text::atom(self.callee(&self.g.lir.state(*s).info, false)),
            ExprKind::Variant { ty, tag } => Text::atom(self.variant_ref(*ty, *tag)),
            ExprKind::Some(x) => code::call("Spec::Some.new", &[self.expr(x)?.s]),
            ExprKind::None => Text::atom("Spec::NONE"),
            ExprKind::Construct { ty, tag, args } => self.construct(e, *ty, *tag, args)?,
            ExprKind::CallFn { func, args } => self.call_fn(e, *func, args)?,
            ExprKind::CallRule { rule, args } => self.call_rule(e, *rule, args)?,
            ExprKind::Effect { handler, name, args, .. } => {
                let mut all = self.effect_head(*handler, name);
                for a in args {
                    all.push(self.expr(a)?.s);
                }
                code::call("Spec.effect", &all)
            }
            ExprKind::EffectRead { handler, name, .. } => code::call("Spec.effect", &self.effect_head(*handler, name)),
            ExprKind::Prim { op: Prim::MapEntries, args, .. } => self.entries(e, args)?,
            ExprKind::Prim { op, args, fits, .. } => {
                let given = if *fits { self.fitting(*op, args)? } else { self.prim(*op, args)? };
                match e.ty {
                    LTy::Word(w) if may_leave(*op) => Text::atom(self.checked(&DTy::Word(w), given.s, op.name())?),
                    _ => given,
                }
            }
            ExprKind::Lambda(l) => self.lambda(e.span, l)?,
            ExprKind::CallLambda { callee, args } => {
                let f = self.expr(callee)?.at(ATOM);
                let args = self.exprs(args)?;
                code::call(&format!("{f}.call"), &args)
            }
            ExprKind::Field { recv, ty, index, .. } => {
                let member = self.member(*ty, None, *index);
                Text::atom(format!("{}.{member}", self.expr(recv)?.at(ATOM)))
            }
            ExprKind::VariantField { recv, ty, name, by_tag } => self.variant_field(recv, *ty, name, by_tag)?,
            ExprKind::WorldState { recv, state } => {
                let member = self.g.names.world.get(state.index()).cloned().unwrap_or_default();
                Text::atom(format!("{}.{member}", self.expr(recv)?.at(ATOM)))
            }
            ExprKind::EventArg { recv, name, .. } => {
                Text::atom(format!("{}.arg({})", self.expr(recv)?.at(ATOM), code::string(name)))
            }
            ExprKind::With { recv, ty, changes } => self.with(recv, *ty, changes)?,
            ExprKind::Is { value, pat } => self.is(value, pat)?,
            ExprKind::If { .. } | ExprKind::Match { .. } | ExprKind::Block(_) | ExprKind::Else { .. } => {
                let lines = self.value_lines(e)?;
                wrap(lines)
            }
            ExprKind::Logic { op: Logic::Implies, left, right } => {
                let l = self.negated(left)?;
                let r = self.expr(right)?;
                Text::new(code::chain(&[l.at(OR), r.at(OR + 1)], "||"), OR)
            }
            ExprKind::Logic { op, .. } => {
                // `a and b and c` is one chain: its operands side by side, or one per line.
                let mut operands = Vec::new();
                self.operands(e, *op, &mut operands)?;
                let (word, prec) = if *op == Logic::And { ("&&", AND) } else { ("||", OR) };
                Text::new(code::chain(&operands, word), prec)
            }
            ExprKind::Compare { first, links } => self.compare(first, links)?,
            ExprKind::Fail { name, args, .. } => self.fail(name, args)?,
            ExprKind::Hole(h) => code::call("Spec.hole!", &[code::string(h)]),
            ExprKind::Tuple(xs) => Text::atom(code::list("Spec::Tuple", "[", &self.exprs(xs)?, "]")),
            ExprKind::List(xs) => Text::atom(code::list("", "[", &self.exprs(xs)?, "]")),
            ExprKind::SetOf(xs) if xs.is_empty() => Text::atom("Spec::Sets::EMPTY"),
            ExprKind::SetOf(xs) => {
                let items = code::list("", "[", &self.exprs(xs)?, "]");
                code::call("Spec::Sets.of", &[items])
            }
            ExprKind::MapOf(pairs) if pairs.is_empty() => Text::atom("Spec::Maps::EMPTY"),
            ExprKind::MapOf(pairs) => {
                let mut items = Vec::new();
                for (k, v) in pairs {
                    items.push(format!("[{}, {}]", self.expr(k)?.s, self.expr(v)?.s));
                }
                code::call("Spec::Maps.of", &[code::list("", "[", &items, "]")])
            }
            ExprKind::Range { lo, hi, inclusive } => self.range(lo, hi, *inclusive)?,
            ExprKind::Step { .. }
            | ExprKind::Await { .. }
            | ExprKind::Look { .. }
            | ExprKind::All { .. }
            | ExprKind::Race { .. } => self.task_node(e)?,
            ExprKind::Project { value, path } => {
                let value = self.expr(value)?.at(ATOM);
                Text::atom(self.access(&value, path))
            }
            ExprKind::Engine { op, args } => self.engine(e.span, *op, args)?,
            ExprKind::Cast(x) => self.cast(x, &e.ty)?,
            ExprKind::Liveness { trace, here, within, pred } => {
                self.liveness(trace, here.as_deref(), within.as_deref(), pred)?
            }
            ExprKind::TryCall(x) => {
                let tried = self.in_block(|fx| fx.value_lines(x))?;
                code::block("Spec.outcome", &[], &tried)
            }
            ExprKind::Emit { .. }
            | ExprKind::Start { .. }
            | ExprKind::ToData(_)
            | ExprKind::FromData { .. }
            | ExprKind::Iter { .. } => return Err(self.g.unsupported(e.span, pending::name(&e.kind))),
        })
    }

    /// `r.with(x: 1)`.
    fn with(&mut self, recv: &Expr, ty: TypeId, changes: &[(u32, Expr)]) -> R<Text> {
        let recv = self.expr(recv)?.at(ATOM);
        let mut items = Vec::new();
        for (i, x) in changes {
            let member = self.member(ty, None, *i);
            items.push(keyword(&member, &self.expr(x)?.s));
        }
        Ok(code::call(&format!("{recv}.with"), &items))
    }

    /// `x` as a value of the type `to`.
    fn cast(&mut self, x: &Expr, to: &LTy) -> R<Text> {
        let given = self.expr(x)?;
        Ok(match to {
            LTy::Word(w) if x.ty != *to => Text::atom(self.checked(&DTy::Word(*w), given.s, "a number")?),
            LTy::Date => code::call("Spec::Type::DATE.check", &[given.s, code::string("a sum")]),
            _ => given,
        })
    }

    fn fail(&mut self, name: &str, args: &[Expr]) -> R<Text> {
        let mut all = vec![code::string(name)];
        all.extend(self.exprs(args)?);
        all.extend(self.types_of(args).map(|types| format!("types: {types}")));
        Ok(code::call("Spec.fail!", &all))
    }

    /// `Spec.within(5_000_000_000, t, from: s) { |w| w.is_open }`, `Spec.eventually(t) { .. }`.
    fn liveness(&mut self, trace: &Expr, here: Option<&Expr>, within: Option<&Expr>, pred: &Expr) -> R<Text> {
        let head = if within.is_some() { "Spec.within" } else { "Spec.eventually" };
        let mut args = Vec::new();
        for x in within.into_iter().chain([trace]) {
            args.push(self.expr(x)?.s);
        }
        if let Some(from) = here {
            args.push(format!("from: {}", self.expr(from)?.s));
        }
        self.with_block(&code::call(head, &args).s, pred)
    }

    /// `lo..=hi` or `lo..<hi`. Ruby has no Range of what does not always compare, as a Float does not.
    pub(crate) fn range(&mut self, lo: &Expr, hi: &Expr, inclusive: bool) -> R<Text> {
        let named = *lo.ty.bare() != LTy::Int;
        let (lo, hi) = (self.expr(lo)?, self.expr(hi)?);
        if named {
            return Ok(code::call("Spec::Interval.new", &[lo.s, hi.s, inclusive.to_string()]));
        }
        Ok(Text::atom(format!("({}{}{})", lo.at(ATOM), if inclusive { ".." } else { "..." }, hi.at(ATOM))))
    }

    /// The types of a refusal's data, where one of its values does not say its own.
    pub(crate) fn types_of(&self, data: &[Expr]) -> Option<String> {
        let types: Vec<Option<String>> = data.iter().map(|x| self.shown_as(&x.ty)).collect();
        let named = |t: Option<String>| t.unwrap_or_else(|| "nil".into());
        types
            .iter()
            .any(Option::is_some)
            .then(|| code::list("", "[", &types.into_iter().map(named).collect::<Vec<_>>(), "]"))
    }

    fn operands(&mut self, e: &Expr, op: Logic, out: &mut Vec<String>) -> R<()> {
        match &e.kind {
            ExprKind::Logic { op: o, left, right } if *o == op => {
                self.operands(left, op, out)?;
                let prec = if op == Logic::And { AND } else { OR };
                out.push(self.expr(right)?.at(prec + 1));
            }
            _ => out.push(self.expr(e)?.at(if op == Logic::And { AND } else { OR })),
        }
        Ok(())
    }

    /// `not e`, with `==` and `!=` turned round where `e` is one of them.
    fn negated(&mut self, e: &Expr) -> R<Text> {
        use spec_lang_lir::Prim;
        match &e.kind {
            ExprKind::Prim { op: Prim::Eq, args, .. } => self.prim(Prim::Ne, args),
            ExprKind::Prim { op: Prim::Ne, args, .. } => self.prim(Prim::Eq, args),
            ExprKind::Prim { op: Prim::Not, args, .. } if args.len() == 1 => self.expr(&args[0]),
            _ => Ok(Text::new(format!("!{}", self.expr(e)?.at(ATOM)), UNARY)),
        }
    }

    pub(crate) fn exprs(&mut self, xs: &[Expr]) -> R<Vec<String>> {
        xs.iter().map(|x| self.expr(x).map(|c| c.s)).collect()
    }

    fn effect_head(&self, handler: spec_lang_ir::HandlerId, name: &str) -> Vec<String> {
        let h = self.g.lir.handler(handler);
        let op = name.rsplit('.').next().unwrap_or(name);
        vec![code::string(&format!("{}.{}", h.library, h.name)), format!(":{op}")]
    }

    /// A field of a sum's value: a variant without it stops.
    fn variant_field(&mut self, recv: &Expr, ty: TypeId, name: &str, by_tag: &[Option<u32>]) -> R<Text> {
        let members: Vec<Option<String>> =
            (0..).zip(by_tag).map(|(tag, i)| i.map(|i| self.member(ty, Some(tag), i))).collect();
        let recv = self.expr(recv)?;
        if let Some(Some(member)) = members.first()
            && members.iter().all(|m| m.as_ref() == Some(member))
        {
            return Ok(Text::atom(format!("{}.{member}", recv.at(ATOM))));
        }
        let by_tag: Vec<String> =
            members.iter().map(|m| m.as_ref().map_or("nil".into(), |m| format!(":{m}"))).collect();
        Ok(code::call("Spec.field", &[recv.s, code::string(name), format!("[{}]", by_tag.join(", "))]))
    }

    /// The Ruby member of field `index` of a record (`tag` none) or of a variant.
    pub(crate) fn member(&self, ty: TypeId, tag: Option<u32>, index: u32) -> String {
        let lir = self.g.lir;
        if ty == lir.option_type {
            return "value".into();
        }
        if ty == lir.result_type {
            return if tag == Some(spec_lang_ir::ERR_TAG) { "error".into() } else { "value".into() };
        }
        self.g.names.members(ty, tag)[index as usize].clone()
    }

    fn interp(&mut self, parts: &[Part]) -> R<Text> {
        if let [Part::Show(x)] = parts
            && x.ty == LTy::Text
        {
            return self.expr(x);
        }
        let mut body = String::new();
        for p in parts {
            match p {
                Part::Lit(l) => body.push_str(&code::escape(l)),
                Part::Show(x) => {
                    let c = self.expr(x)?;
                    let shown = match x.ty {
                        LTy::Text | LTy::Url | LTy::Token | LTy::Int | LTy::Bool => c.s,
                        LTy::Date => code::call("Spec::Dates.text", &[c.s]).s,
                        _ => self.show(c.s, &x.ty),
                    };
                    body.push_str(&format!("#{{{shown}}}"));
                }
            }
        }
        Ok(Text::atom(format!("\"{body}\"")))
    }

    /// A value as source. Its type goes with it where it does not say that itself.
    pub(crate) fn show(&self, value: String, ty: &LTy) -> String {
        code::call("Spec.show", &[Some(value), self.shown_as(ty)].into_iter().flatten().collect::<Vec<_>>()).s
    }

    fn construct(&mut self, e: &Expr, ty: TypeId, tag: Option<u32>, args: &[Option<Expr>]) -> R<Text> {
        let lir = self.g.lir;
        let (target, fields) = match (&lir.ty(ty).def, tag) {
            (TypeDef::Record { fields }, None) => (self.type_ref(ty), fields),
            (TypeDef::Sum { variants }, Some(t)) => match variants.get(t as usize) {
                Some(v) => (self.variant_ref(ty, t), &v.fields),
                None => return Err(self.g.unsupported(e.span, "a variant the type does not have")),
            },
            _ => return Err(self.g.unsupported(e.span, "a constructor of a type that is no record and no sum")),
        };
        if fields.is_empty() && tag.is_some() {
            return Ok(Text::atom(target));
        }
        let mut items = Vec::new();
        for ((f, a), member) in fields.iter().zip(args).zip(self.g.names.members(ty, tag)) {
            let value = match (a, &f.default) {
                (Some(x), _) => self.expr(x)?.s,
                // A record's defaults are its `initialize`'s; a variant has none.
                (None, Some(_)) if tag.is_none() => continue,
                (None, _) => return Err(self.g.unsupported(e.span, format!("no value for field `{}`", f.name))),
            };
            items.push(keyword(member, &value));
        }
        Ok(if items.is_empty() {
            Text::atom(format!("{target}.new"))
        } else {
            code::call(&format!("{target}.new"), &items)
        })
    }

    /// `m.map { |key, value| EntryIntText.new(key:, value:) }`.
    fn entries(&mut self, e: &Expr, args: &[Expr]) -> R<Text> {
        let ([map], LTy::List(entry)) = (args, &e.ty) else { return Err(self.g.unsupported(e.span, "these entries")) };
        let LTy::Named(entry) = **entry else { return Err(self.g.unsupported(e.span, "an entry that is no record")) };
        let head = format!("{}.map", self.expr(map)?.at(ATOM));
        let made = format!("{}.new", self.type_ref(entry));
        let members = self.g.names.members(entry, None).to_vec();
        self.in_block(|fx| {
            let params: Vec<String> = members.iter().map(|m| fx.fresh(m)).collect();
            let given: Vec<String> = members.iter().zip(&params).map(|(m, p)| keyword(m, p)).collect();
            Ok(code::block(&head, &params, &[code::call(&made, &given).s]))
        })
    }

    /// Arguments of a `fn`, a rule or a test: by position up to the first parameter with a default, by keyword
    /// from there (an argument left out takes Ruby's default, with the earlier parameters in scope).
    pub(crate) fn args(&mut self, at: Span, params: &[Param], args: &[Option<Expr>]) -> R<Vec<String>> {
        let keywords = keywords_from(params);
        let mut out = Vec::new();
        for (i, ((p, a), name)) in params.iter().zip(args).zip(names::params(params)).enumerate() {
            match (a, &p.default) {
                (Some(x), _) if i < keywords => out.push(self.expr(x)?.s),
                (Some(x), _) => {
                    let value = self.expr(x)?.s;
                    out.push(keyword(&name, &value));
                }
                (None, Some(_)) => {}
                (None, None) => return Err(self.g.unsupported(at, format!("no argument `{}`", p.name))),
            }
        }
        Ok(out)
    }

    fn call_fn(&mut self, e: &Expr, f: FnId, args: &[Option<Expr>]) -> R<Text> {
        let d = self.g.lir.func(f);
        let args = self.args(e.span, &d.params, args)?;
        Ok(self.call_named(&d.info, &args))
    }

    /// A call of a module's method; without arguments it is written without parentheses.
    pub(crate) fn call_named(&self, callee: &Info, args: &[String]) -> Text {
        if args.is_empty() {
            return Text::atom(self.callee(callee, false));
        }
        code::call(&self.callee(callee, true), args)
    }

    fn call_rule(&mut self, e: &Expr, r: RuleId, args: &[Option<Expr>]) -> R<Text> {
        if self.outside_rules {
            return self.call_outside(r, args);
        }
        let d = self.g.lir.rule(r);
        let args = self.args(e.span, &d.params, args)?;
        Ok(self.call_named(&d.info, &args))
    }

    /// `a < b <= c`: each right side once, and only while every earlier link held.
    fn compare(&mut self, first: &Expr, links: &[(spec_lang_lir::Prim, Expr)]) -> R<Text> {
        let mut left = self.expr(first)?;
        let mut before = first;
        let mut parts = Vec::new();
        for (i, (op, x)) in links.iter().enumerate() {
            let mut right = self.expr(x)?;
            if op.is_containment() && !repeatable(before) && !self.g.facts.expr(before).commutes(&self.g.facts.expr(x))
            {
                // Ruby evaluates the collection first: what is looked for goes before it.
                let name = self.fresh("item");
                right = Text::atom(format!("({name} = {}; {})", left.s, right.s));
                left = Text::atom(name);
            }
            // The right side is read again by the next link: hold it unless reading it twice is the same.
            let held = i + 1 < links.len() && !repeatable(x);
            let name = if held { self.fresh("link") } else { String::new() };
            let next = if held { Text::atom(name.clone()) } else { right.clone() };
            if held {
                right = Text::atom(format!("({name} = {})", right.s));
            }
            let link = if op.is_containment() {
                self.prim_of(*op, vec![right, left], false)?
            } else {
                self.prim_of(*op, vec![left, right], is_float(&x.ty))?
            };
            parts.push(link);
            left = next;
            before = x;
        }
        if let [one] = parts.as_slice() {
            return Ok(one.clone());
        }
        Ok(Text::new(parts.iter().map(|p| p.at(AND + 1)).collect::<Vec<_>>().join(" && "), AND))
    }

    /// A lambda as a value.
    fn lambda(&mut self, at: Span, l: &Lambda) -> R<Text> {
        let copied: Vec<&str> = l.captures.iter().map(|(n, _)| n.as_str()).filter(|n| self.changes(n)).collect();
        let outer = copied.iter().map(|n| self.lookup(n, at)).collect::<R<Vec<_>>>()?;
        // A captured local that can change later is copied now: it becomes a parameter of a lambda called at once.
        let (inner, params, body) = self.in_block(|fx| {
            let inner: Vec<String> = copied.iter().map(|n| fx.bind_param(n)).collect();
            let (params, body) = fx.lambda_body(l)?;
            Ok((inner, params, body))
        })?;
        let made = lambda_text(&params, &body);
        if copied.is_empty() {
            return Ok(Text::atom(made));
        }
        Ok(code::call(&format!("{}.call", lambda_text(&inner, &[made])), &outer))
    }

    /// A lambda as the block of a call: `xs.map { |x| ... }`. `head` is the call without its block.
    pub(crate) fn with_block(&mut self, head: &str, f: &Expr) -> R<Text> {
        let ExprKind::Lambda(l) = &f.kind else {
            return Ok(Text::atom(append_arg(head, &format!("&{}", self.expr(f)?.at(ATOM)))));
        };
        let inline = match &l.body {
            LambdaBody::Expr(_) => true,
            LambdaBody::Block(b) => crate::stmt::inlinable(b),
        };
        if !inline || l.captures.iter().any(|(n, _)| self.changes(n)) {
            return Ok(Text::atom(append_arg(head, &format!("&{}", self.lambda(f.span, l)?.at(ATOM)))));
        }
        let (params, body) = self.in_block(|fx| fx.lambda_body(l))?;
        Ok(code::block(head, &params, &body))
    }

    /// The parameters and the lines of a lambda, in the scope that is open.
    fn lambda_body(&mut self, l: &Lambda) -> R<(Vec<String>, Vec<String>)> {
        let saved = (std::mem::take(&mut self.result_check), std::mem::replace(&mut self.whiles, 0));
        let params: Vec<String> = l.params.iter().map(|(n, _)| self.bind_param(n)).collect();
        let body = match &l.body {
            LambdaBody::Expr(x) => self.value_lines(x),
            LambdaBody::Block(b) => self.body_lines(b, None, true),
        };
        (self.result_check, self.whiles) = saved;
        Ok((params, body?))
    }
}

pub(crate) fn lambda_text(params: &[String], body: &[String]) -> String {
    let head = if params.is_empty() { "-> ".to_string() } else { format!("->({}) ", params.join(", ")) };
    if let [one] = body
        && !one.contains('\n')
        && head.len() + one.len() + 4 <= code::WIDTH
    {
        return format!("{head}{{ {one} }}");
    }
    let bars = if params.is_empty() { String::new() } else { format!(" |{}|", params.join(", ")) };
    format!("lambda do{bars}\n{}\nend", code::indent_lines(body))
}

/// `f(a)` with one more argument; `f` alone becomes `f(arg)`.
fn append_arg(head: &str, arg: &str) -> String {
    match head.strip_suffix(')') {
        Some(open) if open.ends_with('(') => format!("{open}{arg})"),
        Some(rest) => format!("{rest}, {arg})"),
        None => format!("{head}({arg})"),
    }
}

/// The first parameter Ruby takes by keyword: the first with a default.
pub(crate) fn keywords_from(params: &[Param]) -> usize {
    params.iter().position(|p| p.default.is_some()).unwrap_or(params.len())
}

/// `name: value`, or `name:` when the value is the local of that name.
pub(crate) fn keyword(name: &str, value: &str) -> String {
    if name == value { format!("{name}:") } else { format!("{name}: {value}") }
}

/// Statements as one expression: the last line's value. A single line is taken as loose, so it gets
/// parentheses wherever it becomes an operand.
pub(crate) fn wrap(lines: Vec<String>) -> Text {
    match lines.as_slice() {
        [one] => Text::new(one.clone(), LOW),
        _ => Text::atom(format!("begin\n{}\nend", code::indent_lines(&lines))),
    }
}

/// Whether evaluating `e` twice gives the same value with no effect: a literal or a local.
pub(crate) fn repeatable(e: &Expr) -> bool {
    matches!(e.kind, ExprKind::Int(_) | ExprKind::Text(_) | ExprKind::Bool(_) | ExprKind::Local(_) | ExprKind::Unit)
}
