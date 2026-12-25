//! What stands in the parentheses of a note. Nothing else reads its form: how many arguments there are, their names,
//! the text of a literal. For a note of the language its row says what it takes ([`Takes`]), for any other its
//! declaration ([`NoteSig`]). A wrong use is `E-NOTE-ARG` at the argument that is wrong.

use crate::error::IrError;
use crate::expand::CORE_KINDS;
use crate::expr::{Expr, ExprKind};
use crate::ids::{ModuleId, NoteId, next_id};
use crate::lower::Lowerer;
use crate::lower::cx::{BodyKind, Cx, R};
use crate::lower::expr::call::{slots_of, written};
use crate::lower::expr::parse_int;
use crate::lower::names::nearest;
use crate::lower::text::{Piece, note_literal};
use crate::names::NameTarget;
use crate::num::{Num, Suffix};
use crate::program::{NoteArg, NoteParam, NoteTy, NoteUse, NoteValue, NoteVariant, forms};
use crate::ty::Ty;
use spec_lang_syntax::ast::{self, ExprKind as AK, UnOp as AU};
use spec_lang_syntax::{SourceMap, Span};

/// What a note of the language takes.
#[derive(Clone, Copy, Debug)]
pub(super) enum Takes {
    Nothing,
    /// One text in quotes.
    Text,
    /// One name, called so in messages.
    Word(&'static str),
    /// Clauses of this form, one or more, none with a name.
    Clauses(&'static str),
    /// The same, and `()` says that there is none: `@uses()`.
    AnyClauses(&'static str),
    /// One argument without a name, called so in messages, where there is a `first`; then any of `named`.
    Args {
        first: Option<&'static str>,
        named: &'static [&'static str],
    },
}

impl Takes {
    /// Whether more of the same go between the parentheses.
    pub(super) fn is_list(self) -> bool {
        matches!(self, Takes::Clauses(_) | Takes::AnyClauses(_))
    }

    /// One argument, read by the note.
    pub(super) const fn one(what: &'static str) -> Takes {
        Takes::Args { first: Some(what), named: &[] }
    }
}

fn wrong(span: Span, what: impl Into<String>) -> IrError {
    IrError::error("E-NOTE-ARG", span, what)
}

impl Takes {
    /// `@guard(condition else Error, ..)`.
    pub(super) fn form(self, name: &str) -> String {
        match self {
            Takes::Nothing => format!("@{name}"),
            Takes::Text => format!("@{name}(\"...\")"),
            Takes::Word(word) => format!("@{name}({word})"),
            Takes::Clauses(clause) | Takes::AnyClauses(clause) => format!("@{name}({clause}, ..)"),
            Takes::Args { first, named } => {
                let named = named.iter().map(|p| format!("{p}: .."));
                format!(
                    "@{name}({})",
                    first.map(str::to_string).into_iter().chain(named).collect::<Vec<_>>().join(", ")
                )
            }
        }
    }

    /// The first way in which `n` does not have this form.
    pub(super) fn check(self, name: &str, n: &ast::Note, sources: &SourceMap) -> R<()> {
        self.fits(name, n, sources).map_err(|e| e.with_expected(self.form(name), sources.slice(n.span)))
    }

    fn fits(self, name: &str, n: &ast::Note, sources: &SourceMap) -> R<()> {
        let args = n.args.as_deref().unwrap_or(&[]);
        match self {
            Takes::Nothing => match args {
                [] => Ok(()),
                [a, ..] => Err(wrong(a.span, format!("`@{name}` takes no argument"))),
            },
            Takes::Text => match args {
                [ast::Arg { name: None, value: ast::Expr { kind: AK::Text(t), .. }, .. }] if t.prefix.is_none() => {
                    Ok(())
                }
                _ => Err(wrong(misfit(n, args), format!("`@{name}` takes one text"))),
            },
            Takes::Word(word) => match args {
                [ast::Arg { name: None, value, .. }] if dotted(value).is_some() => Ok(()),
                _ => Err(wrong(misfit(n, args), format!("`@{name}` takes {word}"))),
            },
            Takes::Clauses(_) | Takes::AnyClauses(_) => {
                if let Some((a, label)) = args.iter().find_map(|a| Some((a, a.name.as_ref()?))) {
                    let what = format!("`{}:` names nothing here: a clause of `@{name}` has no name", label.name);
                    return Err(wrong(label.span, what).with_edit(a.span, sources.slice(a.value.span)));
                }
                let says_none = matches!(self, Takes::AnyClauses(_)) && n.args.is_some();
                if args.is_empty() && !says_none {
                    return Err(wrong(n.span, format!("`@{name}` without an argument says nothing")));
                }
                Ok(())
            }
            Takes::Args { first, named } => {
                let mut seen: Vec<&str> = Vec::new();
                for (i, a) in args.iter().enumerate() {
                    match (&a.name, first) {
                        (None, Some(_)) if i == 0 => {}
                        (Some(label), Some(first)) if i == 0 => {
                            return Err(wrong(label.span, format!("`@{name}` starts with {first}, without a name")));
                        }
                        (None, _) => return Err(wrong(a.span, format!("`@{name}` does not take this argument"))),
                        (Some(label), _) if !named.contains(&label.name.as_str()) => {
                            return Err(wrong(label.span, format!("`@{name}` has no `{}:`", label.name)));
                        }
                        (Some(label), _) if seen.contains(&label.name.as_str()) => {
                            return Err(wrong(a.span, format!("`{}:` is given twice", label.name)));
                        }
                        (Some(label), _) => seen.push(&label.name),
                    }
                }
                match first {
                    Some(first) if args.is_empty() => Err(wrong(n.span, format!("`@{name}` needs {first}"))),
                    _ => Ok(()),
                }
            }
        }
    }
}

/// The argument that keeps a note from having the one it takes; the note, when it has none.
fn misfit(n: &ast::Note, args: &[ast::Arg]) -> Span {
    match args {
        [] => n.span,
        [one] => one.span,
        [_, second, ..] => second.span,
    }
}

/// An argument that does not fit a parameter list is one of a note.
fn of_a_note(e: IrError) -> IrError {
    IrError { code: "E-NOTE-ARG", ..e }
}

/// A name as written: `ruby`, `terraform.aws`.
pub(crate) fn dotted(e: &ast::Expr) -> Option<String> {
    match &e.kind {
        AK::Name(n) => Some(n.clone()),
        AK::Field(of, name) => Some(format!("{}.{}", dotted(of)?, name.name)),
        _ => None,
    }
}

/// Every note named `name`, in written order.
pub(crate) fn notes_named<'a>(notes: &'a [ast::Note], name: &str) -> impl Iterator<Item = &'a ast::Note> {
    notes.iter().filter(move |n| n.path.dotted() == name)
}

