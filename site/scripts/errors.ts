// A page for every diagnostic code, as Markdown: what codes.md says of it, programs of src/golden that get it with what
// the interpreter says there, and the lesson `spec-lang explain` gives.

import { basename, dirname } from "node:path";
import type { Source } from "../../play/src/engine/protocol.ts";
import { treeFiles } from "../../scripts/lib/files.ts";
import { MESSAGES } from "./address.ts";
import { read } from "./book.ts";
import { diagnosticsOf, type Judge } from "./judge.ts";
import { withoutMarks } from "./markdown.ts";

/** `means` is what people mostly meet it by, `also` what gets it besides. */
export type Code = { code: string; stage: string; means: string; also: string[]; enforces: string };

/** So many programs for a code: the case of what people mostly do, then the shortest ones. */
const PROGRAMS = 3;
const USUAL = "usual";

const IDEA = "../../../docs/idea";
const CARD = `${IDEA}/01-language-card.md`;

/** The rows of codes.md, with the heading they are under. What is under Reserved nobody gets yet. */
export function codesOf(text: string): Code[] {
  return text.split(/^## /m).flatMap((part) => {
    const stage = part.slice(0, part.indexOf("\n")).replace(/ \(.*\)$/, "");
    if (stage === "Reserved") return [];
    const rows = part.matchAll(/^\| `([A-Z]-[A-Z-]+)` \| (.*) \| (.*) \|$/gm);
    return [...rows].map(([, code = "", all = "", enforces = ""]) => {
      const [means = "", ...also] = all.split("<br>");
      return { code, stage, means, also, enforces };
    });
  });
}

/** `30` and `34-hygiene.md` in a row of codes.md, and the words "card" and "07", as links to what they name. */
export function linked(text: string, files: string[]): string {
  const idea = (start: string) => files.find((f) => f.startsWith(`docs/idea/${start}`));
  const to = (file: string | undefined, says: string) => (file ? `[${says}](../../../${file})` : says);
  return text
    .replace(/`(\d\d)(-[a-z-]+\.md)?`/g, (says, no: string) => to(idea(no), says))
    .replace(/`((?:docs|src)\/[\w./-]+\.md)`/g, (says, file: string) => to(files.includes(file) ? file : undefined, says))
    .replace(/^(\d\d) /, (_, no: string) => `${to(idea(no), no)} `)
    .replace(/^card\b/, `[card](${CARD})`);
}

/** The list of all codes, each with a link to its page. */
export const listOf = (text: string, codes: Code[], files: string[]): string =>
  codes.reduce((list, { code, means, enforces }) => {
    const row = new RegExp(`^\\| \`${code}\` \\| .* \\| .* \\|$`, "m");
    return list.replace(row, () => `| [\`${code}\`](${code}.md) | ${means} | ${linked(enforces, files)} |`);
  }, text);

type Case = { name: string; files: Source[]; marked: string };

/** The programs of a code that `spec-lang test` alone answers with it. */
async function cases(code: string, files: string[]): Promise<Case[]> {
  const folder = `src/golden/${code}/`;
  const own = files.filter((f) => f.startsWith(folder));
  const found = own.filter((f) => /^[^/]+\/main\.slg$/.test(f.slice(folder.length)));
  const plain = found.filter((f) => !own.some((o) => ["edit.json", "prove"].some((other) => o === `${dirname(f)}/${other}`)));
  return Promise.all(
    plain.map(async (main) => {
      const beside = own.filter((f) => dirname(f) === dirname(main) && f.endsWith(".slg") && f !== main);
      const text = async (f: string) => ({ path: basename(f), text: withoutMarks(await read(f)) });
      return { name: basename(dirname(main)), files: await Promise.all([main, ...beside].map(text)), marked: await read(main) };
    }),
  );
}

/** One line of what the interpreter said. */
const flat = (text: string): string => text.replace(/\s+/g, " ").trim();

