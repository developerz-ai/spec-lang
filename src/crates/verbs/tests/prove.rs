//! The evidence of a program: what a line of the ledger is about is in its hash.

#![allow(clippy::unwrap_used, clippy::panic)]

use spec_lang_verbs::prove::{ENCODE, KERNEL, Kept, Options, compare, keep, prove};
use spec_lang_verbs::{Overlay, Project};
use spec_lang_wire::shown;
use std::collections::BTreeMap;
use std::path::Path;

/// The hash of each line of the ledger.
fn hashes(name: &str, text: &str) -> BTreeMap<String, String> {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("prove-{name}"));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("m.slg"), text).unwrap();
    let loaded = Project::open(&dir).and_then(|p| p.check(&Overlay::new()));
    let loaded = loaded.unwrap_or_else(|s| panic!("{name}: {:?}", s.errors()));
    let ledger = prove(&loaded, &[], Options::default()).unwrap().ledger.unwrap();
    ledger.rows.into_iter().map(|(claim, row)| (claim, row.hash)).collect()
}

/// An instance has no text of its own: its line hangs on the generic declaration and on the types it is made for.
#[test]
fn a_line_about_an_instance_changes_with_what_it_is_made_of() {
    let of = |size: u32, most: u32| {
        format!(
            "type Few[T] = List[T] where self.size <= {size};\n\
             type Item(price: 0..={most});\n\
             fn one[T](x: T) -> Few[T] = [x];\n\
             pub fn item(p: Item) -> Few[Item] = one(p);\n\
             pub fn number(n: Int) -> Few[Int] = one(n);\n"
        )
    };
    let first = hashes("instance", &of(2, 9));
    let (item, number) = ("m.one[m.Item]#claims", "m.one[Int]#claims");
    assert!(first.contains_key(item) && first.contains_key(number), "{first:?}");
    assert_eq!(first, hashes("instance-again", &of(2, 9)));
    let generic = hashes("instance-generic", &of(3, 9));
    assert!(first[item] != generic[item] && first[number] != generic[number]);
    let of_type = hashes("instance-type", &of(2, 8));
    assert!(first[item] != of_type[item] && first[number] == of_type[number]);
}

/// A proof of a law speaks of every rule that leads to a world of its traces, and of the laws it leans on.
#[test]
fn a_line_about_a_law_changes_with_its_rules_and_the_laws_it_leans_on() {
    let of = |guard: u32, most: u32, other: &str| {
        format!(
            "state n: Int = 0;\nstate m: Int = 0;\n\
             @uses(n.write)\n@guard(n < {guard} else Full)\npub rule up() = {{ n = n + 1; }}\n\
             fn unused(a: Int) -> Int = {other};\n\
             law low(t: Trace[up]) = t.states.all(s => s.n <= {most});\n\
             law near(t: Trace[up]) = t.steps.all(it.after.n <= 20 and it.before.m == it.after.m);\n"
        )
    };
    let first = hashes("law", &of(9, 9, "a"));
    assert_eq!(first, hashes("law-again", &of(9, 9, "a")));
    let rule = hashes("law-rule", &of(8, 9, "a"));
    assert!(first["m.low"] != rule["m.low"] && first["m.near"] != rule["m.near"]);
    // `near` holds of a world that `low` allows.
    let law = hashes("law-law", &of(9, 10, "a"));
    assert!(first["m.low"] != law["m.low"] && first["m.near"] != law["m.near"]);
    assert_eq!(first, hashes("law-other", &of(9, 9, "a + 1")));
}

