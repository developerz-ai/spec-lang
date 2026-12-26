//! What is known of a value is known of a run that has it. The terms have a value also where no run makes it: a list in a
//! branch that is not taken or behind a stop, an item of an empty list, what an `Option` holds that is `none`. Nothing
//! follows from one of those. That memory holds only so much is said of what every run begins with, and of nothing else.
#![allow(clippy::unwrap_used, clippy::panic)]

use spec_lang_lir::Lir;
use spec_lang_prove::run::{Level, Options, Report, declarations, prove};
use spec_lang_types::Checked;

fn lowered(text: &str) -> (Checked, Lir) {
    let loaded = spec_lang_ir::load_sources(vec![("m".into(), "m.slg".into(), text.into())]);
    let checked = Checked::typed(loaded.unwrap_or_else(|f| panic!("{text}\n{}", f.render()))).unwrap();
    let lir = spec_lang_lir::lower(&checked).unwrap_or_else(|f| panic!("{text}\n{f:?}"));
    (checked, lir)
}

/// The rulings on a program. Of none may a run say that its terms or a proof of it are wrong.
fn reports(text: &str) -> Vec<Report> {
    let (checked, lir) = lowered(text);
    let decls = declarations(&checked.prog, &lir);
    let done = prove(&checked.prog, &lir, &decls, Options { stops: true, ..Options::default() }).unwrap();
    for r in &done {
        assert_eq!(r.audit.wrong, Vec::<String>::new(), "{}: {text}", r.name);
        assert!(r.unsound.is_empty(), "{:?}: {text}", r.unsound);
        assert!(r.audit.runs > 0 || !r.name.starts_with("m.f"), "no run of {}: {text}", r.name);
    }
    done
}

const HEAD: &str = "\
type Yes = Bool where self;
type Small(n: 0..=9);
type Short = Int where (0..<self).list.size < 10;
fn owed(k: 0..=9) -> Int = k;
fn short(k: Short) -> Int = 1;
@pre(k <= 9)
fn asks(k: Int) -> Int = 1;
@post(result == k)
fn same(k: Int) -> 0..=9 = if k >= 0 and k <= 9 then k else 0;
fn deep(k: Int, d: Int) -> Int = if d > 0 then deep(k, d: d - 1) else k;
";

/// What makes something, and the claim that a run keeps which did.
const MAKERS: [(&str, &str); 22] = [
    // The size is a number that is no size.
    ("(0..<k * k).list.size", "k * k - 7"),
    ("(0..<ys.sum()).list.size", "ys.sum().max(0) - 7"),
    ("(0..<deep(k, d: 3)).list.size", "deep(k, d: 3).max(0) - 7"),
    ("(ys + (0..<ys.sum()).list).size", "ys.sum().max(0) - 7"),
    ("(0..<k).list.size", "k.max(0) * 3"),
    ("(0..=k).list.size", "k.max(0) * 3"),
    ("(0..<k).list.map(w => w + 1).size", "k.max(0) * 3"),
    ("\"{(0..<k).list}\".size", "k.max(0) * 3"),
    ("(0..<k).list.distinct().size", "k.max(0) * 3"),
    ("(0..<k).list.reversed().size", "k.max(0) * 3"),
    ("(0..<k).list.take(5).size", "k.max(0) * 3"),
    ("((0..<k).list.first else 0)", "k.max(0) * 3"),
    ("((0..<k).list.max() else 0)", "k.max(0) * 3"),
    ("((0..<k).list[3] else 0)", "k.max(0) * 3"),
    ("short(k)", "k.max(0) * 3"),
    ("(100 mod k)", "k != 0"),
    ("ys[k]", "k >= 0"),
    ("ks[k]", "k in ks"),
    ("owed(k)", "k <= 9"),
    ("asks(k)", "k <= 9"),
    ("same(k)", "k <= 9"),
    ("Small(k).n", "k <= 9"),
];

