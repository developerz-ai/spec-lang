//! Patterns: the LIR's steps become an `if let` chain over references into the scrutinee, then bindings.

use crate::code::{Code, Fx, uses};
use crate::names::ident;
use spec_lang_lir::node::{Arm, Block, Expr, ExprKind, Pat, PatStep, PathStep};
use spec_lang_lir::pending::UNPRINTED;
use spec_lang_lir::{LTy, TypeDef, walk};
use std::collections::{BTreeMap, BTreeSet};

/// A value inside the scrutinee: an expression of type `&T`, and one on which `.field` works.
#[derive(Clone, Debug)]
struct Node {
    refx: String,
    base: String,
    /// `None`: a reply's payload, still the `Out` enum.
    ty: Option<LTy>,
}

impl Node {
    /// The value itself, as a place.
    fn deref(&self) -> String {
        match self.refx.strip_prefix('&') {
            Some(p) => p.to_string(),
            None => format!("*{}", self.refx),
        }
    }
}

/// A variant pattern's head and what it binds: `Shape::Rect { w: tmp1, .. }` is `Shape::Rect`, `["w: tmp1"]`.
fn split(pat: &str) -> Option<(&str, Vec<&str>)> {
    if let Some((head, fields)) = pat.split_once(" { ") {
        let fields = fields.strip_suffix(" }")?;
        return Some((head, fields.split(", ").filter(|f| *f != "..").collect()));
    }
    Some((pat, Vec::new()))
}

/// Tests of one value as one variant become one pattern: `Opt::Some(_)` then `Opt::Some(x)` is `Opt::Some(x)`, and two
/// fields of one variant are bound together.
fn fold(links: Vec<Link>) -> Vec<Link> {
    let mut out: Vec<Link> = Vec::new();
    for link in links {
        let Link::Let { pat, of } = &link else {
            out.push(link);
            continue;
        };
        let same = out.iter_mut().find_map(|l| match l {
            Link::Let { pat: p, of: o } if o == of => Some(p),
            _ => None,
        });
        let Some(seen) = same else {
            out.push(link);
            continue;
        };
        if let Some(head) = seen.strip_suffix("(_)")
            && pat.strip_prefix(head).is_some_and(|rest| rest.starts_with('('))
        {
            *seen = pat.clone();
            continue;
        }
        match (split(seen), split(pat)) {
            (Some((a, x)), Some((b, y))) if a == b && seen.contains('{') && pat.contains('{') => {
                let mut fields: Vec<&str> = x;
                fields.extend(y);
                fields.push("..");
                *seen = format!("{a} {{ {} }}", fields.join(", "));
            }
            _ => out.push(link),
        }
    }
    out
}

/// One element of an `if let` chain.
#[derive(Clone)]
enum Link {
    Let { pat: String, of: String },
    Cond(String),
}

struct Chain {
    links: Vec<Link>,
    /// A bound local and its value.
    binds: Vec<(String, String)>,
    nodes: BTreeMap<String, Node>,
    m: bool,
    fail: bool,
}

/// A question of a `Result` alone, `Ok(_)`, as Rust asks it.
fn asked(link: &Link) -> Link {
    let method = match link {
        Link::Let { pat, .. } if pat == "Ok(_)" => "is_ok",
        Link::Let { pat, .. } if pat == "Err(_)" => "is_err",
        _ => return link.clone(),
    };
    let Link::Let { of, .. } = link else { return link.clone() };
    Link::Cond(format!("{}.{method}()", of.trim_start_matches('&')))
}

fn chain_text(links: &[Link]) -> String {
    let parts: Vec<String> = links
        .iter()
        .map(|l| match asked(l) {
            Link::Let { pat, of } => format!("let {pat} = {of}"),
            Link::Cond(c) => c,
        })
        .collect();
    if parts.is_empty() { "true".into() } else { parts.join(" && ") }
}

