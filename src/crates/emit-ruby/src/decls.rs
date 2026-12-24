//! One Ruby file per module: its types, constants, states, functions, rules and laws, in source order,
//! each under a comment that names the declaration and its line.

use crate::code;
use crate::expr::{keywords_from, lambda_text, wrap};
use crate::file::{ModuleFile, Printed};
use crate::gen_::{CORE, Fx, Gen, R};
use crate::names;
use crate::stmt::{assign, inlinable};
use spec_lang_ir::{FnId, ModuleId, Open, RuleId, RuleKind, TypeId};
use spec_lang_lir::facts::{Callee, Commit};
use spec_lang_lir::node::{Expr, ExprKind};
use spec_lang_lir::{Body, Contract, DTy, Extern, Field, Guard, Info, Layout, Param, TypeDecl, TypeDef, set_of};
use std::collections::BTreeSet;

/// The file of module `m`, or nothing when it declares nothing that runs.
pub(crate) fn module_file(g: &Gen<'_>, m: ModuleId) -> R<Option<Printed>> {
    let lir = g.lir;
    let facts = &g.facts;
    let mut file = ModuleFile::new(g, m);
    let mut decls: Vec<(u32, String)> = Vec::new();
    // A view stands behind the type whose values it has: both are of one declaration.
    let (views, types): (Vec<_>, Vec<_>) = lir.types.iter().enumerate().partition(|(_, t)| t.view_of.is_some());
    for (i, t) in types.into_iter().chain(views) {
        if t.info.module == m && (m != CORE || !t.info.args.is_empty()) && !t.is_generic() {
            let text = type_decl(g, TypeId(crate::id32(i)), t)?;
            decls.push((t.info.span.lo, file.declared("type", &t.info, &text)));
        }
    }
    for c in lir.consts.iter().filter(|c| c.info.module == m) {
        let mut fx = Fx::method(g, m);
        let name = g.names.method(&c.info);
        let value = fx.expr(&c.value)?;
        let literal = matches!(c.value.kind, ExprKind::Int(_) | ExprKind::Text(_) | ExprKind::Bool(_));
        let body = if literal && !code::multi(&value) {
            format!("def self.{name} = {}", value.s)
        } else {
            format!(
                "def self.{name}\n  return @{name} if defined?(@{name})\n\n{}\nend",
                code::indent(&assign(&format!("@{name}"), &value.s))
            )
        };
        decls.push((c.info.span.lo, file.declared("const", &c.info, &body)));
    }
    for (i, s) in lir.states.iter().enumerate().filter(|(_, s)| s.info.module == m) {
        let name = g.names.method(&s.info);
        let member = &g.names.world[i];
        let body = format!(
            "def self.{name} = Spec.world.{member}\n\ndef self.{name}=(value)\n  Spec.world = Spec.world.with({member}: value)\nend"
        );
        decls.push((s.info.span.lo, file.declared("state", &s.info, &body)));
    }
    for (i, f) in lir.fns.iter().enumerate().filter(|(_, f)| f.info.module == m && !f.is_generic()) {
        let mut text = callable(
            g,
            &Callable {
                info: &f.info,
                params: &f.params,
                guards: (&f.guards, &[]),
                contract: Contracts { of: &f.info.qualified, pre: &f.pre, olds: &f.olds, post: &f.post },
                body: &f.body,
                result: f.asks(),
                turn: facts.is_recursive(Callee::Fn(FnId(crate::id32(i)))),
                atomic: false,
                task: false,
            },
        )?;
        if let Some(size) = f.memo {
            text.push_str(&format!("\nSpec.memo(self, :{}, {size})", g.names.method(&f.info)));
        }
        decls.push((f.info.span.lo, file.declared("fn", &f.info, &text)));
    }
    for (i, r) in lir.rules.iter().enumerate().filter(|(_, r)| r.info.module == m && !r.is_generic()) {
        let id = RuleId(crate::id32(i));
        let task = r.kind == RuleKind::Task;
        // Whoever calls a rule that keeps its replies calls the one that acts.
        let of = r.first_of.map_or(&r.info, |of| &lir.rule(of).info);
        let text = callable(
            g,
            &Callable {
                info: &r.info,
                params: &r.params,
                guards: r.around_pre(),
                contract: Contracts { of: &of.qualified, pre: &r.pre, olds: &r.olds, post: &r.post },
                body: &r.body,
                result: r.asks(),
                turn: facts.is_recursive(Callee::Rule(id)),
                atomic: !task && facts.commit(id) == Commit::Undo,
                task,
            },
        )?;
        decls.push((r.info.span.lo, file.declared("rule", &r.info, &text)));
    }
    for l in lir.laws.iter().filter(|l| l.info.module == m) {
        let mut fx = Fx::method(g, m);
        let params = names::params(&l.params);
        l.params.iter().zip(&params).for_each(|(p, ruby)| fx.bind_named(&p.name, ruby));
        let body = fx.value_lines(&l.body)?;
        let text = def(g.names.method(&l.info), &params, &body);
        decls.push((l.info.span.lo, file.declared("law", &l.info, &text)));
    }
    if decls.is_empty() {
        return Ok(None);
    }
    decls.sort_by_key(|(at, _)| *at);
    let body = decls.into_iter().map(|(_, d)| d).collect::<Vec<_>>().join("\n\n");
    file.finish("module", g.names.module(m), &body).map(Some)
}

