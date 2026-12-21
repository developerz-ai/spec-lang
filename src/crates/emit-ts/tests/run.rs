//! The checks' runner, as a printed project has it: run here by `bun`, which the repository's own scripts need too.

#![allow(clippy::panic, clippy::expect_used)]

use spec_lang_emit_ts::PRINTER;
use spec_lang_lir::Printer;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const PROGRAM: &str = r#"
state n: Int = 0;
@cases(1 -> 2, 2 -> 4, 3 -> 7)
fn twice(x: Int) -> Int = x * 2;
rule add(x: 1..=3) = { n = n + x; }
test counts = { add(1); add(2) -> (); assert n == 3; }
test any(t: Text, xs: List[Int]) = { assert xs.size >= 0 and "{t}" == t; }
law grows(t: Trace[add]) = t.steps.all(it.before.n < it.after.n);
"#;

/// The project of a program's checks, written where the test named `test` may run it.
fn project(test: &str, source: &str) -> PathBuf {
    let sources = vec![("m".into(), "m.slg".into(), source.into())];
    let program = spec_lang_ir::load_sources(sources).unwrap_or_else(|f| panic!("{}", f.render()));
    let lir = spec_lang_lir::lower(&program).expect("it lowers");
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("emit-ts-{test}"));
    for f in PRINTER.tests(&lir).expect("it prints") {
        let path = dir.join(&f.path);
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("mkdir");
        std::fs::write(&path, &f.bytes).expect("write");
    }
    dir
}

fn bun(dir: &Path, args: &[&str]) -> Output {
    Command::new("bun").args(args).current_dir(dir).output().unwrap_or_else(|e| panic!("bun: {e}"))
}

fn lines(out: &Output) -> Vec<String> {
    String::from_utf8_lossy(&out.stdout).lines().map(str::to_string).collect()
}

#[test]
fn a_shard_runs_its_checks_and_the_shards_together_run_all() {
    let dir = project("shards", PROGRAM);
    let all = lines(&bun(&dir, &["test/run.ts"]));
    assert_eq!(all.len(), 6, "{all:?}");
    assert!(all[2].contains("\"status\":\"fail\"") && !all[2].contains("digest"), "{all:?}");
    assert_eq!(all.iter().filter(|l| l.contains("\"status\":\"pass\",\"digest\":\"")).count(), 5, "{all:?}");

    let shards = ["0/2", "1/2"].map(|s| lines(&bun(&dir, &["test/run.ts", "--shard", s])));
    let expected = [0, 1].map(|i| all.iter().skip(i).step_by(2).cloned().collect::<Vec<_>>());
    assert_eq!(shards, expected);
}

#[test]
fn an_option_changes_what_is_drawn_and_a_wrong_one_is_a_usage_error() {
    let dir = project("options", PROGRAM);
    let any = |args: &[&str]| lines(&bun(&dir, &[&["test/run.ts"], args].concat())).swap_remove(4);
    assert_eq!(any(&[]), any(&["--seed", "0", "--runs", "100"]));
    assert_ne!(any(&[]), any(&["--seed", "1"]));
    assert_ne!(any(&[]), any(&["--runs", "7"]));

    for wrong in [&["--shard", "2/2"][..], &["--shard", "1"], &["--runs"], &["--runs", "-1"], &["--sed", "1"], &["x"]] {
        let out = bun(&dir, &[&["test/run.ts"], wrong].concat());
        assert_eq!(out.status.code(), Some(2), "{wrong:?}");
        assert!(out.stdout.is_empty() && String::from_utf8_lossy(&out.stderr).starts_with("usage: "), "{wrong:?}");
    }
}

#[test]
fn a_digest_is_fnv_1a_over_lines() {
    let dir = project("digest", PROGRAM);
    let script = r#"
import { Digest } from "./test/support/digest.ts";
for (const lines of [[], ["true"], ["n = 2", "fail Missing", "board.next_no = 3"], ['t = "é😀"']]) {
  const digest = new Digest();
  for (const line of lines) digest.line(line);
  console.log(digest.hex());
}
"#;
    let vectors = ["cbf29ce484222325", "8c178da7271cb65d", "ac781f2d3272f319", "c3246ce1a0f63f07"];
    assert_eq!(lines(&bun(&dir, &["-e", script])), vectors);
}

/// `head([])` refuses, which `else` handles; an Int past 128 bits ends the check, which nothing does. In each of these
/// the overflow comes first, or its result would come back into range.
#[test]
fn an_overflow_ends_a_check_where_it_is_computed() {
    let bodies = [
        "[LIMIT + 1, head([])].size",
        "Set(LIMIT + 1, head([])).size",
        "Map(LIMIT + 1 -> head([])).size",
        "Map(1 -> LIMIT + 1, head([]) -> 1).size",
        "Pair(LIMIT + 1, b: head([])).b",
        "Pair(1, b: 2).with(a: LIMIT + 1, b: head([])).b",
        "{ let v = Left(LIMIT + 1, b: head([])); return 1; }",
        "{ let v = (LIMIT + 1, head([])); return 1; }",
        "\"{LIMIT + 1} {head([])}\".size",
        "{ let x = LIMIT + 1; return head([]); }",
        "{ LIMIT + 1; return head([]); }",
        "{ var xs = [1]; xs[5] = LIMIT + 1; return 1; }",
        "if LIMIT + 1 in [head([])] then 1 else 2",
        "LIMIT + 1 - 1",
        "0 - LIMIT - 2 + LIMIT",
        "LIMIT * 2 - LIMIT",
        "-(0 - LIMIT - 1) - 1",
        "[LIMIT, 1, 0 - 5].sum()",
        "[1, 2, 3].sum(x => if x == 1 then LIMIT else if x == 2 then 1 else head([]))",
        "2 ^ 127",
        "1 shl 127",
    ];
    let mut source = String::from(
        "const LIMIT = 170141183460469231731687303715884105727;\ntype Pair(a: Int, b: Int);\n\
         type Either = Left(a: Int, b: Int) | Right;\nfn head(xs: List[Int]) -> Int = xs[0];\n\
         test the_limit_is_an_int = { assert LIMIT - 1 + 1 == LIMIT and 0 - LIMIT - 1 < 0 - LIMIT; }\n",
    );
    for (i, body) in bodies.iter().enumerate() {
        source += &format!("fn f{i}() -> Int = {body};\ntest t{i} = {{ assert (f{i}() else 1) != 2; }}\n");
    }
    let source = source.replace("};\n", "}\n");
    let checks = lines(&bun(&project("overflow", &source), &["test/run.ts"]));
    assert_eq!(checks.len(), bodies.len() + 1);
    assert!(checks[0].contains("\"pass\""), "{}", checks[0]);
    for (body, check) in bodies.iter().zip(&checks[1..]) {
        assert!(check.contains("\"fail\""), "{body}: {check}");
    }
}
