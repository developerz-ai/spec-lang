//! The printer on real programs: what it writes is stable, parses as Ruby without a warning, and an app gets
//! its libraries' runtimes. The corpus judge (`src/bin/corpus`) says the printed checks agree with the engine.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_emit_ruby::PRINTER;
use spec_lang_ir::LibPath;
use spec_lang_lir::eval::Config;
use spec_lang_lir::{Lir, OutFile, Printer, TestsMode};
use spec_lang_wire::Scratch;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// Small programs, one for each thing the corpus does not show.
fn programs() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/programs")
}

fn lower(project: &Path) -> Lir {
    let prog = spec_lang_ir::load_project(project).unwrap_or_else(|f| panic!("{}", f.render()));
    let program = spec_lang_check::check(prog).unwrap_or_else(|f| panic!("{project:?} does not check: {:?}", f.errors));
    spec_lang_lir::lower(&program).unwrap_or_else(|ds| panic!("{project:?} does not lower: {ds:?}"))
}

fn write(dir: &Path, files: &[OutFile]) {
    for f in files {
        let path = dir.join(&f.path);
        std::fs::create_dir_all(path.parent().expect("a file has a folder")).expect("mkdir");
        std::fs::write(&path, &f.bytes).expect("write");
        #[cfg(unix)]
        if f.executable {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        }
    }
}

fn scratch(name: &str) -> Scratch {
    Scratch::new(&format!("ruby-{name}")).expect("a folder")
}

/// Whether `ruby` runs here; without it the tests that run Ruby say so and stop.
fn ruby() -> bool {
    let found = Command::new("ruby").arg("--version").output().is_ok_and(|o| o.status.success());
    if !found {
        eprintln!("ruby is not installed: the printed files were not run");
    }
    found
}

fn path<'a>(files: &'a [OutFile], path: &str) -> &'a OutFile {
    files.iter().find(|f| f.path == path).unwrap_or_else(|| panic!("no file {path}"))
}

#[test]
fn the_same_program_prints_the_same_bytes() {
    let project = repo().join("pocs/todo-app/src");
    let (one, two) = (
        PRINTER.tests(&lower(&project), &TestsMode::default()).expect("prints"),
        PRINTER.tests(&lower(&project), &TestsMode::default()).expect("prints"),
    );
    assert_eq!(one, two);
    let mut paths: Vec<&str> = one.iter().map(|f| f.path.as_str()).collect();
    let all = paths.len();
    paths.sort_unstable();
    paths.dedup();
    assert_eq!(paths.len(), all, "a path is written twice");
}

#[test]
fn every_file_names_its_source_and_no_path_of_this_machine() {
    let files = PRINTER.app(&lower(&repo().join("pocs/todo-app/src")), "TodoRuby").expect("prints");
    let board = String::from_utf8(path(&files, "lib/todo/board.rb").bytes.clone()).expect("utf-8");
    assert!(board.contains("from module todo.board (todo/board.slg)"), "{board}");
    assert!(board.contains("# rule add (todo/board.slg:21)"), "{board}");
    let here = repo().canonicalize().expect("the checkout").to_string_lossy().into_owned();
    for f in &files {
        let text = String::from_utf8_lossy(&f.bytes);
        assert!(!text.contains(&here), "{} holds a path of this machine", f.path);
    }
}

#[test]
fn an_app_gets_its_libraries_runtimes_and_an_executable() {
    let files = PRINTER.app(&lower(&repo().join("pocs/todo-app/src")), "TodoRuby").expect("prints");
    assert!(path(&files, "exe/todo").executable);
    assert!(path(&files, "bin/test").executable);
    path(&files, "lib/libs/cli.rb");
    path(&files, "lib/libs/cli/store/codec.rb");
    path(&files, "test/libs/cli/store_test.rb");
    let glue = String::from_utf8(path(&files, "lib/app.rb").bytes.clone()).expect("utf-8");
    assert!(glue.contains("PROGRAM.apps.fetch(\"TodoRuby\")") && glue.contains("LIBRARIES = [Libs::Cli]"), "{glue}");
    assert!(files.iter().all(|f| !f.path.ends_with("runtime.conf") && !f.path.ends_with("README.md")));

    let game = PRINTER.app(&lower(&repo().join("pocs/platformer/src")), "SkyhopRuby").expect("prints");
    assert!(path(&game, "exe/skyhop").executable);
    let glue = String::from_utf8(path(&game, "lib/app.rb").bytes.clone()).expect("utf-8");
    assert!(glue.contains("LIBRARIES = [Libs::Game, Libs::Cli, Libs::Raylib]"), "{glue}");
    let gemfile = String::from_utf8(path(&game, "Gemfile").bytes.clone()).expect("utf-8");
    assert!(gemfile.contains("gem \"ffi\", \"1.17.4\""), "{gemfile}");
}

