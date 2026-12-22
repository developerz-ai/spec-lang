//! `vocab.slg`: the notes, triggers and app shape a library declares, and which handlers it offers.

use super::LibSource;
use crate::error::IrError;
use crate::expr::{Callee, Effect};
use crate::ids::*;
use crate::library::*;
use crate::lower::Lowerer;
use crate::lower::cx::R;
use crate::lower::decl::flatten_bar;
use crate::lower::expr::parse_int;
use crate::program::*;
use spec_lang_syntax::ast::{self, BinOp as AB, ExprKind as AK, Tail, UnOp as AU};
use spec_lang_syntax::{SourceMap, Span};
use std::collections::BTreeMap;

pub(crate) fn form(span: Span, msg: impl Into<String>) -> IrError {
    IrError::error("E-LIB-FORM", span, msg)
}

/// The names in `@allows(a, b)`.
fn allows_of(decl: &ast::Decl) -> R<Vec<String>> {
    let mut out = Vec::new();
    for n in decl.notes.iter().filter(|n| n.path.dotted() == "allows") {
        for a in n.args.iter().flatten() {
            out.push(a.value.as_name().map(str::to_string).ok_or_else(|| form(a.span, "`@allows` takes kind names"))?);
        }
    }
    Ok(out)
}

/// `@uses(a.write, b.read)` as written.
pub(super) fn labels_of(decl: &ast::Decl, sources: &SourceMap) -> Vec<String> {
    decl.notes
        .iter()
        .filter(|n| n.path.dotted() == "uses")
        .flat_map(|n| n.args.iter().flatten())
        .map(|a| sources.slice(a.value.span).to_string())
        .collect()
}

/// Notes a library declaration may carry, beyond its own meaning.
pub(super) fn only_notes(decl: &ast::Decl, allowed: &[&str]) -> R<()> {
    match decl.notes.iter().find(|n| !allowed.contains(&n.path.dotted().as_str())) {
        Some(n) => Err(form(n.span, format!("`@{}` has no meaning on this declaration of a library", n.path.dotted()))),
        None => Ok(()),
    }
}

/// `1Hz` as (1, Some("Hz")); `5` as (5, None).
fn split_num(text: &str) -> Option<(i128, Option<String>)> {
    let digits_end = text.find(|c: char| !(c.is_ascii_digit() || c == '_')).unwrap_or(text.len());
    let value = parse_int(&text[..digits_end])?;
    let unit = &text[digits_end..];
    if unit.is_empty() {
        Some((value, None))
    } else if unit.chars().all(|c| c.is_alphabetic()) {
        Some((value, Some(unit.to_string())))
    } else {
        None
    }
}

/// A whole number, possibly negative, possibly with a unit.
pub(super) fn num_of(e: &ast::Expr) -> Option<(i128, Option<String>)> {
    match &e.kind {
        AK::Num(s) => split_num(s),
        AK::Unary(AU::Neg, x) => num_of(x).map(|(v, u)| (-v, u)),
        _ => None,
    }
}

impl Lowerer {
    /// Register every library: its handlers, notes, app shape and pretend.
    pub(crate) fn register_libraries(&mut self, sources: Vec<LibSource>) {
        for src in sources {
            if let Err(e) = self.register_library(&src) {
                self.err(e);
            }
        }
    }

    fn register_library(&mut self, src: &LibSource) -> R<()> {
        let m = self.library_module(src);
        let mut types: BTreeMap<String, NoteTy> = BTreeMap::new();
        for d in src.vocab.decls.iter().filter(|d| d.kind.dotted() == "type") {
            only_notes(d, &["why"])?;
            let ty = self.choice_type(d)?;
            types.insert(d.name.name.clone(), ty);
        }
        for d in &src.vocab.decls {
            match d.kind.dotted().as_str() {
                "type" | "app" => {}
                "note" | "handler" => self.register_word(m, d, &types)?,
                other => {
                    return Err(form(
                        d.kind.span,
                        format!("a vocabulary declares notes, handlers, types and an app shape, not a `{other}`"),
                    ));
                }
            }
        }
        // Its parameters name triggers of the library, which may stand behind it.
        for d in src.vocab.decls.iter().filter(|d| d.kind.dotted() == "app") {
            if self.prog.module(m).words.app.is_some() {
                return Err(form(d.name.span, "a library declares at most one app shape"));
            }
            let shape = self.app_shape(&src.name, m, d)?;
            self.words(m).app = Some(shape);
        }
        for u in &src.vocab.uses {
            let offered = self.offered_handler(u)?;
            self.words(m).offers.push(offered);
        }
        if let Some(p) = &src.pretend {
            self.pretends(m, p)?;
        }
        let from = LibFrom::Dir(src.dir.clone());
        self.prog.libraries.push(Library { name: src.name.clone(), from, hash: src.hash, module: m });
        Ok(())
    }

