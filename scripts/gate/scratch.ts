// Where the commands of a leg put what is temporary: a folder of the gate's own, their TMPDIR. It is gone when the gate
// ends, however a leg ended, and a leg that leaves something in it is red: a test that forgets a folder leaves one more on
// every machine with every run.
import { mkdirSync, mkdtempSync, readdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

export class Scratch {
  readonly dir = mkdtempSync(join(tmpdir(), "gate-"));

  constructor() {
    process.on("exit", () => this.close());
    // Ended by these a process has no exit; what it started has the same terminal, and ends too.
    for (const [signal, number] of [["SIGINT", 2] as const, ["SIGTERM", 15] as const])
      process.once(signal, () => process.exit(128 + number));
  }

  close(): void {
    rmSync(this.dir, { recursive: true, force: true });
  }

  /** An empty folder for the commands of that name. */
  of(name: string): string {
    const dir = join(this.dir, name);
    mkdirSync(dir);
    return dir;
  }

  /** Removes it; what was left in it. */
  end(name: string): string[] {
    const dir = join(this.dir, name);
    const left = readdirSync(dir).sort();
    rmSync(dir, { recursive: true, force: true });
    return left;
  }
}

/** What a leg with green commands is told of what they left. */
export function leftBehind(left: string[]): string {
  const more = left.length > 5 ? `, and ${left.length - 5} more` : "";
  return `left behind in $TMPDIR: ${left.slice(0, 5).join(", ")}${more}\nWhoever makes a temporary file or folder removes it, also when a test is red.\n`;
}