/// `def self.name(params)` over `body`; one line when the body is one short expression.
pub(crate) fn def(name: &str, params: &[String], body: &[String]) -> String {
    let head = code::list(&format!("def self.{name}"), "(", params, ")");
    let head = if params.is_empty() { format!("def self.{name}") } else { head };
    if let [one] = body
        && !one.contains('\n')
        && !head.contains('\n')
        && head.len() + one.len() + 3 <= code::WIDTH
        && !one.starts_with("return")
        && !one.contains(" = ")
    {
        return format!("{head} = {one}");
    }
    format!("{head}\n{}\nend", code::indent_lines(body))
}

/// The parameters as Ruby takes them, each bound in `fx`: by position up to the first default, then by keyword.
fn signature(fx: &mut Fx<'_>, params: &[Param]) -> R<Vec<String>> {
    let keywords = keywords_from(params);
    let mut out = Vec::new();
    for (i, (p, name)) in params.iter().zip(names::params(params)).enumerate() {
        let default = match &p.default {
            Some(d) => Some(fx.expr(d)?.s),
            None => None,
        };
        fx.bind_named(&p.name, &name);
        out.push(match default {
            _ if i < keywords => name,
            Some(d) => format!("{name}: {d}"),
            None => format!("{name}:"),
        });
    }
    Ok(out)
}

/// A `fn` or a rule, as its method does it.
struct Callable<'a> {
    info: &'a Info,
    params: &'a [Param],
    /// Those that are asked before `@pre`, and those behind it.
    guards: (&'a [Guard], &'a [Guard]),
    contract: Contracts<'a>,
    body: &'a Body,
    /// What the result has to be checked against.
    result: Option<&'a DTy>,
    /// It can call itself, so a call of it is one turn of the evaluation budget.
    turn: bool,
    /// It is one step that is undone when it ends without a value (`Spec.rule`).
    atomic: bool,
    /// The body of a task: what its steps committed stays, whatever becomes of it.
    task: bool,
}

/// `@pre` and `@post` of what a caller calls `of`, and what `@post` reads from before the body.
struct Contracts<'a> {
    of: &'a str,
    pre: &'a [Contract],
    olds: &'a [(String, Expr)],
    post: &'a [Contract],
}

/// `check` of every argument that its declared type may refuse, but of a trusted one.
pub(crate) fn argument_checks(fx: &mut Fx<'_>, params: &[Param]) -> R<Vec<String>> {
    let mut lines = Vec::new();
    for (p, local) in params.iter().zip(names::params(params)) {
        if fx.strict(&p.check) {
            if !p.trusted {
                lines.push(fx.checked(&p.check, local, &format!("argument `{}`", p.name))?);
            }
            fx.proved.push((p.name.clone(), p.check.clone()));
        }
    }
    Ok(lines)
}