    /// A note or a handler of the library whose module is `m`.
    pub(crate) fn register_word(&mut self, m: ModuleId, d: &ast::Decl, types: &BTreeMap<String, NoteTy>) -> R<()> {
        let info = DeclInfo::new(m, &d.name.name, d.span, d.name.span);
        if d.kind.dotted() == "note" {
            only_notes(d, &["why", "allows"])?;
            let note = self.note_sig(info, d, types)?;
            let own = &self.prog.module(m).words.notes;
            if own.iter().any(|n| self.prog.note(*n).info.name == d.name.name) {
                return Err(form(d.name.span, format!("`{}` is declared twice", d.name.name)));
            }
            let id = NoteId(next_id(self.prog.notes.len()));
            self.prog.notes.push(note);
            self.words(m).notes.push(id);
            return Ok(());
        }
        let h = self.handler_decl(info, d)?;
        let own = &self.prog.module(m).words.handlers;
        if own.iter().any(|h| self.prog.handler(*h).info.name == d.name.name) {
            return Err(form(d.name.span, format!("handler `{}` is declared twice", d.name.name)));
        }
        let id = HandlerId(next_id(self.prog.handlers.len()));
        for (i, op) in h.ops.iter().enumerate() {
            let names = op.params.iter().flatten().map(|p| (p.name.clone(), p.default.is_some())).collect();
            self.sigs.insert(Callee::Effect(Effect { handler: id, op: next_id(i) }), names);
        }
        self.prog.handlers.push(h);
        self.words(m).handlers.push(id);
        Ok(())
    }

    /// The module a library is: its contract's, or a new one for its words alone.
    fn library_module(&mut self, src: &LibSource) -> ModuleId {
        let contract = src.contract.as_ref().and_then(|c| self.prog.find_module(c)).map(|m| m.id);
        let id = contract.unwrap_or_else(|| {
            let id = ModuleId(next_id(self.prog.modules.len()));
            self.prog.modules.push(Module::new(id, src.name.clone(), String::new(), None));
            id
        });
        self.prog.modules[id.index()].library = Some(src.name.clone());
        id
    }

    fn words(&mut self, m: ModuleId) -> &mut Words {
        &mut self.prog.modules[m.index()].words
    }

    /// `use cli.out;` in a vocabulary: offer that library's handler.
    fn offered_handler(&self, u: &ast::Use) -> R<HandlerId> {
        let [lib, handler] = u.path.segments.as_slice() else {
            return Err(form(u.span, "a vocabulary's `use` offers another library's handler: `use cli.out;`"));
        };
        let own = |l: &Library| {
            let handlers = &self.prog.words(l).handlers;
            handlers.iter().copied().find(|h| self.prog.handler(*h).info.name == handler.name)
        };
        self.prog.library(&lib.name).and_then(own).ok_or_else(|| {
            IrError::error(
                "E-NAME-UNKNOWN",
                u.span,
                format!("library `{}` has no handler `{}`", lib.name, handler.name),
            )
        })
    }

    /// `type Store = file(path: Text);`: a sum for note parameters.
    fn choice_type(&mut self, d: &ast::Decl) -> R<NoteTy> {
        let (None, Tail::Body(ast::Body::Value(ast::Value::Expr(body)))) = (&d.params, &d.tail) else {
            return Err(form(d.span, "a vocabulary's type is a sum of variants: `type Store = file(path: Text);`"));
        };
        let mut alts = Vec::new();
        flatten_bar(body, &mut alts);
        let mut variants = Vec::new();
        for alt in alts {
            let (name, params) = match &alt.kind {
                AK::Name(n) => (n.clone(), Vec::new()),
                AK::Call(c, args) if c.as_name().is_some() => {
                    let mut params = Vec::new();
                    for a in args {
                        let n = a.name.as_ref().ok_or_else(|| form(a.span, "a variant's field is `name: Type`"))?;
                        params.push((n.name.clone(), self.note_ty(&a.value, &BTreeMap::new())?));
                    }
                    (c.as_name().unwrap_or_default().to_string(), params)
                }
                _ => return Err(form(alt.span, "a variant is a name, or a name with fields")),
            };
            variants.push(NoteVariant { name, params });
        }
        Ok(NoteTy::Choice { name: d.name.name.clone(), variants })
    }

