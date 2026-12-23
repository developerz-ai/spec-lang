//! What a declaration says that the LIR does not carry: refused where it is written, never dropped. Each function
//! takes a declaration of the IR apart, so a field added there does not compile here until somebody says what the LIR
//! does with it. A form inside a body is refused by the arm that meets it.

use super::R;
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
            | ir::DeclRef::Test(_)
            | ir::DeclRef::Law(_)
            | ir::DeclRef::App(_)
            | ir::DeclRef::Handler(_)
            | ir::DeclRef::Pretend(_) => {}
            // It is data on the declarations that carry it.
            ir::DeclRef::Note(_) => continue,
            // Each use of it is among the declarations.
            ir::DeclRef::Kind(_) => continue,
            ir::DeclRef::Event(_) | ir::DeclRef::Flow(_) | ir::DeclRef::Device(_) => {
                let form = format!("kind `{}`", prog.kind_of(d));
                out.push(Diag::unsupported(info.name_span, form).with_decl(prog.qualified(info)));
            }
        }
        // A program's own say nothing to a runtime; one of a library does, and no printer hands it on.
        let told = info.words.iter().find(|w| prog.is_word(ir::DeclRef::Note(w.note)));
        out.extend(told.map(|w| Diag::unsupported(w.span, "a note of a library").with_decl(prog.qualified(info))));
        out.extend(names(prog, d));
    }
    let words = prog.modules.iter().skip(1).filter(|m| m.library.is_some()).map(|m| &m.words);
    for w in words {
        let handlers = w.handlers.iter().map(|h| ir::DeclRef::Handler(*h));
        handlers.chain(w.pretends.iter().map(|h| ir::DeclRef::Pretend(*h))).for_each(|d| out.extend(names(prog, d)));
    }
    out
}

/// What `d` names that no table of the LIR has: a type without a form there, a type or a function that a library
/// declares beside its words.
fn names(prog: &ir::Program, d: ir::DeclRef) -> Vec<Diag> {
    let info = prog.info(d);
    let types =
        ir::visit::types_of(prog, d).into_iter().filter_map(|t| ty(prog, t)).map(|t| no_type(prog, info.name_span, t));
    let beside = ir::refs::refs_of(prog, d).into_iter().filter_map(|r| match r.to {
        ir::refs::Target::Decl(to @ (ir::DeclRef::Type(_) | ir::DeclRef::Fn(_))) if prog.is_word(to) => {
            Some(prog.info(to))
        }
        _ => None,
    });
    let beside = beside.map(|to| Diag::unsupported(info.name_span, format!("`{}` of a vocabulary", to.name)));
    types.chain(beside).map(|e| e.with_decl(prog.qualified(info))).collect()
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
        | Ty::Float
        | Ty::Word(_)
        | Ty::Decimal(_)
        | Ty::Qty(..)
        | Ty::Range(_)
        | Ty::Option(_)
        | Ty::List(_)
        | Ty::Set(_)
        | Ty::Map(..)
        | Ty::Tuple(_)
        | Ty::Param(_)
        | Ty::Func(..)
        | Ty::Where(..)
        | Ty::Trace(_) => true,
        Ty::Named(_, args) => !args.iter().filter_map(ir::TyArg::ty).any(|t| is_claimed(prog, t)),
        Ty::Bytes
        | Ty::Regex
        | Ty::Url
        | Ty::Date
        | Ty::Token
        | Ty::Data
        | Ty::Id(_)
        | Ty::RangeOf(_)
        | Ty::Len(..)
        | Ty::Replicated(..)
        | Ty::Atomic(_)
        | Ty::Array(..) => false,
    };
    if taken { t.inside().into_iter().find_map(|t| ty(prog, t)) } else { Some(t) }
}

/// Nothing written, or the first of what is.
fn none(written: Option<Span>, form: &str) -> R<()> {
    written.map_or(Ok(()), |span| Err(Diag::unsupported(span, form)))
}

pub(super) fn func(d: &ir::FnDecl) -> R<()> {
    let ir::FnDecl {
        info,
        generics: _,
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
        // `ir` gives no rule any.
        generics: _,
        params,
        result: _,
        result_own,
        access,
        idempotent,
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
        entry_moves,
    } = d;
    none((*kind == ir::RuleKind::Task).then_some(info.name_span), "kind `task`")?;
    header(info, params, *result_own)?;
    contracts(pre, post)?;
    none(
        access.iter().chain(guards).find(|g| !g.error.args.is_empty()).map(|g| g.error.error.span),
        "the data of a guard's error",
    )?;
    none(idempotent.as_ref().map(|e| e.span), "`@idempotent`")?;
    none(retry.first().map(|r| r.span), "`@retry`")?;
    none(entry_moves.first().map(|m| m.place.span), "a move of a `flow`")?;
    cost(budget)
}

pub(super) fn handler(h: &ir::Handler) -> R<()> {
    let ir::Handler { info, labels: _, ops, triggers, pretend: _ } = h;
    declaration(info)?;
    none((!triggers.is_empty()).then_some(info.name_span), "a trigger inside a handler")?;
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

/// What stands on a declaration of any kind.
pub(super) fn declaration(info: &ir::DeclInfo) -> R<()> {
    none(info.assume.as_ref().map(|a| a.span), "`@assume`")?;
    none(info.place.as_ref().map(|p| p.span), "`@place`")?;
    none((!info.labels.is_empty()).then_some(info.name_span), "a label")
}

pub(super) fn params(params: &[ir::Param]) -> R<()> {
    let placed = params.iter().find(|p| p.mode != ir::Mode::Val);
    none(placed.map(|p| p.span), "a parameter that is `own`, `ref` or `mut`")?;
    none(params.iter().find(|p| !p.labels.is_empty()).map(|p| p.span), "a label")
}

pub(super) fn state(d: &ir::StateDecl) -> R<()> {
    none(d.access.first().map(|g| g.span), "`@access`")
}

pub(super) fn fields(fields: &[ir::Field]) -> R<()> {
    none(fields.iter().find(|f| !f.labels.is_empty()).map(|f| f.span), "a label")
}

fn contracts(pre: &[ir::Contract], post: &[ir::Contract]) -> R<()> {
    none(pre.first().map(|c| c.span), "`@pre`")?;
    none(post.first().map(|c| c.span), "`@post`")
}

fn cost(b: &ir::Budget) -> R<()> {
    none(b.within.as_ref().map(|w| w.span), "`@within`")?;
    none(b.no_alloc, "`@alloc`")
}
