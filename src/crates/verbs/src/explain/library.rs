//! The words of libraries, read from the files that declare them. Nothing here knows a library or a word by name, so one
//! that a user writes is explained like one of the toolchain: its `@why`, its form, the `use` that brings it, and a
//! program that uses it, out of the library's own suite or of `src/corpus/`.

use super::{LESSONS, Page, lines_of_code, said_of_text};
use spec_lang_diag::{word, words};
use spec_lang_ir::LibPath;
use spec_lang_syntax::ast::{Body, Decl, ExprKind, File, Note, Tail};
use spec_lang_syntax::{FileId, Span, format, parse_all};
use std::collections::BTreeSet;

include!(concat!(env!("OUT_DIR"), "/library_programs.rs"));

/// A program with more lines is not shown whole.
const LONG: usize = 50;
/// The library that every program has without a `use`.
const CORE: &str = "core";

/// A word of a library: something its user writes.
#[derive(Debug)]
pub(super) struct Word {
    library: String,
    /// As it is written: `error`, `out.line`, `text.slice`; a note without its `@`.
    name: String,
    role: Role,
    why: Option<String>,
    /// Where it is declared: which source of its library, and where in it.
    source: usize,
    span: Span,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    Note,
    Trigger,
    Kind,
    Handler,
    /// What a handler does: `out.line`.
    Operation,
    /// What a value of a built-in type has: `xs.filter`.
    Member,
    App,
    Type,
    Call,
}

/// A library: what it says of itself, and what it declares.
#[derive(Debug)]
struct Library {
    name: String,
    says: String,
    sources: Vec<Source>,
    words: Vec<Word>,
    /// The handlers of others that its user has too: `cli.out`.
    offers: Vec<String>,
}

/// A file of a library, as text and as declarations.
#[derive(Debug)]
struct Source {
    text: String,
    tree: File,
}

/// The libraries that `use` finds, with their words.
pub(super) struct Shelf {
    libraries: Vec<Library>,
}

impl Shelf {
    pub(super) fn of(libs: &LibPath) -> Shelf {
        let names = std::iter::once(CORE.to_string()).chain(libs.names());
        Shelf { libraries: names.filter_map(|name| Library::read(libs, name)).collect() }
    }

    pub(super) fn libraries(&self) -> impl Iterator<Item = &str> {
        self.libraries.iter().map(|l| l.name.as_str())
    }

    /// Every word, also as `library.word`.
    pub(super) fn names(&self) -> impl Iterator<Item = String> {
        let words = self.libraries.iter().flat_map(|l| &l.words);
        let words = words.flat_map(|w| {
            let ty = (w.role == Role::Member).then(|| w.owner().to_string());
            [w.name.clone(), w.full()].into_iter().chain(ty)
        });
        words.chain(self.libraries().map(str::to_string))
    }

    /// The declaration of `word` as its user needs it.
    fn form(&self, word: &Word) -> String {
        let library = self.libraries.iter().find(|l| l.name == word.library);
        library.and_then(|l| l.sources.get(word.source)).map(|s| s.form(word.span)).unwrap_or_default()
    }

