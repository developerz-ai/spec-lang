// The editor's side of `spec-lang lsp`: it starts the server for .slg files and passes on what it says.
import { type ExtensionContext, window, workspace } from "vscode";
import { LanguageClient } from "vscode-languageclient/node";

const PATH = "spec-lang.server.path";

let client: LanguageClient | undefined;

async function start(): Promise<void> {
  const command = workspace.getConfiguration().get<string>(PATH) || "spec-lang";
  client = new LanguageClient("spec-lang", { command, args: ["lsp"] }, { documentSelector: [{ scheme: "file", language: "slg" }] });
  try {
    await client.start();
  } catch (why) {
    client = undefined;
    // Colours, brackets and snippets do without it.
    window.showWarningMessage(`The spec-lang server does not start: ${why}. The setting ${PATH} says where the program is.`);
  }
}

export async function activate(context: ExtensionContext): Promise<void> {
  context.subscriptions.push(
    workspace.onDidChangeConfiguration(async (change) => {
      if (!change.affectsConfiguration(PATH)) return;
      await deactivate();
      await start();
    }),
  );
  await start();
}

export async function deactivate(): Promise<void> {
  await client?.stop();
  client = undefined;
}
