// A cluster of real processes and what the world does to them: a network that delays, loses and repeats lines, a clock, a
// client, and `kill -9`. What a line means is the servers' affair; this file looks at one word of it, to set the clocks.
import { rmSync } from "node:fs";
import { mkdtemp } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Chance } from "./chance.ts";
import { Server } from "./server.ts";

/** Turns of the clock at which something is done to the cluster, and how bad the network is until it calms down. */
export const PLAN = {
  lost: 0.15,
  twice: 0.15,
  /** Turns a line is under way, at most. */
  late: 4,
  beat: 3,
  /** Turns without a word from a leader until a server stands for election, at least and at most. */
  patience: [10, 25] as const,
  ask: 5,
  change: 40,
  kills: [70, 120],
  down: 20,
  calm: 160,
  end: 600,
};

export type Told = (turn: number, no: number | null, what: string) => void;
type Line = { due: number; to: number; text: string };

export class Cluster {
  readonly servers = new Map<number, Server>();
  private readonly chance: Chance;
  private readonly patience = new Map<number, number>();
  private readonly back = new Map<number, number>();
  private readonly shown = new Map<number, string>();
  /** The entries that a server has called committed, by index: figure 3 lets no other server call another one so. */
  private readonly settled: string[] = [];
  private net: Line[] = [];
  private turn = 0;
  private asked = 0;
  private wish: string | null = null;
  /** Whoever took the last thing a client asked for. */
  private leader: number | null = null;

  private constructor(
    programs: string[],
    readonly dir: string,
    seed: number,
    private readonly told: Told,
  ) {
    this.chance = new Chance(seed);
    programs.forEach((program, i) => {
      this.servers.set(i + 1, new Server(program, join(dir, `S${i + 1}.json`)));
    });
  }

  /** One server for each program, S1 the first; S1 to S3 found the cluster, S4 is let in while it runs. */
  static async of(programs: string[], seed: number, told: Told): Promise<Cluster> {
    return new Cluster(programs, await mkdtemp(join(tmpdir(), "raft-")), seed, told);
  }

  /** Runs the plan; gives what each server says of itself once they agree. */
  async run(pace = 0): Promise<string[]> {
    for (const no of this.servers.keys()) await this.start(no);
    for (this.turn = 1; this.turn <= PLAN.end; this.turn++) {
      await this.happen();
      await this.deliver();
      await this.clocks();
      await this.client();
      const logs = await this.look();
      if (this.turn > PLAN.calm && this.wish === null && agreed(logs)) return logs;
      if (pace > 0) await Bun.sleep(pace);
    }
    throw new Error(`no agreement after ${PLAN.end} turns:\n${(await this.look()).join("\n")}`);
  }

  async end(): Promise<void> {
    for (const s of this.servers.values()) await s.end();
    rmSync(this.dir, { recursive: true });
  }

  private async start(no: number): Promise<void> {
    this.at(no).start();
    await this.ask(no, `start\t${no}`);
    this.rest(no);
  }

  private async happen(): Promise<void> {
    if (this.turn === PLAN.change) this.wish = "change\t4";
    if (this.turn === PLAN.calm) this.told(this.turn, null, "the network calms down");
    if (PLAN.kills.includes(this.turn)) {
      const no = this.leader ?? 1;
      this.told(this.turn, no, "killed");
      await this.at(no).kill();
      this.back.set(no, this.turn + PLAN.down);
    }
    for (const [no, turn] of this.back) {
      if (turn !== this.turn) continue;
      this.back.delete(no);
      this.told(this.turn, no, "starts again");
      await this.start(no);
    }
  }

  private async deliver(): Promise<void> {
    const due = this.net.filter((l) => l.due <= this.turn);
    this.net = this.net.filter((l) => l.due > this.turn);
    for (const { to, text } of due) {
      if (!this.at(to).alive) continue;
      const said = await this.ask(to, `hear\t${text}`);
      // The two words that make a server wait longer (§5.2): a leader spoke to it, or it gave its vote.
      if (text.split(" ")[3] === "append" || said.some((l) => l.endsWith(" yes"))) this.rest(to);
    }
  }

  private async clocks(): Promise<void> {
    for (const [no, server] of this.servers) {
      if (!server.alive) continue;
      const left = (this.patience.get(no) ?? 0) - 1;
      this.patience.set(no, left);
      // Only a leader says something here, and a leader waits for nobody.
      if (this.turn % PLAN.beat === 0 && (await this.ask(no, "beat")).length > 0) this.rest(no);
      else if (left <= 0) {
        await this.ask(no, "time_out");
        this.rest(no);
      }
    }
  }

  private async client(): Promise<void> {
    if (this.wish === null && this.turn % PLAN.ask === 0 && this.turn <= PLAN.calm) this.wish = `ask\t${this.asked++ % 10}`;
    if (this.wish === null) return;
    const no = this.chance.between(1, this.servers.size);
    if (!this.at(no).alive) return;
    const answer = await this.at(no).ask(this.wish);
    this.send(answer.said);
    if (answer.refused !== null) return;
    this.told(this.turn, no, `takes ${this.wish.replaceAll("\t", " ")}`);
    this.leader = no;
    this.wish = null;
  }

  private async look(): Promise<string[]> {
    const all: string[] = [];
    for (const [no, server] of this.servers) {
      if (!server.alive) continue;
      const [state = ""] = (await server.ask("show")).said;
      if (state === this.shown.get(no)) {
        all.push(state);
        continue;
      }
      const { committed, log } = readState(state);
      log.slice(0, committed).forEach((entry, i) => {
        this.settled[i] ??= entry;
        if (this.settled[i] !== entry)
          throw new Error(`turn ${this.turn}: S${no} has ${entry} committed at ${i}, another ${this.settled[i]}`);
      });
      this.told(this.turn, no, state);
      this.shown.set(no, state);
      all.push(state);
    }
    return all;
  }

  private async ask(no: number, line: string): Promise<string[]> {
    const { said, refused } = await this.at(no).ask(line);
    if (refused !== null) throw new Error(`S${no} refuses ${JSON.stringify(line)}: ${refused}`);
    this.send(said);
    return said;
  }

  private send(lines: string[]): void {
    const calm = this.turn >= PLAN.calm;
    for (const text of lines) {
      const to = Number(text.split(" ")[1]);
      if (!this.servers.has(to)) continue;
      if (!calm && this.chance.happens(PLAN.lost)) continue;
      const times = !calm && this.chance.happens(PLAN.twice) ? 2 : 1;
      for (let i = 0; i < times; i++) this.net.push({ due: this.turn + this.chance.between(1, calm ? 1 : PLAN.late), to, text });
    }
  }

  private rest(no: number): void {
    this.patience.set(no, this.chance.between(...PLAN.patience));
  }

  private at(no: number): Server {
    const server = this.servers.get(no);
    if (!server) throw new Error(`no server ${no}`);
    return server;
  }
}

/** What a server says of itself: `leader 3 1 0=1,2,3 1:7 3:2`. */
export function readState(state: string): { role: string; term: number; committed: number; log: string[] } {
  const [role = "", term, commit, ...log] = state.split(" ");
  return { role, term: Number(term), committed: Number(commit) + 1, log };
}

/** Every server has the same log and knows that all of it is committed. */
function agreed(states: string[]): boolean {
  const all = states.map(readState);
  return all.every((s) => s.committed === s.log.length && s.log.join(" ") === all[0]?.log.join(" "));
}
