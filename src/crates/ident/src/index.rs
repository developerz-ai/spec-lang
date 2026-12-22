//! Every declaration of a program, with its identity and its hashes.

use crate::lexed::Lexed;
use crate::pieces::{Context, Piece};
use crate::scope::Scope;
use crate::{Handle, HandleError, Hash, Moves, Prefix, Space, iface};
use spec_lang_check::effects;
use spec_lang_ir::refs::decl_refs;
use spec_lang_ir::*;
use std::collections::{BTreeMap, BTreeSet};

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
    /// [`DeclEntry::body`] without which declarations it names, and these in order.
    pub(crate) shape: Hash,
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
}

/// Every declaration, in module order, then source order. The core library has no text and is not in it.
#[derive(Clone, Debug)]
pub struct Index {
    pub decls: Vec<DeclEntry>,
    by_ref: BTreeMap<DeclRef, usize>,
    by_name: BTreeMap<String, usize>,
    by_id: BTreeMap<String, usize>,
    /// What each declaration names, itself apart.
    reach: BTreeMap<DeclRef, BTreeSet<DeclRef>>,
    /// Name and hash.
    libraries: Vec<(String, Hash)>,
}

impl Index {
    pub fn of(p: &Program, moves: &Moves) -> Index {
        let ids = Identities::of(p, moves);
        let (fns, rules) = effects::infer(p);
        let mut decls = Vec::new();
        for m in p.modules.iter().skip(1) {
            let scope = Scope::of(p, m);
            let cx = Context { names: &p.names, scope: &scope };
            for &d in &m.decls {
                let inferred = match d {
                    DeclRef::Fn(f) => fns.get(f.index()),
                    DeclRef::Rule(r) => rules.get(r.index()),
                    _ => None,
                };
                decls.push(ids.entry(p, &cx, d, inferred));
            }
        }
        let mut reach = decl_refs(p);
        for d in &decls {
            // A rule set named in a `Trace[...]`, and an effect of a `@uses`, are in the text and not in the IR.
            reach.entry(d.r).or_default().extend(d.mentions.iter().copied());
        }
        Index {
            by_ref: decls.iter().enumerate().map(|(i, d)| (d.r, i)).collect(),
            by_name: decls.iter().enumerate().map(|(i, d)| (d.name.clone(), i)).collect(),
            by_id: decls.iter().enumerate().map(|(i, d)| (d.id.clone(), i)).collect(),
            libraries: ids.libraries.iter().map(|(name, hash)| (name.to_string(), *hash)).collect(),
            decls,
            reach,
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
        let mut seen: BTreeSet<DeclRef> = roots.iter().copied().collect();
        let mut open: Vec<DeclRef> = roots.to_vec();
        while let Some(d) = open.pop() {
            let next = self.reach.get(&d).into_iter().flatten().filter(|to| seen.insert(**to));
            open.extend(next.copied().collect::<Vec<_>>());
        }
        seen.into_iter().filter_map(|d| self.get(d)).collect()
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
        Identities {
            ids: decls.map(|d| (d, moves.id_of(&p.qualified(p.info(d))))).collect(),
            modules: p.modules.iter().map(|m| m.name.as_str()).collect(),
            libraries: p.libraries.iter().map(|l| (l.name.as_str(), Hash(l.hash))).collect(),
        }
    }

    pub(crate) fn id(&self, d: DeclRef) -> &str {
        self.ids.get(&d).map_or("", String::as_str)
    }

    /// Pieces as the parts of a hash: a letter for the kind of each, then itself. `own` is the declaration
    /// they are of, which goes without its name: it keeps its hash when it is called something else.
    pub(crate) fn encode(&self, pieces: &[Piece<'p>], own: DeclRef) -> Vec<Vec<u8>> {
        pieces.iter().flat_map(|piece| self.shape(piece, own).into_iter().chain(self.target(piece, own))).collect()
    }

    /// A piece without which declaration it mentions.
    fn shape(&self, piece: &Piece<'p>, own: DeclRef) -> Vec<Vec<u8>> {
        let part = |kind: u8, text: &[u8]| vec![[&[kind], text].concat()];
        match piece {
            Piece::Text(text) => part(b'w', text.as_bytes()),
            Piece::Local(n) => part(b'%', n.to_string().as_bytes()),
            Piece::Decl(d) if *d == own => part(b'=', b""),
            Piece::Decl(_) => part(b'$', b""),
            Piece::Variant(_, name) => part(b'#', name.as_bytes()),
            Piece::Module(m) => part(b'm', self.modules.get(m.index()).unwrap_or(&"").as_bytes()),
            Piece::Library(name) => part(b'l', self.libraries.get(name).map_or(&[], |h| h.0.as_slice())),
        }
    }

    /// The declaration a piece mentions, by its identity.
    fn target(&self, piece: &Piece<'p>, own: DeclRef) -> Option<Vec<u8>> {
        mentioned(piece).filter(|d| *d != own).map(|d| [b"@", self.id(d).as_bytes()].concat())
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
        let runs = lexed.has("cases").then(|| hash(&self.encode(&lexed.but(&["why", "cases"], cx), d)));
        let name = p.qualified(info);
        let id = self.id(d).to_string();
        let encoded = self.encode(&pieces, d);
        let body = hash(&encoded);
        let iface = iface::interface(p, self, cx, &lexed, d, inferred).unwrap_or(encoded);
        let shape: Vec<Vec<u8>> = pieces.iter().flat_map(|x| self.shape(x, d)).collect();
        let why: Vec<&[u8]> = lexed.why().map(str::as_bytes).collect();
        DeclEntry {
            r: d,
            iface: Hash::of([id.as_bytes(), &hash(&iface).0]),
            text: Hash::of([name.as_bytes(), &body.0].into_iter().chain(why)),
            name,
            id,
            body,
            runs: runs.unwrap_or(body),
            lexemes: lexed.count(),
            shape: hash(&shape),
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

fn hash(parts: &[Vec<u8>]) -> Hash {
    Hash::of(parts.iter().map(Vec::as_slice))
}
