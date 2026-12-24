// At the start of a session: where it stands, in a few lines, from what is on the disk. It asks nobody and builds nothing.
// Usage, as a hook of .claude/settings.json: bun scripts/claude/start.ts
import { appendFileSync, existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { ROOT } from "../lib/files.ts";
import { readJson } from "../lib/json.ts";
import { FIRST } from "../lib/memory.ts";
import { BACK } from "../lib/share.ts";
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
      `This is the worktree \`${copy.name}\` of an agent: write only here, \`bin/take\` brings it up to date, \`bin/land "<message>"\` hands it in.`,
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
  const worktrees = names(join(root, ".claude/worktrees"));
  if (worktrees.length > 0)
    lines.push(
      `Worktrees of agents in .claude/worktrees/: ${worktrees.join(", ")}. They may be at work: look before you change or remove one.`,
    );
  return lines;
}

/**
 * What every command of the session runs first: when memory runs out, the commands are ended and not the session with all
 * its agents (scripts/lib/memory.ts), and the check of a landing gets the cores before them (scripts/lib/share.ts). `$$` is
 * the shell of that command.
 */
export const BEFORE_EACH = `{ echo ${FIRST} > /proc/$$/oom_score_adj; echo ${BACK} > /proc/$$/autogroup; } 2> /dev/null || true\n`;

if (import.meta.main) {
  const file = process.env.CLAUDE_ENV_FILE;
  if (file && !(existsSync(file) && readFileSync(file, "utf8").includes(BEFORE_EACH))) appendFileSync(file, BEFORE_EACH);
  console.log(standing().join("\n"));
}
