import { expect, test } from "bun:test";
import { document } from "../scripts/elements.ts";

test("text and attributes are never markup", () => {
  const line = document.createElement("div");
  line.setAttribute("title", 'a "b" & <c>');
  line.append("1 < 2 & ", document.createElement("b"), document.createTextNode("</div>"));
  expect(line.outerHTML).toBe('<div title="a &quot;b&quot; &amp; &lt;c&gt;">1 &lt; 2 &amp; <b></b>&lt;/div&gt;</div>');
});

test("what is drawn again takes the place of what was there", () => {
  const list = document.createElement("ul");
  list.append("old");
  list.replaceChildren(document.createElement("li"));
  expect(list.outerHTML).toBe("<ul><li></li></ul>");
});
