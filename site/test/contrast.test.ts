// Every colour of text on every surface it stands on, by the formula of WCAG 2: at least 4.5 to 1.

import { expect, test } from "bun:test";
import { sheet } from "../../play/scripts/parts.ts";

const TEXT = ["ink", "soft", "red", "green", "blue", "brown"];
const SURFACES = ["board", "sheet", "now", "changed", "wrong"];
/** Only the ink stands on what is marked as changed. */
const ON_CHANGED = ["ink"];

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

/** What is wrong with a sheet: a colour of text that is hard to read, or one that this cannot judge. */
function poor(css: string): string[] {
  const blocks = [...css.matchAll(/:root[^{]*\{([^}]*)\}/g)].map(([, block = ""]) => tokens(block)).filter((t) => t.size > 0);
  if (blocks.length !== 3) return [`${blocks.length} blocks have colours: light, dark by the system and dark by choice are 3`];
  return blocks.flatMap((block, i) => {
    const unread = [...TEXT, ...SURFACES].filter((name) => !/^#[0-9a-f]{6}$/i.test(block.get(name) ?? ""));
    if (unread.length > 0) return unread.map((name) => `${i}: --${name} is ${block.get(name) ?? "not there"}, no #rrggbb`);
    return SURFACES.flatMap((surface) =>
      (surface === "changed" ? ON_CHANGED : TEXT).flatMap((text) => {
        const found = contrast(block.get(text) ?? "", block.get(surface) ?? "");
        return found >= 4.5 ? [] : [`${i}: ${text} on ${surface} is ${found.toFixed(2)}`];
      }),
    );
  });
}

/** Every `--name: value` of a block, whatever the value is. */
function tokens(block: string): Map<string, string> {
  return new Map([...block.matchAll(/--([\w-]+):\s*([^;]+)/g)].map(([, name = "", value = ""]) => [name, value.trim()]));
}

const css = await Bun.file(sheet("base")).text();

test("text can be read on every surface, by day and by night", () => {
  expect(poor(css)).toEqual([]);
});

test("a colour that is too weak, missing or written in another way does not pass", () => {
  const ink = /--ink: #[0-9a-f]{6};/;
  expect(poor(css.replace(ink, "--ink: #aaaaaa;"))).toContain("0: ink on board is 2.18");
  expect(poor(css.replace(ink, "--ink: #fff;"))).toEqual(["0: --ink is #fff, no #rrggbb"]);
  expect(poor(css.replace(ink, ""))).toEqual(["0: --ink is not there, no #rrggbb"]);
});
