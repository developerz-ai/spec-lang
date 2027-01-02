//! What a law cannot ask, a `fn` that reads a state, it can ask over the value. Each `fn` of the corpus that reads one is asked
//! by a new law, on the world and as it is. Both are refused, and the edits that are offered leave a program that checks.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_diag::{Diag, Edit};
use spec_lang_ir::refs::{RefKind, Target, refs_of};
use spec_lang_ir::{DeclRef, FnId, LibPath, Program, Texts, load_texts, read_project};
use spec_lang_syntax::SourceMap;
use spec_lang_types::Over;
use std::collections::BTreeMap;
use std::path::Path;

fn checked(dir: &Path, texts: &Texts) -> Result<Program, (SourceMap, Vec<Diag>)> {
    let program = load_texts(dir, texts, &LibPath::for_project(dir)).map_err(|f| (f.sources, f.errors))?;
    spec_lang_check::check(program).map(|c| c.prog).map_err(|f| (f.prog.sources, f.errors))
}

/// The law that asks `f` in a trace of the state `of`, in the world and as it is.
fn law(p: &Program, f: FnId, of: &str, is_of_a_world: bool) -> String {
    let decl = p.func(f);
    let params: Vec<String> = decl.params.iter().map(|x| p.snippet(x.span).to_string()).collect();
    let args: Vec<&str> = decl.params.iter().map(|x| x.name.as_str()).collect();
    let head = [&[format!("the_trace: Trace[{of}]")][..], &params].concat().join(", ");
    let recv = if is_of_a_world { "the_world." } else { "" };
    let call = format!("{recv}{}({})", decl.info.name, args.join(", "));
    format!("\n\nlaw asks_it({head}) =\n  the_trace.states.all(the_world => [{call}].size == 1);\n")
}

/// The states of the module of `f` that a rule writes: a trace has steps of those.
fn written(p: &Program, f: FnId) -> Vec<&str> {
    let is_written = |s: DeclRef| {
        let writes = |d: DeclRef| refs_of(p, d).iter().any(|r| r.kind == RefKind::Writes && r.to == Target::Decl(s));
        p.own().any(|d| matches!(d, DeclRef::Rule(_)) && writes(d))
    };
    let of = p.module(p.func(f).info.module).decls.iter().filter(|d| matches!(d, DeclRef::State(_)));
    of.filter(|s| is_written(**s)).map(|s| p.info(*s).name.as_str()).filter(|name| !name.contains('.')).collect()
}

/// `texts` with `edits` made.
fn made(texts: &Texts, sources: &SourceMap, edits: &[Edit]) -> Texts {
    let mut texts = texts.clone();
    let mut sorted: Vec<&Edit> = edits.iter().collect();
    sorted.sort_by_key(|e| std::cmp::Reverse((e.span.lo, e.span.hi)));
    for e in sorted {
        let path = Path::new(&sources.get(e.span.file).unwrap().path);
        let (_, text) = texts.iter_mut().find(|(name, _)| path.ends_with(name)).unwrap();
        text.replace_range(e.span.lo as usize..e.span.hi as usize, &e.text);
    }
    texts
}

