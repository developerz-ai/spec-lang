//! Puts the libraries of this repository into the toolchain: a table of every `.slg` file that `src/library.rs` reads.

use std::fmt::Write;
use std::path::Path;

/// The files of a library that the toolchain reads.
const READ: [&str; 3] = ["contract.slg", "pretend.slg", "vocab.slg"];

fn main() -> std::io::Result<()> {
    // Not `env!`: two copies of the repository that share a build folder share this program.
    let here =
        std::env::var_os("CARGO_MANIFEST_DIR").ok_or_else(|| std::io::Error::other("cargo sets CARGO_MANIFEST_DIR"))?;
    let root = Path::new(&here).join("../../../libs").canonicalize()?;
    println!("cargo::rerun-if-changed={}", root.display());
    let mut found = Vec::new();
    for library in std::fs::read_dir(&root)? {
        let library = library?;
        // `libs/core` is read by name: every program has it.
        if library.file_name() == "core" {
            continue;
        }
        for file in READ.iter().map(|f| library.path().join(f)).filter(|f| f.is_file()) {
            found.push(file);
        }
    }
    found.sort();
    let mut table = String::from("/// Path under `libs/`, and text.\nconst BUNDLED: &[(&str, &str)] = &[\n");
    for file in &found {
        let path = file.strip_prefix(&root).map_err(std::io::Error::other)?;
        let path: Vec<_> = path.iter().map(|p| p.to_string_lossy()).collect();
        writeln!(table, "    ({:?}, include_str!({:?})),", path.join("/"), file).map_err(std::io::Error::other)?;
    }
    table.push_str("];\n");
    let out = std::env::var_os("OUT_DIR").ok_or_else(|| std::io::Error::other("cargo sets OUT_DIR"))?;
    std::fs::write(Path::new(&out).join("bundled.rs"), table)
}
