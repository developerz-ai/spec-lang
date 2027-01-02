import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { ROOT } from "../lib/files.ts";
import { isOf, OLDEST } from "./oldest.ts";

test("the versions that are tried are those that doctor names", () => {
  const read = (path: string) => readFileSync(join(ROOT, "src/crates", path), "utf8");
  const rust = /LEAST: \[u32; 2\] = (\[[\d, ]+\])/.exec(read("emit-rust/src/lib.rs"))?.[1] ?? "";
  const doctor = read("verbs/src/doctor.rs").replaceAll("spec_lang_emit_rust::LEAST", rust);
  for (const [lang, { tools }] of Object.entries(OLDEST)) {
    for (const { tool, word, version } of tools.filter((t) => !t.between)) {
      const least = new RegExp(`name: "${RegExp.escape(tool)}",[^}]*?\\("${word}", &\\[([\\d, ]+)\\]\\)`).exec(doctor)?.[1];
      expect([lang, tool, word, least]).toEqual([lang, tool, word, expect.stringMatching(/^\d+(, \d+)*$/)]);
      const named = least?.split(", ") ?? [];
      expect(`${lang} ${version.split(".").slice(0, named.length).join(".")}`).toBe(`${lang} ${named.join(".")}`);
    }
  }
});

test("a tool of another version is not taken for the oldest", () => {
  expect(["cargo 1.89.0 (c24e10642 2025-06-23)", "1.89.0"].every((said) => isOf("1.89.0", said))).toBe(true);
  expect(isOf("13", "g++-13 (Ubuntu 13.3.0-6ubuntu2~24.04) 13.3.0")).toBe(true);
  expect(isOf("19", "Ubuntu clang version 19.1.1 (1ubuntu1~24.04.2)")).toBe(true);
  expect(["cargo 1.90.0", "g++ 1", "", "1.8.9"].some((said) => isOf("1.89.0", said))).toBe(false);
});
