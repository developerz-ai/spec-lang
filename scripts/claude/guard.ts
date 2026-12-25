// Before a shell command of an agent runs: says no to what has hung agents for hours, printed keys or hit the work of
// others in this repository, and names what to do instead. It is a rail and no lock: whoever wants past it gets past it.
// Usage, as a hook of .claude/settings.json: bun scripts/claude/guard.ts < event
import { type Simple, simples } from "./shell.ts";

type Rule = { when: (c: Simple, name: string, args: string[]) => boolean; say: string };

const flag = (args: string[], letter: string, long: string): boolean =>
  args.some((a) => a === `--${long}` || (/^-[a-zA-Z]+$/.test(a) && a.includes(letter)));

const RULES: Rule[] = [
  {
    when: ({ words }, name, args) => {
      if (name !== "rm") return false;
      const open = words.slice(1).filter((w) => w.open && !w.text.startsWith("-"));
      return open.some((w) => w.text.includes("*") || flag(args, "r", "recursive"));
    },
    say: "a delete by wildcard or of a folder named by a variable: with an empty variable it takes everything, and in the background it can wait for an approval that nobody sees. Name each path in full; for what the project builds: bin/tidy.",
  },
  {
    when: (_, name, args) => {
      const at = args.indexOf("worktree");
      return name === "git" && at >= 0 && args[at + 1] === "remove" && flag(args.slice(at + 2), "f", "force");
    },
    say: "this deletes files that an agent has changed and nobody has landed. `git -C <worktree> status` says which: `bin/land` there hands them in. After `bin/take` there `git worktree remove <worktree>` goes without --force once all of it has landed.",
  },
  {
    when: (_, name, args) => name === "killall" || (name === "pkill" && flag(args, "f", "full")),
    say: "ending processes by a pattern has hit other agents' work: find the number with `pgrep -af <pattern>`, look at it, then `kill <number>`.",
  },
  {
    when: ({ words, writes }, name, args) =>
      name === "printenv" ||
      (!writes && ((["env", "set"].includes(name) && words.length === 1) || (name === "export" && args[0] === "-p"))),
    say: "this prints every variable, keys among them. To see whether one is there: `[ -v NAME ] && echo set`.",
  },
  {
    when: ({ words, reads, writes }, name) => name === "cat" && words.length === 1 && writes && !reads,
    say: "`cat > file` without a here-document waits for a keyboard that nobody has.",
  },
];

/** Why the command must not run, or nothing. */
export function refusal(command: string): string | undefined {
  for (const simple of simples(command)) {
    const [name = "", ...args] = simple.words.map((w) => w.text);
    const rule = RULES.find((r) => r.when(simple, name.replace(/^.*\//, ""), args));
    if (rule) return rule.say;
  }
}

if (import.meta.main) {
  const event = await Bun.stdin.json();
  const why = refusal(event.tool_input?.command ?? "");
  if (why) {
    const hookSpecificOutput = { hookEventName: "PreToolUse", permissionDecision: "deny", permissionDecisionReason: why };
    console.log(JSON.stringify({ hookSpecificOutput }));
  }
}
