//! Statements and blocks. A block that is a body (of a `fn`, a rule, a test, a lambda) is printed as a Ruby
//! method or lambda body, where `return` means what it means in the source. A block that is an expression
//! elsewhere is written in place when its only `return`s end it, and as a lambda called at once otherwise.

use crate::code::{self, ATOM};
use crate::expr::{repeatable, wrap};
use crate::gen_::{Fx, R};
use spec_lang_emit::Text;
use spec_lang_lir::facts::Effects;
use spec_lang_lir::node::*;
use spec_lang_lir::{DTy, LTy, Prim, walk};
use spec_lang_syntax::Span;

/// Whether the block's last statement is a `return` on every path.
fn ends_in_return(b: &Block) -> bool {
    match b.stmts.last().map(|s| &s.kind) {
        Some(StmtKind::Return(_)) => true,
        Some(StmtKind::If { then, els: Some(els), .. }) => ends_in_return(then) && ends_in_return(els),
        _ => false,
    }
}

fn returns_in(b: &Block) -> usize {
    b.stmts
        .iter()
        .map(|s| match &s.kind {
            StmtKind::Return(_) => 1,
            StmtKind::For { body, .. } | StmtKind::While { body, .. } => returns_in(body),
            StmtKind::If { then, els, .. } => returns_in(then) + els.as_ref().map_or(0, returns_in),
            StmtKind::Match { arms, .. } => arms.iter().map(|a| returns_in(&a.body)).sum(),
            _ => 0,
        })
        .sum()
}

fn ending_returns(b: &Block) -> usize {
    match b.stmts.last().map(|s| &s.kind) {
        Some(StmtKind::Return(_)) => 1,
        Some(StmtKind::If { then, els: Some(els), .. }) if ends_in_return(then) && ends_in_return(els) => {
            ending_returns(then) + ending_returns(els)
        }
        _ => 0,
    }
}

/// Whether the block can be written where it stands: every `return` in it ends it.
pub(crate) fn inlinable(b: &Block) -> bool {
    returns_in(b) == ending_returns(b)
}

