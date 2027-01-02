// The app of src/corpus/app-hooks at a shell, with a store of its own.
import { mkdtempSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import { endOf } from "../corpus/process.ts";
import { UNMASKED, type Wrote } from "./secrets.ts";

type Env = Record<string, string>;
type Ran = { out: string; err: string; code: number; mib: number };

/** What an app would take from the machine that this runs on, and is not to. */
const OURS = /_proxy$|^SSL_CERT|^HOOKS_/i;

/** So long a command may take: more than any stranger is waited for. */
const PATIENCE_S = 300;

/** What a sanitizer of C++ says when it finds something. */
const CAUGHT = /runtime error: |ERROR: \w+Sanitizer: /;

export class App {
  readonly dir: string;
  /** All that it wrote but its own answers, which `list` gives. */
  readonly wrote: Wrote[] = [];
  private asked = 0;

  constructor(
    private readonly program: string,
    work: string,
  ) {
    this.dir = mkdtempSync(join(work, "app-"));
  }

  start(args: string[], env: Env = {}) {
    const clean = Object.fromEntries(Object.entries(process.env).filter(([name]) => !OURS.test(name)));
    return Bun.spawn([...UNMASKED, this.program, ...args], { cwd: this.dir, env: { ...clean, ...env }, stdout: "pipe", stderr: "pipe" });
  }

  async run(args: string[], env: Env = {}): Promise<Ran> {
    const p = this.start(args, env);
    const end = endOf(p, args.join(" ").slice(0, 200), PATIENCE_S);
    const [out, err, code] = await Promise.all([new Response(p.stdout).text(), new Response(p.stderr).text(), end]);
    if (CAUGHT.test(err)) throw new Error(`${args.join(" ")}\n${err}`);
    const doing = args.join(" ").slice(0, 200);
    this.wrote.push({ doing, on: "stderr", text: err });
    if (args[0] !== "list") this.wrote.push({ doing, on: "stdout", text: out });
    return { out, err, code, mib: (p.resourceUsage()?.maxRSS ?? 0) / 1024 / 1024 };
  }

  /** What came of the call that this command makes: `<status> <body>`, or the word that says why there is no reply. */
  async call(args: string[], env: Env = {}): Promise<string> {
    return (await this.timed(args, env)).came;
  }

  /** The same, and how many seconds the app says that a call without a reply took. */
  async timed(args: string[], env: Env = {}): Promise<{ came: string; seconds: number }> {
    const { err, code } = await this.run(args, env);
    const says = { came: `exit ${code}: ${err}`, seconds: 0 };
    if (code !== 0) return says;
    this.asked++;
    const came = await this.said(this.asked);
    if (came !== "nobody") return err === "" ? { came, seconds: 0 } : says;
    // One line, and nothing in it but who was asked, by whom, and why there is no reply.
    const line = /^(\{.*\})\n$/.exec(err)?.[1];
    if (line === undefined) return says;
    const { at, calls, task, key, why, ms, ...more } = JSON.parse(line) as Record<string, unknown>;
    // Never the name and the password that an address can have.
    const [, scheme, host] = /^([a-z]+:\/\/)(?:[^/?#@]*@)?([^/?#]*)/.exec(args[1] ?? "") ?? [];
    const whole = [
      typeof at === "string" && Math.abs(Date.parse(at) - Date.now()) < 120_000,
      calls === `${scheme}${host}`,
      task === "hooks.ask",
      typeof key === "string" && /^[0-9a-f]{32}$/.test(key),
      Object.keys(more).length === 0,
    ];
    if (whole.includes(false) || typeof why !== "string" || typeof ms !== "number") return says;
    return { came: why, seconds: ms / 1000 };
  }

  /** What `list` says of a call, by its number. */
  async said(number: number): Promise<string> {
    const start = `${number}: `;
    const lines = (await this.run(["list"])).out.split("\n");
    return lines.find((line) => line.startsWith(start))?.slice(start.length) ?? "not there";
  }

  /** Who may read and write what it keeps, the store and its locks: `600`, or each that others may too. */
  mode(): string {
    const files = readdirSync(this.dir).filter((name) => name.startsWith(".hooks.json"));
    const all = files.map((name) => [name, (statSync(join(this.dir, name)).mode & 0o777).toString(8)] as const);
    if (all.length < 3) return `no store and no locks: ${files.join(", ")}`;
    const others = all.filter(([, mode]) => mode !== "600");
    return others.length === 0 ? "600" : others.map((one) => one.join(" ")).join(", ");
  }
}
