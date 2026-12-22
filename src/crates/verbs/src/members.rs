//! What a word behind a `.` means where only a type tells: the state in `w.tasks`, the field in `t.title`, the
//! parameter in `s.event.no`. The lowering that types a program for the printers knows, so it is asked. Then the
//! names given at a call, `add("milk", tags: Set())`, which no table keeps.

use spec_lang_ir::{DeclRef, NameTarget, NameUse, Program, TypeId};
use spec_lang_lir::node::{ExprKind, PlaceStep, StmtKind};
use spec_lang_lir::walk::{Piece, program_exprs, stmts};
use spec_lang_lir::{Body, Lir, lower_unchecked};
use spec_lang_syntax::lexer::lex_from;
use spec_lang_syntax::token::{Punct, Token, TokenKind};
use spec_lang_syntax::{FileId, Span, ast};

/// Add to [`Program::names`] each state read from a world of a trace. A rename then reaches it, and a hash knows it
/// by its declaration. False for a program that does not lower: it has none of them, and its hashes hold these words
/// as written.
pub(crate) fn name_states(p: &mut Program) -> bool {
    let Ok(lir) = lower_unchecked(p) else { return false };
    let mut found = Vec::new();
    program_exprs(&lir, &mut |e| {
        if let ExprKind::WorldState { state, .. } = &e.kind {
            let name = &p.state(*state).info.name;
            found.push(NameUse { span: last_word(e.span, name), to: NameTarget::Decl(DeclRef::State(*state)) });
        }
    });
    p.names.extend(found);
    p.names.sort_by_key(|n| (n.span.file, n.span.lo));
    p.names.dedup_by_key(|n| (n.span.file, n.span.lo));
    true
}

/// A parameter, or a field: a value that is given by name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    /// Of a `fn`, a rule or a test.
    Param(DeclRef, u32),
    /// Of a record.
    Field(TypeId, u32),
    /// Of the variant with this tag.
    VariantField(TypeId, u32, u32),
}

/// Every word but the declaring one that calls `slot` by `name`: at calls, in constructors and patterns, on values and
/// in the places that statements write. The error names a word that serves another slot too.
pub(crate) fn words_for(p: &Program, slot: Slot, name: &str) -> Result<Vec<Span>, String> {
    let lir = lower_unchecked(p).map_err(|errors| {
        let first = errors.first().map(|e| e.message.clone()).unwrap_or_default();
        format!("only the types of the program tell which `{name}` is meant, and it has none: {first}")
    })?;
    let mut out: Vec<Span> =
        p.names.iter().filter(|n| slot.is_filled_by(n.to)).filter_map(|n| given(p, n.span, name)).collect();
    if let Slot::Param(d, _) = slot {
        out.extend(in_rows(p, d).filter(|word| p.snippet(*word) == name));
    }
    let mut shared = None;
    program_exprs(&lir, &mut |e| match &e.kind {
        ExprKind::Field { ty, index, .. } if slot == Slot::Field(*ty, *index) => out.push(last_word(e.span, name)),
        ExprKind::With { recv, ty, changes } => {
            let has = |(index, _): &(u32, _)| slot == Slot::Field(*ty, *index);
            // `t.with(title: x)`: the brackets behind the word `with`.
            let with = lex(p, recv.span.file, recv.span.hi).find(|t| p.snippet(t.span) == "with");
            if changes.iter().any(has) {
                out.extend(with.and_then(|t| given(p, t.span, name)));
            }
        }
        ExprKind::VariantField { ty, by_tag, .. } => {
            let tags = (0..).zip(by_tag).filter_map(|(tag, i)| Some(Slot::VariantField(*ty, tag, (*i)?)));
            serve(slot, tags.collect(), last_word(e.span, name), &mut out, &mut shared);
        }
        ExprKind::EventArg { by_rule, .. } => {
            let rules = by_rule.iter().filter_map(|(r, i)| Some(Slot::Param(DeclRef::Rule(*r), (*i)?)));
            serve(slot, rules.collect(), last_word(e.span, name), &mut out, &mut shared);
        }
        _ => {}
    });
    written(p, &lir, slot, &mut out);
    out.sort_by_key(|s| (s.file, s.lo));
    out.dedup();
    match shared {
        Some(at) => Err(format!("`{name}` at {} also names that of another", p.location(at))),
        None => Ok(out),
    }
}

/// One word that reads a slot of whichever variant or rule it meets.
fn serve(slot: Slot, slots: Vec<Slot>, word: Span, out: &mut Vec<Span>, shared: &mut Option<Span>) {
    match slots.as_slice() {
        [one] if *one == slot => out.push(word),
        many if many.contains(&slot) => *shared = Some(word),
        _ => {}
    }
}

