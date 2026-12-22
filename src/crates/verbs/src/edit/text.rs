//! Reading the text an edit brings, before it is put anywhere: an error in it is reported where the author wrote it.

use super::part::Kind;
use spec_lang_syntax::{
    Diagnostic, FileId, ast, parse_all, parse_args, parse_arms, parse_body, parse_notes, parse_params, parse_stmts,
};

/// What a text that names no place can be.
#[derive(Debug)]
pub(crate) enum Text {
    /// `use` items and declarations.
    Decls(ast::File),
    Notes(Vec<ast::Note>),
    Stmts,
}

/// What `src` is: the first of these it reads as. When it is none, the errors of the one it comes nearest to.
pub(crate) fn read(file: FileId, src: &str) -> Result<Text, Vec<Diagnostic>> {
    let (tree, errors) = parse_all(file, src);
    // `let x = 1;` has the form of a declaration, and is none.
    let binds = |d: &ast::Decl| matches!(d.kind.dotted().as_str(), "let" | "var");
    if errors.is_empty() && !tree.decls.iter().any(binds) && !(tree.decls.is_empty() && tree.uses.is_empty()) {
        return Ok(Text::Decls(tree));
    }
    let far = |e: &Diagnostic| e.span.lo;
    let (notes, stmts) = (parse_notes(file, src), parse_stmts(file, src));
    let other = match (notes, stmts) {
        (Ok(notes), _) if !notes.is_empty() => return Ok(Text::Notes(notes)),
        (_, Ok(stmts)) if !stmts.is_empty() => return Ok(Text::Stmts),
        // White space and comments.
        (Ok(_), _) | (_, Ok(_)) => return Err(vec![nothing(file)]),
        (Err(a), Err(b)) => {
            if far(&a) > far(&b) {
                a
            } else {
                b
            }
        }
    };
    Err(if errors.first().is_some_and(|e| far(e) >= far(&other)) { errors } else { vec![other] })
}

/// `src` as something that can stand where a part of this kind does: one or several of them.
pub(crate) fn part(kind: Kind, file: FileId, src: &str) -> Result<String, Vec<Diagnostic>> {
    let count = match kind {
        Kind::Note => parse_notes(file, src).map(|x| x.len()),
        Kind::Arg => parse_args(file, src).map(|x| x.len()),
        Kind::Param => parse_params(file, src).map(|x| x.len()),
        Kind::Stmt => parse_stmts(file, src).map(|x| x.len()),
        Kind::Arm => parse_arms(file, src).map(|x| x.len()),
        Kind::Body => {
            // The `;` belongs to the declaration as much as to its value: a body without it says the same.
            let closed = format!("{}\n;", src.trim_end());
            return match parse_body(file, src) {
                Ok(_) => Ok(src.trim().to_string()),
                Err(_) if parse_body(file, &closed).is_ok() => Ok(closed),
                Err(e) => Err(vec![e]),
            };
        }
    };
    match count {
        Ok(0) => Err(vec![nothing(file)]),
        Ok(_) => Ok(src.trim().to_string()),
        Err(e) => Err(vec![e]),
    }
}

fn nothing(file: FileId) -> Diagnostic {
    Diagnostic::parse(spec_lang_syntax::Span::new(file, 0, 0), "expected something to put there, found nothing")
}
