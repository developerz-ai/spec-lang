// The queue: how many agents land on one branch without breaking it for each other. Each works in a copy of the
// repository; what a copy hands in is merged with what landed since, checked as merged, and becomes one commit.
//
// Whoever's turn it is takes the others that wait along, up to `TOGETHER` in one run: checking five together costs what
// checking one does. When that run is red, the member without which it is green is told, and the others land.
//
// Everything the queue knows is in files under the home repository's tmp/queue/, so any of those who wait can lead, and
// one that is killed leaves nothing that would hold the others up.
//
// Where the merged tree is checked says `git config queue.where`: here, or `github`, whose machines are many. The tools mend it
// here in any case, and here it is checked when GitHub gives no answer. README.md has the steps, and what they take.
import {
  appendFileSync,
  closeSync,
  copyFileSync,
  existsSync,
  mkdirSync,
  openSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { dirname, join } from "node:path";
import type { Mends } from "../gate/mends.ts";
import { readJson, writeJson } from "../lib/json.ts";
import { alive, lock, nameOf, tryLock } from "../lib/lock.ts";
import { tidy } from "../tidy.ts";
import { MACHINES, machinesFor } from "../try/turn.ts";
import { type Copy, readCopy, writeCopy } from "./copy.ts";
import { type Git, makeRepository, withoutGit } from "./git.ts";
import { farness, isGreenIn, type Known, names, type Result, refusal, STOPPED } from "./red.ts";
import { type Answer, type Base, type Remote, Unwanted } from "./remote.ts";

/**
 * What a copy hands in, from `folder`. `undo`: it means to take back what others landed. `alone`: it was in a run that was
 * red with no single one to blame. `after`: it changes what the reservation of that time is for, and waits until that has ended.
 */
export type Ticket = {
  name: string;
  folder: string;
  commit: string;
  message: string;
  by: string;
  at: number;
  undo?: true;
  alone?: true;
  after?: number;
};
/** How it ended, in words for whoever handed it in. `dropped`: nobody waited for that any more, so `status` says it. */
export type Verdict = { landed: boolean; says: string; dropped?: true };
/** What the copy in `folder` has changed, nobody else changes meanwhile. `by`: the process that hands it in, once there is one. */
export type Reservation = { name: string; folder: string; at: number; by?: string };
type Member = { ticket: Ticket; commit: string };
type Asked = Result & Partial<Pick<Answer, "freed">>;
/** The run there is; `at`: where it can be watched on GitHub. */
type Run = { id: string; of: string[]; since: string; at: string[] };
const TOGETHER = 8;
export const RESERVED_MIN = 15;
/** How often a copy is read that cannot be, a second apart: a file that vanishes under git is there or gone a moment later. */
const READS = 3;
/** So many files may go back to what they were before others changed them: that happens. More of them are an old copy's. */
const UNDONE = 3;
/** So many files a landing may take away without a word: more is a folder that was copied by halves, or is empty. */
const GONE = 200;
/** How long a test may take: of src/.config/nextest.toml. */
export const PROFILE = "landing";
const RESULT = "tmp/queue-result.json";
const CHANGED = "tmp/queue-changed";
const KNOWN = "tmp/queue-known.json";
/** The time of day. */
export const clock = (at = Date.now()): string => new Date(at).toTimeString().slice(0, 8);

export class Queue {
  /** Where the merged tree is checked. It stays from run to run, with all that was built in it. */
  readonly ground: string;
  /** Whether this process has the lock, and the runs it watches on GitHub. */
  private leads = false;
  private links: string[] = [];

  constructor(
    private readonly git: Git,
    readonly state: string,
    readonly branch: string,
    private readonly remote?: Remote,
    private readonly say: (text: string) => void = console.log,
  ) {
    this.ground = join(state, "ground");
  }

  private path = (kind: "tickets" | "verdicts" | "copies" | "index", name: string): string =>
    join(this.state, kind, kind === "index" ? name : `${name}.json`);

  /** What its runs on GitHub are called under try/, of which ci.yml knows the first word: two queues do not end each other's. */
  private get published(): string {
    return this.branch === "queue" ? "queue" : `queue-${this.branch.replaceAll("/", "-")}`;
  }

  head(): string {
    return this.git.run(["rev-parse", "--verify", `refs/heads/${this.branch}`]);
  }

  /** Those who wait, the first first. Who no longer does is dropped, and `say` is told. */
  waiting(say = this.say): Ticket[] {
    const dir = join(this.state, "tickets");
    const files = existsSync(dir) ? readdirSync(dir).filter((f) => f.endsWith(".json")) : [];
    const tickets = files.flatMap((f) => readJson<Ticket>(join(dir, f)) ?? []);
    for (const t of tickets.filter((t) => !alive(t.by))) this.drop(t, say);
    return tickets.filter((t) => alive(t.by)).sort((a, b) => a.at - b.at || (a.name < b.name ? -1 : 1));
  }

  /** What was handed in by a process that has ended would land with nobody there to be told, or to mend it. */
  private drop({ name, by, at }: Ticket, say: (text: string) => void): void {
    if (readJson<Ticket>(this.path("tickets", name))?.at !== at) return; // another one dropped it
    const says = `dropped at ${clock()}: its bin/land, process ${by.split(" ")[0]}, has ended, and nobody waits for the answer; hand it in again`;
    writeJson(this.path("verdicts", name), { landed: false, says, dropped: true } satisfies Verdict);
    rmSync(this.path("tickets", name), { force: true });
    say(`${name} was ${says}`);
  }

  /** Those that were dropped, and have neither been handed in again nor taken back. */
  private dropped(): string[] {
    const dir = join(this.state, "verdicts");
    const files = existsSync(dir) ? readdirSync(dir).filter((f) => f.endsWith(".json")) : [];
    return files.sort().flatMap((f) => {
      const verdict = readJson<Verdict>(join(dir, f));
      return verdict?.dropped ? [`${f.slice(0, -".json".length)} was ${verdict.says}`] : [];
    });
  }

  // --- a copy ---

  /** The copy as a commit on the one it stands on. */
  private snapshot(name: string, folder: string, index = name): { commit: string; copy: Copy } {
    const copy = readCopy(folder);
    if (copy?.name !== name)
      throw new Error(`${folder} does not say that it is the worktree ${name}: bin/take, in the repository, makes one`);
    const tree = this.readable(name, folder, index);
    return { commit: this.git.carry(tree, copy.base, `copy of ${name}`), copy };
  }

  /** The files of the copy as a tree, once a moment has come in which nothing writes there. */
  private readable(name: string, folder: string, index: string): string {
    for (let left = READS - 1; ; left--) {
      try {
        return this.git.read(folder, this.path("index", index));
      } catch (e) {
        if (left === 0)
          throw new Error(
            `the worktree ${name} could not be read, ${READS} times over: does something write in it, a build, a test, a formatter?\n${(e as Error).message}`,
          );
        this.say(`something writes in the worktree ${name}: it is read again`);
        Bun.sleepSync(1000);
      }
    }
  }

  /** Where the copy of that name lies, the last that was taken; nothing when there is none. */
  folder(name: string): string | undefined {
    return readJson<{ at: string }>(this.path("copies", name))?.at;
  }

  /** Makes the folder a copy that stands on the head of the branch, or brings one up to it; the files that conflict. */
  take(name: string, folder: string, home: string): string[] {
    const head = this.head();
    const standsOnHead = () => {
      this.git.stand(folder, head);
      writeCopy(folder, { home, name, base: head });
      writeJson(this.path("copies", name), { at: folder });
    };
    const index = this.path("index", name);
    if (!existsSync(folder)) {
      this.git.worktree(folder, head);
      standsOnHead();
      return [];
    }
    const { commit, copy } = this.snapshot(name, folder);
    // What was handed in and landed is on the branch, in its layout: only what came after it is the copy's own.
    const { tree, conflicts } = this.git.merge(head, commit, copy.sent);
    this.git.write(folder, index, tree);
    standsOnHead();
    return conflicts;
  }

  /** The copy as it is now, merged onto the head of the branch, as a commit: what a landing would check. */
  merged(name: string, folder: string): { commit: string; conflicts: string[] } {
    const { commit, copy } = this.snapshot(name, folder);
    const { tree, conflicts } = this.git.merge(this.head(), commit, copy.sent);
    return { commit: this.git.carry(tree, this.head(), `copy of ${name}`), conflicts };
  }

  // --- a reservation: for one that conflicts again and again, because others land while it merges. Whatever keeps clear of
  // what its copy has changed goes on landing: a queue that stands still for one costs all the others that time. ---

  /** Who has one now. One that is too old, or whose owner was killed while it handed in, holds nobody up. */
  reserved(): Reservation | undefined {
    const r = readJson<Reservation>(join(this.state, "reserved.json"));
    return r && Date.now() - r.at < RESERVED_MIN * 60_000 && (r.by === undefined || alive(r.by)) ? r : undefined;
  }

  /** Reserves what this copy has changed until it has landed or was refused; who has the reservation afterwards. */
  async reserve(name: string, folder: string): Promise<Reservation> {
    const done = await lock(join(this.state, "reserving"), () => {});
    try {
      const has = this.reserved() ?? { name, folder, at: Date.now() };
      writeJson(join(this.state, "reserved.json"), has);
      return has;
    } finally {
      done();
    }
  }

  /** Gives it back; false when it was not this copy's. */
  release(name: string): boolean {
    if (this.reserved()?.name !== name) return false;
    rmSync(join(this.state, "reserved.json"), { force: true });
    return true;
  }

  /**
   * Those that may land while somebody else holds a reservation and has not handed in yet; the others are marked, and wait
   * for its end. One meets the holder's copy when that would conflict on top of it where it does not today; where it does
   * today already, when it changes the same file.
   */
  private clearOf({ name, folder, at }: Reservation, tickets: Ticket[]): Ticket[] {
    const open = tickets.filter((t) => t.after !== at);
    if (open.length === 0) return open;
    let holder: { commit: string; copy: Copy };
    try {
      holder = this.snapshot(name, folder, "reserved");
    } catch {
      return open; // it is being written: what conflicts with it is told when it lands
    }
    const head = this.head();
    const conflicts = (onto: string): string[] => this.git.merge(onto, holder.commit, holder.copy.sent).conflicts;
    const today = conflicts(head);
    return open.filter((ticket) => {
      const merged = this.git.merge(head, ticket.commit);
      if (merged.conflicts.length > 0) return true; // with the branch itself: it is told
      const after = this.git.carry(merged.tree, head, ticket.name);
      const own = this.git.changed(head, after);
      if (!conflicts(after).some((file) => !today.includes(file) || own.includes(file))) return true;
      this.say(`${ticket.name} changes what ${name} has reserved, and waits for it`);
      writeJson(this.path("tickets", ticket.name), { ...ticket, after: at } satisfies Ticket);
      return false;
    });
  }

  /** Hands the copy in, as it is now, and waits until it has landed or was refused. */
  async land(name: string, folder: string, message: string, undo = false): Promise<Verdict> {
    if (this.waiting().some((t) => t.name === name)) throw new Error(`${name} has handed in already: ${this.status()}`);
    const { commit, copy } = this.snapshot(name, folder);
    if (this.git.treeOf(commit) === this.git.treeOf(copy.base))
      return { landed: false, says: "nothing to land: the worktree is what it stands on" };
    const gone = undo ? 0 : this.git.gone(copy.base, commit);
    if (gone > GONE)
      return {
        landed: false,
        says: `NOT landed: ${gone} files are missing in the worktree. Hand in with --undo when you mean to take them away.`,
      };
    let on: string | undefined | null = null; // the commit it was last held against
    const verdict = this.path("verdicts", name);
    rmSync(verdict, { force: true });
    const ticket: Ticket = { name, folder, commit, message, by: nameOf(process.pid), at: Date.now(), ...(undo ? { undo } : {}) };
    writeJson(this.path("tickets", name), ticket);
    const own = this.reserved();
    if (own?.name === name) writeJson(join(this.state, "reserved.json"), { ...own, by: nameOf(process.pid) } satisfies Reservation);
    let told = false;
    try {
      for (;;) {
        const now = this.known().on; // a run writes its verdicts first, and then this
        const answer = readJson<Verdict>(verdict);
        if (answer) {
          rmSync(verdict);
          return answer;
        }
        if (now !== on) {
          on = now;
          // Told now, so that the merge happens while others are tested.
          const conflict = this.conflictWithBranch(commit);
          if (conflict) return conflict;
        }
        const release = await tryLock(join(this.state, "lock"));
        if (release) {
          this.leads = true;
          try {
            // Asked again: it may have come while this waited for the lock.
            if (existsSync(verdict) || (await this.lead())) continue;
          } finally {
            this.leads = false;
            release();
          }
        }
        if (!told) this.say(`waiting: ${this.status()}`);
        told = true;
        await Bun.sleep(300);
      }
    } finally {
      rmSync(this.path("tickets", name), { force: true });
      this.release(name);
    }
  }

  /** The run there is now. */
  private running(): Run | undefined {
    return existsSync(join(this.state, "lock")) ? readJson<Run>(join(this.state, "run.json")) : undefined;
  }

  /** What this process has open on GitHub is ended: it is about to end itself. */
  leave(): void {
    if (this.leads) this.remote?.leave();
  }

  /** Verdicts are given one at a time: what lands is no longer taken back, and what is taken back does not land. */
  private settling = (): Promise<() => void> => lock(join(this.state, "settling"), () => {});

  /** Takes back what the copy handed in; what became of it. A run that has it goes on for the others. */
  async withdraw(name: string): Promise<string> {
    const settled = await this.settling();
    try {
      const ticket = this.waiting().find((t) => t.name === name);
      if (ticket === undefined) {
        const verdict = this.path("verdicts", name);
        if (readJson<Verdict>(verdict)?.dropped) rmSync(verdict, { force: true });
        return `${name} has nothing handed in`;
      }
      this.answer(ticket, { landed: false, says: "withdrawn" });
      const others = this.running()?.of ?? [];
      if (!others.includes(name)) return "withdrawn before its turn";
      return `withdrawn while it was checked${others.length > 1 ? `: the run goes on for ${others.filter((n) => n !== name).join(", ")}` : ""}`;
    } finally {
      settled();
    }
  }

  status(): string {
    const run = this.running();
    const lines = run
      ? [`${run.of.join(", ")} in one run since ${run.since}${run.at?.length ? `, on GitHub: ${run.at.join(" ")}` : ""}`]
      : ["no run"];
    const pause = this.remote?.paused();
    if (pause) lines.push(`checked here until ${clock(pause.until)}, for GitHub gave no answer: ${pause.why}`);
    const rest = this.waiting(() => {}).filter((t) => !run?.of.includes(t.name)); // `dropped` says who is not there
    if (rest.length > 0) lines.push(`then ${rest.map((t) => t.name).join(", ")}`);
    const r = this.reserved();
    if (r) lines.push(`reserved for ${r.name} since ${clock(r.at)}: who changes the same lines comes after it`);
    lines.push(...this.dropped());
    return lines.join("; ");
  }

  private conflictWithBranch(commit: string): Verdict | undefined {
    const { conflicts } = this.git.merge(this.head(), commit);
    if (conflicts.length === 0) return undefined;
    const says = `NOT landed: these files conflict with what landed since. bin/take marks the places:\n  ${conflicts.join("\n  ")}`;
    return { landed: false, says };
  }

  // --- one run, by whoever has the lock ---

  /** Whether this is what the copy still waits with: its owner may have taken the ticket back, or renewed it, or have been ended. */
  private waits = (ticket: Ticket): boolean => readJson<Ticket>(this.path("tickets", ticket.name))?.at === ticket.at && alive(ticket.by);

  private changes = ({ commit }: Member): string[] => this.git.changed(`${commit}^`, commit);

  private answer(ticket: Ticket, verdict: Verdict): void {
    if (!this.waits(ticket)) return;
    writeJson(this.path("verdicts", ticket.name), verdict);
    rmSync(this.path("tickets", ticket.name), { force: true });
  }

  /** False when there is nobody whose turn it is. */
  private async lead(): Promise<boolean> {
    const reserved = this.reserved();
    const waiting = this.waiting();
    const holder = waiting.find((t) => t.name === reserved?.name);
    const all = holder ? [holder, ...waiting.filter((t) => t !== holder)] : reserved ? this.clearOf(reserved, waiting) : waiting;
    if (all.length === 0) return false;
    endLeftovers(this.state);
    this.links = [];
    if (!this.remote?.paused()) this.remote?.leave(); // what a leader that was killed has left there
    const head = this.head();
    const candidates = all[0]?.alone ? all.slice(0, 1) : all.filter((t) => !t.alone).slice(0, TOGETHER);
    let members = await this.stack(head, candidates, true);
    if (members.length === 0) return true;
    const of = members.map((m) => m.ticket.name);
    if (of.length > 1) this.say(`in one run: ${of.join(", ")}`);

    let result = await this.whole(head, members);
    for (;;) {
      this.waiting(); // says whose process has ended meanwhile
      const still = members.filter((m) => this.waits(m.ticket));
      if (still.length === 0) return true;
      if (still.length < members.length) {
        this.say(`no longer handed in: ${of.filter((n) => !still.some((m) => m.ticket.name === n)).join(", ")}; once more without`);
        const tickets = still.map((m) => m.ticket);
        members = await this.stack(head, tickets, false);
        if (members.length === 0) return true;
        result = await this.whole(head, members);
        continue;
      }
      const added = this.newly(result);
      if (added.length === 0) {
        if (await this.move(head, members, result)) return true;
        continue;
      }
      this.say(`red: ${added.join("; ")}`);
      const branch = await this.learned(head, result);
      if (branch) {
        // It ended at what was red before: once more, with what is known now. Once more too when GitHub said what is red with
        // them and this machine what is red without: the two say nothing of each other.
        if (this.newly(result).length === 0 || (result.tree && !branch.tree)) result = await this.whole(head, members);
        continue;
      }
      const [only] = members;
      if (members.length === 1 && only) {
        this.answer(only.ticket, { landed: false, says: refusal(added, result.red) });
        return true;
      }
      const without = await this.withoutCulprits(head, members, result, added);
      if (without === undefined) {
        this.say("no single one of them: each runs alone now");
        for (const { ticket } of members) if (this.waits(ticket)) writeJson(this.path("tickets", ticket.name), { ...ticket, alone: true });
        return true;
      }
      ({ members, result } = without);
      if (members.length === 0) return true;
    }
  }

  /** Every leg a landing asks. Of several one may have to go, and then all is asked again: here the first new red is enough. */
  private async whole(head: string, members: Member[]): Promise<Result> {
    for (;;) {
      const result: Asked = await this.check(members, head, ["--landing", "--fix", ...(members.length > 1 ? [`--known=${KNOWN}`] : [])]);
      const freed = Object.entries(result.freed ?? {});
      const last = members.at(-1);
      if (freed.length === 0 || last === undefined || this.newly(result).length > 0) return result;
      for (const [file, text] of freed) {
        if (text === null) rmSync(join(this.ground, file));
        else writeFileSync(join(this.ground, file), text);
      }
      const files = freed.map(([file]) => file);
      const tree = this.mended(last, [...result.mended, ...files]);
      if (tree === result.tree) return result;
      // What the judge took out on GitHub was still in the tree that the others were asked of, and this one lands.
      this.say(`no longer refused: ${files.join(", ")}; asked again as it will land`);
      last.commit = this.git.commit(tree, `${last.commit}^`, last.ticket.message);
    }
  }

  /** The member's tree as the tools have left it in the ground. */
  private mended = (last: Member, files: string[]): string =>
    this.git.mended(this.git.treeOf(last.commit), this.ground, this.path("index", "mended"), files);

  /**
   * Merges tickets one on another onto the head. One that conflicts with the branch itself, or is red in what takes
   * seconds with nobody before it, is told at once; one that does not go with those before it waits for the next run.
   */
  private async stack(head: string, tickets: Ticket[], ask: boolean): Promise<Member[]> {
    const members: Member[] = [];
    for (const ticket of tickets) {
      if (ask && !this.waits(ticket)) continue;
      const top = members.at(-1)?.commit ?? head;
      const { tree, conflicts } = this.git.merge(top, ticket.commit);
      if (conflicts.length > 0) {
        const own = this.conflictWithBranch(ticket.commit);
        if (own) this.answer(ticket, own);
        continue;
      }
      if (tree === this.git.treeOf(top)) {
        if (top === head) this.answer(ticket, { landed: true, says: "nothing to land: the branch has all of it" });
        continue;
      }
      const member = { ticket, commit: this.git.commit(tree, top, ticket.message) };
      const secret = ask ? (this.remote?.brought(member.commit) ?? []) : [];
      if (secret.length > 0) {
        const says = `NOT landed: it is checked on GitHub, in public, and nothing of it went there, for this must not:\n  ${secret.join("\n  ")}`;
        this.answer(ticket, { landed: false, says });
        continue;
      }
      const undone = ask && !ticket.undo ? this.git.undone(member.commit) : [];
      if (undone.length > UNDONE) {
        this.answer(ticket, { landed: false, says: tooOld(undone) });
        continue;
      }
      if (ask) {
        const result = await this.gate([...members, member], head, ["--landing", "--quick", "--fix"]);
        let added = this.newly(result);
        if (added.length > 0 && members.length === 0 && (await this.learned(head, result))) added = this.newly(result);
        if (added.length > 0) {
          if (members.length === 0) this.answer(ticket, { landed: false, says: refusal(added, result.red) });
          continue;
        }
      }
      members.push(member);
    }
    return members;
  }

  private known(): Known {
    return readJson<Known>(join(this.state, "red.json")) ?? { red: [], legs: [] };
  }

  private newly({ red }: Result): string[] {
    const known = new Set(this.known().red);
    return names(red).filter((name) => !known.has(name));
  }

  /** Keeps what a run on the commit `on` says of the branch: what was red stays known until it was asked and is green. */
  private learn(on: string, result: Result): void {
    const known = this.known();
    const [legs, there] = known.on === on ? [known.legs, known.there ?? []] : [[], []];
    const { there: now = [] } = result;
    const here = result.asked.filter((leg) => !now.includes(leg));
    writeJson(join(this.state, "red.json"), {
      on,
      red: this.stillRed(result),
      legs: [...new Set([...legs, ...here, STOPPED])],
      there: [...new Set([...there, ...now])],
    } satisfies Known);
  }

  private stillRed(result: Result): string[] {
    const still = this.known().red.filter((name) => !isGreenIn(result, name));
    return [...new Set([...still, ...names(result.red)])].sort();
  }

  /**
   * Whoever moves the branch without this queue may leave something red on it, and so may a landing in a leg it was not
   * asked in: that is no fault of the copy that finds it. So before a copy is told, the branch is asked these legs by
   * itself, where they were red, once for every commit; nothing when it had been.
   */
  private async learned(head: string, { red, tree }: Result): Promise<Result | undefined> {
    const { on, legs, there = [] } = this.known();
    const asked = on === head ? (tree ? [...there, STOPPED] : legs) : [];
    const open = [...new Set(red.map((r) => r.leg))].filter((leg) => !asked.includes(leg));
    if (open.length === 0) return undefined;
    this.say(`nobody has asked yet whether ${open.join(", ")} is red on ${this.branch} itself, at ${head.slice(0, 9)}: asked now`);
    const args = ["--landing", ...open.filter((leg) => leg !== STOPPED)];
    // What is green here says nothing of what was red there: GitHub is asked again.
    const itself = tree || open.includes(STOPPED) ? await this.check([], head, args, ["--force"]) : await this.gate([], head, args);
    const stopped = itself.red.find((r) => r.leg === STOPPED);
    if (stopped) throw new Error(`bin/check stopped on ${this.branch} itself, before it could say what is red: ${stopped.log}`);
    this.learn(head, itself);
    this.say(itself.red.length > 0 ? `red already: ${names(itself.red).join("; ")}` : "it is green");
    return itself;
  }

  /** What is red with these members: on GitHub's machines, or here when they give no answer. `there`: more to ask by for them. */
  private async check(members: Member[], head: string, args: string[], there: string[] = []): Promise<Asked> {
    this.links = [];
    const { remote } = this;
    if (remote === undefined) return this.gate(members, head, args);
    const pause = remote.paused();
    if (pause) return this.gate(members, head, args, `checked here, for GitHub gave no answer: ${pause.why}`);
    try {
      const planned = await this.plan(members, head, [...args, ...there]);
      if (!planned.due?.length) return planned;
      const ask = async (plan: Result) => {
        const base = await remote.ready(head, () => this.isWanted(members));
        return this.elsewhere(remote, base, members, head, plan, this.published);
      };
      let answer: Result & Answer = await ask(planned);
      const stops = () => answer.red.some((r) => r.leg === STOPPED);
      if (stops() || (args.includes("--fix") && answer.red.some((r) => planned.later.includes(r.leg)))) {
        // Now it is worth building the toolchain here: it mends what is red there, or does not build here either.
        const mended = await this.gate(members, head, [...args, ...there, "--list"]);
        if (mended.due === undefined) return mended;
        if (stops()) throw new Error("it builds here, and not there");
        const last = members.at(-1);
        if (last && this.mended(last, mended.mended) !== answer.tree) {
          this.say("the tools have mended what was red: asked again as it will land");
          answer = { ...(await ask(mended)), built: true };
          if (stops()) throw new Error("it builds here, and not there");
        }
      }
      const green = (answer.there ?? []).filter((leg) => !answer.red.some((r) => r.leg === leg));
      if (Object.keys(answer.freed).length === 0 && green.length > 0) this.remember(green);
      return answer;
    } catch (e) {
      this.links = [];
      if (e instanceof Unwanted) return { asked: [], red: [{ leg: STOPPED, failed: [], log: "" }], mended: [] };
      return this.gate(members, head, args, this.alone(e as Error));
    }
  }

  /**
   * What is due with these members, once the tools have mended what they can in seconds. `later`: legs that only a built
   * toolchain mends. That takes minutes of this machine, and most landings need none of it: their legs say so when they are red.
   */
  private async plan(members: Member[], head: string, args: string[]): Promise<Result & { later: string[] }> {
    this.lay(members, head);
    const { exitCode, stdout, stderr } = Bun.spawnSync(["bun", "scripts/gate/mends.ts"], { cwd: this.ground, env: ofGround() });
    if (exitCode !== 0) throw new Error(`scripts/gate/mends.ts: ${stderr.toString().trim()}`);
    const { now, built } = JSON.parse(stdout.toString()) as Mends;
    const flags = args.filter((a) => a.startsWith("-"));
    const named = args.filter((a) => !a.startsWith("-"));
    const of = (legs: string[]) => (named.length > 0 ? legs.filter((leg) => named.includes(leg)) : legs);
    const lost = named.filter((leg) => !now.includes(leg) && !built.includes(leg));
    if (lost.length > 0) throw new Error(`scripts/gate/mends.ts knows no leg ${lost.join(", ")}`);
    const none: Result = { asked: [], red: [], mended: [], due: [] };
    const first = of(now).length > 0 ? await this.run(members, head, [...of(now), ...flags, "--list"]) : none;
    if (first.due === undefined) return { ...first, later: [] };
    const second =
      of(built).length > 0 ? await this.run(members, head, [...of(built), ...flags.filter((f) => f !== "--fix"), "--list"]) : none;
    if (second.due === undefined) return { ...second, later: [] };
    const both = { asked: [...first.asked, ...second.asked], red: [], mended: first.mended, due: [...first.due, ...second.due] };
    if (both.asked.length + both.due.length === 0) throw new Error("no leg was found to ask: that is no green");
    return { ...both, later: built };
  }

  /** GitHub gave no answer: it is left alone for a while, and why is said. */
  private alone({ message }: Error): string {
    this.remote?.pause(message);
    const says = `checked here, for GitHub gave no answer: ${message}`;
    this.say(says);
    return says;
  }

  /** Asks GitHub the legs that are due of the tree as the tools have left it in the ground. */
  private async elsewhere(
    remote: Remote,
    base: Base,
    members: Member[],
    head: string,
    { asked, mended, due = [] }: Result,
    name: string,
    wanted = () => this.isWanted(members),
  ): Promise<Answer & { tree: string }> {
    const last = members.at(-1);
    const tree = last ? this.mended(last, mended) : this.git.treeOf(head);
    const of = this.of(members);
    const log = join(this.state, "logs", of);
    const began = Date.now();
    const note = (text: string) => appendFileSync(`${log}.log`, `${text}\n`);
    note(`asked on GitHub: ${due.join(" ")}`);
    const answer = await remote.ask(base, { name, tree, legs: due, logs: log }, wanted, (url) => {
      note(url);
      this.say(`${of.replaceAll("+", ", ")} on GitHub: ${url}`);
      this.links.push(url);
      const run = readJson<Run>(join(this.state, "run.json"));
      if (run) writeJson(join(this.state, "run.json"), { ...run, at: this.links } satisfies Run);
    });
    note(`${answer.red.length > 0 ? `red: ${names(answer.red).join("; ")}` : "green"}, after ${Math.round((Date.now() - began) / 1000)} s`);
    return { ...answer, asked: [...asked, ...answer.asked], there: answer.asked, mended, tree };
  }

  /** Legs that were green elsewhere on what lies in the ground are green here too. */
  private remember(legs: string[]): void {
    const { exitCode, stderr } = Bun.spawnSync([join(this.ground, "bin/check"), ...legs, "--green"], { cwd: this.ground, env: ofGround() });
    if (exitCode !== 0) this.say(`what is green on GitHub is not remembered here: ${stderr.toString().trim()}`);
  }

  private isWanted = (members: Member[]): boolean => members.length === 0 || members.some((m) => this.waits(m.ticket));

  /** How the logs of a run with these members are called. */
  private of = (members: Member[]): string =>
    members.length > 0 ? members.map((m) => m.ticket.name).join("+") : this.branch.replaceAll("/", "-");

  /** Puts the last member's tree into the ground and asks `bin/check` there what is red. `why`: the first line of its log. */
  private gate(members: Member[], head: string, args: string[], why = ""): Promise<Result> {
    this.lay(members, head);
    return this.run(members, head, args, why);
  }

  private lay(members: Member[], head: string): void {
    const index = this.path("index", "ground");
    const top = members.at(-1)?.commit ?? head;
    mkdirSync(this.ground, { recursive: true });
    // The gate asks git for its files, so the ground is a repository of its own.
    makeRepository(this.ground);
    this.git.read(this.ground, index); // what the run before left there must not look unchanged to git
    this.git.write(this.ground, index, this.git.treeOf(top));
    for (const dir of this.git.leftOver(this.ground, index, "pocs")) rmSync(join(this.ground, dir), { recursive: true });
  }

  /** Asks `bin/check` in the ground, with what lies there. */
  private async run(members: Member[], head: string, args: string[], why = ""): Promise<Result> {
    const top = members.at(-1)?.commit ?? head;
    const run = crypto.randomUUID();
    const of = members.length > 0 ? members.map((m) => m.ticket.name) : [this.branch.replaceAll("/", "-")];
    writeJson(join(this.state, "run.json"), { id: run, of, since: clock(), at: this.links } satisfies Run);
    const result = join(this.ground, RESULT);
    mkdirSync(dirname(result), { recursive: true });
    rmSync(result, { force: true });
    writeFileSync(join(this.ground, CHANGED), this.git.changed(head, top).join("\n"));
    writeJson(join(this.ground, KNOWN), this.known().red);
    const log = join(this.state, "logs", `${this.of(members)}.log`);
    mkdirSync(dirname(log), { recursive: true });
    writeFileSync(log, why && `${why}\n`); // written over, a longer one of an earlier run would keep its end
    // The branch by itself changes nothing, and every leg is asked of it.
    const files = members.length > 0 ? ["--changed", CHANGED] : [];
    const out = openSync(log, "a");
    const child = Bun.spawn([join(this.ground, "bin/check"), ...args, "--front", "--result", RESULT, ...files], {
      cwd: this.ground,
      // A test that is red once and then green is the doing of a machine with much else to do; the landing says which.
      // No server compiles for it: that would run outside the group in front.
      env: { ...ofGround(), [MARK]: run, NEXTEST_PROFILE: PROFILE, NEXTEST_RETRIES: "1", RUSTC_WRAPPER: "" },
      stdin: "ignore",
      stdout: out,
      stderr: out,
    });
    closeSync(out);
    // When nobody waits for it any more, those behind them do not have to wait for its end either.
    const wanted = setInterval(() => {
      if (!this.isWanted(members)) endLeftovers(this.state);
    }, 1000);
    const code = await child.exited;
    clearInterval(wanted);
    endLeftovers(this.state); // of the legs that a red one ended
    const said = readJson<Result>(result);
    // The next run writes these logs anew, so what is red now is kept where whoever is told can read it.
    if (said) return { ...said, red: said.red.map((r) => ({ ...r, log: this.kept(r.log, `${this.of(members)}.${r.leg}.log`) })) };
    if (code === 0) throw new Error("bin/check ended green and wrote no result");
    return { asked: [], red: [{ leg: STOPPED, failed: [], log }], mended: [] };
  }

  private kept(log: string, name: string): string {
    if (!existsSync(log)) return log;
    copyFileSync(log, join(this.state, "logs", name));
    return join(this.state, "logs", name);
  }

  /**
   * The members without those that make them red, which are told, and what a run without them says; undefined when it is no
   * single one. Each is left out by itself: whoever is left out is to blame for what is green then. Those whose files or
   * programs the failure names are asked first, and of what is green without either of two the first is told.
   */
  private async withoutCulprits(
    head: string,
    members: Member[],
    { red, built }: Result,
    added: string[],
  ): Promise<{ members: Member[]; result: Result } | undefined> {
    const far = farness(added, red);
    const suspects = members.toSorted((a, b) => far(this.changes(a)) - far(this.changes(b)));
    const legs = [...new Set(red.map((r) => r.leg))].filter((leg) => leg !== STOPPED);
    // What does not build is found out here, a minute each.
    if (this.remote && !this.remote.paused() && legs.length === new Set(red.map((r) => r.leg)).size) {
      try {
        return await this.sideBySide(this.remote, head, members, suspects, legs, red, added, built);
      } catch (e) {
        if (e instanceof Unwanted) return { members: [], result: { asked: [], red: [], mended: [] } };
        this.alone(e as Error);
      }
    }
    return this.oneByOne(head, members, suspects, legs, red, added);
  }

  /** The others, merged without this one; nothing when some of them do not go without it. */
  private async without(suspect: Member, members: Member[], head: string): Promise<Member[] | undefined> {
    const others = members.filter((m) => m !== suspect).map((m) => m.ticket);
    const rest = await this.stack(head, others, false);
    // Whoever is in a run stays in it while it is searched: with two left out, what is green says nothing about one of them.
    if (rest.length < others.length) return undefined;
    this.say(`without ${suspect.ticket.name}?`);
    return rest;
  }

  private blame(suspect: Member, its: string[], red: Result["red"]): void {
    this.answer(suspect.ticket, { landed: false, says: `${refusal(its, red)}\nWithout yours these are green.` });
  }

  /**
   * Here one is left out at a time, and the first that is to blame ends the search. The rest of what was red is somebody
   * else's, and so is what comes to light when nothing is left of it and every leg is asked again: a leg that ended the run
   * had kept others from being asked at all.
   */
  private async oneByOne(
    head: string,
    members: Member[],
    suspects: Member[],
    legs: string[],
    red: Result["red"],
    added: string[],
  ): Promise<{ members: Member[]; result: Result } | undefined> {
    // By name, and not only where a landing asks for it: what a leg reads is more than that, and any of them may have changed it.
    const again = legs.length > 0 ? legs : ["--landing"];
    for (const suspect of suspects) {
      const rest = await this.without(suspect, members, head);
      if (rest === undefined) continue;
      // One that does not build either says so sooner here than there.
      if (this.remote && legs.length === 0 && !(await this.gate(rest, head, [...again, "--fix", "--list"])).due) continue;
      const now = await this.check(rest, head, [...again, "--fix"]);
      if (now.red.some((r) => r.leg === STOPPED)) continue;
      const its = added.filter((name) => name === STOPPED || isGreenIn(now, name));
      if (its.length === 0) continue;
      this.blame(suspect, its, red);
      return { members: rest, result: this.newly(now).length > 0 ? now : await this.whole(head, rest) };
    }
    return undefined;
  }

  /** On GitHub as many are left out at the same time, each by itself, as there are machines for; every one to blame is told. */
  private async sideBySide(
    remote: Remote,
    head: string,
    members: Member[],
    suspects: Member[],
    legs: string[],
    red: Result["red"],
    added: string[],
    built?: true,
  ): Promise<{ members: Member[]; result: Result } | undefined> {
    let open = added;
    const culprits: Member[] = [];
    const atOnce = Math.max(1, Math.floor(MACHINES / machinesFor(legs)));
    const base = await remote.ready(head, () => this.isWanted(members));
    for (let i = 0; i < suspects.length && open.length > 0; i += atOnce) {
      this.links = [];
      let goesOn = true;
      const runs: { suspect: Member; now: Promise<Result> }[] = [];
      try {
        for (const [n, suspect] of suspects.slice(i, i + atOnce).entries()) {
          const rest = await this.without(suspect, members, head);
          if (rest === undefined) continue;
          // Asked there also what is green here: it is held against what was red there. As far as that was mended, so is this.
          const how = [...legs, "--fix", "--force"];
          const planned = built ? await this.gate(rest, head, [...how, "--list"]) : await this.plan(rest, head, how);
          if (planned.red.length > 0) continue; // it does not build
          const wanted = () => goesOn && this.isWanted(rest);
          const now = this.elsewhere(remote, base, rest, head, planned, `${this.published}-${n + 1}`, wanted);
          now.catch(() => {}); // it is heard below, when its turn comes
          runs.push({ suspect, now });
        }
        for (const { suspect, now } of runs) {
          const said = await now;
          if (said.red.some((r) => r.leg === STOPPED)) continue;
          const its = open.filter((name) => isGreenIn(said, name));
          if (its.length === 0) continue;
          this.blame(suspect, its, red);
          culprits.push(suspect);
          open = open.filter((name) => !its.includes(name));
          if (open.length === 0) break;
        }
      } catch (e) {
        if (culprits.length === 0) throw e;
        this.alone(e as Error); // what is still red comes up again without those who are told
        break;
      } finally {
        goesOn = false;
        await Promise.allSettled(runs.map((r) => r.now));
      }
    }
    if (culprits.length === 0) return undefined;
    const left = members.filter((m) => !culprits.includes(m)).map((m) => m.ticket);
    const rest = await this.stack(head, left, false);
    return { members: rest, result: rest.length > 0 ? await this.whole(head, rest) : { asked: [], red: [], mended: [] } };
  }

  /**
   * The branch takes the members, a commit each; what the tools mended goes into the last one, and nothing else that lies in
   * the ground: what a test left there nobody has handed in. False when one was taken back.
   */
  private async move(head: string, members: Member[], result: Result): Promise<boolean> {
    const settled = await this.settling();
    try {
      if (!members.every((m) => this.waits(m.ticket))) return false;
      this.landed(head, members, result);
      return true;
    } finally {
      settled();
    }
  }

  private landed(head: string, members: Member[], result: Result): void {
    const { mended, flaky = [] } = result;
    const last = members.at(-1) as Member;
    const tree = result.tree ?? this.mended(last, mended);
    const left = this.git.changed(tree, this.git.read(this.ground, this.path("index", "ground")));
    if (tree !== this.git.treeOf(last.commit)) last.commit = this.git.commit(tree, `${last.commit}^`, last.ticket.message);
    const moved = this.git.ask(["update-ref", `refs/heads/${this.branch}`, last.commit, head]);
    if (!moved.ok) {
      this.say(`${this.branch} moved meanwhile: once more, on what it is now`);
      return;
    }
    const of = members.map((m) => m.ticket.name);
    const known = this.stillRed(result);
    for (const { ticket, commit } of members) {
      const copy = readCopy(ticket.folder);
      if (copy) writeCopy(ticket.folder, { ...copy, sent: ticket.commit });
      const size = this.git.run(["diff", "--shortstat", `${commit}^`, commit]);
      const [title = ""] = ticket.message.split("\n");
      appendFileSync(
        join(this.state, "landed.log"),
        `${new Date().toISOString().slice(0, 19)} ${ticket.name} ${commit.slice(0, 9)} ${title}\n`,
      );
      const together = of.length > 1 ? `, checked in one run with ${of.filter((n) => n !== ticket.name).join(", ")}` : "";
      const says = [`landed on ${this.branch} as ${commit.slice(0, 9)}: ${size}${together}`];
      if (flaky.length > 0) says.push(`green only when repeated: ${flaky.join(", ")}`);
      if (left.length > 0) says.push(`a test wrote into the repository it runs in, which did not land: ${left.join(", ")}`);
      if (known.length > 0) says.push(`red on ${this.branch} before it and still: ${known.join("; ")}`);
      this.answer(ticket, { landed: true, says: says.join("\n") });
    }
    this.learn(last.commit, result);
    // Nobody else builds there while this has the lock: what the next landing does not read can go at once.
    tidy(join(this.ground, "src/target"), { minutes: 0 });
  }
}

function tooOld(undone: { file: string; by: string }[]): string {
  const some = undone.slice(0, 6).map(({ file, by }) => `  ${file}, which ${by} changed`);
  return `NOT landed: ${undone.length} files would go back to exactly what they were before others changed them:
${some.join("\n")}
The copy holds files that are older than what it stands on. Give those back (bin/take <name> makes a copy to compare with), or
hand in with --undo when you mean to take back what others landed.`;
}

/** The environment of the gate there: what is said to this process of a toolchain or of a repository is not about that tree. */
function ofGround(): Record<string, string | undefined> {
  const { SPEC_LANG: _, CARGO_TARGET_DIR: __, GH_REPO: ___, ...env } = withoutGit();
  return env;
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