/** The program with what it got behind each line that got something; null when it did not get its code here. */
async function answered({ files, marked }: Case, code: string, judge: Judge): Promise<string | null> {
  const said = diagnosticsOf(await judge.judge(files)).filter((d) => d.code === code);
  if (said.length === 0 || !marked.includes(`//~ ${code}`)) return null;
  const text = files[0]?.text ?? "";
  const behind = new Map<number, string>();
  for (const d of said) {
    if (d.place?.file !== files[0]?.path) return null;
    const line = text.slice(0, d.place?.from).split("\n").length - 1;
    const fix = d.fixes.find((f) => f.edits.length > 0);
    behind.set(line, flat(`${d.message.replaceAll("`", "")}${fix ? `. Fix: ${fix.does.replaceAll("`", "")}` : ""}`));
  }
  const lines = text.trimEnd().split("\n");
  return lines.map((line, i) => (behind.has(i) ? `${line} //~ ${behind.get(i)}` : line)).join("\n");
}

/** The section of lessons.md for a code: the line of the card, what it does not say, and one correct form. */
function lesson(lessons: string, code: string): { card: string; besides: string[]; form: string } | null {
  const section = lessons.split("\n## ").find((s, i) => i > 0 && s.slice(0, s.indexOf("\n")).includes(`\`${code}\``));
  const card = section?.match(/^> (.*)$/m)?.[1];
  const form = section?.match(/^```slg\n([\s\S]*?)^```$/m)?.[1];
  const besides = section?.split("```slg\n")[0]?.match(/^- .*$/gm) ?? [];
  return card && form ? { card, besides, form } : null;
}

const KINDS: Record<string, string> = {
  E: "An error",
  F: "A failure: a check of yours came out false",
  W: "A warning, and an error under `--deny warnings`",
  B: "Blocked: counted apart, and the run stays green",
};

/** The Markdown of one code's page. */
export async function pageOf(
  { code, stage, means, also, enforces }: Code,
  lessons: string,
  files: string[],
  judge: Judge,
): Promise<string> {
  const shown: string[] = [];
  const size = (c: Case) => (c.name === USUAL ? 0 : c.marked.length);
  const all = (await cases(code, files)).sort((a, b) => size(a) - size(b));
  for (const one of all) {
    if (shown.length === PROGRAMS) break;
    const program = await answered(one, code, judge);
    if (program) shown.push(`### ${one.name.replaceAll("-", " ")}\n\n\`\`\`slg\n${program}\n\`\`\``);
  }
  const taught = lesson(lessons, code);
  const golden = files.some((f) => f.startsWith(`src/golden/${code}/`));
  return [
    `# ${code}`,
    `${means.charAt(0).toUpperCase()}${means.slice(1)}.`.replace(/\.\.$/, "."),
    `| | |\n|---|---|\n| What it is | ${KINDS[code.charAt(0)] ?? ""} |\n| Stage | ${stage} |\n| Enforces | ${linked(enforces, files)} |\n| In a terminal | \`spec-lang explain ${code}\` |`,
    ...(shown.length > 0 ? ["## Programs that get it", ...shown] : []),
    ...(taught ? [`## What the card says\n\n> ${taught.card}`] : []),
    ...(taught && taught.besides.length > 0 ? [taught.besides.join("\n")] : []),
    ...(taught ? [`A form that is right:\n\n\`\`\`slg\n${taught.form}\`\`\``] : []),
    ...(also.length > 0 ? [`## What gets it too\n\n${also.map((part) => `- ${part}`).join("\n")}`] : []),
    ...(golden ? [`Every program that must get it: [\`src/golden/${code}\`](../../golden/${code}).`] : []),
    `[All messages](codes.md)`,
  ].join("\n\n");
}

/** The file a code's page would come from. */
export const fileOfCode = (code: string): string => `${MESSAGES}/${code}.md`;

export const codes = async (): Promise<{ list: string; lessons: string; files: string[] }> => ({
  list: await read(`${MESSAGES}/codes.md`),
  lessons: await read(`${MESSAGES}/lessons.md`),
  files: treeFiles(),
});
