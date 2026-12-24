//! Whose rows a value is made of, and what is said where one goes to somebody it is not of. Each edit that is offered is
//! made here, and leaves nothing to say.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

mod support;

use spec_lang_diag::{Diag, Edit};
use spec_lang_ir::Program;
use spec_lang_types::{infer_and_settle, tenants};
use support::program;

const TASKS: &str = "
@tenant(owner)
type Task(id: Id[Task], owner: Id[User], title: Text, due: Int = 0, done: Bool = false, parent: Option[Id[Task]] = none);
state tasks: Map[Id[Task], Task];
state last: Text = \"\";
state count: Int = 0;
const root: Id[User] = Id(1);
";

fn said(mut p: Program) -> (Program, Vec<Diag>) {
    let (typed, errors) = infer_and_settle(&mut p);
    assert!(errors.is_empty(), "{errors:?}");
    let said = tenants(&p, &typed);
    (p, said)
}

/// What is said of these declarations behind [`TASKS`]: the code, the text it stands at and the message.
fn of(decls: &str) -> Vec<String> {
    let (p, said) = said(program(&format!("{TASKS}{decls}")));
    said.iter().map(|d| format!("{} `{}`: {}", d.code, p.snippet(d.span.unwrap()), d.message)).collect()
}

fn fine(decls: &str) {
    assert_eq!(of(decls), [""; 0], "{decls}");
}

/// It says one thing at `at`, and nothing once the first edit it offers is made; what the edits put there.
fn mended(decls: &str, at: &str) -> Vec<String> {
    let source = format!("{TASKS}{decls}");
    let (p, found) = said(program(&source));
    let [d] = found.as_slice() else { panic!("{decls}: {found:?}") };
    assert_eq!(p.snippet(d.span.unwrap()), at, "{}", d.message);
    let edits = d.alternatives.first().unwrap_or_else(|| panic!("nothing is offered: {d:?}")).edits.clone();
    let mut text = source.clone();
    let mut sorted: Vec<&Edit> = edits.iter().collect();
    sorted.sort_by_key(|e| std::cmp::Reverse(e.span.lo));
    for e in sorted {
        text.replace_range(e.span.lo as usize..e.span.hi as usize, &e.text);
    }
    let (_, left) = said(program(&text));
    assert!(left.is_empty(), "{text}\n{left:?}");
    edits.into_iter().map(|e| e.text).collect()
}

/// It is refused, once, at `at`.
fn refused(decls: &str, at: &str) -> String {
    let found = of(decls);
    let [one] = found.as_slice() else { panic!("{decls}: {found:#?}") };
    assert!(one.contains(&format!("`{at}`: ")), "{one}");
    one.clone()
}

#[test]
fn a_query_that_forgets_the_filter_is_offered_it() {
    fine("fn mine(by: Id[User]) -> List[Task] = tasks.values.filter(it.owner == by and not it.done);");
    let open = "fn open(by: Id[User]) -> List[Task] = tasks.values.filter(not it.done).sort(it.due);";
    assert_eq!(mended(open, "tasks.values.filter(not it.done).sort(it.due)"), ["it.owner == by and "]);
    let loose = "fn some(by: Id[User]) -> List[Task] = tasks.values.filter(x => x.done or x.due > 3);";
    assert_eq!(mended(loose, "tasks.values.filter(x => x.done or x.due > 3)"), ["x.owner == by and (", ")"]);
    assert_eq!(mended("fn all(by: Id[User]) -> Int = tasks.size;", "tasks.size"), [".filter(it.owner == by)"]);
    assert_eq!(
        mended("fn all(by: Id[User]) -> Int = tasks.values.size;", "tasks.values.size"),
        [".filter(it.owner == by)"]
    );
    assert_eq!(
        mended("fn ids(by: Id[User]) -> List[Id[Task]] = tasks.keys;", "tasks.keys"),
        [".filter(tasks[it].owner == by)"]
    );
    assert_eq!(
        mended(
            "fn ids(by: Id[User]) -> List[Text] = tasks.entries.map(it.value.title);",
            "tasks.entries.map(it.value.title)"
        ),
        [".filter(it.value.owner == by)"]
    );
}

