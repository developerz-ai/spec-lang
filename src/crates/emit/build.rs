//! Puts the runtimes of the libraries of this repository into the toolchain: a table of every file under
//! `libs/<name>/real/<lang>/` that a printed project gets, and of each `runtime.conf` (`src/real.rs`).

use std::fmt::Write;
use std::io::{Error, Result};
use std::path::{Path, PathBuf};

fn main() -> Result<()> {
    // Not `env!`: two copies of the repository that share a build folder share this program.
    let here = std::env::var_os("CARGO_MANIFEST_DIR").ok_or_else(|| Error::other("cargo sets CARGO_MANIFEST_DIR"))?;
    let root = Path::new(&here).join("../../../libs").canonicalize()?;
    println!("cargo::rerun-if-changed={}", root.display());
    let mut found = Vec::new();
    for library in std::fs::read_dir(&root)? {
        let real = library?.path().join("real");
        if real.is_dir() {
            files(&real, &mut found)?;
        }
    }
    found.sort();
    let mut table = String::from(
        "/// Path under `libs/`, bytes, and whether it is run.\nconst RUNTIMES: &[(&str, &[u8], bool)] = &[\n",
    );
    for file in &found {
        let path = file.strip_prefix(&root).map_err(Error::other)?;
        let path: Vec<_> = path.iter().map(|p| p.to_string_lossy()).collect();
        let row = (path.join("/"), file, is_executable(file)?);
        writeln!(table, "    ({:?}, include_bytes!({:?}), {}),", row.0, row.1, row.2).map_err(Error::other)?;
    }
    table.push_str("];\n");
    let out = std::env::var_os("OUT_DIR").ok_or_else(|| Error::other("cargo sets OUT_DIR"))?;
    std::fs::write(Path::new(&out).join("runtimes.rs"), table)
}

/// Every file under `dir` but a `README.md` and dotfiles, which are the directory's own.
fn files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        let own = path.file_name().is_none_or(|n| n == "README.md" || n.to_string_lossy().starts_with('.'));
        if path.is_dir() && !own {
            files(&path, out)?;
        } else if !own {
            out.push(path);
        }
    }
    Ok(())
}

#[cfg(unix)]
fn is_executable(path: &Path) -> Result<bool> {
    use std::os::unix::fs::PermissionsExt;
    Ok(std::fs::metadata(path)?.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable(_: &Path) -> Result<bool> {
    Ok(false)
}
