// llms.txt is what an agent reads first: every page it names is there, and as large as it says, more or less: an edit
// of a page must not make this file stale. Usage: bun scripts/docs/llms.ts [--write]
import { readFileSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { asked } from "../lib/asked.ts";
import { ROOT } from "../lib/files.ts";

/** `- [name](address): what it is (12 kB)`; an address that begins with SITE or with nothing is a file here. */
const LINE = /^(- \[[^\]]+\]\()([^)]+)(\): .*) \((\d+) kB\)$/;
const SITE = "https://raw.githubusercontent.com/developerz-ai/spec-lang/main/";
/** By how much of its size a page may grow or shrink before the number is renewed. */
const SLACK = 0.25;

/** The text with every size renewed that is off, and what is wrong with it; `size`: the bytes of a file, if it is there. */
export function sized(text: string, size: (file: string) => number | undefined): { text: string; wrong: string[] } {
  const wrong: string[] = [];
  const lines = text.split("\n").map((line, i) => {
    if (!line.startsWith("- [")) return line;
    const [, name, address = "", about, said] = LINE.exec(line) ?? [];
    const bytes = size(address.replace(SITE, ""));
    if (bytes === undefined) {
      wrong.push(`${i + 1}: ${address === "" ? "no line of the form - [name](file): what it is (n kB)" : `no file ${address}`}`);
      return line;
    }
    const kB = bytes / 1000;
    if (Math.abs(Number(said) - kB) <= Math.max(1, kB * SLACK)) return line;
    wrong.push(`${i + 1}: ${address} has ${Math.round(kB)} kB, not ${said}`);
    return `${name}${address}${about} (${Math.max(1, Math.round(kB))} kB)`;
  });
  return { text: lines.join("\n"), wrong };
}

if (import.meta.main) {
  const file = join(ROOT, "llms.txt");
  const size = (page: string) => statSync(join(ROOT, page), { throwIfNoEntry: false })?.size;
  let { text, wrong } = sized(readFileSync(file, "utf8"), size);
  if (process.argv.includes("--write") && wrong.length > 0) {
    writeFileSync(file, text);
    ({ wrong } = sized(text, size));
  }
  for (const w of wrong) console.error(`llms.txt:${w}`);
  if (wrong.length > 0) console.error("mend: bun scripts/docs/llms.ts --write");
  asked(text.split("\n").filter((line) => line.startsWith("- [")).length, "pages of llms.txt");
  console.log(`llms.txt: ${wrong.length} wrong lines`);
  process.exit(wrong.length > 0 ? 1 : 0);
}