#[test]
fn a_row_by_its_key_is_asked_whose_it_is() {
    let title = "fn title(by: Id[User], id: Id[Task]) -> Text = tasks[id].title;";
    assert_eq!(mended(title, "tasks[id]"), ["@access(tasks[id].owner == by)\n"]);
    fine("@access(tasks[id].owner == by)\nfn title(by: Id[User], id: Id[Task]) -> Text = tasks[id].title;");
    fine(
        "@access(tasks[id].owner == by)\nrule done(by: Id[User], id: Id[Task]) -> Task = { tasks[id].done = true; return tasks[id]; }",
    );
    fine(
        "@guard(id in tasks and tasks[id].owner == by else Gone)\nrule done(by: Id[User], id: Id[Task]) = { tasks[id].done = true; }",
    );
    // Whoever asks is told whether it is there.
    let done = "rule done(by: Id[User], id: Id[Task]) = { tasks[id].done = true; }";
    assert_eq!(mended(done, "tasks[id].done"), ["@access(tasks[id].owner == by)\n"]);
    let done = "@access(true)\nrule done(by: Id[User], id: Id[Task]) = { tasks[id].done = true; }";
    assert_eq!(mended(done, "tasks[id].done"), ["tasks[id].owner == by"]);
}

#[test]
fn a_loop_and_a_branch_leave_the_rows_of_the_caller() {
    fine(
        "fn open(by: Id[User]) -> Int = {
  var n = 0;
  for t in tasks.values {
    if t.owner == by and not t.done { n = n + 1; }
  }
  return n;
}",
    );
    fine(
        "fn first(by: Id[User]) -> Text = { for t in tasks.values { if t.owner == by { return t.title; } } return \"\"; }",
    );
    let done =
        "fn first(by: Id[User]) -> Text = { for t in tasks.values { if t.done { return \"done\"; } } return \"\"; }";
    assert_eq!(mended(done, "\"done\""), [".filter(it.owner == by)"]);
    refused(
        "fn others(by: Id[User]) -> Int = { var n = 0; for t in tasks.values { if t.owner != by { n = n + 1; } } return n; }",
        "n",
    );
    refused("fn many(by: Id[User]) -> Text = { if tasks.size > 9 { return \"many\"; } return \"few\"; }", "\"many\"");
}

/// What a loop has changed in one round is there in the next.
#[test]
fn a_loop_is_read_until_nothing_new_comes() {
    refused(
        "fn late(by: Id[User]) -> Int = {
  var a = 0;
  var b = 0;
  for n in 1..=3 { b = a; a = tasks.size; }
  return b;
}",
        "b",
    );
}

#[test]
fn a_row_stands_under_its_id_as_long_as_every_write_keeps_it() {
    let settle =
        "rule settle(by: Id[User]) = { for t in tasks.values.filter(it.owner == by) { tasks[t.id].done = true; } }";
    fine(settle);
    fine(&format!(
        "{settle}\nrule add(id: Id[Task], who: Id[User]) = {{ tasks[id] = Task(id, owner: who, title: \"\"); }}"
    ));
    // The row of `t.id` may be another one now.
    let moved =
        "rule move_to(id: Id[Task], to: Id[Task], who: Id[User]) = { tasks[to] = Task(id, owner: who, title: \"\"); }";
    refused(&format!("{settle}\n{moved}"), "tasks[t.id].done");
    let renamed = "rule rename(id: Id[Task], to: Id[Task]) = { tasks[id].id = to; }";
    refused(&format!("{settle}\n{renamed}"), "tasks[t.id].done");
    fine("rule first(by: Id[User]) = { let t = tasks.values.filter(it.owner == by)[0]; tasks[t.id].done = true; }");
    fine("rule clear(by: Id[User]) = { for id in tasks.keys.filter(tasks[it].owner == by) { tasks.remove(id); } }");
}

#[test]
fn who_may_have_a_row_is_asked_again_when_it_was_written() {
    let base =
        "@access(tasks[id].owner == by)\nrule f(by: Id[User], id: Id[Task], to: Id[Task], who: Id[User]) -> Text = {";
    fine(&format!("{base} tasks[id].title = \"new\"; return tasks[id].title; }}"));
    fine(&format!("{base} tasks[id] = tasks[id].with(done: true); return tasks[id].title; }}"));
    // Another entry was put, and it may be this one.
    refused(&format!("{base} tasks[to] = Task(to, owner: who, title: \"\"); return tasks[id].title; }}"), "tasks[id]");
    refused(&format!("{base} tasks[id].owner = who; return \"\"; }}"), "who");
}