impl Fx<'_> {
    /// The lines of a body: `check` is what every `return` value must meet; `value` asks for what the body gives, `nil`
    /// where one of type `()` ends without a `return`.
    pub(crate) fn body_lines(&mut self, b: &Block, check: Option<String>, value: bool) -> R<Vec<String>> {
        let saved = std::mem::replace(&mut self.result_check, check);
        let out = self.block_lines(b, value);
        self.result_check = saved;
        out
    }

    fn block_lines(&mut self, b: &Block, value: bool) -> R<Vec<String>> {
        self.scoped(|fx| fx.block_lines_in(b, value))
    }

    fn block_lines_in(&mut self, b: &Block, value: bool) -> R<Vec<String>> {
        let mut lines = Vec::new();
        let Some((last, rest)) = b.stmts.split_last() else {
            return Ok(if value { vec!["nil".into()] } else { lines });
        };
        for (i, s) in rest.iter().enumerate() {
            lines.extend(self.stmt(s, &b.stmts[i + 1..])?);
        }
        if !ends_in_return(b) {
            lines.extend(self.stmt(last, &[])?);
            if value && b.ty == LTy::Unit {
                lines.push("nil".into());
            }
            return Ok(lines);
        }
        match &last.kind {
            StmtKind::Return(Some(e)) if value => lines.extend(self.returned(e)?),
            StmtKind::Return(Some(e)) => lines.extend(self.effect_lines(e)?),
            StmtKind::If { cond, then, els: Some(els) } => {
                let cond = self.expr(cond)?.s;
                let then = self.block_lines(then, value)?;
                let els = self.block_lines(els, value)?;
                lines.push(if_text(&cond, &then, Some(&els)));
            }
            _ if value => lines.push("nil".into()),
            _ => {}
        }
        Ok(lines)
    }

    /// The value a `return` gives, checked against the body's result type.
    fn returned(&mut self, e: &Expr) -> R<Vec<String>> {
        match self.result_check.clone() {
            Some(t) => {
                let v = self.expr(e)?.s;
                Ok(vec![code::call(&format!("{t}.check"), &[v, code::string("the result")]).s])
            }
            None => self.value_lines(e),
        }
    }

    /// `e` as statements whose last one is its value.
    pub(crate) fn value_lines(&mut self, e: &Expr) -> R<Vec<String>> {
        match &e.kind {
            ExprKind::If { cond, then, els } => {
                let c = self.expr(cond)?;
                let then = self.scoped(|fx| fx.value_lines(then))?;
                let els = self.scoped(|fx| fx.value_lines(els))?;
                if let ([t], [f]) = (then.as_slice(), els.as_slice())
                    && !t.contains('\n')
                    && !f.contains('\n')
                    && !code::multi(&c)
                    && c.s.len() + t.len() + f.len() + 6 <= code::WIDTH
                    && !f.contains(" ? ")
                    && !t.contains(" ? ")
                {
                    return Ok(vec![format!("{} ? {} : {}", c.at(code::OR), paren_low(t), paren_low(f))]);
                }
                Ok(vec![if_text(&c.s, &then, Some(&els))])
            }
            ExprKind::Match { scrutinee, arms } => self.match_lines(scrutinee, arms, true),
            ExprKind::Block(b) if inlinable(b) => self.body_lines(b, None, true),
            ExprKind::Block(b) => {
                let body = self.body_lines(b, None, true)?;
                Ok(vec![format!("lambda do\n{}\nend.call", code::indent_lines(&body))])
            }
            ExprKind::Else { value, fallback, unwrap: true } => {
                let v = self.scoped(|fx| fx.value_lines(value))?;
                let f = self.scoped(|fx| fx.value_lines(fallback))?;
                let tried = code::block("Spec.try", &[], &v);
                Ok(vec![code::block(&format!("{}.or", tried.s), &[], &f).s])
            }
            ExprKind::Else { value, fallback, unwrap: false } => {
                let v = self.scoped(|fx| fx.value_lines(value))?;
                let f = self.scoped(|fx| fx.value_lines(fallback))?;
                Ok(vec![format!(
                    "begin\n{}\nrescue Spec::Failure\n{}\nend",
                    code::indent_lines(&v),
                    code::indent_lines(&f)
                )])
            }
            _ => Ok(vec![self.expr(e)?.s]),
        }
    }

    /// `e` as statements, its value unused.
    pub(crate) fn effect_lines(&mut self, e: &Expr) -> R<Vec<String>> {
        match &e.kind {
            ExprKind::If { cond, then, els } => {
                let c = self.expr(cond)?.s;
                let then = self.scoped(|fx| fx.effect_lines(then))?;
                let els = self.scoped(|fx| fx.effect_lines(els))?;
                Ok(vec![if_text(&c, &then, if els.is_empty() { None } else { Some(&els) })])
            }
            ExprKind::Match { scrutinee, arms } => self.match_lines(scrutinee, arms, false),
            ExprKind::Block(b) if inlinable(b) => self.body_lines(b, None, false),
            ExprKind::Unit => Ok(Vec::new()),
            // A call stands alone; of anything else Ruby says that its value is not used.
            ExprKind::CallFn { .. }
            | ExprKind::CallRule { .. }
            | ExprKind::CallLambda { .. }
            | ExprKind::Effect { .. }
            | ExprKind::Step { .. }
            | ExprKind::Await { .. }
            | ExprKind::Look { .. }
            | ExprKind::All { .. }
            | ExprKind::Race { .. }
            | ExprKind::Engine { .. }
            | ExprKind::TryCall(_)
            | ExprKind::Fail { .. }
            | ExprKind::Hole(_)
            | ExprKind::Else { .. } => self.value_lines(e),
            _ => Ok(vec![assign("_", &self.expr(e)?.s)]),
        }
    }

    pub(crate) fn stmts(&mut self, b: &Block) -> R<Vec<String>> {
        self.scoped(|fx| {
            let mut lines = Vec::new();
            for (i, s) in b.stmts.iter().enumerate() {
                lines.extend(fx.stmt(s, &b.stmts[i + 1..])?);
            }
            Ok(lines)
        })
    }

    /// One statement that does not end its body; `rest` is what follows it in its block.
    fn stmt(&mut self, s: &Stmt, rest: &[Stmt]) -> R<Vec<String>> {
        Ok(match &s.kind {
            StmtKind::Let { name, mutable, ty, check, value } => {
                let read = walk::locals(rest).read.contains(name);
                let (ruby, v) = self.bind_to((name, *mutable, read), |fx| {
                    let v = fx.expr(value)?.s;
                    if let Some(t) = check { fx.checked(t, v, &format!("`{name}`")) } else { Ok(v) }
                })?;
                let mut lines = vec![assign(&ruby, &v)];
                if let Some(owner) = self.g.grown.owner(s) {
                    self.owns_from_here(name);
                    if owner.copies || is_table(ty) {
                        lines = vec![own(&ruby, &v)];
                    }
                }
                lines
            }
            StmtKind::Assign { place, value } => self.assign(s.span, place, value)?,
            StmtKind::Mutate { place, op, args, was } => {
                let mut lines = Vec::new();
                if let Some(was) = was {
                    let read = self.expr(&was.read)?.s;
                    let used = walk::locals(rest).read.contains(&was.name);
                    let ruby = self.bind(&was.name, false, used);
                    lines.push(assign(&ruby, &read));
                }
                lines.extend(self.mutate(s.span, place, *op, args)?);
                lines
            }
            StmtKind::Expr(e) => self.effect_lines(e)?,
            StmtKind::Return(None) => vec!["return".into()],
            StmtKind::Return(Some(e)) => {
                let v = wrap(self.returned(e)?);
                vec![format!("return {}", if code::multi(&v) { format!("({})", v.s) } else { v.s })]
            }
            StmtKind::Assert(e) => vec![code::call("Spec.assert", &[self.expr(e)?.s]).s],
            StmtKind::For { var, iter, body, .. } => {
                let iter = self.expr(iter)?.at(ATOM);
                let (var, body) = self.in_block(|fx| Ok((fx.bind_param(var), fx.stmts(body)?)))?;
                vec![format!("{iter}.each do |{var}|\n{}\nend", code::indent_lines(&body)).replace("\n\nend", "\nend")]
            }
            StmtKind::While { cond, body } => {
                // `while f do .. end` would take the `do` of a block for its own.
                let cond = self.expr(cond)?.s;
                let block = [" do\n", " do |"].iter().any(|x| cond.contains(x));
                let cond = if block { format!("({cond})") } else { cond };
                self.whiles += 1;
                let body = self.stmts(body);
                self.whiles -= 1;
                let lines = [vec!["Spec.turn".to_string()], body?].concat();
                vec![format!("while {cond}\n{}\nend", code::indent_lines(&lines))]
            }
            StmtKind::If { cond, then, els } => {
                let cond = self.expr(cond)?.s;
                let then = self.stmts(then)?;
                let els = match els {
                    Some(b) => Some(self.stmts(b)?),
                    None => None,
                };
                vec![if_text(&cond, &then, els.as_deref())]
            }
            StmtKind::Match { scrutinee, arms } => self.match_stmts(scrutinee, arms)?,
            StmtKind::Expect { subject, expect } => vec![self.expect(subject, expect)?],
        })
    }

    fn expect(&mut self, subject: &Expr, expect: &Expected) -> R<String> {
        let ty = &subject.ty;
        let subject = wrap(self.scoped(|fx| fx.value_lines(subject))?);
        let subject = if code::multi(&subject) {
            format!("lambda do\n{}\nend", code::indent(&subject.s))
        } else {
            format!("-> {{ {} }}", subject.s)
        };
        // A step's value goes into the digest as it is shown.
        let shown = self.shown_as(ty).map_or(String::new(), |t| format!(", type: {t}"));
        Ok(match expect {
            Expected::Value(v) => {
                let v = self.scoped(|fx| fx.value_lines(v))?;
                code::block(&format!("Spec::Testing.gives({subject}{shown})"), &[], &v).s
            }
            Expected::Fail { name, args } => {
                let head = format!("Spec::Testing.fails({}, {subject}{shown})", code::string(name));
                if args.is_empty() {
                    head
                } else {
                    let data = code::list("", "[", &self.exprs(args)?, "]");
                    code::block(&head, &[], &[data]).s
                }
            }
        })
    }

    /// The place's root as it is read, and how a new value of it is stored.
    fn root(&self, at: Span, place: &Place) -> R<(String, String)> {
        match &place.root {
            PlaceRoot::Local(n) => {
                let ruby = self.lookup(n, at)?;
                Ok((ruby.clone(), ruby))
            }
            PlaceRoot::State(s) => {
                let info = &self.g.lir.state(*s).info;
                let owner = if self.bare && self.module == Some(info.module) {
                    "self".to_string()
                } else {
                    self.module_ref(info.module)
                };
                Ok((self.callee(info, false), format!("{owner}.{}", self.g.names.method(info))))
            }
        }
    }

    fn written(&self, place: &Place) -> String {
        match &place.root {
            PlaceRoot::Local(n) => format!("`{n}`"),
            PlaceRoot::State(s) => format!("a write to {}", self.g.lir.state(*s).info.qualified),
        }
    }

    /// The steps of a place. With `hold`, a key that is not a literal or a local is evaluated once, into `lines`.
    fn steps(&mut self, place: &Place, hold: bool, lines: &mut Vec<String>) -> R<Vec<String>> {
        let mut steps = Vec::new();
        for step in &place.path {
            steps.push(match step {
                PlaceStep::Field { ty, index } => format!(":{}", self.member(*ty, None, *index)),
                PlaceStep::MapKey(k) => self.held(k, hold, "key", lines)?,
                PlaceStep::ListIndex(k) | PlaceStep::ArrayIndex(k) => self.held(k, hold, "index", lines)?,
            });
        }
        Ok(steps)
    }

    /// `e`, or a local that holds it when it must be evaluated here and once.
    fn held(&mut self, e: &Expr, hold: bool, name: &str, lines: &mut Vec<String>) -> R<String> {
        let c = self.expr(e)?.s;
        if !hold || repeatable(e) {
            return Ok(c);
        }
        let local = self.fresh(name);
        lines.push(assign(&local, &c));
        Ok(local)
    }

    /// `place = value`: the value, the keys, the value's check, the last key's, then the write.
    pub(crate) fn assign(&mut self, at: Span, place: &Place, value: &Expr) -> R<Vec<String>> {
        let mut lines = Vec::new();
        let facts = &self.g.facts;
        let gives = facts.expr(value);
        let keys: Vec<_> = walk::keys(place).map(|k| facts.expr(k)).collect();
        let key_check = place.key.iter().map(|t| facts.check(t));
        // `Spec.put` reads the root, then the keys and checks the last one, then the value.
        let late = keys.iter().cloned().chain(key_check).any(|k| !k.commutes(&gives));
        let hold = !place.path.is_empty() && (gives.changes() || late);
        let mut v = self.held(value, hold, "value", &mut lines)?;
        let twice = place.around.iter().any(|(depth, _)| *depth > 0);
        let mut steps = self.steps(place, twice || keys.iter().any(Effects::changes), &mut lines)?;
        // A parameter the prologue checked against this very type needs no second check.
        let proved = matches!(&value.kind, ExprKind::Local(n) if !self.changes(n) && self.proved.iter().any(|(p, t)| p == n && Some(t) == place.check.as_ref()));
        let what = self.written(place);
        if let Some(t) = place.asks().filter(|_| !proved) {
            v = self.checked(t, v, &what)?;
        }
        if let (Some(t), Some(k)) = (&place.key, steps.last_mut()) {
            *k = self.checked(t, std::mem::take(k), &format!("a key of {what}"))?;
        }
        let (read, _) = self.root(at, place)?;
        if self.owns(&place.root) {
            lines.push(match (steps.as_slice(), place.path.as_slice()) {
                ([], _) if is_table(&place.ty) => own(&read, &v),
                ([], _) => assign(&read, &v),
                ([key], [PlaceStep::MapKey(_)]) => format!("{read}[{key}] = {v}"),
                ([index], [PlaceStep::ListIndex(_)]) => code::call("Spec::Lists.put", &[read, index.clone(), v]).s,
                _ => code::call("Spec.change", &[read, path_text(&place.path, &steps), v]).s,
            });
            return Ok(lines);
        }
        let new = match (steps.as_slice(), place.path.as_slice()) {
            ([], _) => v,
            ([key], [PlaceStep::MapKey(_)]) => code::call("Spec::Maps.put", &[read, key.clone(), v]).s,
            _ => code::call("Spec.put", &[read, path_text(&place.path, &steps), v]).s,
        };
        self.store(at, place, &steps, &new, &mut lines)?;
        Ok(lines)
    }

    /// `place.push(x)`: the arguments, the keys, the place's value, the primitive, the check, the write. A key the
    /// place ends in is there already, so it conforms.
    fn mutate(&mut self, at: Span, place: &Place, op: Prim, args: &[Expr]) -> R<Vec<String>> {
        let mut lines = Vec::new();
        let deep = !place.path.is_empty();
        let mut codes = Vec::new();
        for a in args {
            let hold = deep || self.g.facts.expr(a).changes();
            codes.push(Text::atom(self.held(a, hold, "item", &mut lines)?));
        }
        let steps = self.steps(place, true, &mut lines)?;
        let (read, _) = self.root(at, place)?;
        if !deep && self.owns(&place.root) {
            lines.push(self.changed_there(place, &read, op, &codes)?);
            return Ok(lines);
        }
        let path = path_text(&place.path, &steps);
        let current =
            if deep { code::call("Spec.dig", &[read.clone(), path.clone()]) } else { Text::atom(read.clone()) };
        codes.insert(0, current);
        let mut new = self.prim_of(op, codes, false)?.s;
        // Taking an item out of a collection leaves every other item as it was: nothing new to check.
        let removal = !deep
            && matches!(op, Prim::MapRemove | Prim::SetRemove | Prim::ListRemove)
            && matches!(place.check, Some(DTy::Map(..) | DTy::Set(_) | DTy::List(_)));
        if let Some(t) = place.check.as_ref().filter(|_| !removal) {
            new = self.checked(t, new, &self.written(place))?;
        }
        if deep {
            let write = if self.owns(&place.root) { "Spec.change" } else { "Spec.put" };
            new = code::call(write, &[read, path, new]).s;
        }
        if self.owns(&place.root) {
            lines.push(new);
            return Ok(lines);
        }
        self.store(at, place, &steps, &new, &mut lines)?;
        Ok(lines)
    }

    /// An operation on all of a collection that nobody else has, as a call that changes it. Its type asks nothing of the
    /// whole ([`Grown`](spec_lang_lir::facts::Grown)), and the items in it are of it already.
    fn changed_there(&mut self, place: &Place, whole: &str, op: Prim, args: &[Text]) -> R<String> {
        let mut given: Vec<String> = args.iter().map(|a| a.s.clone()).collect();
        let item = place.check.as_ref().map(|t| self.g.lir.unclaimed(t));
        if let (Prim::ListPush | Prim::SetInsert, Some(DTy::List(item) | DTy::Set(item)), Some(x)) =
            (op, item, given.last_mut())
        {
            *x = self.checked(item, std::mem::take(x), &self.written(place))?;
        }
        let call = match op {
            Prim::ListPush => "push",
            Prim::ListRemove => {
                given.insert(0, whole.to_string());
                return Ok(code::call("Spec::Lists.take_out", &given).s);
            }
            Prim::SetInsert => "insert",
            _ => "delete",
        };
        Ok(code::call(&format!("{whole}.{call}"), &given).s)
    }

    /// The root's new value into the root, once every claim around the place holds of it.
    fn store(&mut self, at: Span, place: &Place, steps: &[String], new: &str, lines: &mut Vec<String>) -> R<()> {
        let (_, write) = self.root(at, place)?;
        if place.around.is_empty() {
            lines.push(assign(&write, new));
            return Ok(());
        }
        let written = self.fresh("written");
        lines.push(assign(&written, new));
        for (depth, claim) in &place.around {
            let part = match place.path.get(..*depth as usize) {
                None | Some([]) => written.clone(),
                Some(path) => code::call("Spec.dig", &[written.clone(), path_text(path, steps)]).s,
            };
            let text = code::string(&self.g.lir.claim(*claim).text);
            lines.push(self.with_claim(&code::call("Spec.claim", &[part, text]).s, *claim)?);
        }
        lines.push(assign(&write, &written));
        Ok(())
    }
}