/// The library `cli` with one more file of a test, in a directory of the test `name`.
fn with_a_test(name: &str, path: &str) -> LibPath {
    fn copy(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).expect("a directory");
        for entry in std::fs::read_dir(from).expect("a directory").map(|e| e.expect("an entry")) {
            let into = to.join(entry.file_name());
            if entry.path().is_dir() {
                copy(&entry.path(), &into);
            } else {
                std::fs::copy(entry.path(), into).expect("a copy");
            }
        }
    }
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    drop(std::fs::remove_dir_all(&dir));
    let libs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libs/cli");
    copy(&libs, &dir.join("cli"));
    std::fs::write(dir.join("cli/real").join(path), "").expect("a file");
    LibPath { dirs: vec![dir], bundled: true, ..LibPath::default() }
}

/// The shell that runs `bin/check` takes the name of a test for one word, and runs nothing of it.
#[test]
fn a_test_of_a_runtime_may_be_called_anything() {
    let libs = with_a_test("any_name", "ruby/test/libs/cli/with $(a) space_test.rb");
    let prog = spec_lang_ir::load_project_with(&repo().join("pocs/todo-app/src"), &libs)
        .unwrap_or_else(|f| panic!("{}", f.render()));
    let program = spec_lang_check::check(prog).unwrap_or_else(|f| panic!("{:?}", f.errors));
    let lir = spec_lang_lir::lower(&program).unwrap_or_else(|ds| panic!("{ds:?}"));
    let files = PRINTER.app(&lir, "TodoRuby").expect("prints");
    let check = String::from_utf8(path(&files, "bin/check").bytes.clone()).expect("utf-8");
    assert!(check.contains("  test/libs/cli/store_test.rb"), "{check}");
    assert!(check.contains("  'test/libs/cli/with $(a) space_test.rb'"), "{check}");
}

/// The first state, a stored value and an argument are computed or asked where no rule runs yet.
#[test]
fn an_app_computes_before_it_has_a_world() {
    if !ruby() {
        return;
    }
    let dir = scratch("app");
    write(&dir, &PRINTER.app(&lower(&programs().join("app")), "Up").expect("prints"));
    let up = |steps: &str| {
        let mut run = Command::new(dir.join("exe/up"));
        let ran = run.args(["up", steps]).current_dir(&dir).output().expect("runs");
        let said = [ran.stdout, ran.stderr].map(|b| String::from_utf8_lossy(&b).into_owned());
        (said.concat(), ran.status.code())
    };
    assert_eq!(up("3"), ("8\n".into(), Some(0)));
    assert_eq!(up("4"), ("12\n".into(), Some(0)));
    assert_eq!(up("101"), ("error: <steps>: not a Small, such as 7\n".into(), Some(2)));
}

#[test]
fn an_app_that_is_not_there_is_refused() {
    let lir = lower(&repo().join("pocs/todo-app/src"));
    let errors = PRINTER.app(&lir, "NoSuchApp").expect_err("no such app");
    assert_eq!(errors[0].code, "E-UNSUPPORTED");
}