    /// The page of a library or of a word of one or several of them.
    pub(super) fn page(&self, topic: &str, libs: &LibPath) -> Option<Page> {
        if let Some(library) = self.libraries.iter().find(|l| l.name == topic) {
            return Some(library.page(libs));
        }
        let found = self.find(topic);
        if found.is_empty() {
            return self.members_of(topic).or_else(|| self.kept_inside(topic));
        }
        let is_of_a_note = found.iter().any(|w| w.role == Role::Note);
        // What several types have by one name is one thing to whoever asks for the name.
        let (members, found): (Vec<&Word>, Vec<&Word>) = match found.iter().filter(|w| w.role == Role::Member).count() {
            0 | 1 => (Vec::new(), found),
            _ => found.into_iter().partition(|w| w.role == Role::Member),
        };
        let several = found.len() + usize::from(!members.is_empty()) > 1;
        let of = |w: &Word, text: String| if several { format!("in {}: {text}", w.library) } else { text };
        let owners: Vec<String> = members.iter().map(|w| format!("`{}`", w.owner())).collect();
        let shared = members.first().map(|w| of(w, format!("what each of these has: {}", owners.join(", "))));
        let says: Vec<String> = shared.into_iter().chain(found.iter().map(|w| of(w, w.says()))).collect();
        let mut page = Page::new(topic, says.join("\n"));
        if let Some(first) = members.first() {
            page = page.shows(of(first, "its forms".into()), &self.forms(&members), None);
            page = match members.iter().find_map(|w| w.example(libs)) {
                Some((from, source)) => page.shows(of(first, from), &source, None),
                None => page.and(of(first, format!("no program that comes with it uses `{topic}`"))),
            };
            page = page.and(of(first, self.brings(first)));
        }
        for word in found {
            let form = self.form(word);
            page = page.shows(of(word, "its form".into()), &form, None);
            if let Some((from, source)) = word.example(libs) {
                page = page.shows(of(word, from), &source, None);
            } else {
                page = page.and(of(word, format!("no program that comes with it uses `{}`", word.name)));
            }
            page = page.and(of(word, self.brings(word)));
            if let Some(written) = word.written(&form) {
                page = page.and(of(word, written));
            }
        }
        // `given` of the library vocab is not the `@given` that begins a test.
        let note = format!("@{topic}");
        if spec_lang_diag::word(&note).is_some() {
            page = page.and(format!("`{note}` is a note of the language: `spec-lang explain {note}`"));
        } else if !is_of_a_note && let Some(also) = self.find(&note).iter().find(|w| w.role == Role::Note) {
            page = page.and(format!("`{note}` is a note of {}: `spec-lang explain {note}`", also.library));
        }
        Some(page)
    }

    /// The forms of some members, each once, behind the types that have it.
    fn forms(&self, members: &[&Word]) -> String {
        let mut forms: Vec<(String, Vec<&str>)> = Vec::new();
        for w in members {
            let form = self.form(w);
            match forms.iter_mut().find(|(known, _)| *known == form) {
                Some((_, owners)) => owners.push(w.owner()),
                None => forms.push((form, vec![w.owner()])),
            }
        }
        let each = forms.iter().map(|(form, owners)| format!("// {}\n{}", owners.join(", "), form.trim_end()));
        each.collect::<Vec<_>>().join("\n\n")
    }

    /// `Range`: a type that no page of the language is about is what a value of it has. A row may be of several types,
    /// which the comment above it names: `// Decimal, Decimal[s] and Money[C]`.
    pub(super) fn members_of(&self, ty: &str) -> Option<Page> {
        let sources = self.libraries.iter().flat_map(|l| &l.sources);
        let mut rows =
            sources.flat_map(|s: &Source| s.tree.decls.iter().filter(|d| is_members(d)).map(move |d| (s, d)));
        // `Id` has a handler too.
        let mut named = rows.clone().filter(|(_, d)| d.name.name == ty);
        let (source, decl) = named
            .clone()
            .find(|(_, d)| d.kind.dotted() == "type")
            .or_else(|| named.next())
            .or_else(|| rows.find(|(s, d)| s.is_of(d, ty)))?;
        let says = if decl.name.name != ty {
            "one of the types that have these members: every program has it, without a `use`"
        } else if is_unknown(decl) {
            "what the core calls the values that have these members; a program does not write the name"
        } else {
            "a type that every program has: it needs no `use`"
        };
        let page = Page::new(ty, says).shows("what a value of it has", &source.outline(decl), None);
        let member = self.libraries.iter().flat_map(|l| &l.words).find(|w| w.role == Role::Member && w.owner() == ty);
        Some(member.into_iter().fold(page, |page, w| page.and(format!("one of them: `spec-lang explain {}`", w.name))))
    }

