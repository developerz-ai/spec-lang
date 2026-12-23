// Pictures as text: an SVG needs no script, so the page that shows one runs none.

export const safe = (text: string) => text.replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`);

/** The size of text in the pictures: every letter is as wide as every other. */
export const FONT = 12;
export const LETTER = FONT * 0.6;
export const LINE = 16;

export const width = (text: string) => [...text].length * LETTER;

/** A text no longer than `most` letters; the whole of it stands in the title of what it is on. */
export const short = (text: string, most: number) => ([...text].length > most ? `${[...text].slice(0, most - 1).join("")}…` : text);

type Attributes = Record<string, string | number | undefined>;

/** An element with what is in it, which is markup already. */
export function element(name: string, attributes: Attributes, ...inside: string[]): string {
  const given = Object.entries(attributes).filter(([, value]) => value !== undefined);
  const written = given.map(([key, value]) => ` ${key}="${typeof value === "number" ? Math.round(value * 10) / 10 : safe(String(value))}"`);
  return `<${name}${written.join("")}>${inside.join("")}</${name}>`;
}

export const label = (text: string, x: number, y: number, more: Attributes = {}) => element("text", { x, y, ...more }, safe(text));

export const title = (text: string) => element("title", {}, safe(text));

/** The heads of lines, one a kind of line, so that a head has the colour of its line. */
export const heads = (kinds: Iterable<string>) =>
  element(
    "defs",
    {},
    ...[...kinds].map((kind) =>
      element(
        "marker",
        {
          id: `head-${kind}`,
          class: kind,
          viewBox: "0 0 8 8",
          refX: 8,
          refY: 4,
          markerWidth: 8,
          markerHeight: 8,
          orient: "auto-start-reverse",
        },
        element("path", { class: "head", d: "M0,0 L8,4 L0,8 z" }),
      ),
    ),
  );

export const picture = (w: number, h: number, ...inside: string[]) =>
  element(
    "svg",
    { xmlns: "http://www.w3.org/2000/svg", width: w, height: h, viewBox: `0 0 ${Math.ceil(w)} ${Math.ceil(h)}`, "font-size": FONT },
    ...inside,
  );