impl Fx<'_, '_> {
    fn node(&mut self, ch: &mut Chain, root: &Node, path: &[PathStep], want: Option<&LTy>) -> Node {
        // A part is bound once, whatever each step wants of it; only a reply's payload depends on that.
        let key = format!("{path:?}");
        if let Some(n) = ch.nodes.get(&key).cloned() {
            return self.payload(ch, n, &key, want);
        }
        let lir = self.cx.lir;
        let n = match path.split_last() {
            None => root.clone(),
            Some((step, prefix)) => {
                let wanted = want_for_parent(lir, step);
                let parent = self.node(ch, root, prefix, wanted.as_ref());
                let p = self.tmp();
                match step {
                    PathStep::ErrorData(_) => Node { refx: UNPRINTED.into(), base: UNPRINTED.into(), ty: None },
                    PathStep::Field { ty, index } => {
                        let field = match &lir.ty(*ty).def {
                            TypeDef::Record { fields } => fields.get(*index as usize),
                            _ => None,
                        };
                        let (name, ty_of) = field.map_or(("x".into(), None), |f| (ident(&f.name), Some(f.ty.clone())));
                        let base = format!("{}.{name}", parent.base);
                        let held = if self.cx.is_boxed(*ty, None, *index) { "*" } else { "" };
                        Node { refx: format!("&{held}{base}"), base, ty: ty_of }
                    }
                    PathStep::TupleItem(i) => {
                        let ty = match &parent.ty {
                            Some(LTy::Tuple(xs)) => xs.get(*i as usize).cloned(),
                            _ => None,
                        };
                        Node { refx: format!("&{}.{i}", parent.base), base: format!("{}.{i}", parent.base), ty }
                    }
                    PathStep::EventArg { rule, index } => {
                        let r = lir.rule(*rule);
                        let pname = r.params.get(*index as usize).map_or("x".to_string(), |p| ident(&p.name));
                        ch.links.push(Link::Let {
                            pat: format!(
                                "crate::machine::Event::{} {{ {pname}: {p}, .. }}",
                                self.cx.names.event(*rule)
                            ),
                            of: parent.refx.clone(),
                        });
                        let ty = r.params.get(*index as usize).map(|x| x.ty.clone());
                        Node { refx: p.clone(), base: p, ty }
                    }
                    PathStep::VariantField { ty, tag, index } => {
                        if *ty == lir.option_type {
                            ch.links.push(Link::Let { pat: format!("Opt::Some({p})"), of: parent.refx.clone() });
                            let inner = match &parent.ty {
                                Some(LTy::Option(x)) => Some((**x).clone()),
                                _ => None,
                            };
                            Node { refx: p.clone(), base: p, ty: inner }
                        } else if *ty == lir.result_type {
                            // A reply of a trace is any rule's; what `try_call` gives is of one type.
                            let value = if let Some(LTy::Outcome(x)) = &parent.ty { Some((**x).clone()) } else { None };
                            let (v, ty) = if *tag == 0 { ("Ok", value) } else { ("Err", Some(LTy::Failure)) };
                            ch.links.push(Link::Let { pat: format!("{v}({p})"), of: parent.refx.clone() });
                            Node { refx: p.clone(), base: p, ty }
                        } else {
                            let (fname, fty) = match &lir.ty(*ty).def {
                                TypeDef::Sum { variants } => variants
                                    .get(*tag as usize)
                                    .and_then(|v| v.fields.get(*index as usize))
                                    .map_or(("x".to_string(), None), |f| (ident(&f.name), Some(f.ty.clone()))),
                                _ => ("x".to_string(), None),
                            };
                            let path = self.cx.type_path(*ty, self.module);
                            ch.links.push(Link::Let {
                                pat: format!("{path}::{} {{ {fname}: {p}, .. }}", self.cx.names.variant(*ty, *tag)),
                                of: parent.refx.clone(),
                            });
                            if self.cx.is_boxed(*ty, Some(*tag), *index) {
                                Node { refx: format!("&**{p}"), base: p, ty: fty }
                            } else {
                                Node { refx: p.clone(), base: p, ty: fty }
                            }
                        }
                    }
                }
            }
        };
        ch.nodes.insert(key.clone(), n.clone());
        self.payload(ch, n, &key, want)
    }

    /// The node itself, or a reply's payload unwrapped once as the type the pattern wants.
    fn payload(&mut self, ch: &mut Chain, n: Node, key: &str, want: Option<&LTy>) -> Node {
        if n.ty.is_some() || want.is_none() {
            return n;
        }
        let key = format!("{key} {want:?}");
        if let Some(n) = ch.nodes.get(&key) {
            return n.clone();
        }
        let n = self.unwrap_out(ch, n, want);
        ch.nodes.insert(key, n.clone());
        n
    }

