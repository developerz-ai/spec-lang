//! The project around the generated code: the runtime prelude, CMake, the scripts, and `clang-format`
//! over every C++ file.

use crate::decls::Unit;
use crate::emit::Gen;
use crate::family::Family;
use spec_lang_diag::Diag;
use spec_lang_emit::project::Project;
use spec_lang_emit::provenance;
use spec_lang_lir::{Keeps, OutFile};
use spec_lang_wire::Scratch;
use std::path::Path;
use std::process::Command;

/// The style every generated file is formatted with; also the project's `.clang-format`.
/// `LambdaBodyIndentation: OuterScope` is what keeps `clang-format` about linear: a body indented from where its lambda
/// starts is laid out again for every column tried, which multiplies with each lambda inside another.
/// `FixNamespaceComments: false`: it takes the end of a deep lambda for that of the namespace, and writes so behind it.
pub const STYLE: &str = "BasedOnStyle: Google\nColumnLimit: 120\nReflowComments: false\nDerivePointerAlignment: false\nPointerAlignment: Left\nBreakStringLiterals: false\nAllowShortFunctionsOnASingleLine: Empty\nAllowShortLambdasOnASingleLine: Inline\nLambdaBodyIndentation: OuterScope\nFixNamespaceComments: false\n";

/// The runtime prelude every project carries, verbatim.
pub const RUNTIME: &[(&str, &str)] = &[
    ("include/rt/prelude.hpp", include_str!("../runtime/include/rt/prelude.hpp")),
    ("include/rt/halt.hpp", include_str!("../runtime/include/rt/halt.hpp")),
    ("include/rt/handlers.hpp", include_str!("../runtime/include/rt/handlers.hpp")),
    ("include/rt/int.hpp", include_str!("../runtime/include/rt/int.hpp")),
    ("include/rt/value.hpp", include_str!("../runtime/include/rt/value.hpp")),
    ("include/rt/text.hpp", include_str!("../runtime/include/rt/text.hpp")),
    ("include/rt/collections.hpp", include_str!("../runtime/include/rt/collections.hpp")),
    ("include/rt/budget.hpp", include_str!("../runtime/include/rt/budget.hpp")),
    ("include/rt/atomic.hpp", include_str!("../runtime/include/rt/atomic.hpp")),
    ("include/rt/contract.hpp", include_str!("../runtime/include/rt/contract.hpp")),
    ("src/rt/atomic.cpp", include_str!("../runtime/src/rt/atomic.cpp")),
    ("src/rt/budget.cpp", include_str!("../runtime/src/rt/budget.cpp")),
    ("src/rt/contract.cpp", include_str!("../runtime/src/rt/contract.cpp")),
    ("src/rt/value.cpp", include_str!("../runtime/src/rt/value.cpp")),
    ("src/rt/text.cpp", include_str!("../runtime/src/rt/text.cpp")),
];

/// What an app's libraries see of the program.
pub const APP_RUNTIME: &[(&str, &str)] = &[
    ("include/rt/data.hpp", include_str!("../runtime/include/rt/data.hpp")),
    ("include/rt/meta.hpp", include_str!("../runtime/include/rt/meta.hpp")),
    ("src/rt/data.cpp", include_str!("../runtime/src/rt/data.cpp")),
];

/// What the library that runs an app in which something waits moves its world on with.
pub const LIVE_RUNTIME: &[(&str, &str)] = &[
    ("include/rt/journal.hpp", include_str!("../runtime/include/rt/journal.hpp")),
    ("include/rt/live.hpp", include_str!("../runtime/include/rt/live.hpp")),
    ("src/rt/live.cpp", include_str!("../runtime/src/rt/live.cpp")),
];

/// The test runner's runtime.
pub const TEST_RUNTIME: &[(&str, &str)] = &[
    ("include/rt/random.hpp", include_str!("../runtime/include/rt/random.hpp")),
    ("include/rt/thunk.hpp", include_str!("../runtime/include/rt/thunk.hpp")),
    ("tests/rt/close.hpp", include_str!("../runtime/tests/rt/close.hpp")),
    ("tests/rt/digest.hpp", include_str!("../runtime/tests/rt/digest.hpp")),
    ("tests/rt/digest.cpp", include_str!("../runtime/tests/rt/digest.cpp")),
    ("tests/rt/draw.hpp", include_str!("../runtime/tests/rt/draw.hpp")),
    ("tests/rt/draw.cpp", include_str!("../runtime/tests/rt/draw.cpp")),
    ("tests/rt/suite.hpp", include_str!("../runtime/tests/rt/suite.hpp")),
    ("tests/rt/suite.cpp", include_str!("../runtime/tests/rt/suite.cpp")),
];

