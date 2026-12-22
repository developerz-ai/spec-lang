// The queue: how many agents land on one branch without breaking it for each other. Each works in a copy of the
// repository; what a copy hands in is merged with what landed since, checked as merged, and becomes one commit.
//
// Whoever's turn it is takes the others that wait along, up to `TOGETHER` in one run: checking five together costs what
// checking one does. When that run is red, the member without which it is green is told, and the others land.
//
// Everything the queue knows is in files under the home repository's tmp/queue/, so any of those who wait can lead, and
// one that is killed leaves nothing that would hold the others up.
import { appendFileSync, copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { redIn, tells } from "../gate/again.ts";
import { alive, nameOf, tryLock } from "../lib/lock.ts";
import { tidy } from "../tidy.ts";
import { type Git, withoutGit } from "./git.ts";

/** What a copy hands in. `alone`: it was in a run that was red with no single one to blame. */
export type Ticket = { name: string; commit: string; message: string; by: string; at: number; alone?: true };
/** How it ended, in words for whoever handed it in. */
export type Verdict = { landed: boolean; says: string };
/** Where a copy lies, on which commit it stands, and what it handed in that has landed since. */
export type Copy = { at: string; base: string; sent?: string };
type Member = { ticket: Ticket; commit: string };
/** As `bin/check --result` writes it. */
type Red = { leg: string; failed: string[]; log: string };
type Result = { asked: string[]; red: Red[]; flaky?: string[] };
/** What is red on the branch itself at the commit `on`, of these legs; without `legs` every one was asked there. */
type Known = { on?: string; red: string[]; legs?: string[] };

const TOGETHER = 5;
const RESULT = "tmp/queue-result.json";
const CHANGED = "tmp/queue-changed";
const KNOWN = "tmp/queue-known.json";
/** Names that say nothing about whose file a failure speaks of. */
const COMMON = /^(README\.md|(mod|lib|main|tests|index)\.\w+)$/;

const readJson = <T>(path: string): T | undefined => (existsSync(path) ? (JSON.parse(readFileSync(path, "utf8")) as T) : undefined);

/** A file that is there whole or not at all, whenever its writer is killed. */
function writeJson(path: string, value: unknown): void {
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(`${path}.new-${process.pid}`, JSON.stringify(value));
  renameSync(`${path}.new-${process.pid}`, path);
}

const names = (red: Red[]): string[] => red.flatMap(redIn).sort();

export class Queue {
  /** Where the merged tree is checked. It stays from run to run, with all that was built in it. */
  readonly ground: string;

  constructor(
    private readonly git: Git,
    readonly state: string,
    readonly branch: string,
    private readonly say: (text: string) => void = console.log,
  ) {
    this.ground = join(state, "ground");
  }

  private path = (kind: "tickets" | "verdicts" | "copies" | "index", name: string): string =>
    join(this.state, kind, kind === "index" ? name : `${name}.json`);

  head(): string {
    return this.git.run(["rev-parse", "--verify", `refs/heads/${this.branch}`]);
  }

  /** Those who wait, the first first. A ticket whose owner is gone waits for nobody. */
  waiting(): Ticket[] {
    const dir = join(this.state, "tickets");
    const files = existsSync(dir) ? readdirSync(dir).filter((f) => f.endsWith(".json")) : [];
    const tickets = files.flatMap((f) => readJson<Ticket>(join(dir, f)) ?? []);
    for (const t of tickets.filter((t) => !alive(t.by))) rmSync(this.path("tickets", t.name), { force: true });
    return tickets.filter((t) => alive(t.by)).sort((a, b) => a.at - b.at || (a.name < b.name ? -1 : 1));
  }

  // --- a copy ---

  /** The copy as a commit on the one it stands on. */
  private snapshot(name: string, folder: string): { commit: string; copy: Copy } {
    const copy = readJson<Copy>(this.path("copies", name));
    if (!copy) throw new Error(`${folder} is no copy of this queue: bin/take ${name}, in the repository, makes one`);
    const tree = this.git.read(folder, this.path("index", name));
    return { commit: this.git.carry(tree, copy.base, `copy of ${name}`), copy };
  }

  /** Where the copy of that name lies; nothing when there is none. */
  folder(name: string): string | undefined {
    return readJson<Copy>(this.path("copies", name))?.at;
  }

  /** Knows a folder as a copy from now on, whoever has made it. */
  adopt(name: string, copy: Copy): void {
    writeJson(this.path("copies", name), copy);
  }

  /** Makes the folder a copy that stands on the head of the branch, or brings one up to it; the files that conflict. */
  take(name: string, folder: string): string[] {
    const head = this.head();
    const index = this.path("index", name);
    if (!existsSync(folder)) {
      mkdirSync(folder, { recursive: true });
      this.git.write(folder, index, head);
      this.adopt(name, { at: folder, base: head });
      return [];
    }
    const { commit, copy } = this.snapshot(name, folder);
    // What was handed in and landed is on the branch, in its layout: only what came after it is the copy's own.
    const { tree, conflicts } = this.git.merge(head, commit, copy.sent);
    this.git.write(folder, index, tree);
    this.adopt(name, { at: folder, base: head });
    return conflicts;
  }

  /** The copy as it is now, merged onto the head of the branch, as a commit: what a landing would check. */
  merged(name: string, folder: string): { commit: string; conflicts: string[] } {
    const { commit, copy } = this.snapshot(name, folder);
    const { tree, conflicts } = this.git.merge(this.head(), commit, copy.sent);
    return { commit: this.git.carry(tree, this.head(), `copy of ${name}`), conflicts };
  }

  /** Hands the copy in, as it is now, and waits until it has landed or was refused. */
  async land(name: string, folder: string, message: string): Promise<Verdict> {
    const { commit, copy } = this.snapshot(name, folder);
    if (this.git.treeOf(commit) === this.git.treeOf(copy.base))
      return { landed: false, says: "nothing to land: the copy is what it stands on" };
    const verdict = this.path("verdicts", name);
    rmSync(verdict, { force: true });
    writeJson(this.path("tickets", name), { name, commit, message, by: nameOf(process.pid), at: Date.now() } satisfies Ticket);
    let told = false;
    try {
      for (;;) {
        const answer = readJson<Verdict>(verdict);
        if (answer) {
          rmSync(verdict);
          return answer;
        }
        const release = await tryLock(join(this.state, "lock"));
        if (release) {
          try {
            if (!existsSync(verdict)) await this.lead();
          } finally {
            release();
          }
          continue;
        }
        if (!told) this.say(`waiting: ${this.status()}`);
        told = true;
        await Bun.sleep(300);
      }
    } finally {
      rmSync(this.path("tickets", name), { force: true });
    }
  }

  status(): string {
    const run = readJson<{ of: string[]; since: string }>(join(this.state, "run.json"));
    const lines = run && existsSync(join(this.state, "lock")) ? [`${run.of.join(", ")} in one run since ${run.since}`] : ["no run"];
    const rest = this.waiting().filter((t) => !run?.of.includes(t.name));
    return [...lines, ...(rest.length > 0 ? [`then ${rest.map((t) => t.name).join(", ")}`] : [])].join("; ");
  }

  // --- one run, by whoever has the lock ---

  private answer(ticket: Ticket, verdict: Verdict): void {
    writeJson(this.path("verdicts", ticket.name), verdict);
    rmSync(this.path("tickets", ticket.name), { force: true });
  }

  private async lead(): Promise<void> {
    endLeftovers(this.state);
    const head = this.head();
    const all = this.waiting();
    const candidates = all[0]?.alone ? all.slice(0, 1) : all.filter((t) => !t.alone).slice(0, TOGETHER);
    let members = await this.stack(head, candidates, true);
    if (members.length === 0) return;
    const of = members.map((m) => m.ticket.name);
    if (of.length > 1) this.say(`in one run: ${of.join(", ")}`);

    // Of several one may have to go, and then all is asked again: the first thing that is red is enough to look for it.
    const red = await this.check(members, head, ["--landing", "--fix", ...(members.length > 1 ? ["--known", KNOWN] : [])]);
    const added = this.newly(red);
    if (added.length > 0) {
      this.say(`red: ${added.join("; ")}`);
      if (await this.learned(head, red)) return; // and once more, with what is known now
      const [only] = members;
      if (members.length === 1 && only) {
        this.answer(only.ticket, { landed: false, says: refusal(added, red) });
        return;
      }
      const rest = await this.withoutCulprit(head, members, red, added);
      if (rest === undefined) {
        this.say("no single one of them: each runs alone now");
        for (const { ticket } of members) writeJson(this.path("tickets", ticket.name), { ...ticket, alone: true });
        return;
      }
      members = rest;
    }
    this.move(head, members);
  }

  /**
   * Merges tickets one on another onto the head. One that conflicts with the branch itself, or is red in what takes
   * seconds with nobody before it, is told at once; one that does not go with those before it waits for the next run.
   */
  private async stack(head: string, tickets: Ticket[], ask: boolean): Promise<Member[]> {
    const members: Member[] = [];
    for (const ticket of tickets) {
      const top = members.at(-1)?.commit ?? head;
      const { tree, conflicts } = this.git.merge(top, ticket.commit);
      if (conflicts.length > 0) {
        const own = this.git.merge(head, ticket.commit).conflicts;
        if (own.length > 0) {
          const says = `NOT landed: these files conflict with what landed since. bin/take marks the places:\n  ${own.join("\n  ")}`;
          this.answer(ticket, { landed: false, says });
        }
        continue;
      }
      if (tree === this.git.treeOf(top)) {
        if (top === head) this.answer(ticket, { landed: true, says: "nothing to land: the branch has all of it" });
        continue;
      }
      const member = { ticket, commit: this.git.commit(tree, top, ticket.message) };
      if (ask) {
        const red = await this.check([...members, member], head, ["--landing", "--quick", "--fix"]);
        const added = this.newly(red);
        if (added.length > 0) {
          if (members.length === 0 && (await this.learned(head, red))) return [];
          if (members.length === 0) this.answer(ticket, { landed: false, says: refusal(added, red) });
          continue;
        }
      }
      members.push(member);
    }
    return members;
  }

  private known(): Known {
    return readJson<Known>(join(this.state, "red.json")) ?? { red: [] };
  }

  private newly(red: Red[]): string[] {
    const known = new Set(this.known().red);
    return names(red).filter((name) => !known.has(name));
  }

  /**
   * Whoever moves the branch without this queue may leave something red on it, and so may a landing in a leg it was not
   * asked in: that is no fault of the copy that finds it. So before a copy is told, the branch is asked by itself, once
   * for every commit; false when it was known whether these legs are red there.
   */
  private async learned(head: string, red: Red[]): Promise<boolean> {
    const { on, legs } = this.known();
    if (on === head && (legs === undefined || red.every((r) => legs.includes(r.leg)))) return false;
    this.say(`nobody has asked yet what is red on ${this.branch} itself, at ${head.slice(0, 9)}: asked now`);
    const itself = await this.check([], head, ["--landing"]);
    const stopped = itself.find((r) => r.leg === STOPPED);
    if (stopped) throw new Error(`bin/check stopped on ${this.branch} itself, before it could say what is red: ${stopped.log}`);
    writeJson(join(this.state, "red.json"), { on: head, red: names(itself) } satisfies Known);
    this.say(itself.length > 0 ? `red already: ${names(itself).join("; ")}` : "nothing is");
    return true;
  }

  /** Puts the last member's tree into the ground and asks `bin/check` there what is red. */
  private async check(members: Member[], head: string, args: string[]): Promise<Red[]> {
    const index = this.path("index", "ground");
    const top = members.at(-1)?.commit ?? head;
    mkdirSync(this.ground, { recursive: true });
    // The gate asks git for its files, so the ground is a repository of its own.
    if (!existsSync(join(this.ground, ".git"))) Bun.spawnSync(["git", "init", "-q", this.ground], { env: withoutGit() });
    this.git.read(this.ground, index); // what the run before left there must not look unchanged to git
    this.git.write(this.ground, index, this.git.treeOf(top));
    for (const dir of this.git.leftOver(this.ground, index, "pocs")) rmSync(join(this.ground, dir), { recursive: true });

    const run = crypto.randomUUID();
    const of = members.length > 0 ? members.map((m) => m.ticket.name) : [this.branch.replaceAll("/", "-")];
    writeJson(join(this.state, "run.json"), { id: run, of, since: new Date().toTimeString().slice(0, 8) });
    const result = join(this.ground, RESULT);
    mkdirSync(dirname(result), { recursive: true });
    rmSync(result, { force: true });
    writeFileSync(join(this.ground, CHANGED), this.git.changed(head, top).join("\n"));
    writeJson(join(this.ground, KNOWN), this.known().red);
    const log = join(this.state, "logs", `${of.join("+")}.log`);
    mkdirSync(dirname(log), { recursive: true });
    const { SPEC_LANG: _, CARGO_TARGET_DIR: __, ...env } = withoutGit();
    // The branch by itself changes nothing, and every leg is asked of it.
    const files = members.length > 0 ? ["--changed", CHANGED] : [];
    const child = Bun.spawn([join(this.ground, "bin/check"), ...args, "--front", "--result", RESULT, ...files], {
      cwd: this.ground,
      // A test that is red once and then green is the doing of a machine with much else to do; the landing says which.
      // No server compiles for it: that would run outside the group in front.
      env: { ...env, [MARK]: run, NEXTEST_RETRIES: "1", RUSTC_WRAPPER: "" },
      stdin: "ignore",
      stdout: Bun.file(log),
      stderr: Bun.file(log),
    });
    const code = await child.exited;
    endLeftovers(this.state); // of the legs that a red one ended
    const said = readJson<Result>(result);
    // The next run writes these logs anew, so what is red now is kept where whoever is told can read it.
    if (said) return said.red.map((r) => ({ ...r, log: this.kept(r.log, `${of.join("+")}.${r.leg}.log`) }));
    if (code === 0) throw new Error("bin/check ended green and wrote no result");
    return [{ leg: STOPPED, failed: [], log }];
  }

  private kept(log: string, name: string): string {
    if (!existsSync(log)) return log;
    copyFileSync(log, join(this.state, "logs", name));
    return join(this.state, "logs", name);
  }

  /**
   * The members without the one that makes them red, which is told; undefined when it is no single one. Those whose files
   * the failure speaks of are left out first. Without the right one what was red is green; then the whole is asked again,
   * and whatever reads the same as before is known.
   */
  private async withoutCulprit(head: string, members: Member[], red: Red[], added: string[]): Promise<Member[] | undefined> {
    const logs = red.map((r) => (existsSync(r.log) ? readFileSync(r.log, "utf8") : "")).join("\n");
    const spokenOf = (m: Member): boolean => {
      const files = this.git.changed(`${m.commit}^`, m.commit).map((f) => basename(f));
      return files.some((f) => f.length > 5 && !COMMON.test(f) && logs.includes(f));
    };
    const legs = red.map((r) => r.leg).filter((leg) => leg !== STOPPED);
    for (const suspect of [...members.filter(spokenOf), ...members.filter((m) => !spokenOf(m))]) {
      const { name } = suspect.ticket;
      const others = members.filter((m) => m !== suspect).map((m) => m.ticket);
      const rest = await this.stack(head, others, false);
      if (rest.length === 0) continue;
      this.say(`without ${name}?`);
      if (this.newly(await this.check(rest, head, [...legs, "--landing", "--fix"])).length > 0) continue;
      if (this.newly(await this.check(rest, head, ["--landing", "--fix"])).length > 0) continue;
      this.answer(suspect.ticket, { landed: false, says: `${refusal(added, red)}\nWithout your copy these are green.` });
      return rest;
    }
    return undefined;
  }

  /** The branch takes the members, a commit each; what the tools mended goes into the last one. */
  private move(head: string, members: Member[]): void {
    const { asked, red, flaky = [] } = readJson<Result>(join(this.ground, RESULT)) ?? { asked: [], red: [] };
    const last = members.at(-1) as Member;
    const tree = this.git.read(this.ground, this.path("index", "ground"));
    if (tree !== this.git.treeOf(last.commit)) last.commit = this.git.commit(tree, `${last.commit}^`, last.ticket.message);
    const moved = this.git.ask(["update-ref", `refs/heads/${this.branch}`, last.commit, head]);
    if (!moved.ok) {
      this.say(`${this.branch} moved meanwhile: once more, on what it is now`);
      return;
    }
    writeJson(join(this.state, "red.json"), { on: last.commit, red: names(red), legs: [...asked, STOPPED] } satisfies Known);
    const of = members.map((m) => m.ticket.name);
    for (const { ticket, commit } of members) {
      const copy = readJson<Copy>(this.path("copies", ticket.name));
      if (copy) writeJson(this.path("copies", ticket.name), { ...copy, sent: ticket.commit } satisfies Copy);
      const size = this.git.run(["diff", "--shortstat", `${commit}^`, commit]);
      const [title = ""] = ticket.message.split("\n");
      appendFileSync(
        join(this.state, "landed.log"),
        `${new Date().toISOString().slice(0, 19)} ${ticket.name} ${commit.slice(0, 9)} ${title}\n`,
      );
      const together = of.length > 1 ? `, checked in one run with ${of.filter((n) => n !== ticket.name).join(", ")}` : "";
      const twice = flaky.length > 0 ? `\ngreen only when repeated: ${flaky.join(", ")}` : "";
      this.answer(ticket, { landed: true, says: `landed on ${this.branch} as ${commit.slice(0, 9)}: ${size}${together}${twice}` });
    }
    // Nobody else builds there while this has the lock: what the next landing does not read can go at once.
    tidy(join(this.ground, "src/target"), { minutes: 0 });
  }
}

/** bin/check ended before it could say what is red: the toolchain does not build, or the machine has no room left. */
const STOPPED = "bin/check";
const TAIL = 40;

/** What a copy is told: what is newly red, and the end of the logs that speak of it. */
export function refusal(added: string[], red: Red[]): string {
  const logs = red
    .filter((r) => existsSync(r.log) && redIn(r).some((name) => added.includes(name)))
    .map((r) => `--- ${r.log}\n${readFileSync(r.log, "utf8").trimEnd().split("\n").filter(tells).slice(-TAIL).join("\n")}`);
  const why = red.some((r) => r.leg === STOPPED)
    ? "NOT landed: bin/check stopped before it could say what is red, by the copy or by this machine:"
    : "NOT landed, red with your copy and green without it:";
  return [why, ...added.map((a) => `  ${a}`), ...logs].join("\n");
}

/** What every process that a run starts carries in its environment. */
const MARK = "SPEC_LANG_QUEUE_RUN";

/** A leader that was killed may have left its checks running, in the folder where the next ones go. */
function endLeftovers(state: string): void {
  const id = readJson<{ id: string }>(join(state, "run.json"))?.id;
  if (!id || !existsSync("/proc/self/environ")) return;
  for (const pid of readdirSync("/proc").filter((f) => /^\d+$/.test(f))) {
    try {
      if (readFileSync(`/proc/${pid}/environ`, "utf8").includes(`${MARK}=${id}`)) process.kill(Number(pid), "SIGKILL");
    } catch {
      // Another user's process, or one that ended meanwhile.
    }
  }
}
