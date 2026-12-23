// At the start of a session: where it stands, in a few lines, from what is on the disk. It asks nobody and builds nothing.
// Usage, as a hook of .claude/settings.json: bun scripts/claude/start.ts
import { existsSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { ROOT } from "../lib/files.ts";
import { readJson } from "../lib/json.ts";
import { readCopy } from "../queue/copy.ts";

const names = (dir: string): string[] => (existsSync(dir) ? readdirSync(dir) : []);

function git(...args: string[]): string {
  return Bun.spawnSync(["git", ...args], { cwd: ROOT })
    .stdout.toString()
    .trim();
}

export function standing(root = ROOT): string[] {
  const copy = readCopy(root);
  if (copy) {
    return [
      `This is the copy \`${copy.name}\` of an agent: write only here, \`bin/take\` brings it up to date, \`bin/land "<message>"\` hands it in.`,
    ];
  }
  const lines: string[] = [];
  const changed = git("status", "--porcelain").split("\n").filter(Boolean).length;
  lines.push(`Branch ${git("branch", "--show-current") || "(none)"}, ${changed === 0 ? "nothing changed" : `${changed} files changed`}.`);
  const branch = git("config", "queue.branch") || "queue";
  const landed = Number(git("rev-list", "--count", `HEAD..refs/heads/${branch}`) || 0);
  if (landed > 0) lines.push(`The queue's branch \`${branch}\` is ${landed} landings ahead of it.`);
  const waiting = names(join(root, "tmp/queue/tickets")).map((f) => f.replace(/\.json$/, ""));
  const run = join(root, "tmp/queue/run.json");
  if (waiting.length > 0) {
    const of = existsSync(run) ? (readJson(run) as { of?: string[] } | undefined)?.of : undefined;
    lines.push(`Handed in: ${waiting.join(", ")}${of?.length ? `; checked now: ${of.join(", ")}` : ""}. \`bin/land --status\` says more.`);
  }
  const copies = names(join(root, "tmp/copies"));
  if (copies.length > 0)
    lines.push(`Copies of agents in tmp/copies/: ${copies.join(", ")}. They may be at work: look before you change or remove one.`);
  return lines;
}

if (import.meta.main) console.log(standing().join("\n"));
