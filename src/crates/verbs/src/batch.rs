//! The checks of many programs, for many targets, in one process. Each program is loaded and lowered once;
//! `<out>/<target>/` is that target's batch project ([`spec_lang_lir::Printer::batch`]). A program one target refuses
//! is still printed for the others. One line per target and program, in the order they were named:
//!
//! ```text
//! {"target": "rust", "program": "f02-sums", "status": "printed", "files": 31}
//! {"target": "ruby", "program": "m01-ring", "status": "refused", "codes": ["E-PLAN-REFUSED"], "why": "..."}
//! ```

use crate::build::Target;
use crate::{Overlay, Project, files};
use spec_lang_diag::Diag;
use spec_lang_lir::plan::needs;
use spec_lang_lir::{Lir, OutFile, lower};
use spec_lang_syntax::SourceMap;
use spec_lang_types::Checked;
use spec_lang_wire::{Json, Object};
use spec_lang_world::stack::with_stack;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// What to print: programs by name, and targets, each under the name its directory gets.
#[derive(Debug)]
pub struct Plan {
    programs: Vec<(String, String)>,
    targets: Vec<Target>,
}

/// The plan of `[<name>=]<project>...` and `<target>|all...`, or what is wrong with them.
pub fn plan(projects: &[String], targets: &[&str]) -> Result<Plan, String> {
    let programs: Vec<(String, String)> = projects.iter().map(|p| named(p)).collect::<Result<_, _>>()?;
    let names: BTreeSet<&String> = programs.iter().map(|(n, _)| n).collect();
    if programs.is_empty() || names.len() != programs.len() {
        return Err("--batch takes one or more projects, each under a name of its own".into());
    }
    let mut chosen: Vec<Target> = Vec::new();
    for t in targets {
        let found = match *t {
            "all" => Target::all().collect(),
            t => vec![Target::named(t).map_err(|names| format!("no printer for target {t:?}: all, or {names}"))?],
        };
        for target in found.into_iter().map(Target::first_name) {
            if chosen.iter().all(|c| c.name != target.name) {
                chosen.push(target);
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
    fn of(diags: &[Diag], sources: &SourceMap) -> Self {
        let why = diags.iter().map(|d| d.human(sources)).collect();
        Refused { codes: diags.iter().map(|d| d.code).collect(), why }
    }
}

type Lowered = Result<(Checked, Lir), Refused>;

fn lowered(path: &str) -> Lowered {
    let loaded = Project::open(Path::new(path)).and_then(|p| p.check(&Overlay::new()));
    let program = loaded.map_err(|s| Refused::of(s.errors(), s.sources()))?.program;
    match lower(&program) {
        Ok(lir) => Ok((program, lir)),
        Err(ds) => Err(Refused::of(&ds, &program.prog.sources)),
    }
}

/// Print the plan into `out`, giving each line to `say` as soon as its target is written. `true` when nothing was
/// refused; the error is that a target could not be written.
pub fn run(plan: &Plan, out: &Path, mut say: impl FnMut(Object)) -> Result<bool, String> {
    let programs: Vec<Lowered> = parallel(&plan.programs, |(_, path)| lowered(path));
    let mut all = true;
    for to in &plan.targets {
        let Target { name: target, printer } = to;
        let jobs: Vec<(&String, &Lowered)> = plan.programs.iter().map(|(n, _)| n).zip(&programs).collect();
        let printed = parallel(&jobs, |(name, lowered)| match lowered {
            Err(r) => Err(r.clone()),
            Ok((p, lir)) => {
                let files = to.meets(&needs(lir, None)).and_then(|()| printer.batch(&[(name.as_str(), lir)]));
                files.map_err(|ds| Refused::of(&ds, &p.prog.sources))
            }
        });
        let project = merged(&jobs, &printed).map_err(|why| format!("{target}: {why}"))?;
        let unwritten = |ds: Vec<Diag>| ds.into_iter().map(|d| d.message).collect::<Vec<_>>().join("\n");
        files::write(&out.join(target), &project).map_err(unwritten)?;
        for ((name, _), result) in jobs.iter().zip(&printed) {
            all &= result.is_ok();
            say(line(target, name, result));
        }
    }
    Ok(all)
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

fn line(target: &str, name: &str, result: &Result<Vec<OutFile>, Refused>) -> Object {
    let head = Object::new().set("target", target).set("program", name);
    match result {
        Ok(files) => head.set("status", "printed").set("files", files.len()),
        Err(r) => {
            let codes: Json = r.codes.iter().copied().collect();
            head.set("status", "refused").set("codes", codes).set("why", &r.why)
        }
    }
}

/// The next item nobody has taken, and its place.
fn take<'a, T>(items: &'a [T], next: &AtomicUsize) -> Option<(usize, &'a T)> {
    let i = next.fetch_add(1, Ordering::Relaxed);
    items.get(i).map(|item| (i, item))
}

/// `f` of every item on every core, in the items' order.
pub(crate) fn parallel<T: Sync, U: Send>(items: &[T], f: impl Fn(&T) -> U + Sync) -> Vec<U> {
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
        assert!(plan(&words(&["a/x", "b/x"]), &["ruby"]).is_err(), "two programs called x");
    }

    #[test]
    fn a_target_is_taken_once_under_its_first_name() {
        let names =
            |ts: &[&str]| plan(&words(&["p"]), ts).map(|p| p.targets.iter().map(|t| t.name).collect::<Vec<_>>());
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
        let file = |path: &str, text: &str| OutFile::new(path, text, false);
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
