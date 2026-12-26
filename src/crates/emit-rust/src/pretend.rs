//! Handlers as checks run them: what a pretend is told and what it keeps, which one answers, and each operation.

use crate::code::{Code, Fx, params, uses};
use crate::cx::Cx;
use crate::expr::tuple_text;
use crate::machine::{OWN, empty_of};
use crate::names::{self, ident};
use crate::undo::{Change, Root, Writes};
use spec_lang_emit::names::{Unique, pascal};
use spec_lang_ir::HandlerId;
use spec_lang_lir::node::{Block, Expr, ExprKind, PlaceRoot, Stmt, StmtKind};
use spec_lang_lir::{HandlerOp, LTy, Lir, Param, Pretend, PretendArm, walk};

/// The Rust types of the pretends and of what stands for a handler, by name.
#[derive(Debug)]
pub struct Types {
    pretends: Vec<String>,
    /// Of a handler for which more than its own pretend may answer.
    handlers: Vec<String>,
}

impl Types {
    pub fn of(lir: &Lir) -> Types {
        let mut taken = Unique::new("");
        let of_values = crate::value::TYPES.iter().map(|(name, _)| name);
        OWN.iter().chain(names::TYPES).chain(of_values).for_each(|n| taken.reserve(*n));
        let pretends = lir.pretends.iter().map(|p| taken.take(&pascal(&p.name))).collect();
        let handlers = lir.handlers.iter().map(|h| taken.take(&pascal(&h.name))).collect();
        Types { pretends, handlers }
    }
}

/// Whether its own pretend is all that may answer for a handler: the machine holds that one's state itself.
fn is_alone(lir: &Lir, h: HandlerId) -> bool {
    lir.pretend_of(lir.handler(h)).is_some() && lir.answers(h).len() == 1
}

fn name<'c>(cx: &'c Cx<'_>, p: &Pretend) -> &'c str {
    let at = cx.lir.pretends.iter().position(|x| std::ptr::eq(x, p));
    at.map_or("Unit", |at| &cx.pretends.pretends[at])
}

/// The type of what the machine holds for a handler. `None` stands where a test has to say who answers.
pub fn answer_type(cx: &Cx<'_>, h: HandlerId) -> String {
    let own = cx.lir.pretend_of(cx.lir.handler(h));
    let any = &cx.pretends.handlers[h.index()];
    match own {
        Some(own) if is_alone(cx.lir, h) => name(cx, own).to_string(),
        Some(_) => any.clone(),
        None => format!("Option<{any}>"),
    }
}

/// `value`, of the type of the pretend `p`, as what the machine holds for its handler. `at` is the path to the types of
/// `machine.rs`, empty inside it.
fn answering(cx: &Cx<'_>, p: &Pretend, at: &str, value: &str) -> String {
    let h = p.handler;
    if is_alone(cx.lir, h) {
        return value.to_string();
    }
    let one = format!("{at}{}::{}({value})", cx.pretends.handlers[h.index()], name(cx, p));
    if cx.lir.handler(h).pretend.is_some() { one } else { format!("Some({one})") }
}

