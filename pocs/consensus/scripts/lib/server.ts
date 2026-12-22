// One server as a process of its own, whatever language it was printed in: a line goes in, its answer comes out (libs/peer).

export type Answer = { said: string[]; refused: string | null };
/** What a server was asked while it lived, and what it answered. */
export type Life = { line: string; answer: Answer }[];

export class Server {
  /** Every life of this server, the present one last. */
  readonly lives: Life[] = [];
  private child: { stdin: Bun.FileSink; kill: (signal: "SIGKILL") => void; exited: Promise<number> } | null = null;
  private lines: AsyncIterator<string> = [][Symbol.iterator]() as never;

  constructor(
    readonly program: string,
    readonly store: string,
  ) {}

  get alive(): boolean {
    return this.child !== null;
  }

  /** A new process on what is stored. */
  start(): void {
    const child = Bun.spawn([this.program, this.store], { stdin: "pipe", stdout: "pipe", stderr: "inherit" });
    this.child = child;
    this.lines = linesOf(child.stdout);
    this.lives.push([]);
  }

  /** `kill -9`: the process has no say in it. */
  async kill(): Promise<void> {
    this.child?.kill("SIGKILL");
    await this.child?.exited;
    this.child = null;
  }

  /** Its input ends, so it does. */
  async end(): Promise<void> {
    this.child?.stdin.end();
    await this.child?.exited;
    this.child = null;
  }

  async ask(line: string): Promise<Answer> {
    if (!this.child) throw new Error(`${this.program} does not run`);
    this.child.stdin.write(`${line}\n`);
    this.child.stdin.flush();
    const answer: Answer = { said: [], refused: null };
    for (;;) {
      const next = await this.lines.next();
      if (next.done) throw new Error(`${this.program} ended before it answered ${JSON.stringify(line)}`);
      if (next.value.startsWith("> ")) answer.said.push(next.value.slice(2));
      else {
        if (next.value !== "ok") answer.refused = next.value.replace(/^no /, "");
        this.lives.at(-1)?.push({ line, answer });
        return answer;
      }
    }
  }
}

async function* linesOf(stream: ReadableStream<Uint8Array>): AsyncGenerator<string> {
  const text = new TextDecoder();
  let rest = "";
  for await (const bytes of stream) {
    const parts = (rest + text.decode(bytes, { stream: true })).split("\n");
    rest = parts.pop() ?? "";
    yield* parts;
  }
}
