// The queue on GitHub's machines: a merged tree goes there as bin/try sends one, and what its jobs tell (scripts/gate/told.ts)
// is what `bin/check --result` says here. Whatever keeps GitHub from an answer is an error, and then this machine is asked.
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join } from "node:path";
import { isOfNumbers } from "../gate/numbers.ts";
import type { Told } from "../gate/told.ts";
import { readJson, writeJson } from "../lib/json.ts";
import { ask, jobLog, NoAnswer, POLL_MS, patience, Spent } from "../pr/gh.ts";
import { failure } from "../pr/state.ts";
import { brought, Git, scan, tryRef } from "../try/git.ts";
import { again, artifacts, cancel, dispatch, found, type Job, jobs, pullRef, type Run, runOf } from "../try/github.ts";
import { shared } from "../try/hear.ts";
import { turn } from "../try/turn.ts";
import { type Result, STOPPED } from "./red.ts";

/** So many rounds, 30 minutes, a run may be out while none of its jobs begins or ends: here all of it would take 12 to 45. */
const IDLE = 60;
const minutes = (rounds: number): string => `${Math.round((rounds * POLL_MS) / 6000) / 10} minutes`;
/** So long GitHub is left alone after it gave no answer. */
const PAUSE_MIN = 15;
/** Jobs that only speak of the others. */
const REPORTING = ["check", "stop"];

/** What a run stands on: the published branch that is nearest, and the ref whose green verdicts count. */
export type Base = { at: string; verdicts: string };
/** What becomes of a run: where it can be watched, and that the first of its jobs has a machine. */
export type Hears = { onRun: (url: string) => void; onBegin: () => void };
/** `name`: of its branch, under try/; `logs`: how the names of its logs begin. */
export type Order = { name: string; tree: string; legs: string[]; logs: string };
/**
 * `freed`: what the jobs have written. Programs' files of what they refuse, as the judge left them after lines that no longer
 * hold, null for none left; and how much a leg asked, where that is new or has grown.
 */
export type Answer = Result & { freed: Record<string, string | null> };
type Open = { ref: string; sha: string; run?: number };

/** Nobody waits for the answer any more. */
export class Unwanted extends Error {}

/** Why GitHub is left alone, and until when; `isKnown`: it has said itself when it answers again. */
export type Pause = { why: string; until: number; isKnown?: true };

export class Remote {
  private readonly git: Git;
  /** For each run that is out there, whether somebody waits for it. */
  private readonly out = new Set<() => boolean>();

  constructor(
    folder: string,
    private readonly state: string,
    private readonly say: (text: string) => void = console.log,
  ) {
    this.git = new Git(folder);
  }

  /** What a commit brings that must not be published, a line each. */
  brought = (commit: string): string[] => brought(this.git, commit);

  // --- when it gives no answer ---

  paused(): Pause | undefined {
    const pause = readJson<Pause>(join(this.state, "github.json"));
    return pause && Date.now() < pause.until ? pause : undefined;
  }

  pause(why: Error): Pause {
    const known = why instanceof Spent ? why.until : undefined;
    const pause: Pause = { why: why.message, ...(known ? { until: known, isKnown: true } : { until: Date.now() + PAUSE_MIN * 60_000 }) };
    writeJson(join(this.state, "github.json"), pause);
    return pause;
  }

  /** Whether it answers again; when it does not, it is left alone for another while. */
  async isBack(): Promise<boolean> {
    if (this.paused()) return false;
    try {
      this.login();
      await ask("api", "repos/{owner}/{repo}");
      return true;
    } catch (e) {
      this.pause(e as Error);
      return false;
    }
  }

  /** No questions are left. A run that is out goes on without them, so its answer is waited for; else this is no answer. */
  private async quiet(spent: Spent): Promise<void> {
    if (this.out.size === 0) throw spent;
    if (spent.until !== undefined) this.pause(spent);
    this.say(`${spent.message}: what runs there goes on, and is asked about then`);
    for (const until = spent.until ?? Date.now() + 2 * POLL_MS; Date.now() < until; await Bun.sleep(Math.min(POLL_MS, 1000)))
      if (![...this.out].some((wanted) => wanted())) throw new Unwanted();
  }