#[test]
fn every_printed_file_compiles_without_a_warning() {
    if !ruby() {
        return;
    }
    for (name, files) in [
        ("todo", PRINTER.app(&lower(&repo().join("pocs/todo-app/src")), "TodoRuby").expect("prints")),
        ("skyhop", PRINTER.app(&lower(&repo().join("pocs/platformer/src")), "SkyhopRuby").expect("prints")),
        (
            "loops",
            PRINTER
                .tests(&lower(&repo().join("src/corpus/f19-loops-var-return")), &TestsMode::default())
                .expect("prints"),
        ),
    ] {
        let dir = scratch(name);
        write(&dir, &files);
        let ruby_files: Vec<PathBuf> = files
            .iter()
            .filter(|f| f.path.ends_with(".rb") || f.path.starts_with("exe/") || f.path == "bin/test")
            .map(|f| dir.join(&f.path))
            .collect();
        let compiles = "ARGV.each { |file| RubyVM::InstructionSequence.compile_file(file) }";
        let out = Command::new("ruby").args(["-w", "-e", compiles]).args(&ruby_files).output().expect("ruby runs");
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success() && said.is_empty(), "{name}: {said}");
    }
}

/// The project printed for `project`, in a scratch directory.
fn printed(name: &str, project: &Path) -> Scratch {
    let dir = scratch(name);
    write(&dir, &PRINTER.tests(&lower(project), &TestsMode::default()).expect("prints"));
    dir
}

/// What `bin/test` prints, a line per check, and its exit code.
fn run(dir: &Path, options: &[&str]) -> (Vec<String>, Option<i32>) {
    let out = Command::new("ruby").arg("-w").arg(dir.join("bin/test")).args(options).output().expect("bin/test runs");
    let warnings = String::from_utf8_lossy(&out.stderr);
    assert!(!warnings.contains("warning"), "{warnings}");
    (String::from_utf8_lossy(&out.stdout).lines().map(String::from).collect(), out.status.code())
}

/// The text of a field of a check's line.
fn field<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let (_, rest) = line.split_once(&format!("\"{name}\": \""))?;
    rest.split_once('"').map(|(text, _)| text)
}

/// Every check of `tests/programs/<name>` ends in Ruby as it does in the LIR's evaluator.
fn agrees(name: &str) {
    if !ruby() {
        return;
    }
    let project = programs().join(name);
    let all = spec_lang_lir::eval::run_all(&lower(&project), Config::default());
    let green = all.iter().all(|c| c.diag.as_ref().is_none_or(|d| d.code == "B-FOREIGN"));
    let expected: Vec<(String, &str)> = all.into_iter().map(|c| (c.name, c.status.as_str())).collect();
    let dir = printed(name, &project);
    let (lines, code) = run(&dir, &["--jobs", "2"]);
    assert_eq!(code, Some(i32::from(!green)), "{lines:#?}");
    let got: Vec<(String, &str)> = lines
        .iter()
        .map(|l| (field(l, "check").expect("a name").to_string(), field(l, "status").expect("a status")))
        .collect();
    assert_eq!(got, expected, "{lines:#?}");
}

#[test]
fn a_row_on_a_test_is_a_run_of_it() {
    agrees("rows");
}

/// Work that is left is as red as a mistake, though the check is only blocked.
#[test]
fn a_hole_ends_with_one() {
    agrees("hole");
}

#[test]
fn a_parameter_left_out_is_checked_by_its_own_type() {
    agrees("left-out");
}

/// The evaluator fails two of them before their first step, `E-WORLD` and for want of a row, and so does Ruby.
#[test]
fn a_given_world_that_cannot_be_is_a_failure() {
    agrees("two-worlds");
}

/// A `@post` behind an early return, an `old(..)` that fails before the body, and a drawn rule that breaks its own `@pre`
/// in a call of its body: each says which contract it was.
#[test]
fn a_contract_that_does_not_hold_stops_the_check() {
    if !ruby() {
        return;
    }
    agrees("contracts");
    let dir = printed("contract-codes", &programs().join("contracts"));
    let (lines, _) = run(&dir, &["--jobs", "1"]);
    let codes: Vec<Option<&str>> =
        lines.iter().map(|l| field(l, "why").and_then(|why| why.split_once(':')).map(|(code, _)| code)).collect();
    assert_eq!(codes, [None, Some("E-CLAIM-POST"), None, Some("E-CLAIM-PRE")], "{lines:#?}");
}

