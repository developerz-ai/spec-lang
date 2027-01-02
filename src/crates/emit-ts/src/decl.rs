//! Declarations every kind of file prints alike: a function with its parameters, its checks and its body, a parameter
//! as data, and a call of a declaration with its arguments in an array.

use crate::code::{Caller, Code, Contracts, Sink, prec, thunk};
use crate::names::{string_literal, template_part};
use crate::out::Out;
use spec_lang_lir::facts::Commit;
use spec_lang_lir::node::{Block, Expr};
use spec_lang_lir::program::{Guard, Param};
use spec_lang_lir::{DTy, Info, LTy, LabelKind, set_of, walk};

/// The body of a function.
#[derive(Clone, Copy, Debug)]
pub enum Body<'l> {
    Expr(&'l Expr),
    Block(&'l Block),
    /// A library's runtime does it.
    Foreign,
}

/// A `fn`, a rule, a law or a test, as a TypeScript function.
#[derive(Debug)]
pub struct Function<'l> {
    pub info: &'l Info,
    pub params: &'l [Param],
    /// The parameters take their defaults and are checked here, not by who calls.
    pub fills: bool,
    /// Its first parameter is the world.
    pub world: bool,
    /// Those asked before `@pre`, and those behind it.
    pub guards: (&'l [Guard], &'l [Guard]),
    pub contracts: Contracts<'l>,
    /// Where the results of its calls are kept: `@memo`.
    pub kept: Option<String>,
    pub caller: Caller,
    /// It can come to itself again.
    pub recurses: bool,
    /// The body runs so that a call that ends without a value leaves no trace.
    pub commit: Commit,
    pub result: &'l LTy,
    pub result_check: Option<&'l DTy>,
    pub body: Body<'l>,
}

/// What follows the members of a field, a parameter or a state that has labels: `, labels: 2`.
pub fn labels(on: &[LabelKind]) -> String {
    match set_of(on).bits() {
        0 => String::new(),
        labels => format!(", labels: {labels}"),
    }
}