/// What the machine holds for the handlers: the types, and each field's initial value.
pub fn handlers(cx: &mut Cx<'_>) -> (Vec<String>, Vec<String>) {
    let lir = cx.lir;
    let (mut out, mut fields, mut inits) = (Vec::new(), Vec::new(), Vec::new());
    for (i, h) in (0..).zip(&lir.handlers) {
        let id = HandlerId(i);
        let answers = lir.answers(id);
        if answers.is_empty() {
            continue;
        }
        for p in &answers {
            let part = |s: &Param| format!("pub {}: {},", ident(&s.name), cx.ty(&s.ty, None));
            let parts: Vec<String> = p.config.iter().chain(&p.state).map(part).collect();
            out.push(format!(
                "/// The state of `{}`, what tests run for `{}`.\n#[derive(Clone, Debug, PartialEq)]\npub struct {} {{ {} }}",
                p.name,
                h.name,
                name(cx, p),
                parts.join(" ")
            ));
        }
        let field = cx.names.handler(id).to_string();
        if !is_alone(lir, id) {
            let one = |p: &&Pretend| format!("{0}({0}),", name(cx, p));
            out.push(format!(
                "/// Which pretend answers for `{}`.\n#[derive(Clone, Debug, PartialEq)]\npub enum {} {{ {} }}",
                h.name,
                cx.pretends.handlers[id.index()],
                answers.iter().map(one).collect::<Vec<_>>().join(" ")
            ));
        }
        fields.push(format!("pub {field}: {},", answer_type(cx, id)));
        let init = match lir.pretend_of(h) {
            Some(own) => {
                let mut fx = Fx::new(cx, None, false);
                let (lines, value) = begun(&mut fx, own, "", &[]);
                let value = answering(fx.cx, own, "", &value);
                if lines.is_empty() { value } else { format!("{{ {} {value} }}", lines.join(" ")) }
            }
            None => "None".into(),
        };
        inits.push(format!("{field}: {init}"));
    }
    out.push(format!(
        "/// Every handler's pretend state.\n#[derive(Clone, Debug)]\npub struct Handlers {{ {} }}",
        fields.join(" ")
    ));
    (out, inits)
}

/// Whether a pretend that may answer has a record, which begins anew where a test starts from another.
pub fn writes_down(lir: &Lir) -> bool {
    let handlers = (0..).map(HandlerId).take(lir.handlers.len());
    handlers.into_iter().any(|h| lir.answers(h).iter().any(|p| p.records.contains(&true)))
}

/// How a run that starts at the end of another has what the handlers were told there: `Program::take_over`.
pub fn take_over(cx: &Cx<'_>) -> String {
    let lir = cx.lir;
    let mut all: Vec<String> = Vec::new();
    for h in (0..).map(HandlerId).take(lir.handlers.len()).filter(|h| !lir.answers(*h).is_empty()) {
        let field = cx.names.handler(h);
        let anew = anew(cx, h);
        let takes = |end: &str| {
            format!("agree &= rt::program::takes(&mut self.handlers.{field}, {end}, &began.handlers.{field});")
        };
        let body = if anew.is_empty() {
            takes(&format!("&end.handlers.{field}"))
        } else {
            // Told the same, it began the same: a run that starts from this one needs that again.
            let begins =
                format!("if self.handlers.{field} == left {{ self.begins.{field}.clone_from(&end.begins.{field}); }}");
            format!("let mut left = end.handlers.{field}.clone(); {anew} {} {begins}", takes("&left"))
        };
        all.push(format!("if !own.contains(&{}) {{ {body} }}", h.index()));
    }
    let own = if all.is_empty() { "_own" } else { "own" };
    if lir.kernel.is_some() {
        all.push(
            "agree &= rt::program::takes(&mut self.between.faults, &end.between.faults, &began.between.faults);".into(),
        );
    }
    if all.is_empty() {
        return String::new();
    }
    format!(
        "fn take_over(&mut self, end: &Machine, began: &Machine, {own}: &[usize]) -> bool {{ let mut agree = true; {} agree }}",
        all.join(" ")
    )
}

/// The statements that put each record in `left`, what `end` holds for the handler, back to what it began with.
fn anew(cx: &Cx<'_>, h: HandlerId) -> String {
    let lir = cx.lir;
    let begins = format!("end.begins.{}", cx.names.handler(h));
    let records = |p: &Pretend| -> Vec<String> {
        p.state.iter().zip(&p.records).filter(|(_, is)| **is).map(|(s, _)| ident(&s.name)).collect()
    };
    let one = |p: &&Pretend| {
        let names = records(p);
        let back = |at: &str, from: &str| -> String {
            names.iter().map(|n| format!("{at}.{n}.clone_from(&{from}.{n});")).collect::<Vec<_>>().join(" ")
        };
        if names.is_empty() {
            return None;
        }
        if is_alone(lir, h) {
            return Some(back("left", &begins));
        }
        let of = |local: &str| answering(cx, p, "", local);
        Some(format!(
            "if let ({}, {}) = (&mut left, &{begins}) {{ {} }}",
            of("held"),
            of("first"),
            back("held", "first")
        ))
    };
    lir.answers(h).iter().filter_map(one).collect::<Vec<_>>().join(" ")
}