/// No pretend, several of which a test names none, and one without an arm: each stops the check, and says so by its code.
#[test]
fn a_handler_nobody_answers_for_stops_the_check() {
    if !ruby() {
        return;
    }
    let dir = printed("who-answers", &repo().join("src/corpus/vocab-who-answers"));
    let (lines, _) = run(&dir, &["--jobs", "1"]);
    let code = |line: &String| field(line, "why").and_then(|why| why.split_once(':')).map(|(code, _)| code.to_string());
    let codes: Vec<Option<String>> = lines.iter().map(code).collect();
    let want = [Some("E-NAME-AMBIG"), Some("E-UNSUPPORTED"), None, Some("E-UNSUPPORTED"), None];
    assert_eq!(codes, want.map(|code| code.map(str::to_string)), "{lines:#?}");
}

#[test]
fn a_check_line_has_a_status_and_when_it_passes_a_digest() {
    if !ruby() {
        return;
    }
    let project = repo().join("src/corpus/f24-rule-atomic");
    let dir = printed("atomic", &project);
    let few = ["--runs", "10", "--traces", "10"];
    let (lines, code) = run(&dir, &[&["--jobs", "1"], &few[..]].concat());
    assert_eq!((lines.len(), code), (lower(&project).checks.len(), Some(0)));
    for line in &lines {
        assert_eq!((field(line, "status"), field(line, "digest").map(str::len)), (Some("pass"), Some(16)), "{line}");
    }

    let shard = |i: &str| run(&dir, &[&["--shard", i], &few[..]].concat()).0;
    let (even, odd) = (shard("0/2"), shard("1/2"));
    for (k, line) in lines.iter().enumerate() {
        assert_eq!((if k % 2 == 0 { &even } else { &odd }).get(k / 2), Some(line));
    }
    for wrong in ["2/2", "0/0", "1", "-1/2"] {
        assert_eq!(run(&dir, &["--shard", wrong]), (Vec::new(), Some(2)), "{wrong}");
    }
}

/// An item that comes between others is put there: the ones it does not pass are not looked at again.
#[test]
fn a_new_item_or_key_finds_its_place_in_a_few_looks() {
    if !ruby() {
        return;
    }
    let dir = printed("places", &repo().join("src/corpus/f24-rule-atomic"));
    let script = r##"
require "spec"
Row = Data.define(:name, :number)
looks = 0
Spec.singleton_class.prepend(Module.new { define_method(:compare) { |a, b| looks += 1; super(a, b) } })
items = (0...1000).map { |n| Row.new("r", n * 2) }
set, map = Spec::Sets.of(items), Spec::Maps.of(items.map { |item| [item, 0] })
most = [-1, 0, 1, 998, 999, 1997, 1998, 1999, 5000].flat_map do |number|
  item = Row.new("r", number)
  looks = 0
  more = Spec::Sets.add(set, item)
  of_set, looks = looks, 0
  wider = Spec::Maps.put(map, item, 1)
  numbers = [*(0...1000).map { |n| n * 2 }, number].uniq.sort
  right = more.map(&:number) == numbers && wider.keys.map(&:number) == numbers && wider.fetch(item) == 1
  abort "#{number} is not in its place" unless right && more.frozen? && wider.frozen?
  [of_set, looks]
end.max
abort "the old ones changed" unless set.size == 1000 && map.size == 1000
puts most <= 3 * 12 ? "few" : "#{most} looks"
"##;
    // Ruby reads the text of `-e` by the locale, which a bare container has not set.
    let mut ruby = Command::new("ruby");
    ruby.env("LC_ALL", "C.UTF-8").arg("-I").arg(dir.join("lib")).args(["-e", script]);
    let out = ruby.output().expect("ruby runs");
    assert_eq!(String::from_utf8_lossy(&out.stdout), "few\n", "{}", String::from_utf8_lossy(&out.stderr));
}

