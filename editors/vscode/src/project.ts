// A new project, as `spec-lang init` makes it.
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import * as vscode from "vscode";
import { Server } from "./client.ts";

export async function newProject(): Promise<void> {
  const chosen = await vscode.window.showSaveDialog({
    title: "Where the new project goes: a directory that is made",
    saveLabel: "Make the project",
  });
  if (!chosen) return;
  try {
    await promisify(execFile)(Server.program(), ["init", chosen.fsPath]);
  } catch (why) {
    const said = (why as { stderr?: string }).stderr?.trim() || String(why);
    vscode.window.showErrorMessage(`No project is made: ${said}`);
    return;
  }
  await vscode.window.showTextDocument(vscode.Uri.joinPath(chosen, "cards.slg"));
  const open = "Open the directory";
  if ((await vscode.window.showInformationMessage(`${chosen.fsPath} is a project.`, open)) === open) {
    await vscode.commands.executeCommand("vscode.openFolder", chosen);
  }
}
