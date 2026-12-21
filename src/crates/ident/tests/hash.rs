//! What changes the hash of a declaration's body, and what does not.

#![allow(clippy::unwrap_used, clippy::panic)]

mod support;

use spec_lang_ident::Moves;
use spec_lang_ident::names::NameTarget;
use spec_lang_ir::{LibPath, load_sources_with};
use support::*;

/// `takes` in two texts: the same body, and whether the whole text is the same too.
fn same(a: &str, b: &str, text_too: bool) {
    let (x, y) = (entry(a, "takes"), entry(b, "takes"));
    assert_eq!(x.body, y.body, "{a}\n{b}");
    assert_eq!(x.text == y.text, text_too, "{a}\n{b}");
}

fn different(a: &str, b: &str) {
    assert_ne!(entry(a, "takes").body, entry(b, "takes").body, "{a}\n{b}");
}

#[test]
fn layout_reasons_and_spelling_do_not_count() {
    let rule = "state n: Int = 0;\n@why(\"a\") @guard(n <= 3 and k in [1, 2] else Full) rule takes(k: Int) = { n = max(n, k); }\nfn max(a: Int, b: Int) -> Int = a;";
    same(rule, &rule.replace(' ', "\n  "), true);
    same(rule, &rule.replace("rule", "// a remark\nrule"), true);
    same(rule, &rule.replace("<=", "≤").replace(" and ", " ∧ ").replace(" in ", " ∈ "), true);
    same(rule, &rule.replace("[1, 2]", "[1, 2,]").replace("(n, k)", "(n, k,)").replace("(k: Int)", "(k: Int,)"), true);
    same(rule, &rule.replace("@why(\"a\")", "@why(\"b\")"), false);
    same(rule, &rule.replace("@why(\"a\")", ""), false);
}

#[test]
fn whatever_it_says_counts() {
    let rule = "type Seat = Free | Held(by: Text);\nstate n: Int = 0;\nstate s: Seat = Free;\n\
                @guard(n < 3 else Full, n > 0 else None) rule takes(k: Int) = { s = Free; n = n + 1; }";
    different(rule, &rule.replace("+ 1", "+ 2"));
    different(rule, &rule.replace("n < 3 else Full, n > 0 else None", "n > 0 else None, n < 3 else Full"));
    different(rule, &rule.replace("s = Free;", "s = Held(\"\");"));
    different(rule, &rule.replace("k: Int", "j: Int"));
    different(rule, &rule.replace("rule takes", "pub rule takes"));
    different(rule, &rule.replace("s = Free; ", ""));
    different("fn takes() -> Text = \"a b\";", "fn takes() -> Text = \"a  b\";");
    // The comma makes a tuple of one.
    different("fn takes(a: Int) -> Int = (a);", "fn takes(a: Int) -> Int = (a,);");
    different("fn takes(a: Int) -> Int = { return (a); }", "fn takes(a: Int) -> Int = { return (a,); }");
}

/// Every text of the corpus, laid out anew.
#[test]
fn the_formatter_changes_no_hash() {
    let mut texts = 0;
    for (name, dir) in corpus() {
        let p = load(&dir);
        let modules = p.modules.iter().skip(1).filter(|m| m.library.is_none());
        let sources = modules.map(|m| {
            texts += 1;
            let file = p.info(m.decls[0]).span.file;
            let new = spec_lang_syntax::format(file, &p.sources.get(file).unwrap().text).unwrap();
            (m.name.clone(), m.path.clone(), new)
        });
        let new = load_sources_with(sources.collect(), &LibPath::for_project(&dir)).unwrap();
        let (old, new) = (index(&p), index(&new));
        for d in &old.decls {
            let after = new.by_name(&d.name).unwrap();
            assert_eq!((d.body, d.iface, d.text), (after.body, after.iface, after.text), "{name}: {}", d.name);
        }
        assert_eq!(old.program(), new.program(), "{name}");
    }
    assert!(texts > 50, "formatted only {texts} modules");
}

/// The text of `takes` is the same, and one word in it has come to mean something else.
#[test]
fn a_word_that_means_another_declaration_counts() {
    let user = |used: &str, body: &str| {
        let text = format!("use {used};\nfn takes(k: Int) -> Text = {body};");
        let limit = "pub const limit: Int = 1;";
        let p = program(&[("a", limit), ("b", limit), ("m", &text)]);
        index(&p).by_name("m.takes").unwrap().clone()
    };
    // The last two write a keyword and what follows it as one word, which the grammar allows.
    let bodies = [
        "if limit > k then \"\" else \"x\"",
        "\"at {limit}\"",
        "if k > 0 then \"\" else\"{limit}\"",
        "if (if k > 0 then k elselimit) > 1 then \"\" else \"x\"",
    ];
    for body in bodies {
        assert_ne!(user("a.limit", body).body, user("b.limit", body).body, "{body}");
    }
    // A name a pattern binds compares once something has that name.
    let matches = "fn takes(k: Int) -> Int = match k { other => 1; }";
    different(matches, &format!("{matches}\nconst other: Int = 7;"));
    // Not every word is a name: a field, a label and a text are only themselves.
    let labels = "type P(x: Int);\nfn takes(p: P) -> Text = if p.with(x: 1).x > 0 then \"x\" else \"\\{x} x\";";
    same(labels, &format!("{labels}\nconst x: Int = 7;"), true);
}

