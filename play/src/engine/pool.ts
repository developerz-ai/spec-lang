// A few workers and one queue. A new program does not wait for the last one: what is queued is dropped, and a busy
// worker is replaced, because WebAssembly cannot be interrupted. A spare one stands ready, so that a new program does
// not wait for a worker to start either.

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
  resolve(answer: unknown): void;
  reject(error: Error): void;
};

type Seat = { thread: Thread; id: number; asked: Asked | null };

export class Pool {
  #spawn: () => Thread;
  #spare: Thread;
  #seats: Seat[];
  #queue: Asked[] = [];
  #id = 0;

  constructor(spawn: () => Thread, size: number) {
    this.#spawn = spawn;
    this.#spare = spawn();
    this.#seats = Array.from({ length: size }, () => this.#seat());
  }

  ask<T>(program: Program, ask: Ask): Promise<Maybe<T>> {
    return new Promise((resolve, reject) => {
      this.#queue.push({ program, ask, resolve: resolve as (answer: unknown) => void, reject });
      this.#deal();
    });
  }

  /** Drop every question that has no answer yet. */
  cancel(): void {
    for (const asked of this.#queue.splice(0)) asked.resolve(undefined);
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
    this.#deal();
  }

  /** Give waiting questions to idle workers. */
  #deal(): void {
    for (const seat of this.#seats) {
      if (seat.asked) continue;
      const asked = this.#queue.shift();
      if (!asked) return;
      seat.asked = asked;
      seat.id = ++this.#id;
      seat.thread.postMessage({ job: { id: seat.id, program: asked.program.number, files: asked.program.files, ask: asked.ask } });
    }
  }
}
