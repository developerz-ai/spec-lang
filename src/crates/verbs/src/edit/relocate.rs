//! Declarations into another module. Every `use` and every word that names one follows, and what they name is still
//! what they name.

use super::step::{Act, Spot, Step, lead, tail};
use super::tree::{At, File, Tree};
use super::words::{Word, declared, replaced, words};
use super::{Files, is_name};
use crate::Loaded;
use crate::project::file_of;
use spec_lang_ir::{DeclRef, HandlerId, Module, ModuleId, NameTarget, PretendId, Program, UseItem};
use spec_lang_syntax::Span;
use std::collections::{BTreeMap, BTreeSet};

/// The files that change when the declarations at `all` of `tree`, which is `loaded` as text, go to module `to`.
pub(crate) fn relocate(loaded: &Loaded, tree: &Tree, all: &[At], to: &str) -> Result<Files, String> {
    let p = &loaded.program;
    if to.split('.').any(|part| !is_name(part)) {
        return Err(format!("`{to}` is no name of a module"));
    }
    let target = p.modules.iter().find(|m| m.name == to && m.library.is_none());
    let mut mover = Mover { p, moved: BTreeSet::new(), to, target: target.map(|m| m.id) };
    let mut in_order = BTreeMap::new();
    for at in all {
        let name = tree.name(at);
        if at.path.len() > 1 {
            return Err(format!("`{name}` is written inside another declaration, and goes where that goes"));
        }
        let entry = loaded.index().by_name(&name).ok_or_else(|| format!("the program has no `{name}`"))?;
        if target.is_some_and(|m| m.id == p.info(entry.r).module) {
            return Err(format!("`{name}` is in {to} already"));
        }
        mover.moved.insert(entry.r);
        in_order.insert(at, entry.r);
    }
    mover.keeps_who_answers()?;
    let mut files = Files::new();
    let mut texts: BTreeMap<usize, String> = BTreeMap::new();
    for (i, f) in tree.files.iter().enumerate() {
        let Some(m) = p.find_module(&f.module) else { continue };
        if let Some(text) = mover.others(m, i, f) {
            texts.insert(i, text);
        }
    }
    let (mut moved, mut uses) = (Vec::new(), BTreeSet::new());
    for (at, d) in in_order {
        let (text, needs) = mover.moved_text(d, &tree.files[at.file]);
        moved.push(text);
        uses.extend(needs);
    }
    let there = tree.files.iter().position(|f| f.module == to);
    let (id, path, host) = match there {
        Some(i) => {
            let f = &tree.files[i];
            (i, f.path.clone(), texts.remove(&i).unwrap_or_else(|| f.text.clone()))
        }
        None => (tree.files.len(), file_of(to), String::new()),
    };
    let mut host = File::read(id, &path, host);
    for u in uses {
        host = with_use(host, &u);
    }
    let step = Step { edit: 0, file: id, spot: Spot::Decls(Vec::new()), act: Act::Join(moved.join("\n\n")) };
    files.insert(path, step.made(&host));
    for (i, text) in texts {
        let empty = File::read(i, &tree.files[i].path, text.clone());
        let keep = !empty.ast.decls.is_empty() || !empty.ast.comments.is_empty();
        files.insert(tree.files[i].path.clone(), keep.then_some(text));
    }
    Ok(files)
}

/// `f` with one more `use`, unless it has it.
fn with_use(f: File, path: &str) -> File {
    if f.ast.uses.iter().any(|u| u.path.dotted() == path) {
        return f;
    }
    let step = Step { edit: 0, file: 0, spot: Spot::Uses, act: Act::Join(format!("use {path};")) };
    let text = step.made(&f).unwrap_or_else(|| f.text.clone());
    let id = f.ast.span.file.0 as usize;
    File::read(id, &f.path, text)
}

struct Mover<'p> {
    p: &'p Program,
    /// The declarations that go.
    moved: BTreeSet<DeclRef>,
    /// The module they go to, which may not be there yet.
    to: &'p str,
    target: Option<ModuleId>,
}