  // --- what is published now: a leader that was killed leaves it to the next ---

  private get file(): string {
    return join(this.state, "published.json");
  }
  private open = (): Open[] => readJson<Open[]>(this.file) ?? [];
  private note = (now: Open): void => writeJson(this.file, [...this.open().filter((o) => o.ref !== now.ref), now]);

  private close({ ref, sha, run }: Open): void {
    try {
      if (run !== undefined) cancel(run);
    } catch (e) {
      // 409: it is over.
      if (!/HTTP 409/.test((e as Error).message)) this.say(`a run of ${ref} goes on: ${(e as Error).message}`);
    }
    if (!this.git.away(ref, sha)) this.say(`${ref} was not taken away: it is another's by now, or out of reach`);
    writeJson(
      this.file,
      this.open().filter((o) => o.ref !== ref),
    );
  }

  /** Ends the runs that are open and takes their branches away. */
  leave(): void {
    const open = this.open();
    if (open.length === 0) return;
    try {
      this.login();
      for (const one of open) this.close(one);
    } catch (e) {
      this.say(`still on GitHub: ${open.map((o) => o.ref).join(", ")}: ${(e as Error).message}`);
    }
  }

  // --- a run ---

  private login(): void {
    const repository = this.git.github();
    if (repository === undefined) throw new Error("origin is no repository of GitHub");
    process.env.GH_REPO = repository;
    shared.dir = this.git.common("github");
    patience.wait = (spent) => this.quiet(spent);
  }

  /** Between two questions; it ends the run that nobody waits for. */
  private async rests(wanted: () => boolean): Promise<void> {
    for (const next = Date.now() + POLL_MS; Date.now() < next; await Bun.sleep(Math.min(POLL_MS, 1000)))
      if (!wanted()) throw new Unwanted();
  }

  /** What a run on this commit stands on, once it has given way to pull requests; `hears`: why it waits, and then nothing. */
  async ready(head: string, wanted: () => boolean, hears: (why?: string) => void): Promise<Base> {
    this.login();
    const { branch, at } = this.git.nearest(head);
    const verdicts = await pullRef(branch);
    await turn("", undefined, { say: this.say, hears, rests: () => this.rests(wanted) });
    return { at, verdicts };
  }

  /** Asks these legs of the tree. */
  async ask({ at, verdicts }: Base, order: Order, wanted: () => boolean, { onRun, onBegin }: Hears): Promise<Answer> {
    const ref = tryRef(order.name);
    const sha = this.git.onto(at, order.tree, ref);
    const hits = scan(this.git, at, sha);
    if (hits.length > 0) throw new Error(`nothing was pushed, for this must not be published:\n  ${hits.join("\n  ")}`);
    const own: Open = { ref, sha };
    this.note(own);
    try {
      this.git.run("push", "--quiet", "--force", "origin", `${sha}:${ref}`);
      this.out.add(wanted);
      await dispatch("ci.yml", ref.replace("refs/heads/", ""), { scratch: "false", legs: order.legs.join(" "), verdicts });
      const run = await found("ci.yml", sha);
      own.run = run.id;
      this.note(own);
      onRun(run.url);
      return await this.answer(own, run, order, wanted, onBegin);
    } finally {
      this.out.delete(wanted);
      this.close(own);
    }
  }

  /** What the run says at its end. It goes on while GitHub answers nothing, and is asked about again; one that GitHub no longer knows is gone. */
  private async answer(own: Open, run: Run, order: Order, wanted: () => boolean, onBegin: () => void): Promise<Answer> {
    let [told, was, hasBegun] = ["", "", false];
    for (let idle = 0; ; await this.rests(wanted)) {
      // Not how long it takes: where machines are short, its jobs get theirs one after the other.
      if (idle++ > IDLE) throw new Error(`no job has begun or ended in ${minutes(IDLE)}: ${run.url}`);
      try {
        const all = await jobs(run.id);
        const now = all.map((j) => j.status).join(" ");
        if (now !== was) idle = 0;
        was = now;
        if (!hasBegun && all.some((j) => j.status !== "queued")) {
          hasBegun = true;
          onBegin();
        }
        if (all.length === 0 || all.some((j) => j.status !== "completed")) continue;
        const ended = await runOf(run.id);
        if (!ended.done) continue;
        own.run = undefined;
        return await this.read(ended, all, order);
      } catch (e) {
        if (!(e instanceof NoAnswer) || e.isMissing) throw e;
        if (told !== e.message) this.say(`${e.message}: what runs there goes on, and is asked about again`);
        told = e.message;
      }
    }
  }

