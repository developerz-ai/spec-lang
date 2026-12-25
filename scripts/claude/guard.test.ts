import { describe, expect, it } from "bun:test";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { ROOT } from "../lib/files.ts";
import { refusal } from "./guard.ts";

const refused = (commands: string[]): string[] => commands.filter((c) => refusal(c) !== undefined);

describe("the guard", () => {
  it("says no to what has hung agents, printed keys or hit the work of others", () => {
    const commands = [
      "rm -f $G/*",
      "rm -rf shr/*",
      'rm -rf "$W/snap"',
      "cd build && rm -rf $OUT/",
      "if true; then rm -r $DIR; fi",
      "X=1 rm -rf /tmp/a*",
      "ls\nrm -rf $OUT",
      "git worktree remove --force .claude/worktrees/ana",
      "git worktree remove .claude/worktrees/ana -f",
      "git -C ../repo worktree remove -ff .claude/worktrees/ana",
      "pkill -f bin/land",
      "pkill -9 -f spec-lang",
      "killall cargo",
      "env",
      "printenv PATH",
      "env | grep TOKEN",
      "cd x; set",
      "export -p",
      "cat > notes.txt",
    ];
    expect(refused(commands)).toEqual(commands);
  });

  it("lets everything else through", () => {
    const commands = [
      "rm -f tmp/a.log tmp/b.log",
      "rm -rf src/target/tmp/emit-rust-linted/owed",
      "rm '$odd*name'",
      'rm -f "$ticket"',
      "git worktree add --detach .claude/worktrees/b queue",
      "git worktree add --force --detach .claude/worktrees/b queue",
      "git worktree remove .claude/worktrees/b",
      "pkill -x htop",
      "kill 4711",
      "env FOO=1 bin/check docs",
      "set -euo pipefail; bin/check docs",
      "cat a.txt > b.txt",
      "cat > b.txt < a.txt",
      "echo x | cat > b.txt",
      "cat > b.txt <<'EOF'\nrm -rf $OUT/*\nprintenv\nEOF",
      'git commit -m "fix: rm -rf $X/* waits for ever; env is not printed"',
      "grep -rn 'pkill -f' scripts",
      "echo done 2>&1 | tail -1",
      "",
    ];
    expect(refused(commands)).toEqual([]);
  });

  it("goes on behind a here-document", () => {
    expect(refusal("cat > a <<EOF\ntext\nEOF\nrm -rf $OUT")).toContain("wildcard");
  });

  it("answers as the event asks it to, and nothing where nothing is wrong", () => {
    const ask = (command: string): string =>
      Bun.spawnSync([process.execPath, join(import.meta.dir, "guard.ts")], {
        stdin: Buffer.from(JSON.stringify({ tool_name: "Bash", tool_input: { command } })),
      }).stdout.toString();
    expect(ask("ls")).toBe("");
    expect(JSON.parse(ask("printenv")).hookSpecificOutput).toMatchObject({ hookEventName: "PreToolUse", permissionDecision: "deny" });
  });
});

it("every hook of the settings starts a script that is there", () => {
  const { hooks } = JSON.parse(readFileSync(join(ROOT, ".claude/settings.json"), "utf8"));
  const commands = Object.values(hooks as Record<string, { hooks: { command: string }[] }[]>).flatMap((e) => e.flatMap((m) => m.hooks));
  const scripts = commands.map(({ command }) => /\$CLAUDE_PROJECT_DIR\/([\w./-]+)/.exec(command)?.[1] ?? command);
  expect(scripts.length).toBeGreaterThan(2);
  expect(scripts.filter((s) => !existsSync(join(ROOT, s)))).toEqual([]);
});
