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
  statSync,
  writeFileSync,
} from "node:fs";
import { dirname, join } from "node:path";
import type { Mends } from "../gate/mends.ts";
import { isOfNumbers } from "../gate/numbers.ts";
import { readJson, writeJson } from "../lib/json.ts";
import { alive, commandOf, holder, lock, nameOf, tryLock } from "../lib/lock.ts";
import { POLL_MS } from "../pr/gh.ts";
import { tidy } from "../tidy.ts";
import { MACHINES, machinesFor } from "../try/turn.ts";
import { type Copy, readCopy, writeCopy } from "./copy.ts";
import { type Git, makeRepository, withoutGit } from "./git.ts";
import { farness, isGreenIn, type Known, legOf, names, type Result, refusal, STOPPED } from "./red.ts";
import { type Answer, type Base, type Pause, type Remote, Unwanted } from "./remote.ts";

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
/** How it ended, in words for whoever handed it in; of one that was sent back also in a line, for whoever looks for it. */
export type Verdict = { landed: boolean; says: string; back?: Why };
/** `next`: what its worktree has to do now. */
type Why = { why: string; next: string };
/** Who was sent back, and when. `dropped`: nobody waited for the answer any more, so it is said until something is done. */
export type Back = Why & { at: number; dropped?: true };
/** What the copy in `folder` has changed, nobody else changes meanwhile. `by`: the process that hands it in, once there is one. */
export type Reservation = { name: string; folder: string; at: number; by?: string };
type Member = { ticket: Ticket; commit: string };
type Asked = Result & Partial<Pick<Answer, "freed">>;
/**
 * The run there is; `by`: the process that leads it; `at`: where it can be watched on GitHub; `waits`: until that answers again;
 * `short`: since when it waits for machines there, and who goes first; without `why` it stands in GitHub's own line.
 */
type Run = {
  id: string;
  by?: string;
  of: string[];
  since: string;
  at: string[];
  waits?: true;
  short?: { since: string; why?: string };
};

/** `later`: legs that only a built toolchain mends; `bare`: legs that build nothing; `seconds`: what each leg takes by the table. */
type Planned = Result & { later: string[]; bare: string[]; seconds: Record<string, number> };

/** GitHub was waited for: whoever has handed in by now is in one run. */
class Later extends Error {}
/** GitHub answers again, and what is left of a run here goes there. */
class Answers extends Error {}
/** Machines are short there, and this one is done with what is due before they would be free. */
class Sooner extends Error {}
/** What would be asked there cannot be said: that is a fault of what lies here, and none of GitHub's. */
class Unplanned extends Error {}
/** For less than so long, five minutes as a run gives way, what builds nothing is done here while it would wait. */
const HERE_MS = 10 * POLL_MS;
/** So long all legs take on GitHub, ten minutes: what is left here is not handed over for less. */
const THERE_MS = 20 * POLL_MS;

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
/** So long `status` says who was sent back. */
const BACK_MS = 60 * 60_000;
/** The time of day. */
export const clock = (at = Date.now()): string => new Date(at).toTimeString().slice(0, 8);

export class Queue {
  /** Where the merged tree is checked. It stays from run to run, with all that was built in it. */
  readonly ground: string;
  /** Whether this process has the lock, and the runs it watches on GitHub. */
  private leads = false;
  private links: string[] = [];
  /** Who waits to hear what the branch by itself says. */
  private askedBy: Ticket[] = [];

  constructor(
    private readonly git: Git,
    readonly state: string,
    readonly branch: string,
    private readonly remote?: Remote,
    private readonly say: (text: string) => void = console.log,
  ) {
    this.ground = join(state, "ground");
  }

