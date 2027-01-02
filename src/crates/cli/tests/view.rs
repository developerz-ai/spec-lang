//! What `spec-lang view` answers about a declaration that several apps name.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;
use std::process::Command;

fn view(program: &str, args: &[&str]) -> String {
    let program = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..").join(program);
    let out = Command::new(env!("CARGO_BIN_EXE_spec-lang")).arg("view").arg(program).args(args).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap()
}

/// A game names its rules in its own parameters (`start: world.start`), not in `rules: [...]`.
#[test]
fn the_impact_of_a_rule_lists_every_app_that_names_it() {
    let impact =
        view("pocs/platformer/src", &["--as", "diagram", "--kind", "impact", "--format", "json", "hop.world.start"]);
    for app in ["SkyhopBun", "SkyhopCpp", "SkyhopRuby", "SkyhopRust"] {
        assert!(impact.contains(app), "{app} is not in {impact}");
    }
}

/// Who may see a state is no less a part of it than its type.
#[test]
fn a_label_stands_before_what_has_it() {
    let hush = view("src/corpus/app-hush", &[]);
    for line in [
        "state     @secret token: Token = Token(",
        "state     @pii people: Map[Text, Person]",
        "const     nobody: Id[User]",
    ] {
        assert!(hush.contains(line), "{line}: {hush}");
    }
}
