//! Patterns: the LIR's steps become an `if let` chain over references into the scrutinee, then bindings.

use crate::code::{As, Code, Fx, as_words, of_word, stands, uses, without_parens};
use crate::cx::given_anew;
use crate::names::{self, ident};
use spec_lang_lir::node::{Arm, Block, Expr, ExprKind, LambdaBody, Pat, PatStep, PathStep, Stmt, StmtKind};
use spec_lang_lir::pending::UNPRINTED;
use spec_lang_lir::{Field, LTy, Lir, TypeDecl, TypeDef, walk};
use spec_lang_syntax::Span;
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
    /// What the pattern is asked of.
    span: Span,
}

impl Chain {
    /// `Row { name: tmp1 }` as `Row { name }`: the part of the pattern `tmp` gets the name that the arm gives it.
    fn rename(&mut self, tmp: &str, name: &str) {
        let field = |f: &str| if f == format!("{name}: {tmp}") { name.to_string() } else { replaced(f, tmp, name) };
        for link in &mut self.links {
            match link {
                Link::Let { pat, of } => {
                    *pat = match split(pat) {
                        Some((head, fields)) if !fields.is_empty() => {
                            let open = pat.ends_with(".. }").then(|| "..".to_string());
                            let fields: Vec<String> = fields.into_iter().map(field).chain(open).collect();
                            format!("{head} {{ {} }}", fields.join(", "))
                        }
                        _ => replaced(pat, tmp, name),
                    };
                    *of = replaced(of, tmp, name);
                }
                Link::Cond(c) => *c = replaced(c, tmp, name),
            }
        }
        self.binds.iter_mut().for_each(|(_, of)| *of = replaced(of, tmp, name));
    }
}

/// `text` with `name` for each `tmp`, a name of the printer's own that stands nowhere else.
fn replaced(text: &str, tmp: &str, name: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(tmp) {
        let after = &rest[at + tmp.len()..];
        // `tmp1` is no part of `tmp12`.
        let whole = !after.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_');
        out.push_str(&rest[..at]);
        out.push_str(if whole { name } else { tmp });
        rest = after;
    }
    out + rest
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
    match parts.as_slice() {
        [] => "true".into(),
        [one] => without_parens(one).to_string(),
        _ => parts.join(" && "),
    }
}

fn path_of(s: &PatStep) -> Option<&[PathStep]> {
    match s {
        PatStep::Tag { path, .. }
        | PatStep::Equals { path, .. }
        | PatStep::Within { path, .. }
        | PatStep::Event { path, .. }
        | PatStep::Error { path, .. }
        | PatStep::Bind { path, .. } => Some(path),
        PatStep::Never => None,
    }
}

/// Which of the data of the failure at `of` the step looks at.
fn data_index(s: &PatStep, of: &[PathStep]) -> Option<u32> {
    match path_of(s)?.strip_prefix(of)? {
        [PathStep::ErrorData(i), ..] => Some(*i),
        _ => None,
    }
}

/// The errors whose data a pattern of the program reads.
pub fn errors_read(lir: &Lir) -> BTreeSet<String> {
    let mut read = BTreeSet::new();
    let mut look = |p: &Pat| {
        for s in &p.steps {
            if let PatStep::Error { path, name } = s
                && p.steps.iter().any(|s| data_index(s, path).is_some())
            {
                read.insert(name.clone());
            }
        }
    };
    let blocks = |e: &Expr, look: &mut dyn FnMut(&Pat)| match &e.kind {
        ExprKind::Is { pat, .. } => look(pat),
        ExprKind::Match { arms, .. } => arms.iter().for_each(|a| look(&a.pat)),
        ExprKind::Block(b) => arms_of(&b.stmts, look),
        ExprKind::Lambda(l) => {
            if let LambdaBody::Block(b) = &l.body {
                arms_of(&b.stmts, look);
            }
        }
        _ => {}
    };
    walk::program_exprs(lir, &mut |e| blocks(e, &mut look));
    lir.tests.iter().for_each(|t| arms_of(&t.body.stmts, &mut look));
    read
}