/// The runtime's table for `Text.lower`, which `build.rs` makes: only a program that lowers text carries it.
pub fn lower_table() -> OutFile {
    runtime_file("src/rt/lower.cpp", include_str!(concat!(env!("OUT_DIR"), "/lower.cpp")))
}

pub fn runtime_files(files: &[(&str, &str)]) -> impl Iterator<Item = OutFile> {
    files.iter().map(|(path, text)| runtime_file(path, text))
}

pub fn file(path: &str, text: &str) -> OutFile {
    OutFile::new(path, text, false)
}

pub fn script(path: &str, text: &str) -> OutFile {
    OutFile::new(path, text, true)
}

/// A runtime file with the line that says where it comes from.
fn runtime_file(path: &str, text: &str) -> OutFile {
    file(
        path,
        &format!(
            "// The C++ printer's runtime, the same in every project `spec-lang build` prints. Do not edit.\n{text}"
        ),
    )
}

/// `clang-format` over some files, each rewritten where it stands, until that changes none: what is broken into lines
/// can fit on one afterwards, and then the next pass joins it. A project whose gate asks for the layout has the last one.
fn clang_format(dir: &Path, paths: &[&str]) -> Result<(), String> {
    let mut open = texts(dir, paths)?;
    for _ in 0..PASSES {
        let paths: Vec<&str> = open.iter().map(|(path, _)| *path).collect();
        one_pass(dir, &paths)?;
        let now = texts(dir, &paths)?;
        open = now.into_iter().zip(open).filter(|(now, was)| now != was).map(|(now, _)| now).collect();
        if open.is_empty() {
            return Ok(());
        }
    }
    Err(format!("after {PASSES} passes it still changes {}", open[0].0))
}

/// What stands in these files now, each with its path.
fn texts<'p>(dir: &Path, paths: &[&'p str]) -> Result<Vec<(&'p str, Vec<u8>)>, String> {
    let read = |path: &&'p str| std::fs::read(dir.join(path)).map(|text| (*path, text)).map_err(|e| e.to_string());
    paths.iter().map(read).collect()
}

/// Two are what nearly every file takes, the second to see that nothing changes.
const PASSES: usize = 8;

fn one_pass(dir: &Path, paths: &[&str]) -> Result<(), String> {
    let out = Command::new("clang-format")
        .current_dir(dir)
        .arg(format!("--style={{{}}}", STYLE.trim_end().replace('\n', ", ")))
        .arg("-i")
        .args(paths)
        .output()
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => {
                "not found: it comes with the packages of your system, or by `uv tool install clang-format`".into()
            }
            _ => e.to_string(),
        })?;
    if out.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&out.stderr).trim().to_string()) }
}

/// How much text is worth a formatter of its own: starting one costs little next to formatting this much.
const SHARE: usize = 64 * 1024;

/// The paths in as many groups as the machine has use for, each with about the same amount of text, and none empty.
fn shares<'u>(units: &[&'u Unit]) -> Vec<Vec<&'u str>> {
    let size: usize = units.iter().map(|u| u.text.len()).sum();
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    let mut shares = vec![(0, Vec::new()); size.div_ceil(SHARE).min(cores).min(units.len())];
    let mut largest_first: Vec<&Unit> = units.to_vec();
    largest_first.sort_by_key(|u| std::cmp::Reverse(u.text.len()));
    for u in largest_first {
        if let Some((size, paths)) = shares.iter_mut().min_by_key(|(size, _)| *size) {
            *size += u.text.len();
            paths.push(u.path.as_str());
        }
    }
    shares.into_iter().map(|(_, paths)| paths).collect()
}

/// Which `clang-format` a command by that name is: its place, its size and the time it was written. Asking it for its
/// version would start it, which is what keeping its results is there to save.
fn formatter() -> Option<Vec<u8>> {
    let places = std::env::var_os("PATH")?;
    let found = std::env::split_paths(&places).map(|dir| dir.join("clang-format")).find(|p| p.is_file())?;
    let file = std::fs::canonicalize(found).ok()?;
    let about = std::fs::metadata(&file).ok()?;
    let written = about.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?;
    Some([file.as_os_str().as_encoded_bytes(), &about.len().to_be_bytes(), &written.as_nanos().to_be_bytes()].concat())
}

