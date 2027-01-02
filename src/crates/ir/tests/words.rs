//! Words a program declares itself, and what stands in the parentheses of a note, whoever declares it.

#![allow(clippy::panic, clippy::unwrap_used)]

use spec_lang_ir::*;
use std::path::PathBuf;

fn try_load(modules: &[(&str, &str)], libs: &[(&str, &str)]) -> Result<Program, Vec<IrError>> {
    let sources = modules.iter().map(|(name, text)| (name.to_string(), format!("{name}.slg"), text.to_string()));
    let files = libs.iter().map(|(path, text)| (PathBuf::from("libs").join(path), text.to_string()));
    let path = LibPath { dirs: vec!["libs".into()], files: files.collect(), ..LibPath::default() };
    load_sources_with(sources.collect(), &path).map_err(|f| f.errors)
}

fn load(modules: &[(&str, &str)]) -> Program {
    try_load(modules, &[]).unwrap_or_else(|e| panic!("{e:?}"))
}

/// The notes on `decl`, each as it would be written in order.
fn notes(p: &Program, decl: &str) -> Vec<String> {
    p.note_uses(p.find_decl(decl).unwrap()).into_iter().map(NoteUse::to_string).collect()
}

const NOTES: &str = "\
type Level = low | high(by: 1..=3);
type Even = Int where self mod 2 == 0;
@allows(rule) note room(size: 1..=9, name: Text = \"a \\\"hall\\\"\", open: Bool = true);
@allows(rule, state) note level(is: Level = high(2));
@allows(rule) note listed(first: Int, others: List[Name]);
@allows(rule) note per(key: Expr[Int], n: Even = 4);
@allows(on) note bell(times: 1Hz..=9Hz);
";

#[test]
fn an_argument_goes_to_its_parameter_and_a_missing_one_takes_its_default() {
    let src = "@room(2) rule a() = { }\n@room(name: \"b\\n\", size: 3) rule b() = { }\n@room(4, open: false) rule c() = { }\n\
        @level rule d() = { }\n@level(low) state e: Int = 0;\n@level(is: high(by: 1)) rule f() = { }\n\
        @listed(-1) rule g() = { }\n@listed(1, x, y) rule h() = { }\n@on(bell(3Hz)) rule i() = { }\n\
        @listed(1, x) rule j() = { }\n\
        @listed(4KiB) rule k() = { }\n@listed(-0x10) rule l() = { }\n";
    let p = load(&[("m", &format!("{NOTES}{src}"))]);
    assert_eq!(notes(&p, "a"), [r#"room(2, "a \"hall\"", true)"#]);
    assert_eq!(notes(&p, "b"), [r#"room(3, "b\n", true)"#]);
    assert_eq!(notes(&p, "c"), [r#"room(4, "a \"hall\"", false)"#]);
    assert_eq!(notes(&p, "d"), ["level(high(2))"]);
    assert_eq!(notes(&p, "e"), ["level(low)"]);
    assert_eq!(notes(&p, "f"), ["level(high(1))"]);
    assert_eq!(notes(&p, "g"), ["listed(-1, )"]);
    assert_eq!(notes(&p, "h"), ["listed(1, x, y)"]);
    assert_eq!(notes(&p, "i"), ["bell(3Hz)"]);
    assert_eq!(notes(&p, "j"), ["listed(1, x)"]);
    // A byte size is a number without a unit, as in an expression.
    assert_eq!([notes(&p, "k"), notes(&p, "l")], [["listed(4096, )"], ["listed(-16, )"]]);
    let written: Vec<bool> = p.note_uses(p.find_decl("c").unwrap())[0].args.iter().map(|a| a.given).collect();
    assert_eq!(written, [true, false, true], "a default is not of the one who left it out");
    // A text is what it says, not what is written.
    assert_eq!(p.note_uses(p.find_decl("b").unwrap())[0].text("name"), Some("b\n"));
}

/// What the type checker reads: each expression with the type its parameter asks for, and what it may name.
#[test]
fn an_expression_in_a_note_has_the_type_of_its_parameter() {
    let p = load(&[("m", &format!("{NOTES}state n: Int = 0;\n@per(k + n) rule r(k: Int) = {{ }}\n"))]);
    let [word] = p.note_uses(p.find_decl("r").unwrap())[..] else { panic!("one note") };
    let sig = p.note(word.note);
    let of = |t: &TypedArg<'_>| (t.param.name.clone(), t.ty.cloned(), t.constant);
    let even = Ty::Named(p.types.iter().position(|t| t.info.name == "Even").map(|i| TypeId(i as u32)).unwrap(), vec![]);
    let typed: Vec<_> = word.typed(sig).iter().map(of).collect();
    assert_eq!(typed, [("key".into(), Some(Ty::Int), false), ("n".into(), Some(even.clone()), true)]);
    let defaults: Vec<_> = sig.typed_defaults().iter().map(of).collect();
    assert_eq!(defaults, [("n".into(), Some(even), true)]);
}

#[test]
fn the_text_of_a_note_is_a_constant() {
    let wrong = [
        ("{n}", "E-NOTE-ARG", "no value"),
        ("a\\qb", "E-PARSE-LEX", "no escape"),
        ("\\u{110000}", "E-PARSE-LEX", "no escape"),
    ];
    for (text, code, why) in wrong {
        let src = format!("{NOTES}@room(2, \"{text}\") rule r() = {{ }}");
        let refused = try_load(&[("m", &src)], &[]).unwrap_err();
        assert_eq!((refused.len(), refused[0].code), (1, code), "{text}");
        assert!(refused[0].message.contains(why), "{text}: {}", refused[0].message);
        assert!(refused[0].span.is_some(), "{text}");
    }
}

const MAIL: &str = "\
@allows(rule) note audited(why: Text);
@uses(mail.write)
handler mail { @uses(mail.write) rule send(to: Text); test sent -> List[Text]; }
handler Kept(all: mut List[Text] = []) = { mail.send(to) -> all.push(to); mail.sent -> all; }
handler Late(by: Int, all: mut List[Text] = [\"{by}\"]) = { mail.send(to) -> all.push(to); mail.sent -> all; }
";
const SHOP: &str = "\
use words.mail;
@audited(\"money\") @uses(mail.write) rule order(who: Text) = { mail.send(who); }
@given(Late(by: 3)) test late = { order(\"ana\"); assert mail.sent == [\"3\", \"ana\"]; }
";

#[test]
fn a_module_gives_its_words_to_whoever_uses_it() {
    let p = load(&[("words.mail", MAIL), ("shop", SHOP)]);
    assert_eq!(notes(&p, "order"), [r#"audited("money")"#]);
    let words = &p.module(p.find_module("words.mail").unwrap().id).words;
    assert_eq!((words.notes.len(), words.handlers.len(), words.pretends.len()), (1, 1, 2));
    // They are declarations of the program, and no words of a library.
    assert_eq!(p.own().count(), 6);
    assert!(p.own().all(|d| !p.is_word(d)));
    // The one that needs no argument answers when no test names one.
    assert_eq!(p.pretend_of(words.handlers[0]).unwrap().info.name, "Kept");
    let Given::Install { pretend, args, .. } = &p.tests[0].given[0] else { panic!("{:?}", p.tests[0].given) };
    assert_eq!((p.pretend(*pretend).info.name.as_str(), args.len()), ("Late", 1));
    // Without the `use` each is unknown, and the error says where it is.
    for (gone, code) in [("@audited(\"money\") ", "E-NOTE-UNKNOWN"), ("", "E-NAME-UNKNOWN")] {
        let src = SHOP.lines().nth(1).unwrap().replace("@audited(\"money\") ", gone);
        let e = &try_load(&[("words.mail", MAIL), ("shop", &src)], &[]).unwrap_err()[0];
        assert_eq!(e.code, code);
        assert!(e.message.contains("use words.mail;"), "{}", e.message);
    }
}

#[test]
fn a_module_may_use_its_own_words() {
    let own = SHOP.replace("use words.mail;", "");
    assert_eq!(load(&[("shop", &format!("{MAIL}{own}"))]).own().count(), 6);
}

#[test]
fn a_pretend_of_another_module_is_no_default() {
    let bare = "handler mail { rule send(to: Text); }\n";
    let far = "use mail;\nhandler Kept(all: mut List[Text] = []) = { mail.send(to) -> all.push(to); }\n";
    let p = load(&[("post", bare), ("far", &far.replace("use mail", "use post"))]);
    assert!(p.pretend_of(HandlerId(0)).is_none());
    // Nor one of two that could, in whichever order they are declared.
    let kept =
        |name: &str| format!("handler {name}(all: mut List[Text] = []) = {{ mail.send(to) -> all.push(to); }}\n");
    let one = load(&[("post", &format!("{bare}{}", kept("Kept")))]);
    assert_eq!(one.pretend_of(HandlerId(0)).unwrap().info.name, "Kept");
    let two = load(&[("post", &format!("{bare}{}{}", kept("Kept"), kept("Lost")))]);
    assert!(two.pretend_of(HandlerId(0)).is_none());
    assert_eq!(two.ready_pretends(HandlerId(0)).len(), 2);
    // Nor one that has to be told something.
    let told = "handler Lost(n: Int) = { mail.send(to) -> fail Down; }\n";
    assert!(load(&[("post", &format!("{bare}{told}"))]).pretend_of(HandlerId(0)).is_none());
}

const WEB: &str = "\
@why(\"a call over the wire\")
handler wire { @allows(on) note post(path: Text); @fails(Lost) task call(url: Text) -> Int; }
pub type Port = near | far(by: Int);
pub fn half(n: Int) -> Int = n.div(2, floor);
fn hidden(n: Int) -> Int = n;
app Site(open: rule, posts: [rule, fn] = []);
";

#[test]
fn a_library_gives_triggers_in_its_handlers_types_and_functions() {
    let libs = [("web/vocab.slg", WEB.replace("n.div(2, floor)", "n * 2").leak() as &str)];
    let src = "use web;\nfn four(p: Port) -> Int = match p { near => half(2); far(n) => n; }\n\
        @on(wire.post(\"/x\")) rule open() = { }\napp A(open: open, posts: [open, four], rules: [open]);\napp B(open: open);\n";
    let p = try_load(&[("m", src)], &libs).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(notes(&p, "open"), [r#"wire.post("/x")"#]);
    let web = &p.words(p.library("web").unwrap()).decls;
    assert_eq!(web.iter().map(|d| p.info(*d).name.as_str()).collect::<Vec<_>>(), ["Port", "half", "hidden"]);
    assert!(web.iter().all(|d| p.is_word(*d)));
    // The tables of the program end before them.
    let ids = p.core.ids;
    assert_eq!((web[0], web[1]), (DeclRef::Type(ids.first_type), DeclRef::Fn(ids.first_fn)));
    let named = |a: usize| p.apps[a].fields.iter().map(|f| (f.name.as_str(), f.decls.len())).collect::<Vec<_>>();
    assert_eq!((named(0), p.apps[0].rules.len()), (vec![("open", 1), ("posts", 2)], 1));
    assert_eq!((named(1), p.apps[1].shape.as_deref()), (vec![("open", 1)], Some("web")));

    let code = |src: &str| try_load(&[("m", src)], &libs).unwrap_err()[0].code;
    assert_eq!(code("use web;\nfn f() -> Int = hidden(1);\n"), "E-NAME-UNKNOWN");
    assert_eq!(code("fn f() -> Int = half(1);\n"), "E-NAME-UNKNOWN");
    assert_eq!(code("use web;\nrule r() = { let n = wire.call(\"x\"); }\n"), "E-EFFECT-KIND");
    assert_eq!(code("use web;\n@on(wire.get(\"/\")) rule r() = { }\n"), "E-NOTE-UNKNOWN");
    assert_eq!(code("use web;\nrule r() = { }\napp A(open: r, posts: r);\n"), "E-NAME-KIND");
}

#[test]
fn one_word_of_a_library_comes_alone() {
    let gong = "handler bell { test count -> Int; }\n@allows(rule) note loud();\n";
    let libs = [("one/vocab.slg", gong), ("two/vocab.slg", gong)];
    let count = "test t = { assert bell.count == 0; }\n";
    let both = format!("use one;\nuse two;\n{count}");
    assert_eq!(try_load(&[("m", &both)], &libs).unwrap_err()[0].code, "E-NAME-AMBIG");
    assert!(try_load(&[("m", &format!("use one.bell;\nuse two;\n@loud rule r() = {{ }}\n{count}"))], &libs).is_ok());
    // A note too, which has a name of its own place: here both libraries say `loud`.
    let loud = "@loud rule r() = { }\n";
    let code = |src: &str| try_load(&[("m", src)], &libs).unwrap_err()[0].code;
    assert_eq!(code(&format!("use one;\nuse two;\n{loud}")), "E-NOTE-AMBIG");
    let p = try_load(&[("m", &format!("use one.loud;\nuse two;\n{loud}"))], &libs).unwrap_or_else(|e| panic!("{e:?}"));
    let [word] = p.note_uses(p.find_decl("r").unwrap())[..] else { panic!("one note") };
    assert_eq!(word.library, "one");
    let e = try_load(&[("m", "use one.gong;\n")], &libs).unwrap_err();
    assert_eq!((e[0].code, e[0].message.as_str()), ("E-NAME-UNKNOWN", "module one declares no gong"));
}

/// Handler and note have names of their own places: a rule may be called as a note is, not as a handler.
#[test]
fn a_note_has_a_name_of_its_own() {
    assert!(try_load(&[("m", "@allows(rule) note page();\n@page rule page() = { }\n")], &[]).is_ok());
    let e = try_load(&[("m", "handler page;\nrule page() = { }\n")], &[]).unwrap_err();
    assert_eq!(e[0].code, "E-NAME-AMBIG");
}

#[test]
fn a_default_may_call_a_member_that_takes_a_function() {
    let p = load(&[(
        "m",
        "fn f(xs: List[Int] = [1].map(it + 1)) -> Int = xs.size;\ntype A(xs: List[Int] = [1].map(it));\n",
    )]);
    let ExprKind::Method { args, .. } = &p.fns[0].params[0].default.as_ref().unwrap().kind else { panic!() };
    assert!(matches!(args[0].value.kind, ExprKind::Lambda(_)));
}

const BASE: &str = "\
use vocab;
@allows(rule) note loud(times: Int = 1);
@allows(state) note kept[T]() -> T { pub fn first(data) -> T = body; }
@allows(module) kind lamp { pub state this: Bool = false; }
@allows(module) kind bulb { pub state this: Bool = false; }
";

/// `BASE` as a library, and `over`, which offers some of its words.
fn over(offers: &str, src: &str) -> Result<Program, Vec<IrError>> {
    // The first by name has its word of the last.
    let files = [("base/vocab.slg", BASE), ("over/vocab.slg", offers), ("again/vocab.slg", "use over.lamp;\n")];
    let files = files.map(|(path, text)| (PathBuf::from("libs").join(path), text.to_string()));
    let path = LibPath { files: files.into(), dirs: vec!["libs".into()], ..LibPath::bundled() };
    load_sources_with(vec![("m".into(), "m.slg".into(), src.into())], &path).map_err(|f| f.errors)
}

#[test]
fn a_library_offers_a_note_and_a_kind_of_another() {
    let offers = "use base.loud;\nuse base.lamp;\nuse base.kept;\n";
    let src = "use over;\nlamp Hall;\n@loud(2) rule r() = { }\n@kept state n: Int = 3;\n";
    let p = over(offers, src).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(p.written_kind(p.find_decl("Hall").unwrap()), "lamp");
    assert_eq!(notes(&p, "r"), ["loud(2)"]);
    assert!(p.find_decl("n.first").is_ok());
    // One word by name, and one that comes both ways is one.
    assert!(over(offers, "use over.lamp;\nlamp Hall;\n").is_ok());
    assert!(over(offers, "use over;\nuse base;\nlamp Hall;\n@loud rule r() = { }\n").is_ok());
    assert!(over(offers, "use again;\nlamp Hall;\n").is_ok());
    assert!(over(offers, "use again.lamp;\nlamp Hall;\n").is_ok());
    // What it does not offer is not in reach, and what is offered on is.
    let e = &over(offers, "use over;\nbulb Hall;\n").unwrap_err()[0];
    assert_eq!(e.code, "E-KIND-UNKNOWN");
    let e = &over("use base.loud;\nuse base.dark;\n", "use over;\n").unwrap_err()[0];
    assert_eq!(e.code, "E-NAME-UNKNOWN");
}

#[test]
fn an_app_names_uses_of_a_kind() {
    let shape = "use base;\napp Lit(lamps: [lamp] = [], start: rule);\n";
    let src = |of: &str| {
        format!("use over;\nuse base;\nlamp Hall;\nbulb Yard;\nrule go() = {{ }}\napp Lit({of}start: go);\n")
    };
    let p = over(shape, &src("lamps: [Hall], ")).unwrap_or_else(|e| panic!("{e:?}"));
    let hall = p.find_decl("Hall").unwrap();
    assert!(p.apps[0].fields.iter().any(|f| f.decls.contains(&hall)), "{:?}", p.apps[0]);
    assert!(over(shape, &src("")).is_ok());
    for (given, shape, code) in [
        ("lamps: [Yard], ", shape, "E-NAME-KIND"),
        ("lamps: [go], ", shape, "E-NAME-KIND"),
        ("", "app Lit(lamps: [lamp] = [], start: rule);\n", "E-KIND-UNKNOWN"),
    ] {
        assert_eq!(over(shape, &src(given)).unwrap_err()[0].code, code, "{given}{shape}");
    }
}