/// `Spec.guard("Low") { 7 < n }`, with the data of its error when it has any.
pub(crate) fn guards<'g>(fx: &mut Fx<'_>, guards: impl IntoIterator<Item = &'g Guard>) -> R<Vec<String>> {
    let mut lines = Vec::new();
    for guard in guards {
        let cond = fx.scoped(|fx| fx.value_lines(&guard.cond))?;
        let mut args = vec![code::string(&guard.error.name)];
        if !guard.error.args.is_empty() {
            let data = code::list("", "[", &fx.exprs(&guard.error.args)?, "]");
            args.push(lambda_text(&[], &[data]));
            args.extend(fx.types_of(&guard.error.args).map(|types| format!("types: {types}")));
        }
        lines.push(code::block(&code::call("Spec.guard", &args).s, &[], &cond).s);
    }
    Ok(lines)
}

/// `Spec.pre("shop.pay", "n > 0" => -> { n > 0 })`: every condition by how it is written, asked in order.
fn asked(fx: &mut Fx<'_>, head: &str, of: &str, conditions: &[Contract]) -> R<Vec<String>> {
    if conditions.is_empty() {
        return Ok(Vec::new());
    }
    let mut args = vec![code::string(of)];
    let mut met = BTreeSet::new();
    for c in conditions.iter().filter(|c| met.insert(&c.text)) {
        let cond = fx.in_block(|fx| fx.value_lines(&c.cond))?;
        args.push(format!("{} => {}", code::string(&c.text), lambda_text(&[], &cond)));
    }
    Ok(vec![code::call(head, &args).s])
}

/// A `fn` or a rule: every argument against its declared type, a rule's guards in order and `@pre` between them, the
/// body, the result against its type and `@post`.
fn callable(g: &Gen<'_>, c: &Callable<'_>) -> R<String> {
    let mut fx = Fx::method(g, c.info.module);
    let sig = signature(&mut fx, c.params)?;
    (fx.in_task, fx.outside_rules) = (c.task, c.task);
    let mut lines = Vec::new();
    if c.turn {
        lines.push("Spec.turn".into());
    }
    lines.extend(argument_checks(&mut fx, c.params)?);
    let Contracts { of, pre, olds, post } = c.contract;
    lines.extend(guards(&mut fx, c.guards.0)?);
    lines.extend(asked(&mut fx, "Spec.pre", of, pre)?);
    lines.extend(guards(&mut fx, c.guards.1)?);
    for (name, before) in olds {
        let value = fx.scoped(|fx| fx.value_lines(before))?;
        let value = if g.facts.expr(before).can_fail() {
            code::block(&format!("Spec.old({})", code::string(of)), &[], &value)
        } else {
            wrap(value)
        };
        let name = fx.bind(name, false, true);
        lines.push(assign(&name, &value.s));
    }
    let check = fx.result_type(c.result)?;
    let mut body = body_lines(&mut fx, c.info, c.params, c.body, check)?;
    if !post.is_empty() {
        if leaves_early(c.body) {
            body = vec![format!("lambda do\n{}\nend.call", code::indent_lines(&body))];
        }
        let result = fx.bind("result", false, true);
        let gave = body.pop().unwrap_or_else(|| "nil".into());
        lines.append(&mut body);
        lines.push(assign(&result, &gave));
        lines.extend(asked(&mut fx, "Spec.post", of, post)?);
        body = vec![result];
    }
    lines.extend(body);
    let name = g.names.method(c.info);
    if c.atomic {
        let atomic = format!("Spec.rule do\n{}\nend", code::indent_lines(&lines));
        return Ok(def(name, &sig, &[atomic]));
    }
    Ok(def(name, &sig, &lines))
}

/// Whether a `return` leaves the body before its end.
fn leaves_early(body: &Body) -> bool {
    let (Body::Expr(e) | Body::Machine(e)) = body else { return false };
    matches!(&e.kind, ExprKind::Block(b) if !inlinable(b))
}

