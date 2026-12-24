// Text in markup.

const ESCAPES: Record<string, string> = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" };
const NAMED: Record<string, string> = Object.fromEntries(Object.entries(ESCAPES).map(([char, name]) => [name, char]));

export const toHtml = (text: string): string => text.replace(/[&<>"]/g, (c) => ESCAPES[c] ?? c);
export const fromHtml = (html: string): string => html.replace(/&(amp|lt|gt|quot);/g, (name) => NAMED[name] ?? name);

/** What a piece of markup says, without its tags. */
export const textOf = (html: string): string => fromHtml(html.replace(/<[^>]*>/g, ""));

/** JSON for a `<script type="application/json">`: no `<` can end the script. */
export const jsonIn = (value: unknown): string => JSON.stringify(value).replaceAll("<", "\\u003c");