/// Another version of the toolchain wrote the same evidence: the file stays as it is, and `--check` passes.
#[test]
fn a_new_version_leaves_a_ledger_that_says_the_same() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("prove-by");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("m.slg"), "pub fn next(n: 0..=8) -> 0..=9 = n + 1;\n").unwrap();
    let project = Project::open(&dir).unwrap();
    let loaded = project.check(&Overlay::new()).unwrap();
    let proved = prove(&loaded, &[], Options::default()).unwrap();
    let ledger = proved.ledger.clone().unwrap();
    let file = dir.join("spec-lang.ledger");
    let own = format!("\"by\":\"{}\"", env!("CARGO_PKG_VERSION"));
    let by_another = ledger.to_string().replace(&own, "\"by\":\"0.0.1\"");
    assert_ne!(by_another, ledger.to_string());
    std::fs::write(&file, &by_another).unwrap();
    assert_eq!(keep(&project, &proved, &ledger).unwrap(), Kept::Unchanged);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), by_another);
    compare(&project, &ledger).unwrap();
    // What an earlier encoder proved is no proof: its terms may not have been what the program does.
    let (now, before) = (format!("encode@{ENCODE}:"), format!("encode@{}:", ENCODE - 1));
    let of_before = ledger.to_string().replace(&now, &before);
    assert_ne!(of_before, ledger.to_string());
    std::fs::write(&file, &of_before).unwrap();
    assert_eq!(compare(&project, &ledger).unwrap_err().code, "E-LEDGER");
    // Also where every row says the same.
    let first_line = ledger.to_string().replace(&format!("\"encode\":{ENCODE}"), &format!("\"encode\":{}", ENCODE - 1));
    assert_ne!(first_line, ledger.to_string());
    std::fs::write(&file, &first_line).unwrap();
    let refused = compare(&project, &ledger).unwrap_err();
    assert_eq!(refused.code, "E-LEDGER");
    assert!(refused.message.to_string().contains(&format!("encode@{}, and none counts", ENCODE - 1)), "{refused:?}");
    let of_less = by_another.replace("\"static\":\"proven\",\"count\":1", "\"static\":\"stated\"");
    assert_ne!(of_less, by_another);
    std::fs::write(&file, of_less).unwrap();
    assert_eq!(keep(&project, &proved, &ledger).unwrap(), Kept::Written { lost: vec![], unread: None });
    assert_eq!(std::fs::read_to_string(&file).unwrap(), ledger.to_string());
}

/// A call that makes something too large to hold is stopped, and `test` is red there. No proof of a law says that none
/// does, so each names what it trusts: in the report, in the reply and in the ledger.
#[test]
fn a_proven_law_trusts_that_there_is_room() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("prove-room");
    std::fs::create_dir_all(&dir).unwrap();
    let text = "state n: 0..=9 = 0;\nstate s: Text = \"a\";\n@uses(n.write, s.write)\n\
                rule r(k: 0..=9) = { n = k; s = \"{s}{s}\"; }\nlaw ends(t: Trace[r]) = t.steps.all(it.reply.is(Ok(_)));\n";
    std::fs::write(dir.join("m.slg"), text).unwrap();
    let project = Project::open(&dir).unwrap();
    let loaded = project.check(&Overlay::new()).unwrap();
    let proved = prove(&loaded, &[], Options::default()).unwrap();
    let ledger = proved.ledger.as_ref().unwrap();
    let trusts = |claim: &str| ledger.rows[claim].trusts.contains("room:assumed");
    assert!(trusts("m.ends") && !trusts("m.r#claims"), "{ledger}");
    assert!(proved.reply(&loaded, None).json().to_string().contains("\"room:assumed\""));
}