/// Where a run may not come to MAKE, or comes to it later, and to CLAIM all the same.
const PLACES: [&str; 20] = [
    "if c { let a = MAKE; } CLAIM",
    "if c { let a = MAKE; } else { CLAIM }",
    "if c { return MAKE; } CLAIM",
    "let a = if c then MAKE else 0; CLAIM",
    "let a = c and MAKE >= 0; CLAIM",
    "let a = c or MAKE >= 0; CLAIM",
    "let a = c implies MAKE >= 0; CLAIM",
    "let a = 0 < z < MAKE; CLAIM",
    "let a = match o { Some(v) => MAKE; none => 0; } CLAIM",
    "match o { Some(v) => { let a = MAKE; } none => {} } CLAIM",
    "let a = o else (MAKE); CLAIM",
    "for x in xs { let a = MAKE; } CLAIM",
    "var i = 0; while i < z { let a = MAKE; i = i + 1; } CLAIM",
    "let a = xs.map(x => MAKE).size; CLAIM",
    "let a = xs.any(x => x > 5 or MAKE > 7); CLAIM",
    "let g = x => x + MAKE; CLAIM",
    "CLAIM let a = MAKE;",
    "let a = there(c, k, ys, ks); CLAIM",
    "let a = late(c, k, ys, ks) else 0; CLAIM",
    "let a = (if late(c, 1, [1, 2], Map(1 -> 1)) > 0 then MAKE else 0) else 0; CLAIM",
];

/// The claim that a number fits, where it is one: of what no other in a program has.
fn fits(claim: &str) -> Option<&'static str> {
    if claim.ends_with("- 7") { Some("sub") } else { claim.contains('*').then_some("mul") }
}

/// Each place in a function of its own, and in the first a run that comes to MAKE and then to CLAIM.
fn program((make, claim): (&str, &str)) -> String {
    let asked = "c: Bool, k: Int, ys: List[Int], ks: Map[Int, Int]";
    let mut text = format!(
        "{HEAD}fn there({asked}) -> Int = if c then {make} else 0;\n\
         fn late({asked}) -> Int = {{ if c {{ fail Late; }} return {make}; }}\n"
    );
    // What a size says is of use where a number has to fit, and nowhere else.
    let told = if fits(claim).is_some() { format!("let told = {claim};") } else { format!("let told: Yes = {claim};") };
    for (n, place) in ["let a = MAKE; CLAIM"].iter().chain(&PLACES).enumerate() {
        let body = place.replace("MAKE", make).replace("CLAIM", &told);
        text +=
            &format!("pub fn f{n}({asked}, z: Int, o: Option[Int], xs: List[Int]) -> Int = {{ {body} return 0; }}\n");
    }
    text
}

#[test]
fn a_run_knows_nothing_for_what_it_has_not_made() {
    let (mut weak, mut wrong) = (Vec::new(), Vec::new());
    for maker in MAKERS {
        let name = fits(maker.1).unwrap_or("told");
        let done = reports(&program(maker));
        let level = |n: usize| {
            let key = format!("m.f{n}#{name}");
            let mut of = done.iter().flat_map(|r| &r.claims).filter(|c| c.key == key);
            of.next().map(|c| c.level.clone()).unwrap_or_else(|| panic!("no claim {key} of {maker:?}"))
        };
        // A proof that leans on a claim which some call breaks is not given out, and says which it is.
        let is_shown = |n: usize| match level(n) {
            Level::Proven { .. } => true,
            Level::Refuted(_) => false,
            Level::Unknown { why, .. } => why.starts_with("leans on"),
        };
        weak.extend((!is_shown(0)).then_some(maker.0));
        wrong.extend((1..).zip(PLACES).filter(|(n, _)| is_shown(*n)).map(|(_, place)| (maker.0, place)));
    }
    assert_eq!(weak, Vec::<&str>::new(), "a run that made it knows nothing either");
    assert_eq!(wrong, vec![]);
}

