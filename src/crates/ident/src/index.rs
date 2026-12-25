//! Every declaration of a program, with its identity and its hashes.

use crate::hash::Parts;
use crate::lexed::Lexed;
use crate::pieces::{Context, Piece};
use crate::scope::Scope;
use crate::{Handle, HandleError, Hash, Moves, Prefix, Space, iface};
use spec_lang_check::effects;
use spec_lang_ir::refs::decl_refs;
use spec_lang_ir::*;
use spec_lang_world::parallel::each;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

/// So many declarations take about as long as it takes to begin a thread.
const LOT: usize = 16;
/// How the part of a hash begins that says which declaration is named.
const NAMED: &[u8] = b"@";

/// One declaration.
#[derive(Clone, Debug)]
pub struct DeclEntry {
    pub r: DeclRef,
    /// `todo.board.done`, as it is called today.
    pub name: String,
    /// The name it keeps when it is renamed or moved ([`Moves`]).
    pub id: String,
    pub body: Hash,
    pub iface: Hash,
    pub text: Hash,
    /// [`DeclEntry::body`] without its `@cases`: all that shows when somebody else calls, reads or draws it.
    pub runs: Hash,
    /// How long it is, notes included, in words of the grammar.
    pub lexemes: usize,
    /// What [`DeclEntry::body`] is the hash of, and which declarations it names, in order.
    says: Parts,
    pub(crate) mentions: Vec<DeclRef>,
}

impl DeclEntry {
    /// `b:`, or `l:` for a law and `t:` for a test.
    pub fn handle(&self) -> Handle {
        let space = match self.r {
            DeclRef::Law(_) => Space::Law,
            DeclRef::Test(_) => Space::Test,
            _ => Space::Body,
        };
        Handle { space, hash: self.body }
    }

    pub fn iface_handle(&self) -> Handle {
        Handle { space: Space::Iface, hash: self.iface }
    }

    /// Whether the two bodies say the same but for which declarations they name.
    pub(crate) fn is_shaped_as(&self, other: &DeclEntry) -> bool {
        let is_said = |part: &&[u8]| !part.starts_with(NAMED);
        self.says.iter().filter(is_said).eq(other.says.iter().filter(is_said))
    }
}

/// Every declaration, in module order, then source order. The core library has no text and is not in it.
#[derive(Clone, Debug)]
pub struct Index {
    pub decls: Vec<DeclEntry>,
    by_ref: BTreeMap<DeclRef, usize>,
    by_name: BTreeMap<String, usize>,
    by_id: BTreeMap<String, usize>,
    /// The places in the order of the program's tables; and of each place, which one it is there.
    order: Vec<usize>,
    rank: Vec<usize>,
    /// The places of what each declaration names, itself apart. By its own place.
    reach: Vec<Vec<usize>>,
    /// The same backwards, once somebody asks: the places of what names it.
    named_by: OnceLock<Vec<Vec<usize>>>,
    /// Name and hash.
    libraries: Vec<(String, Hash)>,
}