/// What takes out each list that the own pretend of a handler keeps, for a library's runtime: `sent` of `out`.
pub fn kept(cx: &Cx<'_>) -> Vec<String> {
    let mut out = Vec::new();
    for (h, handler) in (0..).map(HandlerId).zip(&cx.lir.handlers) {
        let Some(own) = cx.lir.pretend_of(handler) else { continue };
        let held = format!("m.handlers.{}", cx.names.handler(h));
        for s in own.state.iter().filter(|s| matches!(&s.ty, LTy::List(x) if **x == LTy::Text)) {
            let name = ident(&s.name);
            let take = if is_alone(cx.lir, h) {
                format!("|m| std::mem::take(&mut {held}.{name}).to_data()")
            } else {
                let own = format!("{MACHINE}{}::{}(own)", cx.pretends.handlers[h.index()], self::name(cx, own));
                format!(
                    "|m| if let {own} = &mut {held} {{ std::mem::take(&mut own.{name}).to_data() }} else {{ Data::List(Vec::new()) }}"
                )
            };
            out.push(format!(
                "rt::live::Kept {{ library: {:?}, handler: {:?}, name: {:?}, take: {take} }}",
                handler.library, handler.name, s.name
            ));
        }
    }
    out
}

/// The path to the types of `machine.rs` from another file.
const MACHINE: &str = "crate::machine::";

/// The pretend at its start, told `args`: the statements that work out its parts, and the value made of them.
fn begun(fx: &mut Fx<'_, '_>, p: &Pretend, at: &str, args: &[Option<Expr>]) -> (Vec<String>, String) {
    let made = format!("{at}{}", name(fx.cx, p));
    let default = |fx: &mut Fx<'_, '_>, s: &Param| {
        let c = match &s.default {
            Some(e) => fx.value(e),
            None => Code::lit(empty_of(&s.ty).unwrap_or_else(|| "Default::default()".into())),
        };
        if c.m && !fx.has_m || !fx.has_m && fx.cx.dty_m(&s.check) {
            fx.cx.unsupported(p.span, "a pretend that begins with what needs the machine");
        }
        c
    };
    let all: Vec<&Param> = p.config.iter().chain(&p.state).collect();
    // One part after the other where a part reads another, is told, or has a claim.
    let reads = |s: &Param| s.default.as_ref().is_some_and(|e| !walk::locals(e).read.is_empty());
    if args.iter().all(Option::is_none) && !all.iter().any(|s| reads(s) || !fx.cx.trivial(&s.check)) {
        let parts: Vec<String> = all.iter().map(|s| format!("{}: {}", ident(&s.name), default(fx, s).seal())).collect();
        return (Vec::new(), format!("{made} {{ {} }}", parts.join(", ")));
    }
    let mut lines = Vec::new();
    // What a test says is worked out before anything has a name.
    for (s, a) in p.config.iter().zip(args) {
        if let Some(a) = a {
            let c = fx.value(a);
            named(fx, s, &c, &mut lines);
        }
    }
    for (of, what) in [(&p.config, "argument"), (&p.state, "state")] {
        for (i, s) in of.iter().enumerate() {
            if what == "state" || !matches!(args.get(i), Some(Some(_))) {
                let c = default(fx, s);
                named(fx, s, &c, &mut lines);
            }
        }
        for s in of {
            lines.extend(fx.check(&s.check, &ident(&s.name), &format!("{what} `{}` of `{}`", s.name, p.name)));
        }
    }
    let parts: Vec<String> = all.iter().map(|s| ident(&s.name)).collect();
    (lines, format!("{made} {{ {} }}", parts.join(", ")))
}

