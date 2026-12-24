// The page of a diagram. It runs no script and loads nothing: links go to the editor.
import { graph, type Link } from "./graph.ts";
import { ofMachine, type View } from "./model.ts";
import { sequence } from "./sequence.ts";
import { element, safe } from "./svg.ts";

/** Colours are those of the editor's theme. */
const STYLE = `
body { padding: 0 16px 24px; }
svg { display: block; max-width: none; font-family: var(--vscode-editor-font-family, monospace); }
svg text { fill: var(--vscode-foreground); }
.box rect { fill: var(--vscode-editorWidget-background); stroke: var(--vscode-editorWidget-border, currentColor); }
.box line { stroke: var(--vscode-editorWidget-border, currentColor); }
.box .name { font-weight: bold; }
a:hover .box rect { stroke: var(--vscode-focusBorder); stroke-width: 2; }
.rule rect, .rules rect { stroke: var(--vscode-charts-blue); }
.state rect { stroke: var(--vscode-charts-orange); }
.effect rect, .outside rect { stroke: var(--vscode-charts-purple); }
.test rect, .law rect { stroke: var(--vscode-charts-green); }
.point { fill: var(--vscode-foreground); }
.any rect { stroke-dasharray: 4 3; }
.line path { fill: none; stroke: var(--vscode-descriptionForeground); }
.line text { fill: var(--vscode-descriptionForeground); paint-order: stroke; stroke: var(--vscode-editor-background); stroke-width: 4px; }
path.head { fill: var(--vscode-descriptionForeground); stroke: none; }
.writes path, marker.writes path.head { stroke: var(--vscode-charts-orange); }
.emits path, marker.emits path.head { stroke: var(--vscode-charts-purple); }
.reads path, .reply path { stroke-dasharray: 5 3; }
marker path.head { stroke-dasharray: none; }
.refusal path { stroke: var(--vscode-charts-red); }
.note rect { fill: var(--vscode-editorHoverWidget-background); stroke: var(--vscode-editorHoverWidget-border, currentColor); }
.life { stroke: var(--vscode-descriptionForeground); stroke-dasharray: 2 4; }
.frame { font-style: italic; }
`;

/** Each picture of a view under its name. */
export function pictures(view: View, link: Link): { name: string; svg: string }[] {
  if ("machines" in view) return view.machines.map((m) => ({ name: m.machine, svg: graph(ofMachine(m), link) }));
  if ("sequences" in view) return view.sequences.map((s) => ({ name: s.sequence, svg: sequence(s) }));
  return [{ name: view.title ?? view.view, svg: graph(view, link) }];
}

export function page(view: View, link: Link): string {
  const all = pictures(view, link);
  const drawn = all.map(({ name, svg }) => element("h3", {}, safe(name)) + svg).join("\n");
  const policy = element("style", {}, STYLE);
  const nothing = element("p", {}, "This program has nothing to draw here.");
  return `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'">
${policy}
</head>
<body>
${all.length > 0 ? drawn : nothing}
</body>
</html>`;
}
