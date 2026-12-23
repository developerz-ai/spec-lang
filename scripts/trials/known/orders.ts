import { now } from "./clock.ts";

type Order = { status: "placed" | "paid" | "shipped" | "cancelled"; since: number };

const MINUTES_30 = 30 * 60 * 1000;
const orders = new Map<number, Order>();

function order(id: number): Order {
  const found = orders.get(id);
  if (!found) throw new Error("NoSuchOrder");
  if (found.status === "placed" && now() - found.since >= MINUTES_30) found.status = "cancelled";
  return found;
}

function move(id: number, from: Order["status"][], to: Order["status"]): void {
  const found = order(id);
  if (!from.includes(found.status)) throw new Error("NotNow");
  found.status = to;
}

export function place(id: number): void {
  if (orders.has(id)) throw new Error("Taken");
  orders.set(id, { status: "placed", since: now() });
}

export const pay = (id: number): void => move(id, ["placed"], "paid");
export const ship = (id: number): void => move(id, ["paid"], "shipped");
export const cancel = (id: number): void => move(id, ["placed", "paid"], "cancelled");
export const stands = (id: number): string => order(id).status;
