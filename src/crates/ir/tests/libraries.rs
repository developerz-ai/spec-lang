//! Libraries load from `libs/<name>/` on the search path, and everything a
//! program takes from one comes from its files: a library the toolchain has
//! never seen works the same as `cli` or `game`.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_ir::*;
use spec_lang_wire::{Scratch, shown};
use std::path::Path;

/// A library root holding the given `<lib>/<file>` texts, for as long as its owner keeps it.
fn root(files: &[(&str, &str)]) -> Scratch {
    let dir = Scratch::new("libs").unwrap();
    for (path, text) in files {
        let p = dir.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    dir
}

fn load(libs: &Path, src: &str) -> Result<Program, Vec<IrError>> {
    let path = LibPath { dirs: vec![libs.to_path_buf()], ..LibPath::default() };
    load_sources_with(vec![("m".into(), "m.slg".into(), src.to_string())], &path).map_err(|f| f.errors)
}

const BELL_VOCAB: &str = "@allows(on)\nnote ring(times: 1..=3);\n\
    @allows(app)\nnote tone(pitch: Pitch);\n\
    type Pitch = low | high(octave: Int);\n\
    @uses(bell.write)\nhandler bell {\n  @uses(bell.write)\n  rule ding(n: Int);\n  test count -> Int;\n}\n";
const BELL_PRETEND: &str = "handler PretendBell(rung: mut List[Int] = []) = {\n  bell.ding(n) -> rung.push(n);\n  bell.count -> rung.sum();\n}\n";

fn bell() -> Scratch {
    root(&[("bell/vocab.slg", BELL_VOCAB), ("bell/pretend.slg", BELL_PRETEND)])
}

#[test]
fn an_unknown_library_gives_its_notes_triggers_handlers_and_pretend() {
    let libs = bell();
    let src = "use bell;\n@on(ring(2))\nrule r() = { bell.ding(2); }\n\
        @tone(high(octave: 4))\napp A(rules: [r]);\n\
        test t = { r(); assert bell.count == 2; }\n";
    let p = load(&libs, src).unwrap();
    let lib = p.library("bell").unwrap();
    let notes = p.words(lib).notes.iter().map(|n| p.note(*n).form());
    assert_eq!(notes.collect::<Vec<_>>(), ["ring(times: 1..=3)", "@tone(pitch: Pitch)"]);
    let bell = p.library_handlers(lib).next().unwrap();
    let h = p.handler(bell);
    assert_eq!((h.info.name.as_str(), h.labels.as_slice()), ("bell", ["bell.write".to_string()].as_slice()));
    assert_eq!(p.pretend_of(bell).unwrap().arms.iter().flatten().count(), 2);
    assert_eq!(p.rules[0].triggers[0].word().unwrap().to_string(), "ring(2)");
    assert_eq!(p.apps[0].notes[0].to_string(), "tone(high(4))");
    assert_eq!(p.world_labels().into_iter().collect::<Vec<_>>(), ["bell.write"]);
}

#[test]
fn a_library_use_is_checked_against_its_declarations() {
    let libs = bell();
    let code = |src: &str| load(&libs, src).err().map(|e| e[0].code).unwrap_or("loaded");
    assert_eq!(code("use bell;\n@on(ring(4))\nrule r() = { }\n"), "E-NOTE-ARG");
    assert_eq!(code("use bell;\n@tone(medium)\napp A(rules: []);\n"), "E-NOTE-ARG");
    assert_eq!(code("use bell;\n@tone(low)\nrule r() = { }\n"), "E-NOTE-PLACE");
    assert_eq!(code("use bell;\nfn f() -> Int = { bell.ding(1); return 1; }\n"), "E-EFFECT-KIND");
    assert_eq!(code("use bell;\nrule r() = { let n = bell.count; }\n"), "E-EFFECT-KIND");
    assert_eq!(code("use bells;\n"), "E-NAME-UNKNOWN");
}

#[test]
fn a_vocabulary_declares_only_what_a_library_may_add() {
    let libs = root(&[("bad/vocab.slg", "rule r() = { }\n")]);
    assert_eq!(load(&libs, "use bad;\n").unwrap_err()[0].code, "E-LIB-FORM");
    let libs = root(&[("bad2/vocab.slg", "note n(x: Text);\n")]);
    assert_eq!(load(&libs, "use bad2;\n").unwrap_err()[0].code, "E-LIB-FORM");
}

#[test]
fn a_contract_is_a_module_named_after_its_library() {
    let p = load_sources(vec![(
        "m".into(),
        "m.slg".into(),
        "use raylib;\n@uses(keys.read)\npub fn space() -> Bool = raylib.is_key_down(32);\n".into(),
    )])
    .unwrap();
    let m = p.find_module("raylib").unwrap();
    assert_eq!(m.library.as_deref(), Some("raylib"));
    assert_eq!(p.library("raylib").unwrap().module, m.id);
    let f = p.fns.iter().find(|f| f.info.name == "is_key_down").unwrap();
    assert_eq!(f.body.foreign().unwrap().symbol, "raylib#IsKeyDown");
    // The contract uses `game` for its effects, so loading raylib loaded game, and game loaded cli and the words
    // that its kinds are written with.
    let names: Vec<&str> = p.libraries.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(names, ["cli", "vocab", "game", "raylib"]);
}

/// The words of a library are in a module of its own, behind every other, and that module has no declarations.
#[test]
fn a_library_without_a_contract_is_a_module_of_words() {
    let p = load(&bell(), "use bell;\nrule r() = { bell.ding(2); }\n").unwrap();
    let names: Vec<&str> = p.modules.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["core", "m", "bell"]);
    let words = p.module(p.library("bell").unwrap().module);
    assert!(words.is_words_only() && words.decls.is_empty());
    assert_eq!((words.words.notes.len(), words.words.handlers.len()), (2, 1));
    // What its notes are made of stands behind the program, and is no declaration of it.
    let [pitch] = words.words.decls[..] else { panic!("{:?}", words.words.decls) };
    assert_eq!((p.qualified(p.info(pitch)), p.is_word(pitch)), ("bell.Pitch".to_string(), true));
    assert_eq!(pitch, DeclRef::Type(p.core.ids.first_type));
    assert!(p.find_module("bell").is_none());
    assert!(p.modules[..2].iter().all(|m| !m.is_words_only()));
}

