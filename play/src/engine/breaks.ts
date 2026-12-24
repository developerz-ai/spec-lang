// The small wrong edits to a program, for whoever wants to see which check notices one. Most programs have dozens, and
// to try one is to check a program, so each is tried when its turn comes and not before.

import type { Maybe } from "./pool.ts";
import type { Break, Tried } from "./protocol.ts";

export class Breaks {
  /** In a drawn order. One that was given goes to the end, one that no check sees leaves. */
  #left: { number: number; edit: Break }[];
  #tried: (edit: number) => Promise<Maybe<Tried>>;
  /** So many were tried with which the program loads and every check stays green. */
  unseen = 0;

  constructor(edits: Break[], tried: (edit: number) => Promise<Maybe<Tried>>, draw: () => number = Math.random) {
    this.#left = edits.map((edit, number) => ({ number, edit, at: draw() })).sort((a, b) => a.at - b.at);
    this.#tried = tried;
  }

  /** The next one that turns a check red, `wanted` before the others. `null`: there is none. */
  async next(wanted?: string): Promise<Maybe<Break | null>> {
    const at = this.#left.findIndex(({ edit }) => edit.does === wanted);
    if (at > 0) this.#left.unshift(...this.#left.splice(at, 1));
    for (let one = this.#left.shift(); one; one = this.#left.shift()) {
      const tried = await this.#tried(one.number);
      if (!tried) return undefined;
      if (tried === "caught") {
        this.#left.push(one);
        return one.edit;
      }
      if (tried === "unseen") this.unseen++;
    }
    return null;
  }
}
