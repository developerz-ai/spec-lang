//! Kinds that a module or a library declares, and what each use of one becomes.

#![allow(clippy::panic, clippy::unwrap_used)]

use spec_lang_ir::*;
use std::collections::BTreeSet;

fn try_load(modules: &[(&str, &str)]) -> Result<Program, LoadFailure> {
    let sources = modules.iter().map(|(name, text)| (name.to_string(), format!("{name}.slg"), text.to_string()));
    load_sources_with(sources.collect(), &LibPath::bundled())
}

fn load(modules: &[(&str, &str)]) -> Program {
    try_load(modules).unwrap_or_else(|e| panic!("{}", e.render()))
}

const HOUSE: &str = "\
use vocab;
@allows(counter, answer) note most(is: Int = 9);
@allows(module)
kind counter -> Int {
  pub state this: Int = 0;
  pub const start: Int = body;
  @when(given(most)) const limit: Int = most.is;
  pub rule up(by: Int) = { let n = twice(by); this = this + n; }
}
@allows(module)
kind answer[T](data: List[Field]) -> T { pub fn this(data) -> T = body; fn both(data) -> List[T] = [this(data), body]; }
fn twice(n: Int) -> Int = n * 2;
const size: Int = 100;
";

/// The names of the declarations of `module`, in order.
fn declared(p: &Program, module: &str) -> Vec<String> {
    let m = p.find_module(module).unwrap();
    m.decls.iter().map(|d| format!("{} {}", p.kind_of(*d), p.info(*d).name)).collect()
}

#[test]
fn a_use_becomes_its_parts_in_the_place_where_it_stands() {
    let p = load(&[
        ("house", HOUSE),
        ("hall", "use house;\nstate a: Int = 0;\n@most pub counter seats = 3;\nstate b: Int = 0;\n"),
    ]);
    let parts = ["state seats", "const seats.start", "const seats.limit", "rule seats.up"];
    let all: Vec<&str> = ["state a"].into_iter().chain(parts).chain(["state b"]).collect();
    assert_eq!(declared(&p, "hall"), all);
    let [x] = &p.expansions[..] else { panic!("{:?}", p.expansions) };
    assert_eq!((x.word.as_str(), x.name.as_str()), ("counter", "seats"));
    let roles: Vec<&str> = x.parts.iter().map(|(role, _)| role.as_str()).collect();
    assert_eq!(roles, ["", "start", "limit", "up"]);
    assert_eq!(x.notes.iter().map(NoteUse::to_string).collect::<Vec<_>>(), ["most(9)"]);
    let kind = p.kind(x.of.unwrap());
    assert_eq!((kind.info.name.as_str(), p.declared_by(&kind.info), kind.data), ("counter", "house", false));
    let seats = p.find_decl("seats").unwrap();
    assert_eq!(p.role(seats, "up"), Some(p.find_decl("seats.up").unwrap()));
    assert_eq!(p.find_decl("up"), Err(Vec::new()), "a part is called with its use");
    assert_eq!((p.role(seats, "down"), p.role(p.find_decl("a").unwrap(), "up")), (None, None));
    assert_eq!((p.written_kind(seats), p.is_part(seats), p.is_part(x.parts[1].1)), ("counter", false, true));
    // Each is of the text of the use, and the use is the tree of the one it names.
    for (role, d) in &x.parts {
        let info = p.info(*d);
        assert_eq!(p.snippet(info.span), "@most pub counter seats = 3;", "{role}");
        assert_eq!(p.snippet(info.name_span), "seats", "{role}");
        assert_eq!(p.ast_of(*d).map(|tree| tree.kind.dotted()), role.is_empty().then(|| "counter".into()), "{role}");
    }
    // What is not `pub` in the kind stays the module's.
    let public = x.parts.iter().filter(|(_, d)| p.info(*d).is_pub).map(|(role, _)| role.as_str());
    assert_eq!(public.collect::<Vec<_>>(), ["", "start", "up"]);
}

