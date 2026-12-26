//! Puts programs into the toolchain that `explain` shows: those of `src/golden/`, with what is said of them, and those
//! that use the words of a library, its suite and what of `src/corpus/` says `use` of one.

use std::fmt::Write;
use std::path::{Path, PathBuf};

fn main() -> std::io::Result<()> {
    // Not `env!`: two copies of the repository that share a build folder share this program.
    let here =
        std::env::var_os("CARGO_MANIFEST_DIR").ok_or_else(|| std::io::Error::other("cargo sets CARGO_MANIFEST_DIR"))?;
    let root = Path::new(&here).join("../../golden").canonicalize()?;
    println!("cargo::rerun-if-changed={}", root.display());
    let mut table = String::from("const GOLDEN: &[Case] = &[\n");
    for code in directories(&root)? {
        // A table of each way to get a code is for the checks: nobody reads that whole.
        for case in directories(&code)?.into_iter().filter(|x| !x.to_string_lossy().ends_with("-in-each-way")) {
            let mut files = Vec::new();
            walk(&case, &mut files)?;
            writeln!(table, "    Case {{ name: {:?}, files: &[", below(&root, &case)?)
                .map_err(std::io::Error::other)?;
            for file in files {
                writeln!(table, "        ({:?}, include_str!({file:?})),", below(&case, &file)?)
                    .map_err(std::io::Error::other)?;
            }
            table.push_str("    ] },\n");
        }
    }
    table.push_str("];\n");
    let out = std::env::var_os("OUT_DIR").ok_or_else(|| std::io::Error::other("cargo sets OUT_DIR"))?;
    std::fs::write(Path::new(&out).join("golden.rs"), table)?;
    std::fs::write(Path::new(&out).join("library_programs.rs"), library_programs()?)
}

/// The programs that use a library: `const PROGRAMS`, each with its path in the repository and its text.
fn library_programs() -> std::io::Result<String> {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..").canonicalize()?;
    let (libs, corpus) = (repo.join("libs"), repo.join("src/corpus"));
    let mut programs = Vec::new();
    let mut names = Vec::new();
    for library in directories(&libs)? {
        println!("cargo::rerun-if-changed={}", library.display());
        names.push(below(&libs, &library)?);
        if library.join("tests").is_dir() {
            walk(&library.join("tests"), &mut programs)?;
        }
    }
    println!("cargo::rerun-if-changed={}", corpus.display());
    let mut all = Vec::new();
    walk(&corpus, &mut all)?;
    for program in all {
        let text = std::fs::read_to_string(&program)?;
        let uses = |name: &String| text.lines().any(|l| l == format!("use {name};"));
        if names.iter().any(uses) {
            programs.push(program);
        }
    }
    let mut table = String::from("const PROGRAMS: &[(&str, &str)] = &[\n");
    for program in programs {
        writeln!(table, "    ({:?}, include_str!({program:?})),", below(&repo, &program)?)
            .map_err(std::io::Error::other)?;
    }
    table.push_str("];\n");
    Ok(table)
}

fn entries(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut all = std::fs::read_dir(dir)?.map(|e| e.map(|e| e.path())).collect::<Result<Vec<_>, _>>()?;
    all.sort();
    Ok(all)
}

fn directories(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    Ok(entries(dir)?.into_iter().filter(|p| p.is_dir()).collect())
}

/// The programs and the requests of a case. What it wants said is made anew.
fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for path in entries(dir)? {
        if path.is_dir() {
            walk(&path, out)?;
        } else if path.extension().is_some_and(|x| x == "slg")
            || path.file_name().is_some_and(|n| ["edit.json", "prove", "spec-lang.ledger"].iter().any(|own| n == *own))
        {
            out.push(path);
        }
    }
    Ok(())
}

/// The path of `file` from `dir`, with `/` between its names.
fn below(dir: &Path, file: &Path) -> std::io::Result<String> {
    let path = file.strip_prefix(dir).map_err(std::io::Error::other)?;
    Ok(path.iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>().join("/"))
}
