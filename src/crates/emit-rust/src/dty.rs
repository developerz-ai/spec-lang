//! Declared types as code: one `conform` function per checked type (`conform.rs`), and one generator per type a
//! property, a law or a trace draws from (`draw.rs`), the engine's algorithm draw for draw.

use crate::cx::Cx;
use crate::expr::int_lit;
use crate::names::ident;
use spec_lang_emit::model::shown;
use spec_lang_lir::pending::UNPRINTED;
use spec_lang_lir::{DTy, LTy, TypeDef};

/// The name of the function in `conform.rs` checking a value against `d` (never asked for a trivial `d`).
pub fn conform_fn(cx: &mut Cx<'_>, d: &DTy) -> String {
    cx.conforms.name(cx.lir, d)
}

/// The name of the generator in `draw.rs` for `d`.
pub fn gen_fn(cx: &mut Cx<'_>, d: &DTy) -> String {
    cx.gens.name(cx.lir, d)
}

fn m_arg(cx: &Cx<'_>, d: &DTy) -> &'static str {
    if cx.dty_m(d) { "m, " } else { "" }
}

/// A check of the value at `v` (an expression of type `&T`) against `d`: `if !c(&v)? { return Ok(false); }`.
fn sub_check(cx: &mut Cx<'_>, d: &DTy, v: &str) -> Option<String> {
    if cx.trivial(d) {
        return None;
    }
    let f = conform_fn(cx, d);
    Some(format!("if !{f}({}{v})? {{ return Ok(false); }}", m_arg(cx, d)))
}

fn conform_body(cx: &mut Cx<'_>, d: &DTy) -> Vec<String> {
    let lir = cx.lir;
    let mut out = Vec::new();
    match d {
        DTy::Range { lo, hi, inclusive } => {
            let op = if *inclusive { "..=" } else { ".." };
            out.push(format!("Ok(({}{op}{}).contains(v))", int_lit(*lo).text, int_lit(*hi).text));
            return out;
        }
        DTy::Option(x) => {
            if let Some(c) = sub_check(cx, x, "x") {
                let c = c.trim_start_matches("if ");
                out.push(format!("if let Opt::Some(x) = v && {c}"));
            }
        }
        DTy::List(x) | DTy::Set(x) => {
            if let Some(c) = sub_check(cx, x, "x") {
                out.push(format!("for x in v {{ {c} }}"));
            }
        }
        DTy::Map(k, x) => {
            if let Some(c) = sub_check(cx, k, "x") {
                out.push(format!("for x in v.keys() {{ {c} }}"));
            }
            if let Some(c) = sub_check(cx, x, "x") {
                out.push(format!("for x in v.values() {{ {c} }}"));
            }
        }
        DTy::Tuple(xs) => {
            for (i, x) in xs.iter().enumerate() {
                if let Some(c) = sub_check(cx, x, &format!("&v.{i}")) {
                    out.push(c);
                }
            }
        }
        DTy::Where(b, c) => {
            if let Some(line) = sub_check(cx, b, "v") {
                out.push(line);
            }
            let m = if cx.claim_m(*c) { "m, " } else { "" };
            let path = cx.names.path(None, lir.claim(*c).module, cx.names.claim(*c));
            let owned = if cx.copy(&cx.lty(d)) { "*v" } else { "v.to_owned()" };
            out.push(format!("rt::holds({path}({m}{owned}))"));
            return out;
        }
        DTy::Named(t) => match &lir.ty(*t).def {
            TypeDef::Alias { of } => {
                let f = conform_fn(cx, of);
                out.push(format!("{f}({}v)", m_arg(cx, of)));
                return out;
            }
            TypeDef::Record { fields } => {
                for f in fields {
                    if let Some(c) = sub_check(cx, &f.check, &format!("&v.{}", ident(&f.name))) {
                        out.push(c);
                    }
                }
            }
            TypeDef::Sum { variants } => {
                let path = cx.type_path(*t, None);
                let mut arms = Vec::new();
                for (tag, var) in (0..).zip(variants) {
                    let mut checks = Vec::new();
                    let mut names = Vec::new();
                    for (fi, f) in var.fields.iter().enumerate() {
                        let x = format!("x{fi}");
                        if let Some(c) = sub_check(cx, &f.check, &x) {
                            checks.push(c);
                            names.push(format!("{}: {x}", ident(&f.name)));
                        }
                    }
                    if !checks.is_empty() {
                        arms.push(format!(
                            "{path}::{} {{ {}, .. }} => {{ {} }}",
                            cx.names.variant(*t, tag),
                            names.join(", "),
                            checks.join(" ")
                        ));
                    }
                }
                if arms.len() < variants.len() {
                    arms.push("_ => {}".into());
                }
                out.push(format!("match v {{ {} }}", arms.join(" ")));
            }
            // An event is made only by a call of one of the rules: `Cx::trivial`.
            TypeDef::RuleSet { .. } | TypeDef::Template => {}
        },
        _ => {}
    }
    // `if !c(..)? { return Ok(false); } Ok(true)` is `c(..)`.
    match out.last().and_then(|l| l.strip_prefix("if !")).and_then(|l| l.strip_suffix("? { return Ok(false); }")) {
        Some(call) => {
            let call = call.to_string();
            out.pop();
            out.push(call);
        }
        None => out.push("Ok(true)".into()),
    }
    out
}

/// `conform.rs`: every registered check, including the ones registering more as they are printed.
pub fn conform_file(cx: &mut Cx<'_>) -> String {
    let mut out = Vec::new();
    let mut i = 0;
    while i < cx.conforms.items.len() {
        let (d, name) = cx.conforms.items[i].clone();
        let lty = cx.lty(&d);
        // A slice where Rust would borrow one: `&str`, `&[T]`.
        let t = match &lty {
            LTy::Text => "str".to_string(),
            LTy::List(x) => format!("[{}]", cx.ty(x, None)),
            other => cx.ty(other, None),
        };
        let m = if cx.dty_m(&d) { "m: &mut Machine, " } else { "" };
        let body = conform_body(cx, &d);
        out.push(format!(
            "/// Whether a value is of `{}`.\npub fn {name}({m}v: &{t}) -> R<bool> {{ {} }}",
            shown(cx.lir, &d),
            body.join(" ")
        ));
        i += 1;
    }
    out.join("\n\n")
}

/// The draw of one parameter or one state, for the body of a function that has `m` and `rng`.
pub fn draw(cx: &mut Cx<'_>, d: &DTy, pools: &str) -> String {
    let left = if cx.lir.holds_recursive(d) { ", rt::rng::LEVELS" } else { "" };
    format!("crate::draw::{}(m, rng, {pools}{left})?", gen_fn(cx, d))
}

/// Whether the type itself can hold a value of its own type: what is inside one is a level further in.
fn is_recursive(cx: &Cx<'_>, d: &DTy) -> bool {
    matches!(d, DTy::Named(t) if cx.lir.ty(*t).recursive)
}

/// A value of `d` before its checks. A type that can hold a recursive one is given `left`, the levels left to draw:
/// at none, a sum takes a variant of least height and what may be empty is.
fn base(cx: &mut Cx<'_>, d: &DTy) -> String {
    let lir = cx.lir;
    let inner = if is_recursive(cx, d) { ", left.saturating_sub(1)" } else { ", left" };
    let call = |cx: &mut Cx<'_>, x: &DTy| {
        let left = if lir.holds_recursive(x) { inner } else { "" };
        format!("{}(m, rng, pools{left})?", gen_fn(cx, x))
    };
    let or_empty = |cx: &Cx<'_>, empty: &str, drawn: String| {
        if cx.lir.holds_recursive(d) { format!("if left == 0 {{ {empty} }} else {{ {drawn} }}") } else { drawn }
    };
    match d {
        DTy::Unit => "()".into(),
        DTy::Bool => "rng.chance(1, 2)".into(),
        DTy::Int => "rt::rng::int(rng)".into(),
        DTy::Text => "rt::rng::text(rng)".into(),
        DTy::Range { lo, hi, inclusive } => {
            let hi = if *inclusive { *hi } else { hi - 1 };
            format!("rt::rng::in_range(rng, {}, {})", int_lit(*lo).text, int_lit(hi).text)
        }
        DTy::Option(x) => {
            let some = call(cx, x);
            if lir.holds_recursive(d) {
                format!("if left == 0 || rng.chance(1, 3) {{ Opt::None }} else {{ Opt::Some({some}) }}")
            } else {
                format!("if rng.chance(1, 3) {{ Opt::None }} else {{ Opt::Some({some}) }}")
            }
        }
        DTy::List(x) => {
            let item = call(cx, x);
            let drawn =
                format!("let n = rng.below(4); let mut xs = Vec::new(); for _ in 0..n {{ xs.push({item}); }} xs");
            or_empty(cx, "Vec::new()", drawn)
        }
        DTy::Set(x) => {
            let item = call(cx, x);
            let drawn = format!(
                "let n = rng.below(4); let mut xs = BTreeSet::new(); for _ in 0..n {{ xs.insert({item}); }} xs"
            );
            or_empty(cx, "BTreeSet::new()", drawn)
        }
        DTy::Map(k, v) => {
            let (k, v) = (call(cx, k), call(cx, v));
            let drawn = format!(
                "let n = rng.below(4); let mut map = BTreeMap::new(); for _ in 0..n {{ let k = {k}; let v = {v}; map.insert(k, v); }} map"
            );
            or_empty(cx, "BTreeMap::new()", drawn)
        }
        DTy::Tuple(xs) => {
            let items: Vec<String> = xs.iter().map(|x| call(cx, x)).collect();
            crate::expr::tuple_text(items)
        }
        DTy::Where(b, _) => call(cx, b),
        DTy::Named(t) => {
            let decl = lir.ty(*t);
            match &decl.def {
                TypeDef::Alias { of } => call(cx, of),
                TypeDef::Record { fields } => {
                    let path = cx.type_path(*t, None);
                    let inits: Vec<String> = fields
                        .iter()
                        .enumerate()
                        .map(|(i, f)| {
                            let v = call(cx, &f.check);
                            let v = if cx.is_boxed(*t, None, i as u32) { format!("Box::new({v})") } else { v };
                            format!("{}: {v}", ident(&f.name))
                        })
                        .collect();
                    format!("{path} {{ {} }}", inits.join(", "))
                }
                TypeDef::Sum { variants } if !decl.builtin => {
                    let path = cx.type_path(*t, None);
                    let n = variants.len();
                    let mut arms = Vec::new();
                    for (vi, var) in variants.iter().enumerate() {
                        let head = format!("{path}::{}", cx.names.variant(*t, vi as u32));
                        let value = if var.fields.is_empty() {
                            head
                        } else {
                            let inits: Vec<String> = var
                                .fields
                                .iter()
                                .enumerate()
                                .map(|(i, f)| {
                                    let v = call(cx, &f.check);
                                    let v = if cx.is_boxed(*t, Some(vi as u32), i as u32) {
                                        format!("Box::new({v})")
                                    } else {
                                        v
                                    };
                                    format!("{}: {v}", ident(&f.name))
                                })
                                .collect();
                            format!("{head} {{ {} }}", inits.join(", "))
                        };
                        let pat = if vi + 1 == n { "_".to_string() } else { vi.to_string() };
                        arms.push(format!("{pat} => {value},"));
                    }
                    if !decl.recursive {
                        return format!("match rng.below({n}) {{ {} }}", arms.join(" "));
                    }
                    let least = variants.iter().map(|v| v.height).min().unwrap_or(0);
                    let small: Vec<String> = variants
                        .iter()
                        .enumerate()
                        .filter(|(_, v)| v.height == least)
                        .map(|(i, _)| i.to_string())
                        .collect();
                    // Among several, one draw picks; the only one is still drawn, for the draws after it.
                    let smallest = format!("[{}][rng.below({}) as usize]", small.join(", "), small.len());
                    format!("match if left == 0 {{ {smallest} }} else {{ rng.below({n}) }} {{ {} }}", arms.join(" "))
                }
                _ => format!("return Err(rt::stop(\"E-GEN\", \"no value of `{}` is generated\"))", decl.info.qualified),
            }
        }
        DTy::Time
        | DTy::Decimal { .. }
        | DTy::Word(_)
        | DTy::Id(_)
        | DTy::Date
        | DTy::Url
        | DTy::Token
        | DTy::Regex
        | DTy::Float
        | DTy::Bytes
        | DTy::Data
        | DTy::Qty(..)
        | DTy::Between { .. }
        | DTy::FloatRange { .. }
        | DTy::Len { .. }
        | DTy::Func(..) => UNPRINTED.into(),
        DTy::Trace(_) => "return Err(rt::stop(\"E-GEN\", \"a Trace is not generated\"))".into(),
    }
}

