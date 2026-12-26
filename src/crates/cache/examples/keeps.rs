//! `keeps <cache> <file.slg>`: run the checks of a program with a cache, and print of each how it ended, and at last
//! how many were run and how many were kept. A small binary for `tests/builds.rs`, which asks two of them.

#![allow(clippy::print_stdout, clippy::expect_used)]

use spec_lang_cache::{Cache, Store, run};
use spec_lang_ident::{Index, Moves};
use spec_lang_ir::load_file;
use spec_lang_testing::{Config, checks};
use spec_lang_world::stack::with_stack;
use std::path::{Path, PathBuf};

fn main() {
    let mut args = std::env::args_os().skip(1).map(PathBuf::from);
    let (cache, file) = (args.next().expect("a directory"), args.next().expect("a file"));
    // The main thread of Windows has a stack of one megabyte.
    with_stack(|| keeps(&cache, &file));
}

fn keeps(cache: &Path, file: &Path) {
    let program = load_file(file).map_err(|e| e.render()).expect("a program");
    let program = spec_lang_check::check(program).map_err(|e| e.errors).expect("a program that checks");
    let index = Index::of(&program.prog, &Moves::default());
    let tested = run(&program, &index, &checks(&program.prog), Config::default(), &Store::On(Cache::at(cache)));
    for c in &tested.report.checks {
        println!("{} {}{}", c.name, c.status.as_str(), if c.earlier { " earlier" } else { "" });
    }
    println!("{} run, {} kept", tested.cost.ran, tested.cost.cached);
}