/// What a proof does not cover stands in the ledger beside it: a promise it rests on, and who else writes what a law
/// speaks of.
#[test]
fn the_ledger_says_what_a_proof_does_not_cover() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("prove-rests");
    std::fs::create_dir_all(&dir).unwrap();
    let text = "state n: 0..=9 = 0;\n\
                @uses(n.write)\nrule up(k: 0..=3) = { n = k; }\n\
                @uses(n.write)\nrule top() = { n = 9; }\n\
                law low(t: Trace[up]) = t.steps.all(it.after.n <= 3 or it.after.n == it.before.n);\n\
                @post(result > x)\nfn fast(x: Int) -> Int = foreign c \"fast\";\n\
                @post(result > x)\npub fn f(x: Int) -> Int = if x > 5 then fast(x) else x + 1;\n";
    std::fs::write(dir.join("m.slg"), text).unwrap();
    let project = Project::open(&dir).unwrap();
    let loaded = project.check(&Overlay::new()).unwrap();
    let proved = prove(&loaded, &[], Options::default()).unwrap();
    let ledger = proved.ledger.as_ref().unwrap();
    assert!(ledger.rows["m.f#claims"].trusts.contains("m.fast#post:assumed"), "{ledger}");
    assert!(!ledger.rows["m.up#claims"].trusts.iter().any(|t| t.starts_with("m.")), "{ledger}");
    let beside = &ledger.rows["m.low"].beside;
    assert_eq!(
        beside.iter().map(|(who, what)| (who.as_str(), what.len())).collect::<Vec<_>>(),
        [("m.top", 1)],
        "{ledger}"
    );
    let reply = proved.reply(&loaded, None).json().to_string();
    assert!(reply.contains(r#""rests":[{"claim":"m.fast#post","level":"assumed","why":"a foreign body"}]"#), "{reply}");
}

/// The evidence of a program that takes the place of another's: what of that was proven and is not any more is said, with
/// the reason, and only that.
#[test]
fn what_a_ledger_loses_is_said() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("prove-lost");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("spec-lang.ledger");
    let proved = |text: &str| {
        std::fs::write(dir.join("m.slg"), text).unwrap();
        let project = Project::open(&dir).unwrap();
        let loaded = project.check(&Overlay::new()).unwrap();
        let proved = prove(&loaded, &[], Options::default()).unwrap();
        let ledger = proved.ledger.clone().unwrap();
        (project, proved, ledger)
    };
    let lost = |kept: Kept| match kept {
        Kept::Written { lost, unread: None } => lost.into_iter().map(|l| (l.claim, l.why)).collect::<Vec<_>>(),
        other => panic!("{other:?}"),
    };
    let text = "state n: Int = 0;\nfn low(k: 0..=9) -> 0..=9 = k;\nfn high(k: Int) -> Int = k;\n\
                @uses(n.write)\nrule up() = { n = low(3); }\nlaw small(t: Trace[up]) = t.states.all(s => s.n <= 9);\n";
    let _ = std::fs::remove_file(&file);
    let (project, first, ledger) = proved(text);
    assert_eq!(lost(keep(&project, &first, &ledger).unwrap()), []);
    let kept = ledger.to_string();
    // Another text, which a call breaks that the program does not make, and a law that nobody shows now.
    let (project, now, ledger) = proved(
        &text.replace("-> 0..=9 = k", "-> 0..=9 = k + 1").replace("<= 9)", "<= 9 or s.n * s.n * s.n != 1728000000)"),
    );
    let all = lost(keep(&project, &now, &ledger).unwrap());
    assert_eq!(all.iter().map(|(claim, _)| claim.as_str()).collect::<Vec<_>>(), ["m.low#result", "m.small"], "{all:?}");
    assert!(
        all.iter().all(|(_, why)| why.starts_with("its text is another, or that of something it reaches: ")),
        "{all:?}"
    );
    assert!(all[0].1.contains("a call breaks it") && all[0].1.contains("low(9)"), "{all:?}");
    // The same again loses nothing, and says nothing.
    assert_eq!(keep(&project, &now, &ledger).unwrap(), Kept::Unchanged);
    // It was another encoder that proved it.
    let of_before = kept.replace(&format!("\"encode\":{ENCODE}"), &format!("\"encode\":{}", ENCODE - 1));
    std::fs::write(&file, &of_before).unwrap();
    let all = lost(keep(&project, &now, &ledger).unwrap());
    let by = format!(
        "the file is of kernel@{KERNEL} and encode@{}, this is kernel@{KERNEL} and encode@{ENCODE}: ",
        ENCODE - 1
    );
    assert!(all.len() == 2 && all.iter().all(|(_, why)| why.starts_with(&by)), "{all:?}");
    // The file has no names. With the text and the number of claims as they were, it is this one that was proven; where a
    // new prover asks for more of them, it may be this one, and may be new.
    let (_, now, ledger) = proved("fn low(k: Int) -> 0..=9 = { let y: 0..=20 = k; return if k < 5 then 3 else 4; }\n");
    let less: String =
        ledger.to_string().lines().filter(|l| !l.contains("m.low#y")).map(|l| format!("{l}\n")).collect();
    let less = less.replace(&format!("\"encode\":{ENCODE}"), &format!("\"encode\":{}", ENCODE - 1));
    assert!(less != ledger.to_string() && less.contains("\"count\":1"), "{less}");
    for (count, may_be_new) in [(2, false), (1, true)] {
        std::fs::write(&file, less.replace("\"count\":1", &format!("\"count\":{count}"))).unwrap();
        let Kept::Written { lost: all, .. } = keep(&project, &now, &ledger).unwrap() else { panic!("not written") };
        assert!(matches!(&all[..], [l] if l.claim == "m.low#y" && l.may_be_new == may_be_new), "{count}: {all:?}");
        assert_eq!(all[0].says().starts_with("no longer proven: m.low#y: "), !may_be_new, "{all:?}");
    }
    // An author writes one more claim, and it is open. What was proven still is: nothing reads as lost.
    let (project, now, ledger) = proved("fn low(k: Int) -> 0..=9 = { return if k < 5 then 3 else 4; }\n");
    std::fs::write(&file, ledger.to_string()).unwrap();
    assert_eq!(keep(&project, &now, &ledger).unwrap(), Kept::Unchanged);
    let (project, now, ledger) =
        proved("fn low(k: Int) -> 0..=9 = { let y: 0..=20 = k; return if k < 5 then 3 else 4; }\n");
    let Kept::Written { lost: all, .. } = keep(&project, &now, &ledger).unwrap() else { panic!("not written") };
    assert!(matches!(&all[..], [l] if l.may_be_new), "{all:?}");
    assert!(all[0].says().starts_with("not proven, perhaps only new: m.low#y: its text is another"), "{all:?}");
    // One that has a line of its own there was not proven then, and is not named.
    assert_eq!(keep(&project, &now, &ledger).unwrap(), Kept::Unchanged);
    std::fs::write(&file, ledger.to_string().replace("\"runs\":100", "\"runs\":99")).unwrap();
    assert_eq!(keep(&project, &now, &ledger).unwrap(), Kept::Written { lost: vec![], unread: None });
    // A promise that is deleted has no name in either: how many there were is said, also beside one that is named.
    let of = |posts: &str| format!("{posts}pub fn f(k: Int) -> Int = k;\n");
    let hard = "@post((result * result * result - result) mod 3 == 0)\n";
    for (before, after, all) in [
        (
            "@post(result >= k, result <= k)\n",
            "@post(result >= k)\n",
            vec![("m.f", "2 of its claims were proven, now 1")],
        ),
        ("@post(result >= k, result <= k)\n", "", vec![("m.f", "2 of its claims were proven, now 0")]),
        ("@post(result >= k)\n", "@post(result >= k, result <= k)\n", vec![]),
        (
            "@post(result >= k, result <= k)\n",
            hard,
            vec![("m.f#post", "it does not follow"), ("m.f", "2 of its claims were proven, now 0")],
        ),
    ] {
        let _ = std::fs::remove_file(&file);
        let (project, then, ledger) = proved(&of(before));
        keep(&project, &then, &ledger).unwrap();
        let (project, now, ledger) = proved(&of(after));
        let said = lost(keep(&project, &now, &ledger).unwrap());
        assert_eq!(said.len(), all.len(), "{after}: {said:?}");
        for ((claim, why), (name, part)) in said.iter().zip(all) {
            assert!(claim == name && why.starts_with("its text is another") && why.contains(part), "{after}: {said:?}");
        }
    }
    // One that is gone, by its name; and one of an earlier format, of which nothing can be told.
    std::fs::write(&file, &kept).unwrap();
    let (project, now, ledger) = proved(&text.replace("low", "least"));
    let all = lost(keep(&project, &now, &ledger).unwrap());
    assert_eq!(all, [("m.low".to_string(), "it is gone".to_string())]);
    std::fs::write(&file, kept.replace("\"ledger\":3", "\"ledger\":2")).unwrap();
    let unread = keep(&project, &now, &ledger).unwrap();
    assert!(matches!(&unread, Kept::Written { unread: Some(why), .. } if why.contains("ledger 2")), "{unread:?}");
    let reply = now.reply(&project.check(&Overlay::new()).unwrap(), Some(unread)).json().to_string();
    assert!(reply.contains(r#""ledger":"written","lost":[],"unread":"line 1: "#), "{reply}");
}

/// What a later version wrote is not this one's to write over: it may have proved what this one cannot.
#[test]
fn a_ledger_of_a_later_version_stays_as_it_is() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("prove-later");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("m.slg"), "pub fn next(n: 0..=8) -> 0..=9 = n + 1;\n").unwrap();
    let project = Project::open(&dir).unwrap();
    let proved = prove(&project.check(&Overlay::new()).unwrap(), &[], Options::default()).unwrap();
    let ledger = proved.ledger.clone().unwrap();
    let file = dir.join("spec-lang.ledger");
    for (from, to) in [
        ("\"ledger\":3".to_string(), "\"ledger\":4".to_string()),
        (format!("\"encode\":{ENCODE}"), format!("\"encode\":{}", ENCODE + 1)),
        (format!("\"kernel\":{KERNEL}"), format!("\"kernel\":{}", KERNEL + 1)),
    ] {
        let later = ledger.to_string().replace(&from, &to);
        assert_ne!(later, ledger.to_string());
        std::fs::write(&file, &later).unwrap();
        let refused = keep(&project, &proved, &ledger).unwrap_err();
        assert_eq!(refused.code, "E-LEDGER");
        assert!(refused.message.ends_with("that version reads it, and it stays as it is"), "{refused:?}");
        let refused = compare(&project, &ledger).unwrap_err();
        assert!(refused.message.ends_with("that version reads it"), "{refused:?}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), later);
    }
}

/// What nobody ruled on has a line of its own in the ledger, and so has a write that an `@access` may refuse.
#[test]
fn the_ledger_names_what_nobody_ruled_on() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("prove-unseen");
    std::fs::create_dir_all(&dir).unwrap();
    let text = "type Note(owner: Int, text: Int);\n@access(owner -> all)\nstate notes: Map[1..=4, Note];\n\
                state n: Int = 0;\n@access(true)\n@uses(notes.write)\n\
                rule set(by: Int, id: 1..=4) = { if id in notes { notes[id].text = 3; } }\n\
                @pre(n < 2)\n@on(every(1s))\n@uses(n.write)\nrule beat() = { n = 1; }\n\
                @uses(scale.read)\nhandler scale {\n@uses(scale.read)\nfn by(k: Int) -> Int;\n}\n\
                handler Real(z: Int) = {\nscale.by(k) -> k + z;\n}\n";
    std::fs::write(dir.join("m.slg"), text).unwrap();
    let project = Project::open(&dir).unwrap();
    let loaded = project.check(&Overlay::new()).unwrap();
    let proved = prove(&loaded, &[], Options::default()).unwrap();
    let ledger = proved.ledger.as_ref().unwrap();
    let of = |kind: &str| {
        let all = ledger.rows.iter().filter(|(_, row)| row.kind == kind);
        all.map(|(claim, row)| (claim.as_str(), row.level.as_str(), row.trusts.iter().cloned().collect::<Vec<_>>()))
            .collect::<Vec<_>>()
    };
    let arms = "the arms of `Real`, which tests run for `scale`:stated".to_string();
    let beat = "its `@pre`, where a timer calls it:stated".to_string();
    assert_eq!(of("unseen"), [("m.Real#unseen", "stated", vec![arms]), ("m.beat#unseen", "stated", vec![beat])]);
    let denied = of("access");
    assert!(matches!(&denied[..], [(claim, "stated", _)] if claim.starts_with("m.set#notes[]")), "{denied:?}");
    let reply = proved.reply(&loaded, None).json().to_string();
    for part in
        [r#""refused":"Missing""#, r#""what":"its `@pre`, where a timer calls it""#, r#""what":"the arms of `Real`"#]
    {
        assert!(reply.contains(part), "{part}: {reply}");
    }
}

/// A proof that needs what no run was held against says where that is known, and a branch of which nobody can tell whether
/// a run was there stands apart from one that none came to.
#[test]
fn what_no_run_tried_is_in_the_reply() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("prove-untested");
    std::fs::create_dir_all(&dir).unwrap();
    let text = "fn squares() -> List[Int] = {\nvar xs: List[Int] = [];\nfor n in 1..=3 { let m = n * n; xs.push(m); }\nreturn xs;\n}\n\
                state last: Int = 0;\nrule big(ks: List[Int]) = {\nfor k in ks { if k * k * k != 9568634867 { last = 5; } }\n}\n";
    std::fs::write(dir.join("m.slg"), text).unwrap();
    let project = Project::open(&dir).unwrap();
    let loaded = project.check(&Overlay::new()).unwrap();
    let reply = prove(&loaded, &[], Options::default()).unwrap().reply(&loaded, None).json().to_string();
    let reply = reply.replace(&format!("{}/", shown(&dir)), "");
    assert!(reply.contains(r#""untested":["m.slg:3:26"]"#), "{reply}");
    assert!(reply.contains(r#""missed":[],"untold":[{"at":"m.slg:8:15","side":"skips"}]"#), "{reply}");
}
