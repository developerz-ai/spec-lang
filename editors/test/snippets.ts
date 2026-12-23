// Snippets as an editor types them, every placeholder left at its default.
import { join } from "node:path";
import { EXTENSION, json } from "./files.ts";

export type Snippet = { prefix: string; description: string; body: string[] };

export const snippets = json<Record<string, Snippet>>(join(EXTENSION, "snippets/slg.json"));

/** The text a snippet leaves behind. */
export function expand({ body }: Snippet): string {
  const text = body.join("\n");
  const defaults = new Map<string, string>();
  const placeholder = /\$\{(\d+):([^}]*)\}|\$\{(\d+)\|([^,|}]*)[^}]*\|\}/g;
  for (const m of text.matchAll(placeholder)) defaults.set((m[1] ?? m[3]) as string, (m[2] ?? m[4]) as string);
  return text.replace(placeholder, (_, a, b, c, d) => (a ? b : c && d)).replace(/\$(\d+)/g, (_, n) => defaults.get(n) ?? "");
}
