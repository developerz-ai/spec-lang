//! Thousands of random requests on the programs of the repository. One that is accepted makes a program that parses,
//! checks and is in the one layout, and changes nothing but what it names. One that is refused changes nothing.
//!
//! The oracle reads the texts before and after by itself: words are compared with words, and what [`super::super`]
//! says of its own work ([`crate::edit::Proposal::targets`]) is not asked.

use crate::edit::part::{Kind, Part, Parts};
use crate::edit::request::{Change, Edit, Place, Request};
use crate::edit::tree::{At, Found, Tree, lexemes};
use crate::edit::{Accepted, Refused, accept, rename::slots, step};
use crate::{Loaded, Overlay, Project};
use spec_lang_cache::Store;
use spec_lang_check::lint;
use spec_lang_ir::NameTarget;
use spec_lang_syntax::{FileId, format};
use spec_lang_testing::{Config, run_all};
use spec_lang_types::Checked;
use spec_lang_wire::shown;
use spec_lang_world::{Rng, seed_for};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Requests a program, unless `SPEC_LANG_EDITS` says how many.
const REQUESTS: u64 = 45;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn programs() -> Vec<PathBuf> {
    let repo = repo();
    let mut all: Vec<PathBuf> =
        std::fs::read_dir(repo.join("src/corpus")).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_dir()).collect();
    all.extend(["pocs/todo-app/src", "pocs/platformer/src"].map(|p| repo.join(p)));
    all.sort();
    assert!(all.len() > 200, "found only {} programs", all.len());
    all
}

/// How many requests of each operation were asked and accepted.
type Tally = BTreeMap<String, (u32, u32)>;

#[test]
fn an_accepted_edit_changes_what_it_names_and_a_refused_one_nothing() {
    let count = std::env::var("SPEC_LANG_EDITS").ok().and_then(|n| n.parse().ok()).unwrap_or(REQUESTS);
    let (programs, next) = (programs(), AtomicUsize::new(0));
    let (tally, wrong) = (Mutex::new(Tally::new()), Mutex::new(Vec::new()));
    let jobs = std::thread::available_parallelism().map_or(4, usize::from).min(8);
    std::thread::scope(|s| {
        for _ in 0..jobs {
            s.spawn(|| {
                spec_lang_world::stack::with_stack(|| {
                    while let Some(dir) = programs.get(next.fetch_add(1, Ordering::Relaxed)) {
                        let (t, w) = on(dir, count);
                        wrong.lock().unwrap().extend(w);
                        for (op, (asked, accepted)) in t {
                            let all = &mut *tally.lock().unwrap();
                            let sum = all.entry(op).or_default();
                            *sum = (sum.0 + asked, sum.1 + accepted);
                        }
                    }
                });
            });
        }
    });
    let (tally, wrong) = (tally.into_inner().unwrap(), wrong.into_inner().unwrap());
    let shown: String = tally.iter().map(|(op, (asked, accepted))| format!("{op}: {accepted} of {asked}\n")).collect();
    println!("{shown}");
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong[..wrong.len().min(6)].join("\n\n"));
    for (op, (asked, accepted)) in &tally {
        assert!(accepted * 20 > *asked, "too few to say anything: {op} accepted {accepted} of {asked}");
    }
}

