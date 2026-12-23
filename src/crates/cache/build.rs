//! `SPEC_LANG_ENGINE`: the hash of what makes a verdict, the program apart. It is over the sources of this crate and of
//! every crate of the workspace below it, the core library, the compiler and how it is asked to build: after a change
//! to any of them no kept result counts.

use spec_lang_wire::Sha256;
use std::collections::BTreeSet;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

fn main() -> Result<(), Box<dyn Error>> {
    let here = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?);
    let crates = here.join("..");
    let mut hash = Sha256::new();
    for name in below(&crates, "cache")? {
        let dir = crates.join(&name);
        // Which features of another crate are on, a build script is not told.
        if fs::read_to_string(dir.join("Cargo.toml"))?.lines().any(|l| l.trim() == "[features]") {
            return Err(format!("{name} has features, and a kept result would not say under which it was got").into());
        }
        take(&mut hash, &dir, &dir.join("Cargo.toml"))?;
        take_all(&mut hash, &dir, &dir.join("src"))?;
    }
    take(&mut hash, &here, &here.join("build.rs"))?;
    // It is built into the binary, from outside every crate.
    let core = here.join("../../../libs/core");
    if core.is_dir() {
        take_all(&mut hash, &core, &core)?;
    }
    take(&mut hash, &crates, &crates.join("../Cargo.toml"))?;
    for how in ["TARGET", "PROFILE", "OPT_LEVEL", "CARGO_ENCODED_RUSTFLAGS"] {
        println!("cargo::rerun-if-env-changed={how}");
        hash.part(env::var(how).unwrap_or_default().as_bytes());
    }
    hash.part(&Command::new(env::var("RUSTC")?).arg("-vV").output()?.stdout);
    let hex: String = hash.finish().iter().map(|b| format!("{b:02x}")).collect();
    println!("cargo::rustc-env=SPEC_LANG_ENGINE={hex}");
    Ok(())
}

/// A crate and every crate of the workspace it is built from, by the names of their directories.
fn below(crates: &Path, name: &str) -> Result<BTreeSet<String>, Box<dyn Error>> {
    let mut all = BTreeSet::from([name.to_string()]);
    let mut open = vec![name.to_string()];
    while let Some(name) = open.pop() {
        let manifest = fs::read_to_string(crates.join(&name).join("Cargo.toml"))?;
        let needs = manifest.lines().filter_map(|l| l.strip_prefix("spec-lang-")?.split_once(".workspace"));
        open.extend(needs.map(|(name, _)| name.to_string()).filter(|name| all.insert(name.clone())));
    }
    Ok(all)
}

/// Take every file under `dir`, in the order of their paths.
fn take_all(hash: &mut Sha256, root: &Path, dir: &Path) -> Result<(), Box<dyn Error>> {
    println!("cargo::rerun-if-changed={}", dir.display());
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)?.map(|e| e.map(|e| e.path())).collect::<Result<_, _>>()?;
    entries.sort();
    entries.iter().try_for_each(|e| if e.is_dir() { take_all(hash, root, e) } else { take(hash, root, e) })
}

/// Take one file, under its path from `root`.
fn take(hash: &mut Sha256, root: &Path, file: &Path) -> Result<(), Box<dyn Error>> {
    println!("cargo::rerun-if-changed={}", file.display());
    hash.part(file.strip_prefix(root).unwrap_or(file).to_string_lossy().as_bytes());
    hash.part(&fs::read(file)?);
    Ok(())
}