    /// `http.Permitted`: a type of a library that no program can name, and that one sees where a trace is printed.
    fn kept_inside(&self, topic: &str) -> Option<Page> {
        let (library, name) = topic.split_once('.')?;
        let sources = &self.libraries.iter().find(|l| l.name == library && l.name != CORE)?.sources;
        let is_it = |d: &&Decl| d.name.name == name && d.kind.dotted() == "type" && !d.is_pub;
        let (source, decl) = sources.iter().find_map(|s| Some((s, s.tree.decls.iter().find(is_it)?)))?;
        let says = source.why(decl).or_else(|| source.above(decl)).unwrap_or_default();
        let says = format!("a type inside {library}, which no program can name\n\n{says}");
        Some(Page::new(topic, says.trim_end()).shows("its form", &source.form(decl.span), None))
    }

    /// The words that `topic` means: by the whole name, else by its last part, `slice` for `text.slice`; `http.verifies`
    /// by the last part of a word of http.
    pub(super) fn find(&self, topic: &str) -> Vec<&Word> {
        let asks_a_note = topic.starts_with('@');
        let topic = topic.trim_start_matches('@').trim_end_matches("()");
        let all = || self.libraries.iter().flat_map(|l| &l.words);
        // `game.out` is `cli.out`, which game offers.
        let offered = self.libraries.iter().find_map(|l| {
            let rest = topic.strip_prefix(&l.name)?.strip_prefix('.')?;
            l.offers.iter().find(|o| o.rsplit('.').next() == rest.split('.').next())?;
            all().find(|w| w.name == rest)
        });
        // `kernel.irq` is the handler that kernel declares, though it offers a trigger of that name.
        let is_own = all().any(|w| w.full() == topic);
        if let Some(word) = offered.filter(|_| !is_own) {
            return vec![word];
        }
        let mut named: Vec<&Word> = all().filter(|w| w.name == topic || w.full() == topic).collect();
        // `page` of web is a kind and `@page` a note: where a name is both, the sign says which.
        let is_meant = |w: &&Word| (w.role == Role::Note) == asks_a_note;
        if named.iter().any(is_meant) {
            named.retain(is_meant);
        }
        if !named.is_empty() {
            return named;
        }
        let of = topic.split_once('.').filter(|(library, _)| self.libraries().any(|name| name == *library));
        let is_in = |w: &&Word| of.is_none_or(|(library, _)| w.library == library);
        let topic = of.map_or(topic, |(_, rest)| rest);
        all().filter(is_in).filter(|w| w.name.rsplit_once('.').is_some_and(|(_, last)| last == topic)).collect()
    }

    /// The `use` that brings a word, and what else does.
    fn brings(&self, word: &Word) -> String {
        if word.library == CORE {
            return "every program has it: it needs no `use`".into();
        }
        let handler = word.full();
        let also = self.libraries.iter().filter(|l| {
            l.offers
                .iter()
                .any(|o| handler == *o || handler.strip_prefix(o.as_str()).is_some_and(|r| r.starts_with('.')))
        });
        let also: Vec<String> = also.map(|l| format!("`use {};`", l.name)).collect();
        let line = format!("`use {};` brings it", word.library);
        if also.is_empty() { line } else { format!("{line}, and so does {}", also.join(", ")) }
    }
}

impl Library {
    fn read(libs: &LibPath, name: String) -> Option<Library> {
        let (mut sources, mut words, mut offers) = (Vec::new(), Vec::new(), Vec::new());
        // What `vocab.slg` declares is written by its bare name, what `contract.slg` does behind the library's.
        for (file, before) in [("vocab.slg", ""), ("contract.slg", name.as_str()), ("members.slg", "")] {
            let Some(source) = libs.text_of(&name, file).map(Source::of) else { continue };
            if file == "vocab.slg" {
                offers.extend(source.tree.uses.iter().map(|u| u.path.dotted()).filter(|p| p.contains('.')));
            }
            for decl in &source.tree.decls {
                source.words(&name, (sources.len(), before), decl, &mut words);
            }
            sources.push(source);
        }
        let says = sources.iter().map(Source::says).find(|s| !s.is_empty()).unwrap_or_default();
        (!words.is_empty()).then_some(Library { name, says, sources, words, offers })
    }