/// What fails for a row of the caller tells of others where it is come to only if none of theirs ended the search before.
#[test]
fn a_search_that_ends_early_and_can_fail_tells_what_it_ended_at() {
    let quiet = "fn look(by: Id[User]) -> Int = { let any = tasks.values.any(ASKS); return 0; }";
    fine(&quiet.replace("ASKS", "it.done or it.owner == by"));
    fine(&quiet.replace("ASKS", "it.owner == by and 9 mod it.due == 0"));
    let asks = "it.done or (it.owner == by and 9 mod it.due == 0)";
    refused(&quiet.replace("ASKS", asks), &format!("tasks.values.any({asks})"));
    fine(
        "fn look(by: Id[User]) -> Int = { let one = tasks.values.filter(it.owner == by).find(9 mod it.due == 0); return 0; }",
    );
}

/// A condition holds what it says where it was asked and came out so, and nowhere else.
#[test]
fn what_is_known_is_known_where_it_was_seen() {
    // There may be no such row, so nothing says that `id` is there.
    let none =
        "fn f(by: Id[User], id: Id[Task]) -> Text = match tasks.values.filter(x => id in tasks).find(it.owner == by) {
  Some(t) => t.title;
  none => { let there = tasks[id]; return \"\"; }
}";
    let one = of(none);
    assert!(one.len() == 1 && one[0].contains("`tasks[id]`"), "{one:#?}");
    // Whether it comes to the last comparison, which fails for a caller without a task, hangs on how many there are.
    let mine = "9 mod tasks.values.filter(it.owner == by).size";
    fine(&format!("fn f(by: Id[User]) -> Int = {{ let less = 3 < 4 < {mine}; return 0; }}"));
    refused(&format!("fn f(by: Id[User]) -> Int = {{ let less = 3 < tasks.size < {mine}; return 0; }}"), mine);
    fine(
        "fn f(by: Id[User]) -> Text = { let mine = tasks.values.find(it.owner == by) else fail Nothing; return mine.title; }",
    );
    fine(
        "fn f(by: Id[User], id: Id[Task]) -> Text = if tasks.get(id).is(Some(t)) and t.owner == by then t.title else \"\";",
    );
}

#[test]
fn what_a_call_gives_can_be_filtered_as_if_it_were_written_there() {
    let open = "fn open() -> List[Task] = tasks.values.filter(not it.done);\n";
    fine(&format!("{open}fn mine(by: Id[User]) -> List[Task] = open().filter(it.owner == by);"));
    assert_eq!(
        mended(&format!("{open}fn all(by: Id[User]) -> List[Task] = open();"), "open()"),
        [".filter(it.owner == by)"]
    );
    fine(
        "fn of(who: Id[User]) -> List[Task] = tasks.values.filter(it.owner == who);\nfn mine(by: Id[User]) -> List[Task] = of(by);",
    );
    refused(
        "fn of(who: Id[User]) -> List[Task] = tasks.values.filter(it.owner == who);\nfn mine(by: Id[User], other: Id[User]) -> List[Task] = of(other);",
        "of(other)",
    );
}

#[test]
fn what_a_call_puts_somewhere_is_asked_where_it_is_called() {
    let put =
        "rule put(id: Id[Task], text: Text) = { tasks[id].title = text; }\nrule keep(text: Text) = { last = text; }\n";
    fine(&format!("{put}rule words(by: Id[User]) = {{ keep(\"hello\"); }}"));
    refused(
        &format!(
            "{put}@access(tasks[id].owner == by)\nrule f(by: Id[User], id: Id[Task]) = {{ keep(tasks[id].title); }}"
        ),
        "keep(tasks[id].title)",
    );
    fine(&format!(
        "{put}@access(tasks[id].owner == by)\nrule f(by: Id[User], id: Id[Task]) = {{ put(id, text: tasks[id].title); }}"
    ));
    // That it is called tells too.
    refused(
        &format!(
            "{put}@access(tasks[id].owner == by)\nrule f(by: Id[User], id: Id[Task]) = {{ if tasks[id].done {{ keep(\"done\"); }} }}"
        ),
        "keep(\"done\")",
    );
}

