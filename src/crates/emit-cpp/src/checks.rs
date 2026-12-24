//! `tests/checks.cpp`: every check of the program as the suite runs it, with
//! the generators its properties and laws draw from.

use crate::decls::{Gives, ModuleDecls, Params, Unit, banner, body, origin, params, prologue, result};
use crate::drawn::{Pool, pools, walks};
use crate::emit::{Caller, Code, Fx, Gen, int_literal, machine_param, value};
use crate::family::Family;
use crate::given;
use crate::laws;
use crate::names::{path, string_literal};
use crate::patterns;
use crate::reach;
use crate::seen::{Sees, noted, repeats, typed};
use spec_lang_ir::num::{F64, Word};
use spec_lang_ir::{Open, TestId};
use spec_lang_lir::node::{Expr, ExprKind};
use spec_lang_lir::pending::UNPRINTED;
use spec_lang_lir::program::StateRole;
use spec_lang_lir::{Body, CaseTarget, CheckWhat, DTy, Field, Info, LTy, LabelKind, Layout, TypeDecl, TypeDef, set_of};
use std::collections::BTreeSet;
use std::fmt::Write;

/// The generators of every declared type some check draws, numbered as they are first asked for.
pub struct Gens<'g, 'a> {
    g: &'g Gen<'a>,
    pools: BTreeSet<Pool>,
    types: Vec<DTy>,
}

impl<'g, 'a> Gens<'g, 'a> {
    fn new(g: &'g Gen<'a>, pools: BTreeSet<Pool>) -> Self {
        Gens { g, pools, types: Vec::new() }
    }

    /// The call that draws one value of `d`.
    fn call(&mut self, d: &DTy) -> String {
        let i = match self.types.iter().position(|t| t == d) {
            Some(i) => i,
            None => {
                self.types.push(d.clone());
                self.types.len() - 1
            }
        };
        format!("draw_{i}(g)")
    }

    /// The call that draws the value of a place with these labels, beside those around it.
    pub fn place(&mut self, labels: &[LabelKind], d: &DTy) -> String {
        let call = self.call(d);
        match set_of(labels).bits() {
            0 => call,
            labels => call.replace("(g)", &format!("(g.under({labels}))")),
        }
    }

