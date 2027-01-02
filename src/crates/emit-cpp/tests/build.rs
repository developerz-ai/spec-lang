//! How a printed project is built: one build at a time in a folder, and so many compilers as somebody asked for. The
//! scripts are the printed ones; what they build here is a list of steps, each of which says when it ran beside itself.
//! They need `cmake` and `bash`, as every printed project does.

#![allow(clippy::panic, clippy::expect_used)]

use spec_lang_emit_cpp::PRINTER;
use spec_lang_lir::{Lir, OutFile, Printer, TestsMode};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// A step refuses when it runs already, for then two builds are in the folder. It writes how many run, and waits as long as
/// there is a file `hold`; those that waited end one after the other, so that some still run when the first is told of.
const STEP: &str = "set -e
mkdir now/$1
ls now | wc -l >> counts
sleep 0.05
if [ -e hold ]; then
  while [ -e hold ]; do sleep 0.05; done
  sleep 0.$(($1 * 2))
fi
rmdir now/$1
";

struct Folder(PathBuf);

/// What several programs' checks are built by.
fn batch() -> Vec<OutFile> {
    PRINTER.batch(&[]).unwrap_or_else(|ds| panic!("{ds:?}"))
}

fn todo() -> Lir {
    let program = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../pocs/todo-app/src");
    let program = spec_lang_ir::load_project(&program).unwrap_or_else(|f| panic!("{}", f.render()));
    let program = spec_lang_check::check(program).unwrap_or_else(|f| panic!("{:?}", f.errors));
    spec_lang_lir::lower(&program).unwrap_or_else(|ds| panic!("{ds:?}"))
}

/// What an app is built by.
fn app() -> Vec<OutFile> {
    PRINTER.app(&todo(), "TodoCpp").unwrap_or_else(|ds| panic!("{ds:?}"))
}

impl Folder {
    fn new(name: &str, printed: &[OutFile], steps: usize) -> Folder {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("emit-cpp/build").join(name);
        if dir.exists() {
            std::fs::remove_dir_all(&dir).expect("an empty folder");
        }
        std::fs::create_dir_all(dir.join("now")).expect("mkdir");
        for f in printed.iter().filter(|f| f.path.starts_with("bin/")) {
            let path = dir.join(&f.path);
            std::fs::create_dir_all(path.parent().expect("a file has a folder")).expect("mkdir");
            std::fs::write(&path, &f.bytes).expect("write");
        }
        let cmake = format!(
            "cmake_minimum_required(VERSION 3.28)
project(steps LANGUAGES NONE)
foreach(i RANGE 1 {steps})
  add_custom_target(checks-${{i}} ALL COMMAND sh step ${{i}} WORKING_DIRECTORY ${{CMAKE_SOURCE_DIR}})
endforeach()
"
        );
        std::fs::write(dir.join("CMakeLists.txt"), cmake).expect("write");
        std::fs::write(dir.join("step"), STEP).expect("write");
        Folder(dir)
    }

    fn build(&self, jobs: &str, programs: &[&str]) -> Child {
        let mut c = Command::new("bash");
        c.arg(self.0.join("bin/build")).args(programs).env("CMAKE_BUILD_PARALLEL_LEVEL", jobs);
        c.stdout(Stdio::null()).stderr(Stdio::piped()).spawn().expect("bash")
    }

    fn hold(&self) {
        std::fs::write(self.0.join("hold"), "").expect("write");
    }

    fn let_go(&self) {
        std::fs::remove_file(self.0.join("hold")).expect("a file");
    }

    /// How many steps run now.
    fn running(&self) -> usize {
        std::fs::read_dir(self.0.join("now")).expect("a folder").count()
    }

    /// How many steps ran beside each step, itself with them, in the order in which they began.
    fn counts(&self) -> Vec<usize> {
        let text = std::fs::read_to_string(self.0.join("counts")).expect("what the steps wrote");
        text.lines().map(|l| l.trim().parse().expect("a number")).collect()
    }
}