impl Slot {
    /// Whether a word that means this, with brackets behind it, gives the slot its value.
    fn is_filled_by(self, to: NameTarget) -> bool {
        match self {
            Slot::Param(d, _) => to == NameTarget::Decl(d),
            Slot::Field(t, _) => to == NameTarget::Decl(DeclRef::Type(t)),
            Slot::VariantField(t, tag, _) => to == NameTarget::Variant(t, tag),
        }
    }
}

/// The names given in the `@cases` rows of `d`: `(no: 1) -> true`.
fn in_rows(p: &Program, d: DeclRef) -> impl Iterator<Item = Span> {
    let notes = p.ast_of(d).into_iter().flat_map(|tree| &tree.notes).filter(|n| n.path.dotted() == "cases");
    let inputs = notes.flat_map(|n| n.args.iter().flatten()).filter_map(|row| match &row.value.kind {
        ast::ExprKind::Arrow(input, _) => match &input.kind {
            ast::ExprKind::Group { args, .. } => Some(args),
            _ => None,
        },
        _ => None,
    });
    inputs.flatten().filter_map(|arg| arg.name.as_ref().map(|n| n.span))
}

/// The words of the places that statements write: `title` in `tasks[no].title = x;`.
fn written(p: &Program, lir: &Lir, slot: Slot, out: &mut Vec<Span>) {
    let mut look = |piece: Piece<'_>| {
        stmts(piece, &mut |s| {
            let (StmtKind::Assign { place, .. } | StmtKind::Mutate { place, .. }) = &s.kind else { return };
            let fields = place.path.iter().filter_map(|step| match step {
                PlaceStep::Field { ty, index } => Some(slot == Slot::Field(*ty, *index)),
                PlaceStep::MapKey(_) | PlaceStep::ListIndex(_) | PlaceStep::ArrayIndex(_) => None,
            });
            let words = members(lex(p, s.span.file, s.span.lo));
            out.extend(fields.zip(words).filter(|(is_it, _)| *is_it).map(|(_, word)| word));
        });
    };
    let bodies = lir.fns.iter().map(|f| &f.body).chain(lir.rules.iter().map(|r| &r.body));
    for body in bodies {
        if let Body::Expr(e) = body {
            look(e.into());
        }
    }
    lir.tests.iter().for_each(|t| look((&t.body).into()));
    lir.laws.iter().for_each(|l| look((&l.body).into()));
}

/// `tasks` in `w.tasks`.
fn last_word(e: Span, name: &str) -> Span {
    Span { lo: e.hi - u32::try_from(name.len()).unwrap_or(0), ..e }
}

fn lex(p: &Program, file: FileId, from: u32) -> impl Iterator<Item = Token> {
    let text = p.sources.get(file).map_or("", |f| f.text.as_str());
    lex_from(file, text, from as usize).into_iter()
}

/// How a token changes how many brackets are open.
fn opens(kind: TokenKind) -> i32 {
    match kind {
        TokenKind::Punct(Punct::LParen | Punct::LBracket | Punct::LBrace) => 1,
        TokenKind::Punct(Punct::RParen | Punct::RBracket | Punct::RBrace) => -1,
        _ => 0,
    }
}

/// The word `name` before a `:` in the brackets right behind `word`.
pub(crate) fn given(p: &Program, word: Span, name: &str) -> Option<Span> {
    let mut toks = lex(p, word.file, word.hi).peekable();
    toks.next_if(|t| t.kind == TokenKind::Punct(Punct::LParen))?;
    let mut depth = 1;
    while let Some(t) = toks.next() {
        depth += opens(t.kind);
        if depth == 0 || t.kind == TokenKind::Eof {
            return None;
        }
        let named = depth == 1 && t.kind == TokenKind::Word && p.snippet(t.span) == name;
        if named && toks.peek().is_some_and(|next| next.kind == TokenKind::Punct(Punct::Colon)) {
            return Some(t.span);
        }
    }
    None
}

/// The words behind a `.` in the place a statement starts with, outside its brackets.
fn members(toks: impl Iterator<Item = Token>) -> impl Iterator<Item = Span> {
    let (mut depth, mut dot) = (0, false);
    toks.filter_map(move |t| {
        let is_member = dot && depth == 0 && t.kind == TokenKind::Word;
        depth += opens(t.kind);
        dot = t.kind == TokenKind::Punct(Punct::Dot);
        is_member.then_some(t.span)
    })
}