/// A path, or the start of one, as `Spec.put` and `Spec.dig` take it.
fn path_text(path: &[PlaceStep], steps: &[String]) -> String {
    let typed: Vec<String> = path
        .iter()
        .zip(steps)
        .map(|(step, text)| match step {
            PlaceStep::Field { .. } => text.clone(),
            PlaceStep::MapKey(_) => format!("Spec.key({text})"),
            PlaceStep::ListIndex(_) => format!("Spec.index({text})"),
            PlaceStep::ArrayIndex(_) => format!("Spec::Arrays.index({text})"),
        })
        .collect();
    format!("[{}]", typed.join(", "))
}

fn paren_low(text: &str) -> String {
    if text.contains(" ? ") || text.starts_with("raise") { format!("({text})") } else { text.to_string() }
}

/// Whether Ruby has the collection as one of the runtime, which is frozen until it is copied.
fn is_table(ty: &LTy) -> bool {
    matches!(ty, LTy::Set(_) | LTy::Map(..))
}

/// `name = value`, the value a copy that `name` has for itself.
fn own(name: &str, value: &str) -> String {
    let value = if value.contains([' ', '\n']) { format!("({value})") } else { value.to_string() };
    assign(name, &format!("{value}.dup"))
}

/// `name = value`, the value on its own lines when it is a statement that spans several.
pub(crate) fn assign(name: &str, value: &str) -> String {
    let opens = ["if ", "case ", "begin\n", "while "].iter().any(|k| value.starts_with(k));
    if value.contains('\n') && opens {
        format!("{name} =\n{}", code::indent(value))
    } else {
        format!("{name} = {value}")
    }
}

/// `if c ... elsif ... else ... end`; an `else` that is itself one `if` becomes `elsif`.
pub(crate) fn if_text(cond: &str, then: &[String], els: Option<&[String]>) -> String {
    let mut out = format!("if {cond}\n{}", code::indent_lines(then));
    match els {
        Some([one]) if one.starts_with("if ") && one.ends_with("\nend") => {
            out.push_str("\nels");
            out.push_str(one);
            return out.replace("\n\n", "\n");
        }
        Some(lines) if !lines.is_empty() => out.push_str(&format!("\nelse\n{}", code::indent_lines(lines))),
        _ => {}
    }
    out.push_str("\nend");
    out.replace("\n\nend", "\nend").replace("\n\nelse", "\nelse")
}