    /// A fresh base value of `d`, as the statements of a function that returns it. `ends`: unless told it does not,
    /// a type that holds itself ends at its depth limit.
    fn base(&mut self, d: &DTy, ends: bool) -> String {
        let g = self.g;
        let ty = g.dty(d);
        match d {
            DTy::Unit => "return rt::unit;".into(),
            DTy::Bool => "return g.rng.chance(1, 2);".into(),
            DTy::Text => "return g.text();".into(),
            DTy::Bytes => "return rt::test::draw_bytes(g);".into(),
            DTy::Token => "return rt::Token{g.text()};".into(),
            DTy::Url => format!("return rt::test::draw_url(g.rng, g.mentions.of.{});", Pool::Addresses.member()),
            DTy::Int | DTy::Range { .. } | DTy::Word(_) | DTy::Qty(..) => format!("return {};", number(d, None).s),
            DTy::Time | DTy::Date => format!("return {};", number(d, None).s),
            DTy::Decimal { .. } | DTy::Exact | DTy::Float => format!("return {};", number(d, None).s),
            DTy::Between { .. } | DTy::FloatRange { .. } => format!("return {};", number(d, None).s),
            // At its depth limit a collection that could hold another recursive value is empty, with nothing drawn.
            DTy::Option(_) | DTy::List(_) | DTy::Set(_) | DTy::Map(..) if ends && g.lir.holds_recursive(d) => {
                format!("if (g.ended()) return {{}};\n{}", self.base(d, false))
            }
            DTy::Option(inner) => {
                format!("if (g.rng.chance(1, 3)) return {{}};\nreturn {ty}{{{}}};", self.call(inner))
            }
            DTy::List(t) => {
                format!("return rt::test::draw_list<{}>(g, [&] {{ return {}; }});", g.dty(t), self.call(t))
            }
            DTy::Array(t, _) => {
                format!("return rt::test::draw_array<{ty}>([&] {{ return {}; }});", self.call(t))
            }
            DTy::Set(t) => {
                format!("return rt::test::draw_set<{}>(g, [&] {{ return {}; }});", g.dty(t), self.call(t))
            }
            DTy::Map(k, v) => format!(
                "return rt::test::draw_map<{}, {}>(g, [&] {{ return {}; }}, [&] {{ return {}; }});",
                g.dty(k),
                g.dty(v),
                self.call(k),
                self.call(v)
            ),
            // A braced list is evaluated in order.
            DTy::Tuple(ts) => {
                let items: Vec<String> = ts.iter().map(|t| self.call(t)).collect();
                format!("return {ty}{{{}}};", items.join(", "))
            }
            DTy::Atomic(t) => format!("return {ty}{{{}}};", self.call(t)),
            DTy::Where(b, claim) => match patterns::drawn(g.lir, *claim) {
                Some(walk) => walk,
                None => format!("return {};", self.call(b)),
            },
            DTy::Len { of, lo, hi } if **of == DTy::Bytes => {
                format!("return rt::test::sized_bytes(g, {}, {lo}, {hi});", self.call(of))
            }
            DTy::Len { of, lo, hi } => {
                format!("const rt::Text text = {};\nreturn g.sized(text, {lo}, {hi});", self.call(of))
            }
            DTy::Named(t) => match &g.lir.ty(*t).def {
                TypeDef::Alias { of } => format!("return {};", self.call(of)),
                TypeDef::Record { fields } => match &g.lir.ty(*t).layout {
                    Some(layout) => self.measured(&ty, layout, fields),
                    None => {
                        let items: Vec<String> = fields.iter().map(|f| self.place(&f.labels, &f.check)).collect();
                        format!("return {ty}{{{}}};", items.join(", "))
                    }
                },
                TypeDef::Sum { variants } if g.is_enum(*t) => {
                    format!("return static_cast<{ty}>(g.rng.below({}));", variants.len())
                }
                TypeDef::Sum { variants } if !g.lir.ty(*t).builtin => {
                    let all = format!("g.rng.below({})", variants.len());
                    let least = variants.iter().map(|v| v.height).min().unwrap_or(0);
                    let lowest: Vec<String> =
                        (0..variants.len()).filter(|i| variants[*i].height == least).map(|i| i.to_string()).collect();
                    // Among several, one draw picks; the only one is still drawn, for the draws after it.
                    let pick = if g.lir.ty(*t).recursive {
                        let some = format!("std::array<std::uint64_t, {}>{{{}}}", lowest.len(), lowest.join(", "));
                        format!("lowest ? {some}.at(g.rng.below({})) : {all}", lowest.len())
                    } else {
                        all
                    };
                    let mut s = format!("switch ({pick}) {{\n");
                    for (i, v) in variants.iter().enumerate() {
                        let items: Vec<String> = v.fields.iter().map(|f| self.place(&f.labels, &f.check)).collect();
                        let label = if i + 1 == variants.len() { "default".to_string() } else { format!("case {i}") };
                        let _ = writeln!(
                            s,
                            "{label}:\nreturn {ty}{{{}{{{}}}}};",
                            g.variant_name(*t, i as u32),
                            items.join(", ")
                        );
                    }
                    s + "}"
                }
                TypeDef::Sum { .. } => "rt::stop(\"E-GEN\", \"no value of a built-in sum can be drawn\");".into(),
                TypeDef::RuleSet { .. } | TypeDef::Template => {
                    "rt::stop(\"E-GEN\", \"no value of a rule set can be drawn\");".into()
                }
            },
            DTy::Id(_) => format!("return {ty}{{g.rng.between(rt::Int{{1}}, rt::Int{{9}})}};"),
            DTy::Regex => {
                let count = g.lir.patterns.len();
                let all: Vec<String> = (0..count).map(|i| format!("{ty}{{{}}}", patterns::name(i as i128))).collect();
                format!("return std::array<{ty}, {count}>{{{}}}.at(g.rng.below({count}));", all.join(", "))
            }
            DTy::Data | DTy::Func(..) | DTy::Unchecked(_) => {
                format!("return {UNPRINTED};")
            }
            DTy::Trace(_) => "rt::stop(\"E-GEN\", \"no value of `Trace` can be drawn\");".into(),
        }
    }

    /// Whether a value is one of `d`, as a function.
    pub fn conforms(&self, d: &DTy) -> String {
        let c = self.g.conform(d, "value", crate::emit::no_span());
        c.map_or("[](const auto&) { return true; }".into(), |c| {
            format!("[&](const {}& value) {{ return {c}; }}", self.g.dty(d))
        })
    }