fn on(dir: &Path, count: u64) -> (Tally, Vec<String>) {
    let project = Project::open(dir).unwrap();
    // The program as it is, and with comments all over it.
    let bases = [Overlay::new(), commented(&project)].map(|unwritten| {
        let (tree, loaded) = (Tree::of(&project.texts(&unwritten)), project.check(&unwritten).unwrap());
        (unwritten, Before { tree, loaded })
    });
    let (mut tally, mut wrong) = (Tally::new(), Vec::new());
    // Where the program lies in the repository, never where the repository lies: the same requests on every machine.
    let name = shown(dir.strip_prefix(repo()).unwrap());
    for i in 0..count {
        let mut rng = Rng::new(seed_for(0, &name, i));
        let (unwritten, before) = &bases[rng.below(2) as usize];
        let several = if rng.chance(1, 4) { rng.between(2, 3) } else { 1 };
        let edits: Vec<Edit> = (0..several).filter_map(|_| before.any_edit(&mut rng)).collect();
        if edits.is_empty() {
            continue;
        }
        let ops: Vec<&str> = edits.iter().map(|e| op(&e.change)).collect();
        let request = Request { edits: edits.clone(), ..Request::default() };
        assert_eq!(Request::read(&request.json()), Ok(request.clone()));
        let came = accept(&project, unwritten, &request, &Store::Off);
        let row = tally.entry(if ops.len() == 1 { ops[0].to_string() } else { "several".into() }).or_default();
        row.0 += 1;
        let result = match came {
            Err(Refused { errors, .. }) if errors.is_empty() => Err("refused without a reason".to_string()),
            Err(_) | Ok(Accepted { after: Err(_), .. }) => continue,
            Ok(Accepted { proposal, after: Ok(after), .. }) => {
                row.1 += 1;
                before.compare(&project, &request, &proposal.edits, &after)
            }
        };
        if let Err(why) = result {
            wrong.push(format!("{name} {i}: {why}\n{:#?}", request.edits));
        }
    }
    (tally, wrong)
}

/// Every text of the project with a comment behind or below one line in four.
fn commented(project: &Project) -> Overlay {
    let mut rng = Rng::new(7);
    let mut count = 0;
    let mut one = |text: &String| {
        let mut out = String::new();
        for line in text.lines() {
            count += 1;
            let how = if line.contains("//") { 0 } else { rng.below(8) };
            out += &match how {
                1 => format!("{line} // c{count}\n"),
                2 => format!("{line}\n// c{count}\n"),
                _ => format!("{line}\n"),
            };
        }
        format(FileId(0), &out).unwrap()
    };
    project.texts(&Overlay::new()).iter().map(|(path, text)| (path.clone(), Some(one(text)))).collect()
}

fn op(change: &Change) -> &'static str {
    match change {
        Change::Replace { at: None, .. } => "replace a declaration",
        Change::Replace { at: Some(_), .. } => "replace a part",
        Change::Add { place: None, .. } => "add",
        Change::Add { place: Some(_), .. } => "add at a place",
        Change::Create { .. } => "create",
        Change::Remove { at: None } => "remove a declaration",
        Change::Remove { at: Some(_) } => "remove a part",
        Change::Move { .. } => "move to a module",
        Change::Shift { at: None, .. } => "move a declaration beside another",
        Change::Shift { at: Some(_), .. } => "move a part",
        Change::Rename { at: None, .. } => "rename a declaration",
        Change::Rename { at: Some(_), .. } => "rename what it binds",
        Change::Renamed { .. } => "say what was renamed",
    }
}

struct Before {
    tree: Tree,
    loaded: Loaded<Checked>,
}

/// The words of a text, those inside its literals too, but for the ones that only divide.
fn words(text: &str) -> Vec<String> {
    let split = |w: String| -> Vec<String> {
        let of_a_text = w.contains('"');
        w.split_inclusive(|c: char| of_a_text && !c.is_alphanumeric() && c != '_')
            .flat_map(|piece| {
                let word = piece.trim_end_matches(|c: char| of_a_text && !c.is_alphanumeric() && c != '_');
                [word.to_string(), piece[word.len()..].to_string()]
            })
            .filter(|w| !w.is_empty())
            .collect()
    };
    lexemes(text).into_iter().filter(|w| w != "," && w != ";").flat_map(split).collect()
}

fn bag(all: impl IntoIterator<Item = String>) -> BTreeMap<String, i32> {
    let mut out = BTreeMap::new();
    all.into_iter().for_each(|w| *out.entry(w).or_default() += 1);
    out
}

/// What `new` has more than `old`, and `old` more than `new`.
fn difference(old: Vec<String>, new: Vec<String>) -> (BTreeMap<String, i32>, BTreeMap<String, i32>) {
    let mut all = bag(new);
    old.into_iter().for_each(|w| *all.entry(w).or_default() -= 1);
    let more = all.iter().filter(|(_, n)| **n > 0).map(|(w, n)| (w.clone(), *n)).collect();
    (more, all.into_iter().filter(|(_, n)| *n < 0).map(|(w, n)| (w, -n)).collect())
}

