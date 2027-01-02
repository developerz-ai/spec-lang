//! `spec-lang fmt`: which files it rewrites, what it says, and its exit code.
//! The layout itself is pinned in `spec-lang-syntax` (`tests/format.rs`).

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};
use std::process::Command;

const LOOSE: &str = "// one\nfn  f( a:Int )->Bool=a≥1∧a≤9;\n";
const TIDY: &str = "// one\nfn f(a: Int) -> Bool = a >= 1 and a <= 9;\n";
const BROKEN: &str = "fn f( = 1;\nfn g() = 1;\nfn h() = ;\n";

/// An empty directory of its own for each test.
fn dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("fmt-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("inner")).unwrap();
    dir
}

/// Exit code, standard output and standard error of `spec-lang fmt <args>` in `dir`.
fn fmt(dir: &Path, args: &[&str]) -> (Option<i32>, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_spec-lang")).arg("fmt").args(args).current_dir(dir).output().unwrap();
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    (out.status.code(), text(&out.stdout), text(&out.stderr))
}

#[test]
fn fmt_rewrites_the_slg_files_that_have_another_layout() {
    let dir = dir("rewrites");
    let (a, b, md) = (dir.join("a.slg"), dir.join("inner/b.slg"), dir.join("c.md"));
    let fence = format!("```slg\n{LOOSE}```\n");
    std::fs::write(&a, LOOSE).unwrap();
    std::fs::write(&b, TIDY).unwrap();
    std::fs::write(&md, &fence).unwrap();

    let (code, out, err) = fmt(&dir, &["."]);
    assert_eq!((code, err.as_str()), (Some(0), ""));
    assert_eq!(out, "./a.slg\nfmt: 2 texts, 1 formatted, 0 do not parse\n");
    assert_eq!(std::fs::read_to_string(&a).unwrap(), TIDY);
    assert_eq!(std::fs::read_to_string(&b).unwrap(), TIDY);
    assert_eq!(std::fs::read_to_string(&md).unwrap(), fence);
    assert_eq!(fmt(&dir, &["."]).1, "fmt: 2 texts, 0 formatted, 0 do not parse\n");
}

#[test]
fn fmt_rewrites_the_fences_of_a_page_that_is_named_and_nothing_else_in_it() {
    let dir = dir("page");
    let short = "fn g()->Int=1;\n";
    let page = |first: &str, second: &str| {
        format!(
            "# T  \n\n```slg\n{first}```\n\n```text\n{LOOSE}```\n\n```slg\n{BROKEN}```\n\n```slg\n{second}```\n\nend  "
        )
    };
    for (end, name) in [("\n", "c.md"), ("\r\n", "windows.md")] {
        let path = dir.join(name);
        std::fs::write(&path, page(LOOSE, short).replace('\n', end)).unwrap();
        // Named twice, and once more by its folder: it is written once.
        let (code, out, _) = fmt(&dir, &[name, ".", name]);
        assert_eq!(
            (code, out.lines().next().unwrap()),
            (Some(1), format!("{name}:4").as_str()),
            "a fence does not parse"
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), page(TIDY, "fn g() -> Int = 1;\n").replace('\n', end));
        assert!(fmt(&dir, &[name]).1.contains("0 formatted"));
    }
}

/// Under another name it is the same file, and was written a moment ago.
#[test]
fn fmt_takes_a_file_that_is_named_twice() {
    let dir = dir("twice");
    let page = |body: &str| format!("# T\n\n```slg\n{body}```\n");
    for (name, text, tidy) in [("a.slg", LOOSE.to_string(), TIDY.to_string()), ("c.md", page(LOOSE), page(TIDY))] {
        std::fs::write(dir.join(name), text).unwrap();
        let (code, _, err) = fmt(&dir, &[name, &format!("./{name}"), &format!("inner/../{name}")]);
        assert_eq!((code, err.as_str()), (Some(0), ""), "{name}");
        assert_eq!(std::fs::read_to_string(dir.join(name)).unwrap(), tidy);
    }
}

#[test]
fn fmt_check_names_files_and_fences_and_writes_nothing() {
    let dir = dir("check");
    let fences = format!("# T\n\n```slg\n{TIDY}```\n\n```slg\n{LOOSE}```\n");
    std::fs::write(dir.join("a.slg"), LOOSE).unwrap();
    std::fs::write(dir.join("c.md"), &fences).unwrap();

    for args in [["--check", "."], [".", "--check"]] {
        let (code, out, err) = fmt(&dir, &args);
        assert_eq!((code, err.as_str()), (Some(1), ""));
        assert_eq!(out, "./a.slg\n./c.md:9\nfmt: 3 texts, 2 to format, 0 do not parse\n");
    }
    assert_eq!(std::fs::read_to_string(dir.join("a.slg")).unwrap(), LOOSE);
    assert_eq!(std::fs::read_to_string(dir.join("c.md")).unwrap(), fences);

    fmt(&dir, &["a.slg"]);
    assert_eq!(fmt(&dir, &["--check", "a.slg"]).0, Some(0));
}

#[test]
fn fmt_leaves_a_text_that_does_not_parse_and_says_every_error_of_it() {
    let dir = dir("broken");
    std::fs::write(dir.join("a.slg"), BROKEN).unwrap();
    std::fs::write(dir.join("b.slg"), LOOSE).unwrap();

    let (code, out, err) = fmt(&dir, &["a.slg", "b.slg"]);
    assert_eq!(code, Some(1));
    assert_eq!(out, "b.slg\nfmt: 2 texts, 1 formatted, 1 do not parse\n");
    let places: Vec<&str> = err.lines().map(|l| l.split(": ").next().unwrap()).collect();
    assert_eq!(places, ["a.slg:1:7", "a.slg:3:10"], "{err}");
    assert_eq!(std::fs::read_to_string(dir.join("a.slg")).unwrap(), BROKEN);
    assert_eq!(std::fs::read_to_string(dir.join("b.slg")).unwrap(), TIDY);
}

#[test]
fn a_wrong_fmt_command_line_ends_with_2_and_says_why() {
    let dir = dir("usage");
    std::fs::write(dir.join("c.md"), "").unwrap();
    let wrong: [(&[&str], &str); 6] = [
        (&[], "missing <path>"),
        (&["--check"], "missing <path>"),
        (&["--fast", "."], "unknown flag --fast"),
        (&["none.slg"], "none.slg: no such file or directory"),
        (&["inner"], "nothing to format under inner"),
        (&["c.md"], "nothing to format under c.md"),
    ];
    for (args, why) in wrong {
        let (code, out, err) = fmt(&dir, args);
        assert_eq!((code, out.as_str()), (Some(2), ""), "{args:?}");
        assert!(err.contains(why), "{args:?}: {err}");
    }
}