    /// A record of a layout some of whose parts say how large others are, each field a local until all are there. One
    /// that is not of its type has all drawn again.
    fn measured(&mut self, ty: &str, layout: &Layout, fields: &[Field]) -> String {
        let g = self.g;
        let counts = (0..).zip(fields).any(|(i, _)| layout.counts(i).is_some());
        let mut out = match layout.room {
            Some(room) => format!("{}std::uint64_t left = {room};\n", if counts { "" } else { "const " }),
            // Whatever is counted has room.
            None if counts => "std::uint64_t left = UINT64_MAX;\n".into(),
            None => String::new(),
        };
        let mut asks = false;
        for (i, f) in (0..).zip(fields) {
            let at = match set_of(&f.labels).bits() {
                0 => "g".to_string(),
                labels => {
                    let _ = writeln!(out, "Gen g{i} = g.under({labels});");
                    format!("g{i}")
                }
            };
            let mut one = |d: &DTy| self.call(d).replace("(g)", &format!("({at})"));
            let mut bytes = |n: &str| format!("rt::test::sized_bytes({at}, {}, {n}, {n})", one(&DTy::Bytes));
            let (own, each) = (layout.of(i), layout.counts(i));
            let v = match (own, each, g.lir.unclaimed(&f.check)) {
                (Some(Open::Counted { count, .. }), _, DTy::List(item)) => {
                    let of = g.dty(item);
                    format!("rt::test::draw_items<{of}>({at}, f{count}, [&] {{ return {}; }})", one(item))
                }
                (Some(Open::Counted { count, .. }), ..) => bytes(&format!("f{count}")),
                (Some(Open::Rest), ..) if layout.room.is_some() => bytes("left"),
                (None, Some(each), DTy::Word(w)) => {
                    let most = u64::try_from((*w).max()).unwrap_or(u64::MAX);
                    let n = format!("rt::test::draw_count({at}, left, {each}, {most}U)");
                    if *w == Word::U64 { n } else { format!("static_cast<{}>({n})", value::word(*w)) }
                }
                _ => one(&f.check),
            };
            let _ = writeln!(out, "const {} f{i} = {v};", g.dty(&f.check));
            if (own.is_some() || each.is_some())
                && let Some(holds) = g.conform(&f.check, &format!("f{i}"), crate::emit::no_span())
            {
                asks = true;
                let _ = writeln!(out, "if (!({holds})) continue;");
            }
        }
        let made: Vec<String> = (0..fields.len()).map(|i| format!("f{i}")).collect();
        let made = format!("{out}return {ty}{{{}}};", made.join(", "));
        if !asks {
            return made;
        }
        let none = string_literal(&format!("no value of `{ty}` found in 400 tries"));
        format!("for (int i = 0; i < rt::test::kTries; ++i) {{\n{made}\n}}\nrt::stop(\"E-GEN\", {none});")
    }

    /// The statements that draw one field of a record at `value` anew, chosen by the draw.
    fn change(&mut self, d: &DTy) -> String {
        let g = self.g;
        let DTy::Named(t) = d else { return String::new() };
        // Where the parts of a layout say how large others are, one alone cannot change.
        let TypeDecl { def: TypeDef::Record { fields }, layout: None, .. } = g.lir.ty(*t) else { return String::new() };
        if fields.is_empty() {
            return String::new();
        }
        let mut out = format!("switch (g.other_field({})) {{\n", fields.len());
        for (i, f) in (0..).zip(fields) {
            let draw = self.place(&f.labels, &f.check);
            let _ = writeln!(out, "case {i}:\nvalue.{} = {draw};\nbreak;", g.field_name(*t, None, i));
        }
        out + "default:\nbreak;\n}\n"
    }