/// The same where a contract, a type, a default or a function that is held asks for it.
#[test]
fn nor_for_what_was_asked_of_another() {
    let size = "(0..<k).list.size";
    for text in [
        "@pre(k > 100 or SIZE < 50)\npub fn f(k: Int) -> Int = TOLD;",
        "@pre(k > 100 or SIZE < 50)\nfn g(k: Int) -> Int = 1;\npub fn f(k: Int) -> Int = g(k) + TOLD;",
        "@post(k > 100 or SIZE <= 100)\nfn g(k: Int) -> Int = 1;\npub fn f(k: Int) -> Int = g(k) + TOLD;",
        "type Few = Int where self > 100 or (0..<self).list.size <= 100;\npub fn f(k: Few) -> Int = TOLD;",
        "type Few = Int where self > 100 or (0..<self).list.size <= 100;\n\
         fn g(q: Few) -> Int = 1;\npub fn f(c: Bool, k: Int) -> Int = if c then g(k) else TOLD;",
        "fn g(k: Int, d: Int = if k < 100 then SIZE else 0) -> Int = d;\npub fn f(k: Int) -> Int = g(k) + TOLD;",
        "pub fn f(k: Int) -> Int = { let g = n => SIZE + n; let a = if k < 100 then g(1) else 0; return TOLD + a; }",
        "state n: Int = 0;\n@why(\"w\") @uses(n.write) @guard(k < 100 or k > 1000 else No)\n\
         pub rule f(k: Int) = { n = if k < 100 then SIZE else TOLD; }",
        "@why(\"w\") @guard(k > 100 or SIZE < 50 else No)\npub rule f(k: Int) -> Int = TOLD;",
        "state n: Int = 0;\n@why(\"w\") @uses(n.write)\nrule g(k: Int) = { if k > 100 { fail Far; } n = SIZE; }\n\
         @why(\"w\") @uses(n.write)\npub rule f(k: Int) -> Int = { g(k) else (); return TOLD; }",
        // The list is what a call gives that may fail, and its size is asked for by what stands around the call.
        "fn far(k: Int) -> List[Int] = { if k > 100 { fail Far; } return (0..<k).list; }\n\
         pub fn f(k: Int) -> Int = { let a = far(k).size else 0; return TOLD; }",
        "fn far(k: Int) -> List[Int] = { if k > 100 { fail Far; } return (0..<k).list; }\n\
         pub fn f(k: Int) -> Int = { let a = far(k).max(w => w - 1) else 0; return TOLD; }",
        "fn far(k: Int) -> List[Int] = { if k > 100 { fail Far; } return (0..<k).list; }\n\
         pub fn f(k: Int) -> Int = { let a = far(k).take(7).size else 0; return TOLD; }",
        "pub fn f(k: Int) -> Int = {\n\
         let far = n => { if n > 100 { fail Far; } return (0..<n).list; }; let a = far(k).size else 0; return TOLD; }",
    ] {
        let text = text.replace("SIZE", size).replace("TOLD", "k.max(0) * 3");
        let done = reports(&text);
        let level = done.iter().flat_map(|r| &r.claims).find(|c| c.key == "m.f#mul").map(|c| c.level.clone());
        assert!(matches!(level, Some(Level::Refuted(_) | Level::Unknown { .. })), "{level:?}: {text}");
    }
}

/// Claims of a type that no value meets, or that not both `One` and `Two` can meet for one: from an item that is there
/// everything follows, and from one that is not, nothing.
const TYPES: [&str; 8] = [
    "type One = Int where (0..<(BIG + self.abs())).list.size > 5;\ntype Two = One;",
    "type One = Int where (0..=(BIG + self.abs())).list.map(w => w + 1).size > 5;\ntype Two = One;",
    "type One = Int where (0..<(BIG + self.abs())).list.distinct().size > 5;\ntype Two = One;",
    "type One = Int where \"{(0..<(BIG + self.abs())).list}\".size > 5;\ntype Two = One;",
    "type One = Int where (0..<self).list.size < 10;\ntype Two = Int where (0..<(BIG - self)).list.size < 10;",
    "type Never = Int where self > 5 and self < 3;\n\
     fn deep(k: Int, d: Int) -> Never = if d > 0 then deep(k, d: d - 1) else k;\n\
     type One = Int where deep(self, d: 3) > 0;\ntype Two = One;",
    "@post(result > 5 and result < 3)\nfn deep(k: Int, d: Int) -> Int = if d > 0 then deep(k, d: d - 1) else k;\n\
     type One = Int where deep(self, d: 3) > 0;\ntype Two = One;",
    "type One = Int where self mod 2 == 0;\ntype Two = Int where self mod 2 == 1;",
];

