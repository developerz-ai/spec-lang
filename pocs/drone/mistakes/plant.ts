// Plants each mistake of mistakes/table.json in a copy of src/ and asks the checks it names: bun mistakes/plant.ts [name]...
// Prints what they answer, and fails when one of them does not notice. It takes minutes, so it is not in bin/check.
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

type Mistake = { name: string; about: string; file: string; from: string; to: string; checks: string[] };
type Reply = {
  result: { checks: { check: string; status: string }[] };
  diagnostics: { message: string; decl?: string; notes?: string[]; counterexample?: { test: string } }[];
};

const root = join(import.meta.dir, "..");
const table: Mistake[] = await Bun.file(join(root, "mistakes/table.json")).json();
const wanted = process.argv.slice(2);
const unknown = wanted.filter((name) => !table.some((m) => m.name === name));
if (unknown.length > 0)
  throw new Error(`no mistake ${unknown.join(", ")}: one of ${table.map((m) => m.name).join(", ")}`);
const slg = (await Bun.$`${join(root, "../../bin/toolchain")}`.text()).trim();

let unseen = 0;
for (const m of table.filter((m) => wanted.length === 0 || wanted.includes(m.name))) {
  const copy = mkdtempSync(join(tmpdir(), "drone-"));
  cpSync(join(root, "src"), join(copy, "src"), { recursive: true });
  const file = join(copy, "src", m.file);
  const parts = readFileSync(file, "utf8").split(m.from);
  if (parts.length !== 2) throw new Error(`${m.name}: its text stands ${parts.length - 1} times in ${m.file}`);
  writeFileSync(file, parts.join(m.to));

  console.log(`\n${m.name}: ${m.about}`);
  const reply: Reply = await Bun.$`${slg} test ${join(copy, "src")} ${m.checks} --json --no-cache`.nothrow().json();
  for (const check of m.checks) {
    // A table has a check for each row, `name (row) -> value`.
    const of = (name: string | undefined) => name === check || name?.startsWith(`${check} `) === true;
    const statuses = reply.result.checks.filter((c) => of(c.check)).map((c) => c.status);
    const seen = statuses.includes("fail");
    console.log(`  ${seen ? "seen by" : `NOT SEEN (${statuses.join(", ") || "was not run"}) by`} ${check}`);
    if (!seen) unseen += 1;
    for (const d of reply.diagnostics.filter((d) => of(d.decl))) {
      console.log((d.counterexample?.test ?? [d.message, ...(d.notes ?? [])].join("\n")).replace(/^/gm, "    "));
    }
  }
  rmSync(copy, { recursive: true });
}
process.exit(unseen === 0 ? 0 : 1);
