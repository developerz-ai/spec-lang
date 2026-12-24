// Where the checks went, as the editor's coverage: a body is a declaration, a guard and an arm are places with branches.
import * as vscode from "vscode";
import { range } from "./places.ts";
import type { Coverage, Point } from "./protocol.ts";

type Detail = vscode.StatementCoverage | vscode.DeclarationCoverage;

function detail({ what, range: at, went, missing }: Point): Detail {
  if (what === "body") return new vscode.DeclarationCoverage("body", went.length > 0, range(at));
  const way = (name: string, came: boolean) => new vscode.BranchCoverage(came, range(at), name);
  const branches = [...went.map((name) => way(name, true)), ...missing.map((name) => way(name, false))];
  return new vscode.StatementCoverage(went.length > 0, range(at), branches);
}

/** The details of the files that were reported; the editor asks for them when it shows one. */
class Found {
  readonly #details = new WeakMap<vscode.FileCoverage, Detail[]>();

  get(file: vscode.FileCoverage): Detail[] | undefined {
    return this.#details.get(file);
  }

  of({ uri, points }: Coverage["files"][number]): vscode.FileCoverage {
    const details = points.map(detail);
    const file = vscode.FileCoverage.fromDetails(vscode.Uri.parse(uri), details);
    this.#details.set(file, details);
    return file;
  }
}

export const found = new Found();