/// Where a value of `One` or `Two` need not be, or is not. Of each `m.f#mul` is false for some `n`.
const HOLDERS: [&str; 24] = [
    "pub fn f(a: List[One], b: List[Two], n: Int) -> Int = TOLD;",
    "pub fn f(a: List[One], b: List[Two], n: Int) -> Int = { if a == [] and b == [] { return TOLD; } return 0; }",
    "pub fn f(a: Set[One], b: Set[Two], n: Int) -> Int = TOLD;",
    "pub fn f(a: Map[One, Int], b: Map[Two, Int], n: Int) -> Int = TOLD;",
    "pub fn f(a: Map[Int, One], b: Map[Int, Two], n: Int) -> Int = TOLD;",
    "pub fn f(a: Option[One], b: Option[Two], n: Int) -> Int = TOLD;",
    "pub fn f(a: Option[One], b: Option[Two], n: Int) -> Int = {\n\
     if a == none and b == none { return TOLD; } return 0; }",
    "pub fn f(a: List[(Int, One)], b: List[(Two, Int)], n: Int) -> Int = TOLD;",
    "pub fn f(a: List[Option[One]], b: Option[List[Two]], n: Int) -> Int = TOLD;",
    "type Row(k: Int, a: One, b: Two);\npub fn f(rows: List[Row], n: Int) -> Int = TOLD;",
    "type Pair(a: Option[One], b: Option[Two]);\n\
     pub fn f(p: Pair, n: Int) -> Int = { if p.a == none and p.b == none { return TOLD; } return 0; }",
    "type Node(a: One, b: Two, next: List[Node]);\npub fn f(all: List[Node], n: Int) -> Int = TOLD;",
    "type Box = Empty | Full(a: One, b: Two);\npub fn f(x: Box, n: Int) -> Int = TOLD;",
    "type Box = Empty | Full(a: One, b: Two);\n\
     pub fn f(x: Box, n: Int) -> Int = match x { Empty => TOLD; Full(a, b) => 0; }",
    "type Box = Empty | OfOne(a: One) | OfTwo(b: Two);\n\
     pub fn f(x: Box, n: Int) -> Int = { if x == Empty { return TOLD; } return 0; }",
    "pub fn f(x: Option[One], y: Option[Two], n: Int) -> Int = match x { none => TOLD; Some(v) => 0; }",
    "pub fn f(n: Int) -> Int = { let x: Option[One] = none; let y: Option[Two] = none; return TOLD; }",
    "pub fn f(n: Int) -> Int = { let x: List[One] = []; let y: List[Two] = []; return TOLD; }",
    "pub fn f(n: Int) -> Int = {\n\
     var x: Option[One] = none; var y: Option[Two] = none; var i = 0;\n\
     while i < 2 { x = none; y = none; i = i + 1; } return TOLD; }",
    "fn ones(n: Int, d: Int) -> List[One] = if d > 0 then ones(n, d: d - 1) else [];\n\
     fn twos(n: Int, d: Int) -> List[Two] = if d > 0 then twos(n, d: d - 1) else [];\n\
     pub fn f(n: Int) -> Int = { let a = ones(n, d: 3); let b = twos(n, d: 3); return TOLD; }",
    "fn held(a: One, b: Two) -> Int = 1;\n\
     pub fn f(c: Bool, n: Int) -> Int = if c then held(n, b: n) else TOLD;",
    "state a: Option[One] = none;\nstate b: Option[Two] = none;\nstate t: Int = 0;\n\
     @why(\"w\") @uses(t.write, a.read, b.read)\n\
     pub rule f(n: Int) -> Int = { if a == none and b == none { t = n; return TOLD; } return 0; }",
    "state a: Map[Int, One] = Map();\nstate b: List[Two] = [];\nstate t: Int = 0;\n\
     @why(\"w\") @uses(t.write)\npub rule f(n: Int) -> Int = { t = n; return TOLD; }",
    "type Gone(a: One, b: Two);\n@fails(Gone)\n\
     pub fn f(n: Int) -> Int = { if n == 7 { fail Gone(n, b: n); } return TOLD; }",
];