#[test]
fn a_local_goes_by_its_place_and_a_parameter_by_its_name() {
    let hash = |local: &str, param: &str| {
        let text =
            format!("fn takes({param}: Int) -> Int = {{ let {local} = {param} + 1; return {local} * {param}; }}");
        let p = module(&text);
        let names = Names::of(&p).local("m", local, &[0, 1]).local("m", param, &[0, 1, 2]);
        names.index(&Moves::default()).by_name("m.takes").unwrap().body
    };
    assert_eq!(hash("sum", "k"), hash("total", "k"));
    assert_ne!(hash("sum", "k"), hash("sum", "j"));
    // With a type written on it a local is no parameter, and neither is that of a lambda in a claim.
    let typed = |local: &str, item: &str| {
        let head = format!("xs: List[Int] where self.all({item} => {item} > 0)");
        let p = module(&format!("fn takes({head}) -> Int = {{ let {local}: Int = 1; return {local}; }}"));
        let names = Names::of(&p).local("m", local, &[0, 1]).local("m", item, &[0, 1]);
        names.index(&Moves::default()).by_name("m.takes").unwrap().body
    };
    assert_eq!(typed("sum", "x"), typed("total", "y"));
    // Which local it is does count.
    let swapped = |body: &str, a: [usize; 2], b: [usize; 2]| {
        let p = module(&format!("fn takes() -> Int = {{ let a = 1; let b = 2; return {body}; }}"));
        let names = Names::of(&p).local("m", "a", &a).local("m", "b", &b);
        names.index(&Moves::default()).by_name("m.takes").unwrap().body
    };
    assert_ne!(swapped("a - b", [0, 1], [0, 1]), swapped("b - a", [0, 1], [0, 1]));
}

const BOARD: (&str, &str) = ("todo.board", "state n: Int = 0;\n@uses(n.write) pub rule add() = { n = n + 1; }");

#[test]
fn a_name_and_a_path_to_it_are_one() {
    let path = program(&[BOARD, ("m", "use todo.board;\nrule takes() = { board.add(); }")]);
    let name = program(&[BOARD, ("m", "use todo.board.add;\nrule takes() = { add(); }")]);
    let add = |p| NameTarget::Decl(decl(p, "board.add"));
    let board = NameTarget::Module(path.find_module("todo.board").unwrap().id);
    let by_path = Names::of(&path).is("m", "board", 1, board).is("m", "add", 0, add(&path)).index(&Moves::default());
    let by_name = Names::of(&name).is("m", "add", 1, add(&name)).index(&Moves::default());
    assert_eq!(by_path.by_name("m.takes").unwrap().body, by_name.by_name("m.takes").unwrap().body);
    // Nobody recorded the words: two hashes, which costs a run and hides nothing.
    assert_ne!(index(&path).by_name("m.takes").unwrap().body, index(&name).by_name("m.takes").unwrap().body);
}

#[test]
fn a_renamed_declaration_keeps_its_users_when_the_move_is_known() {
    let named = |callee: &str, moves: &Moves| {
        let p = module(&format!("fn {callee}() -> Int = 1;\nfn takes() -> Int = {callee}();"));
        let to = NameTarget::Decl(decl(&p, callee));
        let index = Names::of(&p).is("m", callee, 1, to).index(moves);
        (index.by_name("m.takes").unwrap().clone(), index.by_name(&format!("m.{callee}")).unwrap().clone())
    };
    let none = Moves::default();
    let mut moves = Moves::default();
    moves.moved("m.one", "m.single");
    let (before, one) = named("one", &none);
    assert_ne!(named("single", &none).0.body, before.body);
    let (user, single) = named("single", &moves);
    assert_eq!((user.body, user.text), (before.body, before.text));
    assert_eq!((single.id.as_str(), single.body, single.iface), ("m.one", one.body, one.iface));
    assert_ne!(single.text, one.text);
}

#[test]
fn a_library_is_part_of_what_its_words_mean() {
    let text = "use box;\nstate n: Int = 0;\n@uses(n.write) rule plain() = { n = 1; }\n\
                rule takes() = { pen.dot(); }\n@target(rust) @box(3) app Boxed(rules: [takes]);";
    let vocab = "@allows(app) note box(size: 1..=9);\n@uses(ink.write) handler pen { rule dot(); }\n";
    let of = |vocab: &str| index(&with_library(&[("m", text)], vocab));
    let (old, new) = (of(vocab), of(&vocab.replace("1..=9", "1..=8")));
    let changed = |name: &str| old.by_name(name).unwrap().body != new.by_name(name).unwrap().body;
    assert_eq!(["m.n", "m.plain", "m.takes", "m.Boxed"].map(changed), [false, false, true, true]);
    assert_ne!(old.program(), new.program());
}

/// An app with a library's shape is the library's to read, also when it uses no word of it.
#[test]
fn a_library_is_part_of_an_app_of_its_shape() {
    let vocab = "app Crate(start: rule);\n@allows(app) note seal(name: Text);\n";
    let text = "use box;\nstate n: Int = 0;\nrule go() = { n = 1; }\napp Shaped(start: go);";
    let of = |vocab: &str| index(&with_library(&[("m", text)], vocab)).by_name("m.Shaped").unwrap().body;
    assert_ne!(of(vocab), of(&vocab.replace("Text", "1..=9")));
}