  private path = (kind: "tickets" | "verdicts" | "back" | "copies" | "index", name: string): string =>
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
    const why = `its bin/land, process ${by.split(" ")[0]}, has ended, and nobody waits for the answer`;
    writeJson(this.path("back", name), { at: Date.now(), why, next: "bin/land", dropped: true } satisfies Back);
    rmSync(this.path("tickets", name), { force: true });
    say(this.back(name) ?? name);
  }

  /** What is said of the copy's last landing, when it was sent back and has not been handed in again since. */
  back(name: string): string | undefined {
    const back = readJson<Back>(this.path("back", name));
    if (!back || (!back.dropped && Date.now() - back.at > BACK_MS)) return undefined;
    return `${name} did not land, ${clock(back.at)}: ${back.why} (next: ${back.next})`;
  }

  /** Whom older scripts have dropped, in their words: they have it with the verdicts. */
  private droppedBefore(): string[] {
    const dir = join(this.state, "verdicts");
    const files = existsSync(dir) ? readdirSync(dir).filter((f) => f.endsWith(".json")) : [];
    return files.flatMap((f) => {
      const verdict = readJson<{ says: string; dropped?: true }>(join(dir, f));
      return verdict?.dropped ? [`${f.slice(0, -".json".length)} was ${verdict.says}`] : [];
    });
  }

  /** The same of every copy, the last first. */
  private allBack(): string[] {
    const dir = join(this.state, "back");
    const names = existsSync(dir) ? readdirSync(dir).flatMap((f) => (f.endsWith(".json") ? [f.slice(0, -".json".length)] : [])) : [];
    const at = (name: string): number => readJson<Back>(this.path("back", name))?.at ?? 0;
    return names.sort((a, b) => at(b) - at(a)).flatMap((name) => this.back(name) ?? []);
  }

  private sentBack(name: string, verdict: Verdict): Verdict {
    if (verdict.back) writeJson(this.path("back", name), { ...verdict.back, at: Date.now() } satisfies Back);
    return verdict;
  }

  // --- a copy ---

  /** The copy as a commit on the one it stands on. */
  private snapshot(name: string, folder: string, index = name): { commit: string; copy: Copy } {
    const known = readCopy(folder);
    if (known?.name !== name)
      throw new Error(`${folder} does not say that it is the worktree ${name}: bin/take, in the repository, makes one`);
    const tree = this.readable(name, folder, index);
    const copy = this.standing(known, folder, tree);
    return { commit: this.git.carry(tree, copy.base, `copy of ${name}`), copy };
  }

  /**
   * The copy, on a later commit of the branch where git was told to go there without bin/take: counted from the older one,
   * all that landed in between would be its own, and conflict with what came after. Only where each file that others changed
   * in between is as they left it: one that is not may be from before that, and counted from here it would take theirs back.
   */
  private standing(copy: Copy, folder: string, tree: string): Copy {
    const at = this.git.at(folder);
    const isBefore = (one: string, other: string): boolean => this.git.ask(["merge-base", "--is-ancestor", one, other]).ok;
    if (at === copy.base || !isBefore(copy.base, at) || !isBefore(at, this.head())) return copy;
    const own = new Set(this.git.changed(at, tree));
    return this.git.changed(copy.base, at).some((file) => own.has(file)) ? copy : { ...copy, base: at, sent: undefined };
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

  /** The files in which the copy differs from what it stands on. */
  changed(name: string, folder: string): string[] {
    const { commit, copy } = this.snapshot(name, folder);
    return this.git.changed(copy.base, commit);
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
    let owner: { commit: string; copy: Copy };
    try {
      owner = this.snapshot(name, folder, "reserved");
    } catch {
      return open; // it is being written: what conflicts with it is told when it lands
    }
    const head = this.head();
    const conflicts = (onto: string): string[] => this.git.merge(onto, owner.commit, owner.copy.sent).conflicts;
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
      return this.sentBack(name, {
        landed: false,
        says: `NOT landed: ${gone} files are missing in the worktree. Hand in with --undo when you mean to take them away.`,
        back: { why: `${gone} files are missing in it`, next: "bin/land --undo, when that is meant" },
      });
    let on: string | undefined | null = null; // the commit it was last held against
    const verdict = this.path("verdicts", name);
    rmSync(verdict, { force: true });
    rmSync(this.path("back", name), { force: true });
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
          if (conflict) return this.sentBack(name, conflict);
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

  /** The run there is now: one whose leader has the lock. */
  private running(): Run | undefined {
    const run = readJson<Run>(join(this.state, "run.json"));
    const by = holder(join(this.state, "lock"));
    // Older scripts do not say who leads: then it is whoever has the lock. Where nobody has it, the run is over.
    return by !== undefined && run && (run.by ?? by) === by && alive(by) ? run : undefined;
  }

  /** Who has the lock while there is no run: one of those who wait, or another program. */
  private held(waiting: Ticket[]): string {
    const path = join(this.state, "lock");
    const by = holder(path);
    if (by === undefined || !alive(by)) return "";
    const own = waiting.find((t) => t.by === by);
    if (own) return `, ${own.name} begins one`;
    const pid = Number(by.split(" ")[0]);
    const minutes = Math.round((Date.now() - (statSync(path, { throwIfNoEntry: false })?.mtimeMs ?? Date.now())) / 60_000);
    return `, for process ${pid} has the lock for ${minutes} min now: ${commandOf(pid)}`;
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
        rmSync(this.path("back", name), { force: true });
        // An answer that is there was given a moment ago, and its bin/land has yet to read it. What older scripts dropped nobody reads.
        const verdict = this.path("verdicts", name);
        if (readJson<{ dropped?: true }>(verdict)?.dropped) rmSync(verdict, { force: true });
        return `${name} has nothing handed in`;
      }
      this.answer(ticket, { landed: false, says: "withdrawn", back: { why: "withdrawn", next: "bin/land" } });
      const others = this.running()?.of ?? [];
      if (!others.includes(name)) return "withdrawn before its turn";
      return `withdrawn while it was checked${others.length > 1 ? `: the run goes on for ${others.filter((n) => n !== name).join(", ")}` : ""}`;
    } finally {
      settled();
    }
  }

  status(): string {
    const run = this.running();
    const waiting = this.waiting(() => {}); // `allBack` says who is not there
    const pause = this.remote?.paused();
    const { since, why } = run?.short ?? {};
    const where = [
      since && `waits for machines since ${since}${why ? `: ${why}` : ""}`,
      run?.at?.length ? `on GitHub: ${run.at.join(" ")}` : run?.waits ? "waits for GitHub" : !since && this.remote && "on this machine",
    ].filter(Boolean);
    const lines = [run ? [`${run.of.join(", ")} in one run since ${run.since}`, ...where].join(", ") : `no run${this.held(waiting)}`];
    if (pause) lines.push(`GitHub gave no answer, and is asked again at ${clock(pause.until)}: ${pause.why}`);
    const rest = waiting.filter((t) => (run ? !run.of.includes(t.name) : t.by !== holder(join(this.state, "lock"))));
    if (rest.length > 0) lines.push(`then ${rest.map((t) => t.name).join(", ")}`);
    const r = this.reserved();
    if (r) lines.push(`reserved for ${r.name} since ${clock(r.at)}: who changes the same lines comes after it`);
    lines.push(...this.allBack(), ...this.droppedBefore());
    return lines.join("; ");
  }

  private conflictWithBranch(commit: string): Verdict | undefined {
    const { conflicts } = this.git.merge(this.head(), commit);
    if (conflicts.length === 0) return undefined;
    const says = `NOT landed: these files conflict with what landed since. bin/take marks the places:\n  ${conflicts.join("\n  ")}`;
    return { landed: false, says, back: { why: `conflict in ${few(conflicts)}`, next: "bin/take, solve what it marks, bin/land" } };
  }

  // --- one run, by whoever has the lock ---

  /** Whether this is what the copy still waits with: its owner may have taken the ticket back, or renewed it, or have been ended. */
  private waits = (ticket: Ticket): boolean => readJson<Ticket>(this.path("tickets", ticket.name))?.at === ticket.at && alive(ticket.by);

  private changes = ({ commit }: Member): string[] => this.git.changed(`${commit}^`, commit);

  private answer(ticket: Ticket, verdict: Verdict): void {
    if (!this.waits(ticket)) return;
    writeJson(this.path("verdicts", ticket.name), this.sentBack(ticket.name, verdict));
    rmSync(this.path("tickets", ticket.name), { force: true });
  }

  /** False when there is nobody whose turn it is. */
  private async lead(): Promise<boolean> {
    try {
      return await this.round();
    } catch (e) {
      if (e instanceof Later) return true;
      throw e;
    } finally {
      rmSync(join(this.state, "run.json"), { force: true });
    }
  }

  private async round(): Promise<boolean> {
    const reserved = this.reserved();
    const waiting = this.waiting();
    const first = waiting.find((t) => t.name === reserved?.name);
    const all = first ? [first, ...waiting.filter((t) => t !== first)] : reserved ? this.clearOf(reserved, waiting) : waiting;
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
        members = await this.stack(head, ticketsOf(still), false);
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
      // Red now in a leg that the branch was asked is new, whatever else is red: nobody waits for more to be known of that.
      const [sure, open] = this.sorted(added, this.askedOf(head, result));
      if (sure.length === 0) {
        const branch = await this.learned(head, result, ticketsOf(members));
        // It ended at what was red before: once more, with what is known now. Once more too when GitHub said what is red with
        // them and this machine what is red without: the two say nothing of each other.
        if (branch && (this.newly(result).length === 0 || (result.tree && !branch.tree))) result = await this.whole(head, members);
        continue;
      }
      const [only] = members;
      if (members.length === 1 && only) {
        this.answer(only.ticket, isRed(sure, refusal(sure, result.red, open)));
        return true;
      }
      const without = await this.withoutCulprits(head, members, result, sure);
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
        const at = join(this.ground, file);
        mkdirSync(dirname(at), { recursive: true });
        if (text === null) rmSync(at);
        else writeFileSync(at, text);
      }
      const files = freed.map(([file]) => file);
      const tree = this.mended(last, [...result.mended, ...files]);
      if (tree === result.tree) return result;
      // What a job has written on GitHub was not yet in the tree that the others were asked of, and this one lands.
      this.say(`mended there: ${files.join(", ")}; asked again as it will land`);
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
        const why = `it must not be published: ${few(secret)}`;
        this.answer(ticket, { landed: false, says, back: { why, next: "take that out, bin/land" } });
        continue;
      }
      const undone = ask && !ticket.undo ? this.git.undone(member.commit) : [];
      if (undone.length > UNDONE) {
        const why = `it would take back what others changed in ${few(undone.map((u) => u.file))}`;
        this.answer(ticket, { landed: false, says: tooOld(undone), back: { why, next: "give those files back, bin/land" } });
        continue;
      }
      if (ask) {
        const result = await this.gate([...members, member], head, ["--landing", "--quick", "--fix"]);
        let added = this.newly(result);
        if (added.length > 0 && members.length === 0 && (await this.learned(head, result, [ticket]))) added = this.newly(result);
        if (added.length > 0) {
          if (members.length === 0) this.answer(ticket, isRed(added, refusal(added, result.red)));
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

  /** The legs that the branch was asked at this commit, where the result is from. */
  private askedOf(head: string, { tree }: Result): string[] {
    const { on, legs, there = [] } = this.known();
    return on === head ? (tree ? [...there, STOPPED] : legs) : [];
  }

  /** What is red in these legs, and what is red in others. */
  private sorted = (added: string[], legs: string[]): [string[], string[]] => [
    added.filter((name) => legs.includes(legOf(name))),
    added.filter((name) => !legs.includes(legOf(name))),
  ];

  /**
   * Whoever moves the branch without this queue may leave something red on it, and so may a landing in a leg it was not
   * asked in: that is no fault of the copy that finds it. So before a copy is told of nothing else, the branch is asked these
   * legs by itself, where they were red, once for every commit; nothing when it had been, or when none of `by` waits any more.
   */
  private async learned(head: string, result: Result, by: Ticket[]): Promise<Result | undefined> {
    const { red, tree } = result;
    const asked = this.askedOf(head, result);
    const open = [...new Set(red.map((r) => r.leg))].filter((leg) => !asked.includes(leg));
    if (open.length === 0) return undefined;
    this.askedBy = by;
    this.say(`nobody has asked yet whether ${open.join(", ")} is red on ${this.branch} itself, at ${head.slice(0, 9)}: asked now`);
    const args = ["--landing", ...open.filter((leg) => leg !== STOPPED)];
    // What is green here says nothing of what was red there: GitHub is asked again.
    const itself = tree || open.includes(STOPPED) ? await this.check([], head, args, ["--force"]) : await this.gate([], head, args);
    if (!this.isWanted([])) return undefined;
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
    if (pause) return this.meanwhile(remote, pause, members, head, args, there);
    try {
      const planned = await this.plan(members, head, [...args, ...there]);
      if (!planned.due?.length) return planned;
      // What was red there is asked there again, whatever is green here.
      const isSooner = there.length === 0 && this.isSooner(planned);
      const ask = async (plan: Result) => {
        const hears = (why?: string) => {
          if (why && isSooner) throw new Sooner(why);
          this.short(why);
        };
        const base = await remote.ready(head, () => this.isWanted(members), hears);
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
      // A judge that took a line out was green without it, and not of the files that lie here.
      if (Object.keys(answer.freed).every(isOfNumbers) && green.length > 0) this.remember(green);
      return answer;
    } catch (e) {
      this.links = [];
      if (e instanceof Unwanted) return { asked: [], red: [{ leg: STOPPED, failed: [], log: "" }], mended: [] };
      if (e instanceof Sooner || e instanceof Unplanned) {
        const cause = e instanceof Sooner ? "that is sooner done than machines are free on GitHub" : "nobody can say what to ask GitHub";
        const why = `checked here, for ${cause}: ${e.message}`;
        this.say(why);
        return this.gate(members, head, args, why);
      }
      return this.meanwhile(remote, this.alone(remote, e as Error), members, head, args, there);
    }
  }

  /**
   * While GitHub gives no answer. When it has said when it will, and that is sooner than this machine would be done, it is
   * waited for. Else it begins here, and what is not green yet when GitHub answers again goes there.
   */
  private async meanwhile(
    remote: Remote,
    { why, until, isKnown }: Pause,
    members: Member[],
    head: string,
    args: string[],
    there: string[],
  ): Promise<Asked> {
    // Without a plan nothing is known of how long it takes, and the gate here says what is wrong.
    const { due = [], seconds } = await this.plan(members, head, [...args, ...there]).catch((e) => {
      if (e instanceof Unplanned) return { due: [], seconds: {} };
      throw e;
    });
    if (isKnown && this.takes(due, seconds) > until - Date.now()) {
      this.say(`waits for GitHub until ${clock(until)}, for it would take longer here: ${why}`);
      this.notes({ waits: true });
      while (Date.now() < until && this.isWanted(members)) await Bun.sleep(Math.min(POLL_MS, 1000));
      throw new Later();
    }
    this.say(`checked here, for GitHub gave no answer: ${why}`);
    const began = Date.now();
    const isBack = async () => !remote.paused() && this.takes(this.open(due, began), seconds) > THERE_MS && (await remote.isBack());
    try {
      return await this.gate(members, head, args, `checked here, for GitHub gave no answer: ${why}`, isBack);
    } catch (e) {
      if (!(e instanceof Answers)) throw e;
      this.say(`GitHub answers again, and is asked what is not green yet`);
      return this.check(members, head, args, there);
    }
  }

  /** More of the run there is, for `status`. */
  private notes(more: Partial<Run>): void {
    const run = readJson<Run>(join(this.state, "run.json"));
    if (run) writeJson(join(this.state, "run.json"), { ...run, ...more } satisfies Run);
  }

  /** The run waits for machines, for this reason; without one it no longer does. */
  private short(why?: string): void {
    const since = readJson<Run>(join(this.state, "run.json"))?.short?.since ?? clock();
    this.notes({ short: why === undefined ? undefined : { since, why } });
  }

  /** Whether this machine is done with it in less time than it would wait for others. */
  private isSooner = ({ due = [], bare, seconds }: Planned): boolean =>
    due.every((leg) => bare.includes(leg)) && this.takes(due, seconds) < HERE_MS;

  /** What the gate notes in the ground when a leg is green: scripts/gate/verdicts.ts. */
  private noted = (leg: string): string => join(this.ground, "tmp/gate/last", `last-${leg}.json`);

  /** So long these legs take here one after the other: as the last time, or by the table. */
  private takes = (legs: string[], seconds: Record<string, number>): number =>
    legs.reduce((all, leg) => all + (readJson<{ ms: number }>(this.noted(leg))?.ms ?? (seconds[leg] ?? 0) * 1000), 0);

  /** Those that have not been green here since. */
  private open = (legs: string[], since: number): string[] =>
    legs.filter((leg) => (statSync(this.noted(leg), { throwIfNoEntry: false })?.mtimeMs ?? 0) < since);

  /**
   * What is due with these members, once the tools have mended what they can in seconds. `later`: legs that only a built
   * toolchain mends. That takes minutes of this machine, and most landings need none of it: their legs say so when they are red.
   */
  private async plan(members: Member[], head: string, args: string[]): Promise<Planned> {
    this.lay(members, head);
    const { exitCode, stdout, stderr } = Bun.spawnSync(["bun", "scripts/gate/mends.ts"], { cwd: this.ground, env: ofGround() });
    if (exitCode !== 0) throw new Unplanned(`scripts/gate/mends.ts ends with ${exitCode}: ${stderr.toString().trim()}`);
    const said = JSON.parse(stdout.toString()) as Partial<Mends> & Omit<Mends, "seconds" | "bare">;
    const { now, built, bare = [], seconds = {} } = said;
    const flags = args.filter((a) => a.startsWith("-"));
    const named = args.filter((a) => !a.startsWith("-"));
    const of = (legs: string[]) => (named.length > 0 ? legs.filter((leg) => named.includes(leg)) : legs);
    const lost = named.filter((leg) => !now.includes(leg) && !built.includes(leg));
    if (lost.length > 0) throw new Unplanned(`scripts/gate/mends.ts knows no leg ${lost.join(", ")}`);
    const none: Result = { asked: [], red: [], mended: [], due: [] };
    const first = of(now).length > 0 ? await this.run(members, head, [...of(now), ...flags, "--list"]) : none;
    if (first.due === undefined) return { ...first, later: [], bare, seconds };
    const second =
      of(built).length > 0 ? await this.run(members, head, [...of(built), ...flags.filter((f) => f !== "--fix"), "--list"]) : none;
    if (second.due === undefined) return { ...second, later: [], bare, seconds };
    const both = { asked: [...first.asked, ...second.asked], red: [], mended: first.mended, due: [...first.due, ...second.due] };
    if (both.asked.length + both.due.length === 0) throw new Error("no leg was found to ask: that is no green");
    return { ...both, later: built, bare, seconds };
  }

  /** GitHub gave no answer: it is left alone for a while. */
  private alone(remote: Remote, why: Error): Pause {
    this.say(`GitHub gave no answer: ${why.message}`);
    return remote.pause(why);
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
    const onRun = (url: string) => {
      note(url);
      this.say(`${of.replaceAll("+", ", ")} on GitHub: ${url}`);
      this.links.push(url);
      // Of several at once it is enough that one has a machine.
      this.notes({ at: this.links, ...(this.links.length === 1 ? { short: { since: clock() } } : {}) });
    };
    const onBegin = () => this.short();
    const answer = await remote.ask(base, { name, tree, legs: due, logs: log }, wanted, { onRun, onBegin });
    note(`${answer.red.length > 0 ? `red: ${names(answer.red).join("; ")}` : "green"}, after ${Math.round((Date.now() - began) / 1000)} s`);
    return { ...answer, asked: [...asked, ...answer.asked], there: answer.asked, mended, tree };
  }

  /** Legs that were green elsewhere on what lies in the ground are green here too. */
  private remember(legs: string[]): void {
    const { exitCode, stderr } = Bun.spawnSync([join(this.ground, "bin/check"), ...legs, "--green"], { cwd: this.ground, env: ofGround() });
    if (exitCode !== 0) this.say(`what is green on GitHub is not remembered here: ${stderr.toString().trim()}`);
  }

  /** Whether somebody waits for a run with these members; for one of the branch by itself, whoever it is asked for. */
  private isWanted = (members: Member[]): boolean => (members.length > 0 ? ticketsOf(members) : this.askedBy).some(this.waits);

  /** How the logs of a run with these members are called. */
  private of = (members: Member[]): string =>
    members.length > 0 ? members.map((m) => m.ticket.name).join("+") : this.branch.replaceAll("/", "-");

  /**
   * Puts the last member's tree into the ground and asks `bin/check` there what is red. `why`: the first line of its log;
   * `isBack` is asked meanwhile whether GitHub takes over, and then this ends with `Answers`.
   */
  private gate(members: Member[], head: string, args: string[], why = "", isBack?: () => Promise<boolean>): Promise<Result> {
    this.lay(members, head);
    return this.run(members, head, args, why, isBack);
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
  private async run(members: Member[], head: string, args: string[], why = "", isBack?: () => Promise<boolean>): Promise<Result> {
    const top = members.at(-1)?.commit ?? head;
    const run = crypto.randomUUID();
    const of = members.length > 0 ? members.map((m) => m.ticket.name) : [this.branch.replaceAll("/", "-")];
    writeJson(join(this.state, "run.json"), { id: run, by: nameOf(process.pid), of, since: clock(), at: this.links } satisfies Run);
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
    let [asks, goesThere, isOver] = [false, false, false];
    const looks = setInterval(async () => {
      if (isBack && !asks && !goesThere) {
        asks = true;
        goesThere = await isBack();
        asks = false;
      }
      // While this asked, the check has ended: what runs now is another.
      if (isOver) return;
      if (goesThere || !this.isWanted(members)) endLeftovers(this.state);
    }, 1000);
    const code = await child.exited;
    isOver = true;
    clearInterval(looks);
    endLeftovers(this.state); // of the legs that a red one ended
    const said = readJson<Result>(result);
    // The next run writes these logs anew, so what is red now is kept where whoever is told can read it.
    if (said) return { ...said, red: said.red.map((r) => ({ ...r, log: this.kept(r.log, `${this.of(members)}.${r.leg}.log`) })) };
    if (code === 0) throw new Error("bin/check ended green and wrote no result");
    if (goesThere) throw new Answers();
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
    const legs = [...new Set(added.map(legOf))].filter((leg) => leg !== STOPPED);
    // What does not build is found out here, a minute each.
    if (this.remote && !this.remote.paused() && !red.some((r) => r.leg === STOPPED)) {
      try {
        return await this.sideBySide(this.remote, head, members, suspects, legs, red, added, built);
      } catch (e) {
        if (e instanceof Unwanted) return { members: [], result: { asked: [], red: [], mended: [] } };
        this.alone(this.remote, e as Error);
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
    this.answer(suspect.ticket, isRed(its, `${refusal(its, red)}\nWithout yours these are green.`));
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
    const base = await remote.ready(
      head,
      () => this.isWanted(members),
      (why) => this.short(why),
    );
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
        this.alone(remote, e as Error); // what is still red comes up again without those who are told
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

const ticketsOf = (members: Member[]): Ticket[] => members.map((m) => m.ticket);

/** The first of a list, and how many more there are. */
const few = (all: string[]): string => `${all.slice(0, 2).join(", ")}${all.length > 2 ? ` and ${all.length - 2} more` : ""}`;

const isRed = (what: string[], says: string): Verdict => ({
  landed: false,
  says,
  back: { why: `red: ${few(what)}`, next: "mend it, bin/land" },
});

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
