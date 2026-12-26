//! One spec-lang module as one TypeScript file: its types, each a TypeScript type and a runtime `Type` of the same
//! name, its constants, functions, rules and laws, in the order they are declared within each kind.

use crate::code::{Caller, Code, Contracts, prec, thunk};
use crate::decl::{Body, Function, labels};
use crate::file::Printed;
use crate::names::string_literal;
use crate::out::Out;
use crate::plan::{Plan, is_literal, of_runtime};
use spec_lang_diag::Diag;
use spec_lang_emit::Text;
use spec_lang_ir::{FnId, ModuleId, RuleId, RuleKind, TypeId};
use spec_lang_lir::facts::{Callee, Commit};
use spec_lang_lir::program::{self, Const, Extern, Field, Func, Law, Rule, TypeDecl, TypeDef, Variant};
use spec_lang_lir::{ClaimId, DTy, Info, LTy, Param};

/// `src/todo/board.ts`.
pub fn module_file(plan: &Plan<'_>, m: ModuleId) -> Result<Printed, Vec<Diag>> {
    let lir = plan.lir;
    let mut out = Out::new(plan, &plan.module(m).path, &format!(" from module {}.", plan.source(m)), Some(m));
    let here = |info: &Info| info.module == m;
    for (id, t) in (0..).map(TypeId).zip(&lir.types).filter(|(_, t)| here(&t.info) && !of_runtime(&t.info)) {
        match &t.def {
            TypeDef::RuleSet { .. } | TypeDef::Template => {}
            TypeDef::Alias { of } => out.declaration("type", &t.info, |out| out.alias(&t.info, of)),
            TypeDef::Record { fields } => out.declaration("type", &t.info, |out| out.record(id, t, fields)),
            TypeDef::Sum { variants } => out.declaration("type", &t.info, |out| out.sum(id, t, variants)),
        }
    }
    (0..).map(ClaimId).zip(&lir.claims).filter(|(_, c)| c.module == m).for_each(|(id, _)| out.named_claim_decl(id));
    lir.consts.iter().filter(|c| here(&c.info)).for_each(|c| out.constant(c));
    for (id, f) in (0..).map(FnId).zip(&lir.fns).filter(|(_, f)| here(&f.info) && !f.is_generic()) {
        out.func(id, f, plan.worlds.is_given_to(id));
    }
    for (r, id) in lir.rules.iter().zip((0..).map(RuleId)).filter(|(r, _)| here(&r.info) && !r.is_generic()) {
        // The steps of a task are commits of their own: what they did stays when it fails.
        out.rule(id, r, if r.kind == RuleKind::Task { Commit::NoUndo } else { plan.facts.commit(id) });
    }
    lir.laws.iter().filter(|l| here(&l.info)).for_each(|l| out.law(l));
    out.finish()
}