impl Index {
    pub fn of(p: &Program, moves: &Moves) -> Index {
        let ids = Identities::of(p, moves);
        let (fns, rules) = effects::infer(p);
        let scopes: Vec<Scope<'_>> = p.modules.iter().skip(1).map(|m| Scope::of(p, m)).collect();
        let in_scopes = p.modules.iter().skip(1).zip(&scopes);
        let all: Vec<(&Scope<'_>, DeclRef)> =
            in_scopes.flat_map(|(m, scope)| m.decls.iter().map(move |d| (scope, *d))).collect();
        let decls = each(&all, LOT, |(scope, d)| {
            let inferred = match d {
                DeclRef::Fn(f) => fns.get(f.index()),
                DeclRef::Rule(r) => rules.get(r.index()),
                _ => None,
            };
            ids.entry(p, &Context { names: &p.names, of_language: &p.of_language, scope }, *d, inferred)
        });
        let mut refs = decl_refs(p);
        let by_ref: BTreeMap<DeclRef, usize> = decls.iter().enumerate().map(|(i, d)| (d.r, i)).collect();
        let reach = decls.iter().map(|d| {
            let mut named = refs.remove(&d.r).unwrap_or_default();
            // A rule set named in a `Trace[...]`, and an effect of a `@uses`, are in the text and not in the IR.
            named.extend(d.mentions.iter().copied());
            named.iter().filter_map(|to| by_ref.get(to).copied()).collect()
        });
        let reach = reach.collect();
        let order: Vec<usize> = by_ref.values().copied().collect();
        let mut rank = vec![0; order.len()];
        order.iter().enumerate().for_each(|(i, at)| rank[*at] = i);
        Index {
            order,
            rank,
            by_ref,
            by_name: decls.iter().enumerate().map(|(i, d)| (d.name.clone(), i)).collect(),
            by_id: decls.iter().enumerate().map(|(i, d)| (d.id.clone(), i)).collect(),
            libraries: ids.libraries.iter().map(|(name, hash)| (name.to_string(), *hash)).collect(),
            decls,
            reach,
            named_by: OnceLock::new(),
        }
    }

    pub fn get(&self, d: DeclRef) -> Option<&DeclEntry> {
        self.decls.get(self.place(d)?)
    }

    /// Where a declaration is in [`Index::decls`].
    pub fn place(&self, d: DeclRef) -> Option<usize> {
        self.by_ref.get(&d).copied()
    }

    /// By its whole name today.
    pub fn by_name(&self, name: &str) -> Option<&DeclEntry> {
        self.decls.get(*self.by_name.get(name)?)
    }

    pub fn by_id(&self, id: &str) -> Option<&DeclEntry> {
        self.decls.get(*self.by_id.get(id)?)
    }

    /// The declarations a written handle names, `b:41f0` or `i:22c1`: several when they say the same.
    pub fn by_handle(&self, handle: &str) -> Result<Vec<&DeclEntry>, HandleError> {
        let prefix: Prefix = handle.parse()?;
        prefix.find(self.decls.iter().flat_map(|d| [(d.handle(), d), (d.iface_handle(), d)]))
    }

    pub(crate) fn id_of(&self, d: DeclRef) -> Option<&str> {
        self.get(d).map(|e| e.id.as_str())
    }

    /// Everything `roots` lean on, themselves included, in the order of the program's tables.
    pub fn reached(&self, roots: &[DeclRef]) -> Vec<&DeclEntry> {
        self.places(roots).into_iter().map(|at| &self.decls[at]).collect()
    }

    /// [`Index::reached`], each by its place in [`Index::decls`].
    pub fn places(&self, roots: &[DeclRef]) -> Vec<usize> {
        let mut ranks = Vec::new();
        self.walk(roots, &self.reach, |at| ranks.push(self.rank[at]));
        ranks.sort_unstable();
        ranks.into_iter().map(|i| self.order[i]).collect()
    }

    /// Everything that leans on `d`, itself included: whatever has it among what it [`Index::reached`].
    pub fn leaning_on(&self, d: DeclRef) -> BTreeSet<DeclRef> {
        let mut found = BTreeSet::new();
        self.walk(&[d], self.named_by(), |at| found.extend([self.decls[at].r]));
        found
    }

    /// By its place, how many names lead at least from each declaration to one of `places`: 0 from that one itself.
    /// `None`: nothing it leans on is among them.
    pub fn steps_to(&self, places: &[usize]) -> Vec<Option<u32>> {
        let mut steps = vec![None; self.decls.len()];
        let (mut open, mut n) = (places.to_vec(), 0);
        while !open.is_empty() {
            open.retain(|at| steps[*at].is_none());
            open.iter().for_each(|at| steps[*at] = Some(n));
            open = open.iter().flat_map(|at| &self.named_by()[*at]).copied().collect();
            n += 1;
        }
        steps
    }

    fn named_by(&self) -> &[Vec<usize>] {
        self.named_by.get_or_init(|| {
            let mut named_by = vec![Vec::new(); self.decls.len()];
            for (from, to) in self.reach.iter().enumerate() {
                to.iter().for_each(|to| named_by[*to].push(from));
            }
            named_by
        })
    }

    /// Meets each place once that `roots` lead to, themselves included.
    fn walk(&self, roots: &[DeclRef], to: &[Vec<usize>], mut meet: impl FnMut(usize)) {
        let mut seen = vec![false; self.decls.len()];
        let mut open: Vec<usize> = roots.iter().filter_map(|d| self.place(*d)).collect();
        while let Some(at) = open.pop() {
            if !std::mem::replace(&mut seen[at], true) {
                meet(at);
                open.extend(to[at].iter().filter(|to| !seen[**to]));
            }
        }
    }

    /// [`Index::reached`] by identity, each with its body's hash. When all of it is unchanged, so is what `roots` mean.
    pub fn closure(&self, roots: &[DeclRef]) -> BTreeMap<String, Hash> {
        self.reached(roots).into_iter().map(|e| (e.id.clone(), e.body)).collect()
    }

    /// The whole program, in whatever order its files and declarations stand.
    pub fn program(&self) -> Handle {
        let texts: BTreeMap<&str, Hash> = self.decls.iter().map(|d| (d.id.as_str(), d.text)).collect();
        let libraries: BTreeMap<&str, Hash> = self.libraries.iter().map(|(name, h)| (name.as_str(), *h)).collect();
        let parts: Vec<&[u8]> = [&texts, &libraries]
            .into_iter()
            .flat_map(|all| {
                // An empty part ends each of the two lists.
                all.iter().flat_map(|(name, h)| [name.as_bytes(), h.0.as_slice()]).chain([b"".as_slice()])
            })
            .collect();
        Handle { space: Space::Program, hash: Hash::of(parts) }
    }
}

/// What a hash calls each thing it mentions.
#[derive(Debug)]
pub(crate) struct Identities<'p> {
    ids: BTreeMap<DeclRef, String>,
    modules: Vec<&'p str>,
    libraries: BTreeMap<&'p str, Hash>,
}

