// `spec-lang test` and what stands beside it, as tasks whose output the problem matcher reads.
import * as vscode from "vscode";
import { Server } from "./client.ts";

type Definition = vscode.TaskDefinition & { command: string; args?: string[] };

const COMMANDS: { command: string; args: string[]; group?: vscode.TaskGroup }[] = [
  { command: "test", args: [], group: vscode.TaskGroup.Test },
  { command: "test", args: ["--coverage"] },
  { command: "fmt", args: ["--check", "."] },
];

function task(definition: Definition, scope: vscode.WorkspaceFolder | vscode.TaskScope): vscode.Task {
  const words = [definition.command, ...(definition.args ?? [])];
  const run = new vscode.ProcessExecution(Server.program(), words);
  return new vscode.Task(definition, scope, words.join(" "), "spec-lang", run, "$spec-lang");
}

export const provider: vscode.TaskProvider = {
  provideTasks: () =>
    (vscode.workspace.workspaceFolders ?? []).flatMap((folder) =>
      COMMANDS.map(({ command, args, group }) => {
        const made = task({ type: "spec-lang", command, args }, folder);
        made.group = group;
        return made;
      }),
    ),
  resolveTask: ({ definition, scope }) => task(definition as Definition, scope ?? vscode.TaskScope.Workspace),
};
