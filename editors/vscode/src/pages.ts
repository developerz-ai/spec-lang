// What is shown beside a program: a diagram of it, and the run that breaks a law as a story.
import * as vscode from "vscode";
import type { Server } from "./client.ts";
import { page } from "./draw/page.ts";

const STORY = "spec-lang-story";

const DIAGRAMS: { view: string; label: string; detail: string }[] = [
  { view: "modules", label: "Modules", detail: "what uses what, who owns which state, what is built" },
  { view: "calls", label: "Calls", detail: "which declaration calls, reads and writes which" },
  { view: "effects", label: "Effects", detail: "what each rule reads, writes and sends" },
  { view: "state", label: "States", detail: "which rule takes a value from one variant to another" },
  { view: "class", label: "Types", detail: "the types, their fields and what they promise" },
  { view: "sequence", label: "Tests as sequences", detail: "who calls whom in each test" },
];

const document = (): vscode.TextDocument | undefined => {
  const open = [vscode.window.activeTextEditor, ...vscode.window.visibleTextEditors];
  return open.find((e) => e?.document.languageId === "slg")?.document;
};

const why = (e: unknown) => (e instanceof Error ? e.message : String(e));

async function diagram(server: Server): Promise<void> {
  const about = document();
  if (!about) {
    vscode.window.showInformationMessage("Open a .slg file: the diagram is of its project.");
    return;
  }
  const chosen = await vscode.window.showQuickPick(DIAGRAMS, { title: "Diagram of the program", matchOnDetail: true });
  if (!chosen) return;
  try {
    const view = await server.ask("spec-lang.diagram", about.uri.toString(), chosen.view);
    const panel = vscode.window.createWebviewPanel("spec-lang.diagram", chosen.label, vscode.ViewColumn.Beside, {
      enableCommandUris: ["spec-lang.goTo"],
      localResourceRoots: [],
    });
    panel.webview.html = page(view, (decl) => `command:spec-lang.goTo?${encodeURIComponent(JSON.stringify([decl]))}`);
  } catch (e) {
    vscode.window.showErrorMessage(`No diagram: ${why(e)}`);
  }
}

/** Show a declaration by its whole name. */
async function goTo(decl: string): Promise<void> {
  type Symbols = vscode.SymbolInformation[];
  const all = await vscode.commands.executeCommand<Symbols>("vscode.executeWorkspaceSymbolProvider", decl);
  const at = all.find((s) => `${s.containerName}.${s.name}` === decl);
  if (at) await vscode.window.showTextDocument(at.location.uri, { selection: at.location.range, viewColumn: vscode.ViewColumn.One });
}

export function register(context: vscode.ExtensionContext, server: Server): void {
  const stories = new vscode.EventEmitter<vscode.Uri>();
  const provider: vscode.TextDocumentContentProvider = {
    onDidChange: stories.event,
    async provideTextDocumentContent(uri) {
      const [about, decl] = JSON.parse(uri.query) as [string, string];
      const told = await server.ask("spec-lang.story", about, decl);
      return told?.markdown ?? "Nothing is wrong here: the checks of this declaration hold, or have not run on this text.\n";
    },
  };
  /** The address of a story ends in `.md`, so the editor shows it as Markdown. */
  const story = async (about: string, decl: string) => {
    const uri = vscode.Uri.from({ scheme: STORY, path: `${decl}.md`, query: JSON.stringify([about, decl]) });
    stories.fire(uri);
    await vscode.commands.executeCommand("markdown.showPreviewToSide", uri);
  };
  context.subscriptions.push(
    stories,
    vscode.workspace.registerTextDocumentContentProvider(STORY, provider),
    vscode.commands.registerCommand("spec-lang.showStory", story),
    vscode.commands.registerCommand("spec-lang.showDiagram", () => diagram(server)),
    vscode.commands.registerCommand("spec-lang.goTo", goTo),
  );
}
