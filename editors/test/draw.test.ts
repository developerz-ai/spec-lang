// The pictures of a program: drawn from what `spec-lang view` says of the todo app, and of a program made to be hard.
import { describe, expect, it } from "bun:test";
import { join } from "node:path";
import { graph } from "../vscode/src/draw/graph.ts";
import type { Graph, View } from "../vscode/src/draw/model.ts";
import { page, pictures } from "../vscode/src/draw/page.ts";
import { json, ROOT } from "./files.ts";

const VIEWS = ["modules", "calls", "effects", "class", "state", "sequence"];
const view = (kind: string) => json<View>(join(ROOT, `pocs/todo-app/docs/views/${kind}.json`));
const link = (decl: string) => `command:go?${decl}`;

type Box = { x: number; y: number; width: number; height: number };

/** The boxes of a picture, as an editor would place them. */
const boxes = (svg: string): Box[] =>
  [...svg.matchAll(/<rect x="([\d.-]+)" y="([\d.-]+)" width="([\d.]+)" height="([\d.]+)"/g)].map((m) => {
    const [x, y, width, height] = m.slice(1).map(Number) as [number, number, number, number];
    return { x, y, width, height };
  });

const overlap = (a: Box, b: Box) => a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;

describe("a diagram", () => {
  it.each(VIEWS)("of %s is markup that is whole, and loads and runs nothing", (kind) => {
    const text = page(view(kind), link);
    const open: string[] = [];
    for (const [, end, name, self] of text.replace(/<!DOCTYPE html>/, "").matchAll(/<(\/?)([a-z][\w-]*)[^>]*?(\/?)>/g)) {
      if (self || name === "meta") continue;
      if (end) expect(open.pop()).toBe(name);
      else open.push(name as string);
    }
    expect(open).toEqual([]);
    expect(text).toContain("default-src 'none'");
    expect(text).not.toMatch(/<script|<img|<link|\son\w+=|url\((?!#)/);
  });

  it.each(["modules", "calls", "effects", "class"])(
    "of %s has a box for each node, apart from every other, and a line for each edge",
    (kind) => {
      const { nodes, edges } = view(kind) as Graph;
      const svg = graph({ nodes, edges }, link);
      const all = boxes(svg);
      expect(all.length).toBe(nodes.length);
      expect(all.filter((a, i) => all.slice(i + 1).some((b) => overlap(a, b)))).toEqual([]);
      expect(svg.split('class="line ').length - 1).toBe(
        edges.filter((e) => nodes.some((n) => n.id === e.from) && nodes.some((n) => n.id === e.to)).length,
      );
      for (const n of nodes) expect(svg).toContain(`>${n.label}</text>`);
    },
  );

  it("leads from a box to its declaration", () => {
    const { nodes, edges } = view("calls") as Graph;
    const links = [...graph({ nodes, edges }, link).matchAll(/<a href="command:go\?([^"]+)"/g)].map((m) => m[1] as string);
    expect(links.sort()).toEqual(nodes.flatMap((n) => (n.decl ? [n.decl] : [])).sort());
  });

  it("of a machine begins and ends at points that are no states", () => {
    const [machine] = pictures(view("state"), link);
    expect(machine?.name).toBe("todo.model.Task.status");
    expect(machine?.svg.split("<circle").length).toBe(3);
    expect(machine?.svg).toContain(">Open</text>");
    expect(machine?.svg).not.toContain("[*]</text>");
  });

  it("of a test has its steps from top to bottom", () => {
    const drawn = pictures(view("sequence"), link).find((p) => p.name.endsWith("numbers_are_never_reused"));
    const calls = [...(drawn?.svg ?? "").matchAll(/<path d="M[\d.]+,([\d.]+)/g)].map((m) => Number(m[1]));
    expect(calls.length).toBe(19);
    expect(calls.toSorted((a, b) => a - b)).toEqual(calls);
  });

  it("shows what a program says and nothing it could do", () => {
    const evil = "<script>\"&'</script>";
    const nodes = [
      { id: "a", kind: "rule", label: evil, decl: evil },
      { id: "b", kind: "a b/c", label: "b" },
    ];
    const text = page(
      {
        view: "calls",
        title: evil,
        nodes,
        edges: [
          { from: "a", to: "b", kind: "x y", label: evil },
          { from: "a", to: "gone", kind: "z" },
        ],
      },
      (d) => d,
    );
    expect(text).not.toContain("<script>");
    expect(text).toContain("&#60;script&#62;");
    expect(page({ view: "state", machines: [] }, link)).toContain("nothing to draw");
  });
});
