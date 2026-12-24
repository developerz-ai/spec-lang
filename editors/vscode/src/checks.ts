// Every check of the open projects in the test explorer: run from there, or by the server when a file is opened or saved.
import * as vscode from "vscode";
import type { Server } from "./client.ts";
import { found } from "./coverage.ts";
import { range } from "./places.ts";
import type { Checked, Checks, Coverage, Ended } from "./protocol.ts";

/** Somebody waits for these declarations of a project. */
type Asked = { run: vscode.TestRun; project: string; decls: Map<string, vscode.TestItem>; done: () => void };

/** What a project is called: its path in the open folder, or the name of that folder. */
function place(project: vscode.Uri): string {
  const folder = vscode.workspace.getWorkspaceFolder(project);
  return folder?.uri.toString() === project.toString() ? folder.name : vscode.workspace.asRelativePath(project);
}

const KINDS: Record<string, string> = { case: "table", test: "test", property: "drawn values", law: "law" };

export class Explorer {
  readonly #server: Server;
  readonly #controller = vscode.tests.createTestController("spec-lang", "spec-lang");
  /** The items of each project, by their id. */
  readonly #items = new Map<string, Map<string, vscode.TestItem>>();
  /** Results that were shown, so that a change of a text alone makes no new run. */
  readonly #shown = new Map<string, string>();
  readonly #coverage = new Map<string, (coverage: Coverage) => void>();
  readonly #decls = new WeakMap<vscode.TestItem, { project: string; checked: Checked }>();
  #asked: Asked[] = [];

