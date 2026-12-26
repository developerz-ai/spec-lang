// The faults of tasks that nobody has to list: for a law whose trace has a task that calls the outside, one call that
// leads to such a run, followed to its end, and the same again with one thing going wrong.

import type * as rt from "../../src/runtime/index.ts";
import type { Planned, Program, Runner } from "./checks.ts";
import { randomEvent, type Start } from "./laws.ts";
import { Rng, seedFor } from "./rng.ts";
import { begin, ended, TraceEngine } from "./trace.ts";
import type { World } from "./world.ts";

/** The calls that are tried, each from a start of its own; the first starts from the initial world. */
const SCENES = 4;
/** The calls to the outside of one scene that are made to go wrong. */
const CALLS = 8;
/** How much may happen after the call. */
const FOLLOWED = 200;

/** Which calls to the outside go wrong, counted from the first one of the trace. */
interface Plan {
  readonly from: number;
  /** And every one after it. */
  readonly on: boolean;
  readonly how: rt.Answer;
  /** What started the run comes twice. */
  readonly twice: boolean;
}

/** Every call is answered. */
const NOTHING: Plan = { from: 0, on: false, how: "replies", twice: false };

/** The world of a scene. */
class Scene<W extends World<W>, V> extends TraceEngine<W, V> {
  /** Of each call to the outside so far, whether it can be lost. */
  readonly asked: boolean[] = [];
  plan: Plan = NOTHING;

  protected override answer(canFail: boolean): rt.Answer {
    // What leads to the start, and what comes after the trace.
    if (this.lossy === undefined) return super.answer(canFail);
    const { from, on, how } = this.plan;
    const number = this.asked.push(canFail) - 1;
    const asked = this.askedFor(canFail);
    if (asked !== undefined) return asked;
    const isHit = number === from || (on && number > from);
    return isHit && (canFail || how === "crashes") ? how : "replies";
  }

  /** The call, or without one the first thing that is due, and all that comes of it. */
  play(call: rt.Event | undefined): void {
    if (call === undefined) this.nextDue();
    else this.calls(call);
    this.runsEnd();
    if (!this.plan.twice) return;
    if (call !== undefined && Object.values(this.kernel.tasks).some((t) => t.task === (call.rule as unknown))) {
      this.calls(call);
    } else {
      const last = this.again.pop();
      if (last === undefined) return;
      this.deliver(last);
    }
    this.runsEnd();
  }

  private nextDue(): void {
    const [next] = this.due();
    if (next !== undefined) this.fall(next);
  }

  /** What waits runs, and what sleeps goes on at its time, until no run is left. */
  private runsEnd(): void {
    for (let i = 0; i < FOLLOWED; i++) {
      const [first] = this.kernel.ready(this.w);
      if (first !== undefined) this.perform(first);
      else if (this.due().some((d) => this.kernel.falls[d.what.kind]?.kind === "wake")) this.nextDue();
      else return;
    }
  }
}

/** The traces of a law whose faults are planned: none where nothing that it traces leads to a call to the outside. */
export function planned<W extends World<W>, V>(kernel: rt.Kernel<W>): NonNullable<Program<W, V>["planned"]> {
  return (r, law, given) => {
    const leading = law.waits?.callsOut ?? [];
    if (leading.length === 0) return [];
    // Where only time starts the run nobody calls.
    const rules = leading.filter((rule) => law.traced.includes(rule));
    const out: (() => Planned<V>)[] = [];
    for (let number = 0; number < SCENES; number++) {
      const scene = (plan: Plan) => sceneOf(kernel, r, law, rules, given, number, plan);
      const wrong = (plan: Partial<Plan>) => out.push(() => scene({ ...NOTHING, ...plan }).follow());
      let made: readonly boolean[];
      try {
        made = scene(NOTHING).calls();
      } catch {
        // One that has no start or no call: the drawn traces show why.
        continue;
      }
      for (const [from, canBeLost] of made.slice(0, CALLS).entries()) {
        if (canBeLost) {
          wrong({ from, how: "loses the reply" });
          wrong({ from, how: "loses the request" });
          wrong({ from, how: "loses the reply", on: true });
        }
        if (law.waits?.crash) wrong({ from, how: "crashes" });
      }
      if (made.length > 0) wrong({ twice: true });
    }
    return out;
  };
}

/** A scene with a plan, ready to be played: for its trace, or for the calls to the outside that it makes. */
function sceneOf<W extends World<W>, V>(
  kernel: rt.Kernel<W>,
  r: Runner<W, V>,
  law: rt.LawInfo<W>,
  rules: readonly rt.RuleInfo<W>[],
  given: Start<W, V> | undefined,
  number: number,
  plan: Plan,
): { follow(): Planned<V>; calls(): readonly boolean[] } {
  const seed = seedFor(r.config.seed, `${law.id}#fault`, number);
  const rng = new Rng(seed);
  const start: Start<W, V> = given ?? { from: number === 0 ? "beginning" : "calls" };
  const w = start.from === "given" ? start.begin() : r.fresh();
  const engine = begin(new Scene(r, w, kernel), rng, law, seed, start);
  engine.plan = plan;
  const call = randomEvent(r, w, rng, law, rules);
  return {
    follow: () => ({ traced: ended(engine, law, () => engine.play(call)), call }),
    calls: () => {
      try {
        engine.play(call);
      } catch {
        // Those before it stopped count.
      }
      return engine.asked;
    },
  };
}
