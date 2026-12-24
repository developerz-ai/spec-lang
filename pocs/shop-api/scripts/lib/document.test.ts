import { expect, test } from "bun:test";
import { unsaid } from "./document.ts";
import { cents } from "./shop.ts";

const lines = [{ sku: "tea", count: 2 }];
const order = { id: 5, owner: 1, lines, total: "7.00EUR", until: "1766448900000000000", status: "Open", note: null };
const place = (sent: unknown, status: number, body: unknown) => unsaid("POST", "/orders", sent, status, JSON.stringify(body));

test("an answer that the document has is right", () => {
  expect(place({ lines }, 200, order)).toBeUndefined();
  expect(place({ lines, note: "ring twice" }, 200, { ...order, note: "ring twice" })).toBeUndefined();
  expect(place({ lines }, 409, { error: "Short", data: { sku: "tea", left: 1 } })).toBeUndefined();
  expect(unsaid("DELETE", "/orders/5", undefined, 204, "")).toBeUndefined();
});

test("an answer that it does not have is found", () => {
  const wrong: readonly (readonly [string, number, unknown])[] = [
    ["a status that is not among them", 418, order],
    ["a member too few", 200, { ...order, total: undefined }],
    ["a member too many", 200, { ...order, card: "3.00EUR" }],
    ["a number as text", 200, { ...order, id: "5" }],
    ["money that is none", 200, { ...order, total: "7EUR" }],
    ["a word that is none of them", 200, { ...order, status: "open" }],
    ["a line that is wrong, deep inside", 200, { ...order, lines: [{ sku: "tea", count: 0 }] }],
    ["an error of another request", 409, { error: "Declined", data: { missing: "1.00EUR" } }],
    ["an error without its data", 409, { error: "Short" }],
  ];
  for (const [name, status, body] of wrong) expect(place({ lines }, status, body), name).toBeString();
});

test("money is counted in cents, and nothing in the shop is less than none", () => {
  expect(cents("3.50EUR")).toBe(350);
  for (const wrong of ["-0.05EUR", "3.5EUR", "3.50USD", ""]) expect(() => cents(wrong)).toThrow("no amount");
});
