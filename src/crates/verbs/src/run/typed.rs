//! Statements somebody typed: read as those of a test, and run as one at the end of the module whose names they use.

use super::{Did, NotRun, Ran};
use crate::{Loaded, Overlay, Project, called};
use spec_lang_diag::{Diag, Edit};
use spec_lang_ir::{DeclRef, Module, ModuleId, Program, UseItem};
use spec_lang_syntax::ast::{Body, Expr, ExprKind, LambdaBody, Stmt, StmtKind, Tail, Value};
use spec_lang_syntax::{FileId, SourceFile, SourceMap, Span, parse_all};
use spec_lang_testing::{Config, Looked, look};
use spec_lang_types::Checked;

/// The name of the typed text in a message.
const TYPED: &str = "<run>";

/// Statements somebody typed.
pub(super) struct Typed {
    pub(super) text: String,
    pub(super) stmts: Vec<Stmt>,
    /// Where the text begins in what was parsed.
    from: u32,
}

impl Typed {
    pub(super) fn read(text: &str) -> Result<Typed, NotRun> {
        const HEAD: &str = "test t = {\n";
        let text = text.trim().to_string();
        let end = if text.ends_with([';', '}']) { "" } else { ";" };
        let whole = format!("{HEAD}{text}{end}\n}}\n");
        let (tree, errors) = parse_all(FileId(0), &whole);
        let from = u32::try_from(HEAD.len()).unwrap_or(0);
        let stmts = match tree.decls.as_slice() {
            [one] if errors.is_empty() => match &one.tail {
                Tail::Body(Body::Value(Value::Block(b))) => b.stmts.clone(),
                _ => Vec::new(),
            },
            _ => Vec::new(),
        };
        let typed = Typed { text, stmts, from };
        if errors.is_empty() && !typed.stmts.is_empty() {
            return Ok(typed);
        }
        let found = errors.iter().map(|e| typed.moved(Diag::syntax(e), |s| s.lo.checked_sub(from))).collect();
        Err(typed.wrong(found))
    }

    fn sources(&self) -> SourceMap {
        let mut map = SourceMap::new();
        map.add(SourceFile::new(TYPED, self.text.clone(), 1));
        map
    }

    fn wrong(&self, errors: Vec<Diag>) -> NotRun {
        NotRun::Typed(errors, self.sources())
    }

    /// `d` with its places in the typed text, where `place` finds them.
    fn moved(&self, mut d: Diag, place: impl Fn(Span) -> Option<u32>) -> Diag {
        let end = u32::try_from(self.text.len()).unwrap_or(u32::MAX);
        let to = |s: Span| {
            let lo = place(s)?.min(end);
            Some(Span::new(FileId(0), lo, (lo + (s.hi - s.lo)).min(end)))
        };
        d.span = d.span.and_then(to);
        d.edits = d.edits.into_iter().filter_map(|e| Some(Edit { span: to(e.span)?, text: e.text })).collect();
        d.alternatives.clear();
        d.decl = None;
        d.at = None;
        d
    }

    fn text_of(&self, s: Span) -> &str {
        let (lo, hi) = ((s.lo - self.from) as usize, (s.hi - self.from) as usize);
        self.text.get(lo..hi.min(self.text.len())).unwrap_or("")
    }

    /// The module of the first name that is called or asked for and means something.
    pub(super) fn module(&self, p: &Program) -> Result<ModuleId, String> {
        let mut first = None;
        for name in self.stmts.iter().flat_map(names) {
            match called::decl(p, &name) {
                Ok(d) => return Ok(p.info(d).module),
                Err(why) => first = first.or(Some(why)),
            }
        }
        let own: Vec<&Module> = p.modules.iter().skip(1).filter(|m| m.library.is_none()).collect();
        match own.as_slice() {
            [only] => Ok(only.id),
            _ => Err(first.unwrap_or_else(|| "--in says the module whose names these are".into())),
        }
    }

