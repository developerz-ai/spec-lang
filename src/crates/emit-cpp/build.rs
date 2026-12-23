//! `lower.cpp`: the tables that `Text.lower` needs in C++, taken from the `str::to_lowercase` of the standard library this
//! toolchain is built with, so a printed program lowers exactly as `spec-lang test` does. Every character there is has to
//! be asked, which takes longer than to print a program: it is done here, once.

use std::error::Error;
use std::fmt::Write;
use std::path::Path;
use std::{env, fs};

const TEMPLATE: &str = "runtime/src/rt/lower.cpp.in";

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed={TEMPLATE}");
    // A capital sigma lowers to its final form after a cased letter: what becomes of `cΣ` and `AcΣ` says whether `c` is
    // cased and whether it is case-ignorable.
    let cased = final_after("");
    let ignorable: Vec<bool> =
        final_after("A").iter().zip(&cased).map(|(is_final, cased)| *is_final && !cased).collect();
    let source = fs::read_to_string(TEMPLATE)?
        .replace("@LOWERED@", &lowered()?)
        .replace("@CASED@", &ranges(&cased)?)
        .replace("@IGNORABLE@", &ranges(&ignorable)?);
    Ok(fs::write(Path::new(&env::var("OUT_DIR")?).join("lower.cpp"), source)?)
}

/// Every character but the line break, which stands between them in [`final_after`]; it is neither cased nor ignorable.
fn characters() -> impl Iterator<Item = char> {
    ('\0'..=char::MAX).filter(|c| *c != '\n')
}

/// Of each of the [`characters`], whether a capital sigma behind `before` and it lowers to its final form.
fn final_after(before: &str) -> Vec<bool> {
    let each: String = characters().flat_map(|c| before.chars().chain([c, 'Σ', '\n'])).collect();
    each.to_lowercase().lines().map(|line| line.ends_with('ς')).collect()
}

/// `{from, {to, to, to}},` for each character that lowers to another one, or to several.
fn lowered() -> Result<String, Box<dyn Error>> {
    let mut out = String::new();
    for c in characters().filter(|c| *c != 'Σ' && !c.to_lowercase().eq([*c])) {
        let mut cells = [0u32; 3];
        for (cell, to) in cells.iter_mut().zip(c.to_lowercase()) {
            *cell = u32::from(to);
        }
        let [a, b, d] = cells;
        writeln!(out, "    {{0x{:X}, {{0x{a:X}, 0x{b:X}, 0x{d:X}}}}},", u32::from(c))?;
    }
    Ok(out)
}

/// `{first, last},` for each run of characters of which it `holds`.
fn ranges(holds: &[bool]) -> Result<String, Box<dyn Error>> {
    let mut runs: Vec<(u32, u32)> = Vec::new();
    for n in characters().zip(holds).filter(|(_, holds)| **holds).map(|(c, _)| u32::from(c)) {
        match runs.last_mut() {
            Some((_, last)) if *last + 1 == n => *last = n,
            _ => runs.push((n, n)),
        }
    }
    let mut out = String::new();
    for (first, last) in runs {
        writeln!(out, "    {{0x{first:X}, 0x{last:X}}},")?;
    }
    Ok(out)
}