    fn page(&self, libs: &LibPath) -> Page {
        let line = |w: &Word| format!("  {:<10} {:<24} {}", w.role.name(), w.shown(), w.why.as_deref().unwrap_or(""));
        let (members, words): (Vec<&Word>, Vec<&Word>) = self.words.iter().partition(|w| w.role == Role::Member);
        let mut words: Vec<String> = words.into_iter().map(|w| line(w).trim_end().to_string()).collect();
        // The members of one type stand in one line.
        for of in members.chunk_by(|a, b| a.owner() == b.owner()) {
            let names: Vec<&str> = of.iter().filter_map(|w| w.name.rsplit('.').next()).collect();
            words.push(format!("  {:<10} {}", format!("of {}", of[0].owner()), names.join(" ")));
        }
        let offers: Vec<String> = self.offers.iter().map(|o| format!("  {:<10} {o}", "offers")).collect();
        let says = format!("{}\n\n{}", self.says, words.into_iter().chain(offers).collect::<Vec<_>>().join("\n"));
        let page = Page::new(&self.name, says.trim_start());
        let page = match self.name == CORE {
            true => page.and("every program has it: it needs no `use`"),
            false => page.and(format!("`use {};` brings it", self.name)),
        };
        // The word that has a program of its name is what the library is there for.
        let shown = self.words.iter().find_map(|w| Some((w, w.program(libs)?)));
        let page = match &shown {
            Some((_, (from, text))) => page.shows(format!("for example, {from}"), text, None),
            None => page,
        };
        match shown.map(|(w, _)| w).or(self.words.first()) {
            Some(word) => page.and(format!("one word of it: `spec-lang explain {}`", word.full())),
            None => page,
        }
    }
}

impl Role {
    fn name(self) -> &'static str {
        match self {
            Role::Note => "note",
            Role::Trigger => "trigger",
            Role::Kind => "kind",
            Role::Handler => "handler",
            Role::Operation => "operation",
            Role::Member => "member",
            Role::App => "app",
            Role::Type => "type",
            Role::Call => "call",
        }
    }
}

impl Source {
    fn of(text: String) -> Source {
        let (tree, _) = parse_all(FileId(0), &text);
        Source { text, tree }
    }

    /// The comment that the file begins with.
    fn says(&self) -> String {
        let lines = self.text.lines().map_while(|l| l.strip_prefix("//")).map(str::trim);
        lines.collect::<Vec<_>>().join("\n")
    }

    /// The words that `decl` is, by the name its user writes.
    fn words(&self, library: &str, (source, before): (usize, &str), decl: &Decl, out: &mut Vec<Word>) {
        let role = match decl.kind.dotted().as_str() {
            "note" if allows(decl).iter().any(|on| on == "on") => Role::Trigger,
            "note" => Role::Note,
            "kind" => Role::Kind,
            "handler" => Role::Handler,
            "app" => Role::App,
            // The rows of the core's members are of types that every program has, and none is `pub`.
            "type" if decl.is_pub || before.is_empty() && is_members(decl) => Role::Type,
            "fn" | "rule" | "task" | "const" if decl.is_pub => Role::Call,
            _ => return,
        };
        let name = match before {
            "" => decl.name.name.clone(),
            _ => format!("{before}.{}", decl.name.name),
        };
        let mut word = |name: String, role: Role, decl: &Decl| {
            out.push(Word { library: library.to_string(), name, role, why: self.why(decl), source, span: decl.span });
        };
        // `type List { .. }` of `members.slg` says what a value of it has, and declares no type.
        if role != Role::Type || decl.is_pub {
            word(name.clone(), role, decl);
        }
        if let (Role::Handler | Role::Type, Tail::Children(members)) = (role, &decl.tail) {
            let of = if role == Role::Handler { Role::Operation } else { Role::Member };
            for m in members {
                word(format!("{name}.{}", m.name.name), of, m);
            }
        }
    }