/// What every generator takes.
pub fn draw_params() -> Vec<String> {
    ["m: &mut Machine", "rng: &mut Rng", "pools: &Pools"].map(str::to_string).to_vec()
}

/// `draw.rs`: every registered generator, and the pools of the world.
pub fn gen_file(cx: &mut Cx<'_>, pools: &[DTy]) -> String {
    let mut out = Vec::new();
    let mut i = 0;
    while i < cx.gens.items.len() {
        let (d, name) = cx.gens.items[i].clone();
        let t = cx.ty(&cx.lty(&d), None);
        let mut list = draw_params();
        if cx.lir.holds_recursive(&d) {
            list.push("left: u32".into());
        }
        let mut b = base(cx, &d);
        if b.starts_with("let ") {
            b = format!("{{ {b} }}");
        }
        if let Some(p) = pools.iter().position(|x| *x == d) {
            b = format!("match rt::rng::from_pool(rng, &pools.p{p}) {{ Some(v) => v, None => {b} }}");
        }
        let body = if cx.trivial(&d) {
            format!("Ok({b})")
        } else {
            let f = conform_fn(cx, &d);
            let m = if cx.dty_m(&d) { "m, " } else { "" };
            format!(
                "for _ in 0..rt::rng::TRIES {{ let v = {b}; if crate::conform::{f}({m}&v)? {{ return Ok(v); }} }} Err(rt::stop(\"E-GEN\", {:?}))",
                format!("no value of `{}` found in 400 tries", shown(cx.lir, &d))
            )
        };
        out.push(format!(
            "/// A value of `{}`.\npub fn {name}({}) -> R<{t}> {{ {body} }}",
            shown(cx.lir, &d),
            crate::code::params(&list, &body)
        ));
        i += 1;
    }
    out.join("\n\n")
}

/// The DTys pools hold values of: the keys of each state declared `Map[K, V]`, the elements of each `Set[K]`.
pub fn pool_types(cx: &Cx<'_>) -> Vec<DTy> {
    let mut out: Vec<DTy> = Vec::new();
    for s in &cx.lir.states {
        if let DTy::Map(k, _) | DTy::Set(k) = &s.check
            && !out.contains(k)
        {
            out.push((**k).clone());
        }
    }
    out
}