#[test]
fn nothing_follows_from_a_value_that_is_not_there() {
    let big = format!("1{}", "0".repeat(38));
    let mut wrong = Vec::new();
    for types in TYPES {
        for holder in HOLDERS {
            let text = format!("{types}\n{holder}").replace("BIG", &big).replace("TOLD", "n * 3");
            let done = reports(&text);
            let of = done.iter().flat_map(|r| &r.claims).find(|c| c.key == "m.f#mul");
            let level = &of.unwrap_or_else(|| panic!("no claim: {text}")).level;
            wrong.extend(matches!(level, Level::Proven { .. }).then_some(text));
        }
    }
    assert_eq!(wrong, Vec::<String>::new());
}

/// Every run has its arguments and the states it finds, and memory holds what is in them.
#[test]
fn what_a_run_begins_with_has_a_size_that_memory_holds() {
    let known = [
        "pub fn f(xs: List[Int]) -> Int = xs.size * 3;",
        "pub fn f(xs: Set[Int]) -> Int = xs.size * 3;",
        "pub fn f(xs: Map[Int, Int]) -> Int = xs.size * 3;",
        "pub fn f(t: Text) -> Int = t.size * 3;",
        "pub fn f(xs: List[Int]) -> Int = xs.filter(x => x > 5).size * 3;",
        "pub fn f(xs: List[Int], ys: List[Int]) -> Int = (xs + ys).size * 3;",
        "pub fn f(xs: List[Int], c: Bool) -> Int = { var ys = xs; if c { ys.push(1); } return ys.size * 3; }",
        "type Row(xs: List[Int], t: Text);\ntype Two(a: Row, b: Row);\n\
         pub fn f(x: Two) -> Int = (x.a.xs.size + x.b.t.size) * 3;",
        "fn three(xs: List[Int]) -> Int = xs.size * 3;\npub fn f(xs: List[Int]) -> Int = three(xs);",
        "state xs: List[Int] = [];\nstate n: Int = 0;\n\
         @why(\"w\") @uses(n.write, xs.read)\npub rule f() = { n = xs.size * 3; }",
    ];
    // None of these need be there, or not every run makes it.
    let open = [
        "pub fn f(o: Option[List[Int]]) -> Int = match o { Some(xs) => xs.size * 3; none => 0; }",
        "pub fn f(all: List[List[Int]]) -> Int = { for xs in all { let a = xs.size * 3; } return 0; }",
        "pub fn f(all: Map[Int, Text], k: Int) -> Int = (all[k] else \"\").size * 3;",
        "type Box = Empty | Full(xs: List[Int]);\n\
         pub fn f(x: Box) -> Int = match x { Full(xs) => xs.size * 3; Empty => 0; }",
        "pub fn f(xs: List[Int]) -> Int = { var ys: List[Int] = []; for x in xs { ys.push(x); } return ys.size * 3; }",
    ];
    for (texts, is_known) in [(&known[..], true), (&open[..], false)] {
        for text in texts {
            let done = reports(text);
            let mut all = done.iter().flat_map(|r| &r.claims).filter(|c| c.key.ends_with("#mul"));
            let shown = all.all(|c| matches!(c.level, Level::Proven { .. }));
            assert_eq!(shown, is_known, "{text}");
        }
    }
}
