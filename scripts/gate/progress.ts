// What `bin/check` shows while legs run: on a terminal one line that is written over, with what each leg says right now;
// elsewhere a line when a leg starts and one when it ends.
import { closeSync, openSync, readSync, statSync } from "node:fs";

type Running = { name: string; log: string; since: number; last?: number };

const EVERY_MS = 500;
const seconds = (ms: number): string => `${Math.round(ms / 1000)}s`;

/** The last line of a log that says something, read from its end. */
export function lastLine(log: string): string {
  const size = statSync(log, { throwIfNoEntry: false })?.size ?? 0;
  const end = Buffer.alloc(Math.min(size, 2000));
  if (size === 0) return "";
  const file = openSync(log, "r");
  readSync(file, end, 0, end.length, size - end.length);
  closeSync(file);
  // biome-ignore lint/suspicious/noControlCharactersInRegex: the colours of the tools
  const lines = end.toString().replace(/\x1b\[[0-9;]*[A-Za-z]/g, "");
  return (
    lines
      .trimEnd()
      .split(/[\n\r]/)
      .at(-1)
      ?.trim() ?? ""
  );
}

export class Progress {
  private readonly running = new Map<string, Running>();
  private done = 0;
  private readonly timer?: Timer;

  constructor(
    private readonly legs: number,
    /** The output of the legs themselves is shown, so a line over it would only be in the way. */
    private readonly verbose: boolean,
    private readonly terminal = process.stdout.isTTY === true && !verbose,
  ) {
    if (this.terminal) this.timer = setInterval(() => this.draw(), EVERY_MS);
  }

  start(name: string, log: string, last?: number): void {
    this.running.set(name, { name, log, since: performance.now(), last });
    if (!this.terminal && !this.verbose) console.log(`  ${name} (${this.done + this.running.size} of ${this.legs})`);
  }

  end(name: string, report: string): void {
    this.running.delete(name);
    this.done++;
    this.say(report);
  }

  /** Prints above the line. */
  say(text: string): void {
    if (this.terminal) process.stdout.write("\r\x1b[K");
    console.log(text);
  }

  stop(): void {
    clearInterval(this.timer);
    if (this.terminal) process.stdout.write("\r\x1b[K");
  }

  line(now = performance.now()): string {
    const legs = [...this.running.values()].map((r) => {
      const time = r.last === undefined ? seconds(now - r.since) : `${seconds(now - r.since)} of about ${seconds(r.last)}`;
      return `${r.name} ${time}: ${lastLine(r.log).slice(0, 50)}`;
    });
    return `[${this.done}/${this.legs}] ${legs.join(" · ")}`;
  }

  private draw(): void {
    process.stdout.write(`\r\x1b[K${this.line().slice(0, (process.stdout.columns ?? 80) - 1)}`);
  }
}