#[test]
fn the_search_path_finds_libs_beside_the_project_first() {
    let dir = root(&[("libs/bell/vocab.slg", BELL_VOCAB), ("app/src/m.slg", "use bell;\n")]);
    let path = LibPath::for_project(&dir.join("app/src"));
    assert_eq!(path.find("bell"), Some(LibFrom::Dir(dir.canonicalize().unwrap().join("libs/bell"))));
    assert_eq!(path.find("cli"), Some(LibFrom::Bundled), "the toolchain's own come last");
    assert!(load_project(&dir.join("app/src")).is_ok());
}

#[test]
fn a_handler_two_libraries_offer_is_ambiguous() {
    let gong = BELL_VOCAB.split("handler").nth(1).unwrap();
    let gong = format!("@uses(bell.write)\nhandler{gong}");
    let libs = root(&[("bell/vocab.slg", BELL_VOCAB), ("gong/vocab.slg", &gong)]);
    let ding = "rule r() = { bell.ding(1); }\n";
    let e = load(&libs, &format!("use bell;\nuse gong;\n{ding}")).unwrap_err();
    assert_eq!(e[0].code, "E-NAME-AMBIG", "{e:?}");
    assert!(e[0].message.contains("`bell` and `gong`"), "{}", e[0].message);
    // One of them is not.
    assert!(load(&libs, &format!("use gong;\n{ding}")).is_ok());
}

#[test]
fn a_library_held_in_memory_needs_no_disk() {
    let files = [("vocab.slg", "@allows(app) note bin(name: Text);\n"), ("contract.slg", "pub fn one() -> Int = 1;\n")]
        .map(|(name, text)| (Path::new("held/small").join(name), text.to_string()));
    let path = LibPath { dirs: vec!["held".into()], files: files.into(), ..LibPath::default() };
    let sources =
        vec![("m".to_string(), "m.slg".to_string(), "use small;\nfn two() -> Int = small.one() + 1;\n".to_string())];
    let p = spec_lang_ir::load_sources_with(sources, &path).unwrap_or_else(|f| panic!("{}", f.render()));
    assert!(p.library("small").is_some());
    assert!(p.find_decl("small.one").is_ok());
}

#[test]
fn a_library_that_goes_before_one_of_the_toolchain_is_known() {
    let own = LibPath::bundled().text_of("cli", "vocab.slg").unwrap();
    let from = |text: String| {
        let libs = root(&[("cli/vocab.slg", &text), ("bell/vocab.slg", BELL_VOCAB)]);
        let path = LibPath { dirs: vec![libs.to_path_buf()], ..LibPath::bundled() };
        // A module that lies as a library does is none.
        let sources = [("m", "m.slg", "use cli;\nuse bell;\n"), ("libs.game.vocab", "libs/game/vocab.slg", "")];
        let sources = sources.map(|(name, file, text)| (name.into(), file.into(), text.into()));
        let p = load_sources_with(sources.into(), &path).unwrap_or_else(|f| panic!("{}", f.render()));
        (stand_ins(&p.sources), shown(libs.join("cli")))
    };
    assert_eq!(from(own.clone()).0, [], "the same text is no other library");
    let (found, cli) = from(own + "// older\n");
    assert_eq!(found, [StandIn { name: "cli".into(), from: cli }]);
}