/// Ruby says nothing where a class has a method of a name that a class above it calls for something else: the world of an app
/// had a `start(time)`, and each start of a task by a listener came there. One that hides another takes the calls of that one.
#[test]
fn a_method_that_hides_another_takes_its_calls() {
    if !ruby() {
        return;
    }
    let lib = Path::new(env!("CARGO_MANIFEST_DIR")).join("prelude/lib");
    let script = r##"
require "spec"
require "spec/testing"
require "spec/app_world"
ours = ->(m) { m.name.to_s.start_with?("Spec::") }
takes = ->(m) { m.parameters.map(&:first) }
hiding = ObjectSpace.each_object(Class).select(&ours).flat_map do |c|
  above = c.ancestors.drop(1).select(&ours)
  (c.instance_methods(false) + c.private_instance_methods(false) - [:initialize]).filter_map do |name|
    up = above.find { |m| m.method_defined?(name, false) || m.private_method_defined?(name, false) }
    [c.instance_method(name), up.instance_method(name)] if up
  end
end
abort "it looks at nothing" unless hiding.any? { |own, up| own.name == :perform && up.owner == Spec::Testing::Scheduler }
hiding.reject { |own, up| takes[own] == takes[up] }.each { |own, up| puts "#{own.inspect} hides #{up.inspect}" }
"##;
    let out = Command::new("ruby").env("LC_ALL", "C.UTF-8").arg("-I").arg(lib).args(["-e", script]).output();
    let out = out.expect("ruby runs");
    assert_eq!((String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)), ("".into(), "".into()));
    assert!(out.status.success());
}