/// The layout of these units, all of them given to `clang-format`.
fn laid_out(units: &[&Unit]) -> Result<Vec<String>, Vec<Diag>> {
    let scratch = Scratch::new("cpp").map_err(|e| fail("a directory for clang-format", e.to_string()))?;
    let dir = &*scratch;
    for u in units {
        let path = dir.join(&u.path);
        let made = path.parent().map_or(Ok(()), std::fs::create_dir_all);
        made.and_then(|()| std::fs::write(&path, &u.text)).map_err(|e| fail(&u.path, e.to_string()))?;
    }
    let results: Vec<Result<(), String>> = std::thread::scope(|s| {
        let running: Vec<_> =
            shares(units).into_iter().map(|paths| s.spawn(move || clang_format(dir, &paths))).collect();
        running.into_iter().map(|h| h.join().unwrap_or_else(|_| Err("a formatter thread stopped".into()))).collect()
    });
    for r in results {
        r.map_err(|why| fail("clang-format", why))?;
    }
    let read = |u: &&Unit| std::fs::read_to_string(dir.join(&u.path)).map_err(|e| fail(&u.path, e.to_string()));
    units.iter().map(read).collect()
}

fn fail(what: &str, why: String) -> Vec<Diag> {
    vec![Diag::load(format!("{what}: {why} (the C++ printer formats what it prints with clang-format)"))]
}

/// Every unit through `clang-format`, but those whose layout is kept, and which lines of the results come from which
/// declaration.
pub fn formatted(g: &Gen<'_>, mut units: Vec<Unit>, keeps: Option<&dyn Keeps>) -> Result<Vec<OutFile>, Vec<Diag>> {
    let mut taken = Vec::new();
    for u in &mut units {
        let clean = g.unmarked(&u.text).map_err(|why| fail(&u.path, why))?;
        u.text.clone_from(&clean.text);
        taken.push(clean);
    }
    let kept = keeps.zip(formatter());
    // It tells the language by the ending of the name.
    let from = |by: &Vec<u8>, u: &Unit| {
        let ending = u.path.rsplit_once('.').map_or("", |(_, ending)| ending);
        ["clang-format".as_bytes(), by, STYLE.as_bytes(), ending.as_bytes(), u.text.as_bytes()].map(<[u8]>::to_vec)
    };
    let mut texts: Vec<Option<String>> = units
        .iter()
        .map(|u| kept.as_ref().and_then(|(keeps, by)| keeps.known(&from(by, u).each_ref().map(Vec::as_slice))))
        .collect();
    let unknown: Vec<&Unit> = units.iter().zip(&texts).filter(|(_, text)| text.is_none()).map(|(u, _)| u).collect();
    if !unknown.is_empty() {
        let mut laid = laid_out(&unknown)?.into_iter();
        for (u, text) in units.iter().zip(&mut texts).filter(|(_, text)| text.is_none()) {
            *text = laid.next();
            if let (Some((keeps, by)), Some(text)) = (&kept, text) {
                keeps.keep(&from(by, u).each_ref().map(Vec::as_slice), text);
            }
        }
    }
    let mut files = Vec::new();
    let mut lines = Vec::new();
    for ((u, taken), text) in units.iter().zip(&taken).zip(texts.into_iter().flatten()) {
        lines.push((u.path.as_str(), taken.place(&text).map_err(|why| fail(&u.path, why))?));
        files.push(file(&u.path, &text));
    }
    files.push(provenance::file(lines.iter().map(|(path, lines)| (*path, lines.as_slice())), &g.lir.checks));
    Ok(files)
}

/// The sources of a project that CMake compiles, one per line.
pub fn sources(project: &Project, under: &str) -> String {
    let paths = project.files().map(|f| f.path.as_str()).filter(|p| p.starts_with(under) && p.ends_with(".cpp"));
    paths.map(|p| format!("  {p}\n")).collect()
}

const CMAKE_HEAD: &str = "cmake_minimum_required(VERSION 3.28)
project(@NAME@ LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 23)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
set(CMAKE_CXX_SCAN_FOR_MODULES OFF)
if(NOT CMAKE_BUILD_TYPE)
  set(CMAKE_BUILD_TYPE Release)
