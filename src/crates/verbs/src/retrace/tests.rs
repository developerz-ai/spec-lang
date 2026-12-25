//! What a long log costs, counted.

use super::{Retraced, retrace, step::held, stored};
use crate::{Loaded, Overlay, Project};
use spec_lang_testing::Config;
use spec_lang_types::Checked;
use spec_lang_wire::Scratch;
use spec_lang_world::Digest;

const TASKS: &str = "\
type Task(no: Int, done: Bool);
state tasks: Map[Int, Task];

rule add() -> Int = {
  let no = tasks.size + 1;
  tasks[no] = Task(no, done: false);
  return no;
}

@guard(no in tasks else Unknown)
rule finish(no: Int) = { tasks[no].done = true; }

rule count() -> Int = tasks.size;
";

pub(super) fn loaded(program: &str) -> (Scratch, Project, Loaded<Checked>) {
    let dir = Scratch::new("retrace").unwrap();
    std::fs::write(dir.join("m.slg"), program).unwrap();
    let project = Project::open(&dir).unwrap();
    let loaded = project.check(&Overlay::new()).unwrap();
    (dir, project, loaded)
}

/// What `f` gives, and how many values were written for it.
pub(super) fn counted<T>(f: impl FnOnce() -> T) -> (T, usize) {
    let before = stored::ENCODED.get();
    let gave = f();
    (gave, stored::ENCODED.get() - before)
}

/// The hash of a store with this text.
pub(super) fn hash_of(text: &str) -> Digest {
    let mut hash = Digest::default();
    hash.part(text);
    hash.part("\n");
    hash
}

/// A log of `calls` over a store that grows with them: of four calls two add a task, one changes an old one, one changes
/// nothing. Behind each `gap` calls is one with an argument that is not shown, and that changed nothing.
fn growing(calls: usize, gap: usize) -> String {
    let mut done: Vec<bool> = Vec::new();
    let store = |done: &[bool]| {
        let task = |(n, done): (usize, &bool)| format!("{{\"no\":{},\"done\":{done}}}", n + 1);
        let tasks: Vec<String> = done.iter().enumerate().map(task).collect();
        format!("{{\"version\":1,\"tasks\":[{}]}}", tasks.join(","))
    };
    let mut log = format!("{{\"world\":{}}}\n", store(&done));
    for n in 0..calls {
        let from = hash_of(&store(&done));
        let (rule, args, gave) = match n % 4 {
            0 | 1 => {
                done.push(false);
                ("add", String::new(), done.len().to_string())
            }
            2 => {
                let old = done.len() / 2;
                done[old] = true;
                ("finish", format!("\"no\":{}", old + 1), "null".into())
            }
            _ => ("count", String::new(), done.len().to_string()),
        };
        log += &format!("{{\"rule\":\"m.{rule}\",\"args\":{{{args}}},\"ok\":{gave},\"from\":\"{from}\"}}\n");
        if n % gap == gap - 1 {
            log += "{\"rule\":\"m.finish\",\"args\":{},\"hidden\":[\"no\"],\"fails\":\"Unknown\"}\n";
        }
    }
    log
}

#[test]
fn a_log_writes_as_many_values_as_its_calls_change() {
    let (_dir, project, loaded) = loaded(TASKS);
    for calls in [100, 400] {
        let log = growing(calls, usize::MAX);
        let (gave, written) = counted(|| retrace(&project, &loaded, &log, Config::default()).unwrap());
        let agrees = Retraced { calls, made: calls, ..Retraced::default() };
        assert_eq!(gave, agrees);
        // Three values for each task that is new or changed. The last call reads the store after the last change.
        assert_eq!(written, calls / 4 * 3 * 3, "{calls} calls");
    }
}

/// However many calls there are, gaps between them, and a reply that differs at the end of them.
#[test]
fn a_log_holds_no_store_for_a_call() {
    let law = "law kept(t: Trace[add | finish | count], no: Int) =
  t.steps.all(s => not (no in s.before.tasks) or (no in s.after.tasks));\n";
    let (_dir, project, loaded) = loaded(&format!("{TASKS}\n{law}"));
    let held = [100, 400].map(|calls| {
        let log = growing(calls, 30) + "{\"rule\":\"m.count\",\"args\":{},\"ok\":0}\n";
        held::most();
        let gave = retrace(&project, &loaded, &log, Config::default()).unwrap();
        assert_eq!((gave.made, gave.gaps.len(), gave.laws, gave.ran_out), (calls + 1, calls / 30, 1, false));
        assert!(matches!(&gave.differs[..], [last] if last.test.is_some()), "{:?}", gave.differs);
        held::most()
    });
    assert_eq!(held[0], held[1]);
    assert!((2..10).contains(&held[0]), "{held:?}");
}

/// The law is false after the call that adds the 121st task: behind three gaps, where no line says what the store was.
#[test]
fn a_law_is_asked_of_the_store_behind_a_gap() {
    let (_dir, project, loaded) =
        loaded(&format!("{TASKS}\nlaw few(t: Trace[add]) = t.states.all(w => w.tasks.size <= 120);\n"));
    let log = growing(400, 60);
    let is_it = |line: &&str| line.contains("m.add") && line.contains("\"ok\":121,");
    let line = log.lines().position(|line| is_it(&line)).unwrap() + 1;
    let gave = retrace(&project, &loaded, &log, Config::default()).unwrap();
    let broken: Vec<_> = gave.broken.iter().map(|b| (b.law.as_str(), b.line, b.call.as_deref())).collect();
    assert_eq!(broken, [("m.few", line, Some("add()"))]);
}

/// No store holds an exact number or an `Array`, so whatever a log has there says nothing of the app. An error does.
#[test]
fn a_reply_that_no_store_holds_is_not_said_to_differ() {
    let program = "rule half() -> Decimal = 0.5;\nrule two() -> Option[Array[Int, 2]] = Some([1, 2]);";
    let (_dir, project, loaded) = loaded(program);
    let log = "{\"rule\":\"m.half\",\"args\":{},\"ok\":\"0.5\"}\n{\"rule\":\"m.two\",\"args\":{},\"ok\":[1,2]}\n";
    let gave = retrace(&project, &loaded, log, Config::default()).unwrap();
    assert_eq!(gave, Retraced { calls: 2, made: 2, ..Retraced::default() });
    let failed = "{\"rule\":\"m.two\",\"args\":{},\"fails\":\"Gone\"}\n";
    assert_eq!(retrace(&project, &loaded, failed, Config::default()).unwrap().differs.len(), 1);
}