impl Mover<'_> {
    /// Tests run the one pretend beside its handler that has to be told nothing, so where the two stand says who
    /// answers. An error when that is another one, or none, after the move.
    fn keeps_who_answers(&self) -> Result<(), String> {
        let module = |d: DeclRef| match self.moved.contains(&d) {
            true => self.to,
            false => self.p.module(self.p.info(d).module).name.as_str(),
        };
        for (h, handler) in (0..).map(HandlerId).zip(&self.p.handlers) {
            let home = module(DeclRef::Handler(h));
            let ready = (0..)
                .map(PretendId)
                .zip(&self.p.pretends)
                .filter(|(id, x)| x.handler == h && x.is_ready() && module(DeclRef::Pretend(*id)) == home);
            let ready: Vec<PretendId> = ready.map(|(id, _)| id).collect();
            let answers = if let [one] = ready[..] { Some(one) } else { None };
            if answers == handler.pretend {
                continue;
            }
            let name = |x: PretendId| self.p.qualified(&self.p.pretend(x).info);
            return Err(match (handler.pretend, answers) {
                (Some(x), _) => format!(
                    "tests run `{}` for `{}` because it stands beside it: they go together",
                    name(x),
                    self.p.qualified(&handler.info)
                ),
                (None, x) => format!(
                    "tests would run {} for `{}`, which nothing answers for now",
                    x.map_or("nothing".to_string(), |x| format!("`{}`", name(x))),
                    self.p.qualified(&handler.info)
                ),
            });
        }
        Ok(())
    }

    /// Whether a word stands in a declaration that goes.
    fn inside(&self, s: Span) -> bool {
        self.moved
            .iter()
            .map(|d| self.p.info(*d).span)
            .any(|own| s.file == own.file && own.lo <= s.lo && s.hi <= own.hi)
    }

    fn goes(&self, w: &Word) -> Option<DeclRef> {
        declared(w.to).filter(|d| self.moved.contains(d))
    }

    /// What another module is called in a body that uses it, and in a label.
    fn alias(&self) -> &str {
        self.to.rsplit('.').next().unwrap_or(self.to)
    }

    /// The `use` of a moved declaration by its name.
    fn by_name(&self, d: DeclRef) -> String {
        format!("{}.{}", self.to, self.p.info(d).name)
    }

    /// The text of module `m` without what goes, its words for that and its `use` items as they must be;
    /// `None` when nothing in it changes.
    fn others(&self, m: &Module, id: usize, f: &File) -> Option<String> {
        let is_target = Some(m.id) == self.target;
        let words = words(self.p, m);
        let outside: Vec<&Word> = words.iter().filter(|w| !self.inside(w.span)).collect();
        let (mut new, mut needs) = (Vec::new(), BTreeSet::new());
        let mut replaced_uses = BTreeSet::new();
        for (w, d) in outside.iter().filter_map(|w| Some((w, self.goes(w)?))) {
            match (w.in_use, w.qualifier) {
                (Some(u), _) => {
                    replaced_uses.insert(u);
                    if !is_target {
                        needs.insert(self.by_name(d));
                    }
                }
                _ if w.member => {}
                (None, Some(q)) if is_target => new.push((q, String::new())),
                (None, Some(q)) => {
                    new.push((q, format!("{}.", self.alias())));
                    if !w.label {
                        needs.insert(self.to.to_string());
                    }
                }
                (None, None) if m.id != self.p.info(d).module => {}
                (None, None) if w.label => {
                    new.push((Span { hi: w.span.lo, ..w.span }, format!("{}.", self.alias())));
                }
                (None, None) => {
                    needs.insert(self.by_name(d));
                }
            }
        }
        for own in self.moved.iter().map(|d| self.p.info(*d)).filter(|info| info.module == m.id).map(|info| info.span) {
            let (lo, hi) = (u32::try_from(lead(f, own)).ok()?, u32::try_from(tail(f, own.hi)).ok()?);
            new.push((Span { lo, hi, ..own }, String::new()));
        }
        let gone = self.unused_after(m, &words, &replaced_uses);
        if new.is_empty() && needs.is_empty() && gone.is_empty() {
            return None;
        }
        for i in gone {
            new.push((f.ast.uses.get(i)?.span, String::new()));
        }
        let mut file = File::read(id, &f.path, replaced(&f.text, new));
        for u in needs {
            file = with_use(file, &u);
        }
        Some(file.text)
    }

    /// The `use` items of `m` that nothing leans on once the declaration is elsewhere, and something did.
    fn unused_after(&self, m: &Module, words: &[Word], replaced: &BTreeSet<usize>) -> BTreeSet<usize> {
        let leans = |u: &UseItem, w: &Word| w.in_use.is_none() && !w.member && self.leans(u, w);
        let called_through: BTreeSet<u32> =
            words.iter().filter(|w| self.goes(w).is_some()).filter_map(|w| Some(w.qualifier?.lo)).collect();
        let unused = |(i, u): &(usize, &UseItem)| {
            // `use a.b.x;` of the declaration itself, which has a new line.
            if replaced.contains(i) {
                return true;
            }
            let mut by = words.iter().filter(|w| leans(u, w)).peekable();
            // A word for a moved declaration, and the module it is called through, are other words now.
            let goes = |w: &Word| self.goes(w).is_some() || called_through.contains(&w.span.lo);
            by.peek().is_some() && by.all(|w| self.inside(w.span) || goes(w)) && !self.shapes_an_app(m, u)
        };
        m.uses.iter().enumerate().filter(unused).map(|(i, _)| i).collect()
    }

    /// An app that stays has the shape of a library this item brings.
    fn shapes_an_app(&self, m: &Module, u: &UseItem) -> bool {
        let library = match u {
            UseItem::Vocabulary { name, .. } => name,
            UseItem::Module { alias, .. } => alias,
            UseItem::Decl { .. } => return false,
        };
        m.decls.iter().filter(|d| !self.moved.contains(d)).any(|d| match d {
            DeclRef::App(a) => self.p.app(*a).shape.as_ref() == Some(library),
            _ => false,
        })
    }

    /// Whether a word means what it means through this `use` item of its module.
    fn leans(&self, u: &UseItem, w: &Word) -> bool {
        let word = declared(w.to).is_some_and(|d| self.p.comes_through(d, u));
        word || match u {
            UseItem::Module { module, .. } => !w.label && w.to == NameTarget::Module(*module),
            UseItem::Decl { decl, .. } => w.qualifier.is_none() && !w.label && declared(w.to) == Some(*decl),
            UseItem::Vocabulary { .. } => false,
        }
    }

    /// The declaration as its new module writes it, and the `use` items it needs there.
    fn moved_text(&self, moved: DeclRef, f: &File) -> (String, BTreeSet<String>) {
        let (mut new, mut uses) = (Vec::new(), BTreeSet::new());
        let own = self.p.info(moved).span;
        let from = self.p.module(self.p.info(moved).module);
        let words = words(self.p, from);
        for w in words.iter().filter(|w| own.lo <= w.span.lo && w.span.hi <= own.hi && !w.member) {
            let item = |uses: &mut BTreeSet<String>| {
                let through = from.uses.iter().position(|u| self.leans(u, w));
                uses.extend(through.and_then(|i| Some(f.ast.uses.get(i)?.path.dotted())));
            };
            // `board` in `board.tasks` comes with the word behind it.
            let Some(d) = declared(w.to) else { continue };
            let home = self.p.info(d).module;
            if let Some(other) = self.goes(w) {
                // They stay neighbours, or become ones.
                if let Some(q) = w.qualifier.filter(|_| other != moved) {
                    new.push((q, String::new()));
                }
                continue;
            }
            // A member of a type that goes is written in its braces.
            if self.inside(self.p.info(d).span) {
                continue;
            }
            if self.p.is_word(d) || self.p.is_core(self.p.info(d)) {
                item(&mut uses);
                continue;
            }
            match w.qualifier {
                Some(q) if Some(home) == self.target => new.push((q, String::new())),
                Some(_) if w.label => {}
                Some(_) => {
                    uses.insert(self.p.module(home).name.clone());
                }
                None if Some(home) == self.target => {}
                None if w.label => {
                    let home = &self.p.module(home).name;
                    new.push((
                        Span { hi: w.span.lo, ..w.span },
                        format!("{}.", home.rsplit('.').next().unwrap_or(home)),
                    ));
                }
                None => {
                    uses.insert(format!("{}.{}", self.p.module(home).name, self.p.info(d).name));
                }
            }
        }
        if let DeclRef::App(a) = moved {
            uses.extend(self.p.app(a).shape.clone());
        }
        let (from, to) = (lead(f, own), tail(f, own.hi));
        let shift = u32::try_from(from).unwrap_or(0);
        let new = new.into_iter().map(|(s, t)| (Span { lo: s.lo - shift, hi: s.hi - shift, ..s }, t)).collect();
        (replaced(f.text.get(from..to).unwrap_or(""), new), uses)
    }
}