/// `let by: Int = 3;`
fn named(fx: &Fx<'_, '_>, s: &Param, c: &Code, lines: &mut Vec<String>) {
    lines.extend(c.pre.iter().cloned());
    lines.push(format!("let {}: {} = {};", ident(&s.name), fx.cx.ty(&s.ty, None), c.text));
}

/// The statements of `@given(Late(by: 3))`.
pub fn install(cx: &mut Cx<'_>, p: &Pretend, args: &[Option<Expr>]) -> Vec<String> {
    let mut fx = Fx::new(cx, None, true);
    let (mut lines, value) = begun(&mut fx, p, MACHINE, args);
    let value = answering(cx, p, MACHINE, &value);
    let field = cx.names.handler(p.handler);
    if writes_down(cx.lir) {
        lines.push(format!("m.begins.{field} = {value};"));
        lines.push(format!("m.handlers.{field} = m.begins.{field}.clone();"));
    } else {
        lines.push(format!("m.handlers.{field} = {value};"));
    }
    lines.push("Ok(())".into());
    lines
}

/// What the pretend answers to its handler's operation `index`.
fn arm(p: &Pretend, index: u32) -> Option<&PretendArm> {
    p.arms.get(index as usize).and_then(Option::as_ref)
}

/// The function of an operation: in checks, the arm of the pretend that answers.
pub fn op_item(cx: &mut Cx<'_>, id: HandlerId, index: u32, op: &HandlerOp) -> String {
    let lir = cx.lir;
    let h = lir.handler(id);
    let f = cx.names.op(id, index).to_string();
    let ret = cx.ty(&op.result, None);
    let of = if lir.libraries.iter().any(|l| l.name == h.library) { "library" } else { "module" };
    let doc = format!("/// `{}.{}` of {of} `{}`: in checks, its pretend runs.", h.name, op.name, h.library);
    let none = |says: &str| format!("Err(rt::stop({:?}, \"`{}.{}`: {says}\"))", lir.unanswered(id), h.name, op.name);
    let given: Vec<&Param> = op.params.iter().flatten().collect();
    let own = lir.pretend_of(h).filter(|_| is_alone(lir, id));
    let names: Vec<String> = match own.and_then(|p| arm(p, index)) {
        Some(arm) => names::params_named(arm.params.iter().map(|(n, _)| n.as_str())),
        None => names::params(op.params.as_deref().unwrap_or_default()),
    };
    let mut list = vec!["m: &mut Machine".to_string()];
    list.extend(names.iter().zip(&given).map(|(n, p)| format!("{n}: {}", cx.ty(&p.ty, None))));
    let mut fx = Fx::new(cx, None, true);
    let checks = given
        .iter()
        .zip(&names)
        .filter_map(|(p, n)| fx.check(&p.check, n, &format!("argument `{}` of `{}.{}`", p.name, h.name, op.name)));
    let mut lines: Vec<String> = checks.collect();
    let answers = lir.answers(id);
    if let Some(own) = own {
        match arm(own, index) {
            Some(arm) => lines.extend(alone(cx, own, arm, op)),
            None => lines = vec![none(&format!("`{}` has no answer for it", own.name))],
        }
    } else if answers.is_empty() {
        lines = vec![none("no pretend answers for it")];
    } else {
        let some = |x: String| if h.pretend.is_some() { x } else { format!("Some({x})") };
        let any = cx.pretends.handlers[id.index()].clone();
        let mut arms = Vec::new();
        for p in answers {
            let head = format!("{any}::{}", name(cx, p));
            arms.push(match arm(p, index) {
                Some(arm) => {
                    let (held, body) = one_of(cx, p, arm, op, &names);
                    format!("{} => {{ {body} }}", some(format!("{head}({held})")))
                }
                None => {
                    let says = format!("`{}` has no answer for it", p.name);
                    let stop = format!("Err(rt::stop(\"E-UNSUPPORTED\", \"`{}.{}`: {says}\"))", h.name, op.name);
                    format!("{} => {stop},", some(format!("{head}(_)")))
                }
            });
        }
        if h.pretend.is_none() {
            arms.push(format!("None => {},", none("a test says who answers")));
        }
        let field = cx.names.handler(id);
        lines.push(format!("match m.handlers.{field}.clone() {{ {} }}", arms.join(" ")));
    }
    let text = lines.join(" ");
    format!("{doc}\npub fn {f}({}) -> R<{ret}> {{ {text} }}", params(&list, &text))
}

