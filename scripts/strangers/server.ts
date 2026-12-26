// The server of a printed app of the corpus, and what comes back from it.
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmdirSync, rmSync } from "node:fs";
import { connect } from "node:net";
import { join } from "node:path";
import { openToOthers } from "../corpus/files.ts";
import { endOf } from "../corpus/process.ts";
import { leaks, UNMASKED } from "./secrets.ts";

/** What a sanitizer of C++ says when it finds something. */
const CAUGHT = /runtime error: |ERROR: \w+Sanitizer: /;

/** An answer that takes longer is one that nobody gives: a server has nothing else to do here. */
const QUIET_MS = 1_000;
/** So long it may take to listen, to answer or to end. After that it does nothing any more, and nothing else is asked of it. */
const PATIENCE_S = 60;

/** `200 {"a":1}` for each answer. What stands in its head but the status is no matter of who reads a request how. */
function answersIn(text: string): string {
  const all: string[] = [];
  for (let rest = text; rest !== ""; ) {
    const [, status, head = ""] = /^HTTP\/1\.1 ([0-9]{3})([\s\S]*?)\r\n\r\n/.exec(rest) ?? [];
    if (status === undefined) return [...all, `no answer: ${rest.slice(0, 40)}`].join(" | ");
    const from = rest.indexOf("\r\n\r\n") + 4;
    const size = Number(/\r\ncontent-length: ([0-9]+)/i.exec(head)?.[1] ?? 0);
    all.push(`${status} ${rest.slice(from, from + size)}`.trim());
    rest = rest.slice(from + size);
  }
  return all.join(" | ") || "nothing";
}

/** The server of a program, with a store of its own or in the folder of one that was there before. */
export class Server {
  readonly dir: string;
  private readonly child;
  private readonly out: Promise<string>;
  private log = "";
  private at = "";

  constructor(program: string, work: string, dir?: string) {
    this.dir = dir ?? mkdtempSync(join(work, "door-"));
    const args = [...UNMASKED, program, "serve", "--port", "0"];
    this.child = Bun.spawn(args, { cwd: this.dir, env: { PATH: process.env.PATH }, stdout: "pipe", stderr: "pipe" });
    this.out = new Response(this.child.stdout).text();
  }

  /** Until it says where it listens; what it says after that is its log. Nobody reads that of one that is `unread`. */
  async opens(isUnread = false): Promise<this> {
    const listens = Promise.withResolvers<void>();
    void (async () => {
      const text = new TextDecoder();
      for await (const bytes of this.child.stderr) {
        this.log += text.decode(bytes, { stream: true });
        this.at = /^listening on (http:\/\/\S+)\n/.exec(this.log)?.[1] ?? "";
        if (this.at !== "") listens.resolve();
        // The end of a loop over a stream closes it.
        if (this.at !== "" && isUnread) return;
      }
      listens.reject(new Error(`no server: ${this.log}`));
    })();
    const late = setTimeout(() => this.child.kill("SIGKILL"), PATIENCE_S * 1000);
    await listens.promise;
    clearTimeout(late);
    return this;
  }

  post(path: string, json: string): Promise<string> {
    return this.ask(path, { method: "POST", headers: { "Content-Type": "application/json" }, body: json });
  }

  /** `<status> <body>`, or why there is no answer. */
  async ask(path: string, asked: RequestInit): Promise<string> {
    try {
      const reply = await fetch(this.at + path, { ...asked, signal: AbortSignal.timeout(PATIENCE_S * 1000) });
      return `${reply.status} ${await reply.text()}`;
    } catch (e) {
      if ((e as Error).name === "TimeoutError") {
        this.child.kill("SIGKILL");
        throw new Error(`${path} has no answer in ${PATIENCE_S} s: ${this.log.slice(-300)}`);
      }
      return `${(e as Error).name}: ${this.log.slice(-300)}`;
    }
  }

  /** The statuses and the bodies of what comes for these bytes, until it ends the connection or says nothing for a second. */
  async hears(bytes: Uint8Array): Promise<string> {
    const over = Promise.withResolvers<void>();
    const { hostname, port } = new URL(this.at);
    let text = "";
    let quiet: Timer | undefined;
    const again = () => {
      clearTimeout(quiet);
      quiet = setTimeout(over.resolve, QUIET_MS);
    };
    const socket = connect({ host: hostname, port: Number(port), noDelay: true }, () => socket.write(bytes));
    socket.on("data", (some) => {
      text += some.toString("latin1");
      again();
    });
    socket.on("error", () => over.resolve()).on("close", () => over.resolve());
    again();
    await over.promise;
    clearTimeout(quiet);
    socket.destroy();
    return answersIn(text);
  }