#[test]
fn what_calls_itself_is_read_to_the_end() {
    fine(
        "fn depth(id: Id[Task], n: Int) -> Int = if n > 9 then n else depth(id, n: n + 1);\nfn f(by: Id[User], id: Id[Task]) -> Int = depth(id, n: 0);",
    );
    let up = "fn root_of(id: Id[Task], n: Int) -> Text = match tasks[id].parent { Some(p) => if n > 9 then \"\" else root_of(p, n: n + 1); none => tasks[id].title; }";
    let one = refused(
        &format!("{up}\n@access(tasks[id].owner == by)\nfn f(by: Id[User], id: Id[Task]) -> Text = root_of(id, n: 0);"),
        "root_of(id, n: 0)",
    );
    assert!(one.contains("rows of any `Task`"), "{one}");
}

#[test]
fn a_function_value_may_be_given_rows_of_anybody() {
    let twice = "fn on_each(made: Task -> Text) -> List[Text] = tasks.values.map(made);\n";
    refused(&format!("{twice}fn f(by: Id[User]) -> List[Text] = on_each(t => t.title);"), "on_each(t => t.title)");
}

/// Each call names a row one step further, and that has to end.
#[test]
fn rows_that_lead_to_rows_are_followed_a_few_steps_and_then_are_of_anybody() {
    let (p, said) = said(program(
        "@tenant(owner)
type Task(owner: Id[User], title: Text, up: Int);
state tasks: Map[Int, Task];
fn top(id: Int) -> Text = if tasks[id].up in tasks then top(tasks[id].up) else tasks[id].title;
fn even(id: Int, n: Int) -> Text = if n > 0 then odd(tasks[id].up, n: n - 1) else tasks[id].title;
fn odd(id: Int, n: Int) -> Text = if n > 0 then even(tasks[id].up, n: n - 1) else tasks[id].title;
@access(tasks[id].owner == by)
fn one(by: Id[User], id: Int) -> Text = top(id);
@access(tasks[id].owner == by)
fn two(by: Id[User], id: Int) -> Text = even(id, n: 3);
@access(tasks[id].owner == by)
fn up(by: Id[User], id: Int) -> Int = tasks[id].up;",
    ));
    let at: Vec<&str> = said.iter().map(|d| p.snippet(d.span.unwrap())).collect();
    assert_eq!(at, ["top(id)", "even(id, n: 3)"], "{said:?}");
}

/// The caller's own row says which organisation they are of, and a set those they are in.
#[test]
fn whose_rows_a_caller_may_have_is_said_by_a_field_or_a_set() {
    let of = |note: &str, rest: &str| {
        let text = format!(
            "type User(org: Id[Org]);\nstate users: Map[Id[User], User];\ntype In(who: Id[User], org: Id[Org]);\nstate ins: Set[In];
fn orgs_of(by: Id[User]) -> Set[Id[Org]] = ins.filter(it.who == by).map(it.org);
{note}\ntype Bill(org: Id[Org], total: Int);\nstate bills: Map[Int, Bill];\n{rest}"
        );
        let (p, said) = said(program(&text));
        said.iter().map(|d| (d.code, p.snippet(d.span.unwrap()).to_string())).collect::<Vec<_>>()
    };
    let none: Vec<(&str, String)> = Vec::new();
    let own =
        "@access(by in users)\nfn mine(by: Id[User]) -> List[Bill] = bills.values.filter(it.org == users[by].org);";
    let set = "fn mine(by: Id[User]) -> List[Bill] = bills.values.filter(it.org in orgs_of(by));";
    assert_eq!(of("@tenant(org)", own), none);
    assert_eq!(of("@tenant(org, of: orgs_of)", set), none);
    let whole = |s: &str| s.split(" = ").nth(1).unwrap().trim_end_matches(';').to_string();
    assert_eq!(of("@tenant(org)", set), [("E-LABEL-FLOW", whole(set))]);
    assert_eq!(of("@tenant(org, of: orgs_of)", own), [("E-LABEL-FLOW", whole(own))]);
    // A write elsewhere leaves the set as it was; one to what it is made of may let the caller in where they are not.
    let count = "return bills.values.filter(it.org in orgs_of(by)).size;";
    let pay = format!(
        "@access(bills[n].org in orgs_of(by))\nrule pay(by: Id[User], n: Int) -> Int = {{ bills[n].total = 0; {count} }}"
    );
    assert_eq!(of("@tenant(org, of: orgs_of)", &pay), none);
    let join = format!("rule join(by: Id[User], org: Id[Org]) -> Int = {{ ins.insert(In(by, org: org)); {count} }}");
    let counted = "bills.values.filter(it.org in orgs_of(by)).size".to_string();
    assert_eq!(of("@tenant(org, of: orgs_of)", &join), [("E-LABEL-FLOW", counted)]);
    // Whether anybody has a bill would show where the caller is nobody: then `users[by]` fails, but only if there is one.
    let unknown = "fn mine(by: Id[User]) -> List[Bill] = bills.values.filter(it.org == users[by].org);";
    assert_eq!(of("@tenant(org)", unknown), [("E-LABEL-FLOW", "users[by]".to_string())]);
}