/// Whether a statement of the block, however deep, ends the function that has it.
fn returns(b: &Block) -> bool {
    let mut found = false;
    walk::stmts(&b.stmts[..], &mut |s| found |= matches!(s.kind, StmtKind::Return(_)));
    found
}

/// The body of an arm, and what stands between it and the end: what the arm wrote goes back into the machine. The body
/// of a rule operation runs for its effect on the state: its reply is `()`.
fn replied(fx: &mut Fx<'_, '_>, arm: &PretendArm, op: &HandlerOp, writes: Option<String>) -> Vec<String> {
    let same = arm.body.ty == op.result;
    let Some(writes) = writes else {
        if same || arm.body.ty == LTy::Never {
            return crate::decls::value_lines(fx, &arm.body, &op.result);
        }
        let v = fx.value(&arm.body);
        return v.pre.into_iter().chain([format!("let _ = {};", v.text), "Ok(())".into()]).collect();
    };
    if let (ExprKind::Block(b), LTy::Unit) = (&arm.body.kind, &op.result)
        && !returns(b)
    {
        // Its statements as they are. One that always fails has no end at which it writes.
        let mut lines = fx.fn_body(b, &LTy::Unit);
        if lines.last().is_some_and(|end| end == "Ok(())") {
            lines.insert(lines.len() - 1, writes);
        }
        return lines;
    }
    let v = fx.value(&arm.body);
    let mut lines = v.pre;
    let end = match (same, &op.result) {
        (true, LTy::Unit) => {
            if v.text != "()" {
                lines.push(format!("{};", v.text));
            }
            "Ok(())"
        }
        (true, ret) => {
            lines.push(format!("let reply: {} = {};", fx.cx.ty(ret, None), v.text));
            "Ok(reply)"
        }
        (false, _) => {
            lines.push(format!("let _ = {};", v.text));
            "Ok(())"
        }
    };
    lines.extend([writes, end.to_string()]);
    lines
}

/// The part of the state that an arm adds one item to, or takes one from, where that is all it does: it is changed where
/// it is. An arm that goes on after a write may fail, and then has written nothing.
fn grown<'p>(fx: &Fx<'_, '_>, p: &'p Pretend, arm: &PretendArm) -> Option<&'p Param> {
    let ExprKind::Block(b) = &arm.body.kind else { return None };
    let [Stmt { kind: StmtKind::Mutate { place, op, args, was: None }, .. }] = &b.stmts[..] else { return None };
    let PlaceRoot::Local(name) = &place.root else { return None };
    let is_alone = place.path.is_empty() && !args.iter().any(|a| walk::locals(a).read.contains(name));
    let state = p.state.iter().find(|s| s.name == *name)?;
    (is_alone && fx.in_place(place, *op).is_some()).then_some(state)
}