/// The clauses of every note named `name`, in written order.
pub(crate) fn clauses<'a>(notes: &'a [ast::Note], name: &str) -> impl Iterator<Item = &'a ast::Expr> {
    notes_named(notes, name).flat_map(|n| n.args.iter().flatten()).map(|a| &a.value)
}

/// The text of the note `name`, and where the note stands.
pub(super) fn text_of(notes: &[ast::Note], name: &str) -> R<Option<(String, Span)>> {
    let Some(n) = notes.iter().find(|n| n.path.dotted() == name) else { return Ok(None) };
    match clauses(std::slice::from_ref(n), name).next().map(|e| &e.kind) {
        Some(AK::Text(t)) => Ok(Some((note_literal(t)?, n.span))),
        _ => Ok(None),
    }
}

/// `1Hz` as `(1, Some("Hz"))`, `-5` as `(-5, None)`: a whole number, and the unit it is written with. A byte size has
/// none: `4KiB` is 4096, here as in an expression.
pub(crate) fn num_of(e: &ast::Expr) -> Option<(i128, Option<String>)> {
    match &e.kind {
        AK::Num(s) => {
            if let Ok(n) = Num::parse(s)
                && matches!(n.suffix, Suffix::None | Suffix::Bytes(_))
            {
                return n.whole().ok().map(|value| (value, None));
            }
            let digits = s.find(|c: char| !(c.is_ascii_digit() || c == '_')).unwrap_or(s.len());
            let (value, unit) = s.split_at(digits);
            let unit = unit.chars().all(char::is_alphabetic).then(|| unit.to_string())?;
            Some((parse_int(value)?, Some(unit)))
        }
        AK::Unary(AU::Neg, x) => num_of(x).map(|(v, u)| (-v, u)),
        _ => None,
    }
}