/// `small` has nothing that `large` lacks.
fn covers(large: &BTreeMap<String, i32>, small: &BTreeMap<String, i32>) -> bool {
    small.iter().all(|(w, n)| large.get(w).is_some_and(|m| m >= n))
}

impl Before {
    fn text(&self, at: &At) -> &str {
        self.tree.files[at.file].slice(self.tree.decl(at).unwrap().span)
    }

    fn parts(&self, at: &At) -> Vec<Part> {
        Parts::of(&self.tree.files[at.file], self.tree.decl(at).unwrap()).parts
    }

    fn any_edit(&self, rng: &mut Rng) -> Option<Edit> {
        let decls = self.tree.decls();
        let (at, name) = rng.pick(&decls)?.clone();
        let module = |rng: &mut Rng| rng.pick(&self.tree.files).map(|f| f.module.clone());
        let parts = self.parts(&at);
        let file = &self.tree.files[at.file];
        // The text of a part of any declaration that could stand where one of this kind does.
        let alike = |rng: &mut Rng, kind: Kind| {
            let all: Vec<String> = decls
                .iter()
                .flat_map(|(at, _)| self.parts(at).into_iter().map(|p| (at.file, p)))
                .filter(|(_, p)| p.kind == kind)
                .map(|(f, p)| self.tree.files[f].slice(p.span).to_string())
                .collect();
            rng.pick(&all).cloned()
        };
        let mut target = name.clone();
        let change = match rng.below(16) {
            0 => Change::Remove { at: None },
            1 | 2 => Change::Remove { at: Some(rng.pick(&parts)?.name.clone()) },
            3 | 4 => {
                let part = rng.pick(&parts)?;
                let with = if rng.chance(1, 2) { tweaked(rng, file.slice(part.span)) } else { alike(rng, part.kind)? };
                Change::Replace { at: Some(part.name.clone()), with }
            }
            5 | 6 => {
                let part = rng.pick(&parts)?;
                let with = alike(rng, part.kind)?;
                let place =
                    if rng.chance(1, 2) { Place::Before(part.name.clone()) } else { Place::After(part.name.clone()) };
                Change::Add { place: Some(place), with }
            }
            7 => {
                let rows = Parts::of(file, self.tree.decl(&at)?).rows;
                let row = rng.pick(&rows)?;
                Change::Add { place: Some(Place::End(row.name.clone())), with: alike(rng, row.kind)? }
            }
            8 => {
                let part = rng.pick(&parts)?;
                let beside: Vec<_> = parts.iter().filter(|p| p.kind == part.kind && p.name != part.name).collect();
                let other = rng.pick(&beside)?.name.clone();
                let place = if rng.chance(1, 2) { Place::Before(other) } else { Place::After(other) };
                Change::Shift { at: Some(part.name.clone()), place }
            }
            9 => {
                let others: Vec<_> = decls.iter().filter(|(a, _)| a.file == at.file && *a != at).collect();
                let other = self.tree.decl(&rng.pick(&others)?.0)?.name.name.clone();
                let place = if rng.chance(1, 2) { Place::Before(other) } else { Place::After(other) };
                Change::Shift { at: None, place }
            }
            10 | 11 => Change::Move { to: if rng.chance(1, 2) { "far.elsewhere".into() } else { module(rng)? } },
            12 => Change::Rename { at: None, to: self.any_name(rng)? },
            13 => {
                let d = self.loaded.index().by_name(&name)?.r;
                let p = &self.loaded.program.prog;
                let own = p.info(d).span;
                let here = p.names.iter().filter(|n| {
                    n.span.file == own.file
                        && own.lo <= n.span.lo
                        && n.span.hi <= own.hi
                        && matches!(n.to, NameTarget::Local(b) if b == n.span)
                });
                let locals = here.map(|n| p.snippet(n.span).to_string());
                let bound: Vec<String> = locals.chain(slots(p, d).into_iter().map(|(_, _, name)| name)).collect();
                Change::Rename { at: Some(rng.pick(&bound)?.clone()), to: self.any_name(rng)? }
            }
            14 => Change::Replace { at: None, with: tweaked(rng, self.text(&at)) },
            _ => {
                // The same again under another name: its words mean the same beside it.
                let d = self.tree.decl(&at)?;
                let text = self.text(&at);
                let cut = |from: u32, to: u32| &text[(from - d.span.lo) as usize..(to - d.span.lo) as usize];
                target.clone_from(&file.module);
                Change::Add {
                    place: None,
                    with: format!("{}fresh_one{}", cut(d.span.lo, d.name.span.lo), cut(d.name.span.hi, d.span.hi)),
                }
            }
        };
        Some(Edit { target, base: None, change })
    }