/// The `@access` of a state asks a subject about each row, and what the subject looks at decides what is there.
#[test]
fn what_a_subject_of_a_state_looks_at_is_told_too() {
    let with = |subject: &str| {
        of(&format!(
            "{subject}\n@access(owner -> all, busy -> read)\nstate more: Map[Id[Task], Task];
@access(true)\nfn mine(by: Id[User]) -> List[Task] = more.values.filter(it.owner == by);"
        ))
    };
    assert_eq!(with("fn busy(by: Id[User]) -> Bool = by == root;"), [""; 0]);
    let said = with("fn busy(by: Id[User], t: Task) -> Bool = tasks.size > 3;");
    assert!(said.iter().any(|s| s.contains("by the reply")), "{said:?}");
}

#[test]
fn two_calls_of_what_asks_chance_are_two_values() {
    let who = "fn anybody(a: Id[User], b: Id[User]) -> Id[User] = if random.int(1..=2) == 1 then a else b;\n@tenant(owner)\ntype Copy(owner: Id[User], title: Text);\nstate copies: Map[Int, Copy];\n";
    refused(
        &format!(
            "{who}rule f(id: Id[Task], a: Id[User], b: Id[User]) = {{ if tasks[id].owner == anybody(a, b: b) {{ copies[1] = Copy(anybody(a, b: b), title: tasks[id].title); }} }}"
        ),
        "Copy(anybody(a, b: b), title: tasks[id].title)",
    );
}

/// Each line that keeps a row of others from the caller has to be there.
#[test]
fn an_ordinary_program_passes_and_not_without_a_line_that_keeps_others_from_the_caller() {
    let board = include_str!("tenants/board.slg");
    let wrong = |text: &str| said(program(text)).1.into_iter().map(|d| d.message).collect::<Vec<_>>();
    assert_eq!(wrong(board), [""; 0]);
    for (line, without) in [
        ("values.filter(it.org == users[by].org)", "values"),
        ("it.org == me.org and not it.archived", "not it.archived"),
        ("it.org == me.org and it.project == p.id", "it.project == p.id"),
        ("who in users and users[who].org == users[by].org", "who in users"),
        ("knows(by, id: id) and sees(by, id: issues[id].project)", "knows(by, id: id)"),
        ("@access(knows(by, id: id))\n@uses(issues[id].write)", "@access(by in users)\n@uses(issues[id].write)"),
        ("@access(admin(by) and sees(by, id: id))", "@access(admin(by))"),
        ("@access(sees(by, id: project))", "@access(by in users)"),
        ("id in projects and projects[id].org == users[by].org", "id in projects"),
    ] {
        assert_eq!(board.matches(line).count(), 1, "{line}");
        assert!(!wrong(&board.replace(line, without)).is_empty(), "nothing is said without `{line}`");
    }
    // This one keeps the caller from the rows of others, and nothing is said without it: `archive` would take away issues of
    // another organisation and tell of none. Who may change what is for `@access` to say (docs/decisions/018, Not claimed).
    let line = "it.project == id and it.org == projects[id].org";
    assert_eq!(board.matches(line).count(), 1, "{line}");
    assert_eq!(wrong(&board.replace(line, "it.project == id")), [""; 0]);
}