    /// Every generator asked for so far, and those they ask for in turn.
    fn print(&mut self) -> String {
        let g = self.g;
        let mut bodies = Vec::new();
        let mut i = 0;
        while i < self.types.len() {
            let d = self.types[i].clone();
            let ty = g.dty(&d);
            let base = self.base(&d, true);
            let holds = g.lir.holds_recursive(&d);
            let takes = repeats(g, &d);
            let mut first = String::new();
            if takes && holds {
                first.push_str("const bool outside = g.outside();\n");
            }
            // Inside a value of a type that holds itself, one level less is left.
            if let DTy::Named(t) = &d
                && g.lir.ty(*t).recursive
            {
                if matches!(g.lir.ty(*t).def, TypeDef::Sum { .. }) {
                    first.push_str("const bool lowest = g.ended();\n");
                }
                first.push_str("g.enter();\n");
            }
            let conform = self.conforms(&d);
            let name = string_literal(&ty);
            let mut body = if takes {
                let change = match self.change(&d) {
                    none if none.is_empty() => "[](auto&) {}".into(),
                    lines => format!("[&]({ty}& value) {{\n{lines}}}"),
                };
                let outside = if holds { "outside" } else { "true" };
                format!(
                    "rt::test::keep_or_take<{ty}>(g, &Typed::of_{i}, {outside}, [&]() -> {ty} {{\n{base}\n}}, {change}, {conform}, {name})"
                )
            } else if g.checks(&d) {
                format!("rt::test::keep<{ty}>([&]() -> {ty} {{\n{base}\n}}, {conform}, {name})")
            } else {
                String::new()
            };
            let noted = match noted(&self.pools, &d, "value", "seen") {
                none if none.is_empty() => none,
                put => format!("g.keep([&](Seen& seen) {{ {} }});\n", put.trim_end()),
            };
            body = match (body.is_empty(), noted.is_empty()) {
                (true, _) => base,
                (false, true) => format!("return {body};"),
                (false, false) => format!("const {ty} value = {body};\n{noted}return value;"),
            };
            bodies.push(format!("{ty} draw_{i}([[maybe_unused]] Gen g) {{\n{first}{body}\n}}\n"));
            i += 1;
        }
        let mut out = String::from(
            "// One generator per declared type a property or a law draws: the engine's algorithm, step for step.\n",
        );
        for (i, d) in self.types.iter().enumerate() {
            let _ = writeln!(out, "{} draw_{i}(Gen g);", g.dty(d));
        }
        out.push('\n');
        out + &bodies.join("\n")
    }
}

/// A fresh number of a declared type; from a range, whose `ends` are as they are stored.
fn number(d: &DTy, ends: Option<(i128, i128)>) -> Code {
    let whole = |n: i128| int_literal(n).s;
    // Of `lo..<hi` the last one is before `hi`.
    let last = |hi: i128, inclusive: bool| if inclusive { hi } else { hi - 1 };
    let ends_as =
        |of: &dyn Fn(i128) -> String| ends.map_or(String::new(), |(lo, hi)| format!(", {}, {}", of(lo), of(hi)));
    let known = |pool: Pool| format!("g.rng, g.known(&Typed::{})", pool.member());
    Code::atom(match d {
        DTy::Int => "g.number()".into(),
        DTy::Range { lo, hi, inclusive } => format!("g.range({}, {})", whole(*lo), whole(last(*hi, *inclusive))),
        DTy::Word(w) => {
            let w = *w;
            format!("rt::to_word<{}>(g.range({}, {}))", value::word(w), whole(w.min()), whole(w.max()))
        }
        DTy::Time => {
            let ends = ends_as(&|n| value::number(n, &LTy::Time).s);
            format!("rt::test::draw_time({}{ends})", known(Pool::Lengths))
        }
        DTy::Date => format!("rt::test::draw_date({})", known(Pool::Days)),
        DTy::Decimal { scale } => {
            let ends = ends_as(&whole);
            format!("rt::Decimal<{scale}>{{rt::test::draw_units({}, {scale}{ends})}}", known(Pool::Amounts))
        }
        DTy::Exact => format!("rt::test::draw_exact({})", known(Pool::Amounts)),
        DTy::Float => format!("rt::test::draw_float({})", known(Pool::Floats)),
        DTy::Qty(of, unit) => return value::quantity(&number(of, ends), unit),
        DTy::Between { of, lo, hi, inclusive } => return number(of, Some((*lo, last(*hi, *inclusive)))),
        DTy::FloatRange { of, lo, hi, inclusive } => {
            let hi = if *inclusive { *hi } else { F64::new(hi.get().next_down()) };
            let ends = format!("{}, {}", value::float(*lo).s, value::float(hi).s);
            let drawn = format!("rt::test::draw_float({}, {ends})", known(Pool::Floats));
            match &**of {
                DTy::Qty(_, unit) => return value::quantity(&Code::atom(drawn), unit),
                _ => drawn,
            }
        }
        // `drawn::refused` has refused any other.
        _ => UNPRINTED.into(),
    })
}