/// The part of a value of type `of` that a step of a path leads to.
fn part(lir: &Lir, of: &LTy, step: &PathStep) -> Option<LTy> {
    let of_field = |f: &Field| f.ty.clone();
    match (step, of) {
        (PathStep::VariantField { ty, .. }, LTy::Option(x)) if *ty == lir.option_type => Some((**x).clone()),
        (PathStep::VariantField { ty, tag, .. }, LTy::Outcome(x)) if *ty == lir.result_type => {
            Some(if *tag == spec_lang_ir::OK_TAG { (**x).clone() } else { LTy::Failure })
        }
        (PathStep::VariantField { ty, tag, index }, LTy::Named(t)) if ty == t => match &lir.ty(*t).def {
            TypeDef::Sum { variants } => variants.get(*tag as usize)?.fields.get(*index as usize).map(of_field),
            _ => None,
        },
        (PathStep::Field { ty, index }, LTy::Named(t)) if ty == t => match &lir.ty(*t).def {
            TypeDef::Record { fields } => fields.get(*index as usize).map(of_field),
            _ => None,
        },
        (PathStep::TupleItem(i), LTy::Tuple(xs)) => xs.get(*i as usize).cloned(),
        _ => None,
    }
}

/// The type a step finds at its own path, when it says one.
fn found_there(lir: &Lir, s: &PatStep) -> Option<LTy> {
    match s {
        PatStep::Bind { ty, .. } => Some(ty.clone()),
        PatStep::Equals { value, .. } => Some(value.ty.clone()),
        PatStep::Within { lo, .. } => Some(lo.ty.clone()),
        PatStep::Tag { ty, .. } if *ty != lir.option_type && *ty != lir.result_type => Some(LTy::Named(*ty)),
        PatStep::Error { .. } => Some(LTy::Failure),
        PatStep::Tag { .. } | PatStep::Event { .. } | PatStep::Never => None,
    }
}

/// Whether the step finds what it asks for in a value of type `ty` that is at `at`.
fn fits(lir: &Lir, s: &PatStep, at: &[PathStep], ty: &LTy) -> bool {
    let Some(rest) = path_of(s).and_then(|p| p.strip_prefix(at)) else { return true };
    let Some(there) = rest.iter().try_fold(ty.clone(), |of, step| part(lir, &of, step)) else { return false };
    match (s, found_there(lir, s)) {
        (_, Some(ty)) => ty == there,
        (PatStep::Tag { ty, .. }, None) if *ty == lir.option_type => matches!(there, LTy::Option(_)),
        (PatStep::Tag { .. }, None) => matches!(there, LTy::Outcome(_)),
        (_, None) => true,
    }
}