/// The body, its value last and checked.
fn body_lines(fx: &mut Fx<'_>, info: &Info, params: &[Param], body: &Body, check: Option<String>) -> R<Vec<String>> {
    let mut lines = Vec::new();
    match body {
        Body::Extern(x) => {
            let call = extern_call(info, params, x);
            lines.push(match &check {
                Some(t) => code::call(&format!("{t}.check"), &[call, code::string("the result")]).s,
                None => call,
            });
        }
        // The methods of a generic declaration are its instances.
        Body::Template => {}
        Body::Expr(Expr { kind: ExprKind::Block(b), .. }) | Body::Machine(Expr { kind: ExprKind::Block(b), .. }) => {
            lines.extend(fx.body_lines(b, check, true)?)
        }
        Body::Expr(e) | Body::Machine(e) => match &check {
            Some(t) => {
                let v = fx.expr(e)?.s;
                lines.push(code::call(&format!("{t}.check"), &[v, code::string("the result")]).s);
            }
            None => lines.extend(fx.value_lines(e)?),
        },
    }
    Ok(lines)
}

/// A foreign body: the library's runtime runs it, by `library#symbol`.
fn extern_call(info: &Info, params: &[Param], x: &Extern) -> String {
    let symbol = if x.library.is_empty() { x.symbol.clone() } else { format!("{}#{}", x.library, x.symbol) };
    let mut args = vec![code::string(&symbol), code::string(&info.qualified)];
    args.extend(names::params(params));
    code::call("Spec.extern", &args).s
}

fn type_decl(g: &Gen<'_>, id: TypeId, t: &TypeDecl) -> R<String> {
    let m = t.info.module;
    let name = g.names.type_const(id).to_string();
    if let Some(of) = t.view_of {
        return view(g, &name, of, t);
    }
    let spec_name = code::string(g.lir.written(&t.info));
    Ok(match &t.def {
        TypeDef::Template => String::new(),
        TypeDef::Alias { of } => {
            let mut fx = Fx::method(g, m);
            let of = fx.dty(of)?;
            code::block(&format!("{name} = Spec::Type.alias({spec_name})"), &[], &[of]).s
        }
        TypeDef::RuleSet { rules } => {
            let mut args = vec![spec_name];
            args.extend(rules.iter().map(|r| code::string(&g.lir.rule(*r).info.qualified)));
            format!("{name} = {}", code::call("Spec::Type.rules", &args).s)
        }
        TypeDef::Record { fields } => record(g, id, &spec_name, fields, t)?,
        TypeDef::Sum { variants } => {
            let mut fx = Fx::inside(g, m);
            fx.rooted = true;
            let spec = if t.recursive {
                let least = variants.iter().map(|v| v.height).min();
                let shortest: Vec<String> =
                    variants.iter().filter(|v| Some(v.height) == least).map(|v| v.name.clone()).collect();
                format!("spec {spec_name}, shortest: {}", code::words(&shortest))
            } else {
                format!("spec {spec_name}")
            };
            let mut lines = vec!["extend Spec::Sum".to_string(), String::new(), spec];
            for (tag, v) in (0..).zip(variants) {
                let members = g.names.members(id, Some(tag));
                let mut args = vec![code::string(&v.name)];
                args.extend(members.iter().map(|m| format!(":{m}")));
                if let Some(written) = renamed(&v.fields, members) {
                    args.push(format!("field_names: {written}"));
                }
                if v.fields.iter().any(|f| fx.strict(&f.check)) {
                    args.push("claims: true".into());
                }
                args.extend(field_labels(&v.fields));
                let head = code::call(&format!("{} = variant", g.names.variant_const(id, tag)), &args).s;
                lines.push(if v.fields.is_empty() {
                    head
                } else {
                    let types = field_types(&mut fx, &v.fields)?;
                    code::block(&head, &[], &[types]).s
                });
            }
            format!("module {name}\n{}\nend", code::indent_lines(&lines))
        }
    })
}

/// `PageInt2 = Spec::View.of(PageInt, "Page") { .. }`: what a type asks of the values of another.
fn view(g: &Gen<'_>, name: &str, of: TypeId, t: &TypeDecl) -> R<String> {
    let mut fx = Fx::method(g, t.info.module);
    let types = match &t.def {
        TypeDef::Record { fields } => field_types(&mut fx, fields)?,
        TypeDef::Sum { variants } => {
            let with_fields = variants.iter().filter(|v| !v.fields.is_empty());
            let types =
                with_fields.map(|v| Ok(format!("{} => {}", code::string(&v.name), field_types(&mut fx, &v.fields)?)));
            code::list("", "{", &types.collect::<R<Vec<_>>>()?, "}")
        }
        _ => return Err(g.unsupported(t.info.span, "a view of what is neither a record nor a sum")),
    };
    let args = [fx.type_ref(of), code::string(g.lir.written(&t.info))];
    let head = code::call(&format!("{name} = Spec::View.of"), &args).s;
    Ok(code::block(&head, &[], &[types]).s)
}

