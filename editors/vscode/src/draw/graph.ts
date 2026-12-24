// A graph as a picture: boxes in ranks from left to right, lines between them. What a box declares is a link to it.
import dagre from "@dagrejs/dagre";
import type { Graph, Node } from "./model.ts";
import { element, heads, LINE, label, picture, short, title, width } from "./svg.ts";

const GAP = 10;
const LONGEST = 44;

export type Link = (decl: string) => string;

type Box = { node: Node; parts: string[][]; width: number; height: number };

/** The compartments of a box: its name, then what it has, then what it promises. */
function box(node: Node): Box {
  if (node.kind === "point") return { node, parts: [], width: 14, height: 14 };
  const lists = [node.attributes, [...(node.constraints ?? []).map((c) => `{${c}}`), ...(node.operations ?? [])]];
  const parts = [[node.label], ...lists.map((l) => (l ?? []).map((text) => short(text, LONGEST))).filter((l) => l.length > 0)];
  return {
    node,
    parts,
    width: Math.max(40, ...parts.flat().map(width)) + 2 * GAP,
    height: parts.reduce((h, p) => h + p.length * LINE + GAP, 0),
  };
}

function draw({ node, parts, width: w, height: h }: Box, x: number, y: number, link: Link): string {
  if (node.kind === "point") return element("circle", { class: "point", cx: x + w / 2, cy: y + h / 2, r: w / 2 });
  let top = y;
  const inside = parts.map((part, i) => {
    const line = i > 0 ? element("line", { x1: x, x2: x + w, y1: top, y2: top }) : "";
    const texts = part.map((text, n) =>
      i === 0
        ? label(text, x + w / 2, top + LINE, { class: "name", "text-anchor": "middle" })
        : label(text, x + GAP, top + LINE + n * LINE),
    );
    top += part.length * LINE + GAP;
    return line + texts.join("");
  });
  const whole = element(
    "g",
    { class: `box ${node.kind.replace(/\W+/g, "-")}` },
    title(`${node.kind} ${node.decl ?? node.label}`),
    element("rect", { x, y, width: w, height: h, rx: 4 }),
    ...inside,
  );
  return node.decl ? element("a", { href: link(node.decl) }, whole) : whole;
}

/** Between two boxes there may be several lines, of several kinds. */
export function graph({ nodes, edges }: Graph, link: Link): string {
  const laid = new dagre.graphlib.Graph({ multigraph: true, compound: true });
  laid.setGraph({ rankdir: "LR", nodesep: 14, ranksep: 70, edgesep: 8, marginx: 12, marginy: 12 });
  const boxes = new Map(nodes.map((n) => [n.id, box(n)]));
  for (const [id, b] of boxes) laid.setNode(id, { width: b.width, height: b.height });
  const known = edges.filter((e) => boxes.has(e.from) && boxes.has(e.to));
  for (const [i, e] of known.entries()) {
    const text = short(e.label ?? "", LONGEST);
    laid.setEdge(e.from, e.to, { width: width(text), height: text ? LINE : 0, labelpos: "c" }, String(i));
  }
  dagre.layout(laid);
  const lines = known.map((e, i) => {
    const { points, x, y } = laid.edge(e.from, e.to, String(i)) as { points: { x: number; y: number }[]; x?: number; y?: number };
    const kind = e.kind.replace(/\W+/g, "-");
    const path = points.map((p, n) => `${n ? "L" : "M"}${p.x.toFixed(1)},${p.y.toFixed(1)}`).join(" ");
    const said = e.label ? label(short(e.label, LONGEST), x ?? 0, (y ?? 0) + 4, { "text-anchor": "middle" }) : "";
    const ends = [e.from, e.to].map((id) => boxes.get(id)?.node.label).join(" → ");
    return element(
      "g",
      { class: `line ${kind}` },
      title(`${ends}: ${e.label ?? e.kind}`),
      element("path", { d: path, "marker-end": `url(#head-${kind})` }),
      said,
    );
  });
  const drawn = [...boxes].map(([id, b]) => {
    const at = laid.node(id) as { x: number; y: number };
    return draw(b, at.x - b.width / 2, at.y - b.height / 2, link);
  });
  const size = laid.graph() as { width?: number; height?: number };
  const kinds = new Set(known.map((e) => e.kind.replace(/\W+/g, "-")));
  return picture(size.width ?? 0, size.height ?? 0, heads(kinds), ...lines, ...drawn);
}