/// A name means what it means in the file it is written in.
#[test]
fn a_template_and_a_use_do_not_see_each_others_names() {
    // `twice`, `size` and the local `n` are names of both.
    let src = "use house.answer;\nuse house.counter;\nfn twice(n: Int) -> Text = \"{n}\";\nconst size: Int = 5;\n\
        counter seats = size;\nanswer line(n: Int) -> Text = twice(n + size);\n";
    let p = load(&[("house", HOUSE), ("hall", src)]);
    let module_of = |name: &str| p.module(p.info(p.find_decl(name).unwrap()).module).name.clone();
    assert_eq!(module_of("seats.up"), "hall");
    let called = |name: &str| {
        let refs = refs::decl_refs(&p).remove(&p.find_decl(name).unwrap()).unwrap();
        refs.into_iter().map(|d| p.qualified(p.info(d))).collect::<Vec<_>>()
    };
    assert_eq!(called("seats.up"), ["hall.seats", "house.twice"]);
    assert_eq!(called("seats.start"), ["hall.size"]);
    assert_eq!(called("hall.line"), ["hall.size", "hall.twice"]);
}

/// Each once, however many uses a kind has. `this`, its data and body, and a local of the template mean another thing in
/// each use, so they have no meaning here.
#[test]
fn the_words_of_a_template_mean_what_they_mean_in_its_module() {
    let uses = "use house;\ncounter seats = 1;\ncounter doors = 2;\n";
    for hall in ["use house;\n", uses] {
        let p = load(&[("house", HOUSE), ("hall", hall)]);
        let kinds = [p.find_decl("counter").unwrap(), p.find_decl("answer").unwrap()].map(|k| p.info(k).span);
        let inside = |n: &&NameUse| kinds.iter().any(|k| k.file == n.span.file && k.lo < n.span.lo && n.span.hi < k.hi);
        let words = p.names.iter().filter(inside).filter(|n| !matches!(n.to, NameTarget::Decl(DeclRef::Kind(_))));
        let words = words.map(|n| match n.to {
            NameTarget::Decl(d) => (p.snippet(n.span), p.kind_of(d), p.qualified(p.info(d))),
            ref other => panic!("{} means {other:?}", p.snippet(n.span)),
        });
        let most = || ("most", "note", "house.most".to_string());
        let want = [("when", "note", "vocab.when".into()), most(), most(), ("twice", "fn", "house.twice".into())];
        assert_eq!(words.collect::<Vec<_>>(), want, "{hall}");
        // `given` is in no table, and still what `use vocab;` is for.
        let asked = &p.find_module("house").unwrap().words.asks;
        assert_eq!(asked.iter().map(|m| p.module(*m).name.as_str()).collect::<Vec<_>>(), ["vocab"]);
    }
}

#[test]
fn an_error_of_a_use_is_told_where_the_use_is() {
    let bad = [
        "counter seats = \"three\" + nobody;",
        "counter seats = 3;\nstate seats: Int = 0;",
        "@most(\"nine\") counter seats = 3;",
        "@most(1, 2) counter seats = 3;",
        "@most @most counter seats = 3;",
        "@most(at: 1) counter seats = 3;",
        "@guard(true else Full) counter seats = 3;",
        "counter seats;",
        "counter seats(n: Int) = 3;",
        "answer line;",
        "answer line(n: Nothing) -> Int = 1;",
        "answer line(n: Int, n: Int) -> Int = 1;",
        "answer line(n: Int) = 1;",
        "answer line(n: Int) -> Nothing = 1;",
        "rule add() = { seats.up(1); }\nanswer seats(n: Int) -> Int = n;",
        "answer line(n: Int) -> Int = this(n);",
        "answer line(n: Int) -> Int = twice(n);",
        "answer line(n: Int) -> Int = { var twice = m; return n; }",
    ];
    for src in bad {
        let failure = try_load(&[("house", HOUSE), ("hall", &format!("use house;\n{src}\n"))]).map(|_| ()).unwrap_err();
        for e in &failure.errors {
            let at = e.span.map(|s| failure.sources.location(s).path);
            assert_eq!(at.as_deref(), Some("hall.slg"), "{src}\n{}", failure.render());
        }
    }
}

#[test]
fn a_program_is_opened_the_same_each_time_and_grows_with_its_uses() {
    let src = |n: usize| {
        let uses = (0..n).map(|i| format!("counter c{i} = {i};\n"));
        format!("use house;\n{}", uses.collect::<String>())
    };
    let one = load(&[("house", HOUSE), ("hall", &src(1))]);
    let many = load(&[("house", HOUSE), ("hall", &src(200))]);
    assert_eq!(one.find_module("hall").unwrap().decls.len(), 3);
    assert_eq!(many.find_module("hall").unwrap().decls.len(), 600);
    let ids: BTreeSet<DeclRef> = many.expansions.iter().flat_map(|x| &x.parts).map(|(_, d)| *d).collect();
    assert_eq!(ids.len(), 600);
    let again = load(&[("house", HOUSE), ("hall", &src(200))]);
    assert_eq!(format!("{:?}", many.expansions), format!("{:?}", again.expansions));
}

