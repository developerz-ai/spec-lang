const OPTIONS = [1, 2, 3];
const votes = new Map<string, number>();
let closed = false;

export function vote(who: string, option: number): void {
  if (closed) throw new Error("Closed");
  if (!OPTIONS.includes(option)) throw new Error("NoSuchOption");
  votes.set(who, option);
}

export function close(who: string): void {
  if (who !== "ana") throw new Error("NotYours");
  if (closed) throw new Error("Closed");
  closed = true;
}

export function count(option: number): number {
  return [...votes.values()].filter((vote) => vote === option).length;
}

export function winner(): number {
  if (votes.size === 0) throw new Error("NoVotes");
  return OPTIONS.reduce((best, option) => (count(option) > count(best) ? option : best));
}