/// Where the arguments of a note are read: their names are of the module, those of an [`NoteTy::Expr`] also of the
/// declaration under the note.
#[derive(Clone, Copy)]
pub(crate) struct NoteScope<'a> {
    pub(crate) module: ModuleId,
    pub(crate) decl: Option<&'a ast::Decl>,
    /// Of a trigger: its texts are held against what comes from outside, `"/orders/{id}"`. A name in braces is a parameter
    /// of the declaration, which gets what stands there.
    pub(crate) is_matched: bool,
}

impl Lowerer {
    /// A use of `note`: each argument with its parameter, defaults where none is written.
    pub(crate) fn note_use(&mut self, at: NoteScope<'_>, note: NoteId, args: &[ast::Arg], span: Span) -> R<NoteUse> {
        let sig = self.prog.note(note).clone();
        let said = self.prog.snippet(span).to_string();
        let args = self.note_args(at, &sig.info.name, &sig.params, args, span);
        let args = args.map_err(|e| if e.expected.is_none() { e.with_expected(sig.form(), said) } else { e })?;
        let library = self.prog.declared_by(&sig.info).to_string();
        Ok(NoteUse { note, library, name: sig.info.name, args, span })
    }

    /// The arguments of `name(..)` by parameter: in order, then by name, as in a call. A last parameter that is a list
    /// takes every one that is left.
    fn note_args(
        &mut self,
        at: NoteScope<'_>,
        name: &str,
        params: &[NoteParam],
        args: &[ast::Arg],
        span: Span,
    ) -> R<Vec<NoteArg>> {
        let (single, list) = match params.split_last() {
            Some((NoteParam { ty: NoteTy::List(_), .. }, single)) => (single, params.last()),
            _ => (params, None),
        };
        let ordered = args.iter().take_while(|a| a.name.is_none()).count();
        let (args, left) = match list {
            Some(_) if ordered > single.len() => {
                let left: Vec<ast::Arg> = args[single.len()..ordered].to_vec();
                (args[..single.len()].iter().chain(&args[ordered..]).cloned().collect(), left)
            }
            _ => (args.to_vec(), Vec::new()),
        };
        let names: Vec<&str> = single.iter().map(|p| p.name.as_str()).collect();
        let mut values: Vec<Option<NoteValue>> = vec![None; params.len()];
        for (a, slot) in args.iter().zip(slots_of(&names, written(&args)).map_err(of_a_note)?) {
            values[slot] = Some(self.note_value(at, &single[slot], &single[slot].ty, &a.value)?);
        }
        if let Some(NoteParam { ty: NoteTy::List(of), .. }) = list.filter(|p| !left.is_empty() || p.default.is_none()) {
            let items = left.iter().map(|a| self.note_value(at, &params[single.len()], of, &a.value));
            values[single.len()] = Some(NoteValue::List(items.collect::<R<_>>()?));
        }
        let bound = params.iter().zip(values).map(|(p, v)| {
            let given = v.is_some();
            match v.or_else(|| p.default.clone()) {
                Some(value) => Ok(NoteArg { param: p.name.clone(), value, given }),
                None => Err(wrong(span, format!("`{name}` needs its `{}`", p.name))),
            }
        });
        bound.collect()
    }

    /// `"/orders/{id}"` in a trigger of `decl`, as it is written: a constant, whose names are parameters.
    fn matched(&mut self, decl: &ast::Decl, t: &ast::TextLit) -> R<Expr> {
        let mut text = String::new();
        let mut seen = Vec::new();
        for piece in self.pieces(t)? {
            let e = match piece {
                Piece::Lit(lit) if lit.contains(['{', '}']) => {
                    let what = "a brace in a trigger is no letter: it stands before or behind the name of a parameter";
                    return Err(wrong(t.span, what).with_note("write `{name}`, without a `\\`"));
                }
                Piece::Lit(lit) => {
                    text.push_str(&lit);
                    continue;
                }
                Piece::Expr(e) => e,
            };
            let params = || decl.params.iter().flatten();
            let name = self.prog.snippet(e.span).to_string();
            let Some(p) = e.as_name().and_then(|n| params().find(|p| p.name.name == n)) else {
                let what = format!("`{{{name}}}` in a trigger names a parameter of `{}`", decl.name.name);
                let d = wrong(e.span, what);
                let known: Vec<String> = params().map(|p| p.name.name.clone()).collect();
                return Err(match nearest(&name, known.iter()) {
                    Some(near) => d.with_edit(e.span, near.clone()).with_note(format!("did you mean `{near}`?")),
                    None => d.with_expected(known.join(", "), name),
                });
            };
            if seen.contains(&name) {
                return Err(wrong(e.span, format!("`{{{name}}}` stands twice, and a parameter has one value")));
            }
            self.record(e.span, NameTarget::Local(p.name.span));
            text.push_str(&format!("{{{name}}}"));
            seen.push(name);
        }
        Ok(Expr::new(ExprKind::Text(text), t.span))
    }