    /// A reply's payload as the type the pattern wants.
    fn unwrap_out(&mut self, ch: &mut Chain, n: Node, want: Option<&LTy>) -> Node {
        match (&n.ty, want) {
            (None, Some(t)) => match self.cx.names.out(t).map(str::to_string) {
                Some(variant) => {
                    let p = self.tmp();
                    ch.links
                        .push(Link::Let { pat: format!("crate::machine::Out::{variant}({p})"), of: n.refx.clone() });
                    Node { refx: p.clone(), base: p, ty: Some(t.clone()) }
                }
                None => n,
            },
            _ => n,
        }
    }

    /// `reads` are the names that what follows the pattern asks for: a part that nobody reads is not bound.
    fn chain(&mut self, root: &Node, pat: &Pat, reads: &BTreeSet<String>) -> Chain {
        let mut ch = Chain { links: Vec::new(), binds: Vec::new(), nodes: BTreeMap::new(), m: false, fail: false };
        let lir = self.cx.lir;
        // The parts whose names a later test of the pattern reads: `(n, n)`.
        let mut named: BTreeMap<&str, String> = BTreeMap::new();
        for (i, step) in pat.steps.iter().enumerate() {
            match step {
                PatStep::Tag { path, ty, tag } => {
                    let want =
                        if *ty == lir.option_type || *ty == lir.result_type { None } else { Some(LTy::Named(*ty)) };
                    let n = self.node(&mut ch, root, path, want.as_ref());
                    let pat = if *ty == lir.option_type {
                        if *tag == spec_lang_ir::SOME_TAG {
                            "Opt::Some(_)".to_string()
                        } else {
                            "Opt::None".to_string()
                        }
                    } else if *ty == lir.result_type {
                        format!("{}(_)", if *tag == spec_lang_ir::OK_TAG { "Ok" } else { "Err" })
                    } else {
                        let has_fields = match &lir.ty(*ty).def {
                            TypeDef::Sum { variants } => {
                                variants.get(*tag as usize).is_some_and(|v| !v.fields.is_empty())
                            }
                            _ => false,
                        };
                        let path = self.cx.type_path(*ty, self.module);
                        let v = self.cx.names.variant(*ty, *tag);
                        if has_fields { format!("{path}::{v} {{ .. }}") } else { format!("{path}::{v}") }
                    };
                    ch.links.push(Link::Let { pat, of: n.refx });
                }
                PatStep::Event { path, rule } => {
                    let n = self.node(&mut ch, root, path, None);
                    ch.links.push(Link::Let {
                        pat: format!("crate::machine::Event::{} {{ .. }}", self.cx.names.event(*rule)),
                        of: n.refx,
                    });
                }
                PatStep::Equals { path, value } => {
                    let n = self.node(&mut ch, root, path, Some(&value.ty));
                    if let ExprKind::Local(name) = &value.kind
                        && let Some(part) = named.get(name.as_str())
                    {
                        ch.links.push(Link::Cond(format!("{} == {part}", n.deref())));
                        continue;
                    }
                    let v = self.value(value);
                    ch.m |= v.m;
                    ch.fail |= v.fail;
                    ch.links.push(Link::Cond(match crate::prim::str_literal(&v.text) {
                        Some(text) => format!("{} == {text}", n.base),
                        None => format!("{} == {}", n.deref(), v.sealed().operand()),
                    }));
                }
                PatStep::Within { path, lo, hi, inclusive, .. } => {
                    let n = self.node(&mut ch, root, path, Some(&lo.ty));
                    let (lo, hi) = (self.value(lo).sealed(), self.value(hi).sealed());
                    ch.m |= lo.m || hi.m;
                    ch.fail |= lo.fail || hi.fail;
                    let dots = if *inclusive { "..=" } else { ".." };
                    let range = format!("({}{dots}{})", lo.operand(), hi.operand());
                    ch.links.push(Link::Cond(format!("{range}.contains({})", n.refx)));
                }
                PatStep::Error { .. } => ch.links.push(Link::Cond(UNPRINTED.into())),
                PatStep::Never => ch.links.push(Link::Cond("false".into())),
                PatStep::Bind { name, path, ty } => {
                    let tests_it = |s: &PatStep| matches!(s, PatStep::Equals { value: Expr { kind: ExprKind::Local(n), .. }, .. } if n == name);
                    let read_later = pat.steps[i + 1..].iter().any(tests_it);
                    if !reads.contains(name) && !read_later {
                        continue;
                    }
                    let n = self.node(&mut ch, root, path, Some(ty));
                    if read_later {
                        named.insert(name, n.deref());
                    }
                    let d = n.deref();
                    let owned = if self.cx.copy(ty) {
                        d
                    } else if d.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.') {
                        format!("{d}.clone()")
                    } else {
                        format!("({d}).clone()")
                    };
                    ch.binds.push((ident(name), owned));
                }
            }
        }
        ch.links = fold(std::mem::take(&mut ch.links));
        ch
    }

    /// The scrutinee as a root node: a local is read in place, anything else is evaluated once into a temporary.
    fn root(&mut self, value: &Expr, pre: &mut Vec<String>) -> (Node, bool, bool) {
        let c = self.expr(value);
        pre.extend(c.pre.iter().cloned());
        let ty = Some(value.ty.clone());
        if c.place && c.simple && !c.m {
            return (Node { refx: c.reference(), base: c.receiver(), ty }, false, c.fail);
        }
        let t = self.tmp();
        if c.place && !c.copy && !c.m {
            pre.push(format!("let {t} = {};", c.reference()));
            return (Node { refx: t.clone(), base: t, ty }, false, c.fail);
        }
        pre.push(format!("let {t} = {};", c.taken()));
        (Node { refx: format!("&{t}"), base: t, ty: Some(value.ty.clone()) }, c.m, c.fail)
    }

    pub fn is(&mut self, value: &Expr, pat: &Pat) -> Code {
        let mut pre = Vec::new();
        let (root, m, fail) = self.root(value, &mut pre);
        let mut ch = self.chain(&root, pat, &BTreeSet::new());
        ch.links = ch.links.iter().map(asked).collect();
        let text = match ch.links.as_slice() {
            [] => "true".to_string(),
            [Link::Let { pat, of }, rest @ ..] if rest.iter().all(|l| matches!(l, Link::Cond(_))) => {
                let conds: Vec<String> =
                    rest.iter().filter_map(|l| if let Link::Cond(c) = l { Some(c.clone()) } else { None }).collect();
                if conds.is_empty() {
                    format!("matches!({of}, {pat})")
                } else {
                    format!("matches!({of}, {pat} if {})", conds.join(" && "))
                }
            }
            links if links.iter().all(|l| matches!(l, Link::Cond(_))) => chain_text(&ch.links),
            _ => format!("if {} {{ true }} else {{ false }}", chain_text(&ch.links)),
        };
        Code { pre, text, atomic: false, m: m || ch.m, fail: fail || ch.fail, ..Code::default() }
    }

    pub fn match_(&mut self, scrutinee: &Expr, arms: &[Arm]) -> Code {
        let arms: Vec<(&Pat, Does<'_>)> = arms.iter().map(|a| (&a.pat, Does::Give(&a.value))).collect();
        self.arms(scrutinee, &arms)
    }

    /// The part of `value` at `path`, where a pattern has held.
    pub fn project(&mut self, value: &Expr, path: &[PathStep], ty: &LTy) -> Code {
        let part = Expr { kind: ExprKind::Local("part".into()), ty: ty.clone(), ..value.clone() };
        let bind = PatStep::Bind { name: "part".into(), path: path.to_vec(), ty: ty.clone() };
        self.arms(value, &[(&Pat { steps: vec![bind] }, Does::Give(&part))])
    }

    /// The first arm whose pattern holds.
    pub fn arms(&mut self, scrutinee: &Expr, arms: &[(&Pat, Does<'_>)]) -> Code {
        let runs = arms.iter().any(|(_, does)| matches!(does, Does::Run(_)));
        let mut pre = Vec::new();
        let (root, mut m, mut fail) = self.root(scrutinee, &mut pre);
        // Each arm: its chain, then its bindings and value.
        let mut printed = Vec::new();
        for (pat, does) in arms {
            let ch = self.chain(&root, pat, &does.reads());
            let v = match does {
                Does::Give(value) => self.value(value),
                Does::Run(block) => {
                    let text = self.nested(block);
                    Code { m: self.has_m && uses(&text, "m"), fail: true, ..Code::val(text) }
                }
            };
            m |= ch.m || v.m;
            fail |= ch.fail || v.fail;
            let read = format!("{} {}", v.pre.join(" "), v.text);
            let bound: Vec<&(String, String)> = ch.binds.iter().filter(|(n, _)| uses(&read, n)).collect();
            let body = match bound.as_slice() {
                // All it gives is what it bound.
                [(n, part)] if v.pre.is_empty() && (v.text == *n || v.text == format!("{n}.clone()")) => {
                    vec![part.clone()]
                }
                _ => {
                    let lets = bound.iter().map(|(n, part)| format!("let {n} = {part};"));
                    lets.chain(v.pre.iter().cloned()).chain([v.text.clone()]).collect()
                }
            };
            let last = ch.links.is_empty();
            printed.push((ch.links, body));
            if last {
                break;
            }
        }
        let variants = match &scrutinee.ty {
            LTy::Option(_) | LTy::Outcome(_) => Some(2),
            LTy::Named(t) => match &self.cx.lir.ty(*t).def {
                TypeDef::Sum { variants } => Some(variants.len()),
                _ => None,
            },
            _ => None,
        };
        let (text, total) = as_match(&root, &printed, variants, runs).unwrap_or_else(|| as_chain(&printed));
        Code { pre, text, atomic: true, m, fail: fail || !total, ..Code::default() }
    }
}

const NO_ARM: &str = "return Err(rt::stop(\"E-RUNTIME\", \"no arm matches\"))";

type Printed = (Vec<Link>, Vec<String>);

/// What an arm does: gives a value, or runs statements.
pub enum Does<'a> {
    Give(&'a Expr),
    Run(&'a Block),
}

impl Does<'_> {
    fn reads(&self) -> BTreeSet<String> {
        match self {
            Does::Give(value) => walk::locals(*value).read,
            Does::Run(block) => walk::locals(block.stmts.as_slice()).read,
        }
    }
}

fn arm_body(body: &[String], runs: bool) -> String {
    match body {
        [one] if !runs => one.clone(),
        many => format!("{{ {} }}", many.join(" ")),
    }
}

/// A Rust `match` on the scrutinee, when every arm tests its variant first and only then compares; and whether it is total.
fn as_match(root: &Node, arms: &[Printed], variants: Option<usize>, runs: bool) -> Option<(String, bool)> {
    let variants = variants?;
    let mut covered: Vec<String> = Vec::new();
    let mut out = Vec::new();
    let mut total = false;
    for (links, body) in arms {
        match links.as_slice() {
            [] => {
                // Every variant is taken: the arm is never reached, and Rust says so.
                if covered.len() < variants {
                    out.push(format!("_ => {},", arm_body(body, runs)));
                }
                total = true;
            }
            [Link::Let { pat, of }, rest @ ..] if *of == root.refx => {
                let head = split(pat).map(|(h, _)| h.split('(').next().unwrap_or(h).to_string())?;
                let conds: Option<Vec<String>> = rest
                    .iter()
                    .map(|l| match l {
                        Link::Cond(c) => Some(c.clone()),
                        Link::Let { .. } => None,
                    })
                    .collect();
                let conds = conds?;
                if covered.contains(&head) {
                    return None;
                }
                if conds.is_empty() {
                    covered.push(head);
                    out.push(format!("{pat} => {},", arm_body(body, runs)));
                } else {
                    out.push(format!("{pat} if {} => {},", conds.join(" && "), arm_body(body, runs)));
                }
            }
            _ => return None,
        }
    }
    total |= covered.len() == variants;
    if !total {
        out.push(format!("_ => {NO_ARM},"));
    }
    Some((format!("match {} {{ {} }}", root.refx, out.join(" ")), total))
}

/// An `if let` chain, arm after arm.
fn as_chain(arms: &[Printed]) -> (String, bool) {
    let mut text = String::new();
    for (i, (links, body)) in arms.iter().enumerate() {
        let body = body.join(" ");
        if links.is_empty() {
            text = if i == 0 { format!("{{ {body} }}") } else { format!("{text} else {{ {body} }}") };
            return (text, true);
        }
        let head = if i == 0 { "if" } else { " else if" };
        text.push_str(&format!("{head} {} {{ {body} }}", chain_text(links)));
    }
    text.push_str(&format!(" else {{ {NO_ARM} }}"));
    (text, false)
}

/// What a path step needs its parent to be when the parent is a reply's payload.
fn want_for_parent(lir: &spec_lang_lir::Lir, step: &PathStep) -> Option<LTy> {
    match step {
        PathStep::VariantField { ty, .. } if *ty != lir.option_type && *ty != lir.result_type => Some(LTy::Named(*ty)),
        _ => None,
    }
}
