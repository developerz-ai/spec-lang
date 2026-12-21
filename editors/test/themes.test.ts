// The scopes against themes people use: what a word is shows, whichever theme is on. A name in lower case and punctuation
// may keep the colour of plain text, as themes give them in every language.
import { describe, expect, it } from "bun:test";
import { join } from "node:path";
import type { IRawTheme } from "vscode-textmate";
import { EDITORS, json } from "./files.ts";
import { colours } from "./textmate.ts";

type Theme = { name: string; colors: Record<string, string>; tokenColors: IRawTheme["settings"] };

const THEMES = [
  "dark-plus",
  "light-plus",
  "ayu-dark",
  "catppuccin-latte",
  "catppuccin-mocha",
  "dracula",
  "github-dark",
  "github-light",
  "gruvbox-dark-medium",
  "gruvbox-light-medium",
  "material-theme",
  "monokai",
  "nord",
  "one-dark-pro",
  "rose-pine",
  "solarized-dark",
  "solarized-light",
  "tokyo-night",
  "vitesse-dark",
];

const TEXT = `// remark
@why("reason") pub fn price(n: Int) -> Seat = if n == 5ms then ?later else true;`;

/** One word of each role, by where it stands in TEXT. */
const ROLES = {
  comment: "remark",
  note: "why",
  text: "reason",
  modifier: "pub",
  kind: "fn",
  declared: "price",
  "core type": "Int",
  type: "Seat",
  keyword: "then",
  number: "5",
  unit: "ms",
  hole: "later",
  constant: "true",
};

function painted(theme: string): Map<string, string> {
  const { name, colors, tokenColors } = json<Theme>(join(EDITORS, `node_modules/tm-themes/themes/${theme}.json`));
  const plain = { settings: { foreground: colors["editor.foreground"], background: colors["editor.background"] } };
  const lines = TEXT.split("\n");
  const colour = colours(TEXT, { name, settings: [plain, ...tokenColors] });
  const at = (word: string) => {
    const line = lines.findIndex((l) => l.includes(word));
    return colour[line]?.[(lines[line] as string).indexOf(word)] as string;
  };
  return new Map([["plain", at(" pub")], ...Object.entries(ROLES).map(([role, word]) => [role, at(word)] as const)]);
}

describe.each(THEMES)("%s", (theme) => {
  const colour = painted(theme);

  it("gives every role a colour that is not plain text", () => {
    expect([...colour].filter(([role, c]) => role !== "plain" && c === colour.get("plain")).map(([role]) => role)).toEqual([]);
  });

  it("tells comments, texts, kinds and the names they declare apart", () => {
    const apart = ["comment", "text", "kind", "declared"].map((role) => colour.get(role));
    expect(new Set(apart).size).toBe(apart.length);
  });
});
