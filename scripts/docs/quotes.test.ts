import { describe, expect, it } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { matching } from "../gate/inputs.ts";
import { LEGS } from "../gate/legs.ts";
import { markdownFiles, ROOT, treeFiles } from "../lib/files.ts";
import { quoted, renew, type Source } from "./quotes.ts";

const FILE = ["module A", "  # rule done", "  def done", "    nil", "  end", "end", ""].join("\n");
const from: Source = { run: (command) => `said by ${command}\nok in 0.31s\n`, read: () => FILE };
const fence = (language: string, ...lines: string[]) => ["```", language, "\n", ...lines.map((l) => `${l}\n`), "```"].join("");
const quote = '<!-- quote a.rb "# rule done" "end" -->\n';

describe("a quoted command", () => {
  const page = fence("console", "$ spec-lang test a", "said by spec-lang test a", "ok in 0.02s", "$ spec-lang ask", "old");

  it("is followed by what it prints now", () => {
    const { text, stale } = renew(`Text.\n${page}\nText.\n`, from);
    expect(stale).toEqual([{ line: 2, what: "$ spec-lang test a" }]);
    expect(text).toContain("$ spec-lang ask\nsaid by spec-lang ask\nok in 0.31s\n```\nText.\n");
    expect(renew(text, from)).toEqual({ text, stale: [] });
  });

  it("may take another time", () => {
    const timed = fence("console", "$ spec-lang test a", "said by spec-lang test a", "ok in 0.02s");
    expect(renew(timed, from)).toEqual({ text: timed, stale: [] });
  });

  it("is one of the tool", () => {
    expect(() => renew(fence("console", "$ rm -r x"), from)).toThrow("a console fence begins with");
    expect(() => renew(fence("console", "text"), from)).toThrow("a console fence begins with");
  });
});

describe("a quoted piece of a file", () => {
  it("goes from its first line to the last at the same indentation, without that", () => {
    const { text, stale } = renew(`${quote}${fence("ruby", "old")}\n`, from);
    expect(stale).toEqual([{ line: 2, what: "a.rb" }]);
    expect(text).toBe(`${quote}${fence("ruby", "# rule done", "def done", "  nil", "end")}\n`);
  });

  it("must be there", () => {
    const missing = (page: string) => () => renew(`${page}${fence("ruby", "old")}`, from);
    expect(missing('<!-- quote a.rb "# rule gone" "end" -->\n')).toThrow('a.rb has no line with "# rule gone"');
    expect(missing('<!-- quote a.rb "# rule done" "fi" -->\n')).toThrow('no line is "fi"');
  });

  it("and any other fence is left alone", () => {
    const page = `${fence("ruby", "x")}\n${fence("", "y")}\n`;
    expect(renew(page, from)).toEqual({ text: page, stale: [] });
  });
});

it("the gate asks every page that quotes, again when a quoted file changes", () => {
  const leg = LEGS.find((l) => l.name === "quotes");
  const inputs = new Set(matching(leg?.inputs ?? [], treeFiles()));
  const read = (file: string) => readFileSync(join(ROOT, file), "utf8");
  for (const page of markdownFiles().filter((f) => /^```console|^<!-- quote /m.test(read(f)))) {
    expect(leg?.run.join(" ")).toContain(` ${page}`);
    expect([page, ...quoted(read(page))].filter((f) => !inputs.has(f))).toEqual([]);
  }
});
