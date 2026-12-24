import { describe, expect, test } from "bun:test";
import { type Entry, search } from "../src/index.ts";

const ENTRIES: Entry[] = [
  [
    "docs/a",
    "Guards",
    [
      ["guards", "Guards", "A guard is asked before the rule."],
      ["order", "Their order", "The first that refuses says why."],
    ],
  ],
  ["docs/b", "Laws", [["laws", "Laws", "A law holds in every run. A rule may have a guard."]]],
  ["errors/E-OPEN", "E-OPEN", [["e-open", "E-OPEN", "two behaviours remain"]]],
];
const found = (query: string) => search(ENTRIES, query).map((f) => f.address);

describe("the search", () => {
  test("puts a word of the title before a word of the text", () => {
    expect(found("guard")).toEqual(["docs/a", "docs/b"]);
  });

  test("wants every word, in any order and case", () => {
    expect(found("RUN law")).toEqual(["docs/b"]);
    expect(found("law nothing")).toEqual([]);
    expect(found("  ")).toEqual([]);
  });

  test("leads to the section that has it", () => {
    expect(found("refuses")).toEqual(["docs/a#order"]);
    expect(search(ENTRIES, "refuses")[0]).toMatchObject({
      page: "Guards",
      heading: "Their order",
      around: "The first that refuses says why.",
    });
  });

  test("finds a code by its name", () => {
    expect(found("e-open")).toEqual(["errors/E-OPEN"]);
  });
});
