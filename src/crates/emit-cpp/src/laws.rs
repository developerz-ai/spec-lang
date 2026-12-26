//! What the suite is told of the laws: each with the draws of its parameters, where its traces start and what happens in
//! them, and the rules those call.

use crate::checks::Gens;
use crate::decls::origin;
use crate::emit::{Declared, Fx, Gen, Ret, int_literal, value};
use crate::given;
use crate::names::string_literal;
use crate::seen::Sees;
use spec_lang_ir::{RuleId, RuleKind};
use spec_lang_lir::program::Kernel;
use spec_lang_lir::{LTy, Law, Param, Rule};
use std::collections::BTreeSet;
use std::fmt::Write;

/// The numbers of some rules, as a braced list has them.
fn numbers(g: &Gen<'_>, rules: &[RuleId]) -> String {
    rules.iter().map(|r| g.rule_const(*r)).collect::<Vec<_>>().join(", ")
}

/// Whether some of its traces have planned faults: then its other parameters take what the call of one was given.
fn is_planned(l: &Law) -> bool {
    !l.calls_out.is_empty()
}

/// An empty list is a value of every list type, and `none` of every option: here each has a type of its own. A law where
/// that can be told, whose call hands on such a value of another type than its parameter's, is refused.
fn refuse_likes(g: &Gen<'_>, l: &Law, p: &Param) {
    fn alike(a: &LTy, b: &LTy) -> bool {
        a == b
            || match (a, b) {
                (LTy::List(_), LTy::List(_))
                | (LTy::Set(_), LTy::Set(_))
                | (LTy::Option(_), LTy::Option(_))
                | (LTy::Map(..), LTy::Map(..)) => true,
                (LTy::Tuple(a), LTy::Tuple(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| alike(a, b)),
                _ => false,
            }
    }
    let given = l.calls_out.iter().flat_map(|r| &g.lir.rule(*r).params);
    if given.map(|given| &given.ty).any(|ty| *ty != p.ty && alike(ty, &p.ty)) {
        g.unsupported(l.info.span, "a law whose task takes a collection of another type than a parameter of the law");
    }
}

/// `suite.laws.push_back({..});`
pub fn law(g: &Gen<'_>, l: &Law, gens: &mut Gens<'_, '_>, sees: &mut Sees<'_, '_>) -> String {
    let mut fx = Fx::new(g, Some("ctx"), l.info.span);
    // What `bind` is given, which a parameter of the law may be called too.
    let (drawer, given) = (fx.fresh("g"), fx.fresh("given"));
    let mut draws = String::new();
    let mut lines = Vec::new();
    // Every parameter is drawn before the first takes something else.
    let mut taken = String::new();
    let constant = if is_planned(l) { "" } else { "const " };
    let (mut trace, mut beside) = (String::from("trace"), String::new());
    for (i, p) in l.params.iter().enumerate() {
        let Declared { mark, name, .. } = fx.declare(&p.name);
        if Some(i) == l.trace {
            trace = name;
        } else if Some(i) == l.beside {
            beside = format!(" {name}");
        } else {
            let _ = writeln!(draws, "{mark}{constant}auto {name} = {};", gens.place(&p.labels, &p.check));
            if is_planned(l) {
                let _ = writeln!(taken, "rt::test::take({given}, {name}, {});", gens.conforms(&p.check));
                refuse_likes(g, l, p);
            }
            lines.push(format!("rt::test::line({}, {name})", string_literal(&p.name)));
        }
    }
    let mut body = String::new();
    fx.tail(&l.body, &mut body, Ret::Value);
    let holds = format!(
        "[=]([[maybe_unused]] Machine& ctx, [[maybe_unused]] const rt::Trace<World>& {trace}, [[maybe_unused]] const rt::Trace<World>&{beside}) -> bool {{\n{body}}}"
    );
    let drawn = if lines.is_empty() { String::new() } else { format!(", [=] {{ return {}; }}", lines.join(" + ")) };
    let under: Vec<String> = l.starts_under.iter().map(|u| u.index().to_string()).collect();
    let mut parts = vec![
        format!(".name = {}", string_literal(&l.info.qualified)),
        format!(
            ".bind = []([[maybe_unused]] Gen {drawer}, [[maybe_unused]] std::vector<rt::Dyn>& {given}) -> Suite::Bound {{\n{draws}{taken}return {{{holds}{drawn}}};\n}}"
        ),
        format!(".traced = {{{}}}", numbers(g, &l.traced)),
        format!(".start = {{{}}}", numbers(g, &l.start_rules)),
        format!(".whole_decides = {}", l.whole_decides),
        format!(".starts_under = {{{}}}", under.join(", ")),
        format!(".has_params = {}", l.others().next().is_some()),
    ];
    parts.extend(crate::things::of(g.lir, l).map(|kinds| format!(".things = {{{kinds}}}")));
    parts.push(format!(".mentions = {}", sees.mentions(&l.mentions)));
    if l.ahead {
        parts.push(".ahead = true".into());
        parts.extend(l.horizon.map(|d| format!(".longest = {}", int_literal(d).at(2))));
    }
    parts.extend(given::of_law(g, l).map(|given| format!(".given = {given}")));
    // A parameter is read by its line too.
    let text = fx.resolve(&format!("suite.laws.push_back({{{}}});", parts.join(",\n")));
    g.marked("law", &l.info, &(origin(g, "law", &l.info) + &text + "\n"))
}

/// Whether some law is asked of traces with planned faults.
pub fn plans(g: &Gen<'_>) -> bool {
    g.lir.laws.iter().any(is_planned)
}

/// Whether the time after a trace is watched: some law asks for it, and something waits.
pub fn watches(g: &Gen<'_>) -> bool {
    g.lir.kernel.is_some() && g.lir.laws.iter().any(|l| l.ahead)
}

/// The argument of an event for a parameter.
fn argument(g: &Gen<'_>, i: usize, p: &Param) -> String {
    format!("e.args.at({i}).as<{}>()", g.ty(&p.ty))
}

/// The parameters of a rule that take a value from its owner, each with its place and the ledger as the world has it.
struct Owned<'g, 'a> {
    g: &'g Gen<'a>,
    params: Vec<(usize, &'a Param, String)>,
    /// Each ledger once.
    ledgers: BTreeSet<String>,
}

impl<'g, 'a> Owned<'g, 'a> {
    fn of(g: &'g Gen<'a>, rule: &'a Rule) -> Self {
        let taken = |(i, p): (usize, &'a Param)| Some((i, p, g.state_field(p.owned?).to_string()));
        let params: Vec<_> = rule.params.iter().enumerate().filter_map(taken).collect();
        let ledgers = params.iter().map(|(_, _, ledger)| ledger.clone()).collect();
        Owned { g, params, ledgers }
    }

    /// What is left of each ledger, as locals.
    fn left(&self) -> String {
        self.ledgers.iter().map(|l| format!("rt::test::Left left_{l}{{world.{l}}};\n")).collect()
    }

    /// The values that a drawn call takes, as locals.
    fn drawn(&self) -> String {
        let each = |(i, _, l): &(usize, &Param, String)| format!("const auto own_{i} = left_{l}.draw(g.rng);\n");
        self.left() + &self.params.iter().map(each).collect::<String>()
    }

    /// Whether a world has enough of them, and whether it has those of a call.
    fn asked(&self) -> Vec<String> {
        if self.params.is_empty() {
            return Vec::new();
        }
        let wanted = |l: &String| self.params.iter().filter(|(_, _, of)| of == l).count();
        let enough: Vec<String> = self.ledgers.iter().map(|l| format!("world.{l}.size() >= {}", wanted(l))).collect();
        let takes = |(i, p, l): &(usize, &Param, String)| format!("left_{l}.take({})", argument(self.g, *i, p));
        let takes: Vec<String> = self.params.iter().map(takes).collect();
        vec![
            format!(".callable = [](const World& world) {{ return {}; }}", enough.join(" && ")),
            format!(
                ".owned = [](const World& world, const rt::Event& e) {{\n{}return {};\n}}",
                self.left(),
                takes.join(" && ")
            ),
        ]
    }
}

/// Whether a trace hands on what somebody owns.
pub fn hands_on(g: &Gen<'_>) -> bool {
    let called = g.lir.laws.iter().flat_map(|l| l.traced.iter().chain(&l.start_rules));
    called.flat_map(|r| &g.lir.rule(*r).params).any(|p| p.owned.is_some())
}

/// `suite.rules[..] = {..};`: every rule that a trace calls, and those of which it only looks at the calls.
pub fn drivers(g: &Gen<'_>, gens: &mut Gens<'_, '_>, sees: &mut Sees<'_, '_>) -> String {
    let lir = g.lir;
    let mut out = String::new();
    let driven: BTreeSet<RuleId> =
        lir.laws.iter().flat_map(|l| l.traced.iter().chain(&l.start_rules)).copied().collect();
    // What a trace causes and calls nowhere itself (a listener's rule, a timer's, a deadline, a crash).
    let looks = |l: &&Law| l.others().next().is_some();
    let caused: BTreeSet<RuleId> = lir.laws.iter().filter(looks).flat_map(|l| l.caused.iter().copied()).collect();
    for r in caused.difference(&driven) {
        let _ = writeln!(out, "suite.rules[{}] = {{.see = {}}};", g.rule_const(*r), sees.of_event(lir.rule(*r)));
    }
    for r in &driven {
        let d = lir.rule(*r);
        let id = g.rule_const(*r);
        // A braced list is evaluated in order: the arguments are drawn left to right.
        let owned = Owned::of(g, d);
        let draw = |(i, p): (usize, &Param)| match p.owned {
            Some(_) => format!("rt::Dyn{{own_{i}}}"),
            None => {
                let drawn = format!("rt::Dyn{{{}}}", gens.place(&p.labels, &p.check));
                match crate::things::kind(lir, *r, i) {
                    Some(kind) => format!("g.about({kind}, [&] {{ return {drawn}; }})"),
                    None => drawn,
                }
            }
        };
        let draws: Vec<String> = d.params.iter().enumerate().map(draw).collect();
        let looks = if lir.laws.iter().any(|l| !l.things.is_empty()) { "g.looks();\n" } else { "" };
        let mut parts = vec![format!(
            ".draw = []([[maybe_unused]] Gen g, [[maybe_unused]] const World& world) {{\n{}{looks}return rt::Event{{{id}, {{{}}}}};\n}}",
            owned.drawn(),
            draws.join(", ")
        )];
        // Where something waits the machine calls it by its number.
        if lir.kernel.is_none() {
            let args = (0..).zip(&d.params).map(|(i, p): (usize, _)| argument(g, i, p));
            let args: Vec<String> = std::iter::once("ctx".to_string()).chain(args).collect();
            let give = if d.result == LTy::Unit { "" } else { "return " };
            parts.push(format!(
                ".call = [](Machine& ctx, [[maybe_unused]] const rt::Event& e) {{ return rt::reply_of([&] {{ {give}{}({}); }}); }}",
                g.rule_name(*r),
                args.join(", ")
            ));
        }
        parts.push(format!(".see = {}", sees.of_event(d)));
        parts.extend(owned.asked());
        let _ = writeln!(out, "suite.rules[{id}] = {{{}}};", parts.join(",\n"));
    }
    out
}

/// What the traces of each law have beside calls, and the lengths of time they draw.
pub fn passing(g: &Gen<'_>, k: &Kernel) -> String {
    let lir = g.lir;
    let law = |l: &Law| {
        let elsewhere = |r: &RuleId| lir.rule(*r).kind == RuleKind::Task && !l.caused.contains(r);
        // Only the world of a `@given` can have something under way that the trace does not.
        let runs = k.runs.iter().map(|t| t.task).filter(|_| !l.given.is_empty());
        let elsewhere: Vec<RuleId> = runs.filter(elsewhere).collect();
        let elsewhere = if elsewhere.is_empty() { String::new() } else { format!(", {{{}}}", numbers(g, &elsewhere)) };
        format!("{{{}, {}, {}, {{{}}}{elsewhere}}}", l.timed, l.prompt, l.crash, numbers(g, &l.fires))
    };
    let laws: Vec<String> = lir.laws.iter().map(law).collect();
    let lengths: Vec<String> = lir.durations.iter().map(|n| value::number(*n, &LTy::Time).at(2)).collect();
    let crash = k.crash.map_or(String::new(), |r| format!("suite.crash = {};\n", g.rule_const(r)));
    let timeless: Vec<RuleId> = k.timers.iter().filter(|t| t.timeless).map(|t| t.rule).collect();
    let timeless = match watches(g) && !timeless.is_empty() {
        true => format!("suite.timeless = {{{}}};\n", numbers(g, &timeless)),
        false => String::new(),
    };
    let planned = (0..).zip(&lir.laws).filter(|(_, l)| is_planned(l)).map(|(i, l): (usize, _)| {
        let called: Vec<RuleId> = l.traced.iter().copied().filter(|r| l.calls_out.contains(r)).collect();
        format!("suite.calls_out[{i}] = {{{}}};\n", numbers(g, &called))
    });
    let planned: String = planned.collect();
    let laws = laws.join(", ");
    format!("suite.passing = {{{laws}}};\nsuite.lengths = {{{}}};\n{crash}{timeless}{planned}", lengths.join(", "))
}