    /// The same read inside `own`, where nobody writes that module's name.
    pub(super) fn without(self, p: &Program, own: &Module) -> Result<Typed, NotRun> {
        let name = own.name.rsplit('.').next().unwrap_or(&own.name);
        let has = |member: &str| own.decls.iter().any(|d| p.info(*d).name == member);
        let mut heads = Vec::new();
        self.stmts.iter().for_each(|s| {
            visit(s, &mut |e| {
                if let ExprKind::Field(of, member) = &e.kind
                    && of.as_name() == Some(name)
                    && has(&member.name)
                {
                    heads.push((of.span.lo - self.from, member.span.lo - self.from));
                }
            })
        });
        if heads.is_empty() {
            return Ok(self);
        }
        heads.sort();
        let mut text = self.text.clone();
        for (lo, hi) in heads.into_iter().rev() {
            text.replace_range(lo as usize..hi as usize, "");
        }
        Typed::read(&text)
    }

    pub(super) fn run(
        &self,
        project: &Project,
        loaded: &Loaded<Checked>,
        module: ModuleId,
        config: Config,
    ) -> Result<Ran, NotRun> {
        let p = &loaded.program.prog;
        let own = p.module(module);
        let file = own.ast.as_ref().map(|t| t.span.file).and_then(|f| p.sources.get(f));
        let place = file.and_then(|f| Some((project.path_of(&f.path)?, f.text.to_string())));
        let (path, text) = place.ok_or_else(|| NotRun::Asked(format!("{} is no file of the project", own.name)))?;
        let test =
            (0..).map(|i| format!("run_{i}")).find(|n| !text.contains(n.as_str()) && !self.text.contains(n.as_str()));
        let test = test.unwrap_or_default();
        let mut whole = format!("{text}\ntest {test} = {{\n");
        // Where each statement stands now, and where it was typed.
        let mut moved = Vec::new();
        for (i, s) in self.stmts.iter().enumerate() {
            let (head, text) =
                (if asks(p, own, s) { format!("let {test}_{i} = ") } else { String::new() }, self.text_of(s.span));
            whole += &head;
            let lo = u32::try_from(whole.len()).unwrap_or(u32::MAX);
            moved.push((lo, lo + (s.span.hi - s.span.lo), s.span.lo - self.from));
            // A block has no `;` behind it.
            let end = if text.ends_with([';', '}']) && head.is_empty() { "" } else { ";" };
            whole += &format!("{}{end}\n", if head.is_empty() { text } else { text.trim_end_matches(';') });
        }
        whole += "}\n";
        let typed =
            |s: Span| moved.iter().find(|(lo, hi, _)| (*lo..=*hi).contains(&s.lo)).map(|(lo, _, at)| s.lo - lo + at);
        let asked = match project.check(&Overlay::from([(path, Some(whole))])) {
            Ok(asked) => asked,
            Err(stopped) => {
                let errors: Vec<Diag> = stopped.errors().iter().map(|d| self.moved(d.clone(), typed)).collect();
                return Err(self.wrong(errors));
            }
        };
        let q = &asked.program.prog;
        let id =
            q.own().find_map(|d| if let DeclRef::Test(t) = d { (q.info(d).name == test).then_some(t) } else { None });
        let id = id.ok_or_else(|| NotRun::Asked("these are no statements of a test".into()))?;
        let (looked, stopped) = look(&asked.program, config, id);
        let did = self.stmts.iter().zip(looked).map(|(s, l)| self.did(s, l)).collect();
        let stopped =
            stopped.map(|d| if d.span.is_some_and(|s| typed(s).is_some()) { self.moved(d, typed) } else { d });
        // An error in the program itself is shown there.
        let of_typed = stopped.as_ref().is_none_or(|d| d.decl.is_none());
        let sources = if of_typed { self.sources() } else { asked.program.prog.sources };
        Ok(Ran { module: own.name.clone(), did, stopped, sources })
    }

