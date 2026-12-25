// The queue on GitHub's machines: a merged tree goes there as bin/try sends one, and what its jobs tell (scripts/gate/told.ts)
// is what `bin/check --result` says here. Whatever keeps GitHub from an answer is an error, and then this machine is asked.
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join } from "node:path";
import type { Told } from "../gate/told.ts";
import { readJson, writeJson } from "../lib/json.ts";
import { ask, jobLog, POLL_MS, patience } from "../pr/gh.ts";
import { failure } from "../pr/state.ts";
import { brought, Git, scan, tryRef } from "../try/git.ts";
import { artifacts, cancel, dispatch, found, type Job, jobs, pullRef, type Run, runOf } from "../try/github.ts";
import { turn } from "../try/turn.ts";
import { type Result, STOPPED } from "./red.ts";

/** So long a run waits for pull requests, 15 minutes, and so long it may take from then on, 30: here it would take 12 to 45. */
const [WAITS_MS, TAKES_MS] = [30 * POLL_MS, 60 * POLL_MS];
const minutes = (ms: number): string => `${Math.round(ms / 6000) / 10} minutes`;
/** So long GitHub is left alone after it gave no answer. */
const PAUSE_MIN = 15;
/** Jobs that only speak of the others. */
const REPORTING = ["check", "stop"];

/** What a run stands on: the published branch that is nearest, and the ref whose green verdicts count. */
export type Base = { at: string; verdicts: string };
/** `name`: of its branch, under try/; `logs`: how the names of its logs begin. */
export type Order = { name: string; tree: string; legs: string[]; logs: string };
/** `freed`: programs' files of what they refuse, as the judge left them after lines that no longer hold; null for none left. */
export type Answer = Result & { freed: Record<string, string | null> };
type Open = { ref: string; sha: string; run?: number };

/** Nobody waits for the answer any more. */
export class Unwanted extends Error {}

export class Remote {
  private readonly git: Git;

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

  /** Why GitHub is left alone now, and until when. */
  paused(): { why: string; until: number } | undefined {
    const pause = readJson<{ why: string; until: number }>(join(this.state, "github.json"));
    return pause && Date.now() < pause.until ? pause : undefined;
  }

  pause(why: string): void {
    writeJson(join(this.state, "github.json"), { why, until: Date.now() + PAUSE_MIN * 60_000 });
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
    patience.waits = false;
  }

  /** Between two questions; it ends the run that nobody waits for, and one that has no end. */
  private async rest(wanted: () => boolean, until: number, why: string): Promise<void> {
    for (const next = Date.now() + POLL_MS; Date.now() < next; await Bun.sleep(Math.min(POLL_MS, 1000)))
      if (!wanted()) throw new Unwanted();
    if (Date.now() > until) throw new Error(why);
  }

  /** What a run on this commit stands on, once no pull request waits for a machine. */
  async ready(head: string, wanted: () => boolean): Promise<Base> {
    this.login();
    const { branch, at } = this.git.nearest(head);
    const verdicts = await pullRef(branch);
    const until = Date.now() + WAITS_MS;
    await turn("", undefined, this.say, () => this.rest(wanted, until, `pull requests had the machines for ${minutes(WAITS_MS)}`));
    return { at, verdicts };
  }

  /** Asks these legs of the tree; `onRun` hears where that can be watched. */
  async ask({ at, verdicts }: Base, order: Order, wanted: () => boolean, onRun: (url: string) => void): Promise<Answer> {
    const ref = tryRef(order.name);
    const sha = this.git.onto(at, order.tree, ref);
    const hits = scan(this.git, at, sha);
    if (hits.length > 0) throw new Error(`nothing was pushed, for this must not be published:\n  ${hits.join("\n  ")}`);
    const own: Open = { ref, sha };
    this.note(own);
    try {
      this.git.run("push", "--quiet", "--force", "origin", `${sha}:${ref}`);
      await dispatch("ci.yml", ref.replace("refs/heads/", ""), { scratch: "false", legs: order.legs.join(" "), verdicts });
      const run = await found("ci.yml", sha);
      own.run = run.id;
      this.note(own);
      onRun(run.url);
      const ended = await this.ended(run, wanted);
      own.run = undefined;
      return await this.read(ended.run, ended.jobs, order);
    } finally {
      this.close(own);
    }
  }

  private async ended(run: Run, wanted: () => boolean): Promise<{ run: Run; jobs: Job[] }> {
    const until = Date.now() + TAKES_MS;
    for (;;) {
      const all = await jobs(run.id);
      if (all.length > 0 && all.every((j) => j.status === "completed")) {
        const now = await runOf(run.id);
        if (now.done) return { run: now, jobs: all };
      }
      await this.rest(wanted, until, `no end after ${minutes(TAKES_MS)}: ${run.url}`);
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
  }

  /** Each language has a judge, which takes its own line out of the same file: what is left is what all of them left. */
  private freed(tree: string, says: Told[]): Answer["freed"] {
    const files = Map.groupBy(
      says.flatMap((t) => Object.entries(t.mended)),
      ([file]) => file,
    );
    const others = [...files.keys()].filter((file) => basename(file) !== "refused");
    if (others.length > 0) throw new Error(`the tools there mend what those here do not: ${others.join(", ")}`);
    const isRefusal = (line: string): boolean => /^[a-z]/.test(line);
    return Object.fromEntries(
      [...files].map(([file, versions]) => {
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
