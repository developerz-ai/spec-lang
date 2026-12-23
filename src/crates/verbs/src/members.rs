//! What a word behind a `.` means where only a type tells: the state in `w.tasks`, the field in `t.title`, the
//! parameter in `s.event.no`. Then the names given at a call, `add("milk", tags: Set())`, which no table keeps.

use spec_lang_diag::Diag;
use spec_lang_ir::visit::{
    claims_in, exprs_of, types_of, walk_block, walk_expr, walk_stmts_in_block, walk_stmts_in_expr,
};
use spec_lang_ir::{DeclRef, Expansion, Expr, ExprKind, NameTarget, NameUse, Place, Program, Stmt, StmtKind, TypeId};
use spec_lang_syntax::lexer::lex_from;
use spec_lang_syntax::token::{Punct, Token, TokenKind};
use spec_lang_syntax::{FileId, Span, ast};
use spec_lang_types::{Member, Type, Typed, infer, infer_and_settle};

/// Add to [`Program::names`] each state read from a world of a trace, and each member of a declared type. A rename then
/// reaches it, and a hash knows it by its declaration. What is wrong with the types of the program comes with them: one
/// that is ill-typed has none of these names, and its hashes hold these words as written.
pub(crate) fn name_states(p: &mut Program) -> (Typed, Vec<Diag>) {
    let (typed, errors) = infer_and_settle(p);
    if !errors.is_empty() {
        return (typed, errors);
    }
    let mut found = Vec::new();
    for e in expressions(p) {
        if let Some(Member::WorldState(state)) = typed.member(e) {
            let name = &p.state(*state).info.name;
            let span = last_word(e.span, name);
            // `s.this` in the template of a kind means another state in each use.
            if p.snippet(span) == name {
                let state = DeclRef::State(*state);
                // The word of a use of a kind means its type, also where it is the state.
                let of = p.expansion(state).and_then(Expansion::decl).unwrap_or(state);
                // `s.Orders.kept`: the use, and its parts behind the dots.
                let (mut lo, mut role) = (span.lo, String::new());
                for (i, word) in name.split('.').enumerate() {
                    let hi = lo + u32::try_from(word.len()).unwrap_or(0);
                    role = if i < 2 { word.to_string() } else { format!("{role}.{word}") };
                    let to = if i == 0 { Some(of) } else { p.role(of, &role) };
                    let use_of = |to| NameUse { span: Span { lo, hi, ..span }, to: NameTarget::Decl(to) };
                    found.extend(to.map(use_of));
                    lo = hi + 1;
                }
            }
        }
    }
    p.names.extend(found);
    p.names.sort_by_key(|n| (n.span.file, n.span.lo));
    p.names.dedup_by_key(|n| (n.span.file, n.span.lo));
    (typed, errors)
}

/// Every expression of the program's own declarations, those of their claims included.
pub(crate) fn expressions(p: &Program) -> Vec<&Expr> {
    p.own().flat_map(|d| expressions_of(p, d)).collect()
}

/// Every expression of one declaration, those of its claims included.
pub(crate) fn expressions_of(p: &Program, d: DeclRef) -> Vec<&Expr> {
    let mut out = Vec::new();
    let mut claims = Vec::new();
    types_of(p, d).into_iter().for_each(|t| claims_in(t, &mut claims));
    let roots = exprs_of(p, d).into_iter().chain(claims.into_iter().map(|c| &p.claim(c).expr));
    roots.for_each(|e| walk_expr(p, e, &mut |x| out.push(x)));
    if let DeclRef::Test(t) = d {
        walk_block(p, &p.test(t).body, &mut |x| out.push(x));
    }
    out
}

/// Every statement of one declaration.
pub(crate) fn statements_of(p: &Program, d: DeclRef) -> Vec<&Stmt> {
    let mut out = Vec::new();
    exprs_of(p, d).into_iter().for_each(|e| walk_stmts_in_expr(p, e, &mut |s| out.push(s)));
    if let DeclRef::Test(t) = d {
        walk_stmts_in_block(p, &p.test(t).body, &mut |s| out.push(s));
    }
    out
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
    let (typed, errors) = infer(p);
    if let Some(first) = errors.first() {
        return Err(format!(
            "only the types of the program tell which `{name}` is meant, and it has none: {}",
            first.message
        ));
    }
    let mut out: Vec<Span> =
        p.names.iter().filter(|n| slot.is_filled_by(n.to)).filter_map(|n| given(p, n.span, name)).collect();
    if let Slot::Param(d, _) = slot {
        out.extend(in_rows(p, d).filter(|word| p.snippet(*word) == name));
    }
    let mut shared = None;
    for e in expressions(p) {
        match typed.member(e) {
            Some(Member::Field { ty, index }) if slot == Slot::Field(*ty, *index) => out.push(last_word(e.span, name)),
            Some(Member::VariantField { ty, by_tag }) => {
                let tags = (0..).zip(by_tag).filter_map(|(tag, i)| Some(Slot::VariantField(*ty, tag, (*i)?)));
                serve(slot, tags.collect(), last_word(e.span, name), &mut out, &mut shared);
            }
            Some(Member::EventArg { by_rule }) => {
                let rules = by_rule.iter().filter_map(|(r, i)| Some(Slot::Param(DeclRef::Rule(*r), (*i)?)));
                serve(slot, rules.collect(), last_word(e.span, name), &mut out, &mut shared);
            }
            _ => {}
        }
        // `t.with(title: x)`: the brackets behind the word `with`.
        if let ExprKind::With { recv, fields } = &e.kind
            && let (Some(Type::Named(ty, _)), Slot::Field(of, _)) = (typed.ty(recv), slot)
            && *ty == of
            && fields.iter().any(|(field, _)| field == name)
        {
            let with = lex(p, recv.span.file, recv.span.hi).find(|t| p.snippet(t.span) == "with");
            out.extend(with.and_then(|t| given(p, t.span, name)));
        }
    }
    written(p, &typed, slot, &mut out);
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

/// The words of the places that are written, `title` in `tasks[no].title = x;`, or lent, `mut tasks[no].title`.
fn written(p: &Program, typed: &Typed, slot: Slot, out: &mut Vec<Span>) {
    let mut look = |place: &Place| {
        let fields = typed.fields(place).iter().map(|(ty, index)| slot == Slot::Field(*ty, *index));
        let words = members(lex(p, place.span.file, place.span.lo));
        out.extend(fields.zip(words).filter(|(is_it, _)| *is_it).map(|(_, word)| word));
    };
    let mut places = Vec::new();
    for s in p.own().flat_map(|d| statements_of(p, d)) {
        if let StmtKind::Assign { place, .. } | StmtKind::Mutate { place, .. } = &s.kind {
            places.push(place.clone());
        }
    }
    let mut expr = |e: &Expr| {
        if let ExprKind::Borrow { place, .. } = &e.kind {
            places.push(place.clone());
        }
    };
    for d in p.own() {
        exprs_of(p, d).into_iter().for_each(|e| walk_expr(p, e, &mut expr));
        if let DeclRef::Test(t) = d {
            walk_block(p, &p.test(t).body, &mut expr);
        }
    }
    places.iter().for_each(&mut look);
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