/// The cores of this machine as CMake counts them, which knows of no limit that a container has.
fn cores() -> usize {
    let script = Path::new(env!("CARGO_TARGET_TMPDIR")).join("emit-cpp/build/cores.cmake");
    let text = "cmake_host_system_information(RESULT n QUERY NUMBER_OF_LOGICAL_CORES)\nmessage(NOTICE ${n})\n";
    std::fs::write(&script, text).expect("write");
    let out = Command::new("cmake").arg("-P").arg(&script).output().expect("cmake");
    String::from_utf8_lossy(&out.stderr).trim().parse().expect("a number of cores")
}

fn until(what: &str, is_so: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(60);
    while !is_so() {
        assert!(Instant::now() < end, "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Gives what it said on standard error.
fn succeeds(build: Child) -> String {
    let out = build.wait_with_output().expect("a build");
    let said = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(out.status.success(), "{said}");
    said
}

#[test]
fn a_second_build_waits_for_the_end_of_the_first() {
    for (name, printed) in [("two-batch", batch()), ("two-app", app())] {
        let folder = Folder::new(name, &printed, 6);
        let builds = [folder.build("2", &[]), folder.build("2", &[])];
        let said: String = builds.into_iter().map(succeeds).collect();
        assert_eq!(
            said.lines().count(),
            usize::from(name == "two-app"),
            "{name}: only the one that waits says so: {said}"
        );
        assert_eq!(folder.counts().len(), 12, "{name}: each built all");
    }
}

/// Whoever starts a build and loses patience ends the script that they started, and nothing below it.
#[test]
fn a_build_whose_script_was_killed_is_waited_for() {
    for (name, printed) in [("orphan-batch", batch()), ("orphan-app", app())] {
        let folder = Folder::new(name, &printed, 3);
        folder.hold();
        let mut first = folder.build("3", &[]);
        until("the first build began no step", || folder.running() == 3);
        first.kill().expect("a build that runs");
        first.wait().expect("its end");
        let mut second = folder.build("3", &[]);
        std::thread::sleep(Duration::from_millis(500));
        assert_eq!(second.try_wait().expect("a build"), None, "{name}: the second did not wait");
        folder.let_go();
        // A batch keeps what is said for a build that fails.
        assert_eq!(succeeds(second).contains("another build"), name == "orphan-app", "{name}");
    }
}

#[test]
fn a_build_that_has_died_is_not_waited_for() {
    let folder = Folder::new("dead", &batch(), 1);
    folder.hold();
    let build = folder.0.join("bin/build.cmake");
    let mut first = Command::new("cmake")
        .args(["-DBUILT=build/built", "-P"])
        .arg(&build)
        .stdout(Stdio::null())
        .spawn()
        .expect("cmake");
    until("the first build began no step", || folder.running() == 1);
    first.kill().expect("a build that runs");
    first.wait().expect("its end");
    folder.let_go();
    until("the last step of the first build did not end", || folder.running() == 0);
    assert_eq!(succeeds(folder.build("1", &[])), "", "nobody waits");
}

#[test]
fn a_build_that_fails_says_why_and_no_more() {
    for (name, printed) in [("why-batch", batch()), ("why-app", app())] {
        let folder = Folder::new(name, &printed, 1);
        std::fs::write(folder.0.join("step"), "echo the reason >&2\nexit 7\n").expect("write");
        let ends = |what: &str| {
            let out = folder.build("1", &[]).wait_with_output().expect("a build");
            let said = String::from_utf8_lossy(&out.stderr).into_owned();
            assert_eq!(out.status.code(), Some(1), "{name}, {what}: {said}");
            assert!(!said.contains("build.cmake"), "{name}, {what}: {said}");
            said
        };
        ends("a step");
        std::fs::write(folder.0.join("CMakeLists.txt"), "message(FATAL_ERROR \"the reason\")\n").expect("write");
        assert!(ends("the configuration").contains("the reason"), "{name}");
        let left = std::fs::read_dir(folder.0.join("build")).expect("a folder");
        assert!(
            left.flatten().all(|f| !f.file_name().to_string_lossy().starts_with("built")),
            "{name}: a file is left"
        );
    }
}

/// `bin/test` ends as the checks do that it runs: whoever has it in a CI reads nothing else.
#[test]
fn the_end_of_the_checks_is_the_end_of_the_script() {
    let alone = PRINTER.tests(&todo(), &TestsMode::default()).unwrap_or_else(|ds| panic!("{ds:?}"));
    for (name, printed, checks, args) in
        [("ends-alone", alone, "build/checks", ""), ("ends-batch", batch(), "build/bin/one", "one")]
    {
        let folder = Folder::new(name, &printed, 1);
        let checks = folder.0.join(checks);
        std::fs::create_dir_all(checks.parent().expect("a folder")).expect("mkdir");
        std::fs::copy("/bin/sh", &checks).expect("a program that ends as it is told");
        for code in [0, 1, 2, 86] {
            let mut c = Command::new("bash");
            c.arg(folder.0.join("bin/test")).args(args.split_whitespace()).args(["-c", &format!("exit {code}")]);
            let out = c.output().expect("bash");
            assert_eq!(out.status.code(), Some(code), "{name}: {}", String::from_utf8_lossy(&out.stderr));
        }
    }
}

#[test]
fn no_more_compilers_run_than_were_asked_for() {
    let folder = Folder::new("jobs", &batch(), 7);
    succeeds(folder.build("2", &[]));
    let counts = folder.counts();
    assert_eq!(counts.len(), 7);
    assert!(counts.iter().all(|n| *n <= 2), "{counts:?}");

    let cores = cores();
    let folder = Folder::new("cores", &batch(), 3 * cores + 4);
    succeeds(folder.build("", &[]));
    let counts = folder.counts();
    assert!(counts.iter().all(|n| *n <= cores), "{counts:?} on {cores} cores");
}

#[test]
fn a_build_of_some_goes_on_past_one_that_fails_and_says_why() {
    let folder = Folder::new("some", &batch(), 4);
    std::fs::create_dir(folder.0.join("now/1")).expect("a step that seems to run");
    let out = folder.build("1", &["1", "2", "3"]).wait_with_output().expect("a build");
    let said = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{said}");
    assert!(said.contains("now/1"), "{said}");
    assert_eq!(folder.counts().len(), 2, "2 and 3 are built, 4 is not");
}

/// The folder of raylib is the one that was named to cmake, then the one of the environment. A variable that is there and
/// empty, as a shell exports one that it has no value for, names none. The run path is worked out from a whole path alone.
#[test]
fn the_folder_of_raylib_is_the_one_that_somebody_named() {
    let runtime = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libs/raylib/real/cpp/runtime.cmake");
    let folder = Folder::new("raylib", &[], 0).0;
    let looks_in = |named: &[&str], of_environment: Option<&str>| {
        let mut c = Command::new("cmake");
        c.args(named).arg("-P").arg(&runtime).current_dir(&folder).env_remove("RAYLIB_ROOT");
        let ran = c.envs(of_environment.map(|dir| ("RAYLIB_ROOT", dir))).output().expect("cmake");
        let said = String::from_utf8_lossy(&ran.stderr).split_whitespace().collect::<Vec<_>>().join(" ");
        let found = said.split_once("raylib not found in ").and_then(|(_, rest)| rest.split_once(": build it there"));
        found.unwrap_or_else(|| panic!("{said}")).0.replace(&*folder.to_string_lossy(), "here")
    };
    let given = ["-DRAYLIB_ROOT=/given"];
    assert_eq!(looks_in(&given, Some("")), "/given");
    assert_eq!(looks_in(&given, Some("/env")), "/given");
    assert_eq!(looks_in(&["-DRAYLIB_ROOT=given"], None), "here/given");
    // A word that cmake takes for no is the name of a folder too.
    assert_eq!(looks_in(&["-DRAYLIB_ROOT=OFF"], Some("/env")), "here/OFF");
    assert_eq!(looks_in(&[], Some("/env")), "/env");
    assert_eq!(looks_in(&[], Some("env/raylib")), "here/env/raylib");
    assert_eq!(looks_in(&["-DRAYLIB_ROOT="], Some("/env")), "/env");
    for none in [None, Some("")] {
        assert_eq!(looks_in(&[], none), "here/../../vendor/raylib");
    }
}
