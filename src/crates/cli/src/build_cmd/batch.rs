//! `spec-lang build --batch [<name>=]<project>... --target <t>|all... --out <dir>`: the checks of every program,
//! for every target, in one process. Each program is loaded and lowered once; `<dir>/<target>/` is that target's
//! batch project ([`Printer::batch`]). One JSON line per target and program, in the order they were named:
//!
//! ```text
//! {"target": "rust", "program": "f02-sums", "status": "printed", "files": 31}
//! {"target": "ruby", "program": "m01-ring", "status": "refused", "codes": ["E-PLAN-REFUSED"], "why": "..."}
//! ```
//! A program one target refuses is still printed for the others. Exit 1 when any was refused.

use super::{PRINTERS, files, human, load, printer_for, target_names};
use crate::output::emit;
use spec_lang_diag::{Diag, JsonWriter};
use spec_lang_ir::Program;
use spec_lang_lir::{Lir, OutFile, Printer};
use spec_lang_world::stack::with_stack;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// What to print: programs by name, and targets by the name the output directory gets.
pub struct Plan {
    programs: Vec<(String, String)>,
    targets: Vec<(&'static str, &'static dyn Printer)>,
}

pub fn plan(projects: &[String], targets: &[String]) -> Result<Plan, String> {
    let programs: Vec<(String, String)> = projects.iter().map(|p| named(p)).collect::<Result<_, _>>()?;
    let names: BTreeSet<&String> = programs.iter().map(|(n, _)| n).collect();
    if programs.is_empty() || names.len() != programs.len() {
        return Err("--batch takes one or more projects, each under a name of its own".into());
    }
    let mut chosen: Vec<(&'static str, &'static dyn Printer)> = Vec::new();
    for t in targets {
        let found: Vec<&'static dyn Printer> = match t.as_str() {
            "all" => PRINTERS.to_vec(),
            t => vec![printer_for(t).ok_or(format!("no printer for target {t:?}: all, or one of {}", target_names()))?],
        };
        for p in found {
            let Some(name) = p.targets().first().copied() else { continue };
            if chosen.iter().all(|(n, _)| *n != name) {
                chosen.push((name, p));
            }
        }
    }
    if chosen.is_empty() {
        return Err("--batch needs --target <t> or --target all".into());
    }
    Ok(Plan { programs, targets: chosen })
}

/// `todo-app=pocs/todo-app/src`, or a path whose last part is the name.
fn named(project: &str) -> Result<(String, String), String> {
    let (name, path) = match project.split_once('=') {
        Some((name, path)) => (name.to_string(), path.to_string()),
        None => {
            let last = Path::new(project).file_name().map(|n| n.to_string_lossy().into_owned());
            (last.unwrap_or_default(), project.to_string())
        }
    };
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    if name.is_empty() || !name.chars().all(plain) {
        return Err(format!("{project:?}: name the program with letters, digits, `-` and `_`: <name>=<project>"));
    }
    Ok((name, path))
}

/// Why a program was not printed: the codes, and the diagnostics as a person reads them.
#[derive(Clone, Debug)]
struct Refused {
    codes: BTreeSet<&'static str>,
    why: String,
}

impl Refused {
    fn of(diags: &[Diag], prog: &Program) -> Self {
        Refused { codes: diags.iter().map(|d| d.code).collect(), why: human(diags, prog) }
    }
}

type Lowered = Result<(Program, Lir), Refused>;

fn lowered(path: &str) -> Lowered {
    let prog = load(path).map_err(|why| Refused { codes: BTreeSet::new(), why })?;
    match spec_lang_lir::lower(&prog) {
        Ok(lir) => Ok((prog, lir)),
        Err(ds) => Err(Refused::of(&ds, &prog)),
    }
}

pub fn run(plan: &Plan, out: &Path) -> u8 {
    let programs: Vec<Lowered> = parallel(&plan.programs, |(_, path)| lowered(path));
    let mut refused = false;
    for (target, printer) in &plan.targets {
        let jobs: Vec<(&String, &Lowered)> = plan.programs.iter().map(|(n, _)| n).zip(&programs).collect();
        let printed = parallel(&jobs, |(name, lowered)| match lowered {
            Err(r) => Err(r.clone()),
            Ok((prog, lir)) => printer.batch(&[(name.as_str(), lir)]).map_err(|ds| Refused::of(&ds, prog)),
        });
        let project = match merged(&jobs, &printed) {
            Ok(files) => files,
            Err(why) => {
                eprintln!("error: {target}: {why}");
                return 1;
            }
        };
        if let Err(ds) = files::write(&out.join(target), &project) {
            ds.iter().for_each(|d| eprintln!("error: {}", d.message));
            return 1;
        }
        for ((name, _), result) in jobs.iter().zip(&printed) {
            refused |= result.is_err();
            emit(&format!("{}\n", line(target, name, result)));
        }
    }
    u8::from(refused)
}