  /** The run as a result of the gate. A job that is red without saying of what proves nothing about the tree: that is no answer. */
  private async read(run: Run, all: Job[], { tree, legs, logs }: Order): Promise<Answer> {
    const failed = all.filter((j) => !["success", "skipped"].includes(j.conclusion ?? "") && !REPORTING.includes(j.name));
    const keep = (name: string, text: string): string => {
      const file = `${logs}.${name}.log`;
      writeFileSync(file, text);
      return file;
    };
    const toolchain = failed.find((j) => j.name === "toolchain" && j.conclusion === "failure");
    if (toolchain) {
      const log = keep("toolchain", failure(await jobLog(toolchain.id, POLL_MS / 5)).join("\n"));
      return { asked: [], red: [{ leg: STOPPED, failed: [], log }], mended: [], freed: {} };
    }
    const told = await this.told(run.id);
    const mute = failed.filter((j) => !told.get(j.name)?.red.length).map((j) => `${j.name} (${j.conclusion})`);
    if (mute.length > 0) throw new Error(`no word of what is wrong from ${mute.join(", ")}: ${run.url}`);
    if (failed.length === 0 && run.conclusion !== "success") throw new Error(`the run ended as ${run.conclusion}: ${run.url}`);
    const says = [...told.values()];
    return {
      asked: legs,
      red: says.flatMap((t) => t.red.map(({ leg, failed, log }) => ({ leg: wholeOf(leg), failed, log: keep(leg, log) }))),
      flaky: [...new Set(says.flatMap((t) => t.flaky))],
      mended: [],
      freed: this.freed(tree, says),
    };
  }

  /** What the jobs told, by their names. */
  private async told(run: number): Promise<Map<string, Told>> {
    if ((await artifacts(run)) === 0) return new Map();
    return again(async () => {
      const dir = mkdtempSync(join(tmpdir(), "told-"));
      try {
        await ask("run", "download", String(run), "--dir", dir);
        return new Map(
          readdirSync(dir).map((name) => [
            name.replace(/^told /, ""),
            JSON.parse(readFileSync(join(dir, name, "told.json"), "utf8")) as Told,
          ]),
        );
      } finally {
        rmSync(dir, { recursive: true });
      }
    }, true);
  }

  /**
   * Each language has a judge, which takes its own line out of the same file: what is left is what all of them left. What a
   * leg asked is the number of the whole leg, so its parts say the same.
   */
  private freed(tree: string, says: Told[]): Answer["freed"] {
    const files = Map.groupBy(
      says.flatMap((t) => Object.entries(t.mended)),
      ([file]) => file,
    );
    const others = [...files.keys()].filter((file) => basename(file) !== "refused" && !isOfNumbers(file));
    if (others.length > 0) throw new Error(`the tools there mend what those here do not: ${others.join(", ")}`);
    const isRefusal = (line: string): boolean => /^[a-z]/.test(line);
    return Object.fromEntries(
      [...files].map(([file, versions]) => {
        if (isOfNumbers(file)) return [file, versions[0]?.[1] ?? null];
        const lines = this.git
          .bytes(["cat-file", "blob", `${tree}:${file}`])
          .toString()
          .split("\n");
        const has = versions.map(([, text]) => new Set(text?.split("\n")));
        const left = lines.filter((line) => !isRefusal(line) || has.every((version) => version.has(line)));
        return [file, left.some(isRefusal) ? left.join("\n") : null];
      }),
    );
  }
}

/** `corpus-ts.3of12` is a part of `corpus-ts`: here a leg is asked whole. */
const wholeOf = (leg: string): string => leg.replace(/\.\d+of\d+$/, "");