endif()

# A spec may compare a value with itself on purpose, or a word with the greatest there is, or call itself without end,
# which the runtime stops: none is a mistake of the generated code.
add_compile_options(-Wall -Wextra -Wpedantic -Werror -Wno-tautological-compare -Wno-type-limits -Wno-infinite-recursion)
if(CMAKE_CXX_COMPILER_ID STREQUAL GNU)
  # GCC reports the standard containers' own moves as maybe-uninitialized when it inlines them.
  add_compile_options(-Wno-maybe-uninitialized)
endif()
";

const CMAKE_FLOAT: &str = "
# A product and a sum are two operations, each rounded, also where the machine has one that does both.
add_compile_options(-ffp-contract=off)
";

/// How the `CMakeLists.txt` of a project begins; `floats` when some file computes with a `Float`.
pub fn cmake_head(name: &str, floats: bool) -> String {
    CMAKE_HEAD.replace("@NAME@", name) + if floats { CMAKE_FLOAT } else { "" }
}

/// Whether the project carries the runtime of `Float`.
pub fn has_floats(project: &Project) -> bool {
    project.files().any(|f| f.path == "include/rt/float.hpp")
}

/// The runtime of a project that only runs checks: compiled once, its headers too.
const CMAKE_RT: &str = "
# The checks are run once: built for a short build, not for speed.
set(CMAKE_CXX_FLAGS_RELEASE \"-O1\")

# The runtime, and the headers every file of a program includes: compiled once.
add_library(rt STATIC
@RT@)
target_include_directories(rt PUBLIC include tests)
target_precompile_headers(rt PRIVATE include/rt/prelude.hpp tests/rt/suite.hpp)
";

const CMAKE_CHECKS: &str = "
add_executable(checks
@SOURCES@)
target_include_directories(checks PRIVATE include)
target_link_libraries(checks PRIVATE rt)
target_precompile_headers(checks REUSE_FROM rt)
";

const CMAKE_BATCH: &str = "
# Each program under its own directory: its modules and its checks as one executable, build/bin/<program>.
file(GLOB programs CONFIGURE_DEPENDS */tests/checks.cpp)
foreach(checks IN LISTS programs)
  cmake_path(GET checks PARENT_PATH tests)
  cmake_path(GET tests PARENT_PATH program)
  cmake_path(GET program FILENAME name)
  file(GLOB_RECURSE sources CONFIGURE_DEPENDS ${program}/src/*.cpp)
  add_executable(checks-${name} ${sources} ${checks})
  set_target_properties(checks-${name} PROPERTIES OUTPUT_NAME ${name} RUNTIME_OUTPUT_DIRECTORY ${CMAKE_BINARY_DIR}/bin)
  target_include_directories(checks-${name} PRIVATE ${program}/include)
  target_link_libraries(checks-${name} PRIVATE rt)
  target_precompile_headers(checks-${name} REUSE_FROM rt)
  # One unit for the whole program: what its files share is read and instantiated once. The programs keep the cores busy.
  set_target_properties(checks-${name} PROPERTIES UNITY_BUILD ON UNITY_BUILD_BATCH_SIZE 0)
  # But for a large kernel, half the work of its program: the build would wait for that one unit at its end.
  set(kernel ${program}/src/kernel.cpp)
  if(EXISTS ${kernel})
    file(SIZE ${kernel} size)
    if(size GREATER 65536)
      set_source_files_properties(${kernel} PROPERTIES SKIP_UNITY_BUILD_INCLUSION ON)
    endif()
  endif()
endforeach()
";

const CMAKE_BANNER: &str = "# Generated by spec-lang build: ";

/// `CMakeLists.txt` of one program's checks.
pub fn cmake_checks(project: &Project) -> OutFile {
    let is_rt = |l: &&str| l.contains("/rt/");
    let all = sources(project, "src/") + &sources(project, "tests/");
    let part = |rt: bool| all.lines().filter(|l| is_rt(l) == rt).map(|l| format!("{l}\n")).collect::<String>();
    let text = format!(
        "{CMAKE_BANNER}the program's checks as one executable.\n{}{}{}",
        cmake_head("checks", has_floats(project)),
        CMAKE_RT.replace("@RT@", &part(true)),
        CMAKE_CHECKS.replace("@SOURCES@", &part(false)),
    );
    file("CMakeLists.txt", &text)
}

/// What building leaves in a project's folder.
pub const IGNORED: &str = "build/\nbuild.lock\n";

/// How every project is built: `bin/build` and `bin/test` run it.
pub fn build() -> OutFile {
    file(
        "bin/build.cmake",
        &format!(
            "# The C++ printer's, the same in every project `spec-lang build` prints. Do not edit.\n{}",
            include_str!("../runtime/bin/build.cmake")
        ),
    )
}

const TEST_SCRIPT: &str = "#!/usr/bin/env bash
# Generated by spec-lang build. Builds the program's checks and runs them: one JSON line per check,
# {\"check\": ..., \"status\": \"pass\" | \"fail\" | \"blocked\"}. Ends with 1 when a check fails, or is blocked by anything but
# a foreign body.
# Usage: bin/test [--shard <i>/<n>] [--seed N] [--runs N] [--traces N] [--steps N] [--prefix N]
set -euo pipefail
cd \"$(dirname \"$0\")/..\"
# When this script alone is ended nobody reads what the build says: it goes on all the same, and keeps its lock.
log=$(trap '' PIPE; cmake \"-DBUILT=build/built.$$\" -P bin/build.cmake 2>&1 && rm \"build/built.$$\" 2>/dev/null) || { printf '%s\\n' \"$log\" >&2; exit 1; }
exec build/checks \"$@\"
";

/// The scripts of one program's checks.
pub fn test_script() -> OutFile {
    script("bin/test", TEST_SCRIPT)
}

const BATCH_BUILD: &str = "#!/usr/bin/env bash
# Generated by spec-lang build. Usage: bin/build [<program>]...
# Compiles the named programs' checks, or all there are; goes on past one that fails.
set -euo pipefail
cd \"$(dirname \"$0\")/..\"
targets=
for program; do targets+=\"checks-$program;\"; done
# When this script alone is ended nobody reads what the build says: it goes on all the same, and keeps its lock.
log=$(trap '' PIPE; cmake \"-DBUILT=build/built.$$\" \"-DTARGETS=$targets\" -DGO_ON=ON -P bin/build.cmake 2>&1 && rm \"build/built.$$\" 2>/dev/null) || { printf '%s\\n' \"$log\" >&2; exit 1; }
";

const BATCH_TEST: &str = "#!/usr/bin/env bash
# Generated by spec-lang build. Usage: bin/test <program> [option]...
# Runs the checks of a program bin/build built: what the program's own bin/test prints.
set -euo pipefail
program=${1:?usage: bin/test <program> [option]...}
checks=\"$(dirname \"$0\")/../build/bin/$program\"
[ -x \"$checks\" ] || { echo \"error: $program is not built: bin/build $program\" >&2; exit 1; }
exec \"$checks\" \"${@:2}\"
";

/// What a project of several programs' checks has beside them: the same bytes whichever programs those are.
pub fn batch_shared() -> Project {
    let mut project = Project::new();
    project.extend(runtime_files(RUNTIME).chain(runtime_files(TEST_RUNTIME)));
    project.extend(Family::ALL.iter().flat_map(|f| runtime_files(f.files())));
    project.add(lower_table());
    let cmake = format!(
        "{CMAKE_BANNER}several programs' checks, each an executable, over one runtime.\n{}{}{CMAKE_BATCH}",
        cmake_head("programs", true),
        CMAKE_RT.replace("@RT@", &(sources(&project, "src/") + &sources(&project, "tests/"))),
    );
    project.add(file("CMakeLists.txt", &cmake));
    project.add(file(".gitignore", IGNORED));
    project.add(build());
    project.add(script("bin/build", BATCH_BUILD));
    project.add(script("bin/test", BATCH_TEST));
    project
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Without a path `clang-format -i` refuses to run.
    #[test]
    fn no_formatter_starts_without_a_file() {
        let unit = |path: &str, size| Unit { path: path.into(), text: "x".repeat(size) };
        let (long, short) = (unit("long.cpp", 4 * SHARE), unit("short.cpp", 1));
        assert_eq!(shares(&[&long]), [["long.cpp"]]);
        assert_eq!(shares(&[&short, &long]).concat().len(), 2);
        assert!(shares(&[&short, &long]).iter().all(|paths| !paths.is_empty()));
        assert!(shares(&[]).is_empty());
    }
}