/// The programs' files as one project. A shared file is the same whichever program it was printed with.
fn merged(jobs: &[(&String, &Lowered)], printed: &[Result<Vec<OutFile>, Refused>]) -> Result<Vec<OutFile>, String> {
    let mut all: BTreeMap<&str, &OutFile> = BTreeMap::new();
    for ((name, _), result) in jobs.iter().zip(printed) {
        for f in result.iter().flatten() {
            if let Some(other) = all.insert(&f.path, f)
                && other != f
            {
                return Err(format!("{} is shared, and {name} changes it (a bug of the printer's `batch`)", f.path));
            }
        }
    }
    Ok(all.into_values().cloned().collect())
}

fn line(target: &str, name: &str, result: &Result<Vec<OutFile>, Refused>) -> JsonWriter {
    let head = JsonWriter::obj().set("target", JsonWriter::str(target)).set("program", JsonWriter::str(name));
    match result {
        Ok(files) => head.set("status", JsonWriter::str("printed")).set("files", JsonWriter::Int(files.len() as i128)),
        Err(r) => head
            .set("status", JsonWriter::str("refused"))
            .set("codes", JsonWriter::Arr(r.codes.iter().map(|c| JsonWriter::str(*c)).collect()))
            .set("why", JsonWriter::str(&r.why)),
    }
}

/// The next item nobody has taken, and its place.
fn take<'a, T>(items: &'a [T], next: &AtomicUsize) -> Option<(usize, &'a T)> {
    let i = next.fetch_add(1, Ordering::Relaxed);
    items.get(i).map(|item| (i, item))
}

/// `f` of every item on every core, in the items' order.
fn parallel<T: Sync, U: Send>(items: &[T], f: impl Fn(&T) -> U + Sync) -> Vec<U> {
    let next = AtomicUsize::new(0);
    let done: Mutex<Vec<(usize, U)>> = Mutex::new(Vec::with_capacity(items.len()));
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    std::thread::scope(|s| {
        for _ in 0..cores.min(items.len()) {
            // A program may nest as deep here as it may when it is built alone.
            s.spawn(|| {
                with_stack(|| {
                    while let Some((i, item)) = take(items, &next) {
                        let result = f(item);
                        done.lock().unwrap_or_else(|e| e.into_inner()).push((i, result));
                    }
                })
            });
        }
    });
    let mut done = done.into_inner().unwrap_or_else(|e| e.into_inner());
    done.sort_by_key(|(i, _)| *i);
    done.into_iter().map(|(_, r)| r).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(ws: &[&str]) -> Vec<String> {
        ws.iter().map(|w| w.to_string()).collect()
    }

    #[test]
    fn a_program_is_called_by_its_name_or_the_last_part_of_its_path() {
        assert_eq!(named("src/corpus/f02-sums"), Ok(("f02-sums".into(), "src/corpus/f02-sums".into())));
        assert_eq!(named("todo-app=pocs/todo-app/src"), Ok(("todo-app".into(), "pocs/todo-app/src".into())));
        assert!(named("a/b=pocs").is_err());
        assert!(plan(&words(&["a/x", "b/x"]), &words(&["ruby"])).is_err(), "two programs called x");
    }

    #[test]
    fn a_target_is_taken_once_under_its_first_name() {
        let names = |ts: &[&str]| {
            plan(&words(&["p"]), &words(ts)).map(|p| p.targets.iter().map(|(n, _)| *n).collect::<Vec<_>>())
        };
        assert_eq!(names(&["bun", "ts"]), Ok(vec!["ts"]));
        assert_eq!(names(&["ruby", "all"]), Ok(vec!["ruby", "rust", "ts", "cpp"]));
        assert!(names(&[]).is_err());
        assert!(names(&["cobol"]).is_err_and(|e| e.contains("rust, ts, bun, ruby, cpp")));
    }

    #[test]
    fn programs_that_do_not_agree_on_a_shared_file_are_an_error() {
        fn refused<T>() -> Result<T, Refused> {
            Err(Refused { codes: BTreeSet::new(), why: String::new() })
        }
        let file = |path: &str, text: &str| OutFile { path: path.into(), bytes: text.into(), executable: false };
        let (a, b, c) = ("a".to_string(), "b".to_string(), "c".to_string());
        let jobs = [(&a, &refused()), (&b, &refused()), (&c, &refused())];
        let own = |n: &str, rt: &str| Ok(vec![file("rt/lib.rs", rt), file(&format!("{n}/main.rs"), n)]);
        let paths = |fs: Vec<OutFile>| fs.into_iter().map(|f| f.path).collect::<Vec<_>>();
        let one = merged(&jobs, &[own("a", "1"), refused(), own("c", "1")]).map(paths);
        assert_eq!(one, Ok(words(&["a/main.rs", "c/main.rs", "rt/lib.rs"])));
        assert!(merged(&jobs, &[own("a", "1"), own("b", "2"), refused()]).is_err_and(|e| e.contains("rt/lib.rs")));
    }

    #[test]
    fn results_keep_the_order_of_their_items() {
        let items: Vec<usize> = (0..100).collect();
        assert_eq!(parallel(&items, |i| i * 2), (0..100).map(|i| i * 2).collect::<Vec<_>>());
        assert_eq!(parallel(&Vec::<usize>::new(), |i| *i), Vec::<usize>::new());
    }
}