    /// A new name, or one that something has: of this program, of the language.
    fn any_name(&self, rng: &mut Rng) -> Option<String> {
        if rng.chance(1, 2) {
            return Some("fresh".into());
        }
        let p = &self.loaded.program.prog;
        let all: Vec<&str> = p.names.iter().map(|n| p.snippet(n.span)).chain(["size", "now", "it", "none"]).collect();
        rng.pick(&all).map(|n| n.to_string())
    }

    fn compare(
        &self,
        project: &Project,
        request: &Request,
        edits: &Overlay,
        after: &Loaded<Checked>,
    ) -> Result<(), String> {
        for (path, text) in edits.iter().filter(|(path, _)| path.extension().is_some_and(|x| x == "slg")) {
            let Some(text) = text else { continue };
            match format(FileId(0), text) {
                Ok(laid_out) if laid_out == *text => {}
                Ok(_) => return Err(format!("{} is not laid out:\n{text}", path.display())),
                Err(e) => return Err(format!("{} does not parse: {}\n{text}", path.display(), e[0])),
            }
        }
        let new = Tree::of(&project.texts(edits));
        let now: BTreeMap<String, String> = new
            .decls()
            .iter()
            .map(|(at, name)| (name.clone(), new.files[at.file].slice(new.decl(at).unwrap().span).to_string()))
            .collect();
        self.declarations(request, &now)?;
        self.comments(request, &new)?;
        self.uses(request, &new, after)
    }

    /// Every declaration has the words it had, but those the request names. One inside another goes where that goes, and
    /// its words are words of both.
    fn declarations(&self, request: &Request, now: &BTreeMap<String, String>) -> Result<(), String> {
        let named: Vec<(At, &Edit)> = request
            .edits
            .iter()
            .filter_map(|e| match self.tree.find(&e.target).ok()? {
                Found::Decl(at) => Some((at, e)),
                Found::Module(_) => None,
            })
            .collect();
        let inside = |a: &At, b: &At| a.file == b.file && a.path.starts_with(&b.path);
        let mut left = now.clone();
        for (at, name) in self.tree.decls() {
            let above: Vec<&(At, &Edit)> = named.iter().filter(|(a, _)| inside(&at, a)).collect();
            if above.iter().any(|(_, e)| matches!(e.change, Change::Remove { at: None })) {
                if left.contains_key(&name) {
                    return Err(format!("{name} is not removed"));
                }
                continue;
            }
            let new_name = above.iter().fold(name.clone(), |n, (a, e)| {
                let segments: Vec<&str> = n.split('.').collect();
                let (own, below) = segments.split_at(segments.len() - (at.path.len() - a.path.len()));
                let (last, before) = own.split_last().unwrap();
                let own = match &e.change {
                    Change::Rename { at: None, to } => format!("{}.{to}", before.join(".")),
                    Change::Move { to } => format!("{to}.{last}"),
                    _ => own.join("."),
                };
                std::iter::once(own.as_str()).chain(below.iter().copied()).collect::<Vec<_>>().join(".")
            });
            let text = left.remove(&new_name).ok_or_else(|| format!("{name} is not there as {new_name}"))?;
            let touching: Vec<&(At, &Edit)> = named.iter().filter(|(a, _)| inside(&at, a) || inside(a, &at)).collect();
            let only_shifted = |(a, e): &&(At, &Edit)| *a == at && matches!(e.change, Change::Shift { at: None, .. });
            let structural = |e: &Edit| matches!(e.change, Change::Rename { .. } | Change::Move { .. });
            if touching.iter().all(only_shifted) && !request.edits.iter().any(structural) && text != self.text(&at) {
                return Err(format!("{name} is another text:\n{}\n---\n{text}", self.text(&at)));
            }
            let (more, less) = difference(words(self.text(&at)), words(&text));
            let (mut may_gain, mut may_lose) = self.structural(request);
            for (a, e) in touching {
                self.part_words(a, &e.change, &mut may_gain, &mut may_lose);
            }
            if !covers(&may_gain, &more) || !covers(&may_lose, &less) {
                return Err(format!("{name} gained {more:?} and lost {less:?}:\n{}\n---\n{text}", self.text(&at)));
            }
        }
        for e in &request.edits {
            // `this#state` is written `this`.
            let word = |name: &str| name.rsplit('.').next().unwrap().trim_end_matches("#state").to_string();
            let brings = |name: &String| e.change.with().is_some_and(|w| w.contains(&word(name)));
            left.retain(|name, _| !brings(name));
        }
        if left.is_empty() { Ok(()) } else { Err(format!("new declarations: {:?}", left.keys())) }
    }