const ROWS: &str = "\
use vocab;
@allows(table) @repeats note unique(by: List[Name]);
@allows(module)
kind table(data: List[Field]) {
  pub type this(data);
  state this: Map[Int, this];
  @uses(this[at].write) @guard(unique.all(u => not this.values.any(old => u.by.all(f => old.f == row.f))) else Alike)
  pub rule put(at: Int, row: this) = { this[at] = row; }
  @each(f in data) pub fn column(rows: List[this]) -> List[f.type] = rows.map(row => row.f);
  @each(f in data.filter(f => f.optional and f.name != \"id\")) const usual: f.type = f.default;
  @each(u in unique) pub const alike: Int = [u.by.map(f => 1)].size;
  pub const width: Int = [data.map(f => 1)].size;
}
";

/// One word is the type and the state of a use. Which of them is meant is known by where it stands.
#[test]
fn a_type_and_a_state_of_one_use_share_its_name() {
    let src = "use house;\npub table Seat(row: Int, taken: Bool = false);\n\
        @uses(Seat[n].write) pub rule take(n: Int) = { Seat[n].taken = true; }\n\
        fn free(s: Seat) -> Int = match s { Seat(row, taken) => if taken then 0 else row; }\n\
        @given(Seat -> Map(1 -> Seat(1)), Seat[1].taken -> true)\ntest t = { assert Seat[1] == Seat(1, taken: true); }\n";
    let p = load(&[("house", ROWS), ("hall", src)]);
    let parts = ["type Seat", "state Seat", "rule Seat.put", "fn Seat.column_row", "fn Seat.column_taken"];
    let all = declared(&p, "hall");
    assert_eq!(all[..5], parts, "{all:?}");
    assert_eq!(all[5..7], ["const Seat.usual_taken", "const Seat.width"], "{all:?}");
    let [x] = &p.expansions[..] else { panic!("{:?}", p.expansions) };
    let (ty, state) = (x.parts[0].1, x.parts[1].1);
    assert_eq!((x.decl(), p.find_decl("hall.Seat")), (Some(ty), Ok(ty)));
    assert!(!p.is_part(ty) && p.is_part(state));
    // Every word of the program is the type's: it is the name of the use.
    let hall = p.info(ty).span.file;
    let words = p.names.iter().filter(|n| n.span.file == hall && p.snippet(n.span) == "Seat");
    let mut meant: Vec<NameTarget> = words.map(|n| n.to).collect();
    assert_eq!(meant.len(), 10, "{meant:?}");
    meant.dedup();
    assert_eq!(meant, [NameTarget::Decl(ty)]);
    let twice = [
        "type Seat(row: Int);\nstate Seat: Map[Int, Int];",
        "use house;\ntable Seat(row: Int);\nstate Seat: Int = 0;",
        "use house;\nstate Seat: Int = 0;\ntable Seat(row: Int);",
        "use house;\ntable Seat(row: Int);\ntable Seat(row: Int);",
    ];
    for src in twice {
        let failure = try_load(&[("house", ROWS), ("hall", src)]).map(|_| ()).unwrap_err();
        assert!(failure.errors.iter().any(|e| e.code == "E-NAME-AMBIG"), "{src}\n{}", failure.render());
    }
}

#[test]
fn a_child_is_copied_for_each_item_of_a_list() {
    let load_hall = |src: &str| load(&[("house", ROWS), ("hall", &format!("use house;\n{src}\n"))]);
    let roles = |p: &Program| p.expansions[0].parts.iter().map(|(role, _)| role.clone()).collect::<Vec<_>>();
    let p = load_hall("@unique(row, n) @unique(who) table Seat(row: Int, n: Int = 1, who: Text = \"\");");
    let want = [
        "",
        "",
        "put",
        "column_row",
        "column_n",
        "column_who",
        "usual_n",
        "usual_who",
        "alike_row_n",
        "alike_who",
        "width",
    ];
    assert_eq!(roles(&p), want);
    let size = |name: &str| {
        let DeclRef::Const(c) = p.find_decl(name).unwrap() else { panic!("{name}") };
        let mut items = None;
        visit::walk_expr(&p, &p.constant(c).value, &mut |e| {
            if let ExprKind::List(all) = &e.kind {
                items = Some(all.len());
            }
        });
        items
    };
    assert_eq!(["Seat.width", "Seat.alike_row_n", "Seat.alike_who"].map(size), [Some(3), Some(2), Some(1)]);
    assert_eq!(roles(&load_hall("table Seat;")).len(), 4, "without fields and notes no copy");
}

const KEEP: &str = "\
use vocab;
@allows(state)
note old[T](by: Name, most: Int = 2, loud: Bool = false) -> T {
  @uses(this.write) pub rule purge(n: Int) = { for k in this.keys.filter(k => this[k].by > n).take(most) { this.remove(k); } }
  fn first(rows: T) -> Bool = rows.size > 0;
  @when(loud) const shout: Int = most;
}
@allows(rule, fn) note least[T](of: Name, n: T) -> T {
  @guard(of >= n else TooLow) rule this;
  @guard(of >= n else TooLow) fn this;
  pub fn least(data) -> T = n;
}
";

/// A note with children: they stand beside what the note is on, which stays what it is.
#[test]
fn a_note_may_stand_for_declarations() {
    let src = "use keep;\ntype Row(at: Int);\n@old(at, loud: true) state rows: Map[Int, Row];\n\
        @old(at) pub state others: Map[Int, Row];\n@least(a, 1) @why(\"up\") pub rule up(a: Int) -> Int = a + 1;\n\
        @least(a, 1) @least(a, 2) fn twice(a: Int) -> Int = a + 2;\n";
    let failure = try_load(&[("keep", KEEP), ("hall", src)]).map(|_| ()).unwrap_err();
    assert!(failure.errors.iter().any(|e| e.code == "E-NAME-AMBIG"), "{}", failure.render());
    let p = load(&[("keep", KEEP), ("hall", src.split_once("@least(a, 1) @least(a, 2)").unwrap().0)]);
    let all = declared(&p, "hall");
    let rows = ["type Row", "state rows", "rule rows.purge", "fn rows.first", "const rows.shout"];
    let rest = ["state others", "rule others.purge", "fn others.first", "rule up", "fn up.least"];
    assert_eq!(all, [rows, rest].concat());
    let find = |name: &str| p.find_decl(name).unwrap();
    assert_eq!((p.written_kind(find("rows")), p.is_part(find("rows"))), ("state", false));
    assert_eq!(p.part_of(find("rows.purge")).as_deref(), Some("@old on rows"));
    assert_eq!(p.role(find("up"), "least"), Some(find("up.least")));
    assert!(
        p.info(find("others.purge")).is_pub && !p.info(find("rows.purge")).is_pub,
        "`pub` goes as far as the state"
    );
    let DeclRef::Rule(up) = find("up") else { panic!() };
    assert_eq!(p.rule(up).guards.len(), 1, "a child `rule this;` gives it its notes");
    // The note is on it all the same.
    assert_eq!(p.info(find("rows")).words.iter().map(NoteUse::to_string).collect::<Vec<_>>(), ["old(at, 2, true)"]);
}

#[test]
fn an_error_of_a_note_is_told_where_it_stands() {
    let bad = [
        "@old state rows: Map[Int, Row];",
        "@old(at, most: \"2\") state rows: Map[Int, Row];",
        "@old(at) fn rows() -> Int = 0;",
        "@old(at) @old(at) state rows: Map[Int, Row];",
    ];
    for src in bad {
        let hall = format!("use keep;\ntype Row(at: Int);\n{src}\n");
        let failure = try_load(&[("keep", KEEP), ("hall", &hall)]).map(|_| ()).unwrap_err();
        for e in &failure.errors {
            let at = e.span.map(|s| failure.sources.location(s).path);
            assert_eq!(at.as_deref(), Some("hall.slg"), "{src}\n{}", failure.render());
        }
    }
}

/// The library `errors`, whose default status asks where the program raises an error.
#[test]
fn where_an_error_is_raised_is_known() {
    let src = "use errors;\nerror A = \"a\";\nerror B = \"b\";\nerror C = \"c\";\nerror D = \"d\";\n\
        @guard(n > 0 else A, n > 1 else D) rule r(n: Int) = { if n > 3 { fail B; } }\n\
        fn f(n: Int) -> Int = if n > 0 then n else fail D;\n\
        test t = { r(0) -> fail C; }\n";
    let p = load(&[("m", src)]);
    let raised = |error: &str| {
        let d = p.role(p.find_decl(error).unwrap(), "status").unwrap();
        let DeclRef::Const(c) = d else { panic!("{d:?}") };
        let mut sites = Vec::new();
        visit::walk_expr(&p, &p.constant(c).value, &mut |e| {
            if let ExprKind::Text(site) = &e.kind {
                sites.push(site.clone());
            }
        });
        sites
    };
    assert_eq!(raised("m.A"), ["guard"]);
    assert_eq!(raised("m.B"), ["fail"]);
    assert_eq!(raised("m.C"), Vec::<String>::new(), "a test says what it expects");
    assert_eq!(raised("m.D"), ["fail", "guard"]);
}

#[test]
fn a_contract_goes_to_the_child_that_is_what_the_use_writes() {
    let house = "use vocab;\n@allows(module)\nkind runs(data: List[Field]) -> () {\n\
        rule one(data) = body;\n  pub rule this() = { this.one(data.map(f => f.default)); }\n}\n";
    let hall = "use house;\nstate n: Int = 0;\n@why(\"on\") @pre(by < 9) @post(n >= by) @uses(n.write)\n\
        pub runs step(by: Int = 1) = { n = n + by; }\n";
    let p = load(&[("house", house), ("hall", hall)]);
    let rule = |name: &str| match p.find_decl(name) {
        Ok(DeclRef::Rule(r)) => p.rule(r),
        other => panic!("{name}: {other:?}"),
    };
    let (this, one) = (rule("step"), rule("step.one"));
    assert_eq!((one.pre.len(), one.post.len(), this.pre.len(), this.post.len()), (1, 1, 0, 0));
    assert_eq!((this.info.why.as_deref(), one.info.why.as_deref()), (Some("on"), None));

    // Where the code stands twice, the contract is of both.
    let house = "use vocab;\n@allows(module)\nkind runs(data: List[Field]) -> () {\n\
        rule one(data) = body;\n  rule other(data) = body;\n  pub rule this() = { }\n}\n";
    let p = load(&[("house", house), ("hall", hall)]);
    let pre = |name: &str| match p.find_decl(name) {
        Ok(DeclRef::Rule(r)) => p.rule(r).pre.len(),
        other => panic!("{name}: {other:?}"),
    };
    assert_eq!([pre("step.one"), pre("step.other"), pre("step")], [1, 1, 0]);
}

#[test]
fn a_note_stands_for_declarations_beside_a_use_of_a_kind() {
    let keep = "use vocab;\n\
        @allows(module) kind query[T](data: List[Field]) -> T { pub fn this(data) -> T = body; }\n\
        @allows(query) note cached(size: 1..=9 = 1);\n\
        @allows(query) note both[T](most: 1..=9) -> T {\n\
          @cached(3) query this;\n  pub fn twice(data) -> List[T] = [this(data), body];\n  pub const most: Int = most;\n}\n";
    let yard =
        "use keep;\n@allows(module) kind store { state this: Int = 0; @both(2) query size(n: Int) -> Int = n; }\n";
    let p = load(&[
        ("keep", keep),
        ("yard", yard),
        ("hall", "use keep;\nuse yard;\n@both(4) pub query up(n: Int) -> Int = n + 1;\nstore Box;\n"),
    ]);
    let all = [
        "fn up",
        "fn up.twice",
        "const up.most",
        "state Box",
        "fn Box.size",
        "fn Box.size.twice",
        "const Box.size.most",
    ];
    assert_eq!(declared(&p, "hall"), all);
    let up = p.expansion(p.find_decl("up").unwrap()).unwrap();
    assert_eq!(up.notes.iter().map(NoteUse::to_string).collect::<Vec<_>>(), ["both(4)"]);
    let wrong = |src: &str| {
        let src = format!("use keep;\n{src}\n");
        try_load(&[("keep", keep), ("hall", &src)]).map(|_| ()).unwrap_err().errors[0].code
    };
    assert_eq!(wrong("@both(0) query up(n: Int) -> Int = n;"), "E-NOTE-ARG");
    // It names one note twice, its own and the added one.
    assert_eq!(wrong("@both(1) @cached query up(n: Int) -> Int = n;"), "E-NOTE-DUP");
}