/// An arm of the only pretend there is: each part of its state is read and written by itself.
fn alone(cx: &mut Cx<'_>, p: &Pretend, arm: &PretendArm, op: &HandlerOp) -> Vec<String> {
    let field = cx.names.handler(p.handler).to_string();
    let own = walk::locals(&arm.body);
    let mut fx = Fx::new(cx, None, true);
    let root = |s: &Param| Root::Handler { handler: field.clone(), field: ident(&s.name), ty: s.ty.clone() };
    fx.kept = grown(&fx, p, arm).map(|s| (s.name.clone(), root(s)));
    let is_kept = fx.kept.is_some();
    let mut lines = Vec::new();
    let used = |s: &&Param| own.read.contains(&s.name) || own.written.contains(&s.name);
    let is_copied = |s: &&Param| !is_kept || !own.written.contains(&s.name);
    for s in p.config.iter().chain(&p.state).filter(used).filter(is_copied) {
        let mt = if own.written.contains(&s.name) { "mut " } else { "" };
        let clone = if fx.cx.copy(&s.ty) { "" } else { ".clone()" };
        lines.push(format!("let {mt}{0} = m.handlers.{field}.{0}{clone};", ident(&s.name)));
    }
    let mut writes = Vec::new();
    for s in p.state.iter().filter(|s| own.written.contains(&s.name)).filter(is_copied) {
        let (method, _) = Writes::method(fx.cx, root(s), Vec::new(), Change::Set);
        writes.push(format!("m.{method}({});", ident(&s.name)));
    }
    let writes = (!writes.is_empty()).then(|| writes.join(" "));
    lines.extend(replied(&mut fx, arm, op, writes));
    lines
}

/// An arm of one pretend among others, whose operation has its arguments under `names`: the name of the pretend as it
/// is, `_` where the arm needs nothing of it, and the statements.
fn one_of(cx: &mut Cx<'_>, p: &Pretend, arm: &PretendArm, op: &HandlerOp, names: &[String]) -> (String, String) {
    let own = walk::locals(&arm.body);
    let parts: Vec<&Param> = p.config.iter().chain(&p.state).collect();
    // The name of the pretend itself is nobody else's here.
    let mut taken = crate::decls::locals(&[], &[&arm.body]);
    taken.extend(parts.iter().map(|s| ident(&s.name)).chain(names.iter().cloned()));
    let mut free = std::iter::once("by".to_string()).chain((2..).map(|i| format!("by_{i}")));
    let held = free.find(|n| !taken.contains(n)).unwrap_or_default();
    let mut lines = Vec::new();
    // A name of the arm may be another argument's of the operation.
    let renamed = arm.params.iter().zip(names).filter(|((n, _), given)| ident(n) != **given && own.read.contains(n));
    let (to, from): (Vec<String>, Vec<String>) = renamed.map(|((n, _), given)| (ident(n), given.clone())).unzip();
    match (&to[..], &from[..]) {
        ([], _) => {}
        ([to], [from]) => lines.push(format!("let {to} = {from};")),
        _ => lines.push(format!("let {} = {};", tuple_text(to), tuple_text(from))),
    }
    let writes = !own.written.is_empty();
    let used = |s: &&&Param| own.read.contains(&s.name) || own.written.contains(&s.name);
    for s in parts.iter().filter(used) {
        let n = ident(&s.name);
        // What the arm writes goes back with the rest of the pretend.
        let (mt, clone) = match (own.written.contains(&s.name), writes && !cx.copy(&s.ty)) {
            (true, _) => ("mut ", ""),
            (false, true) => ("", ".clone()"),
            (false, false) => ("", ""),
        };
        lines.push(format!("let {mt}{n} = {held}.{n}{clone};"));
    }
    let back = writes.then(|| {
        let written = parts.iter().filter(|s| own.written.contains(&s.name)).map(|s| ident(&s.name));
        let rest = parts.iter().any(|s| !own.written.contains(&s.name)).then(|| format!("..{held}"));
        let value = format!("{} {{ {} }}", name(cx, p), written.chain(rest).collect::<Vec<_>>().join(", "));
        let value = answering(cx, p, "", &value);
        let (method, _) = Writes::method(cx, Root::Answer(p.handler), Vec::new(), Change::Set);
        format!("m.{method}({value});")
    });
    let mut fx = Fx::new(cx, None, true);
    lines.extend(replied(&mut fx, arm, op, back));
    let text = lines.join(" ");
    (if uses(&text, &held) { held } else { "_".into() }, text)
}
