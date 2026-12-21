// Processes at once, longest first: a long run that starts last is what a pool waits for at the end.

type Job = { cost: number; run: () => Promise<void> };

/** Runs what it is given on `slots` at once, the most expensive waiting job first; equal costs keep their order. */
export class Pool {
  private readonly waiting: Job[] = [];
  private busy = 0;

  constructor(private readonly slots: number) {}

  run<T>(cost: number, work: () => Promise<T>): Promise<T> {
    return new Promise((resolve, reject) => {
      const job = { cost, run: () => work().then(resolve, reject) };
      const at = this.waiting.findIndex((other) => other.cost < cost);
      this.waiting.splice(at < 0 ? this.waiting.length : at, 0, job);
      // Not at once: whatever is offered in the same turn is ordered first.
      queueMicrotask(() => this.fill());
    });
  }

  private fill(): void {
    while (this.busy < this.slots) {
      const job = this.waiting.shift();
      if (job === undefined) return;
      this.busy++;
      job.run().finally(() => {
        this.busy--;
        this.fill();
      });
    }
  }
}

/** In how many shards to run checks that took `seconds` last time, so that no shard is far above `target` seconds. */
export function shards(seconds: number | undefined, checks: number, slots: number, target: number): number {
  if (seconds === undefined) return 1;
  return Math.max(1, Math.min(Math.ceil(seconds / target), checks, slots));
}
