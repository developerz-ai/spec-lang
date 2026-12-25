// A pipe that is full: whoever writes to it stands still until somebody reads.
import { closeSync, constants, openSync, readSync, writeSync } from "node:fs";

/** What a pipe takes in one piece, on every system. */
const PIECE = 512;

const isFull = (e: unknown): boolean => (e as NodeJS.ErrnoException).code === "EAGAIN";

export class FullPipe {
  /** Where others write. */
  readonly out: number;
  private readonly own: number;

  constructor(path: string) {
    const made = Bun.spawnSync(["mkfifo", path]);
    if (!made.success) throw new Error(`mkfifo: ${made.stderr}`);
    this.own = openSync(path, constants.O_RDWR | constants.O_NONBLOCK);
    this.out = openSync(path, constants.O_WRONLY);
    try {
      for (;;) writeSync(this.own, `${"-".repeat(PIECE - 1)}\n`);
    } catch (e) {
      if (!isFull(e)) throw e;
    }
  }

  /** What is in it, without waiting for more; whoever waited goes on. */
  read(): string {
    const some = Buffer.alloc(64 * 1024);
    let text = "";
    try {
      for (let n = -1; n !== 0; text += some.toString("utf8", 0, n)) n = readSync(this.own, some);
    } catch (e) {
      if (!isFull(e)) throw e;
    }
    return text;
  }

  close(): void {
    closeSync(this.own);
    closeSync(this.out);
  }
}