    /// Whether the comment above a row is a list of types, and `ty` one of them.
    fn is_of(&self, row: &Decl, ty: &str) -> bool {
        let before = self.text.get(..row.span.lo as usize).unwrap_or_default().trim_end();
        let Some(listed) = before.lines().last().and_then(|l| l.strip_prefix("// ")) else { return false };
        let names = listed.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty() && *w != "and");
        let is_type =
            |w: &str| w.starts_with(char::is_uppercase) || w.len() == 1 || w.ends_with(|c: char| c.is_ascii_digit());
        names.clone().all(is_type) && names.clone().any(|w| w == ty)
    }

    fn why(&self, decl: &Decl) -> Option<String> {
        decl.notes.iter().find(|n| n.path.dotted() == "why").and_then(|n| self.text_in(n))
    }

    /// The comment right above a declaration.
    fn above(&self, decl: &Decl) -> Option<String> {
        let before = self.text.get(..decl.span.lo as usize)?.lines().rev();
        let mut lines: Vec<&str> = before.map_while(|l| l.strip_prefix("//")).map(str::trim).collect();
        lines.reverse();
        (!lines.is_empty()).then(|| lines.join("\n"))
    }

    /// The text that a `@why` holds.
    fn text_in(&self, why: &Note) -> Option<String> {
        let said = self.text.get(why.span.lo as usize..why.span.hi as usize)?;
        let (from, to) = (said.find('"')?, said.rfind('"')?);
        Some(said.get(from + 1..to)?.replace("\\\"", "\""))
    }

    /// The declaration at `span` as its user needs it: the reasons and what is behind it left out, a type whole. The
    /// types of the file that it names come after it.
    fn form(&self, span: Span) -> String {
        let inside = |d: &'_ Decl| if let Tail::Children(all) = &d.tail { all.clone() } else { Vec::new() };
        let all = self.tree.decls.iter().flat_map(|d| std::iter::once(d.clone()).chain(inside(d)));
        let Some(decl) = all.into_iter().find(|d| d.span == span) else { return String::new() };
        let mut named = BTreeSet::from([decl.name.name.clone()]);
        let mut forms = vec![self.outline(&decl)];
        let mut at = 0;
        while let Some(form) = forms.get(at).cloned() {
            for ty in self.tree.decls.iter().filter(|d| d.kind.dotted() == "type" && !is_members(d)) {
                if !named.contains(&ty.name.name) && stands_in(&form, &ty.name.name) {
                    named.insert(ty.name.name.clone());
                    forms.push(self.outline(ty));
                }
            }
            at += 1;
        }
        forms.join("\n")
    }

    fn outline(&self, decl: &Decl) -> String {
        let mut cuts = Vec::new();
        self.cuts(decl, &mut cuts);
        cuts.sort_by_key(|(span, _)| span.lo);
        let mut text = String::new();
        let mut at = decl.span.lo;
        for (span, instead) in cuts {
            text.push_str(self.text.get(at as usize..span.lo as usize).unwrap_or(""));
            text.push_str(instead);
            at = span.hi;
        }
        text.push_str(self.text.get(at as usize..decl.span.hi as usize).unwrap_or(""));
        format(FileId(0), &text).unwrap_or(text)
    }

    /// The parts of `decl` that its form leaves out, and what stands there instead.
    fn cuts(&self, decl: &Decl, out: &mut Vec<(Span, &'static str)>) {
        let is_plain = |n: &Note| ["why", "cases"].contains(&n.path.dotted().as_str());
        out.extend(decl.notes.iter().filter(|n| is_plain(n)).map(|n| (n.span, "")));
        match &decl.tail {
            Tail::Semi => {}
            Tail::Children(children) => children.iter().for_each(|child| self.cuts(child, out)),
            Tail::Body(_) if decl.kind.dotted() == "type" => {}
            Tail::Body(body) => {
                let start = match body {
                    Body::Foreign { lang, .. } => lang.span.lo,
                    Body::Value(value) => value.span().lo,
                    Body::Machine(block) => block.span.lo,
                };
                let before = self.text.get(..start as usize).and_then(|t| t.rfind('=')).unwrap_or(start as usize);
                out.push((Span { lo: before as u32, ..decl.span }, ";"));
            }
        }
    }
}