  get url(): string {
    return this.at;
  }

  get port(): number {
    return Number(new URL(this.at).port);
  }

  /** The most that it had in memory so far. */
  mostMib(): number {
    const status = readFileSync(`/proc/${this.child.pid}/status`, "utf8");
    return Math.round(Number(/^VmHWM:\s+([0-9]+) kB$/m.exec(status)?.[1]) / 1024);
  }

  get isThere(): boolean {
    return this.child.exitCode === null;
  }

  /** What it said after it said where it listens. */
  get said(): string {
    return this.log.slice(this.log.indexOf("\n") + 1);
  }

  /** Where it writes its next store, which then takes the place of the last one. */
  private get half(): string {
    return join(this.dir, `.seats.json.${this.child.pid}.tmp`);
  }

  /** Stores half written that lie there. */
  halves(): string[] {
    return readdirSync(this.dir).filter((name) => name.endsWith(".tmp"));
  }

  /** Another process takes the store for itself, until it is told to let go. */
  async taken(): Promise<{ letGo(): Promise<void> }> {
    const lock = join(this.dir, ".seats.json.lock");
    // A Mac has no `flock` to call, and Perl is on both.
    const take = 'use Fcntl ":flock"; $| = 1; open(F, ">>", $ARGV[0]) and flock(F, LOCK_EX) or die; print "held\\n"; sleep 60';
    const holds = Bun.spawn(["perl", "-e", take, lock], { stdout: "pipe" });
    await holds.stdout.getReader().read();
    return {
      letGo: async () => {
        holds.kill();
        await holds.exited;
      },
    };
  }

  /** Sends this request, and is gone before its end. */
  async leaves(half: string): Promise<void> {
    const { hostname, port } = new URL(this.at);
    const { promise: isSent, resolve } = Promise.withResolvers<void>();
    const socket = connect({ host: hostname, port: Number(port) }, () => socket.write(half, () => resolve()));
    await isSent;
    await Bun.sleep(100);
    socket.destroy();
    await Bun.sleep(100);
  }

  /** Until it writes its store, for which it has the lock. */
  async writes(): Promise<void> {
    for (const end = Date.now() + 5_000; !existsSync(this.half) && Date.now() < end; ) await Bun.sleep(0);
  }

  /** Kills it as it writes what this request asks for. */
  async diesWriting(path: string, json: string): Promise<void> {
    const answer = this.post(path, json);
    await this.writes();
    this.child.kill("SIGKILL");
    await Promise.all([this.child.exited, answer]);
  }

  /** Whether its next write finds something in its way that it cannot take away: a folder by the name of its temporary file. */
  hinder(does: boolean): void {
    if (does) mkdirSync(this.half);
    else rmdirSync(this.half);
  }

  /** What its owner may do in its folder: 7 for everything, 3 for all but listing it, 5 for all but writing there. */
  may(what: number): void {
    chmodSync(this.dir, what * 0o100);
  }

  /** Whether its folder takes no file from us now. A mode keeps nobody out who is root. */
  isShut(): boolean {
    const probe = join(this.dir, "probe");
    try {
      mkdirSync(probe);
    } catch {
      return true;
    }
    rmdirSync(probe);
    return false;
  }

  /** As it was before its first write, but for the locks. */
  forgets(): void {
    rmSync(join(this.dir, ".seats.json"));
  }

  store(): string {
    return readFileSync(join(this.dir, ".seats.json"), "utf8");
  }

  /** The files in its folder that others than their owner may open. */
  open(): string[] {
    return openToOthers(this.dir);
  }

  /** Where a secret of a request is written down. No program of this app keeps one. */
  async leaks(): Promise<string[]> {
    const doing = "the server";
    return leaks(
      this.dir,
      [
        { doing, on: "stderr", text: this.log },
        { doing, on: "stdout", text: await this.out },
      ],
      [],
    );
  }

  /** Asks it to end: its exit code, and what it wrote on standard output. */
  async ends(): Promise<{ code: number; out: string }> {
    this.child.kill("SIGTERM");
    const code = await endOf(this.child, "the server", PATIENCE_S);
    if (CAUGHT.test(this.log)) throw new Error(this.log);
    return { code, out: await this.out };
  }
}