fn test_fn<'g>(g: &'g Gen<'_>, t: TestId) -> &'g str {
    &g.names.tests[t.index()]
}

/// `rt::test::begins(ctx, "shop.sells(3, _)");`: a run of a test begins, whose name has its arguments as they are given.
fn begins(fx: &mut Fx<'_, '_>, test: &Info, args: Vec<Option<String>>) -> String {
    if args.is_empty() {
        let name = string_literal(&format!("{}()", test.qualified));
        return format!("rt::test::begins({}, {name});\n", fx.ctx(test.span));
    }
    let name = string_literal(&test.qualified);
    let args: Vec<String> =
        args.into_iter().map(|a| a.map_or("\"_\"".to_string(), |a| format!("rt::str({a})"))).collect();
    format!("rt::test::begins({}, rt::test::named({name}, {{{}}}));\n", fx.ctx(test.span), args.join(", "))
}

/// A test as functions: its start world when it says one, and its steps, whose parameters are bound as a call binds
/// them. Forward declarations, then definitions.
fn test(g: &Gen<'_>, t: TestId) -> (String, String) {
    let d = g.lir.test(t);
    let name = test_fn(g, t);
    let (mut decl, given) = given::functions(g, t);
    let mut def = origin(g, "test", &d.info) + &given;
    let mut fx = Fx::new(g, Some("ctx"), d.info.span);
    let Params { plain, defaulted, names } = params(g, &mut fx, &d.params, Some(&machine_param()));
    let res = result(g, &d.result, &d.result_check);
    let mut out = String::new();
    if g.lir.kernel.is_some() {
        fx.caller = Caller::Test;
        if d.params.is_empty() {
            out.push_str(&begins(&mut fx, &d.info, Vec::new()));
        }
    }
    prologue(&mut fx, &d.params, &names, &mut out);
    for (p, local) in d.params.iter().zip(&names) {
        let _ = writeln!(out, "rt::test::argument({}, {});", string_literal(&p.name), fx.read(local));
    }
    let steps = Body::Expr(Expr::new(ExprKind::Block(d.body.clone()), d.result.clone(), d.info.span));
    let gives = Gives { ty: &d.result, check: d.result_check.as_ref(), promised: None };
    body(&mut fx, &steps, &names, gives, &mut out);
    decl.push_str(&fx.resolve(&format!("{res} steps_{name}({defaulted});\n")).replace("[[maybe_unused]] ", ""));
    let _ = writeln!(def, "{}", fx.resolve(&format!("{res} steps_{name}({plain}) {{\n{out}}}\n")));
    (decl, g.marked("test", &d.info, &def))
}

/// What the devices change before a call that a trace draws.
fn registers(g: &Gen<'_>, gens: &mut Gens<'_, '_>) -> String {
    if g.lir.devices.is_empty() {
        return String::new();
    }
    let mut out = String::from("suite.registers = [](World& world, Gen g) {\n");
    for d in &g.lir.devices {
        let LTy::Named(ty) = g.lir.state(d.registers).ty else { continue };
        let fields = g.fields(ty, None);
        for i in &d.readable {
            let f = &fields[*i as usize];
            let register = g.field(&g.member(d.registers), ty, None, *i);
            let _ = writeln!(out, "if (g.keeps()) {register} = {};", gens.place(&f.labels, &f.check));
        }
    }
    out + "};\n"
}

