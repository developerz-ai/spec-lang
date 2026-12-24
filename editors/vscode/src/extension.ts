// The editor's side of spec-lang: a client of `spec-lang lsp`, and what the editor has a place for beside a text.
import { commands, type ExtensionContext, tasks } from "vscode";
import { Explorer } from "./checks.ts";
import { Server } from "./client.ts";
import * as pages from "./pages.ts";
import { newProject } from "./project.ts";
import { CHECKS, COVERAGE } from "./protocol.ts";
import { provider } from "./tasks.ts";

let server: Server | undefined;

export async function activate(context: ExtensionContext): Promise<void> {
  let explorer: Explorer | undefined;
  server = new Server(context, (client) => {
    client.onNotification(CHECKS, (checks) => explorer?.hear(checks));
    client.onNotification(COVERAGE, (coverage) => explorer?.covered(coverage));
  });
  explorer = new Explorer(context, server);
  pages.register(context, server);
  context.subscriptions.push(
    tasks.registerTaskProvider("spec-lang", provider),
    commands.registerCommand("spec-lang.newProject", newProject),
  );
  await server.restart();
}

export async function deactivate(): Promise<void> {
  await server?.stop();
}