impl<'p> Identities<'p> {
    fn of(p: &'p Program, moves: &Moves) -> Self {
        let decls = p.modules.iter().flat_map(|m| m.decls.iter().copied());
        let id = |d: DeclRef| moves.id_of(&p.qualified(p.info(d)));
        // A part of a use of a kind goes with the use. The state that has the name of a type says what it is.
        let part = |d: DeclRef, x: &Expansion| match (x.decl(), &p.info(d).origin) {
            (Some(of), _) if of == d => id(d),
            (Some(of), Some(o)) if o.role.is_empty() => format!("{}#{}", id(of), p.kind_of(d)),
            (Some(of), Some(o)) => format!("{}.{}", id(of), o.role),
            _ => id(d),
        };
        Identities {
            ids: decls.map(|d| (d, p.expansion(d).map_or_else(|| id(d), |x| part(d, x)))).collect(),
            modules: p.modules.iter().map(|m| m.name.as_str()).collect(),
            libraries: p.libraries.iter().map(|l| (l.name.as_str(), Hash(l.hash))).collect(),
        }
    }

    /// Those that `index` gives the declarations of its program.
    pub(crate) fn known(p: &'p Program, index: &Index) -> Self {
        let decls = p.modules.iter().flat_map(|m| m.decls.iter().copied());
        let id = |d: DeclRef| index.id_of(d).map_or_else(|| p.qualified(p.info(d)), str::to_string);
        Identities { ids: decls.map(|d| (d, id(d))).collect(), ..Identities::of(p, &Moves::default()) }
    }