/// The patterns of the `match` statements among these.
fn arms_of(stmts: &[Stmt], look: &mut dyn FnMut(&Pat)) {
    walk::stmts(stmts, &mut |s| {
        if let StmtKind::Match { arms, .. } = &s.kind {
            arms.iter().for_each(|a| look(&a.pat));
        }
    });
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
                    PathStep::ErrorData(i) => {
                        // Only what is wanted here says the type: a pattern that names the error has said it before.
                        let Some(ty) = want.cloned() else {
                            self.cx.unsupported(ch.span, "a part of an error's data, whose type nothing says here");
                            return Node { refx: UNPRINTED.into(), base: UNPRINTED.into(), ty: None };
                        };
                        ch.links.push(self.datum(&parent, *i, &ty, &p));
                        Node { refx: p.clone(), base: p, ty: Some(ty) }
                    }
                    PathStep::Field { ty, index } => {
                        let field = match &lir.ty(*ty).def {
                            TypeDef::Record { fields } => fields.get(*index as usize),
                            _ => None,
                        };
                        let (name, ty_of) = field.map_or(("x".into(), None), |f| (ident(&f.name), Some(f.ty.clone())));
                        let base = format!("{}.{name}", parent.base);
                        if self.cx.is_word(*ty, *index) {
                            let base = of_word(&base);
                            return Node { refx: format!("&{base}"), base, ty: ty_of };
                        }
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
                        let pname = names::params(&r.params).into_iter().nth(*index as usize).unwrap_or_default();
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

    /// What follows the pattern `reads` these names: a part that nobody reads is not bound. It is lent those in `lent`.
    fn chain(
        &mut self,
        root: &Node,
        pat: &Pat,
        reads: &BTreeSet<String>,
        lent: &BTreeSet<String>,
        span: Span,
    ) -> Chain {
        let mut ch =
            Chain { links: Vec::new(), binds: Vec::new(), nodes: BTreeMap::new(), m: false, fail: false, span };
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
                    if let ExprKind::Bool(is) = value.kind {
                        ch.links.push(Link::Cond(if is { n.deref() } else { format!("!{}", n.deref()) }));
                        continue;
                    }
                    let v = self.told(value);
                    ch.m |= v.m;
                    ch.fail |= v.fail;
                    ch.links.push(Link::Cond(match crate::prim::str_literal(&v.text) {
                        Some(text) => format!("{} == {text}", n.base),
                        None => {
                            let (a, b) = (n.deref(), v.sealed().compared());
                            let (a, b) = as_words(&a, &b).unwrap_or((a, b));
                            format!("{a} == {b}")
                        }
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
                PatStep::Error { path, name } => {
                    let n = self.node(&mut ch, root, path, Some(&LTy::Failure));
                    ch.links.push(Link::Cond(format!("{}.name == {name:?}", n.base)));
                    self.error_data(&mut ch, pat, path, name, &n);
                }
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
                    if lent.contains(name) {
                        ch.binds.push((ident(name), n.refx));
                        continue;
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
        // A part that is lent has its name in the pattern itself, when one name is all that is asked of it.
        let once = |refx: &str, ch: &Chain| {
            let named = ch.binds.iter().filter(|(_, of)| of == refx).count() == 1;
            named && ch.links.iter().any(|l| matches!(l, Link::Let { pat, .. } if uses(pat, refx)))
        };
        for (name, refx) in ch.binds.clone() {
            if lent.iter().any(|n| ident(n) == name) && once(&refx, &ch) {
                ch.rename(&refx, &name);
            }
        }
        ch
    }

    /// The data of the failure `n`, which has this name, as far as the pattern asks for it: `Some(x) = n.datum::<Int>(0)`.
    fn error_data(&mut self, ch: &mut Chain, pat: &Pat, of: &[PathStep], name: &str, n: &Node) {
        let read: BTreeSet<u32> = pat.steps.iter().filter_map(|s| data_index(s, of)).collect();
        for i in read {
            let path: Vec<PathStep> = of.iter().cloned().chain([PathStep::ErrorData(i)]).collect();
            let Some(ty) = self.datum_ty(pat, &path, name, i) else {
                let what = format!("a pattern into `{name}`, whose data two declarations type differently");
                self.cx.unsupported(ch.span, what);
                return;
            };
            let p = self.tmp();
            ch.links.push(self.datum(n, i, &ty, &p));
            ch.nodes.insert(format!("{path:?}"), Node { refx: p.clone(), base: p, ty: Some(ty) });
        }
    }

    /// Datum `i` of the failure `n` under the name `p`, where it is a `ty`.
    fn datum(&self, n: &Node, i: u32, ty: &LTy, p: &str) -> Link {
        Link::Let { pat: format!("Some({p})"), of: format!("{}.datum::<{}>({i})", n.base, self.ty(ty)) }
    }

    /// The type of datum `i` of the error `name`, which is at `path`: what the pattern says of it, or a record so called.
    /// Two modules may each declare one: this module's comes first, then the only one in which the pattern finds what it
    /// asks for.
    fn datum_ty(&self, pat: &Pat, path: &[PathStep], name: &str, i: u32) -> Option<LTy> {
        let lir = self.cx.lir;
        let whole = pat.steps.iter().filter(|s| path_of(s) == Some(path)).find_map(|s| found_there(lir, s));
        if whole.is_some() {
            return whole;
        }
        let one = |t: &TypeDecl| match &t.def {
            TypeDef::Record { fields } if t.info.name == name => {
                let ty = fields.get(i as usize)?.ty.clone();
                Some((Some(t.info.module) == self.module, ty))
            }
            _ => None,
        };
        let known = lir.types.iter().filter(|t| t.view_of.is_none()).filter_map(one);
        let known: Vec<(bool, LTy)> =
            known.filter(|(_, ty)| pat.steps.iter().all(|s| fits(lir, s, path, ty))).collect();
        if let Some((_, ty)) = known.iter().find(|(own, _)| *own) {
            return Some(ty.clone());
        }
        let (_, first) = known.first()?;
        known.iter().all(|(_, ty)| ty == first).then(|| first.clone())
    }

    /// The scrutinee as a root node: a local is read in place, anything else is evaluated once into a temporary. Of what
    /// is `changed` before the last look at it, a part is taken out.
    fn root(&mut self, value: &Expr, changed: &BTreeSet<String>, pre: &mut Vec<String>) -> (Node, bool, bool) {
        let c = self.placed(false, |f| f.untyped(value));
        pre.extend(c.pre.iter().cloned());
        let ty = Some(value.ty.clone());
        if c.place && c.simple && !c.m {
            return (Node { refx: c.reference(), base: c.receiver(), ty }, false, c.fail);
        }
        let t = self.tmp();
        let stays = !changed.iter().any(|n| uses(&c.text, &ident(n)));
        if c.place && !c.copy && !c.m && stays {
            pre.push(format!("let {t} = {};", c.reference()));
            return (Node { refx: t.clone(), base: t, ty }, false, c.fail);
        }
        pre.push(format!("let {t} = {};", c.taken()));
        (Node { refx: format!("&{t}"), base: t, ty }, c.m, c.fail)
    }

    pub fn is(&mut self, value: &Expr, pat: &Pat) -> Code {
        let mut pre = Vec::new();
        let (root, m, fail) = self.root(value, &BTreeSet::new(), &mut pre);
        let mut ch = self.chain(&root, pat, &BTreeSet::new(), &BTreeSet::new(), value.span);
        ch.links = ch.links.iter().map(asked).collect();
        let text = answered(&ch.links);
        Code { pre, text, atomic: false, m: m || ch.m, fail: fail || ch.fail, ..Code::default() }
    }

    pub fn match_(&mut self, scrutinee: &Expr, arms: &[Arm]) -> Code {
        let arms: Vec<(&Pat, Does<'_>)> = arms.iter().map(|a| (&a.pat, Does::Give(&a.value))).collect();
        self.arms(scrutinee, &arms)
    }

    /// The part of `value` at `path`, where a pattern has held. An item of a tuple is always there, as a field is.
    pub fn project(&mut self, value: &Expr, path: &[PathStep], ty: &LTy) -> Code {
        let items: Vec<u32> =
            path.iter().filter_map(|s| if let PathStep::TupleItem(i) = s { Some(*i) } else { None }).collect();
        if items.len() == path.len() {
            let of = self.expr(value);
            let text = items.iter().fold(of.receiver(), |text, i| format!("{text}.{i}"));
            return Code { text, atomic: true, simple: of.simple && of.place, copy: self.cx.copy(ty), ..of };
        }
        let part = Expr { kind: ExprKind::Local("part".into()), ty: ty.clone(), ..value.clone() };
        let bind = PatStep::Bind { name: "part".into(), path: path.to_vec(), ty: ty.clone() };
        self.arms(value, &[(&Pat { steps: vec![bind] }, Does::Give(&part))])
    }

    /// The first arm whose pattern holds.
    pub fn arms(&mut self, scrutinee: &Expr, arms: &[(&Pat, Does<'_>)]) -> Code {
        let as_statements: Vec<_> = arms.iter().map(|(pat, does)| (*pat, does.as_statements())).collect();
        let arms = if is_alone(&as_statements) { &as_statements } else { arms };
        let runs = arms.iter().any(|(_, does)| matches!(does, Does::Run(_) | Does::End(_)));
        let ends = arms.iter().any(|(_, does)| matches!(does, Does::End(_)));
        let mut pre = Vec::new();
        // What an arm changes is not what the others look into.
        let changed: BTreeSet<String> = arms.iter().flat_map(|(_, does)| does.changes()).collect();
        let (root, mut m, mut fail) = self.root(scrutinee, &changed, &mut pre);
        let stays = local_of(scrutinee).is_none_or(|n| !changed.contains(n));
        // Each arm: its chain, then its bindings and value.
        let mut printed = Vec::new();
        let alone = is_alone(arms);
        for (pat, does) in arms {
            let mut does = *does;
            let own = does.given_anew();
            let bound =
                pat.steps.iter().filter_map(|s| if let PatStep::Bind { name, .. } = s { Some(name) } else { None });
            let lent: BTreeSet<String> = bound.filter(|n| stays && !own.contains(*n)).cloned().collect();
            let mut ch = self.chain(&root, pat, &does.reads(), &lent, scrutinee.span);
            let around = self.lent.clone();
            // Another name for all of a parameter holds it as that does; a part is a reference.
            let held = |n: &String| {
                let of = ch.binds.iter().find(|(name, _)| *name == ident(n)).and_then(|(_, of)| around.get(of));
                (ident(n), of.copied().unwrap_or(As::Whole))
            };
            self.lent.extend(lent.iter().map(held));
            // `if x.is(Some(n)) and n > 0 { .. }` is one question.
            if let (true, Does::Run(Block { stmts, .. })) = (alone && printed.is_empty(), does)
                && let [Stmt { kind: StmtKind::If { cond, then, els: None }, .. }] = &stmts[..]
            {
                let c = self.condition(cond);
                let is_named = ch.binds.iter().all(|(n, part)| n == part || !uses(&c.text, n));
                if c.pre.is_empty() && is_named {
                    let is_or = c.text.contains(" || ");
                    ch.links.push(Link::Cond(if is_or { c.operand() } else { c.text }));
                    (ch.m, ch.fail) = (ch.m || c.m, ch.fail || c.fail);
                    does = Does::Run(then);
                }
            }
            let v = match does {
                Does::Give(value) => self.value(value),
                Does::Run(block) | Does::End(block) => {
                    self.ends = ends;
                    let text = self.nested(block);
                    Code { m: self.has_m && uses(&text, "m"), fail: true, ..Code::val(text) }
                }
            };
            self.lent = around;
            m |= ch.m || v.m;
            fail |= ch.fail || v.fail;
            let read = format!("{} {}", v.pre.join(" "), v.text);
            let bound: Vec<&(String, String)> = ch.binds.iter().filter(|(n, _)| uses(&read, n)).collect();
            let body = match bound.as_slice() {
                // All it gives is what it bound.
                [(n, part)] if v.pre.is_empty() && (v.text == *n || v.text == format!("{n}.clone()")) => {
                    vec![part.clone()]
                }
                [(n, part)] if n != part && v.pre.is_empty() && v.text == format!("{n}.to_owned()") => {
                    let of = match part.strip_prefix('&') {
                        Some(held) if held.starts_with('*') => format!("({held}).clone()"),
                        Some(place) => format!("{place}.clone()"),
                        None => format!("{part}.to_owned()"),
                    };
                    vec![of]
                }
                [(n, part)] if n != part && v.pre.is_empty() && v.text == format!("*{n}") => {
                    vec![part.strip_prefix('&').map_or_else(|| format!("*{part}"), str::to_string)]
                }
                _ => {
                    let lets = bound.iter().filter(|(n, part)| n != part);
                    let lets = lets.map(|(n, part)| format!("let {n} = {part};"));
                    lets.chain(v.pre.iter().cloned()).chain([v.at_end()]).collect()
                }
            };
            let last = ch.links.is_empty();
            printed.push((ch.links, body));
            if last {
                break;
            }
        }
        // `Some(_) => true; _ => false;` asks whether it fits.
        if let [(links, yes), (rest, no)] = &printed[..]
            && let ([yes], [no], []) = (&yes[..], &no[..], &rest[..])
            && (yes.as_str(), no.as_str()) == ("true", "false")
        {
            return Code { pre, text: answered(links), atomic: false, m, fail, ..Code::default() };
        }
        // Every value is of the first arm.
        if let (false, [(links, body)]) = (runs, &printed[..])
            && let ([], [text]) = (&links[..], &body[..])
        {
            return Code { pre, text: text.clone(), atomic: stands(text), m, fail, ..Code::default() };
        }
        // So are the statements that the function ends with.
        if let (true, [(links, body)]) = (ends, &printed[..])
            && links.is_empty()
        {
            let text = body.join(" ");
            // Nobody reads what was asked for its failure alone.
            if let Some(last) = pre.last_mut().filter(|_| !uses(&text, &root.base)) {
                *last = last.replacen(&format!("let {} ", root.base), &format!("let _{} ", root.base), 1);
            }
            return Code { pre, text, atomic: true, m, fail, ..Code::default() };
        }
        // Nothing to do for any other value.
        if let (true, [(links, body), (rest, _)]) = (alone, &printed[..])
            && rest.is_empty()
        {
            let text = format!("if {} {{ {} }}", chain_text(links), body.join(" "));
            return Code { pre, text, atomic: true, m, fail, ..Code::default() };
        }
        let none = if ends { crate::code::ok(NO_ARM) } else { NO_ARM.to_string() };
        let variants = match &scrutinee.ty {
            LTy::Option(_) | LTy::Outcome(_) => Some(2),
            LTy::Named(t) => match &self.cx.lir.ty(*t).def {
                TypeDef::Sum { variants } => Some(variants.len()),
                _ => None,
            },
            _ => None,
        };
        let (text, total) =
            as_match(&root, &printed, variants, runs, &none).unwrap_or_else(|| as_chain(&printed, &none));
        Code { pre, text, atomic: true, m, fail: fail || !total, ..Code::default() }
    }
}

/// Whether all of it fits, as a `bool`.
fn answered(links: &[Link]) -> String {
    let cond = |l: &Link| if let Link::Cond(c) = l { Some(c.clone()) } else { None };
    match links {
        [] => "true".to_string(),
        [Link::Let { pat, of }, rest @ ..] if rest.iter().all(|l| cond(l).is_some()) => {
            let conds: Vec<String> = rest.iter().filter_map(cond).collect();
            let when = if conds.is_empty() { String::new() } else { format!(" if {}", conds.join(" && ")) };
            format!("matches!({of}, {pat}{when})")
        }
        links if links.iter().all(|l| cond(l).is_some()) => chain_text(links),
        _ => format!("if {} {{ true }} else {{ false }}", chain_text(links)),
    }
}

const NO_ARM: &str = "return Err(rt::stop(\"E-RUNTIME\", \"no arm matches\"))";

type Printed = (Vec<Link>, Vec<String>);

/// What an arm does: gives a value, runs statements, or runs those that a function ends with.
#[derive(Clone, Copy, Debug)]
pub enum Does<'a> {
    Give(&'a Expr),
    Run(&'a Block),
    End(&'a Block),
}

/// Whether one pattern has something to do, and any other value has nothing: an `if let`.
fn is_alone(arms: &[(&Pat, Does<'_>)]) -> bool {
    let is_nothing = |does: &Does<'_>| match does {
        Does::Run(b) => b.stmts.is_empty(),
        Does::Give(e) => matches!(e.kind, ExprKind::Unit),
        Does::End(_) => false,
    };
    match arms {
        [(_, one @ Does::Run(_)), (rest, other)] => rest.steps.is_empty() && !is_nothing(one) && is_nothing(other),
        _ => false,
    }
}

/// The local that the value is, or is a part of.
fn local_of(e: &Expr) -> Option<&str> {
    match &e.kind {
        ExprKind::Local(n) => Some(n),
        ExprKind::Field { recv, .. } => local_of(recv),
        _ => None,
    }
}

impl Does<'_> {
    /// A block that gives nothing as the statements that it is, unless a `return` leaves it.
    fn as_statements(self) -> Self {
        let Does::Give(Expr { kind: ExprKind::Block(b), ty: LTy::Unit, .. }) = self else { return self };
        let mut leaves = false;
        walk::stmts(&b.stmts[..], &mut |s| leaves |= matches!(s.kind, StmtKind::Return(_)));
        if leaves { self } else { Does::Run(b) }
    }

    /// The locals it assigns.
    fn changes(&self) -> BTreeSet<String> {
        match self {
            Does::Give(value) => walk::assigned(*value),
            Does::Run(block) | Does::End(block) => walk::assigned(*block),
        }
    }

    fn given_anew(&self) -> BTreeSet<String> {
        match self {
            Does::Give(value) => given_anew(*value),
            Does::Run(block) | Does::End(block) => given_anew(*block),
        }
    }

    fn reads(&self) -> BTreeSet<String> {
        match self {
            Does::Give(value) => walk::locals(*value).read,
            Does::Run(block) | Does::End(block) => walk::locals(block.stmts.as_slice()).read,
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
fn as_match(root: &Node, arms: &[Printed], variants: Option<usize>, runs: bool, none: &str) -> Option<(String, bool)> {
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
        out.push(format!("_ => {none},"));
    }
    Some((format!("match {} {{ {} }}", root.refx, out.join(" ")), total))
}

/// An `if let` chain, arm after arm.
fn as_chain(arms: &[Printed], none: &str) -> (String, bool) {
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
    text.push_str(&format!(" else {{ {none} }}"));
    (text, false)
}

/// What a path step needs its parent to be when the parent is a reply's payload.
fn want_for_parent(lir: &spec_lang_lir::Lir, step: &PathStep) -> Option<LTy> {
    match step {
        PathStep::VariantField { ty, .. } if *ty != lir.option_type && *ty != lir.result_type => Some(LTy::Named(*ty)),
        _ => None,
    }
}