    /// The words any declaration may gain and lose when others are called or placed anew.
    fn structural(&self, request: &Request) -> (BTreeMap<String, i32>, BTreeMap<String, i32>) {
        const MANY: i32 = 1000;
        let (mut gain, mut lose) = (BTreeMap::new(), BTreeMap::new());
        let last = |name: &str| name.rsplit('.').next().unwrap().to_string();
        for e in &request.edits {
            match &e.change {
                Change::Rename { at, to } => {
                    gain.insert(to.clone(), MANY);
                    lose.insert(at.as_ref().map_or(last(&e.target), |at| last(at)), MANY);
                }
                Change::Move { to } => {
                    // It is called through another module now, or no longer through one.
                    gain.extend([(last(to), MANY), (".".to_string(), MANY)]);
                    lose.insert(".".into(), MANY);
                    lose.extend(self.tree.files.iter().map(|f| (last(&f.module), MANY)));
                    gain.extend(self.tree.files.iter().map(|f| (last(&f.module), MANY)));
                }
                _ => {}
            }
        }
        (gain, lose)
    }

    /// The words a declaration may gain and lose by an edit of a part of it: those of the text, those of the part.
    fn part_words(&self, at: &At, change: &Change, gain: &mut BTreeMap<String, i32>, lose: &mut BTreeMap<String, i32>) {
        let add = |to: &mut BTreeMap<String, i32>, text: &str| {
            words(text).into_iter().for_each(|w| *to.entry(w).or_default() += 1);
        };
        if let Some(with) = change.with() {
            add(gain, with);
        }
        // The last value of a note takes the note with it.
        let without_note = |lose: &mut BTreeMap<String, i32>| {
            ["@", "guard", "pre", "post", "cases", "given", "(", ")"].iter().for_each(|w| add(lose, w))
        };
        let parts = self.parts(at);
        match change {
            Change::Replace { at: None, .. } | Change::Remove { at: None } => add(lose, self.text(at)),
            Change::Replace { at: Some(part), .. } | Change::Remove { at: Some(part) } => {
                let part = parts.iter().find(|p| p.name == *part).unwrap();
                add(lose, self.tree.files[at.file].slice(part.span));
                if part.kind == Kind::Arg && matches!(change, Change::Remove { .. }) {
                    without_note(lose);
                }
            }
            Change::Shift { at: Some(_), .. } => without_note(lose),
            _ => {}
        }
    }

