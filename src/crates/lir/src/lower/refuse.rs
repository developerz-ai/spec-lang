//! What a declaration says that the LIR does not carry: refused where it is written, never dropped. Each function
//! takes a declaration of the IR apart, so a field added there does not compile here until somebody says what the LIR
//! does with it. A form inside a body is refused by the arm that meets it.

use super::R;
use super::handlers::is_of_the_engine;
use super::instance::is_claimed;
use spec_lang_diag::Diag;
use spec_lang_ir as ir;
use spec_lang_syntax::Span;

/// Every declaration of a kind that has no table in the LIR, and every type that has none there. Once there is none,
/// [`super::Lowerer::erase`] and [`super::Lowerer::dty`] have an answer for each.
pub(super) fn program(prog: &ir::Program) -> Vec<Diag> {
    let mut out = Vec::new();
    for d in prog.own() {
        let info = prog.info(d);
        match d {
            ir::DeclRef::Type(_)
            | ir::DeclRef::Const(_)
            | ir::DeclRef::State(_)
            | ir::DeclRef::Fn(_)
            | ir::DeclRef::Rule(_)
            | ir::DeclRef::Event(_)
            | ir::DeclRef::Test(_)
            | ir::DeclRef::Law(_)
            | ir::DeclRef::App(_)
            | ir::DeclRef::Handler(_)
            | ir::DeclRef::Pretend(_)
            | ir::DeclRef::Flow(_) => {}
            // It is data on the declarations that carry it.
            ir::DeclRef::Note(_) => continue,
            // Each use of it is among the declarations.
            ir::DeclRef::Kind(_) => continue,
            ir::DeclRef::Device(_) => {
                let form = format!("kind `{}`", prog.kind_of(d));
                out.push(Diag::unsupported(info.name_span, form).with_decl(prog.qualified(info)));
            }
        }
        out.extend(says(prog, d));
    }
    let words = prog.modules.iter().skip(1).filter(|m| m.library.is_some()).map(|m| &m.words);
    for w in words {
        let handlers = w.handlers.iter().map(|h| ir::DeclRef::Handler(*h));
        handlers.chain(w.pretends.iter().map(|h| ir::DeclRef::Pretend(*h))).for_each(|d| out.extend(names(prog, d)));
    }
    out
}

/// The same of a declaration that a library makes its words of, which is asked when the program names it.
pub(super) fn word(prog: &ir::Program, d: ir::DeclRef) -> Vec<Diag> {
    if prog.is_word(d) { says(prog, d) } else { Vec::new() }
}

/// What stands on `d` or in it and has no form in the LIR.
fn says(prog: &ir::Program, d: ir::DeclRef) -> Vec<Diag> {
    let info = prog.info(d);
    // A program's own notes say nothing to a runtime; one of a library does, and no printer hands it on.
    let told = info.words.iter().find(|w| prog.is_word(ir::DeclRef::Note(w.note)));
    let told = told.map(|w| Diag::unsupported(w.span, "a note of a library").with_decl(prog.qualified(info)));
    told.into_iter().chain(names(prog, d)).collect()
}

/// The types that `d` names and the LIR has no form for.
fn names(prog: &ir::Program, d: ir::DeclRef) -> Vec<Diag> {
    let info = prog.info(d);
    let types = ir::visit::types_of(prog, d).into_iter().filter_map(|t| ty(prog, t));
    types.map(|t| no_type(prog, info.name_span, t).with_decl(prog.qualified(info))).collect()
}

fn no_type(prog: &ir::Program, at: Span, t: &ir::Ty) -> Diag {
    let text = ir::TyText { p: prog, name: &|d| prog.info(d).name.clone(), claim: &str::to_string };
    Diag::unsupported(at, format!("the type `{}`", text.ty(t)))
}

/// The first type in `t` that the lowering does not take.
fn ty<'t>(prog: &ir::Program, t: &'t ir::Ty) -> Option<&'t ir::Ty> {
    use ir::Ty;
    let taken = match t {
        Ty::Unit
        | Ty::Bool
        | Ty::Int
        | Ty::Text
        | Ty::Time
        | Ty::Bytes
        | Ty::Token
        | Ty::Float
        | Ty::Word(_)
        | Ty::Decimal(_)
        | Ty::Qty(..)
        | Ty::Range(_)
        | Ty::Id(_)
        | Ty::Option(_)
        | Ty::List(_)
        | Ty::Set(_)
        | Ty::Map(..)
        | Ty::Tuple(_)
        | Ty::Param(_)
        | Ty::Func(..)
        | Ty::Where(..)
        | Ty::Trace(_) => true,
        Ty::Named(_, args) => {
            let sized = args.iter().any(|a| matches!(a, ir::TyArg::Size(_)));
            !sized && !args.iter().filter_map(ir::TyArg::ty).any(|t| is_claimed(prog, t))
        }
        Ty::Regex
        | Ty::Url
        | Ty::Date
        | Ty::Data
        | Ty::RangeOf(_)
        | Ty::Len(..)
        | Ty::Replicated(..)
        | Ty::Atomic(_)
        | Ty::Array(..) => false,
    };
    if taken { t.inside().into_iter().find_map(|t| ty(prog, t)) } else { Some(t) }
}