    pub(crate) fn id(&self, d: DeclRef) -> &str {
        self.ids.get(&d).map_or("", String::as_str)
    }

    /// Pieces as the parts of a hash: a letter for the kind of each, then itself. `own` is the declaration
    /// they are of, which goes without its name: it keeps its hash when it is called something else.
    pub(crate) fn encode(&self, pieces: &[Piece<'p>], own: DeclRef) -> Parts {
        let mut parts = Parts::default();
        for piece in pieces {
            self.shape(piece, own, &mut parts);
            self.target(piece, own, &mut parts);
        }
        parts
    }

    /// A piece without which declaration it mentions.
    fn shape(&self, piece: &Piece<'p>, own: DeclRef, out: &mut Parts) {
        match piece {
            Piece::Text(text) => out.push(&[b"w", text.as_bytes()]),
            Piece::Local(n) => out.push(&[b"%", n.to_string().as_bytes()]),
            Piece::Decl(d) if *d == own => out.push(&[b"="]),
            Piece::Decl(_) => out.push(&[b"$"]),
            Piece::Variant(_, name) => out.push(&[b"#", name.as_bytes()]),
            Piece::Module(m) => out.push(&[b"m", self.modules.get(m.index()).unwrap_or(&"").as_bytes()]),
            Piece::Library(name) => out.push(&[b"l", self.libraries.get(name).map_or(&[], |h| h.0.as_slice())]),
        }
    }

    /// The declaration a piece mentions, by its identity.
    fn target(&self, piece: &Piece<'p>, own: DeclRef, out: &mut Parts) {
        if let Some(d) = mentioned(piece).filter(|d| *d != own) {
            out.push(&[NAMED, self.id(d).as_bytes()]);
        }
    }

    fn entry(&self, p: &'p Program, cx: &Context<'p>, d: DeclRef, inferred: Option<&effects::Effects>) -> DeclEntry {
        let info = p.info(d);
        let lexed = Lexed::of(p, d);
        let mut pieces = lexed.but(&["why"], cx);
        if let DeclRef::App(a) = d
            && let Some(library) = &p.app(a).shape
        {
            // What an app with a library's shape means is the library's to say, and no word of it need show that.
            pieces.push(Piece::Library(library));
        }
        if let Some(origin) = &info.origin {
            // The parts of one use of a kind have one text. The kind, a word of it, is among the pieces.
            pieces.push(Piece::Text(origin.role.as_str().into()));
            pieces.push(Piece::Text(p.kind_of(d).into()));
        }
        let runs = lexed.has("cases").then(|| self.encode(&lexed.but(&["why", "cases"], cx), d).hash());
        // The state that has the name of a type is found as its own, and the name alone is the type.
        let twin = info.origin.as_ref().is_some_and(|o| o.role.is_empty()) && p.is_part(d);
        let name = if twin { format!("{}#{}", p.qualified(info), p.kind_of(d)) } else { p.qualified(info) };
        let id = self.id(d).to_string();
        let says = self.encode(&pieces, d);
        let body = says.hash();
        let iface = iface::interface(p, self, cx, &lexed, d, inferred).map_or(body, |parts| parts.hash());
        let why: Vec<&[u8]> = lexed.why().map(str::as_bytes).collect();
        DeclEntry {
            r: d,
            iface: Hash::of([id.as_bytes(), &iface.0]),
            text: Hash::of([name.as_bytes(), &body.0].into_iter().chain(why)),
            name,
            id,
            body,
            runs: runs.unwrap_or(body),
            lexemes: lexed.count(),
            says,
            mentions: pieces.iter().filter_map(mentioned).filter(|m| *m != d).collect(),
        }
    }
}

fn mentioned(piece: &Piece<'_>) -> Option<DeclRef> {
    match piece {
        Piece::Decl(d) => Some(*d),
        Piece::Variant(t, _) => Some(DeclRef::Type(*t)),
        _ => None,
    }
}
