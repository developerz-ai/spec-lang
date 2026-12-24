// The little of a DOM that drawing a board needs while the site is built: elements with attributes, text and what is in
// them, and their markup. Whatever else a drawing asks for is not there, and ends the build.

import { toHtml } from "./html.ts";

class Drawn {
  readonly #tag: string;
  readonly #attributes = new Map<string, string>();
  #children: (Drawn | string)[] = [];
  /** The text in a textarea, which is no part of its markup. */
  value = "";

  constructor(tag: string) {
    this.#tag = tag;
  }

  setAttribute(name: string, value: string): void {
    this.#attributes.set(name, value);
  }

  /** Nobody presses a button while the site is built. */
  addEventListener(): void {}

  append(...children: (Drawn | string)[]): void {
    this.#children.push(...children);
  }

  replaceChildren(...children: (Drawn | string)[]): void {
    this.#children = children;
  }

  get outerHTML(): string {
    const attributes = [...this.#attributes].map(([name, value]) => ` ${name}="${toHtml(value)}"`);
    const inside = this.#children.map((child) => (typeof child === "string" ? toHtml(child) : child.outerHTML));
    return `<${this.#tag}${attributes.join("")}>${inside.join("")}</${this.#tag}>`;
  }
}

/** What the drawing code finds as `document`. */
export const document = {
  createElement: (tag: string) => new Drawn(tag),
  createTextNode: (text: string) => text,
};
