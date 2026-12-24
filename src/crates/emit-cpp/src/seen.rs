//! What a draw may take again, in `tests/checks.cpp`: every value a world, a call or a constant holds, by the type it
//! stands at (`rt/draw.hpp`).

use crate::decls::of_pointer;
use crate::drawn::Pool;
use crate::emit::value::float;
use crate::emit::{Gen, int_literal};
use crate::names::string_literal;
use spec_lang_ir::num::{F64, Ratio};
use spec_lang_ir::{LabelSet, Mentions};
use spec_lang_lir::pending::UNPRINTED;
use spec_lang_lir::program::StateRole;
use spec_lang_lir::{DTy, LabelKind, Rule, TypeDef, set_of};
use std::collections::BTreeSet;
use std::fmt::Write;

/// Whether a value of `d` may be drawn again: a number, a text, an id, a record, a sum with data, under any name and
/// claim. Of the others every value comes soon, or what they hold is drawn again.
pub fn repeats(g: &Gen<'_>, d: &DTy) -> bool {
    match d {
        DTy::Text | DTy::Bytes | DTy::Token | DTy::Url | DTy::Id(_) | DTy::Where(..) | DTy::Len { .. } => true,
        DTy::Int | DTy::Range { .. } | DTy::Word(_) | DTy::Qty(..) => true,
        DTy::Time | DTy::Date | DTy::Decimal { .. } | DTy::Exact | DTy::Float => true,
        DTy::Between { .. } | DTy::FloatRange { .. } => true,
        DTy::Named(t) => match &g.lir.ty(*t).def {
            TypeDef::Alias { of } => repeats(g, of),
            TypeDef::Record { .. } => true,
            TypeDef::Sum { variants } => variants.iter().any(|v| !v.fields.is_empty()),
            TypeDef::RuleSet { .. } | TypeDef::Template => false,
        },
        _ => false,
    }
}

/// The statement that keeps the number or the text `v` of type `d` among those `to` has of its kind; empty where nothing
/// that is drawn leans on it.
pub fn noted(pools: &BTreeSet<Pool>, d: &DTy, v: &str, to: &str) -> String {
    let pool = Pool::of(d);
    if pool.is_some_and(|p| !pools.contains(&p)) {
        return String::new();
    }
    let kept = |list: &str, what: String| format!("{to}.{list}.push_back({what});\n");
    match d {
        DTy::Int | DTy::Range { .. } => kept("ints", v.into()),
        DTy::Text => kept("texts", v.into()),
        DTy::Word(_) => kept("ints", format!("rt::Int{{{v}}}")),
        DTy::Time => kept("of.lengths", format!("{v}.n")),
        DTy::Date => kept("of.days", format!("{v}.n")),
        DTy::Decimal { scale } => kept("of.amounts", format!("rt::Exact::of({v}.n, {scale})")),
        DTy::Exact => kept("of.amounts", v.into()),
        DTy::Float => format!("rt::test::see({to}.of.floats, {v});\n"),
        DTy::Qty(of, _) if pool.is_some() => noted(pools, of, &format!("{v}.number"), to),
        DTy::Between { of, .. } | DTy::FloatRange { of, .. } => noted(pools, of, v, to),
        _ => String::new(),
    }
}

/// Whether there is anything to see in a value of `d`: one that repeats, there or inside.
fn shows(g: &Gen<'_>, d: &DTy) -> bool {
    let named = match d {
        DTy::Named(t) => match &g.lir.ty(*t).def {
            TypeDef::Alias { of } => Some(of),
            _ => None,
        },
        _ => None,
    };
    repeats(g, d) || named.into_iter().chain(d.inside()).any(|x| shows(g, x))
}

/// The functions that see the values of a type, numbered as they are first asked for.
pub struct Sees<'g, 'a> {
    g: &'g Gen<'a>,
    pools: BTreeSet<Pool>,
    types: Vec<DTy>,
}

impl<'g, 'a> Sees<'g, 'a> {
    pub fn new(g: &'g Gen<'a>, pools: BTreeSet<Pool>) -> Self {
        Sees { g, pools, types: Vec::new() }
    }

    /// The statement that sees the value `v` of type `d`; empty where there is nothing to see.
    fn call(&mut self, d: &DTy, v: &str) -> String {
        if !shows(self.g, d) {
            return String::new();
        }
        let i = match self.types.iter().position(|t| t == d) {
            Some(i) => i,
            None => {
                self.types.push(d.clone());
                self.types.len() - 1
            }
        };
        format!("see_{i}({v}, seen);\n")
    }