/// Whether `d` is a row of `members.slg`: `type List { .. }`.
fn is_members(d: &Decl) -> bool {
    !d.is_pub && matches!(d.tail, Tail::Children(_))
}

/// Whether a program cannot write the type of a row of `members.slg`. The toolchain is asked, so no list here has to
/// know which types it has.
fn is_unknown(row: &Decl) -> bool {
    let args = vec!["Int"; row.generics.as_ref().map_or(0, Vec::len)].join(", ");
    let args = if args.is_empty() { args } else { format!("[{args}]") };
    let text = format!("fn given(x: {}{args}) -> Int = 1;", row.name.name);
    said_of_text(&text, "E-NAME-UNKNOWN").is_some()
}

/// What a note or a kind says it may stand on.
fn allows(decl: &Decl) -> Vec<String> {
    let note = decl.notes.iter().find(|n| n.path.dotted() == "allows");
    let args = note.and_then(|n| n.args.as_ref()).into_iter().flatten();
    args.filter_map(|a| if let ExprKind::Name(name) = &a.value.kind { Some(name.clone()) } else { None }).collect()
}

impl Word {
    pub(super) fn is_of_core(&self) -> bool {
        self.library == CORE
    }

    pub(super) fn is_a_note(&self) -> bool {
        matches!(self.role, Role::Note | Role::Trigger)
    }

    /// With its library: `cli.out.line`, `text.slice`.
    pub(super) fn full(&self) -> String {
        match self.name.strip_prefix(&self.library) {
            Some(rest) if rest.starts_with('.') => self.name.clone(),
            _ => format!("{}.{}", self.library, self.name),
        }
    }

    /// The type of a member, the handler of an operation.
    fn owner(&self) -> &str {
        self.name.rsplit_once('.').map_or("", |(owner, _)| owner)
    }

    fn shown(&self) -> String {
        if matches!(self.role, Role::Note) { format!("@{}", self.name) } else { self.name.clone() }
    }

    fn says(&self) -> String {
        self.why.clone().unwrap_or_else(|| match self.role {
            Role::Member => format!("what a `{}` has", self.owner()),
            Role::Operation => format!("what the handler `{}` does", self.owner()),
            Role::App => format!("the shape of an app of {}", self.library),
            role => format!("a {} of {}", role.name(), self.library),
        })
    }

    /// How a word that a program writes in another way than it is declared stands there: a note by its first parameters.
    fn written(&self, form: &str) -> Option<String> {
        let (tree, _) = parse_all(FileId(0), form);
        let decl = tree.decls.first()?;
        let params: Vec<&str> = decl.params.iter().flatten().map(|p| p.name.name.as_str()).collect();
        let args = if params.is_empty() { String::new() } else { format!("({})", params.join(", ")) };
        let on = allows(decl);
        match self.role {
            Role::Trigger => Some(format!("a rule says `@on({}{args})`", self.name)),
            Role::Note if !on.is_empty() => Some(format!("`@{}{args}` stands on: {}", self.name, on.join(", "))),
            Role::App => {
                Some(format!("the name of an app is yours: `app Mine(..)`, and `{}` is written nowhere", self.name))
            }
            _ => None,
        }
    }

    /// The program that its library has for it: that of the suite which goes by its name, `call.slg` for `http.call`.
    fn program(&self, libs: &LibPath) -> Option<(String, String)> {
        let path = format!("libs/{}/tests/{}.slg", self.library, self.name.rsplit('.').next()?);
        let own = libs.suite_of(&self.library).into_iter().find(|(from, _)| *from == path);
        own.or_else(|| PROGRAMS.iter().find(|(from, _)| *from == path).map(|(_, text)| (path, text.to_string())))
            .filter(|(_, text)| text.lines().count() <= LONG && self.is_used_in(text))
    }