  constructor(context: vscode.ExtensionContext, server: Server) {
    this.#server = server;
    const { Run, Coverage: Cover } = vscode.TestRunProfileKind;
    this.#controller.createRunProfile("Run", Run, (request, stop) => this.#run(request, stop, false), true);
    const cover = this.#controller.createRunProfile("Which ways no check went", Cover, (request, stop) => this.#run(request, stop, true));
    cover.loadDetailedCoverage = async (_, file) => found.get(file) ?? [];
    context.subscriptions.push(this.#controller);
  }

  /** The checks of a project are known, or how some of them ended. */
  hear(checks: Checks): void {
    if (checks.sound) this.#list(checks);
    for (const asked of this.#asked.filter((a) => a.project === checks.project)) this.#answer(asked, checks);
    this.#asked = this.#asked.filter((a) => a.decls.size > 0);
    if (checks.running) return;
    this.#show(checks);
    // Nothing is known and nothing runs: the text has changed, and nobody looks at the old one any more.
    if (checks.checks.every((c) => c.ended.length === 0)) this.covered({ project: checks.project, files: [] });
  }

  covered(coverage: Coverage): void {
    this.#coverage.get(coverage.project)?.(coverage);
    this.#coverage.delete(coverage.project);
  }

  /**
   * The tree: a project, its modules, their declarations with checks, the rows of a table. What was there before stays the
   * same item: a run that goes on holds it.
   */
  #list({ project, checks }: Checks): void {
    const before = this.#items.get(project);
    const now = new Map<string, vscode.TestItem>();
    this.#items.set(project, now);
    const item = (id: string, name: string, uri?: string): vscode.TestItem => {
      const known = before?.get(id);
      const same = known && known.uri?.toString() === (uri && vscode.Uri.parse(uri).toString());
      const one = same ? known : this.#controller.createTestItem(id, name, uri ? vscode.Uri.parse(uri) : undefined);
      one.label = name;
      now.set(id, one);
      return one;
    };
    const modules = new Map<string, vscode.TestItem[]>();
    for (const checked of checks) {
      const one = item(`${project} ${checked.decl}`, checked.name, checked.uri);
      one.range = range(checked.range);
      one.description = KINDS[checked.kind] ?? checked.kind;
      const rows = checked.rows.map((row, i) => {
        const child = item(`${one.id} ${i}`, row.label, checked.uri);
        child.range = range(row.range);
        child.sortText = String(i).padStart(6, "0");
        return child;
      });
      one.children.replace(rows);
      this.#decls.set(one, { project, checked });
      modules.set(checked.module, [...(modules.get(checked.module) ?? []), one]);
    }
    const root = item(project, place(vscode.Uri.parse(project)));
    const inside = [...modules].map(([name, all]) => {
      // A module and the one declaration of a program may be called alike.
      const module = item(`${project} module ${name}`, name, all[0]?.uri?.toString());
      module.children.replace(all);
      return module;
    });
    root.children.replace(inside);
    if (checks.length > 0) this.#controller.items.add(root);
    else this.#controller.items.delete(project);
  }

  /** The declarations that an item is or holds; a row stands for its table. */
  #under(item: vscode.TestItem): vscode.TestItem[] {
    if (this.#decls.has(item)) return [item];
    const inside = [...item.children].flatMap(([, child]) => this.#under(child));
    return inside.length > 0 || !item.parent ? inside : this.#under(item.parent);
  }

  async #run(request: vscode.TestRunRequest, stop: vscode.CancellationToken, cover: boolean): Promise<void> {
    const asked = request.include ?? [...this.#controller.items].map(([, item]) => item);
    const without = new Set((request.exclude ?? []).flatMap((item) => this.#under(item)));
    const chosen = new Set(asked.flatMap((item) => this.#under(item)).filter((item) => !without.has(item)));
    const byProject = new Map<string, vscode.TestItem[]>();
    for (const item of chosen) {
      const project = this.#decls.get(item)?.project ?? "";
      byProject.set(project, [...(byProject.get(project) ?? []), item]);
    }
    const run = this.#controller.createTestRun(request);
    for (const item of chosen) run.enqueued(item);
    try {
      await Promise.all([...byProject].map(([project, items]) => this.#ask(run, project, items, stop, cover)));
    } catch (why) {
      for (const item of chosen) run.errored(item, new vscode.TestMessage(why instanceof Error ? why.message : String(why)));
    } finally {
      run.end();
    }
  }

  /** Run these checks of one project, and wait until each has ended. */
  async #ask(
    run: vscode.TestRun,
    project: string,
    items: vscode.TestItem[],
    stop: vscode.CancellationToken,
    cover: boolean,
  ): Promise<void> {
    const uri = items[0]?.uri?.toString();
    if (!uri) return;
    const decls = new Map(items.map((item) => [this.#decls.get(item)?.checked.decl ?? "", item]));
    const ended = new Promise<void>((done) => {
      stop.onCancellationRequested(() => done());
      this.#asked.push({ run, project, decls, done });
    });
    const covered = cover ? this.#cover(run, project, uri, stop) : undefined;
    await this.#server.ask("spec-lang.run", uri, ...decls.keys());
    await Promise.all([ended, covered]);
  }

  async #cover(run: vscode.TestRun, project: string, uri: string, stop: vscode.CancellationToken): Promise<void> {
    const told = new Promise<Coverage | undefined>((done) => {
      stop.onCancellationRequested(() => done(undefined));
      this.#coverage.set(project, done);
    });
    await this.#server.ask("spec-lang.cover", uri);
    const coverage = await told;
    for (const file of coverage?.files ?? []) run.addCoverage(found.of(file));
  }

  #answer(asked: Asked, { checks, running, sound }: Checks): void {
    const known = new Map(checks.map((c) => [c.decl, c]));
    for (const [decl, item] of [...asked.decls]) {
      const checked = known.get(decl);
      const isDone = checked && checked.ended.length >= Math.max(1, checked.rows.length);
      if (isDone) this.#tell(asked.run, item, checked);
      // Its text has changed, or it is gone: nobody runs it any more.
      else if (!sound || !running) asked.run.skipped(item);
      else continue;
      asked.decls.delete(decl);
    }
    if (asked.decls.size === 0) asked.done();
  }

  /** What the server ran of itself is a run too, when it is another result than the last one shown. */
  #show(checks: Checks): void {
    const ended = checks.checks.filter((c) => c.ended.length > 0);
    const said = JSON.stringify(ended.map((c) => [c.decl, c.ended.map((e) => [e.status, e.message])]));
    if (ended.length === 0 || this.#shown.get(checks.project) === said) return;
    this.#shown.set(checks.project, said);
    const root = this.#controller.items.get(checks.project);
    if (!root) return;
    const items = this.#under(root);
    const run = this.#controller.createTestRun(new vscode.TestRunRequest(items), "spec-lang", false);
    for (const item of items) {
      const checked = ended.find((c) => c.decl === this.#decls.get(item)?.checked.decl);
      if (checked) this.#tell(run, item, checked);
    }
    run.end();
  }

  #tell(run: vscode.TestRun, item: vscode.TestItem, { ended, rows }: Checked): void {
    const tell = (to: vscode.TestItem, end: Ended) => {
      run.appendOutput(`${end.status.padEnd(8)}${to.label}  ${end.evidence}\r\n`, undefined, to);
      if (end.status === "pass") run.passed(to);
      else if (end.status === "blocked") run.errored(to, message(end));
      else run.failed(to, message(end));
    };
    if (rows.length === 0) {
      for (const end of ended) tell(item, end);
      return;
    }
    for (const end of ended) {
      const row = item.children.get(`${item.id} ${end.row}`);
      if (row) tell(row, end);
    }
  }
}

function message({ message: text, expected, found: got, at }: Ended): vscode.TestMessage {
  const said = text ?? "it does not hold";
  const out = expected !== undefined && got !== undefined ? vscode.TestMessage.diff(said, expected, got) : new vscode.TestMessage(said);
  if (at) out.location = new vscode.Location(vscode.Uri.parse(at.uri), range(at.range));
  return out;
}