    /// No comment is lost but one about something that is gone, and none is made up.
    fn comments(&self, request: &Request, new: &Tree) -> Result<(), String> {
        let all = |t: &Tree| -> Vec<String> {
            t.files.iter().flat_map(|f| f.ast.comments.iter().map(|c| c.text.clone())).collect()
        };
        let (more, less) = difference(all(&self.tree), all(new));
        let brought: Vec<&str> = request.edits.iter().filter_map(|e| e.change.with()).collect();
        if let Some(c) = more.keys().find(|c| !brought.iter().any(|w| w.contains(c.as_str()))) {
            return Err(format!("a comment came from nowhere: {c}"));
        }
        let near: Vec<&str> = request
            .edits
            .iter()
            .filter(|e| matches!(e.change, Change::Remove { .. } | Change::Replace { .. }))
            .filter_map(|e| match self.tree.find(&e.target).ok()? {
                Found::Decl(at) => {
                    let (f, span) = (&self.tree.files[at.file], self.tree.decl(&at)?.span);
                    f.text.get(step::lead(f, span)..step::tail(f, span.hi))
                }
                Found::Module(m) => Some(self.tree.files[m].text.as_str()),
            })
            .collect();
        match less.keys().find(|c| !near.iter().any(|t| t.contains(c.as_str()))) {
            Some(c) => Err(format!("a comment is lost: {c}")),
            None => Ok(()),
        }
    }

    /// The `use` items are what they were; after a move every one is used, if it was before.
    fn uses(&self, request: &Request, new: &Tree, after: &Loaded<Checked>) -> Result<(), String> {
        let moves = request.edits.iter().any(|e| matches!(e.change, Change::Move { .. } | Change::Rename { .. }));
        if moves {
            let unused = |l: &Loaded<Checked>| {
                lint(&l.program.prog, &l.program.typed)
                    .into_iter()
                    .filter(|d| d.code == "W-LINT-UNUSED-USE")
                    .map(|d| d.message)
                    .collect::<Vec<_>>()
            };
            let only_moves =
                request.edits.iter().all(|e| matches!(e.change, Change::Move { .. } | Change::Rename { .. }));
            let (old, now) = (unused(&self.loaded), unused(after));
            if only_moves && now.len() > old.len() {
                return Err(format!("unused: {now:?}"));
            }
            if only_moves {
                let config = Config { runs: 3, traces: 3, steps: 5, jobs: 1, ..Config::default() };
                let red = |l: &Loaded<Checked>| -> BTreeMap<String, bool> {
                    run_all(&l.program, config).checks.into_iter().map(|c| (c.name, c.diag.is_some())).collect()
                };
                // What a check draws hangs on its name, so one that has another may meet other cases.
                let differ = |old: BTreeMap<String, bool>, now: BTreeMap<String, bool>| {
                    old.iter().any(|(name, red)| now.get(name).is_some_and(|r| r != red)) || old.len() != now.len()
                };
                // A value prints with its names, so a text of a test may hold one that is another now.
                let printed = request.edits.iter().any(|e| match &e.change {
                    Change::Rename { at, .. } => {
                        let old = at.as_deref().unwrap_or(&e.target).rsplit('.').next().unwrap();
                        new.files.iter().any(|f| f.text.split('"').skip(1).step_by(2).any(|t| t.contains(old)))
                    }
                    _ => false,
                });
                if !printed && differ(red(&self.loaded), red(after)) {
                    return Err("the checks say something else".into());
                }
            }
            return Ok(());
        }
        let all = |t: &Tree| -> Vec<String> {
            t.files
                .iter()
                .flat_map(|f| f.ast.uses.iter().map(|u| format!("{} {}", f.module, u.path.dotted())))
                .collect()
        };
        let (more, less) = difference(all(&self.tree), all(new));
        // A module goes with its last declaration.
        let gone = |u: &String| !new.files.iter().any(|f| u.starts_with(&format!("{} ", f.module)));
        if more.is_empty() && less.keys().all(gone) { Ok(()) } else { Err(format!("uses: +{more:?} -{less:?}")) }
    }
}

/// The text with one number, name of a truth or comparison changed, and laid out by nobody.
fn tweaked(rng: &mut Rng, text: &str) -> String {
    let swaps = [("1", "2"), ("0", "1"), ("true", "false"), ("<=", "<"), ("==", "!="), ("+", "-"), ("  ", "    ")];
    let (from, to) = *rng.pick(&swaps).unwrap();
    text.replacen(from, to, 1)
}
