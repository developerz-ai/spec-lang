//! A member that its type does not have, and that a library has as a function: `t.ends_with(x)` is `text.ends_with(t, x)`
//! with `use text;`. The libraries are read, so none is known here by its name.

use crate::{Overlay, Project, Stopped};
use spec_lang_diag::{Diag, Edit, member_elsewhere};
use spec_lang_ir::visit::{exprs_of, walk_expr};
use spec_lang_ir::{ExprKind, LibPath, Program};
use spec_lang_syntax::ast::{Decl, File};
use spec_lang_syntax::{FileId, Span, parse_all};
use spec_lang_types::{Typed, infer};

/// `x.word(args)`, where the type of `x` has no such member.
struct Asked {
    word: String,
    whole: Span,
    /// The type of `x`, and `x` with the arguments as they are written.
    of: String,
    given: Vec<String>,
}

/// Give each such word that a library has the call of it.
pub(super) fn advise(project: &Project, edits: &Overlay, stopped: &mut Stopped) {
    let Stopped::Checking { loaded, errors } = stopped else { return };
    let p = &loaded.program;
    let mut typed = None;
    for error in errors.iter_mut().filter(|d| d.code == "E-TYPE-MISMATCH" && d.edits.is_empty()) {
        let Some(asked) = asked(p, typed.get_or_insert_with(|| infer(p).0), error) else { continue };
        let Some((library, call)) = found(project.libraries(), &asked) else { continue };
        let Some(brought) = brought(p, asked.whole.file, &library) else { continue };
        let mend: Vec<Edit> = brought.into_iter().chain([Edit { span: asked.whole, text: call }]).collect();
        if is_gone(project, edits, p, error, &mend) {
            error.notes = vec![format!("the library {library} has it, as a function of the value")];
            error.edits = mend;
        }
    }
}

fn asked(p: &Program, typed: &Typed, error: &Diag) -> Option<Asked> {
    let (word, decl) = (error.span?, error.decl.as_ref()?);
    let decl = p.own().find(|d| p.qualified(p.info(*d)) == *decl)?;
    let mut found = None;
    for e in exprs_of(p, decl) {
        walk_expr(p, e, &mut |e| {
            let (recv, name, args) = match &e.kind {
                ExprKind::Method { recv, name, args, .. } => (recv, name, args.as_slice()),
                ExprKind::Prop { recv, name } => (recv, name, &[][..]),
                _ => return,
            };
            let is_it = word.file == e.span.file && recv.span.hi < word.lo && word.hi <= e.span.hi;
            if !is_it || *name != p.snippet(word) {
                return;
            }
            let Some(of) = typed.ty(recv).map(|t| t.text(p)) else { return };
            let given = std::iter::once(recv.span).chain(args.iter().map(|a| a.span));
            let given = given.map(|at| p.snippet(at).to_string()).collect();
            found = Some(Asked { word: name.to_string(), whole: e.span, of, given });
        });
    }
    found
}

/// The library that has a function of that name for a value of that type, and the call.
fn found(libs: &LibPath, asked: &Asked) -> Option<(String, String)> {
    let names = [Some(snake(&asked.word)), member_elsewhere(&asked.word).map(str::to_string)];
    libs.names().into_iter().find_map(|library| {
        let text = libs.text_of(&library, "contract.slg")?;
        let (tree, _) = parse_all(FileId(0), &text);
        let name = names.iter().flatten().find(|name| has(&tree, &text, name, asked))?;
        let call = format!("{library}.{name}({})", asked.given.join(", "));
        Some((library, call))
    })
}

fn has(tree: &File, text: &str, name: &str, asked: &Asked) -> bool {
    let takes = |d: &Decl| {
        let first = d.params.iter().flatten().next().and_then(|p| p.ty.as_ref());
        first.and_then(|ty| text.get(ty.span.lo as usize..ty.span.hi as usize)) == Some(asked.of.as_str())
    };
    tree.decls.iter().any(|d| d.is_pub && d.kind.dotted() == "fn" && d.name.name == name && takes(d))
}

/// The line that brings `library` to a file, where it is not there; `None` where the file has nothing to put it before.
fn brought(p: &Program, file: FileId, library: &str) -> Option<Option<Edit>> {
    let (tree, _) = parse_all(file, &p.sources.get(file)?.text);
    if tree.uses.iter().any(|u| u.path.dotted() == library) {
        return Some(None);
    }
    let first = tree.uses.first().map(|u| u.span.lo).or(tree.decls.first().map(|d| d.span.lo))?;
    let text = if tree.uses.is_empty() { format!("use {library};\n\n") } else { format!("use {library};\n") };
    Some(Some(Edit { span: Span::new(file, first, first), text }))
}

/// Whether the program with `mend` has this error less.
fn is_gone(project: &Project, edits: &Overlay, p: &Program, error: &Diag, mend: &[Edit]) -> bool {
    let mended = || {
        let file = p.sources.get(mend.first()?.span.file)?;
        let mut text = file.text.to_string();
        for e in mend.iter().rev() {
            text.replace_range(e.span.lo as usize..e.span.hi as usize, &e.text);
        }
        let mut changed = edits.clone();
        changed.insert(project.path_of(&file.path)?, Some(text));
        Some(project.check(&changed))
    };
    let same = |errors: &[Diag]| errors.iter().filter(|d| d.code == error.code && d.message == error.message).count();
    match (mended(), project.check(edits)) {
        (Some(Ok(_)), _) => true,
        (Some(Err(after @ Stopped::Checking { .. })), Err(before)) => same(after.errors()) < same(before.errors()),
        _ => false,
    }
}

/// `endsWith` as this language writes it.
fn snake(word: &str) -> String {
    word.chars().fold(String::new(), |mut out, c| {
        if c.is_uppercase() && !out.is_empty() {
            out.push('_');
        }
        out.extend(c.to_lowercase());
        out
    })
}
