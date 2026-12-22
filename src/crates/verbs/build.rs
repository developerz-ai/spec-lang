//! Puts the programs of `src/golden/` into the toolchain: `explain` shows what it says of them.

use std::fmt::Write;
use std::path::{Path, PathBuf};

fn main() -> std::io::Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../golden").canonicalize()?;
    println!("cargo::rerun-if-changed={}", root.display());
    let mut table = String::from("const GOLDEN: &[Case] = &[\n");
    for code in directories(&root)? {
        for case in directories(&code)? {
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
    std::fs::write(Path::new(&out).join("golden.rs"), table)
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
