//! The call that a trace with planned faults begins with (`rt::faults`), and how a law is asked about it: what it was given
//! stands for what is drawn for the law's other parameters.

use crate::cx::Cx;
use crate::names::params;
use spec_lang_ir::RuleId;
use spec_lang_lir::{LTy, Law, Param};
use std::collections::BTreeSet;

/// The calls that such a trace of the law may begin with; none where only time starts a run.
pub fn first_calls(l: &Law) -> Vec<RuleId> {
    l.traced.iter().copied().filter(|r| l.calls_out.contains(r)).collect()
}

/// Whether a value of one type is one of another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shared {
    All,
    /// The one without items alone: `[]`, `none`.
    Empty,
    None,
    /// Some, and which only the value can tell: `Some(none)`.
    Some,
}

/// Of an argument of type `a` and a parameter of type `b`.
fn shared(cx: &Cx<'_>, a: &LTy, b: &LTy) -> Shared {
    if cx.ty(a, None) == cx.ty(b, None) {
        return Shared::All;
    }
    let (items, empty) = match (a, b) {
        (LTy::Option(x), LTy::Option(y)) | (LTy::List(x), LTy::List(y)) | (LTy::Set(x), LTy::Set(y)) => {
            (vec![shared(cx, x, y)], Shared::Empty)
        }
        (LTy::Map(k, x), LTy::Map(l, y)) => (vec![shared(cx, k, l), shared(cx, x, y)], Shared::Empty),
        (LTy::Tuple(xs), LTy::Tuple(ys)) if xs.len() == ys.len() => {
            (xs.iter().zip(ys).map(|(x, y)| shared(cx, x, y)).collect(), Shared::None)
        }
        (LTy::Array(x, n), LTy::Array(y, m)) if n == m && *n > 0 => (vec![shared(cx, x, y)], Shared::None),
        (LTy::Array(_, 0), LTy::Array(_, 0)) => return Shared::Some,
        _ => return Shared::None,
    };
    if items.contains(&Shared::None) { empty } else { Shared::Some }
}

/// An argument that may stand for a parameter: its number, when it does, and its value there.
struct Way {
    arg: usize,
    when: Option<String>,
    value: String,
}

fn ways(cx: &mut Cx<'_>, l: &Law, p: &Param, args: &[Param]) -> Vec<Way> {
    let mut out = Vec::new();
    for (arg, (a, name)) in args.iter().zip(params(args)).enumerate() {
        let (when, value) = match shared(cx, &a.ty, &p.ty) {
            Shared::None => continue,
            Shared::Some => {
                let what = format!("a law whose `{}` may be what a call of another type was given", p.name);
                cx.unsupported(l.info.span, what);
                continue;
            }
            Shared::Empty => {
                let empty = "Default::default()";
                (Some(format!("*{name} == {empty}")), empty.to_string())
            }
            Shared::All => {
                let when = (!cx.trivial(&p.check)).then(|| {
                    let m = if cx.dty_m(&p.check) { "m, " } else { "" };
                    format!("matches!(crate::conform::{}({m}{name}), Ok(true))", crate::dty::conform_fn(cx, &p.check))
                });
                (when, if cx.copy(&a.ty) { format!("*{name}") } else { format!("{name}.clone()") })
            }
        };
        out.push(Way { arg, when, value });
    }
    out
}

/// What puts the arguments of `draw.call`, when there is one, in the place of what was drawn: each parameter, in order,
/// takes the first argument that is left and that is a value of it. Parameter 0 is the local `a0`; and which are written.
pub fn taken(cx: &mut Cx<'_>, l: &Law) -> (Option<String>, BTreeSet<usize>) {
    let (mut arms, mut written) = (Vec::new(), BTreeSet::new());
    for rule in first_calls(l) {
        let args = &cx.lir.rule(rule).params;
        // Whether one of these could take the argument: only then has anybody to know that it is gone.
        let takes = |by: &[(usize, Vec<Way>)], arg: usize| by.iter().flat_map(|(_, ways)| ways).any(|w| w.arg == arg);
        let mut all: Vec<(usize, Vec<Way>)> = Vec::new();
        for (i, p) in l.params.iter().enumerate().filter(|(_, p)| !matches!(p.ty, LTy::Trace(_))) {
            let mut ways = ways(cx, l, p, args);
            // Behind one that always fits no other is asked.
            let fits = ways.iter().position(|w| w.when.is_none() && !takes(&all, w.arg));
            ways.truncate(fits.map_or(ways.len(), |at| at + 1));
            all.push((i, ways));
        }
        let (mut lines, mut read, mut is_told) = (Vec::new(), BTreeSet::new(), false);
        for (n, (i, ways)) in all.iter().enumerate().filter(|(_, (_, ways))| !ways.is_empty()) {
            written.insert(*i);
            let mut asked = Vec::new();
            for Way { arg, when, value } in ways {
                read.insert(*arg);
                let left = takes(&all[..n], *arg).then(|| format!("left[{arg}]"));
                let gone = if takes(&all[n + 1..], *arg) { format!("left[{arg}] = false;") } else { String::new() };
                is_told |= !gone.is_empty();
                let when: Vec<String> = left.into_iter().chain(when.clone()).collect();
                asked.push((when.join(" && "), format!("a{i} = {value}; {gone}")));
            }
            let one = |(when, does): &(String, String)| match when.as_str() {
                "" if ways.len() == 1 => does.clone(),
                "" => format!("{{ {does} }}"),
                when => format!("if {when} {{ {does} }}"),
            };
            lines.push(asked.iter().map(one).collect::<Vec<_>>().join(" else "));
        }
        if lines.is_empty() {
            continue;
        }
        if is_told {
            lines.insert(0, format!("let mut left = [true; {}];", args.len()));
        }
        let mut names: Vec<String> =
            params(args).into_iter().enumerate().filter(|(arg, _)| read.contains(arg)).map(|(_, name)| name).collect();
        if names.len() < args.len() {
            names.push("..".into());
        }
        let pat = format!("Some(crate::machine::Event::{} {{ {} }})", cx.names.event(rule), names.join(", "));
        arms.push((pat, lines.join(" ")));
    }
    let takes = (!arms.is_empty()).then(|| crate::code::match_stmt("draw.call", &arms, true));
    (takes, written)
}
