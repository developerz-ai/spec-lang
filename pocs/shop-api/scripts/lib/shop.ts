// A shop on its own store: its commands, and its server while it runs.

import { chmodSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import poc from "../../poc.json" with { type: "json" };

const HERE = join(import.meta.dir, "../..");

/** The built programs, by the name of their language. */
export const programs: ReadonlyMap<string, string> = new Map(
  Object.entries(poc.programs).map(([language, path]) => [language, join(HERE, path)]),
);

export function programOf(language: string): string {
  const path = programs.get(language);
  if (path === undefined) throw new Error(`no backend ${language}: one of ${[...programs.keys()].join(", ")}`);
  return path;
}

/** The backends that a script asks: those named behind it, or all. */
export function chosen(): readonly string[] {
  const languages = process.argv.slice(2);
  languages.forEach(programOf);
  return languages.length > 0 ? languages : [...programs.keys()];
}

export interface Reply {
  readonly status: number;
  readonly body: string;
}

export interface Customer {
  readonly id: number;
  readonly key: string;
}

/** What the store holds, as every language writes it. */
export interface Store {
  readonly Order: readonly Order[];
  readonly goods: readonly { readonly sku: string; readonly name: string; readonly price: string; readonly stock: number }[];
  readonly cards: readonly (readonly [number, string])[];
  readonly payments: readonly { readonly order: number; readonly amount: string }[];
  readonly keys: readonly (readonly [string, number])[];
  readonly kernel: { readonly lines: readonly string[] };
}

export interface Order {
  readonly id: number;
  readonly owner: number;
  readonly lines: readonly { readonly sku: string; readonly count: number }[];
  readonly total: string;
  /** In nanoseconds. */
  readonly until: string;
  readonly status: "Open" | "Paid" | "Cancelled" | "Expired";
  readonly note: string | null;
}

/** `12.50EUR` in cents. */
export function cents(amount: string): number {
  const [, whole = "", part = ""] = /^([0-9]+)\.([0-9]{2})EUR$/.exec(amount) ?? [];
  if (part === "") throw new Error(`no amount: ${amount}`);
  return Number(whole) * 100 + Number(part);
}

/** One store and its clock, whoever serves it. */
export class Shop {
  private readonly dir = mkdtempSync(join(tmpdir(), "shop-"));
  /** Of its own, for a judge can keep every new file out of it. */
  private readonly folder = join(this.dir, "store");
  private readonly path = join(this.folder, "shop.json");
  private readonly clock = join(this.dir, "clock");
  private minutes = 0;

  constructor(private program: string) {
    mkdirSync(this.folder);
    this.wait(0);
  }

  [Symbol.dispose](): void {
    this.takesFiles(true);
    rmSync(this.dir, { recursive: true, force: true });
  }

  /** From here on another language's program has the store. */
  use(program: string): void {
    this.program = program;
  }

  /** The time goes on, for whoever has the store. A server that reads while the file is written over would get digits of
      both times, so the new one takes the place of the old. */
  wait(minutes: number): void {
    this.minutes += minutes;
    writeFileSync(`${this.clock}.new`, String(this.minutes * 60_000));
    renameSync(`${this.clock}.new`, this.clock);
  }

  /** Whether its folder takes a new file. One that does not is as a full disk to whoever writes the store. */
  takesFiles(does: boolean): void {
    chmodSync(this.folder, does ? 0o700 : 0o500);
    if (!does && process.getuid?.() === 0) throw new Error("root writes everywhere: ask this as somebody else");
  }

  /** The store as it is after a server that was killed when it had written these lines and not yet sent them. */
  leave(lines: readonly string[]): void {
    const text = readFileSync(this.path, "utf8");
    writeFileSync(this.path, text.replace('"lines":[]', `"lines":${JSON.stringify(lines)}`));
  }

  private get env() {
    return { PATH: process.env.PATH, TMPDIR: process.env.TMPDIR, SHOP_STORE: this.path, SHOP_CLOCK: this.clock };
  }

  /** A command of whoever runs the shop; it answers with what it printed. */
  run(...args: readonly string[]): string {
    const { exitCode, stdout, stderr } = Bun.spawnSync([this.program, ...args], { env: this.env });
    if (exitCode !== 0) throw new Error(`shop ${args.join(" ")}: exit ${exitCode}: ${stderr.toString()}`);
    return stdout.toString();
  }

  invite(money: string): Customer {
    const key = this.run("invite", "--money", money).trim();
    const [, id] = this.store().keys.find(([k]) => k === key) ?? [];
    if (id === undefined) throw new Error("the key that was printed is not in the store");
    return { id, key };
  }

  store(): Store {
    return JSON.parse(readFileSync(this.path, "utf8")) as Store;
  }

  /** With as many open files as a shell and systemd let a program have that asks for no more. */
  async serve(): Promise<Server> {
    const limited = ["bash", "-c", 'ulimit -n 1024 && exec "$@"', "serve", this.program, "serve", "--port", "0"];
    const child = Bun.spawn(limited, { env: this.env, stdout: "pipe", stderr: "pipe" });
    const out = new Response(child.stdout).text();
    const log = child.stderr.getReader();
    const text = new TextDecoder();
    let said = "";
    while (!said.includes("\n")) {
      const { value, done } = await log.read();
      if (done) throw new Error(`no server: ${said}`);
      said += text.decode(value, { stream: true });
    }
    const [, port] = /^listening on http:\/\/127\.0\.0\.1:([0-9]+)\n/.exec(said) ?? [];
    if (port === undefined) throw new Error(`no server: ${said}`);
    const server = new Server(Number(port), child, said.slice(said.indexOf("\n") + 1), out);
    void server.hear(log, text);
    return server;
  }
}

/** A request that has no answer after so long is lost: a server gives up on its store after ten seconds. */
const ANSWER_MS = 60_000;

export class Server {
  constructor(
    readonly port: number,
    private readonly child: Bun.Subprocess,
    /** The lines it wrote on standard error. */
    public log: string,
    /** What it wrote on standard output, when it has ended. */
    readonly out: Promise<string>,
  ) {}

  get lives(): boolean {
    return this.child.exitCode === null && this.child.signalCode === null;
  }

  async hear(from: { read(): Promise<{ value?: Uint8Array; done: boolean }> }, text: TextDecoder): Promise<void> {
    for (let next = await from.read(); !next.done; next = await from.read()) {
      this.log += text.decode(next.value, { stream: true });
    }
  }

  /**
   * How many threads it runs, and how many pieces of memory it has: the stack of a thread is one of them. Undefined where
   * the system does not say (it has no `/proc`).
   */
  holds(): { threads: number; pieces: number } | undefined {
    const of = `/proc/${this.child.pid}`;
    if (!existsSync(of)) return undefined;
    return { threads: readdirSync(`${of}/task`).length, pieces: readFileSync(`${of}/maps`, "utf8").split("\n").length };
  }

  /** The most memory that it had, in MiB, and the processor time that it took, in seconds; as `holds`. */
  costs(): { mib: number; seconds: number } | undefined {
    const of = `/proc/${this.child.pid}`;
    if (!existsSync(of)) return undefined;
    const [, most = "0"] = /VmHWM:\s+([0-9]+)/.exec(readFileSync(`${of}/status`, "utf8")) ?? [];
    const times = readFileSync(`${of}/stat`, "utf8").split(") ")[1]?.split(" ").slice(11, 13) ?? [];
    return { mib: Number(most) / 1024, seconds: times.reduce((sum, ticks) => sum + Number(ticks), 0) / 100 };
  }

  async ask(method: string, path: string, key?: string, body?: unknown): Promise<Reply> {
    const headers: Record<string, string> = key === undefined ? {} : { authorization: `Bearer ${key}` };
    if (body !== undefined) headers["content-type"] = "application/json";
    const sent = body === undefined ? undefined : JSON.stringify(body);
    const reply = await fetch(`http://127.0.0.1:${this.port}${path}`, {
      method,
      headers,
      body: sent,
      signal: AbortSignal.timeout(ANSWER_MS),
    });
    return { status: reply.status, body: await reply.text() };
  }

  /** Ends it as whoever runs it does; every request has its answer first. */
  async end(): Promise<void> {
    this.child.kill("SIGTERM");
    const code = await this.child.exited;
    if (code !== 0) throw new Error(`the server ended with ${code}: ${this.log.slice(-500)}`);
  }

  /** Ends it in the middle of whatever it does. */
  async kill(): Promise<void> {
    this.child.kill("SIGKILL");
    await this.child.exited;
  }
}