#[test]
fn a_law_can_ask_what_reads_a_state_over_the_value_of_it() {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let mut dirs: Vec<_> = std::fs::read_dir(corpus).unwrap().map(|e| e.unwrap().path()).collect();
    dirs.sort();
    let (mut asked, mut offered, mut wrong) = (0, 0, Vec::new());
    let mut without: BTreeMap<String, usize> = BTreeMap::new();
    for dir in dirs {
        let Ok(texts) = read_project(&dir) else { continue };
        let Ok(p) = checked(&dir, &texts) else { continue };
        let fns = p.own().filter_map(|d| if let DeclRef::Fn(f) = d { Some(f) } else { None });
        for f in fns.filter(|f| Over::of(&p, *f).is_some()) {
            for is_of_a_world in [true, false] {
                let Some(of) = written(&p, f).first().copied() else { continue };
                let law = law(&p, f, of, is_of_a_world);
                let file = &p.sources.get(p.func(f).info.span.file).unwrap().path;
                let mut texts = texts.clone();
                let (_, text) = texts.iter_mut().find(|(name, _)| Path::new(file).ends_with(name)).unwrap();
                text.push_str(&law);
                let name = format!("{} {}", dir.file_name().unwrap().display(), p.func(f).info.name);
                let Err((sources, errors)) = checked(&dir, &texts) else { panic!("{name}: a law reads a state") };
                let codes = ["E-TYPE-MISMATCH", "E-EFFECT-KIND"];
                let [d] = errors.as_slice() else {
                    *without.entry(errors.iter().map(|d| d.message.clone()).collect()).or_default() += 1;
                    continue;
                };
                if !codes.contains(&d.code) || !d.notes.iter().any(|n| n.contains("which a world has")) {
                    *without.entry(format!("{} {}", d.message, d.notes.join("; "))).or_default() += 1;
                    continue;
                }
                asked += 1;
                if d.edits.is_empty() {
                    *without.entry(format!("no edit: {name}")).or_default() += 1;
                    continue;
                }
                offered += 1;
                if let Err((sources, left)) = checked(&dir, &made(&texts, &sources, &d.edits)) {
                    let left: Vec<String> = left.iter().map(|d| d.human(&sources)).collect();
                    wrong.push(format!("{name}: {}\n{}", d.notes.join("\n"), left.join("\n")));
                }
            }
        }
    }
    println!("{asked} asked, {offered} offered, {} wrong; {without:#?}", wrong.len());
    assert!(wrong.is_empty(), "{} of {offered}:\n{}", wrong.len(), wrong.join("\n\n"));
    // What is not offered an edit has a tenant or a function without a name for its type.
    assert!(asked > 80 && offered > 60, "{asked} asked, {offered} offered");
}

/// The text of a module with a law that asks `w.f()`, behind the edits that are offered for it.
fn mended(text: &str) -> String {
    let texts: Texts =
        [("m.slg".into(), format!("{text}\n\nlaw holds(t: Trace[add]) = t.states.all(w => w.f() > 0);\n"))].into();
    let Err((sources, errors)) = checked(Path::new("."), &texts) else { panic!("a world has no `f`") };
    let [d] = errors.as_slice() else { panic!("{errors:?}") };
    assert!(!d.edits.is_empty(), "{}", d.human(&sources));
    let made = made(&texts, &sources, &d.edits);
    if let Err((sources, left)) = checked(Path::new("."), &made) {
        let left: Vec<String> = left.iter().map(|d| d.human(&sources)).collect();
        panic!("{}\n{}", left.join("\n"), made.values().next().unwrap());
    }
    made.into_values().next().unwrap()
}

const STATE: &str = "state total: Int = 1;\nrule add() = { total = total + 1; }\n";

/// `helper` is the one over the value, but for what it takes where nobody says.
#[test]
fn what_the_law_leaves_out_stays_what_it_was() {
    let of = |n: &str| {
        format!("{STATE}fn helper(t: Int, n: Int{n}) -> Int = t + n;\nfn f(n: Int = 1) -> Int = helper(total, n);")
    };
    for other in [" = 2", ""] {
        let made = mended(&of(other));
        assert!(!made.contains("helper(w.total"), "{made}");
    }
    let made = mended(&of(" = 1"));
    assert!(made.contains("w => helper(w.total) > 0"), "{made}");
}

/// `g(total)`, where both read it: what is put before the word stands beside what the word becomes.
#[test]
fn a_state_that_is_given_to_one_that_reads_it_is_given_twice() {
    let made = mended(&format!("{STATE}fn g(n: Int) -> Int = n + total;\nfn f() -> Int = g(total);"));
    assert!(made.contains("g(the_total, the_total)"), "{made}");
}
