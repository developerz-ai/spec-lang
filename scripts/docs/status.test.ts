import { describe, expect, it } from "bun:test";
import { type Evidence, evidence, falseRows, problems, rows, STATUS } from "./status.ts";

const on: Evidence = {
  programs: new Set(["f01-records", "f02-sums", "pocs/todo-app"]),
  cases: new Set(["E-UNSUPPORTED/kind-task", "E-OPEN/division", "F-BLOCKED/hole"]),
  commands: new Set(["test"]),
};

const TASK = "| `task` | refused | E-UNSUPPORTED/kind-task |";
const page = (...lines: string[]) =>
  [
    "# The idea",
    "| a | b | c |",
    "## What runs",
    "Text.",
    "| Form | Runs | Shown by |",
    "|---|---|---|",
    ...lines,
    "## Next",
    "| x | y | z |",
  ].join("\n");
/** The problems of a page whose only fault can be `line`. */
const about = (line: string) => falseRows(page(TASK, line), on);

describe("the status table", () => {
  it("is the one under its heading; a group's title is no row", () => {
    expect(rows(page("| **Kinds** | | |", "| `A \\| B` | yes | f01-records, f02-sums |"))).toEqual([
      { form: "`A \\| B`", runs: "yes", shownBy: ["f01-records", "f02-sums"], line: 8 },
    ]);
  });

  it("true rows pass", () => {
    expect(
      falseRows(
        page(
          TASK,
          "| `type` | yes | f01-records, pocs/todo-app |",
          "| `/` | refused | E-OPEN/division |",
          "| `?x` | yes | F-BLOCKED/hole |",
        ),
        on,
      ),
    ).toEqual([]);
    expect(about("| `test` | yes | spec-lang test |")).toEqual([]);
    expect(about("| `land` | refused | spec-lang land |")).toEqual([]);
  });

  it("a form said to run needs a program that exists", () => {
    expect(about("| `flow` | yes | f99-flow |")).toEqual([
      `${STATUS}:8: \`flow\`: yes, but f99-flow is no program of src/corpus/ or pocs/, and no case of src/golden/`,
    ]);
    expect(about("| `flow` | yes | |")).toEqual([`${STATUS}:8: \`flow\`: nothing shows it`]);
  });

  it("a refusal shows no form that runs, and a program no refusal", () => {
    expect(about("| `/` | yes | E-OPEN/division |")).toHaveLength(1);
    expect(about("| `type` | refused | f01-records |")).toHaveLength(1);
    expect(about("| `?x` | refused | F-BLOCKED/hole |")).toHaveLength(1);
  });

  it("a form that is built makes its refused row false: the case is gone", () => {
    const built = { ...on, cases: new Set(["E-OPEN/division"]) };
    expect(falseRows(page(TASK), built)).toHaveLength(1);
  });

  it("one form has one row: what stands behind a semicolon says only who runs it", () => {
    const [ruby, ts] = ["| `@pre`, `old(..)`; Ruby alone | yes | f01-records |", "| `@pre`, `old(..)`; not Ruby | yes | f01-records |"];
    expect(falseRows(page(TASK, ruby, ts), on)).toEqual([`${STATUS}:9: \`@pre\`, \`old(..)\`: line 8 has a row for it already`]);
    const [use, other] = ["| `use a;`, a kind | yes | f01-records |", "| `use a;`, a note | yes | f02-sums |"];
    expect(falseRows(page(TASK, use, other), on)).toEqual([]);
  });

  it("a refused form without a row is missing", () => {
    expect(falseRows(page("| `type` | yes | f01-records |"), on)).toEqual([`${STATUS}: no row names src/golden/E-UNSUPPORTED/kind-task`]);
  });

  it("a verb runs when the command line has it", () => {
    expect(about("| `land` | yes | spec-lang land |")).toHaveLength(1);
    expect(about("| `test` | refused | spec-lang test |")).toHaveLength(1);
  });

  it("a third answer, or no table, is a problem", () => {
    expect(about("| `type` | partly | f01-records |")).toHaveLength(1);
    expect(falseRows("# The idea\n", on)).toHaveLength(1);
  });

  it("this repository's is true", () => {
    expect(evidence().commands).toContain("test");
    expect(problems()).toEqual([]);
  });
});
