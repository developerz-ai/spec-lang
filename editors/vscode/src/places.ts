import * as vscode from "vscode";
import type { Range } from "vscode-languageclient/node";

export const range = ({ start, end }: Range) => new vscode.Range(start.line, start.character, end.line, end.character);
