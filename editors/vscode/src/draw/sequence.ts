// The steps of a test as a picture: who calls whom, downward.
import type { Sequence } from "./model.ts";
import { element, heads, LINE, label, picture, short, title, width } from "./svg.ts";

const LONGEST = 48;
const MARGIN = 12;
const TOP = 2 * LINE;

export function sequence({ nodes, steps }: Sequence): string {
  const index = new Map(nodes.map((n, i) => [n.id, i]));
  const at = (id: string) => index.get(id) ?? 0;
  // As far apart as the longest text between two neighbours asks, and as their names do.
  const gaps = nodes.slice(1).map((n, i) => (width(n.label) + width(nodes[i]?.label ?? "")) / 2 + 40);
  for (const s of steps) {
    if (s.step !== "message") continue;
    const [a, b] = [at(s.from), at(s.to)].sort((x, y) => x - y) as [number, number];
    const missing = width(short(s.text, LONGEST)) + 24 - gaps.slice(a, b).reduce((sum, g) => sum + g, 0);
    if (missing > 0 && b > a) gaps[b - 1] = (gaps[b - 1] ?? 0) + missing;
  }
  const first = MARGIN + width(nodes[0]?.label ?? "") / 2 + 10;
  const columns = [first];
  for (const gap of gaps) columns.push((columns.at(-1) ?? 0) + gap);
  const x = (id: string) => columns[at(id)] ?? 0;
  let right = (columns.at(-1) ?? 0) + width(nodes.at(-1)?.label ?? "") / 2 + 10 + MARGIN;

  let y = TOP + 2 * LINE;
  let depth = 0;
  const drawn: string[] = [];
  const kinds = new Set<string>();
  for (const s of steps) {
    switch (s.step) {
      case "message": {
        kinds.add(s.kind);
        const [from, to] = [x(s.from), x(s.to)];
        // A call of itself goes out and comes back.
        const path = from === to ? `M${from},${y} h30 v10 h-30` : `M${from},${y} L${to},${y}`;
        const text = label(short(s.text, LONGEST), from === to ? from + 36 : (from + to) / 2, y - 4, {
          "text-anchor": from === to ? "start" : "middle",
        });
        drawn.push(
          element(
            "g",
            { class: `line ${s.kind}` },
            title(s.text),
            element("path", { d: path, "marker-end": `url(#head-${s.kind})` }),
            text,
          ),
        );
        y += 1.6 * LINE;
        break;
      }
      case "note": {
        const text = short(s.text, 2 * LONGEST);
        const left = Math.max(MARGIN, Math.min(...s.over.map(x)) - 10);
        const w = width(text) + 12;
        right = Math.max(right, left + w + MARGIN);
        const rect = element("rect", { x: left, y: y - LINE, width: w, height: 1.4 * LINE, rx: 3 });
        drawn.push(element("g", { class: "note" }, title(s.text), rect, label(text, left + 6, y)));
        y += 1.8 * LINE;
        break;
      }
      case "open":
        drawn.push(label(`${s.kind} [${short(s.text, LONGEST)}]`, MARGIN + depth * 12, y, { class: "frame" }));
        depth += 1;
        y += 1.4 * LINE;
        break;
      case "else":
        drawn.push(label("else", MARGIN + (depth - 1) * 12, y, { class: "frame" }));
        y += 1.4 * LINE;
        break;
      case "close":
        depth -= 1;
        drawn.push(label("end", MARGIN + depth * 12, y - 0.4 * LINE, { class: "frame" }));
        y += LINE;
        break;
    }
  }
  const lives = nodes.map((n, i) => {
    const middle = columns[i] ?? 0;
    const w = width(n.label) + 20;
    const life = element("line", { class: "life", x1: middle, x2: middle, y1: TOP, y2: y });
    const name = label(n.label, middle, MARGIN + LINE - 3, { class: "name", "text-anchor": "middle" });
    return (
      life +
      element(
        "g",
        { class: `box ${n.kind}` },
        element("rect", { x: middle - w / 2, y: MARGIN - 4, width: w, height: 1.5 * LINE, rx: 4 }),
        name,
      )
    );
  });
  return picture(right, y + MARGIN, heads(kinds), ...lives, ...drawn);
}