    /// `e` as an argument for `p`, or for one item of it, of type `ty`.
    pub(crate) fn note_value(&mut self, at: NoteScope<'_>, p: &NoteParam, ty: &NoteTy, e: &ast::Expr) -> R<NoteValue> {
        let misfit = |lw: &Self| {
            let found = lw.prog.snippet(e.span).to_string();
            Err(wrong(e.span, format!("`{found}` does not fit `{}`", p.written))
                .with_expected(p.written.clone(), found))
        };
        match ty {
            NoteTy::Text => match &e.kind {
                AK::Text(t) if t.prefix.is_none() => note_literal(t).map(NoteValue::Text),
                _ => misfit(self),
            },
            NoteTy::Int => match num_of(e) {
                Some((v, None)) => Ok(NoteValue::Int(v)),
                _ => misfit(self),
            },
            NoteTy::Bool => match e.as_name() {
                Some("true") => Ok(NoteValue::Bool(true)),
                Some("false") => Ok(NoteValue::Bool(false)),
                _ => misfit(self),
            },
            NoteTy::Range { lo, hi, unit } => match num_of(e) {
                Some((value, u)) if u == *unit && (*lo..=*hi).contains(&value) => Ok(match u {
                    Some(unit) => NoteValue::Num { value, unit },
                    None => NoteValue::Int(value),
                }),
                _ => misfit(self),
            },
            NoteTy::Choice { ty, variants } => {
                let (word, args) = match &e.kind {
                    AK::Call(c, args) => (&**c, Some(args.as_slice())),
                    _ => (e, None),
                };
                let tag = word.as_name().and_then(|n| variants.iter().position(|v| v.name == n));
                let Some(tag) = tag.filter(|tag| args.is_some() != variants[*tag].params.is_empty()) else {
                    return misfit(self);
                };
                if let Ty::Named(t, _) = ty {
                    self.record(word.span, NameTarget::Variant(*t, next_id(tag)));
                }
                let NoteVariant { name, params } = &variants[tag];
                let args = self.note_args(at, name, params, args.unwrap_or(&[]), e.span);
                let found = self.prog.snippet(e.span).to_string();
                let form = || format!("{name}({})", forms(params));
                let args = args.map_err(|e| if e.expected.is_none() { e.with_expected(form(), found) } else { e })?;
                Ok(NoteValue::Variant { name: name.clone(), args })
            }
            NoteTy::Name => e.as_name().map_or_else(|| misfit(self), |n| Ok(NoteValue::Name(n.to_string()))),
            NoteTy::Value(_) => {
                let value = match (&e.kind, at.decl.filter(|_| at.is_matched)) {
                    (AK::Text(t), Some(decl)) if t.prefix.is_none() => self.matched(decl, t),
                    _ => self.lower_expr(&mut Cx::new(at.module, BodyKind::Value), e),
                };
                value.map(NoteValue::Value)
            }
            NoteTy::Expr(_) => {
                let mut cx = Cx::new(at.module, BodyKind::Fn);
                // The others have no parameters, or fields in their place.
                let runs = |d: &&ast::Decl| {
                    let kind = d.kind.dotted();
                    // The fields of a use of a kind are parameters of what it stands for.
                    matches!(kind.as_str(), "fn" | "rule" | "task" | "test" | "law") || !CORE_KINDS.contains(&&*kind)
                };
                for p in at.decl.filter(runs).and_then(|d| d.params.as_ref()).into_iter().flatten() {
                    self.push_local(&mut cx, &p.name.name, false, p.name.span);
                }
                self.lower_expr(&mut cx, e).map(NoteValue::Expr)
            }
            // Only of the last parameter, whose arguments come one by one.
            NoteTy::List(_) => misfit(self),
        }
    }
}
