// Every colour of text on every surface it stands on, by the formula of WCAG 2: at least 4.5 to 1.

import { expect, test } from "bun:test";
import { sheet } from "../../play/scripts/parts.ts";

const TEXT = ["ink", "soft", "red", "green", "blue", "brown"];
const SURFACES = ["board", "sheet", "now", "changed", "wrong"];
/** Only the ink stands on what is marked as changed. */
const ON_CHANGED = ["ink"];

const css = await Bun.file(sheet("base")).text();
const blocks = [...css.matchAll(/:root[^{]*\{([^}]*)\}/g)].map((m) => colours(m[1] ?? "")).filter((c) => c.size > 0);

function colours(block: string): Map<string, string> {
  return new Map([...block.matchAll(/--(\w+): (#[0-9a-f]{6});/g)].map(([, name = "", value = ""]) => [name, value]));
}

function luminance(hex: string): number {
  const part = (at: number) => {
    const c = Number.parseInt(hex.slice(at, at + 2), 16) / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * part(1) + 0.7152 * part(3) + 0.0722 * part(5);
}

function contrast(a: string, b: string): number {
  const [x = 0, y = 0] = [luminance(a), luminance(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
}

test("text can be read on every surface, by day and by night", () => {
  expect(blocks.length).toBe(3); // light, dark by the system, dark by choice
  const poor: string[] = [];
  for (const [i, block] of blocks.entries()) {
    for (const surface of SURFACES) {
      for (const text of surface === "changed" ? ON_CHANGED : TEXT) {
        const found = contrast(block.get(text) ?? "", block.get(surface) ?? "");
        if (found < 4.5) poor.push(`${i}: ${text} on ${surface} is ${found.toFixed(2)}`);
      }
    }
  }
  expect(poor).toEqual([]);
});