    /// The same of a value in a place with these labels: only where they are known.
    fn place(&mut self, labels: &[LabelKind], d: &DTy, v: &str) -> String {
        let call = self.call(d, v);
        match set_of(labels).bits() {
            labels if labels != 0 && !call.is_empty() => format!("if (seen.knows({labels})) {call}"),
            _ => call,
        }
    }

    /// Every value of a world, a state after the other.
    pub fn world(&mut self) -> String {
        let g = self.g;
        let states = g.states(StateRole::Program);
        states.map(|(id, s)| self.place(&s.info.labels, &s.check, &format!("world.{}", g.state_field(id)))).collect()
    }

    /// A function that shows every value the arguments of a call of `rule` hold.
    pub fn of_event(&mut self, rule: &Rule) -> String {
        let g = self.g;
        let params = rule.params.iter().enumerate();
        let shown =
            params.map(|(i, p)| self.place(&p.labels, &p.check, &format!("e.args.at({i}).as<{}>()", g.ty(&p.ty))));
        let shown: String = shown.collect();
        format!("[]([[maybe_unused]] const rt::Event& e, [[maybe_unused]] Seen& seen) {{\n{shown}}}")
    }

    /// The `Mentions` of a check.
    pub fn mentions(&mut self, m: &Mentions) -> String {
        let g = self.g;
        let ints: Vec<String> = m.ints.iter().map(|n| int_literal(*n).s).collect();
        let texts: Vec<String> = m.texts.iter().map(|t| format!("{}s", string_literal(t))).collect();
        let consts = m.consts.iter().filter_map(|c| {
            let of = g.lir.constant(*c);
            Some((*c, &of.info.labels, of.declared.as_ref()?))
        });
        let seen: String = consts.map(|(c, labels, declared)| self.place(labels, declared, &g.const_ref(c))).collect();
        let consts = if seen.is_empty() { "{}".into() } else { format!("[](Seen& seen) {{\n{seen}}}") };
        let numbers: Vec<String> = self.pools.iter().filter_map(|p| mentioned(*p, m)).collect();
        let more = match (numbers.as_slice(), consts.as_str()) {
            ([], "{}") => String::new(),
            ([], _) => format!(", {consts}"),
            _ => format!(", {consts}, {{{}}}", numbers.join(", ")),
        };
        format!("Mentions{{{{{{{}}}, {{{}}}}}{more}}}", ints.join(", "), texts.join(", "))
    }

    fn note(&self, d: &DTy) -> String {
        noted(&self.pools, d, "value", "seen")
    }

    fn body(&mut self, d: &DTy) -> String {
        let g = self.g;
        let each = |x: String, item: &str| {
            if x.is_empty() { x } else { format!("for (const auto& {item} : value) {{\n{x}}}\n") }
        };
        match d {
            DTy::Int | DTy::Text | DTy::Range { .. } | DTy::Word(_) | DTy::Qty(..) => self.note(d),
            DTy::Time | DTy::Date | DTy::Decimal { .. } | DTy::Exact | DTy::Float => self.note(d),
            DTy::Between { .. } | DTy::FloatRange { .. } => self.note(d),
            // What the kernel holds is in nobody's reach.
            DTy::Unit | DTy::Bool | DTy::Trace(_) | DTy::Unchecked(_) => String::new(),
            DTy::Id(_) | DTy::Bytes | DTy::Token | DTy::Url | DTy::Regex => String::new(),
            DTy::Where(x, _) | DTy::Len { of: x, .. } => self.call(x, "value"),
            DTy::Option(x) => match self.call(x, "*value") {
                none if none.is_empty() => none,
                sees => format!("if (value.has_value()) {sees}"),
            },
            DTy::Atomic(x) => self.call(x, "value.get()"),
            DTy::List(x) | DTy::Array(x, _) | DTy::Set(x) => each(self.call(x, "item"), "item"),
            DTy::Map(k, x) => each(self.call(k, "entry.first") + &self.call(x, "entry.second"), "entry"),
            DTy::Tuple(xs) => {
                xs.iter().enumerate().map(|(i, x)| self.call(x, &format!("std::get<{i}>(value)"))).collect()
            }
            DTy::Named(t) => match &g.lir.ty(*t).def {
                TypeDef::Alias { of } => self.call(of, "value"),
                TypeDef::Record { fields } => (0..)
                    .zip(fields)
                    .map(|(i, f)| self.place(&f.labels, &f.check, &g.field("value", *t, None, i)))
                    .collect(),
                TypeDef::Sum { variants } => {
                    let mut out = String::new();
                    for (tag, v) in (0..).zip(variants) {
                        let fields = (0..).zip(&v.fields);
                        let sees: String =
                            fields.map(|(i, f)| self.place(&f.labels, &f.check, &of_pointer(g, *t, tag, i))).collect();
                        if !sees.is_empty() {
                            let variant = g.variant_name(*t, tag);
                            let _ =
                                writeln!(out, "if (const auto* v = std::get_if<{variant}>(&value.alt)) {{\n{sees}}}");
                        }
                    }
                    out
                }
                TypeDef::RuleSet { .. } | TypeDef::Template => String::new(),
            },
            DTy::Data | DTy::Func(..) => UNPRINTED.into(),
        }
    }