/// Whatever was added or taken out before, a Set and a Map say what a table that is sorted each time says, and what they
/// were made from stays as it was: also a large Map, whose copies share a table, and one that its owner changes in place.
#[test]
fn a_set_and_a_map_are_in_order_whatever_made_them() {
    if !ruby() {
        return;
    }
    let dir = printed("ordered", &repo().join("src/corpus/f24-rule-atomic"));
    let script = r##"
require "spec"
Row = Data.define(:number)
random = Random.new(1)
same = lambda do |set, map, table|
  rows = table.keys.sort_by(&:number)
  fresh = [Spec::Sets.of(rows.shuffle(random: random)), Spec::Maps.of(table.to_a.shuffle(random: random))]
  [set.to_a == rows, set.each.to_a == rows, set.size == rows.size, set.empty? == rows.empty?,
   map.keys == rows, map.values == table.values_at(*rows), map.to_a == rows.map { |row| [row, table[row]] },
   map.size == rows.size, rows.all? { |row| set.include?(row) && map.key?(row) && map.fetch(row) == table[row] },
   (0...400).all? { |n| map.fetch(Row.new(n), nil) == table[Row.new(n)] && map.key?(Row.new(n)) == table.key?(Row.new(n)) },
   [set, map] == fresh, [set, map].eql?(fresh), [set, map].hash == fresh.hash,
   Spec.compare(set, fresh[0]).zero?, Spec.compare(map, fresh[1]).zero?].all?
end
made = []
frozen = true
40.times do
  set, map, table = Spec::Sets::EMPTY, Spec::Maps::EMPTY, {}
  60.times do |at|
    row = Row.new(random.rand(25))
    if random.rand(3).zero?
      set, map = random.rand(2).zero? ? set - [row] : set - Spec::Sets.of([row]), map.except(row)
      table = table.reject { |key, _| key == row }
    else
      set, map, table = Spec::Sets.add(set, row), Spec::Maps.put(map, row, at), table.merge(row => at)
    end
    made << [set, map, table]
  end
end
# Of many rows, so that writes stand beside a table; now and then somebody has the Map alone and changes it in place.
12.times do |round|
  set, map, table = Spec::Sets::EMPTY, Spec::Maps::EMPTY, {}
  900.times do |at|
    row = Row.new(random.rand([90, 400][round % 2]))
    table = table.dup
    if random.rand(150).zero?
      set, map = set.dup, map.dup
      random.rand(1..40).times do
        row = Row.new(random.rand(400))
        if random.rand(3).zero?
          set.delete(row)
          map.delete(row)
          table.delete(row)
        else
          set.insert(row)
          map[row] = table[row] = -at
        end
        # What is made from it now stays as it is when the owner goes on.
        more = Row.new(400 + at)
        made << [Spec::Sets.add(set, more), Spec::Maps.put(map, more, at), table.merge(more => at)] if random.rand(10).zero?
      end
    elsif random.rand(3).zero?
      set, map = set - [row], map.except(row)
      table.delete(row)
    else
      set, map = Spec::Sets.add(set, row), Spec::Maps.put(map, row, at)
      table[row] = at
      frozen &&= map.frozen?
    end
    made << [set, map, table.dup] if at % 30 == 0
  end
end
wrong = made.count { |one| !same.call(*one) }
wrong += 1 unless frozen && made.map { |_, map, _| map.size }.max > 250
one, two = made.last(2).map(&:first)
wrong += 1 unless Spec::Sets.union(one, two).to_a == (one.to_a | two.to_a).sort_by(&:number)
wrong += 1 if Spec::Sets::EMPTY == Spec::Maps::EMPTY
puts "#{wrong} wrong", made.size > 2_700
"##;
    let out = Command::new("ruby").arg("-I").arg(dir.join("lib")).args(["-e", script]).output().expect("ruby runs");
    assert_eq!(String::from_utf8_lossy(&out.stdout), "0 wrong\ntrue\n", "{}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn a_digest_is_fnv_1a_over_lines() {
    if !ruby() {
        return;
    }
    let dir = printed("digest", &repo().join("src/corpus/f24-rule-atomic"));
    // In ASCII: `-e` is read in the encoding of the system, and a bare container has none.
    let script = "require 'spec/testing'
        [[], ['true'], ['n = 2', 'fail Missing', 'board.next_no = 3'], [%(t = \"\\u00e9\\u{1F600}\")]].each do |lines|
          puts lines.each_with_object(Spec::Testing::Digest.new) { |line, digest| digest.line(line) }
        end";
    let out = Command::new("ruby").arg("-I").arg(dir.join("lib")).args(["-e", script]).output().expect("ruby runs");
    let said = String::from_utf8_lossy(&out.stdout);
    let expected = ["cbf29ce484222325", "8c178da7271cb65d", "ac781f2d3272f319", "c3246ce1a0f63f07"];
    assert_eq!(said.lines().collect::<Vec<_>>(), expected, "{}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn a_rule_names_every_state_a_call_of_it_writes() {
    let files = PRINTER.tests(&lower(&programs().join("writes")), &TestsMode::default()).expect("prints");
    let program = String::from_utf8(path(&files, "lib/program.rb").bytes.clone()).expect("utf-8");
    for (rule, writes) in [
        ("quiet", Some("writes: %w[writes.n]")),
        ("through", Some("writes: %w[writes.n]")),
        ("both", Some("writes: %w[writes.n writes.seen]")),
        ("look", None),
    ] {
        let name = format!("\"writes.{rule}\"");
        let mut entries = program.split("\n  p.").filter(|e| e.starts_with("rule(") && e.contains(&name));
        let entry = entries.next().unwrap_or_else(|| panic!("no {rule}: {program}"));
        assert_eq!(entry.contains("writes:"), writes.is_some(), "{entry}");
        assert!(writes.is_none_or(|w| entry.contains(w)), "{entry}");
    }
}

#[test]
fn a_projects_provenance_points_at_the_declarations() {
    let files = PRINTER.tests(&lower(&repo().join("pocs/todo-app/src")), &TestsMode::default()).expect("prints");
    let text = |p: &str| String::from_utf8(path(&files, p).bytes.clone()).expect("utf-8");
    let spans = text("provenance.json");
    let add = spans.lines().find(|l| l.contains("\"decl\":\"todo.board.add\"")).expect("a span of the rule");
    let number = |name: &str| -> usize {
        let (_, rest) = add.split_once(&format!("\"{name}\":")).expect("a line number");
        rest.split_once(',').expect("a comma").0.parse().expect("a number")
    };
    let board = text("lib/todo/board.rb");
    let lines: Vec<&str> = board.lines().collect();
    assert_eq!(lines[number("start") - 1].trim(), "# rule add (todo/board.slg:21)");
    assert_eq!(lines[number("end") - 1], "    end");
}
