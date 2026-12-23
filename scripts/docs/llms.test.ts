import { expect, it } from "bun:test";
import { sized } from "./llms.ts";

const size = (file: string) => ({ "a.md": 12_400, "b.md": 300 })[file];

it("a size may be off by a quarter, or by 1 kB, and is renewed when it is not", () => {
  const near = "# x\n\n- [A](a.md): a page (10 kB)\n- [B](b.md): small (1 kB)\n";
  expect(sized(near, size)).toEqual({ text: near, wrong: [] });
  const { text, wrong } = sized("- [A](a.md): a page (2) (3 kB)", size);
  expect(text).toBe("- [A](a.md): a page (2) (12 kB)");
  expect(wrong).toEqual(["1: a.md has 12 kB, not 3"]);
});

it("a page must be there, also when the address is a whole one, and each link has the one form", () => {
  const raw = "https://raw.githubusercontent.com/developerz-ai/spec-lang/main/";
  expect(sized(`- [A](${raw}a.md): a page (12 kB)`, size).wrong).toEqual([]);
  expect(sized("- [C](c.md): gone (1 kB)", size).wrong).toEqual(["1: no file c.md"]);
  expect(sized("- [A](a.md) a page", size).wrong).toEqual(["1: no line of the form - [name](file): what it is (n kB)"]);
});
