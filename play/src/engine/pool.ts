// A few workers, and what waits for them: what a person asked for, then what the page looks for by itself. A new program
// does not wait for the last one: what is queued is dropped, and a busy worker is replaced, because WebAssembly cannot be
// interrupted. A person does not wait for the page either: when every worker is busy, one is replaced, and what it was
// asked is asked again. A spare one stands ready, so that nobody waits for a worker to start.

import type { Source } from "./protocol.ts";
import type { Answer, Ask, ToWorker } from "./worker.ts";

/** What the pool needs of a `Worker`. */
export type Thread = {
  postMessage(message: ToWorker): void;
  terminate(): void;
  onmessage: ((event: { data: Answer }) => void) | null;
};

export type Program = { number: number; files: Source[] };

/** The interpreter trapped. */
export class Stopped extends Error {}

/** `undefined`: the question was dropped, because a newer program came. */
export type Maybe<T> = T | undefined;

type Asked = {
  program: Program;
  ask: Ask;
  /** Whether a person waits for the answer. */
  first: boolean;
  resolve(answer: unknown): void;
  reject(error: Error): void;
};

type Seat = { thread: Thread; id: number; asked: Asked | null };

export class Pool {
  #spawn: () => Thread;
  #spare: Thread;
  #seats: Seat[];
  #first: Asked[] = [];
  #queue: Asked[] = [];
  #id = 0;

  constructor(spawn: () => Thread, size: number) {
    this.#spawn = spawn;
    this.#spare = spawn();
    this.#seats = Array.from({ length: size }, () => this.#seat());
  }

  /** Ask what the page looks for by itself. */
  ask<T>(program: Program, ask: Ask): Promise<Maybe<T>> {
    return new Promise((resolve, reject) => {
      this.#queue.push({ program, ask, first: false, resolve: resolve as (answer: unknown) => void, reject });
      this.#deal();
    });
  }

  /** Ask what a person waits for: nothing that the page asked stands before it. */
  askFirst<T>(program: Program, ask: Ask): Promise<Maybe<T>> {
    return new Promise((resolve, reject) => {
      this.#first.push({ program, ask, first: true, resolve: resolve as (answer: unknown) => void, reject });
      this.#makeRoom();
      this.#deal();
    });
  }

  /** Drop every question that has no answer yet. */
  cancel(): void {
    for (const asked of [...this.#first.splice(0), ...this.#queue.splice(0)]) asked.resolve(undefined);
    for (const [i, seat] of this.#seats.entries()) {
      if (!seat.asked) continue;
      seat.asked.resolve(undefined);
      this.#replace(i);
    }
  }

  #seat(): Seat {
    const seat: Seat = { thread: this.#spare, id: 0, asked: null };
    this.#spare = this.#spawn();
    seat.thread.onmessage = ({ data }) => this.#answered(seat, data);
    return seat;
  }

  #replace(i: number): void {
    this.#seats[i]?.thread.terminate();
    this.#seats[i] = this.#seat();
  }

  /** When no worker is free, end the question of the page that was begun last. It is the next one to be asked again. */
  #makeRoom(): void {
    if (this.#seats.some((seat) => !seat.asked)) return;
    const [last] = this.#seats.filter((seat) => !seat.asked?.first).sort((a, b) => b.id - a.id);
    if (!last?.asked) return;
    this.#queue.unshift(last.asked);
    this.#replace(this.#seats.indexOf(last));
  }

  #answered(seat: Seat, data: Answer): void {
    const asked = seat.asked;
    if (!asked || data.id !== seat.id) return;
    seat.asked = null;
    if ("stopped" in data) {
      this.#replace(this.#seats.indexOf(seat));
      asked.reject(new Stopped(data.stopped));
    } else {
      asked.resolve(data.answer);
    }
    // What a person does with an answer may be a new program. Its check finds the worker free: the page goes on after it.
    if (asked.first) setTimeout(() => this.#deal());
    else this.#deal();
  }

  /** Give waiting questions to idle workers. */
  #deal(): void {
    for (const seat of this.#seats) {
      if (seat.asked) continue;
      const asked = this.#first.shift() ?? this.#queue.shift();
      if (!asked) return;
      seat.asked = asked;
      seat.id = ++this.#id;
      seat.thread.postMessage({ job: { id: seat.id, program: asked.program.number, files: asked.program.files, ask: asked.ask } });
    }
  }
}