    /// A note parameter's type: `Text`, `Int`, a range, or a type of the vocabulary.
    fn note_ty(&mut self, e: &ast::Expr, types: &BTreeMap<String, NoteTy>) -> R<NoteTy> {
        match &e.kind {
            AK::Name(n) if n == "Text" => Ok(NoteTy::Text),
            AK::Name(n) if n == "Int" => Ok(NoteTy::Int),
            AK::Name(n) if types.contains_key(n) => Ok(types[n].clone()),
            AK::Binary(AB::RangeIncl, lo, hi) => match (num_of(lo), num_of(hi)) {
                (Some((lo, u1)), Some((hi, u2))) if u1 == u2 && lo <= hi => Ok(NoteTy::Range { lo, hi, unit: u1 }),
                _ => Err(form(e.span, "a range of whole numbers with one unit: `1..=10`, `1Hz..=1000Hz`")),
            },
            _ if self.core => Ok(NoteTy::Value(self.lower_ty(ModuleId(0), e)?)),
            _ => Err(IrError::unsupported(
                e.span,
                format!("the note parameter type `{}`: only Text, Int, a range or a type of the vocabulary", {
                    self.prog.snippet(e.span)
                }),
            )),
        }
    }

    fn note_sig(&mut self, info: DeclInfo, d: &ast::Decl, types: &BTreeMap<String, NoteTy>) -> R<NoteSig> {
        let meaning = match &d.tail {
            Tail::Semi => Meaning::Data,
            Tail::Body(_) if self.core => self.timer_of(d)?,
            _ => return Err(form(d.span, "a library's note has no body: its runtime gives it meaning")),
        };
        let allows = allows_of(d)?;
        if allows.is_empty() {
            return Err(form(d.name.span, "a note says where it may stand: `@allows(app)`, `@allows(on)`"));
        }
        let mut params = Vec::new();
        for p in d.params.iter().flatten() {
            if p.default.is_some() || !p.notes.is_empty() {
                return Err(form(p.span, "a note parameter is `name: Type`"));
            }
            let ty = p.ty.as_ref().ok_or_else(|| form(p.span, "a note parameter needs a type"))?;
            params.push(NoteParam { name: p.name.name.clone(), ty: self.note_ty(ty, types)?, default: None });
        }
        Ok(NoteSig { info, allows, params, meaning, repeats: false })
    }

    /// `app Game(start: rule, @on(tick) tick: rule, ...)`.
    fn app_shape(&self, library: &str, m: ModuleId, d: &ast::Decl) -> R<AppShape> {
        only_notes(d, &["why"])?;
        let triggers = self.prog.module(m).words.notes.iter().map(|n| self.prog.note(*n)).filter(|n| n.is_trigger());
        let triggers: Vec<&str> = triggers.map(|n| n.info.name.as_str()).collect();
        let mut params = Vec::new();
        for p in d.params.iter().flatten() {
            let kind = match p.ty.as_ref().and_then(|t| t.as_name()) {
                Some(k @ ("rule" | "fn")) => k.to_string(),
                _ => return Err(form(p.span, "an app shape's parameter names a kind: `start: rule`, `input: fn`")),
            };
            let mut trigger = None;
            for n in &p.notes {
                let t = match (n.path.dotted().as_str(), n.args.as_deref()) {
                    ("on", Some([a])) => a.value.as_name(),
                    _ => None,
                };
                let t = t.filter(|t| triggers.contains(t));
                let t =
                    t.ok_or_else(|| form(n.span, "a shape parameter may carry `@on(<trigger of this library>)`"))?;
                if kind != "rule" {
                    return Err(form(n.span, "only a rule carries a trigger"));
                }
                trigger = Some(t.to_string());
            }
            params.push(ShapeParam {
                name: p.name.name.clone(),
                kinds: vec![kind],
                many: false,
                required: true,
                exposed: false,
                trigger,
            });
        }
        Ok(AppShape { library: library.to_string(), name: d.name.name.clone(), params })
    }
}
