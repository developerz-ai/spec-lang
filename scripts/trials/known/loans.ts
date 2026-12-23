import { now } from "./clock.ts";

const DAYS_14 = 14 * 24 * 60 * 60 * 1000;
const loans = new Map<number, { who: string; due: number }>();

const of = (who: string) => [...loans.values()].filter((loan) => loan.who === who);

export function lend(book: number, who: string): void {
  if (loans.has(book)) throw new Error("OutAlready");
  if (of(who).some((loan) => loan.due < now())) throw new Error("Overdue");
  if (of(who).length >= 3) throw new Error("TooMany");
  loans.set(book, { who, due: now() + DAYS_14 });
}

export function give_back(book: number): void {
  if (!loans.delete(book)) throw new Error("NotOut");
}

export function held(who: string): number {
  return of(who).length;
}