    fn did(&self, s: &Stmt, Looked { answer, why, changed }: Looked) -> Did {
        let text = self.text_of(s.span).trim_end_matches(';').to_string();
        let says = matches!(&s.kind, StmtKind::Expr(e) if !matches!(e.kind, ExprKind::Arrow(..)));
        let step = match &answer {
            Some(answer) if says => format!("{text} -> {answer};"),
            _ if text.ends_with('}') => text.clone(),
            _ => format!("{text};"),
        };
        Did { text, answer, why, changed, step }
    }
}

/// The names a statement calls or asks for, whole.
fn names(s: &Stmt) -> Vec<String> {
    let mut out = Vec::new();
    visit(s, &mut |e| match &e.kind {
        ExprKind::Name(n) => out.push(n.clone()),
        ExprKind::Field(of, name) => out.extend(of.as_name().map(|module| format!("{module}.{}", name.name))),
        _ => {}
    });
    out
}

/// Every expression of a statement, from the outside in; of a statement with a block what stands before the block.
fn visit(s: &Stmt, see: &mut dyn FnMut(&Expr)) {
    fn of(e: &Expr, see: &mut dyn FnMut(&Expr)) {
        see(e);
        match &e.kind {
            ExprKind::Call(callee, args) | ExprKind::Index(callee, args) => {
                of(callee, see);
                args.iter().for_each(|a| of(&a.value, see));
            }
            ExprKind::Group { args, .. } | ExprKind::List(args) => args.iter().for_each(|a| of(&a.value, see)),
            ExprKind::Arrow(a, b) | ExprKind::Binary(_, a, b) | ExprKind::Else(a, b) => {
                of(a, see);
                of(b, see);
            }
            ExprKind::Compare(a, more) => {
                of(a, see);
                more.iter().for_each(|(_, b)| of(b, see));
            }
            ExprKind::Cond(a, b, c) => [a, b, c].into_iter().for_each(|e| of(e, see)),
            ExprKind::Field(a, _) | ExprKind::Unary(_, a) | ExprKind::Fail(a) | ExprKind::Sup(a, _) => of(a, see),
            ExprKind::Lambda(_, LambdaBody::Expr(e)) => of(e, see),
            ExprKind::Name(_)
            | ExprKind::Num(_)
            | ExprKind::Bool(_)
            | ExprKind::Text(_)
            | ExprKind::Hole(_)
            | ExprKind::Lambda(..) => {}
        }
    }
    match &s.kind {
        StmtKind::Expr(e) | StmtKind::Assert(e) | StmtKind::Let { value: Value::Expr(e), .. } => of(e, see),
        StmtKind::For { iter: e, .. } | StmtKind::While { cond: e, .. } => of(e, see),
        _ => {}
    }
}

/// Whether a statement is a question: an expression that calls no rule. A test has none, it would ask nobody.
fn asks(p: &Program, own: &Module, s: &Stmt) -> bool {
    let StmtKind::Expr(e) = &s.kind else { return false };
    let callee = match &e.kind {
        ExprKind::Arrow(..) => return false,
        ExprKind::Call(callee, _) => callee,
        _ => return true,
    };
    let is_rule = |module: &Module, name: &str| {
        module.decls.iter().any(|d| matches!(d, DeclRef::Rule(_)) && p.info(*d).name == name)
    };
    match &callee.kind {
        ExprKind::Name(n) => {
            let used =
                own.uses.iter().any(|u| matches!(u, UseItem::Decl { name, decl: DeclRef::Rule(_), .. } if name == n));
            !(used || is_rule(own, n))
        }
        ExprKind::Field(of, n) => {
            let module = own.uses.iter().find_map(|u| match u {
                UseItem::Module { alias, module, .. } if Some(alias.as_str()) == of.as_name() => {
                    Some(p.module(*module))
                }
                _ => None,
            });
            !module.is_some_and(|m| is_rule(m, &n.name))
        }
        _ => true,
    }
}
