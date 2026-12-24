import { now } from "./clock.ts";

const MINUTE = 60 * 1000;
const HOUR = 60 * MINUTE;
const PLACES = 2;
const inside = new Map<string, number>();

function price(stay: number): number {
  if (stay <= 15 * MINUTE) return 0;
  return Math.min(Math.ceil(stay / HOUR) * 250, Math.ceil(stay / (24 * HOUR)) * 2000);
}

export function enter(plate: string): void {
  if (inside.has(plate)) throw new Error("Inside");
  if (inside.size >= PLACES) throw new Error("Full");
  inside.set(plate, now());
}

export function leave(plate: string): number {
  const since = inside.get(plate);
  if (since === undefined) throw new Error("NotInside");
  inside.delete(plate);
  return price(now() - since);
}

export function free(): number {
  return PLACES - inside.size;
}