    /// The program that its library has for it, else the smallest that uses it, and a title that says where it is from: of
    /// the library's suite, else of the toolchain's. Of a long one the smallest declaration that uses it.
    fn example(&self, libs: &LibPath) -> Option<(String, String)> {
        if let Some((from, text)) = self.program(libs) {
            return Some((format!("for example, {from}"), text.trim_end().to_string()));
        }
        let own = libs.suite_of(&self.library);
        let own = own.iter().map(|(path, text)| (path.clone(), text.as_str())).collect::<Vec<_>>();
        let with = PROGRAMS.iter().map(|(path, text)| (path.to_string(), *text));
        let lessons = LESSONS.iter().map(|(file, text)| (format!("docs/learn/{file}"), *text));
        let words = words().filter_map(|w| Some((format!("from `explain {w}`"), word(w)?.form)));
        let mut all: Vec<(String, &str)> = own.into_iter().chain(with).chain(lessons).chain(words).collect();
        all.sort_by_key(|(_, text)| text.len());
        // Two lessons are red on purpose, and say where.
        let is_green = |text: &str| !text.contains("//~");
        // The name of an app is its author's: `app Server(..)` in a module that uses http is an `Http`.
        let last = if self.role == Role::App { "app" } else { self.name.rsplit('.').next().unwrap_or(&self.name) };
        let fits =
            |text: &str| text.contains(last) && is_green(text) && self.is_used_in(text) && stands_alone(text, libs);
        let (from, text) = all.into_iter().find(|(_, text)| fits(text))?;
        match self.part_of(text).filter(|_| text.lines().count() > LONG) {
            Some(part) => Some((format!("for example, a part of {from}"), part)),
            None => Some((format!("for example, {from}"), text.trim_end().to_string())),
        }
    }

    /// The smallest declaration of a program that uses it.
    fn part_of(&self, text: &str) -> Option<String> {
        let (tree, _) = parse_all(FileId(0), text);
        let all = tree.decls.iter().filter_map(|d| text.get(d.span.lo as usize..d.span.hi as usize));
        all.filter(|part| self.stands_in(part)).min_by_key(|part| part.len()).map(str::to_string)
    }

    fn is_used_in(&self, text: &str) -> bool {
        let (tree, _) = parse_all(FileId(0), text);
        let is_there = self.library == CORE || tree.uses.iter().any(|u| u.path.dotted() == self.library);
        is_there && self.stands_in(text)
    }

    /// Whether some declarations use it, the library being there.
    fn stands_in(&self, text: &str) -> bool {
        let (tree, _) = parse_all(FileId(0), text);
        let code = lines_of_code(text).collect::<Vec<_>>().join("\n");
        let name = self.name.as_str();
        match self.role {
            Role::Note => stands_in(&code, &format!("@{name}")),
            Role::Trigger => stands_in(&code, &format!("@on({name}")),
            Role::Kind => tree.decls.iter().any(|d| d.kind.dotted() == name),
            Role::App => tree.decls.iter().any(|d| d.kind.dotted() == "app"),
            Role::Handler => code.split(name).skip(1).any(|rest| rest.starts_with('.')) && stands_in(&code, name),
            // The value it is asked of has a name of its own.
            Role::Member => stands_in(&code, &name[self.owner().len()..]),
            // A name that the program declares is its own.
            Role::Type | Role::Call if tree.decls.iter().any(|d| d.name.name == name) => false,
            Role::Operation | Role::Type | Role::Call => stands_in(&code, name),
        }
    }
}

/// Whether every `use` of the program is one of a library: then its one file is all of it.
fn stands_alone(text: &str, libs: &LibPath) -> bool {
    let (tree, _) = parse_all(FileId(0), text);
    let is_library = |path: &str| path.split('.').next().is_some_and(|name| libs.find(name).is_some());
    tree.uses.iter().all(|u| is_library(&u.path.dotted()))
}

/// Whether `what` stands in `code` as a word of its own, and no part of a longer one.
fn stands_in(code: &str, what: &str) -> bool {
    let goes_on = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    code.match_indices(what).any(|(at, _)| {
        let before = goes_on(what.chars().next()) && goes_on(code[..at].chars().next_back());
        !before && !goes_on(code[at + what.len()..].chars().next())
    })
}