    /// Every function asked for so far, and those they ask for in turn. `drawn`: the types that have a generator, by
    /// number; the values of the others are only looked into.
    pub fn print(&mut self, drawn: &[DTy]) -> String {
        let g = self.g;
        let mut bodies = Vec::new();
        let mut i = 0;
        while i < self.types.len() {
            let d = self.types[i].clone();
            let kept = drawn.iter().position(|t| *t == d).filter(|_| repeats(g, &d));
            let kept = kept.map_or(String::new(), |k| format!("seen.of.of_{k}.push_back(value);\n"));
            let body = kept + &self.body(&d);
            bodies.push(format!(
                "void see_{i}([[maybe_unused]] const {}& value, [[maybe_unused]] Seen& seen) {{\n{body}}}\n",
                g.dty(&d)
            ));
            i += 1;
        }
        let mut out = String::from("// Sees a value, then what it holds, in order.\n");
        for (i, d) in self.types.iter().enumerate() {
            let _ = writeln!(out, "void see_{i}(const {}& value, Seen& seen);", g.dty(d));
        }
        out.push('\n');
        out + &bodies.join("\n")
    }
}

/// What a check mentions of a pool, as the member that keeps it; of the numbers the fractions, then the whole ones.
fn mentioned(pool: Pool, m: &Mentions) -> Option<String> {
    let whole = |n: i128| int_literal(n).s;
    let exact = |x: &Ratio| match x.den() {
        1 => format!("rt::Exact::of({})", whole(x.num())),
        den => format!("rt::Exact::of({}) / rt::Exact::of({})", whole(x.num()), whole(den)),
    };
    let fractions = m.decimals.iter().copied().chain(m.ints.iter().copied().map(Ratio::from));
    let all: Vec<String> = match pool {
        Pool::Lengths => m.times.iter().map(|n| whole(*n)).collect(),
        Pool::Days => m.dates.iter().map(|d| whole(d.days())).collect(),
        Pool::Amounts => fractions.map(|x| exact(&x)).collect(),
        Pool::Floats => fractions.map(|x| float(F64::ratio(x.num(), x.den())).s).collect(),
        Pool::Addresses => m.urls.iter().map(|t| format!("rt::Url{{{}}}", string_literal(t))).collect(),
    };
    (!all.is_empty()).then(|| format!(".{} = {{{}}}", pool.member(), all.join(", ")))
}

/// The struct of the values kept: those of each type that is drawn, and of which one may be drawn again; and what each of
/// the pools has.
pub fn typed(g: &Gen<'_>, drawn: &[DTy], pools: &BTreeSet<Pool>) -> String {
    let mut out = String::from("// The values of each type of which one may be drawn again.\nstruct Typed {\n");
    let sets = if g.lir.has_labels() { LabelSet::ALL.len() } else { 1 };
    let _ = writeln!(out, "static constexpr std::size_t kSets = {sets};");
    for (i, d) in drawn.iter().enumerate().filter(|(_, d)| repeats(g, d)) {
        let _ = writeln!(out, "std::vector<{}> of_{i} = {{}};", g.dty(d));
    }
    for pool in pools {
        let _ = writeln!(out, "std::vector<{}> {} = {{}};", pool.item(), pool.member());
    }
    out + "};\n"
}
