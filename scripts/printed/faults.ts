// What is planted in a printed project, one at a time, and what its own gate has to say of it: a sentence that names the place.
// The app is that of src/corpus/app-store, the program without one src/corpus/f02-sums.

/** Text that stands once in a file and what stands there instead; without `to` the file is gone. */
export type Edit = { file: string; from: string | RegExp; to: string } | { file: string };

export type Fault = {
  name: string;
  edits: Edit[];
  says: string;
  /** `app`, asked by `bin/check`, or `program`, which has no gate but `bin/test`. */
  of: "app" | "program";
};

export type Language = { app: string; faults: Fault[] };

const FULL = "tests.a_full_room_lends_nothing";
const LAW = "shelf.loans.readers_have_room";
const gone = (check: string) => `printed, and not asked any more: ${check}`;
const app = (name: string, says: string, ...edits: Edit[]): Fault => ({ name, says, edits, of: "app" });
const program = (name: string, says: string, ...edits: Edit[]): Fault => ({ name, says, edits, of: "program" });

export const LANGUAGES: Record<string, Language> = {
  ts: {
    app: "ShelfBun",
    faults: [
      app("a rule counts by two", FULL, {
        file: "src/shelf/loans.ts",
        from: "rt.add(w.shelfLoansCount, 1n)",
        to: "rt.add(w.shelfLoansCount, 2n)",
      }),
      app("a test is taken out", gone(FULL), { file: "test/checks.ts", from: / {2}\{ name: "tests\.a_full.*\n/, to: "" }),
      app("a law is taken out", gone(LAW), { file: "test/checks.ts", from: / {2}\{ name: "shelf\.loans\.readers.*\n/, to: "" }),
      app("no check is left", gone(LAW), {
        file: "test/checks.ts",
        from: /(?<=export const checks: [^\n]* = \[)[\s\S]*?(?=\];\n)/,
        to: "",
      }),
      app("a runtime's tests are gone", "src/lib/cli/store/store.test.ts", { file: "src/lib/cli/store/store.test.ts" }),
      app("the app ends at once", "dist/book-shelf --help ends with 3", {
        file: "src/main.ts",
        from: "rt.start(app, program, [cli]);",
        to: "if (process.argv.length > 0) process.exit(3);\nrt.start(app, program, [cli]);",
      }),
      app("a name that nobody reads", "src/shelf/loans.ts:11", {
        file: "src/shelf/loans.ts",
        from: "    w.version = rt.add",
        to: "    const unread = 1;\n    w.version = rt.add",
      }),
      app("another layout", "src/shelf/loans.ts", {
        file: "src/shelf/loans.ts",
        from: "    w.version = rt.add",
        to: "      w.version  =  rt.add",
      }),
      app("a number of another type", "src/shelf/loans.ts(11,", {
        file: "src/shelf/loans.ts",
        from: "rt.add(w.version, 1n)",
        to: "rt.add(w.version, 1)",
      }),
      program("a rectangle is its sides added", "sums.area case[3]", { file: "src/sums.ts", from: "w2 * h", to: "w2 + h" }),
    ],
  },
  ruby: {
    app: "ShelfRuby",
    faults: [
      app("a rule counts by two", FULL, { file: "lib/shelf/loans.rb", from: "Spec.int(count + 1)", to: "Spec.int(count + 2)" }),
      app(
        "a test is taken out",
        gone(FULL),
        { file: "test/checks/tests.rb", from: / {4}SUITE\.test\("tests\.a_full.*\n/, to: "" },
        { file: "test/checks/tests.rb", from: / {4}SUITE\.scenario\("tests\.a_full.*\n/, to: "" },
      ),
      app("a law is taken out", gone(LAW), { file: "test/checks/shelf/loans.rb", from: / {4}SUITE\.law\(.*\n/, to: "" }),
      app("no check is left", gone(LAW), { file: "test/checks.rb", from: /require_relative "checks\/[\s\S]*/, to: "" }),
      app("a runtime's tests are gone", "test/libs/cli/store_test.rb", { file: "test/libs/cli/store_test.rb" }),
      app("a store is held by several at once", "test_a_held_lock_is_busy_when_the_wait_is_over", {
        file: "lib/libs/cli/store/lock.rb",
        from: "File::LOCK_EX",
        to: "File::LOCK_SH",
      }),
      app("the app ends at once", "exe/book-shelf --help ends with 3", {
        file: "exe/book-shelf",
        from: "exit App.run(ARGV)",
        to: "exit 3",
      }),
      app("a name that nobody reads", "lib/shelf/loans.rb:42", {
        file: "lib/shelf/loans.rb",
        from: "        self.last = Spec::Some.new(to)\n",
        to: "        unread = 1\n        self.last = Spec::Some.new(to)\n",
      }),
      program("a rectangle is its sides added", "sums.area case[3]", { file: "lib/sums.rb", from: "      w * h", to: "      w + h" }),
    ],
  },
  rust: {
    app: "ShelfRust",
    faults: [
      app("a rule counts by two", FULL, {
        file: "src/shelf/loans.rs",
        from: "add(m.world.shelf_loans_count, 1)",
        to: "add(m.world.shelf_loans_count, 2)",
      }),
      app("a test is taken out", gone(FULL), { file: "src/checks.rs", from: / {4}Check \{\n {8}name: "tests\.a_full[^}]*\},\n/, to: "" }),
      app("a store is held by several at once", "a_held_lock_is_contended_until_it_is_let_go", {
        file: "src/libs/cli/store/lock.rs",
        from: "Mode::Exclusive => file.try_lock(),",
        to: "Mode::Exclusive => file.try_lock_shared(),",
      }),
      app("the app ends at once", "target/release/book-shelf --help ends with 3", {
        file: "src/main.rs",
        from: "    program::libs::cli::main(&program::manifest::APP)",
        to: "    let _ = program::libs::cli::main(&program::manifest::APP);\n    std::process::ExitCode::from(3)",
      }),
      program("a rectangle is its sides added", "sums.area case[3]", { file: "src/sums.rs", from: "*w * *h", to: "*w + *h" }),
    ],
  },
  cpp: {
    app: "ShelfCpp",
    faults: [
      app("a rule counts by two", FULL, {
        file: "src/shelf/loans.cpp",
        from: "ctx.world.shelf_loans_count + 1_i",
        to: "ctx.world.shelf_loans_count + 2_i",
      }),
      app("a law is taken out", gone(LAW), { file: "tests/checks.cpp", from: "  suite.law(0);\n", to: "" }),
      app("a runtime's tests are gone", "lib/cli/tests/store_test.cpp", { file: "lib/cli/tests/store_test.cpp" }),
      app("a store is held by several at once", "a held lock is Contended after the wait", {
        file: "lib/cli/file.cpp",
        from: "(mode == LockMode::Exclusive ? LOCK_EX : LOCK_SH) | LOCK_NB",
        to: "(mode == LockMode::Exclusive ? LOCK_SH : LOCK_SH) | LOCK_NB",
      }),
      app("the app ends at once", "build/book-shelf --help ends with 3", {
        file: "src/main.cpp",
        from: "  return lib::cli::main(program::app(), argc, argv);",
        to: "  return lib::cli::main(program::app(), argc, argv) + 3;",
      }),
      app("a name that nobody reads", "src/shelf/loans.cpp:14", {
        file: "src/shelf/loans.cpp",
        from: "  ctx.assign(ctx.world.shelf_loans_count,",
        to: "  int unread = 1;\n  ctx.assign(ctx.world.shelf_loans_count,",
      }),
      app("another layout", "src/shelf/loans.cpp:13", {
        file: "src/shelf/loans.cpp",
        from: "  ctx.assign(ctx.world.shelf_loans_count,",
        to: "    ctx.assign(ctx.world.shelf_loans_count,",
      }),
      program("a rectangle is its sides added", "sums.area case[3]", { file: "src/sums.cpp", from: "return w * h;", to: "return w + h;" }),
    ],
  },
};

/** Whether these are languages of the table, each once: two runs of one would print into the same folder. */
export const areLanguages = (named: string[]): boolean =>
  named.length > 0 && new Set(named).size === named.length && named.every((lang) => Object.hasOwn(LANGUAGES, lang));

/** The faults of a language with these words in their names. */
export const named = (lang: string, only: string): Fault[] => LANGUAGES[lang]?.faults.filter((f) => f.name.includes(only)) ?? [];