/// The fields as the program names them, when a member had to be called something else.
fn renamed(fields: &[Field], members: &[String]) -> Option<String> {
    let written: Vec<String> = fields.iter().map(|f| f.name.clone()).collect();
    (written != members).then(|| code::words(&written))
}

/// Who may see each field, when one is not for everybody.
fn field_labels(fields: &[Field]) -> Option<String> {
    let bits: Vec<u8> = fields.iter().map(|f| set_of(&f.labels).bits()).collect();
    let each: Vec<String> = bits.iter().map(u8::to_string).collect();
    bits.iter().any(|b| *b != 0).then(|| format!("labels: [{}]", each.join(", ")))
}

fn field_types(fx: &mut Fx<'_>, fields: &[Field]) -> R<String> {
    let types = fields.iter().map(|f| fx.dty(&f.check)).collect::<R<Vec<_>>>()?;
    Ok(code::list("", "[", &types, "]"))
}

/// `layout: { counted: { 3 => [1, 2] }, room: 28, rest: 4 }`: how the parts of a layout share its room.
fn shared(layout: &Layout) -> String {
    let counted = layout.open.iter().filter_map(|(field, open)| match open {
        Open::Counted { count, each } => Some(format!("{field} => [{count}, {each}]")),
        Open::Rest => None,
    });
    let counted = counted.collect::<Vec<_>>().join(", ");
    let mut said = if counted.is_empty() { "counted: {}".into() } else { format!("counted: {{ {counted} }}") };
    if let Some(room) = layout.room {
        said.push_str(&format!(", room: {room}"));
    }
    if let Some((rest, _)) = layout.open.iter().find(|(_, open)| *open == Open::Rest) {
        said.push_str(&format!(", rest: {rest}"));
    }
    format!("layout: {{ {said} }}")
}

/// A record: a `Data` whose `initialize` gives the defaults and checks every field that has a claim.
fn record(g: &Gen<'_>, id: TypeId, spec_name: &str, fields: &[Field], of: &TypeDecl) -> R<String> {
    let mut fx = Fx::inside(g, g.lir.ty(id).info.module);
    let name = g.names.type_const(id);
    let members = g.names.members(id, None);
    let head =
        code::call(&format!("{name} = Data.define"), &members.iter().map(|m| format!(":{m}")).collect::<Vec<_>>());
    let head = if members.is_empty() { format!("{name} = Data.define") } else { head.s };
    let mut spec = vec![spec_name.to_string()];
    spec.extend(renamed(fields, members));
    if of.recursive {
        spec.push("recursive: true".into());
    }
    spec.extend(field_labels(fields));
    spec.extend(of.layout.as_ref().map(shared));
    let spec_head = code::call("spec", &spec).s;
    let mut lines = vec![
        "extend Spec::Record".to_string(),
        String::new(),
        code::block(&spec_head, &[], &[field_types(&mut fx, fields)?]).s,
    ];
    let strict = fields.iter().any(|f| fx.strict(&f.check));
    if strict || fields.iter().any(|f| f.default.is_some()) {
        let mut params = Vec::new();
        for (f, member) in fields.iter().zip(members) {
            params.push(match &f.default {
                Some(d) => format!("{member}: {}", fx.expr(d)?.s),
                None => format!("{member}:"),
            });
        }
        let mut body = vec!["super".to_string()];
        if strict {
            body.push("self.class.claim!(self)".into());
        }
        lines.push(String::new());
        lines.push(format!("{}\n{}\nend", code::list("def initialize", "(", &params, ")"), code::indent_lines(&body)));
    }
    Ok(format!("{head} do\n{}\nend", code::indent_lines(&lines)))
}
