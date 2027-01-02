//! An app that answers whoever asks from outside, on a library written here: what it cannot have, and what it can say.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

mod support;

use spec_lang_diag::Diag;
use spec_lang_emit::library::Runtimes;
use spec_lang_emit::model::{AppModel, Shape};
use spec_lang_ir::{LibPath, load_sources_with};
use spec_lang_lir::facts::Facts;
use spec_lang_types::Checked;
use support::{Program, SHELL, directory, program};

/// A library that listens: a question, a change, and the two ways to say who asks.
const NET: &str = "use shell.bin;
pub type Path = Text where self.starts_with(\"/\");
handler net {
  @allows(on, fn)
  note ask(path: Path);
  @allows(on, rule)
  note put(path: Path);
  @allows(on, fn)
  note key();
  @allows(on, fn)
  note badge(name: Text);
}
app Net(queries: [fn] = [], callers: [fn] = []);
";
const NET_CONF: &str = "executable = bin.name
requires = shell
waits = .
stays = shell.serve
stays = shell.about
paths = net.ask net.put
words = net.ask
callers = net.key net.badge
";
const SHELL_CONF: &str = "executable = bin.name\ncommands = cmd\nwaits = later\nstays = cmd.serve\n";
const WHO: &str = "state users: Map[Text, Id[User]];
rule add(key: Text, user: Id[User]) = { users[key] = user; }
@on(net.key())
pub fn who(key: Text) -> Option[Id[User]] = users.get(key);
";

fn net_app(test: &str, body: &str) -> Program {
    let libs = directory(
        test,
        &[
            ("shell/vocab.slg", SHELL),
            ("shell/real/lang/runtime.conf", SHELL_CONF),
            ("shell/real/lang/main.x", "main"),
            ("shell/real/lang/later/loop.x", "loop"),
            ("net/vocab.slg", NET),
            ("net/real/lang/runtime.conf", NET_CONF),
            ("net/real/lang/serve.x", "serve"),
        ],
    );
    program(libs, &[("m", &format!("use net;\n{body}"))])
}

fn model(p: &Program) -> Result<AppModel, Vec<Diag>> {
    Runtimes::of(&p.lir, &p.facts, p.app(), "lang").unwrap_or_else(|ds| panic!("{ds:?}")).model(
        &p.lir,
        &p.facts,
        p.app(),
    )
}

/// Each refusal, after the declaration that it is about.
fn refusals(test: &str, body: &str) -> Vec<String> {
    let refused = model(&net_app(test, body)).err().unwrap_or_default();
    assert!(refused.iter().all(|d| d.code == "E-UNSUPPORTED"), "{refused:?}");
    let one = |d: Diag| {
        format!("{}: {}", d.decl.unwrap_or_default(), d.message.strip_prefix("unsupported: ").unwrap_or(&d.message))
    };
    refused.into_iter().map(one).collect()
}

#[test]
fn whoever_builds_on_a_shell_runs_the_app_and_it_stays() {
    let p = net_app(
        "runner",
        "state n: Int = 0;
@on(cmd(\"up\"))
rule up() = { n = n + 1; }
@on(net.ask(\"/n\"))
fn now_at() -> Int = n;
@bin(\"tally\")
app Tally(rules: [up], queries: [now_at]);",
    );
    let r = Runtimes::of(&p.lir, &p.facts, p.app(), "lang").unwrap();
    assert_eq!(r.all().map(|r| r.library.as_str()).collect::<Vec<_>>(), ["net", "shell"]);
    assert_eq!(r.executable, "tally");
    let model = r.model(&p.lir, &p.facts, p.app()).unwrap();
    let waits = model.waits.expect("it stays, so it has the turns of an app in which something waits");
    assert!(!waits.falls && waits.states.is_empty() && waits.tasks.is_empty());
    assert_eq!(r.runner.of_waits("mod.x").as_deref(), Some("mod.x"), "all of the runtime is for one that stays");
}

/// What `spec-lang test` says of an app is what a build says: a library that only helps does not make it stay.
#[test]
fn whoever_runs_the_app_says_whether_it_stays() {
    let libs = directory(
        "helper",
        &[
            ("shell/vocab.slg", SHELL),
            ("shell/real/lang/runtime.conf", SHELL_CONF),
            ("lamp/vocab.slg", "@allows(app)\nnote lamp(name: Text);\n"),
            ("lamp/real/lang/runtime.conf", "waits = .\n"),
        ],
    );
    let text =
        "use shell;\nuse lamp;\n@on(cmd(\"serve\"))\nrule go() = { }\n@lamp(\"a\")\n@bin(\"a\")\napp A(rules: [go]);";
    let sources = vec![("m".to_string(), "m.slg".to_string(), text.to_string())];
    let lib = LibPath { dirs: vec![libs], ..LibPath::default() };
    let p = load_sources_with(sources, &lib).unwrap_or_else(|f| panic!("{}", f.render()));
    let told = spec_lang_emit::declared(&p, &p.apps[0], "lang");
    assert!(told.is_empty(), "{told:?}");
    let lir = spec_lang_lir::lower(&Checked::typed(p).unwrap()).unwrap();
    let facts = Facts::of(&lir);
    let built = Runtimes::of(&lir, &facts, &lir.apps[0], "lang").unwrap();
    assert_eq!(built.runner.library, "shell");
    assert!(built.model(&lir, &facts, &lir.apps[0]).is_ok());
}

/// It is due again and again, whatever it does: so the app has a `serve` of its own, for a build and for `spec-lang test`.
#[test]
fn an_app_that_names_a_timer_stays() {
    let libs = directory(
        "rings",
        &[
            ("shell/vocab.slg", SHELL),
            ("shell/real/lang/runtime.conf", SHELL_CONF),
            ("shell/real/lang/later/loop.x", "loop"),
        ],
    );
    let of = |rings: &str, rules: &str| {
        let text = format!(
            "use shell;\nstate n: Int = 0;\n{rings}\n@on(cmd(\"serve\"))\nrule go() = {{ n = 1; }}\n@bin(\"a\")\napp A(rules: [{rules}]);"
        );
        let sources = vec![("m".to_string(), "m.slg".to_string(), text)];
        let lib = LibPath { dirs: vec![libs.clone()], ..LibPath::default() };
        let p = load_sources_with(sources, &lib).unwrap_or_else(|f| panic!("{}", f.render()));
        let told = spec_lang_emit::declared(&p, &p.apps[0], "lang");
        let lir = spec_lang_lir::lower(&Checked::typed(p).unwrap()).unwrap();
        let facts = Facts::of(&lir);
        let built = Runtimes::of(&lir, &facts, &lir.apps[0], "lang").unwrap().model(&lir, &facts, &lir.apps[0]);
        let messages = |ds: Vec<Diag>| ds.into_iter().map(|d| d.message).collect::<Vec<_>>();
        (messages(told), messages(built.err().unwrap_or_default()))
    };
    let own = "unsupported: the command `serve`, which an app has itself that stays: `cmd(\"serve\")`".to_string();
    for does in ["n = n + 1;", "say.line(\"a\");", ""] {
        let timer = format!("@on(every(1h))\nrule ring() = {{ {does} }}");
        assert_eq!(of(&timer, "go, ring"), (vec![own.clone()], vec![own.clone()]), "{does}");
    }
    assert_eq!(of("", "go"), (vec![], vec![]));
}

#[test]
fn the_commands_of_the_runtime_are_no_rules() {
    let body = |command: &str| {
        format!(
            "@on(cmd(\"{command}\"))\nrule go() = {{ }}\n@on(net.ask(\"/a\"))\nfn a() -> Int = 1;\napp A(rules: [go], queries: [a]);"
        )
    };
    let says = |command: &str| {
        format!("m.go: the command `{command}`, which an app has itself that stays: `cmd(\"{command}\")`")
    };
    assert_eq!(refusals("own_go", &body("go")), [""; 0]);
    assert_eq!(refusals("own_serve", &body("serve")), [says("serve")]);
}

/// Nobody calls one by its trigger, so it is told apart from a rule without one by nothing.
#[test]
fn a_rule_that_the_app_only_reaches_is_no_door() {
    let two = "@on(net.put(\"/a\"))
rule there(xs: List[Int]) = { }
@on(cmd(\"serve\"))
rule here() = { there([1]); }
@on(cmd(\"go\"))
rule go() = { here(); }
app A(rules: [go]);";
    let p = net_app("reached", two);
    let of = |p: &Program| Runtimes::of(&p.lir, &p.facts, p.app(), "lang").unwrap();
    assert_eq!(of(&p).all().map(|r| r.library.as_str()).collect::<Vec<_>>(), ["shell"], "nobody asks it over the net");
    assert!(model(&p).unwrap().waits.is_none(), "so it does not stay");
    let asked = two
        .replace("app A(rules: [go]);", "@on(net.ask(\"/b\"))\nfn b() -> Int = 1;\napp A(rules: [go], queries: [b]);");
    assert_eq!(refusals("reached_and_stays", &asked), [""; 0], "`serve` is still the app's own");
    let named = asked.replace("[go]", "[go, here, there]");
    assert_eq!(refusals("named_and_stays", &named).len(), 1);
}

/// The reply of a command; a request is told it.
#[test]
fn a_reply_that_nobody_sees() {
    let body = "@on(cmd(\"one\"))
rule one() -> Int = { return 1; }
@on(cmd(\"none\"))
rule none_() = { one(); }
@on(cmd(\"both\"))
@on(net.put(\"/both\"))
rule both() -> Int = { return 2; }
rule inner() -> Int = { return 3; }
app A(rules: [one, none_, both, inner]);";
    let p = net_app("unheard", body);
    let r = Runtimes::of(&p.lir, &p.facts, p.app(), "lang").unwrap();
    let names: Vec<_> = r.unheard(&p.lir, p.app()).into_iter().map(|r| p.lir.rule(r).info.name.as_str()).collect();
    assert_eq!(names, ["one"]);
}

#[test]
fn a_path_leads_to_one_declaration() {
    let two = "@on(net.put(\"/a/{x}\"))
rule one(x: Int) = { }
@on(net.put(\"/a/{x}\"))
rule two(x: Int) = { }
@on(net.ask(\"/a/{y}\"))
fn three(y: Int) -> Int = y;
@on(net.ask(\"/a/b\"))
fn four() -> Int = 1;
app A(rules: [one, two], queries: [three, four]);";
    assert_eq!(
        refusals("twice", two),
        [
            "m.two: a second `net.put` of `/a/{x}`, which `m.one` answers",
            "m.three: the path `/a/{y}`, which is `/a/{x}` in `m.one`",
        ],
        "one that is written out is another path"
    );
}

#[test]
fn what_a_path_and_a_query_string_have_is_words() {
    let body = "type P(x: Int);
type Size = Small | Large;
type Way = To(x: Int) | Away;
@on(net.put(\"/{p}/{way}/{xs}/{size}\"))
rule put(p: P, way: Way, xs: List[Int], size: Size, rest: P) = { }
@on(net.ask(\"/a\"))
fn ask(p: P, way: Way, many: List[List[Int]], xs: List[Int], sizes: Set[Size], maybe: Option[Date]) -> P = p;
@on(net.ask(\"/a-{size}\"))
fn part(size: Size) -> Size = size;
@on(net.ask(\"/b/{size}{way}\"))
fn two(size: Size, way: Int) -> Size = size;
app A(rules: [put], queries: [ask, part, two]);";
    assert_eq!(
        refusals("words", body),
        [
            "m.put: the parameter `p` in a path, a `P`: it is not one word",
            "m.put: the parameter `way` in a path, a `Way`: it is not one word",
            "m.put: the parameter `xs` in a path, a `List[Int]`: it is not one word",
            "m.ask: the parameter `p` of `net.ask`, a `P`: a query string has no words for one",
            "m.ask: the parameter `way` of `net.ask`, a `Way`: a query string has no words for one",
            "m.ask: the parameter `many` of `net.ask`, a `List[List[Int]]`: a query string has no words for one",
            "m.part: the path `/a-{size}`: a name in braces is all that stands between two slashes",
            "m.two: the path `/b/{size}{way}`: a name in braces is all that stands between two slashes",
        ]
    );
}

#[test]
fn a_caller_is_whom_the_program_says() {
    let asked = "@on(net.ask(\"/mine\"))\n@access(true)\nfn mine(by: Id[User]) -> Id[User] = by;\n";
    let app = |more: &str| format!("app A(rules: [add], queries: [mine{more}], callers: [who]);");
    assert_eq!(refusals("known", &format!("{WHO}{asked}{}", app(""))), [""; 0]);
    let nobody = "app A(rules: [add], queries: [mine]);";
    assert_eq!(
        refusals("nobody", &format!("{WHO}{asked}{nobody}")),
        ["m.mine: a `by`, and the app names nothing that says who it is"]
    );
    // Whoever has a command too is told how to leave the net out.
    let both = "@on(cmd(\"take\"))\n@on(net.put(\"/take\"))\n@access(true)\nrule take(by: Id[User]) = { }\n";
    let notes = |test: &str, body: &str| {
        let refused = model(&net_app(test, body)).err().unwrap_or_default();
        refused.into_iter().flat_map(|d| d.notes).collect::<Vec<_>>()
    };
    let caller = "a `fn` with `@on(net.key(..))` or `@on(net.badge(..))` does";
    let shell = "an app for a shell alone has no path: it names a rule with `@on(cmd(..))` alone, which calls `take`";
    assert_eq!(notes("nobody_asks", &format!("{WHO}{asked}{nobody}")), [caller]);
    assert_eq!(notes("nobody_takes", &format!("{WHO}{both}app A(rules: [add, take]);")), [caller, shell]);
    let in_path = "@on(net.ask(\"/of/{by}\"))\n@access(true)\nfn of(by: Id[User]) -> Id[User] = by;\n";
    assert_eq!(
        refusals("in_path", &format!("{WHO}{asked}{in_path}{}", app(", of"))),
        ["m.of: a path with the caller in it: whoever asks could say that they are anybody"]
    );
    let other = "@on(net.ask(\"/shop\"))\n@access(true)\nfn shop(by: Option[Id[Shop]]) -> Bool = by == none;\n";
    assert_eq!(
        refusals("other", &format!("{WHO}{asked}{other}{}", app(", shop"))),
        ["m.shop: a `by` that is a `Id[Shop]`, where `m.who` says a `Id[User]`"]
    );
    let maybe = "@on(net.ask(\"/maybe\"))\n@access(true)\nfn maybe(by: Option[Id[User]]) -> Bool = by == none;\n";
    assert_eq!(refusals("maybe", &format!("{WHO}{asked}{maybe}{}", app(", maybe"))), [""; 0]);
}

#[test]
fn a_fn_that_an_app_names_is_asked_for_something() {
    let body = "@on(net.badge(\"x\"))
fn who(key: Int) -> Option[Id[User]] = none;
@on(net.badge(\"y\"))
fn sure(key: Text) -> Id[User] = ONE;
const ONE: Id[User] = Id(1);
fn plain() -> Int = 1;
app A(queries: [plain], callers: [who, sure]);";
    let says = "a `fn` that says whose a key is takes one text and gives an `Option`";
    assert_eq!(
        refusals("fns", body),
        [
            "m.plain: a `fn` that the app `A` names, and no trigger of it says when it is asked".to_string(),
            format!("m.who: {says}"),
            format!("m.sure: {says}"),
        ]
    );
}

/// What each call can end with, and the schemas of what goes in and comes out.
#[test]
fn an_app_can_say_what_it_takes_and_gives() {
    let body = "type Few = Int where self < 9;
type Line(sku: Text[1..=20], count: 1..=99);
type Status = Open | Paid;
type Paid2(by: Status, at: Date, sum: Money[EUR], rate: Decimal[3]);
type Shown = Nothing | One(line: Line, next: Option[Shown]);
type Short(sku: Text, left: Int);
state lines: List[Line];
@on(net.put(\"/lines\"))
@guard(few < 5 else Closed)
rule put(few: Few, line: Line, note: Option[Text] = none) -> Paid2 = {
  if line.count > 3 { fail Short(line.sku, left: 3); }
  lines.push(line);
  return Paid2(Open, at: date\"2026-12-24\", sum: 1EUR, rate: 0.125);
}
@on(net.ask(\"/lines\"))
fn ask(all: Set[Status] = Set(), wide: u8 = 1) -> Map[Text, Shown] = Map();
app A(rules: [put], queries: [ask]);";
    let p = net_app("schemas", body);
    let m = model(&p).unwrap_or_else(|ds| panic!("{ds:?}"));
    let answers = m.answers.expect("its runtime has paths");
    let put = &answers.calls["m.put"];
    assert_eq!(put.fails.iter().map(String::as_str).collect::<Vec<_>>(), ["Closed", "Short"]);
    assert_eq!(
        put.params,
        [
            r##"{"type":"integer","description":"self < 9"}"##,
            r##"{"$ref":"#/components/schemas/Line"}"##,
            r##"{"anyOf":[{"type":"string"},{"type":"null"}]}"##,
        ]
    );
    let short = answers.errors.iter().map(|e| (e.name.as_str(), e.status, e.data.len())).collect::<Vec<_>>();
    assert_eq!(short, [("Short", None, 2)], "`Closed` has no data: its name says it all");
    assert_eq!(
        answers.errors[0].schema,
        r#"{"type":"object","properties":{"sku":{"type":"string"},"left":{"type":"integer"}},"required":["sku","left"],"additionalProperties":false}"#
    );
    let all = answers.schemas;
    for part in [
        r##""Line":{"type":"object","properties":{"sku":{"type":"string","minLength":1,"maxLength":20},"count":{"type":"integer","minimum":1,"maximum":99}},"required":["sku","count"],"additionalProperties":false}"##,
        r##""at":{"type":"string","format":"date"},"sum":{"type":"string","pattern":"^-?[0-9]+\\.[0-9]{2}EUR$"},"rate":{"type":"string","pattern":"^-?[0-9]+\\.[0-9]{3}$"}"##,
        r##""Status":{"type":"string","enum":["Open","Paid"]}"##,
        r##""next":{"anyOf":[{"$ref":"#/components/schemas/Shown"},{"type":"null"}]}"##,
    ] {
        assert!(all.contains(part), "{part}\nis not in\n{all}");
    }
    let paid = m.types.iter().find(|t| t.shown == "Decimal[3]").expect("a decimal is plain data");
    assert_eq!(paid.shape, Shape::Word);
}
