import { expect, test } from "bun:test";
import { golden, parting } from "./same.ts";

test("a program of golden/ is a directory with a source, however deep that lies", () => {
  const files = [
    "src/golden/E-A/one/main.slg",
    "src/golden/E-A/one/more/b.slg",
    "src/golden/E-A/one/out.txt",
    "src/golden/README.md",
    "src/corpus/a/main.slg",
  ];
  expect(golden(files)).toEqual(["src/golden/E-A/one"]);
});

test("where two replies part is shown with what stands around it", () => {
  expect(parting("pass a\npass b", "pass a\nfail b")).toBe("  was  ..pass a\\npass b..\n  now  ..pass a\\nfail b..");
  expect(parting("ab", "abc")).toContain("abc");
});
