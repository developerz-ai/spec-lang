//! The checks of several programs as one Cargo workspace: the runtime is a crate of its own, compiled once, and each
//! program a package under its name. The files at the top are the same whichever programs are there.

use crate::cx::{Cx, Mode};
use crate::pending::PENDING;
use crate::project::{Runtime, checks_main, program, whole_runtime};
use spec_lang_diag::Diag;
use spec_lang_emit::Project;
use spec_lang_lir::pending::refuse;
use spec_lang_lir::{Lir, OutFile};

/// Directories of the workspace that are not a program.
const TAKEN: &[&str] = &["bin", "rt", "target"];

/// A program's code runs for a moment and is compiled for each change of it: most of the optimiser's work is spent on
/// the runtime.
const WORKSPACE: &str =
    "# Programs printed by spec-lang, one package each: the glob takes every directory that has a manifest.
[workspace]
resolver = \"3\"
members = [\"*\"]
exclude = [\"bin\", \"target\"]

[profile.release]
debug = false
opt-level = 1

[profile.release.package.rt]
opt-level = 3
";

const RT: &str = "[package]
name = \"rt\"
version = \"0.1.0\"
edition = \"2024\"
publish = false

[lib]
path = \"mod.rs\"
";

const BUILD: &str = "#!/usr/bin/env bash
# Compiles the named programs, or all; goes on past one that fails. Usage: bin/build [<program>]...
set -euo pipefail
cd \"$(dirname \"$0\")/..\"
which=()
for program in \"$@\"; do which+=(-p \"program-$program\"); done
[ $# -gt 0 ] || which=(--workspace)
exec cargo build --release --quiet --keep-going --target-dir target \"${which[@]}\"
";

const TEST: &str = "#!/usr/bin/env bash
# Runs the checks of one program that bin/build built. Usage: bin/test <program> [--shard I/N] [--seed N] [--runs N]
# [--traces N] [--steps N] [--prefix N]
set -euo pipefail
exec \"$(dirname \"$0\")/../target/release/program-${1:?usage: bin/test <program> [option]...}\" \"${@:2}\"
";

fn own(name: &str, lir: &Lir) -> Result<Vec<OutFile>, Vec<Diag>> {
    let plain_name = name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'));
    if !plain_name || TAKEN.contains(&name) {
        return Err(vec![Diag::load(format!("a program of a batch cannot be named `{name}`"))]);
    }
    refuse(lir, PENDING)?;
    let mut out = program(&mut Cx::new(lir, Mode::Tests), Runtime::Crate, |_| Vec::new())?;
    let lib = format!("program_{}", name.replace('-', "_"));
    out.project.text("src/main.rs", checks_main(&lib, lir.has_labels()));
    out.project.text(
        "Cargo.toml",
        format!(
            "[package]\nname = \"program-{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\npublish = false\n\n[dependencies]\nrt = {{ path = \"../rt\" }}\n"
        ),
    );
    Ok(out.finish(lir)?.into_iter().map(|f| OutFile { path: format!("{name}/{}", f.path), ..f }).collect())
}

pub fn batch(programs: &[(&str, &Lir)]) -> Result<Vec<OutFile>, Vec<Diag>> {
    let mut project = Project::new();
    project.text("Cargo.toml", WORKSPACE);
    project.script("bin/build", BUILD);
    project.script("bin/test", TEST);
    project.text("rt/Cargo.toml", RT);
    whole_runtime().into_iter().for_each(|(path, text)| project.text(format!("rt/{path}"), text));
    let mut errors = Vec::new();
    for (name, lir) in programs {
        match own(name, lir) {
            Ok(own) => project.extend(own),
            Err(mut e) => errors.append(&mut e),
        }
    }
    if errors.is_empty() { project.finish() } else { Err(errors) }
}