impl<'l> Out<'_, 'l> {
    /// `export function name(w: World, no: bigint): null { ... }`.
    pub fn function(&mut self, f: &Function<'l>) {
        let name = self.plan.name(f.info).to_string();
        let world = f.world.then(|| self.machine_type("World"));
        let result = self.type_text(f.result);

        let mut code = Code::new(self, f.world);
        code.caller = f.caller;
        // What follows each parameter's name.
        let mut declared = Vec::new();
        let mut names = Vec::new();
        for p in f.params {
            let default = p.default.as_ref().filter(|_| f.fills).map(|d| code.default(d));
            let name = code.bind(&p.name);
            // What it is called when nothing reads it.
            code.reserve(&format!("_{name}"));
            names.push(name);
            let ty = code.out.type_text(&p.ty);
            declared.push(format!(": {ty}{}", default.map_or_else(String::new, |d| format!(" = {d}"))));
        }
        if f.recurses {
            // A call in the place of a result takes no room on the stack of Bun, so nothing else would end these.
            let turn = code.out.rt("turn");
            code.line(format!("{turn}();"));
        }
        if f.fills {
            code.check_params(f.params, &names);
        }
        let (before_pre, after_pre) = f.guards;
        before_pre.iter().for_each(|g| code.guard(g));
        code.owes(&f.contracts);
        // Every call owes its `@pre`, and is held to its types before that; a kept result spares the rest.
        let owed = if f.contracts.pre.is_empty() { 0 } else { code.position() };
        after_pre.iter().for_each(|g| code.guard(g));
        code.before(&f.contracts);
        let promises = !f.contracts.post.is_empty();
        if !promises {
            code.returns(f.result_check);
        }
        match f.body {
            Body::Expr(e) if promises => code.promised(&f.contracts, e, f.result, f.result_check),
            Body::Expr(e) => code.tail(e, Sink::Return),
            Body::Block(b) => code.tail_block(b),
            Body::Foreign => {
                names.iter().for_each(|n| code.reads(n));
                let foreign = code.out.foreign(f.info);
                let call = format!("{}({foreign}, [{}]) as {result}", code.out.rt("foreign"), names.join(", "));
                if promises {
                    code.promised_of(&f.contracts, call, f.result_check);
                } else {
                    code.give(call, None);
                }
            }
        }
        if f.contracts.again {
            let body = code.take_since(owed);
            let own = code.out.rt("ownCalls");
            code.line(format!("return {own}({}, () => {{\n{body}\n}});", string_literal(f.contracts.of)));
        }
        if let Some(kept) = &f.kept {
            let body = code.take_since(owed);
            names.iter().for_each(|n| code.reads(n));
            code.line(format!("return {kept}([{}], () => {{\n{body}\n}});", names.join(", ")));
        }
        let undo = f.commit == Commit::Undo;
        let world_used = code.world_used || undo;
        let (body, read) = code.finish();
        let body = body.join("\n");

        let param = |(name, rest)| format!("{}{name}{rest}", if read.contains(name) { "" } else { "_" });
        let mut params: Vec<String> = names.iter().zip(declared).map(param).collect();
        if let Some(world) = world {
            params.insert(0, format!("{}: {world}", if world_used { "w" } else { "_w" }));
        }
        self.file.line(format!("export function {name}({}): {result} {{", params.join(", ")));
        if undo {
            let atomic = self.rt("atomic");
            self.file.line(format!("return {atomic}(w, () => {{\n{body}\n}});"));
        } else {
            self.file.line(body);
        }
        self.file.line("}");
    }

    /// The default of parameter `i` as a function of the world and the arguments before it, `a`.
    pub fn default_of(&mut self, params: &[Param], i: usize, caller: Caller) -> Option<String> {
        let d = params[i].default.as_ref()?;
        let mut code = Code::new(self, true);
        code.caller = caller;
        code.reserve("a");
        for (k, earlier) in params[..i].iter().enumerate() {
            let ty = code.out.type_text(&earlier.ty);
            code.bind_as(&earlier.name, &format!("(a[{k}] as {ty})"), false);
        }
        let value = code.default(d);
        let reads = params[..i].iter().any(|p| walk::mentions(d, &p.name));
        Some(format!("{} => {value}", taking(code.world_used, reads)))
    }

    /// Parameters as data: `{ name: "no", type: TaskNo, hasDefault: false }`; a default too, when it reads neither a
    /// state nor another parameter. A trace of a program in which something waits needs any other as well.
    pub fn param_infos(&mut self, params: &[Param]) -> String {
        (0..params.len()).map(|i| self.param_info(params, i)).collect::<Vec<_>>().join(", ")
    }

    fn param_info(&mut self, params: &[Param], i: usize) -> String {
        let p = &params[i];
        let ty = self.declared_value(&p.check);
        let is_closed = |d: &&Expr| self.plan.facts.expr(d).is_constant() && !self.plan.worlds.is_read_by(d);
        let closed = p.default.as_ref().filter(is_closed);
        let default = if let Some(d) = closed {
            let value = Code::new(self, false).expr(d);
            format!(", default: {}", thunk(&value))
        } else if self.plan.lir.kernel.is_some() {
            let fills = self.default_of(params, i, Caller::Rule);
            fills.map_or_else(String::new, |d| format!(", fills: {d}"))
        } else {
            String::new()
        };
        let name = string_literal(&p.name);
        let unseen = if let DTy::Unchecked(_) = p.check { ", unseen: true" } else { "" };
        let owned = p.owned.map(|s| format!(", owned: {}", string_literal(self.plan.state(s)))).unwrap_or_default();
        format!(
            "{{ name: {name}, type: {ty}, hasDefault: {}{default}{owned}{unseen}{} }}",
            p.default.is_some(),
            labels(&p.labels)
        )
    }

    /// `(w, a) => add(w, a[0] as string)`: the declaration as a function of the world and an array of arguments.
    pub fn applied(&mut self, callee: &str, world: bool, params: &[Param], fills: bool) -> String {
        let mut args: Vec<String> = world.then(|| "w".to_string()).into_iter().collect();
        for (i, p) in params.iter().enumerate() {
            let ty = self.type_text(&p.ty);
            args.push(match &p.ty {
                _ if !fills || p.default.is_none() => format!("a[{i}] as {ty}"),
                LTy::Func(..) => format!("a[{i}] as ({ty}) | undefined"),
                _ => format!("a[{i}] as {ty} | undefined"),
            });
        }
        let (w, a) = (if world { "w" } else { "_w" }, if params.is_empty() { "_a" } else { "a" });
        format!("({w}, {a}) => {callee}({})", args.join(", "))
    }
}

impl<'l> Code<'_, '_, 'l> {
    /// A parameter's default. The check stage has refused one that changes something; the facts would say it of any that
    /// calls a function by its value, where another caller hands on one that does.
    pub fn default(&mut self, d: &Expr) -> String {
        self.expr(d).at(prec::ARROW)
    }

    pub fn check_params(&mut self, params: &[Param], names: &[String]) {
        for (p, name) in params.iter().zip(names) {
            if self.out.plan.facts.asks(p) {
                let ty = self.out.declared_value(&p.check);
                let what = template_part(&p.name);
                let check = self.out.rt("check");
                self.reads(name);
                self.line(format!("{check}({ty}, {name}, \"argument `{what}`\");"));
            }
        }
    }

    /// `if (!cond) rt.fail("E");`
    pub fn guard(&mut self, g: &Guard) {
        let from = self.position();
        let refused = self.refused(&g.cond);
        let fail = self.under(&g.cond, false, |c| c.fail(&g.error.name, &g.error.args)).s;
        self.line(format!("if ({refused}) {fail};"));
        self.mark("guard", g.cond.span, from);
        self.assume(&g.cond, true);
    }
}

/// The parameters of a function of the world and of some arguments, `a`: those of them that it reads.
pub fn taking(world: bool, arguments: bool) -> &'static str {
    match (world, arguments) {
        (true, true) => "(w, a)",
        (false, true) => "(_w, a)",
        (true, false) => "(w)",
        (false, false) => "()",
    }
}
