// The commands of README.md, typed as it stands: every command answers what is written there. Only the port, the numbers
// of ids and the times are others.
// Usage: bun scripts/readme.ts [backend]...

import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { asked } from "../../../scripts/lib/asked.ts";
import { chosen } from "./lib/shop.ts";

const HERE = join(import.meta.dir, "..");
/** The backend that README.md is written with. */
const WRITTEN = "bun";
const END = "\u001e";

interface Line {
  readonly command: string;
  readonly answer: string;
}

function lines(readme: string): readonly Line[] {
  const [, text] = /^```text\n([\s\S]*?)^```$/m.exec(readme) ?? [];
  if (text === undefined) throw new Error("README.md has no text to type");
  return text
    .split(/^\$ /m)
    .slice(1)
    .map((part) => {
      const end = part.indexOf("\n");
      return { command: part.slice(0, end), answer: part.slice(end + 1).trim() };
    });
}

/** An id by the order in which it was first said. */
function named(text: string): string {
  const names = new Map<string, string>();
  return text.replace(/\b[0-9]{19}\b/g, "<time>").replace(/\b[0-9]{6,10}\b/g, (id) => {
    const name = names.get(id) ?? `<id ${names.size}>`;
    names.set(id, name);
    return name;
  });
}

/** A port that nobody has now. */
function free(): number {
  const server = Bun.listen({ hostname: "127.0.0.1", port: 0, socket: { data: () => {} } });
  const { port } = server;
  server.stop(true);
  return port;
}

function answers(all: readonly Line[], backend: string): readonly string[] {
  const dir = mkdtempSync(join(tmpdir(), "readme-"));
  const port = free();
  const typed = (command: string): string => {
    const own = command
      .replaceAll(`bin/shop ${WRITTEN}`, `bin/shop ${backend}`)
      .replace(/ serve &$/, ` serve --port ${port} 2>${dir}/log &`)
      .replaceAll(":8080", `:${port}`);
    // Whoever types is slower than a server that starts.
    const wait = own.endsWith("&") ? `\nuntil curl -s -o ${dir}/first http://127.0.0.1:${port}/; do sleep 0.05; done` : "";
    return `${own}${wait}\nprintf '${END}'`;
  };
  const script = `set -e\n${all.map((l) => typed(l.command)).join("\n")}\nwait\n`;
  try {
    const env = { PATH: process.env.PATH, HOME: dir, TMPDIR: dir, SHOP_STORE: join(dir, "shop.json") };
    const { exitCode, stdout, stderr } = Bun.spawnSync(["bash", "-c", script], { cwd: HERE, env, timeout: 30_000 });
    if (exitCode !== 0) throw new Error(`${backend}: exit ${exitCode}: ${stderr.toString()}\n${stdout.toString()}`);
    return stdout.toString().replaceAll("\r\n", "\n").split(END).slice(0, -1);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

const written = lines(readFileSync(join(HERE, "README.md"), "utf8"));
let wrong = 0;
for (const backend of chosen()) {
  // Named together, so that an id is the same in the whole session.
  const [want, got] = [written.map((l) => l.answer), answers(written, backend).map((a) => a.trim())].map((all) =>
    named(all.join(END)).split(END),
  );
  for (const [i, { command }] of written.entries()) {
    if (want?.[i] === got?.[i]) continue;
    wrong += 1;
    console.error(`${backend}: $ ${command}\n  README.md: ${want?.[i]}\n  it is:     ${got?.[i]}`);
  }
  console.log(`${backend}: ${written.length} commands of README.md`);
}
asked(chosen().length * written.length, "commands of README.md");
process.exit(wrong === 0 ? 0 : 1);