/// `tests/checks.cpp`.
pub fn checks(g: &Gen<'_>) -> Unit {
    let lir = g.lir;
    let pools = pools(lir);
    let mut gens = Gens::new(g, pools.clone());
    let mut sees = Sees::new(g, pools.clone());
    let tests: Vec<(String, String)> = (0..lir.tests.len()).map(|i| test(g, TestId(i as u32))).collect();

    let mut all_laws: String = lir.laws.iter().map(|l| laws::law(g, l, &mut gens, &mut sees)).collect();
    let drivers = laws::drivers(g, &mut gens, &mut sees);
    let mut world = String::from("suite.world_lines = []([[maybe_unused]] const World& world) {\nstd::string lines;\n");
    for (id, st) in g.states(StateRole::Program) {
        let name = string_literal(&st.info.qualified);
        let _ = writeln!(world, "lines += rt::test::line({name}, world.{});", g.state_field(id));
    }
    world.push_str("return lines;\n};\n");
    if lir.has_traces() {
        world.push_str("suite.draw_world = []([[maybe_unused]] Gen g, [[maybe_unused]] bool whole) {\n");
        world.push_str("World world = Machine{}.world;\n");
        for (id, st) in g.states(StateRole::Program) {
            let (field, drawn) = (g.state_field(id), gens.place(&st.info.labels, &st.check));
            let _ = writeln!(world, "if (whole || !g.keeps()) world.{field} = {drawn};");
        }
        world.push_str("return world;\n};\n");
        let _ = write!(
            world,
            "suite.see_world = []([[maybe_unused]] const World& world, [[maybe_unused]] Seen& seen) {{\n{}}};\n",
            sees.world()
        );
        world.push_str(&registers(g, &mut gens));
    }
    if let Some(k) = lir.kernel.as_ref().filter(|_| lir.has_traces()) {
        world.push_str(&laws::passing(g, k));
    }
    let mut rule_names = String::from("rt::name_rules({\n");
    for r in &lir.rules {
        let module = lir.modules[r.info.module.index()].name.rsplit('.').next().unwrap_or("").to_string();
        let ps: Vec<String> = r.params.iter().map(|p| string_literal(&p.name)).collect();
        let _ = writeln!(
            rule_names,
            "{{{}, {}, {{{}}}}},",
            string_literal(&module),
            string_literal(lir.written(&r.info)),
            ps.join(", ")
        );
    }
    rule_names.push_str("});\n");

    // The checks, in the order and with the names `spec-lang test` uses.
    let mut main = String::new();
    let mut law_index = 0;
    for c in &lir.checks {
        let name = string_literal(&c.name);
        match &c.what {
            CheckWhat::Test(t) => {
                let _ =
                    writeln!(main, "suite.test({name}, {}, {}, steps_{});", t.0, given::of_test(g, *t), test_fn(g, *t));
            }
            CheckWhat::Property(t) => {
                let test = lir.test(*t);
                let mut draws = String::new();
                let mut args = vec!["ctx".to_string()];
                for (i, p) in test.params.iter().enumerate() {
                    let _ = writeln!(draws, "const auto arg_{i} = {};", gens.place(&p.labels, &p.check));
                    args.push(format!("arg_{i}"));
                }
                let begins = lir.kernel.is_some().then(|| {
                    let mut fx = Fx::new(g, Some("ctx"), test.info.span);
                    begins(&mut fx, &test.info, args[1..].iter().cloned().map(Some).collect())
                });
                let begins = begins.unwrap_or_default();
                let _ = writeln!(
                    main,
                    "suite.property({name}, {}, {}, {}, []([[maybe_unused]] Gen g) -> Suite::Steps {{\n{draws}return [=](Machine& ctx) {{ {begins}steps_{}({}); }};\n}});",
                    string_literal(&test.info.qualified),
                    given::of_test(g, *t),
                    sees.mentions(&test.mentions),
                    test_fn(g, *t),
                    args.join(", ")
                );
            }
            CheckWhat::Law(l) => {
                let over = if lir.law(*l).trace.is_some() { "law" } else { "value_law" };
                let _ = writeln!(main, "suite.{over}({law_index});");
                law_index += 1;
            }
            CheckWhat::Case { target, args, expect } => {
                let mut fx = Fx::new(g, Some("ctx"), crate::emit::no_span());
                let mut row = String::new();
                let mut given: Vec<Option<Expr>> = Vec::new();
                for (i, a) in args.iter().enumerate() {
                    given.push(a.as_ref().map(|a| {
                        fx.span = a.span;
                        let n = format!("arg_{i}");
                        let _ = writeln!(row, "const auto {n} = {};", fx.expr(a).at(2));
                        fx.bind(&n, &n);
                        Expr::new(ExprKind::Local(n), a.ty.clone(), a.span)
                    }));
                }
                let how = match target {
                    CaseTarget::Test(t) => {
                        let steps = format!("steps_{}", test_fn(g, *t));
                        let d = lir.test(*t);
                        if lir.kernel.is_some() {
                            let args = given.iter().enumerate().map(|(i, a)| a.as_ref().map(|_| format!("arg_{i}")));
                            row.push_str(&begins(&mut fx, &d.info, args.collect()));
                        }
                        let answer = fx.answer_of_call(&steps, &d.params, &given, &d.result, expect);
                        let _ = writeln!(row, "return {answer};");
                        format!("suite.case_test({name}, {}, ", given::of_test(g, *t))
                    }
                    CaseTarget::Fn(f) => {
                        let result = lir.func(*f).result.clone();
                        let call = Expr::new(ExprKind::CallFn { func: *f, args: given }, result, fx.span);
                        let _ = writeln!(row, "return {};", fx.answer(&call, expect));
                        format!("suite.case_fn({name}, ")
                    }
                };
                let text = format!("{how}[]([[maybe_unused]] Machine& ctx) {{\n{row}}});");
                let _ = writeln!(main, "{}", fx.resolve(&text));
            }
        }
    }

    // What is kept are the values of the types that are drawn: every generator has been asked for.
    let (draws, seen) = (gens.print(), sees.print(&gens.types));
    let hides = lir.has_labels();
    let mut text = banner("every check of the program");
    text.push_str("// Each check as `spec-lang test` runs it; one JSON line per check on standard output.\n#include \"program/machine.hpp\"\n#include \"rt/suite.hpp\"\n");
    let mut used = reach::of_program(lir);
    used.families.extend(pools.iter().map(|p| p.family()).chain(lir.kernel.as_ref().map(|_| Family::Choice)));
    if walks(lir) {
        used.families.extend([Family::Pattern, Family::DrawPattern]);
    }
    let of_bytes = |d: &DTy| *d == DTy::Bytes || matches!(d, DTy::Named(t) if lir.ty(*t).layout.is_some());
    used.families.extend(gens.types.iter().any(of_bytes).then_some(Family::DrawBytes));
    let paired: Vec<String> =
        (0..lir.laws.len()).filter(|i| lir.laws[*i].beside.is_some()).map(|i| i.to_string()).collect();
    used.families.extend((!paired.is_empty()).then_some(Family::Pair));
    used.families.extend(laws::watches(g).then_some(Family::Ahead));
    used.families.extend(laws::plans(g).then_some(Family::Planned));
    used.families.extend(laws::hands_on(g).then_some(Family::Owned));
    text.push_str(&g.family_includes(&used, None));
    for m in &lir.modules {
        if !ModuleDecls::of(g, m.id).is_empty() {
            let _ = writeln!(text, "#include \"{}.hpp\"", path(&m.name));
        }
    }
    let mut suite = if lir.kernel.is_some() { "rt::test::WaitingSuite<Checks>".to_string() } else { "Checks".into() };
    if laws::watches(g) {
        suite = format!("rt::test::AheadSuite<{suite}>");
    }
    if laws::plans(g) {
        suite = format!("rt::test::PlannedSuite<{suite}>");
    }
    if !paired.is_empty() {
        suite = format!("rt::test::PairSuite<{suite}>");
        let _ = writeln!(all_laws, "suite.pairs = {{{}}};", paired.join(", "));
    }
    let _ = writeln!(
        text,
        "\nnamespace {{\n\nusing program::Machine;\nusing program::World;\n\n{}\n// The part of the suite that every program has, and all of this one's.\nusing Checks = rt::test::Suite<Machine, World, Typed>;\nusing Suite = {suite};\nusing Gen = rt::test::Gen<Typed>;\nusing Mentions = rt::test::Mentions<Typed>;\nusing Seen = rt::test::Seen<Typed>;\n",
        typed(g, &gens.types, &pools)
    );
    let _ = writeln!(text, "{draws}\n{seen}");
    tests.iter().for_each(|(decl, _)| text.push_str(decl));
    text.push('\n');
    tests.iter().for_each(|(_, def)| text.push_str(def));
    let _ = writeln!(
        text,
        "\nvoid run(const rt::test::Config& config) {{\nSuite suite{{config}};\n{rule_names}{world}{drivers}{all_laws}\n{main}}}\n\n}}  // namespace\n\nint main(int argc, char** argv) {{\nreturn rt::test::run_checks(argc, argv, run, {hides});\n}}"
    );
    Unit { path: "tests/checks.cpp".into(), text }
}
