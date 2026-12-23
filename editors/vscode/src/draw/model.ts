// What `spec-lang view --as diagram --format json` says of a program.

export type Node = {
  id: string;
  kind: string;
  label: string;
  /** The module it stands in. */
  group?: string;
  /** The declaration it is, by its whole name. */
  decl?: string;
  attributes?: string[];
  operations?: string[];
  constraints?: string[];
};

export type Edge = { from: string; to: string; kind: string; label?: string };

export type Graph = { nodes: Node[]; edges: Edge[] };

export type Machine = { machine: string; nodes: string[]; edges: Edge[] };

export type Step =
  | { step: "message"; from: string; to: string; kind: "call" | "reply" | "refusal"; text: string }
  | { step: "note"; over: string[]; text: string }
  | { step: "open"; kind: string; text: string }
  | { step: "else" }
  | { step: "close" };

export type Sequence = { sequence: string; nodes: Node[]; steps: Step[] };

export type View =
  | (Graph & { view: string; title?: string })
  | { view: "state"; machines: Machine[] }
  | { view: "sequence"; sequences: Sequence[] };

/** A machine as a graph. Where it begins and where it ends are both `[*]` in the view, and are two places here. */
export function ofMachine({ nodes, edges }: Machine): Graph {
  const moves = edges.map((e) => ({ ...e, kind: "move", from: e.from === "[*]" ? "begins" : e.from, to: e.to === "[*]" ? "ends" : e.to }));
  const ids = new Set([...nodes, ...moves.flatMap((e) => [e.from, e.to])]);
  const KINDS: Record<string, string> = { begins: "point", ends: "point", "(any)": "any" };
  return { nodes: [...ids].map((id) => ({ id, kind: (!nodes.includes(id) && KINDS[id]) || "status", label: id })), edges: moves };
}