impl<'l> Out<'_, 'l> {
    // ---- types ----

    fn alias(&mut self, info: &Info, of: &DTy) {
        let text = self.declared_text(of);
        self.file.line(format!("export type {} = {text};", self.plan.name(info)));
        let value = self.declared_value(of);
        self.type_const(info, "AliasType", "alias", &text, value);
    }

    fn record(&mut self, id: TypeId, t: &TypeDecl, fields: &[Field]) {
        if t.view_of.is_none() {
            let name = self.plan.name(&t.info);
            let properties = self.properties(id, 0, fields);
            self.file.line(match fields {
                [] => format!("export type {name} = Record<string, never>;"),
                _ => format!("export interface {name} {{ {properties} }}"),
            });
            self.file.blank();
        }
        let value = format!("[{}]", self.fields(id, 0, fields));
        let of = self.type_text(&LTy::Named(id));
        self.type_const(&t.info, "RecordType", "record", &of, value);
    }

    fn sum(&mut self, id: TypeId, t: &TypeDecl, variants: &[Variant]) {
        if t.view_of.is_none() {
            let member = |(tag, v): (usize, &Variant)| {
                format!("{{ readonly kind: {}; {} }}", string_literal(&v.name), self.properties(id, tag, &v.fields))
            };
            let members: Vec<String> = variants.iter().enumerate().map(member).collect();
            let members = if members.is_empty() { "never".to_string() } else { members.join(" | ") };
            self.file.line(format!("export type {} = {members};", self.plan.name(&t.info)));
        }
        let mut declared = Vec::new();
        for (tag, v) in variants.iter().enumerate() {
            let mut args = vec![string_literal(&v.name)];
            if !v.fields.is_empty() {
                args.push(format!("[{}]", self.fields(id, tag, &v.fields)));
            }
            declared.push(format!("{}({})", self.rt("variant"), args.join(", ")));
        }
        let of = self.type_text(&LTy::Named(id));
        self.type_const(&t.info, "SumType", "oneOf", &of, format!("[{}]", declared.join(", ")));
    }

    /// `export const Task: rt.RecordType<Task> = rt.record<Task>("todo.board.Task", () => [...]);`. What `Page[Score]`
    /// asks of a `Page[Int]` is a value like it: `export const PageInt2: rt.RecordType<PageInt> = ..`.
    fn type_const(&mut self, info: &Info, class: &str, make: &str, of: &str, declared: String) {
        let (class, make) = (self.rt(class), self.rt(make));
        let (name, qualified) = (self.plan.name(info), string_literal(&info.qualified));
        let declared = thunk(&Text::atom(declared));
        // The runtime takes the name in the source from the qualified one, where it is the end of that.
        let written = self.plan.lir.written(info);
        let ends = info.qualified.rsplit('.').next() == Some(written);
        let written = if ends { String::new() } else { format!(", {}", string_literal(written)) };
        self.file.line(format!("export const {name}: {class}<{of}> = {make}<{of}>({qualified}, {declared}{written});"));
    }

    /// `readonly no: bigint; readonly title: string;`.
    fn properties(&mut self, id: TypeId, tag: usize, fields: &[Field]) -> String {
        let plan = self.plan;
        let names = plan.fields(id, tag).iter();
        names
            .zip(fields)
            .map(|(n, f)| format!("readonly {n}: {};", self.type_text(&f.ty)))
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// `rt.field("no", "no", TaskNo), rt.field("note", "note", rt.text, () => "")`.
    fn fields(&mut self, id: TypeId, tag: usize, fields: &[Field]) -> String {
        let plan = self.plan;
        let mut out = Vec::new();
        for (property, f) in plan.fields(id, tag).iter().zip(fields) {
            let mut args = vec![string_literal(&f.name), string_literal(property), self.declared_value(&f.check)];
            args.extend(f.default.as_ref().map(|d| thunk(&Code::new(self, false).expr(d))));
            let field = format!("{}({})", self.rt("field"), args.join(", "));
            out.push(match labels(&f.labels) {
                none if none.is_empty() => field,
                labels => format!("{{ ...{field}{labels} }}"),
            });
        }
        out.join(", ")
    }

    /// The claim's own value, when some write asks for it apart from its type.
    fn named_claim_decl(&mut self, c: ClaimId) {
        if let Some(name) = self.plan.claim(c) {
            let claim = self.claim_body(c);
            self.file.blank();
            self.file.line(format!("export const {name} = {claim};"));
        }
    }

    // ---- values and functions ----

    fn constant(&mut self, c: &Const) {
        self.declaration("const", &c.info, |out| {
            let name = out.plan.name(&c.info);
            let ty = out.type_text(&c.ty);
            let value = Code::new(out, false).expr(&c.value);
            if is_literal(&c.value) {
                out.file.line(format!("export const {name}: {ty} = {};", value.s));
            } else {
                let lazy = out.rt("lazy");
                out.file.line(format!("export const {name} = {lazy}((): {ty} => {});", value.at(prec::ARROW)));
            }
        });
    }

    fn func(&mut self, id: FnId, f: &'l Func, world: bool) {
        let recurses = self.plan.facts.is_recursive(Callee::Fn(id));
        self.declaration("fn", &f.info, |out| {
            let body = out.body(&f.body, &f.info, &f.params, &f.result);
            let kept = out.kept(f);
            out.function(&Function {
                info: &f.info,
                params: &f.params,
                fills: true,
                world,
                guards: (&f.guards, &[]),
                contracts: Contracts { of: &f.info.qualified, pre: &f.pre, olds: &f.olds, post: &f.post, again: false },
                kept,
                caller: Caller::Rule,
                recurses,
                commit: Commit::ReadOnly,
                result: &f.result,
                result_check: f.asks(),
                body,
            });
        });
    }

    /// Where the results of a `fn` with `@memo` are kept, which this declares.
    fn kept(&mut self, f: &Func) -> Option<String> {
        let plan = self.plan;
        let (size, name) = (f.memo?, plan.kept(&f.info)?);
        // Results are kept by the text of the arguments, and a function has none of its own.
        if f.params.iter().any(|p| !p.ty.comparable()) {
            self.unsupported(f.info.span, "`@memo` on a `fn` that takes a function");
        }
        let args: Vec<String> = f.params.iter().map(|p| self.type_text(&p.ty)).collect();
        let types: Vec<String> = f.params.iter().map(|p| self.type_value(&p.ty)).collect();
        let result = self.type_text(&f.result);
        let make = self.rt("memo");
        let tuple = self.rt("tuple");
        self.file.line(format!(
            "const {name} = {make}<readonly [{}], {result}>({size}, () => {tuple}({}));",
            args.join(", "),
            types.join(", ")
        ));
        self.file.blank();
        Some(name.to_string())
    }

    fn rule(&mut self, id: RuleId, r: &'l Rule, commit: Commit) {
        let task = r.kind == RuleKind::Task;
        let plan = self.plan;
        let again = !r.pre.is_empty() && plan.facts.rules[id.index()].calls.contains(&Callee::Rule(id));
        let of = &r.first_of.map_or(r, |of| plan.lir.rule(of)).info.qualified;
        let contracts = Contracts { of, pre: &r.pre, olds: &r.olds, post: &r.post, again };
        self.declaration(if task { "task" } else { "rule" }, &r.info, |out| {
            let body = out.body(&r.body, &r.info, &r.params, &r.result);
            out.function(&Function {
                info: &r.info,
                params: &r.params,
                fills: true,
                world: true,
                guards: r.around_pre(),
                contracts,
                kept: None,
                caller: if task { Caller::Task } else { Caller::Rule },
                recurses: plan.facts.is_recursive(Callee::Rule(id)),
                commit,
                result: &r.result,
                result_check: r.asks(),
                body,
            });
        });
    }

    fn law(&mut self, l: &'l Law) {
        let world = self.plan.worlds.is_read_by(&l.body);
        self.declaration("law", &l.info, |out| {
            out.function(&Function {
                info: &l.info,
                params: &l.params,
                fills: false,
                world,
                guards: (&[], &[]),
                contracts: Contracts::default(),
                kept: None,
                caller: Caller::Rule,
                recurses: false,
                commit: Commit::ReadOnly,
                result: &LTy::Bool,
                result_check: None,
                body: Body::Expr(&l.body),
            });
        });
    }

    fn body(&mut self, body: &'l program::Body, info: &Info, params: &[Param], result: &LTy) -> Body<'l> {
        match body {
            program::Body::Expr(e) | program::Body::Machine(e) => Body::Expr(e),
            program::Body::Extern(x) => {
                self.foreign_decl(info, x, params, result);
                Body::Foreign
            }
            program::Body::Template => {
                self.unsupported(info.span, "a generic declaration");
                Body::Foreign
            }
        }
    }

    /// What a `foreign` declaration is, beside its function: what a library's runtime binds. Its types are asked for when
    /// it is, as those of a record are: one of another module may not be there yet while the modules load.
    fn foreign_decl(&mut self, info: &Info, x: &Extern, params: &[Param], result: &LTy) {
        let (make, class) = (self.rt("extern"), self.rt("ExternInfo"));
        let params = self.param_infos(params);
        let result = self.type_value(result);
        let [id, lang, library, symbol] =
            [&info.qualified, &x.lang, &x.library, &x.symbol].map(|text| string_literal(text));
        self.file.line(format!(
            "export const {}: {class} = {make}({{ id: {id}, lang: {lang}, library: {library}, symbol: {symbol} }}, () => ({{ params: [{params}], result: {result} }}));",
            self.plan.foreign(info)
        ));
        self.file.blank();
    }
}