/// `[n: Int]`: the name of an instance does not say a number yet.
fn sized(generics: &[ir::Generic]) -> R<()> {
    none(generics.iter().find(|g| g.bound == ir::Bound::Int).map(|g| g.span), "a value parameter")
}

/// Nothing written, or the first of what is.
fn none(written: Option<Span>, form: &str) -> R<()> {
    written.map_or(Ok(()), |span| Err(Diag::unsupported(span, form)))
}

pub(super) fn func(d: &ir::FnDecl) -> R<()> {
    let ir::FnDecl {
        info,
        generics,
        params,
        result: _,
        result_own,
        access,
        pre,
        body: _,
        post,
        cases: _,
        uses: _,
        // What it may fail with is checked before anything is lowered.
        fails: _,
        budget,
        memo,
    } = d;
    sized(generics)?;
    header(info, params, *result_own)?;
    none(access.first().map(|g| g.span), "`@access` on a `fn`")?;
    contracts(pre, post)?;
    cost(budget)?;
    none(memo.as_ref().map(|m| m.span), "`@memo`")
}

pub(super) fn rule(d: &ir::RuleDecl) -> R<()> {
    let ir::RuleDecl {
        info,
        kind,
        generics,
        params,
        result: _,
        result_own,
        access,
        idempotent: _,
        pre,
        guards,
        body: _,
        post,
        uses: _,
        entries: _,
        asks: _,
        fails: _,
        triggers: _,
        retry,
        budget,
        // [`super::flows::edge_guards`].
        entry_moves: _,
    } = d;
    none(generics.first().map(|g| g.span), "a rule with type parameters")?;
    header(info, params, *result_own)?;
    contracts(pre, post)?;
    none(
        access.iter().chain(guards).find(|g| !g.error.args.is_empty()).map(|g| g.error.error.span),
        "the data of a guard's error",
    )?;
    // How long a task may take, and what happens then, is of the kernel; `ir` refuses `@retry` on a rule.
    let task = *kind == ir::RuleKind::Task;
    none(retry.first().filter(|_| !task).map(|r| r.span), "`@retry`")?;
    if task { none(budget.no_alloc, "`@alloc`") } else { cost(budget) }
}

pub(super) fn handler(h: &ir::Handler) -> R<()> {
    let ir::Handler { info, labels: _, ops, triggers, pretend: _ } = h;
    declaration(info)?;
    none((!triggers.is_empty()).then_some(info.name_span), "a trigger inside a handler")?;
    if is_of_the_engine(h) {
        return Ok(());
    }
    for op in ops {
        let ir::HandlerOp { name: _, kind: _, generics, params, result: _, uses: _, fails, open, native, span } = op;
        none(generics.first().map(|g| g.span), "generic parameters")?;
        params.iter().try_for_each(|x| self::params(x))?;
        none(fails.as_ref().map(|_| *span), "an operation that can be lost")?;
        none(open.then_some(*span), "an operation that takes any argument")?;
        none(native.map(|_| *span), "an operation of the toolchain")?;
    }
    Ok(())
}

pub(super) fn pretend(p: &ir::Pretend) -> R<()> {
    let ir::Pretend { info, handler: _, config, state, arms: _ } = p;
    declaration(info)?;
    none(config.iter().chain(state).find(|s| !s.labels.is_empty()).map(|s| s.span), "a label")
}

fn header(info: &ir::DeclInfo, params: &[ir::Param], result_own: bool) -> R<()> {
    declaration(info)?;
    self::params(params)?;
    none(result_own.then_some(info.name_span), "a result that is owned")
}

/// What stands on a declaration of any kind. `ir` takes `@assume` on a task only, where it is a reason and no more.
pub(super) fn declaration(info: &ir::DeclInfo) -> R<()> {
    none(info.place.as_ref().map(|p| p.span), "`@place`")?;
    none(other(&info.labels).then_some(info.name_span), "a label")
}

/// Whether one of them is neither `@pii` nor `@secret`.
fn other(labels: &[ir::Label]) -> bool {
    labels.iter().any(|l| !matches!(l, ir::Label::Pii | ir::Label::Secret))
}

pub(super) fn params(params: &[ir::Param]) -> R<()> {
    let placed = params.iter().find(|p| p.mode != ir::Mode::Val);
    none(placed.map(|p| p.span), "a parameter that is `own`, `ref` or `mut`")?;
    none(params.iter().find(|p| other(&p.labels)).map(|p| p.span), "a label")
}

pub(super) fn state(d: &ir::StateDecl) -> R<()> {
    none(d.access.first().map(|g| g.span), "`@access`")
}

pub(super) fn fields(fields: &[ir::Field]) -> R<()> {
    none(fields.iter().find(|f| other(&f.labels)).map(|f| f.span), "a label")
}

fn contracts(pre: &[ir::Contract], post: &[ir::Contract]) -> R<()> {
    none(pre.first().map(|c| c.span), "`@pre`")?;
    none(post.first().map(|c| c.span), "`@post`")
}

fn cost(b: &ir::Budget) -> R<()> {
    none(b.within.as_ref().map(|w| w.span), "`@within`")?;
    none(b.no_alloc, "`@alloc`")
}
